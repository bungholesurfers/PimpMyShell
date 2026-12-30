//! Plays live streams onto screens. Every set's stream at once, in one process, is `pms-twatch --wall` (wall.rs, which has
//! why, and its own lines); what follows is one stream in a process of its own, which is how a stream the engine can't play
//! is played, by Windows' MediaPlayer.
//!
//! One stream onto a screen, with Windows' own media stack: `pms-twatch --screen <mapping> <event> <cap> <floor>`, the
//! screen's two handles handed to it (pms-spawn), the last two as below, which it also starts at. A process of its own so that a stream it can't cope with is nobody else's problem, and so
//! that the daemon stays small.
//!
//! The video never reaches a window. Each frame is scaled on the GPU to a few times the size the screen wants and averaged
//! down to size, on the GPU too where it can be, which keeps a picture this small from shimmering; only what's that size is
//! read back. The audio plays only if it's asked to.
//!
//! The daemon talks to it on stdin, a line at a time, and when stdin closes it stops. First, before anything plays:
//!
//!   proxy <address>       a socks5:// or socks5h:// address, if the video goes through the proxy
//!   player <which>        for trying things out: `mediaplayer`, Windows' MediaPlayer plays it and the engine's never tried;
//!                         `no-engine`, `no-picture` or `stops`, the engine fails that way, and MediaPlayer takes over as it
//!                         would
//!   play <address>        the stream's master playlist, which carries Twitch's token for it
//!
//! both on stdin rather than its command line or environment, where any program could read them. Then, as it plays:
//!
//!   cap <bits a second>   go no higher than this (0: no limit)
//!   floor <bits a second> go no lower, which keeps it off an audio-only rendition
//!   mute <0 or 1>         its sound comes up over a second or so, and goes down in about half of one (fade.rs)
//!   volume <0 to 100>
//!   video <0 or 1>        whether to bother with the picture: with no display to time itself by, Windows' player keeps a CPU thread
//!                         flat out for as long as it's serving frames, taken or not. It keeps playing, sound included, and a few
//!                         seconds after this comes back on so do the frames.
//!   media <0 or 1>        whether it shows in Windows' media controls (the volume flyout, the lock screen, media keys). It starts
//!                         off: left to itself, Windows' player puts itself there, and takes the media keys.
//!   title <words>         what the media controls call it, while it's there
//!   fps <frames a second> at most how many frames a second to take (0: every one there is): those between cost nothing
//!   direct <0 or 1>       whether Explorer is showing the surface it said (`surface`): then frames go there alone
//!
//! and it answers on stdout: `playing <width> <height>`, `buffering`, `rate <bits a second>`, `on <card or processor>` (what decodes it, as
//! that changes: wall.rs), `failed <why>`, `ended`,
//! `fallback <start or picture> <why>` (Windows' Media Engine couldn't start, or showed no picture, so Windows' MediaPlayer
//! plays the stream instead: engine.rs), `fallback stopped <why>` (the engine failed partway through, and it's ended: the
//! daemon starts another, with `player mediaplayer`), and `surface <handle>`: a DirectComposition surface that each frame is presented to as well, straight from the GPU, for the
//! daemon to hand Explorer (0: there's none any more).
//!
//! With a proxy given, nothing goes over the network the way Windows' player would send it: Windows' player is given an HTTP
//! client whose only filter is ours (ByProxy), so every request it makes, the first playlist included, comes here and is made
//! through the proxy, and Windows' own HTTP stack never sees one. Quality changes stay Windows' own, seamless, as without one.

#![cfg_attr(not(test), windows_subsystem = "windows")]

mod abr;
mod engine;
mod fade;
mod feed;
mod frames;
mod hls;
mod net;
mod share;
mod soft;
mod ts;
mod wall;
mod winrt;

use std::io::{BufRead, Write};
use std::sync::{Arc, Mutex};

use pms_screen::Screen;
use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize};

use crate::frames::Frames;

type R<T> = Result<T, String>;

fn say(line: &str) {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{}", net::without_addresses(line));
    let _ = out.flush();
}

fn w(e: windows_core::Error) -> String {
    e.to_string()
}

fn run() -> R<()> {
    net::tally()?;
    // Its screen comes by handle; what's secret (the stream's address, with Twitch's token in it, and the proxy, which can
    // carry a password) comes down stdin, first: `proxy <address>` if there's one, then `play <address>`.
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.as_slice() == ["--wall"] {
        unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.map_err(w)?;
        return wall::run();
    }
    let [flag, mapping, frame, cap, floor] = args.as_slice() else { return Err("usage: pms-twatch --screen <mapping> <event> <cap> <floor>, then `play <url>` on stdin".into()) };
    if flag != "--screen" {
        return Err("usage: pms-twatch --screen <mapping> <event> <cap> <floor>".into());
    }
    let (cap, floor): (u32, u32) = (cap.parse().unwrap_or(0), floor.parse().unwrap_or(0));
    let (mut proxy, mut url, mut engine) = (None, String::new(), true);
    for line in std::io::stdin().lock().lines() {
        let line = line.map_err(|e| format!("stdin: {e}"))?;
        match line.split_once(' ') {
            Some(("proxy", p)) => proxy = Some(p.trim().to_string()).filter(|p| !p.is_empty()),
            // Windows' MediaPlayer, not the engine: for comparing the two. Or the engine failing, one way or the other, for
            // trying what happens then.
            Some(("player", "mediaplayer")) => engine = false,
            Some(("player", p)) => player_told(p.trim()),
            Some(("play", u)) => {
                url = u.trim().to_string();
                break;
            }
            _ => {}
        }
    }
    if url.is_empty() {
        return Err("nothing to play".into());
    }
    unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.map_err(w)?;
    let screen = Screen::from_handles(mapping.parse().map_err(|_| "--screen: a handle's a number")?, frame.parse().map_err(|_| "--screen: a handle's a number")?)?;
    let (device, context) = frames::device()?;
    let frames = Arc::new(Mutex::new(Frames::new(device, context, screen)));
    if engine {
        match engine::play(&url, proxy.as_deref(), cap, floor, frames.clone()) {
            engine::Ended::Played => return Ok(()),
            // Said for the set to show (its light, its remote), as well as logged: it costs the PC more this way.
            engine::Ended::Couldnt(why) => say(&format!("fallback start {why}")),
            engine::Ended::NoPicture(why) => say(&format!("fallback picture {why}")),
        }
    }
    winrt::play(&url, proxy, cap, floor, frames)
}


/// `player <which>`, where it's a way for the engine to fail: for trying what happens then.
fn player_told(which: &str) {
    let fails = match which {
        "no-engine" => 1,
        "no-picture" => 2,
        "stops" => 3,
        "loses" => 4,
        _ => return,
    };
    engine::FAILS.store(fails, std::sync::atomic::Ordering::Relaxed);
}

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

fn main() {
    // Tried by a version about to be switched to (pms's rehearsal.rs): it's here, and that's all.
    if std::env::args_os().nth(1).is_some_and(|a| a == "--rehearse") {
        std::process::exit(61);
    }
    pms_screen::started();
    #[cfg(pms_pgo)]
    recording();
    if let Err(e) = run() {
        say(&format!("failed {e}"));
        std::process::exit(1);
    }
}
