//! NOVIDEO's ray tracer, for the daemon (pms/src/novideo.rs): the room Jetsung Wang's jacket reflects on P&D, path traced
//! (pms-livinginabox) with Lena on its walls. Lena's picture is a file from the internet, so it's read here rather than in the daemon:
//! sandboxed when the settings say, in the strictest kind (LPAC), with windows and drawing (win32k) switched off and no network,
//! so that a TIFF made to take it over would find little to reach. All it's given is the file, and all it gives back is the map.
//!
//! It's given the TIFF on stdin, all of it, and stdin closed; and `--watched` on its command line when somebody's watching it,
//! for it to trace on every thread and for `pms_livinginabox::WATCHED_FOR` at least (`pms_livinginabox::Effort`). It says on stdout how far it's
//! got, a line every tenth of a second or so,
//!
//!   progress <photons fired> <texels traced> <rays cast> <the photograph's pixels taken>
//!
//! (the texels and pixels every round's: `pms_livinginabox::ROUNDS` rounds of `TEXELS` and `PHOTO_PIXELS` each, and more as it goes on)
//!
//! and each row of the cube map's faces and of the photograph as it's done, for NOVIDEO's window to show it being traced,
//!
//!   row <0 to 5, a face as Direct3D numbers them; 6, the photograph> <which row> <its pixels, sRGB, three bytes each, in hex>
//!
//! and once it's done, `room <bytes that follow>` and the room's file (a DDS, as pms-livinginabox writes it), `photo <bytes>` and the
//! photograph (`pms_livinginabox::PHOTO_W` by `PHOTO_H`, three sRGB bytes a pixel), and `lena <bytes>` and Lena as the walls show her
//! (`pms_livinginabox::lena_rgb`). Or `failed <why>`, if the TIFF isn't Lena laid out as hers is.
//!
//! With `--lena` on its command line, it only reads her: it hands back `lena <bytes>` and Lena as the walls show her, and
//! traces nothing. That's for the tracer on the graphics card (pms-novideo-gpu), which isn't sandboxed as strictly as this is
//! (it draws), and so is never given her file.
//!
//! With `--stage` or `--arena` on its command line, it reads nothing from stdin and makes the stage's light or the arena's cube
//! map for P&D's musical (pms-livinginabox's `musical`), where the graphics card couldn't: `progress` lines as above (receivers or
//! texels done as texels, and rays), then `stage <bytes>` and the stage's file, or `arena <bytes>` and the arena's.
#![cfg_attr(not(test), windows_subsystem = "windows")]

use std::fmt::Write as _;
use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// In a build for PGO training, what's been recorded is written every few seconds, and counted afresh: the daemon may end
/// this by killing it, and a killed process writes nothing. The training's profiles are merged as they're written (%m), so
/// each write adds what ran since the one before, and the last, when it ends of itself, the rest.
#[cfg(pms_pgo)]
fn recording() {
    unsafe extern "C" {
        fn __llvm_profile_write_file() -> i32;
        fn __llvm_profile_reset_counters();
    }
    std::thread::spawn(|| {
        loop {
            std::thread::sleep(std::time::Duration::from_secs(5));
            unsafe {
                __llvm_profile_write_file();
                __llvm_profile_reset_counters();
            }
        }
    });
}

/// The stage's light (`stage`), or the arena's cube map, made and handed back as `main` says.
fn musical(stage: bool) {
    use pms_livinginabox::musical;
    let progress = pms_livinginabox::Progress::default();
    let done = AtomicBool::new(false);
    let said = |p: &pms_livinginabox::Progress| format!("progress 0 {} {} 0", p.texels.load(Ordering::Relaxed), p.rays.load(Ordering::Relaxed));
    let threads = if std::env::args().any(|a| a == "--watched") { pms_livinginabox::Effort::watched() } else { pms_livinginabox::Effort::quiet() }.threads;
    let made = std::thread::scope(|scope| {
        scope.spawn(|| {
            while !done.load(Ordering::Acquire) {
                // Nobody's listening: there's no one to make it for.
                if writeln!(std::io::stdout().lock(), "{}", said(&progress)).is_err() {
                    std::process::exit(1);
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        });
        let made = if stage { musical::stage::bake(musical::stage::Numbers::FULL, threads, &progress).map(|s| s.file()) } else { musical::jacket::trace(threads, &progress, &|_, _, _| {}) };
        done.store(true, Ordering::Release);
        made
    });
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{}", said(&progress));
    match made {
        Some(bytes) => {
            let _ = writeln!(out, "{} {}", if stage { "stage" } else { "arena" }, bytes.len());
            let _ = out.write_all(&bytes);
        }
        None => {
            let _ = writeln!(out, "failed it was stopped");
        }
    }
    let _ = out.flush();
}

fn main() {
    // Tried by a version about to be switched to (pms's rehearsal.rs): it's here, and that's all.
    if std::env::args_os().nth(1).is_some_and(|a| a == "--rehearse") {
        std::process::exit(61);
    }
    #[cfg(pms_pgo)]
    recording();
    for (asked, stage) in [("--stage", true), ("--arena", false)] {
        if std::env::args().any(|a| a == asked) {
            musical(stage);
            return;
        }
    }
    let mut tiff = Vec::new();
    // No more than her file is: anything longer isn't her.
    let read = std::io::stdin().lock().take(pms_livinginabox::LENA_BYTES + 1).read_to_end(&mut tiff);
    let mut out = std::io::stdout().lock();
    let lena = match read.map_err(|e| e.to_string()).and_then(|_| pms_livinginabox::lena(&tiff)) {
        Ok(lena) => lena,
        Err(why) => {
            let _ = writeln!(out, "failed {why}");
            std::process::exit(1);
        }
    };
    if std::env::args().any(|a| a == "--lena") {
        let shown = pms_livinginabox::lena_rgb(&lena);
        let _ = writeln!(out, "lena {}", shown.len());
        let _ = out.write_all(&shown);
        let _ = out.flush();
        return;
    }
    drop(out);
    let progress = pms_livinginabox::Progress::default();
    let done = AtomicBool::new(false);
    let said = |p: &pms_livinginabox::Progress| format!("progress {} {} {} {}", p.photons.load(Ordering::Relaxed), p.texels.load(Ordering::Relaxed), p.rays.load(Ordering::Relaxed), p.pixels.load(Ordering::Relaxed));
    let rows = |view: usize, y: usize, row: &[f32]| {
        let mut line = String::with_capacity(16 + row.len() * 2);
        let _ = write!(line, "row {view} {y} ");
        for l in row {
            let _ = write!(line, "{:02x}", pms_livinginabox::cube::code(*l).round() as u8);
        }
        let _ = writeln!(std::io::stdout().lock(), "{line}");
    };
    let traced = std::thread::scope(|scope| {
        scope.spawn(|| {
            while !done.load(Ordering::Acquire) {
                let said = writeln!(std::io::stdout().lock(), "{}", said(&progress));
                // Nobody's listening: there's no one to trace it for.
                if said.is_err() {
                    std::process::exit(1);
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        });
        let effort = if std::env::args().any(|a| a == "--watched") { pms_livinginabox::Effort::watched() } else { pms_livinginabox::Effort::quiet() };
        let traced = pms_livinginabox::render(lena, effort, &progress, &rows);
        done.store(true, Ordering::Release);
        traced
    });
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{}", said(&progress));
    for (what, bytes) in [("room", &traced.room), ("photo", &traced.photo), ("lena", &traced.lena)] {
        let _ = writeln!(out, "{what} {}", bytes.len());
        let _ = out.write_all(bytes);
    }
    let _ = out.flush();
}
