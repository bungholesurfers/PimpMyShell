//! NOVIDEO: the room Jetsung Wang's jacket reflects on P&D (pms-livinginabox), path traced on this PC rather than shipped, since Lena,
//! who hangs on its walls, isn't PimpMyShell's to ship; and its photograph, P&D's RAY SEX ON (money/interview.rs). Until it's traced, the jacket reflects the checks a game shows
//! where a texture's missing (iss/earth.rs's `set_room`).
//!
//! NOVIDEO's window (pms-gui's novideo.rs, `pms-gui --novideo`) asks, once, everybody who hasn't been asked: it comes as soon as
//! there's a TV on the taskbar (15 s into the daemon's run at the soonest), not while the welcome's up, and it takes the
//! foreground; the software update's question waits for it. Yes, and the daemon downloads Lena's TIFF
//! (pms-fetch, as `Use::Downloads`: the Network page says so), checks it's the file it should be (its length and SHA-256), keeps
//! it, and has NOVIDEO's tracer (pms-novideo.exe, sandboxed: the TIFF is a file from the internet) trace the room from it, the
//! window showing how it goes. No, and it's never asked again by itself; closed without an answer, it's asked again the next time
//! the daemon starts.
//!
//! After that, while the room's missing, each time Jetsung's interview starts on a TV somebody may be watching, a notice says so
//! (`nag_due`), and a click on it brings the window back. So does P&D's page of the settings (`ask_daemon`).
//!
//! What's kept, in `%LOCALAPPDATA%\PimpMyShell\novideo`: Lena (`lena_std.tif`), the room as traced (`ROOM`), its photograph
//! (`PHOTO`) and Lena as its walls show her (`SHOWN`), the tracer's all three, and the answer (`ASKED`); and the three as
//! pictures anybody's viewer opens (`PICTURES`), made here of what the tracer handed over. The daemon never reads the TIFF
//! itself: only the tracer, sandboxed, does.
//!
//! The jacket and P&D have what the daemon's handed over for as long as it runs, whatever happens to the files. As it starts, it
//! takes the three as kept, each as long as it should be; with any of them gone or cut short (or a newer room: more in it, or
//! moved, `ROOM` named anew), the room's traced again from Lena, quietly, if she's here, and if she isn't, the jacket has the
//! checks till she is. A picture gone is made again, of what's kept.
//!
//! Once the room's traced, two more jobs for P&D's musical (money/musical), made of the sets alone, nothing from outside: the
//! stage's light, baked (pms-livinginabox's `musical::stage`: its six layers over the box and its probes), and the arena as
//! Jetsung's jacket reflects it after the walls fall, a cube map in the room's form (`musical::jacket`). Each on the graphics
//! card where it can be, the processor where it can't, by the same tracers (`--stage`, `--arena`), the window showing them as a
//! step of their own. Kept as `STAGE` and `ARENA`, with pictures (`MUSICAL_PICTURES`); as the daemon starts with the room traced,
//! either gone or damaged is made again, quietly, unless they've failed lately (`MUSICAL_TRIED`). Till they're here, the
//! musical draws the box unbaked (`stage`, `arena`).

use crate::log;
use crate::net::Use;
use crate::sandbox::Helper;
use pms_livinginabox::musical::jacket;
use pms_livinginabox::musical::stage::{self, Numbers, Stage};
use sha2::{Digest, Sha256};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError, RwLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use windows::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
use windows::Win32::System::Threading::{CreateEventW, EVENT_MODIFY_STATE, INFINITE, OpenEventW, SetEvent, WaitForSingleObject};
use windows::core::w;

pub use pms_livinginabox::cube::unfolded_at;
/// The musical's probes, for the window.
pub use pms_livinginabox::musical::stage::PROBES as STAGE_PROBES;
pub use pms_livinginabox::{BOUNCES_MOST, Effort, LENA_BYTES, LENA_NAME, LENA_PAGE, LENA_PIXELS, LENA_SHA256, LENA_URL, LOOKS, PATHS_A_LOOK, PHOTO_H, PHOTO_PATHS, PHOTO_PATHS_A_ROUND, PHOTO_PIXELS, PHOTO_W, PHOTONS, ROUNDS, SIZE_ACROSS, TEXELS, TRIANGLES, WATCHED_FOR, threads};

/// NOVIDEO's tracers, beside this exe: on the processor (and the reader of her TIFF), and on the graphics card.
pub const TRACER: &str = "pms-novideo.exe";
pub const CARD_TRACER: &str = "pms-novideo-gpu.exe";
/// Whether the graphics card's tracer has failed since the daemon started: the processor traces till it starts again.
static CARD_FAILED: AtomicBool = AtomicBool::new(false);
/// The rounds the graphics card takes at least, as the processor takes `ROUNDS` (pms-livinginabox's gpu.rs).
pub const CARD_ROUNDS: usize = pms_livinginabox::gpu::ROUNDS;
/// The room as traced: named anew whenever pms-livinginabox's room changes, so that one traced before is traced again.
const ROOM: &str = "room-2.dds";
/// The photograph, `PHOTO_W` by `PHOTO_H`, three sRGB bytes a pixel; and Lena as the walls show her, `LENA_PIXELS` across, the
/// same. Named anew with `ROOM`.
const PHOTO: &str = "photo-2.rgb";
const SHOWN: &str = "lena-2.rgb";
/// What they were named before, taken away as the daemon starts: a room traced at half the size, Lena at 32 pixels.
const BEFORE: [&str; 3] = ["room-1.dds", "photo-1.rgb", "lena-1.rgb"];
const PHOTO_BYTES: usize = PHOTO_W * PHOTO_H * 3;
const SHOWN_BYTES: usize = LENA_PIXELS * LENA_PIXELS * 3;
/// What was answered: "yes" or "no".
const ASKED: &str = "asked.txt";
/// The room unfolded (as NOVIDEO's window shows it, four faces across and three down), the photograph, and Lena as the walls
/// show her: PNGs, for looking at.
const PICTURES: [&str; 3] = ["room.png", "photo.png", "lena.png"];
/// The musical's stage, its light as baked (`Stage::file`), and the arena as the jacket reflects it (a cube map as long as
/// `ROOM`): named anew whenever what they're made of changes, so that one made before is made again.
const STAGE: &str = "stage-1.bin";
const ARENA: &str = "arena-1.dds";
/// The stage's layers unfolded, and the arena's map unfolded: PNGs, for looking at.
const MUSICAL_PICTURES: [&str; 2] = ["stage.png", "arena.png"];
/// The musical's jobs failing at the daemon's start, time after time: how many times running, and when last (seconds since
/// 1970). Each failure puts the next try off longer (`backoff`); either made, it's taken away.
const MUSICAL_TRIED: &str = "musical-tried.txt";
/// How long one of the musical's jobs may take before its tracer's ended: many times what either takes on the processor in
/// efficiency mode.
const JOB_DEADLINE: Duration = Duration::from_secs(600);
/// Held while the musical's jobs go on (`musical`): one lot at a time, whoever started them, the daemon as it starts or the
/// window.
static BAKING: Mutex<()> = Mutex::new(());
/// The event the settings set for the window (`ask_daemon`).
const OPEN_EVENT: windows::core::PCWSTR = w!(r"Local\PimpMyShellNovideo");

/// Whether the jacket reflects the room as traced (in this process: it's been handed over).
static TRACED: AtomicBool = AtomicBool::new(false);
/// Whether the window's open, or the work it asked for (or the quiet trace) is going on.
static BUSY: AtomicBool = AtomicBool::new(false);

/// Whether NOVIDEO's window is up, or what it asked for (or the quiet trace) is going on.
pub fn busy() -> bool {
    BUSY.load(Ordering::Acquire)
}
/// The photograph and Lena as the walls show her, as traced, for P&D (`photo`, `lena_shown`). Each trace's are kept for good: a
/// TV's frame may be reading them, and there's one in a long while.
static TOOK: RwLock<Option<(&'static [u8], &'static [u8])>> = RwLock::new(None);

/// The photograph as traced (`PHOTO_W` by `PHOTO_H`, three sRGB bytes a pixel), if it is: P&D's RAY SEX ON.
pub(crate) fn photo() -> Option<&'static [u8]> {
    TOOK.read().unwrap_or_else(PoisonError::into_inner).map(|(p, _)| p)
}

/// Lena as the walls show her (`LENA_PIXELS` across, three sRGB bytes a pixel), if the room's traced: P&D's RAY SEX OFF has her.
pub(crate) fn lena_shown() -> Option<&'static [u8]> {
    TOOK.read().unwrap_or_else(PoisonError::into_inner).map(|(_, l)| l)
}

/// The stage's light and the arena's map, as made, for P&D's musical (`stage`, `arena`). Each kept for good once it's here, as
/// the photograph is.
static MUSICAL: RwLock<(Option<&'static Stage>, Option<&'static [u8]>)> = RwLock::new((None, None));

/// The stage's light, baked, if it is: the box's six layers and its probes, for P&D's musical.
pub(crate) fn stage() -> Option<&'static Stage> {
    MUSICAL.read().unwrap_or_else(PoisonError::into_inner).0
}

/// The arena as Jetsung's jacket reflects it after the walls fall, if it's traced: a cube map in the room's form (its file, as
/// `crate::iss::earth::set_room` takes the room's), its directions stage space's.
pub(crate) fn arena() -> Option<&'static [u8]> {
    MUSICAL.read().unwrap_or_else(PoisonError::into_inner).1
}

/// The room's file, its photograph and Lena as its walls show her, handed over: the jacket reflects the room, and P&D has the
/// rest. Whether the room's file is one.
pub(crate) fn hand_over(room: Vec<u8>, photo: Vec<u8>, shown: Vec<u8>) -> bool {
    if photo.len() != PHOTO_BYTES || shown.len() != SHOWN_BYTES || !crate::iss::earth::set_room(Some(room)) {
        return false;
    }
    *TOOK.write().unwrap_or_else(PoisonError::into_inner) = Some((photo.leak(), shown.leak()));
    TRACED.store(true, Ordering::Release);
    HANDED.fetch_add(1, Ordering::AcqRel);
    true
}

/// How many times the room, or the musical's stage or arena, has been handed over: the studio's told to take them up when it changes.
static HANDED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub(crate) fn handed() -> u64 {
    HANDED.load(Ordering::Acquire)
}

/// In the studio: the room and the musical as the daemon's NOVIDEO keeps them, taken up (at the start, and when the daemon says
/// they've changed). Each is kept for good once it's here, so only what isn't the same as what's here already.
pub(crate) fn take_up_kept() {
    let dir = dir();
    if let Some((room, photo, shown)) = kept(&dir)
        && photo_differs(&photo, &shown)
        && hand_over(room, photo, shown)
    {
        log("NOVIDEO: the studio has the room as traced");
    }
    let (stage, arena) = kept_musical(&dir);
    hand_over_musical(stage, arena);
}

/// Whether `photo` and `shown` aren't what's been handed over already.
fn photo_differs(photo: &[u8], shown: &[u8]) -> bool {
    TOOK.read().unwrap_or_else(PoisonError::into_inner).is_none_or(|(p, s)| p != photo || s != shown)
}

/// What's kept in `dir` of the room as traced: its file, its photograph and Lena as its walls show her, each as long as it should
/// be.
fn kept(dir: &Path) -> Option<(Vec<u8>, Vec<u8>, Vec<u8>)> {
    let read = |name: &str, len: usize| std::fs::read(dir.join(name)).ok().filter(|b| b.len() == len);
    Some((read(ROOM, pms_livinginabox::file_length())?, read(PHOTO, PHOTO_BYTES)?, read(SHOWN, SHOWN_BYTES)?))
}

/// The room as traced, its photograph and Lena as the walls show her, as the PNGs in `dir` (`PICTURES`): every one, or only
/// those that aren't there. Through a part file each, so that one that's there is whole.
fn pictures(dir: &Path, room: &[u8], photo: &[u8], shown: &[u8], every: bool) {
    let s = SIZE_ACROSS;
    for name in PICTURES {
        let path = dir.join(name);
        if !every && path.is_file() {
            continue;
        }
        let (w, h, color, px) = match name {
            "room.png" => match pms_livinginabox::cube::unfolded(room, s) {
                Some(px) => (4 * s, 3 * s, png::ColorType::Rgba, px),
                None => continue,
            },
            "photo.png" => (PHOTO_W, PHOTO_H, png::ColorType::Rgb, photo.to_vec()),
            _ => (LENA_PIXELS, LENA_PIXELS, png::ColorType::Rgb, shown.to_vec()),
        };
        picture(&path, w, h, color, &px);
    }
}

/// A PNG at `path`, `w` by `h`, of `px`: through a part file, so that one that's there is whole.
fn picture(path: &Path, w: usize, h: usize, color: png::ColorType, px: &[u8]) {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let part = path.with_file_name(format!("{name}.part"));
    let made = std::fs::File::create(&part).map_err(|e| e.to_string()).and_then(|file| {
        let mut e = png::Encoder::new(std::io::BufWriter::new(file), w as u32, h as u32);
        e.set_color(color);
        e.set_depth(png::BitDepth::Eight);
        e.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
        e.write_header().and_then(|mut w| w.write_image_data(px).and_then(|()| w.finish())).map_err(|e| e.to_string())
    });
    if let Err(e) = made.and_then(|()| std::fs::rename(&part, path).map_err(|e| e.to_string())) {
        log(format!("NOVIDEO: couldn't make {name}: {e}"));
        let _ = std::fs::remove_file(&part);
    }
}

/// What's kept in `dir` of the musical: the stage's light, if it's whole and of this bake (`Stage::read`); the arena's map, if
/// it's whole.
fn kept_musical(dir: &Path) -> (Option<Stage>, Option<Vec<u8>>) {
    let stage = std::fs::read(dir.join(STAGE)).ok().and_then(|b| Stage::read(&b));
    let arena = std::fs::read(dir.join(ARENA)).ok().filter(|b| jacket::is_whole(b));
    (stage, arena)
}

/// The stage's layers and the arena's map as the PNGs in `dir` (`MUSICAL_PICTURES`), of those that are here: every one, or only
/// those that aren't there.
fn musical_pictures(dir: &Path, stage: Option<&Stage>, arena: Option<&[u8]>, every: bool) {
    let path = |name: &str| Some(dir.join(name)).filter(|p| every || !p.is_file());
    if let (Some(stage), Some(path)) = (stage, path(MUSICAL_PICTURES[0])) {
        let (w, h, px) = stage.picture();
        picture(&path, w, h, png::ColorType::Rgba, &px);
    }
    if let (Some(px), Some(path)) = (arena.and_then(|a| pms_livinginabox::cube::unfolded(a, SIZE_ACROSS)), path(MUSICAL_PICTURES[1])) {
        picture(&path, 4 * SIZE_ACROSS, 3 * SIZE_ACROSS, png::ColorType::Rgba, &px);
    }
}

/// The musical's stage and arena handed over, as they're here: each kept for good, so only one that isn't the same as what's
/// been handed over already.
fn hand_over_musical(stage: Option<Stage>, arena: Option<Vec<u8>>) {
    let mut m = MUSICAL.write().unwrap_or_else(PoisonError::into_inner);
    if let Some(s) = stage.filter(|s| m.0 != Some(s)) {
        m.0 = Some(Box::leak(Box::new(s)));
        HANDED.fetch_add(1, Ordering::AcqRel);
    }
    if let Some(a) = arena.filter(|a| jacket::is_whole(a) && m.1 != Some(&a[..])) {
        m.1 = Some(a.leak());
        HANDED.fetch_add(1, Ordering::AcqRel);
    }
}

/// Where NOVIDEO keeps what it keeps. An instrumented build (PGO training) keeps it where the training says (PMS_NOVIDEO_DIR), and
/// leaves yours alone.
pub fn dir() -> PathBuf {
    #[cfg(pms_pgo)]
    if let Some(dir) = std::env::var_os("PMS_NOVIDEO_DIR") {
        return PathBuf::from(dir);
    }
    pms_tap::data_dir().join("novideo")
}

/// What there is of it on this PC, for the settings.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Status {
    /// The room's traced, when.
    Traced(Option<SystemTime>),
    /// Lena's here, the room isn't (yet).
    Lena,
    /// Neither.
    Missing,
}

/// What there is of it on this PC, as its files say.
pub fn status() -> Status {
    status_in(&dir())
}

/// What there is of it in `dir`: the room traced only if all three of what's kept of it are there and whole, as the daemon takes
/// them as it starts (`kept`).
fn status_in(dir: &Path) -> Status {
    let len = |name: &str| std::fs::metadata(dir.join(name)).ok().map(|m| m.len());
    let whole = len(PHOTO) == Some(PHOTO_BYTES as u64) && len(SHOWN) == Some(SHOWN_BYTES as u64);
    match std::fs::metadata(dir.join(ROOM)) {
        Ok(m) if whole && m.len() == pms_livinginabox::file_length() as u64 => Status::Traced(m.modified().ok()),
        _ if std::fs::read(dir.join(LENA_NAME)).is_ok_and(|b| is_lena(&b)) => Status::Lena,
        _ => Status::Missing,
    }
}

/// Whether it's been answered, yes or no.
pub fn asked() -> bool {
    dir().join(ASKED).is_file()
}

/// Whether the jacket reflects the missing texture here.
pub fn missing() -> bool {
    !TRACED.load(Ordering::Acquire)
}

/// Whether Jetsung's interview starting should say the texture's missing: it is, it's been asked about (till then, the window
/// comes by itself), and the window isn't up.
pub fn nag_due() -> bool {
    missing() && asked() && !BUSY.load(Ordering::Acquire)
}

/// At the daemon's start: the room as it was traced, handed over, if it was; if not, and Lena's here, traced again from her,
/// quietly (a newer room). And the settings listened to, for the window (`ask_daemon`). On threads of their own.
pub fn start() {
    let _ = std::thread::Builder::new().name("novideo".into()).spawn(|| {
        for name in BEFORE {
            let _ = std::fs::remove_file(dir().join(name));
        }
        if let Some((room, photo, shown)) = kept(&dir()) {
            pictures(&dir(), &room, &photo, &shown, false);
            if hand_over(room, photo, shown) {
                log("NOVIDEO: Jetsung's jacket reflects the room as traced");
                musical_at_start();
                return;
            }
            log("NOVIDEO: the room as traced isn't one; it's traced again if Lena's here");
        }
        let Some(tiff) = std::fs::read(dir().join(LENA_NAME)).ok().filter(|b| is_lena(b)) else { return };
        if BUSY.swap(true, Ordering::AcqRel) {
            return;
        }
        log("NOVIDEO: Lena's here and the room isn't: tracing it");
        match traced(&tiff, &|_| {}, Instant::now(), false) {
            Ok(_) => musical(&|_| {}, Instant::now(), false),
            Err(why) => log(format!("NOVIDEO: the room wasn't traced: {why}")),
        }
        BUSY.store(false, Ordering::Release);
    });
    let _ = std::thread::Builder::new().name("novideo asked".into()).spawn(|| {
        let Ok(event) = (unsafe { CreateEventW(None, false, false, OPEN_EVENT) }) else { return };
        while unsafe { WaitForSingleObject(event, INFINITE) } == WAIT_OBJECT_0 {
            open("from the settings");
        }
    });
}

/// Asks the daemon for NOVIDEO's window (the settings' P&D page).
pub fn ask_daemon() -> Result<(), String> {
    let ev = unsafe { OpenEventW(EVENT_MODIFY_STATE, false, OPEN_EVENT) }.map_err(|_| "no daemon running, or one too old for NOVIDEO".to_string())?;
    let r = unsafe { SetEvent(ev) }.map_err(|e| e.to_string());
    unsafe { CloseHandle(ev) }.ok();
    r
}

/// NOVIDEO's window, unless it's up already, or what it started is going on: `why`, for the log.
pub fn open(why: &str) {
    if BUSY.swap(true, Ordering::AcqRel) {
        return;
    }
    log(format!("NOVIDEO: its window, {why}"));
    let started = std::thread::Builder::new().name("novideo window".into()).spawn(|| {
        if let Err(e) = window() {
            log(format!("NOVIDEO: its window: {e}"));
        }
        BUSY.store(false, Ordering::Release);
    });
    if started.is_err() {
        BUSY.store(false, Ordering::Release);
    }
}

/// The window, its answers, and the work a yes asks for, till it's closed.
fn window() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?.with_file_name("pms-gui.exe");
    if !exe.is_file() {
        return Err("pms-gui.exe isn't there".into());
    }
    // Lena here already (she was said yes to, and downloaded): nothing to ask; the window opens on her being checked, and the
    // room's traced from her straight away.
    let here = std::fs::read(dir().join(LENA_NAME)).ok().is_some_and(|b| is_lena(&b));
    let mut command = std::process::Command::new(exe);
    command.args(["--novideo", "--language", crate::lang::language().code]).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped());
    if here {
        command.arg("--lena-here");
    }
    let mut child = pms_spawn::apart(|| command.spawn()).map_err(|e| e.to_string())?;
    crate::tray::tie_question(&child);
    let to = Arc::new(Mutex::new(child.stdin.take()));
    let say = |line: &str| {
        let mut to = to.lock().unwrap_or_else(PoisonError::into_inner);
        // A window that's gone hears nothing more: the work goes on without it.
        if let Some(w) = to.as_mut()
            && writeln!(w, "{line}").and_then(|()| w.flush()).is_err()
        {
            *to = None;
        }
    };
    let from = BufReader::new(child.stdout.take().ok_or("no pipe from the window")?);
    let mut answered = false;
    if here {
        answered = true;
        if !asked() {
            keep_answer("yes");
        }
        log("NOVIDEO: Lena's here: tracing without asking");
        work(&say);
    }
    for line in from.lines() {
        let Ok(line) = line else { break };
        match line.split_whitespace().next() {
            Some("yes") => {
                answered = true;
                keep_answer("yes");
                log(format!("NOVIDEO: yes ({})", line.trim()));
                work(&say);
            }
            Some("retry") => {
                work(&say);
            }
            Some("no") => {
                answered = true;
                keep_answer("no");
                log("NOVIDEO: no; the jacket keeps reflecting the missing texture");
            }
            _ => {}
        }
    }
    if !answered && !asked() {
        log("NOVIDEO: its window was closed without an answer; it asks again next time");
    }
    let _ = child.wait();
    Ok(())
}

fn keep_answer(answer: &str) {
    let dir = dir();
    if let Err(e) = std::fs::create_dir_all(&dir).and_then(|()| std::fs::write(dir.join(ASKED), answer)) {
        log(format!("NOVIDEO: couldn't keep the answer: {e}"));
    }
}

/// Lena downloaded (or as kept) and the room traced from her, telling the window how it goes. Whether it was.
fn work(say: &dyn Fn(&str)) -> bool {
    let started = Instant::now();
    match fetched(say).and_then(|tiff| traced(&tiff, say, started, true)) {
        Ok(rays) => {
            // The room's time, for the window's figures: the musical's are its own.
            let ms = started.elapsed().as_millis();
            musical(say, started, true);
            say(&format!("done {ms} {rays}"));
            true
        }
        Err(why) => {
            log(format!("NOVIDEO: {why}"));
            say(&format!("failed {why}"));
            false
        }
    }
}

/// Whether `b` is Lena's file, to the byte. An instrumented build (PGO training, which stays offline) takes a stand-in too, laid
/// out as hers and as long: the tracers do the same work whatever's on the walls.
fn is_lena(b: &[u8]) -> bool {
    b.len() as u64 == LENA_BYTES && (sha256(b) == LENA_SHA256 || cfg!(pms_pgo) && pms_livinginabox::lena(b).is_ok())
}

fn sha256(b: &[u8]) -> String {
    Sha256::digest(b).iter().map(|x| format!("{x:02x}")).collect()
}

/// Lena's TIFF: as kept, if it's here and is hers; downloaded, checked, and kept, if not.
fn fetched(say: &dyn Fn(&str)) -> Result<Vec<u8>, String> {
    let path = dir().join(LENA_NAME);
    if let Some(kept) = std::fs::read(&path).ok().filter(|b| is_lena(b)) {
        say(&format!("download {LENA_BYTES} {LENA_BYTES}"));
        return Ok(kept);
    }
    say(&format!("download 0 {LENA_BYTES}"));
    log(format!("NOVIDEO: downloading {LENA_NAME} from the Internet Archive"));
    let got = crate::fetch::download(Use::Downloads, LENA_URL, LENA_BYTES, 3, &|got, of| say(&format!("download {got} {of}")))?;
    if got.status != 200 {
        return Err(format!("the Internet Archive answered HTTP {}", got.status));
    }
    say("check");
    if !is_lena(&got.body) {
        return Err(format!("what came isn't {LENA_NAME}: {} bytes, SHA-256 {}", got.body.len(), sha256(&got.body)));
    }
    let dir = dir();
    let part = dir.join(format!("{LENA_NAME}.part"));
    std::fs::create_dir_all(&dir).and_then(|()| std::fs::write(&part, &got.body)).and_then(|()| std::fs::rename(&part, &path)).map_err(|e| format!("couldn't keep {LENA_NAME}: {e}"))?;
    Ok(got.body)
}

/// The room traced from `tiff`, kept, and handed over, telling the window how it goes (`started` is when the work began, for its
/// clock). How many rays it took. `watched`, with the window up: at full speed, never in efficiency mode, whatever the settings
/// say of helpers. Not, quietly as the daemon starts: as the settings say.
///
/// On the graphics card if there's one to trace on (`CARD_TRACER`), given Lena as the walls show her, which the TIFF's reader
/// (`TRACER --lena`) hands over: it's never given her file. On the processor (`TRACER`) if there's no card, or if the card's
/// tracer has failed since the daemon started (`CARD_FAILED`), or if everything's drawn on the processor (PMS_SOLID=cpu): the
/// window's told which (`device`).
fn traced(tiff: &[u8], say: &dyn Fn(&str), started: Instant, watched: bool) -> Result<u64, String> {
    let took = 'took: {
        if !CARD_FAILED.load(Ordering::Acquire) && !pms_draw::gpu::forced_cpu() && crate::parts::path(CARD_TRACER).is_some_and(|p| p.is_file()) {
            // Her file's read the same whichever traces it: what fails here would fail on the processor too.
            let Ran::Shown(shown) = run(Tracer::Reader, tiff, say, started, watched)? else { return Err("the TIFF's reader handed back no Lena".into()) };
            match run(Tracer::Card, &shown, say, started, watched) {
                Ok(Ran::Took(took)) => break 'took took,
                Ok(Ran::Unable(why)) => log(format!("NOVIDEO: no graphics card to trace on ({why}): tracing on the processor")),
                Ok(Ran::Shown(_)) => log("NOVIDEO: the graphics card's tracer handed back nothing traced: tracing on the processor"),
                Err(why) => {
                    CARD_FAILED.store(true, Ordering::Release);
                    log(format!("NOVIDEO: the graphics card's trace failed ({why}): tracing on the processor, and on it till the daemon starts again"));
                }
            }
        }
        let effort = if watched { Effort::watched() } else { Effort::quiet() };
        say(&format!("device processor {}", effort.threads));
        match run(Tracer::Processor, tiff, say, started, watched)? {
            Ran::Took(took) => took,
            _ => return Err("the tracer handed back nothing traced".into()),
        }
    };
    let Took { room, photo, shown, rays, on } = took;
    let dir = dir();
    for (name, bytes) in [(ROOM, &room), (PHOTO, &photo), (SHOWN, &shown)] {
        let part = dir.join(format!("{name}.part"));
        if let Err(e) = std::fs::create_dir_all(&dir).and_then(|()| std::fs::write(&part, bytes)).and_then(|()| std::fs::rename(&part, dir.join(name))) {
            log(format!("NOVIDEO: couldn't keep {name} as traced ({e}): it's traced again next time"));
        }
    }
    pictures(&dir, &room, &photo, &shown, true);
    if !hand_over(room, photo, shown) {
        return Err("the room as traced isn't one".into());
    }
    log(format!("NOVIDEO: the room's traced {on}, in {:.1} s, {:.1} M rays: Jetsung's jacket reflects it", started.elapsed().as_secs_f64(), rays as f64 / 1e6));
    Ok(rays)
}

/// NOVIDEO's tracers: the TIFF's reader (`TRACER --lena`), the graphics card's (`CARD_TRACER`), and the processor's (`TRACER`).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Tracer {
    Reader,
    Card,
    Processor,
}

/// What a tracer handed back: the room traced (`Took`), Lena as the walls show her (the reader's), or that there's no card to
/// trace on (the card's, and why).
enum Ran {
    Took(Took),
    Shown(Vec<u8>),
    Unable(String),
}

/// The room's file, its photograph and Lena as its walls show her, as a tracer handed them over; the rays it took, and what
/// traced it, for the log.
struct Took {
    room: Vec<u8>,
    photo: Vec<u8>,
    shown: Vec<u8>,
    rays: u64,
    on: &'static str,
}

/// `tracer` given `input` (her TIFF, or Lena as the walls show her), sandboxed as the settings say, and what it hands back,
/// telling the window how it goes. The card's has the same container as the others, but as an AppContainer, not an LPAC, and
/// with win32k: it draws, and the card's Vulkan driver doesn't load in an LPAC.
fn run(tracer: Tracer, input: &[u8], say: &dyn Fn(&str), started: Instant, watched: bool) -> Result<Ran, String> {
    let file = if tracer == Tracer::Card { CARD_TRACER } else { TRACER };
    let Some(exe) = crate::parts::path(file).filter(|p| p.is_file()) else {
        crate::parts::found_missing(file);
        return Err(format!("{file} isn't there"));
    };
    let sandboxed = crate::sandbox::wanted(Helper::Novideo);
    let container = if sandboxed {
        let made = crate::sandbox::container(Helper::Novideo, &[], false);
        crate::sandbox::said(Helper::Novideo, made.as_ref().err().map_or("", String::as_str));
        let mut made = made?;
        made.lpac &= tracer != Tracer::Card;
        Some(made)
    } else {
        None
    };
    let mitigations = if sandboxed && tracer != Tracer::Card { pms_spawn::mitigate::USUAL | pms_spawn::mitigate::NO_WIN32K } else { pms_spawn::mitigate::USUAL };
    let args: &[&str] = match tracer {
        Tracer::Reader => &["--lena"],
        _ if watched => &["--watched"],
        _ => &[],
    };
    let command = pms_spawn::Command::new(exe).args(args).stdin(pms_spawn::Stdio::Piped).stdout(pms_spawn::Stdio::Piped).mitigations(mitigations).power(if watched { pms_spawn::power::FULL_SPEED } else { crate::efficiency::flags(crate::efficiency::Part::Helpers) }).ends_with_parent(true);
    let mut child = match container {
        Some(c) => command.container(c),
        None => command,
    }
    .spawn()?;
    let (Some(mut to), Some(from)) = (child.stdin.take(), child.stdout.take()) else { return Err("the tracer: no pipes".into()) };
    // All of it, then nothing more: it reads to the end before it starts.
    let written = to.write_all(input);
    drop(to);
    written.map_err(|e| format!("the tracer: {e}"))?;
    let mut from = BufReader::new(from);
    let mut rays = 0u64;
    let mut on = "on the processor";
    let mut raced: Option<(u64, u64, u64)> = None;
    let (mut room, mut photo, mut shown) = (None, None, None);
    while shown.is_none() || (tracer != Tracer::Reader && (room.is_none() || photo.is_none())) {
        let mut line = String::new();
        if from.read_line(&mut line).map_err(|e| format!("the tracer: {e}"))? == 0 {
            return Err("the tracer ended before it was done".into());
        }
        let mut words = line.split_whitespace();
        let word = words.next();
        // What follows a file's line is the file, as long as it says, and as long as such a file is.
        let (to, len) = match word {
            Some("room") => (&mut room, pms_livinginabox::file_length()),
            Some("photo") => (&mut photo, PHOTO_BYTES),
            Some("lena") => (&mut shown, SHOWN_BYTES),
            Some("progress") => {
                let n: Vec<u64> = words.filter_map(|w| w.parse().ok()).collect();
                if let [photons, texels, r, pixels] = n[..] {
                    rays = r;
                    say(&format!("trace {photons} {texels} {r} {} {pixels}", started.elapsed().as_millis()));
                }
                continue;
            }
            Some("row") => {
                if is_row(&line) {
                    say(line.trim_end());
                }
                continue;
            }
            Some("device") if tracer == Tracer::Card => {
                // Its kind, its maker (whether it's NVIDIA's), and the card's name as its driver gives it, for the window only
                // (never the log).
                let kind = if words.next() == Some("query") { "query" } else { "compute" };
                let maker = if words.next() == Some("nvidia") { "nvidia" } else { "other" };
                on = "on the graphics card";
                let name: String = words.collect::<Vec<_>>().join(" ").chars().filter(|c| !c.is_control()).take(80).collect();
                say(&format!("device {kind} {maker} {name}"));
                continue;
            }
            Some("cores") if tracer == Tracer::Card => {
                // Its ray tracing cores proved, or not (pms-novideo-gpu's `probe`): whether they trace, and the numbers, passed on.
                let used = words.next() == Some("yes");
                let n: Vec<u64> = words.filter_map(|w| w.parse().ok()).collect();
                if let [cores, tree, rays, cores_met, tree_met, room_cores, room_tree] = n[..] {
                    say(&format!("cores {} {cores} {tree} {rays} {cores_met} {tree_met} {room_cores} {room_tree}", if used { "yes" } else { "no" }));
                    log(format!("NOVIDEO: the graphics card's ray tracing cores met the teapot {:.1}x and the room {:.1}x as fast as its shaders did{}", tree as f64 / cores.max(1) as f64, room_tree as f64 / room_cores.max(1) as f64, if used { "" } else { ": not proven, so they don't trace" }));
                }
                if used {
                    on = "on the graphics card's ray tracing cores";
                }
                continue;
            }
            Some("race") if tracer == Tracer::Card => {
                // The processor racing the card (pms-novideo-gpu's `race`): six numbers, passed on as numbers.
                let n: Vec<u64> = words.filter_map(|w| w.parse().ok()).collect();
                if let [ms, card, cpu, texels, pixels, threads] = n[..] {
                    say(&format!("race {ms} {card} {cpu} {texels} {pixels} {threads}"));
                    raced = Some((ms, card, cpu));
                }
                continue;
            }
            Some("unable") if tracer == Tracer::Card => {
                let _ = child.wait();
                return Ok(Ran::Unable(line.trim_start().trim_start_matches("unable").trim().to_string()));
            }
            Some("failed") => return Err(format!("the tracer: {}", line.trim_start_matches("failed").trim())),
            _ => continue,
        };
        let n: usize = words.next().and_then(|w| w.parse().ok()).ok_or("the tracer: a file of no length")?;
        if n != len {
            return Err(format!("the tracer: a {} of {n} bytes", word.unwrap_or_default()));
        }
        let mut file = vec![0; n];
        from.read_exact(&mut file).map_err(|e| format!("the tracer: {e}"))?;
        *to = Some(file);
    }
    let _ = child.wait();
    match (room, photo, shown) {
        (_, _, Some(shown)) if tracer == Tracer::Reader => Ok(Ran::Shown(shown)),
        (Some(room), Some(photo), Some(shown)) => {
            if let Some((ms, card, cpu)) = raced.filter(|r| r.0 > 0 && r.2 > 0) {
                log(format!("NOVIDEO: the processor raced the graphics card for {:.1} s: {:.0} M rays a second to its {:.0} M", ms as f64 / 1e3, cpu as f64 / ms as f64 / 1e3, card as f64 / ms as f64 / 1e3));
            }
            Ok(Ran::Took(Took { room, photo, shown, rays, on }))
        }
        _ => Err("the tracer: not all of it".into()),
    }
}

/// The musical's two jobs: the stage's light and the arena's map.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Job {
    Stage,
    Arena,
}

impl Job {
    /// Its name, as the tracers and the window say it.
    fn word(self) -> &'static str {
        match self {
            Job::Stage => "stage",
            Job::Arena => "arena",
        }
    }

    /// How much there is of it, as its tracer counts it (`progress`'s texels).
    fn work(self) -> u64 {
        match self {
            Job::Stage => stage::work(Numbers::FULL),
            Job::Arena => jacket::work(),
        }
    }

    /// Whether `bytes` are what it makes.
    fn whole(self, bytes: &[u8]) -> bool {
        match self {
            Job::Stage => Stage::read(bytes).is_some(),
            Job::Arena => jacket::is_whole(bytes),
        }
    }
}

/// The musical's stage and arena: each, unless it's kept whole, made (on the graphics card if it can be, as the room is, on the
/// processor if not), kept, and handed over; each kept already, handed over as it is. The window's told how it goes, as `musical
/// <job> <done> <of> <rays> <ms since started>` and what makes it as `musical-on <processor threads, or card maker name>`. What
/// fails is logged and made again the next time the daemon starts: the room's done whatever comes of these.
fn musical(say: &dyn Fn(&str), started: Instant, watched: bool) {
    let _one = BAKING.lock().unwrap_or_else(PoisonError::into_inner);
    let dir = dir();
    let (kept_stage, kept_arena) = kept_musical(&dir);
    musical_pictures(&dir, kept_stage.as_ref(), kept_arena.as_deref(), false);
    // `job` made and kept, unless it's kept already: what was made.
    let make = |job: Job, kept: bool| -> Option<Vec<u8>> {
        if kept {
            say(&format!("musical {} {} {} 0 {}", job.word(), job.work(), job.work(), started.elapsed().as_millis()));
            return None;
        }
        let began = Instant::now();
        let (bytes, rays, on) = made(job, say, started, watched).map_err(|why| log(format!("NOVIDEO: the musical's {} wasn't made: {why}", job.word()))).ok()?;
        let name = if job == Job::Stage { STAGE } else { ARENA };
        let part = dir.join(format!("{name}.part"));
        if let Err(e) = std::fs::create_dir_all(&dir).and_then(|()| std::fs::write(&part, &bytes)).and_then(|()| std::fs::rename(&part, dir.join(name))) {
            log(format!("NOVIDEO: couldn't keep {name} ({e}): it's made again next time"));
        }
        log(format!("NOVIDEO: the musical's {} is made {on}, in {:.1} s, {:.1} M rays", job.word(), began.elapsed().as_secs_f64(), rays as f64 / 1e6));
        Some(bytes)
    };
    let stage = make(Job::Stage, kept_stage.is_some()).and_then(|b| Stage::read(&b));
    let arena = make(Job::Arena, kept_arena.is_some());
    musical_pictures(&dir, stage.as_ref(), arena.as_deref(), true);
    let (stage, arena) = (stage.or(kept_stage), arena.or(kept_arena));
    tried(&dir, stage.is_some() && arena.is_some());
    hand_over_musical(stage, arena);
}

/// The musical's jobs as the daemon starts, the room traced: what's kept handed over, and what isn't made, quietly, on this
/// thread, unless they've failed lately (`backoff`): then they wait, and the window (or a later start) makes them.
fn musical_at_start() {
    let dir = dir();
    if let (Some(stage), Some(arena)) = kept_musical(&dir) {
        musical_pictures(&dir, Some(&stage), Some(&arena), false);
        hand_over_musical(Some(stage), Some(arena));
        return;
    }
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    if let Some((failures, wait)) = backoff(&std::fs::read_to_string(dir.join(MUSICAL_TRIED)).unwrap_or_default(), now) {
        log(format!("NOVIDEO: the musical's stage or arena failed {failures} times running: not tried again for {:.1} h", wait as f64 / 3600.0));
        let (stage, arena) = kept_musical(&dir);
        hand_over_musical(stage, arena);
        return;
    }
    log("NOVIDEO: the musical's stage or arena isn't made: making it");
    musical(&|_| {}, Instant::now(), false);
}

/// Whether to put off trying the musical's jobs again, by what `MUSICAL_TRIED` says (`kept`) at `now` (seconds since 1970): how
/// many times they've failed running, and how much longer to wait (seconds), if it's to be put off. An hour after the first
/// failure, twice as long after each one more, a week at most.
fn backoff(kept: &str, now: u64) -> Option<(u32, u64)> {
    let mut words = kept.split_whitespace().map(|w| w.parse::<u64>().ok());
    let (Some(Some(failures)), Some(Some(when))) = (words.next(), words.next()) else { return None };
    let failures = u32::try_from(failures).ok().filter(|f| *f > 0)?;
    let put_off = (3600u64 << (failures - 1).min(16)).min(7 * 24 * 3600);
    let since = now.saturating_sub(when);
    (since < put_off).then_some((failures, put_off - since))
}

/// The musical's jobs `made` (both here) or not: `MUSICAL_TRIED` taken away, or one more failure kept in it.
fn tried(dir: &Path, made: bool) {
    let path = dir.join(MUSICAL_TRIED);
    if made {
        let _ = std::fs::remove_file(&path);
        return;
    }
    let failures = std::fs::read_to_string(&path).ok().and_then(|s| s.split_whitespace().next().and_then(|w| w.parse::<u32>().ok())).unwrap_or(0);
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    if let Err(e) = std::fs::create_dir_all(dir).and_then(|()| std::fs::write(&path, format!("{} {now}", failures.saturating_add(1)))) {
        log(format!("NOVIDEO: couldn't keep {MUSICAL_TRIED}: {e}"));
    }
}

/// `job` made: on the graphics card unless there's none, or its tracer's failed since the daemon started (or everything's drawn on
/// the processor); on the processor if not. Its file, the rays it took, and what made it, for the log.
fn made(job: Job, say: &dyn Fn(&str), started: Instant, watched: bool) -> Result<(Vec<u8>, u64, &'static str), String> {
    if !CARD_FAILED.load(Ordering::Acquire) && !pms_draw::gpu::forced_cpu() && crate::parts::path(CARD_TRACER).is_some_and(|p| p.is_file()) {
        match run_musical(job, Tracer::Card, say, started, watched) {
            Ok(Some((bytes, rays))) => return Ok((bytes, rays, "on the graphics card")),
            Ok(None) => log(format!("NOVIDEO: no graphics card for the musical's {}: on the processor", job.word())),
            Err(why) => {
                CARD_FAILED.store(true, Ordering::Release);
                log(format!("NOVIDEO: the graphics card failed the musical's {} ({why}): on the processor, and on it till the daemon starts again", job.word()));
            }
        }
    }
    let effort = if watched { Effort::watched() } else { Effort::quiet() };
    say(&format!("musical-on processor {}", effort.threads));
    let (bytes, rays) = run_musical(job, Tracer::Processor, say, started, watched)?.ok_or("the processor's tracer was unable")?;
    Ok((bytes, rays, "on the processor"))
}

/// `tracer` (the card's or the processor's) making `job`, sandboxed as the room's tracing is, given nothing: its file and the
/// rays it took; None if there's no card to make it on.
fn run_musical(job: Job, tracer: Tracer, say: &dyn Fn(&str), started: Instant, watched: bool) -> Result<Option<(Vec<u8>, u64)>, String> {
    let file = if tracer == Tracer::Card { CARD_TRACER } else { TRACER };
    let Some(exe) = crate::parts::path(file).filter(|p| p.is_file()) else {
        crate::parts::found_missing(file);
        return Err(format!("{file} isn't there"));
    };
    let sandboxed = crate::sandbox::wanted(Helper::Novideo);
    let container = if sandboxed {
        let made = crate::sandbox::container(Helper::Novideo, &[], false);
        crate::sandbox::said(Helper::Novideo, made.as_ref().err().map_or("", String::as_str));
        let mut made = made?;
        made.lpac &= tracer != Tracer::Card;
        Some(made)
    } else {
        None
    };
    let mitigations = if sandboxed && tracer != Tracer::Card { pms_spawn::mitigate::USUAL | pms_spawn::mitigate::NO_WIN32K } else { pms_spawn::mitigate::USUAL };
    let asked = format!("--{}", job.word());
    let args: Vec<&str> = if watched { vec![&asked, "--watched"] } else { vec![&asked] };
    let command = pms_spawn::Command::new(exe).args(&args).stdin(pms_spawn::Stdio::Null).stdout(pms_spawn::Stdio::Piped).mitigations(mitigations).power(if watched { pms_spawn::power::FULL_SPEED } else { crate::efficiency::flags(crate::efficiency::Part::Helpers) }).ends_with_parent(true);
    let mut child = match container {
        Some(c) => command.container(c),
        None => command,
    }
    .spawn()?;
    let from = child.stdout.take().ok_or("the tracer: no pipe")?;
    // Ended if it's still at it at `JOB_DEADLINE`: then what it says ends, and so does reading it.
    let child = Mutex::new(child);
    let late = AtomicBool::new(false);
    let (finished, watching) = std::sync::mpsc::channel::<()>();
    let read = std::thread::scope(|scope| {
        let (late, child) = (&late, &child);
        scope.spawn(move || {
            if let Err(std::sync::mpsc::RecvTimeoutError::Timeout) = watching.recv_timeout(JOB_DEADLINE) {
                late.store(true, Ordering::Release);
                child.lock().unwrap_or_else(PoisonError::into_inner).kill();
            }
        });
        let read = read_musical(job, tracer, BufReader::new(from), say, started);
        drop(finished);
        read
    });
    let mut child = child.into_inner().unwrap_or_else(PoisonError::into_inner);
    if child.wait_timeout(Duration::from_secs(5)).is_none() {
        child.kill();
    }
    if late.load(Ordering::Acquire) {
        return Err(format!("the tracer took longer than {} minutes", JOB_DEADLINE.as_secs() / 60));
    }
    read
}

/// What `tracer` says making `job`, read from `from` till it's handed it over: its file and the rays it took; None if there's no
/// card to make it on.
fn read_musical(job: Job, tracer: Tracer, mut from: impl BufRead, say: &dyn Fn(&str), started: Instant) -> Result<Option<(Vec<u8>, u64)>, String> {
    let mut rays = 0u64;
    loop {
        let mut line = String::new();
        if from.read_line(&mut line).map_err(|e| format!("the tracer: {e}"))? == 0 {
            return Err("the tracer ended before it was done".into());
        }
        let mut words = line.split_whitespace();
        match words.next() {
            Some("progress") => {
                let n: Vec<u64> = words.filter_map(|w| w.parse().ok()).collect();
                if let [_, done, r, _] = n[..] {
                    rays = r;
                    say(&format!("musical {} {done} {} {r} {}", job.word(), job.work(), started.elapsed().as_millis()));
                }
            }
            Some("device") if tracer == Tracer::Card => {
                // Its maker and its name as its driver gives it, for the window only (never the log).
                let _kind = words.next();
                let maker = if words.next() == Some("nvidia") { "nvidia" } else { "other" };
                let name: String = words.collect::<Vec<_>>().join(" ").chars().filter(|c| !c.is_control()).take(80).collect();
                say(&format!("musical-on card {maker} {name}"));
            }
            Some("unable") if tracer == Tracer::Card => return Ok(None),
            Some("failed") => return Err(format!("the tracer: {}", line.trim_start_matches("failed").trim())),
            Some(word) if word == job.word() => {
                let n: usize = words.next().and_then(|w| w.parse().ok()).ok_or("the tracer: a file of no length")?;
                // No bigger than such a file is, about: a stage's grows with the sets, an arena's is the room's length.
                if n > 64 << 20 {
                    return Err(format!("the tracer: a {} of {n} bytes", job.word()));
                }
                let mut bytes = vec![0; n];
                from.read_exact(&mut bytes).map_err(|e| format!("the tracer: {e}"))?;
                if !job.whole(&bytes) {
                    return Err(format!("the tracer: its {} isn't one", job.word()));
                }
                return Ok(Some((bytes, rays)));
            }
            _ => {}
        }
    }
}

/// Whether `line` is a row of the tracer's as the window takes them: `row`, a face of the cube map (0 to 5) or the photograph
/// (6), a row of it, and its pixels in hex, as many as it has across.
fn is_row(line: &str) -> bool {
    let w: Vec<&str> = line.split_whitespace().collect();
    let (Some(view), Some(y)) = (w.get(1).and_then(|v| v.parse::<usize>().ok()), w.get(2).and_then(|v| v.parse::<usize>().ok())) else { return false };
    let (across, down) = if view == 6 { (PHOTO_W, PHOTO_H) } else { (SIZE_ACROSS, SIZE_ACROSS) };
    w.len() == 4 && view <= 6 && y < down && w[3].len() == across * 6 && w[3].bytes().all(|b| b.is_ascii_hexdigit())
}

/// NOVIDEO's mark, `h` pixels tall, for its window, in its maker's manner of today (the eye green out of the square, cut out of
/// it in it): how wide, and its pixels, BGRA, premultiplied, transparent where it's cut.
pub fn mark(h: usize) -> (usize, Vec<u8>) {
    crate::money::novideo_mark(h)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A PNG's width, height, and its pixels (RGBA, or RGB).
    fn read_png(path: &Path) -> (u32, u32, Vec<u8>) {
        let mut r = png::Decoder::new(std::io::Cursor::new(std::fs::read(path).unwrap())).read_info().unwrap();
        let mut px = vec![0; r.output_buffer_size().unwrap()];
        let info = r.next_frame(&mut px).unwrap();
        px.truncate(info.buffer_size());
        (info.width, info.height, px)
    }

    /// Her TIFF's reader, then the graphics card's tracer, each sandboxed as the daemon has them, given the TIFF `PMS_NOVIDEO_TIFF`
    /// says: both tracers beside the test's own exe, as they're beside the daemon's. What the card hands back, and what it said.
    #[test]
    #[ignore]
    fn the_card_traces_what_the_reader_read() {
        let Some(tiff) = std::env::var_os("PMS_NOVIDEO_TIFF") else { return };
        let tiff = std::fs::read(tiff).unwrap();
        let said = Mutex::new(Vec::<String>::new());
        let say = |l: &str| said.lock().unwrap().push(l.to_string());
        let Ok(Ran::Shown(shown)) = run(Tracer::Reader, &tiff, &say, Instant::now(), false) else { panic!("the reader handed back no Lena") };
        assert_eq!(shown.len(), SHOWN_BYTES);
        let started = Instant::now();
        match run(Tracer::Card, &shown, &say, started, false).unwrap() {
            Ran::Took(t) => {
                assert_eq!((t.room.len(), t.photo.len(), &t.shown), (pms_livinginabox::file_length(), PHOTO_BYTES, &shown));
                eprintln!("traced {} in {:.1} s, {:.0} M rays", t.on, started.elapsed().as_secs_f64(), t.rays as f64 / 1e6);
            }
            Ran::Unable(why) => eprintln!("no card to trace on: {why}"),
            Ran::Shown(_) => panic!("the card's tracer handed back only Lena"),
        }
        let said = said.into_inner().unwrap();
        let device = said.iter().find(|l| l.starts_with("device ")).expect("which card it said");
        eprintln!("{} lines; {}", said.len(), device.split_whitespace().take(2).collect::<Vec<_>>().join(" "));
        assert!(said.iter().any(|l| l.starts_with("trace ")) && said.iter().any(|l| l.starts_with("row ")));
    }

    /// The pictures of a room as traced, kept in the folder `PMS_NOVIDEO_DIR` says (a copy of one, never PimpMyShell's own), made
    /// there: to look at them.
    #[test]
    #[ignore]
    fn pictures_of_a_trace() {
        let Some(dir) = std::env::var_os("PMS_NOVIDEO_DIR").map(PathBuf::from) else { return };
        let (room, photo, shown) = kept(&dir).expect("a room as traced");
        pictures(&dir, &room, &photo, &shown, true);
    }

    #[test]
    fn any_of_whats_kept_gone_is_traced_again_and_a_picture_gone_is_made_again() {
        // A folder of its own, everything in it by its name, as the daemon's.
        let dir = std::env::temp_dir().join(format!("pms-novideo-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let room = pms_livinginabox::checkers();
        let photo: Vec<u8> = (0..PHOTO_BYTES).map(|i| (i % 251) as u8).collect();
        let shown: Vec<u8> = (0..SHOWN_BYTES).map(|i| (i % 7 * 30) as u8).collect();
        let keep = |name: &str, b: &[u8]| std::fs::write(dir.join(name), b).unwrap();
        for (name, b) in [(ROOM, &room), (PHOTO, &photo), (SHOWN, &shown)] {
            keep(name, b);
        }
        assert!(matches!(status_in(&dir), Status::Traced(_)));
        assert_eq!(kept(&dir), Some((room.clone(), photo.clone(), shown.clone())));

        // Any one of the three gone, or cut short, and it's not traced: the daemon traces it again from Lena as it starts, or,
        // without her (as here), has the checks.
        for (name, b) in [(ROOM, &room), (PHOTO, &photo), (SHOWN, &shown)] {
            std::fs::remove_file(dir.join(name)).unwrap();
            assert!(kept(&dir).is_none() && status_in(&dir) == Status::Missing, "{name} gone");
            keep(name, &b[..b.len() - 1]);
            assert!(kept(&dir).is_none() && status_in(&dir) == Status::Missing, "{name} cut short");
            keep(name, b);
            assert!(kept(&dir).is_some(), "{name} back");
        }

        // The pictures, each as big as it should be: the room unfolded, clear where there's no face, the checks where there are.
        pictures(&dir, &room, &photo, &shown, true);
        let (w, h, px) = read_png(&dir.join("room.png"));
        assert_eq!((w, h, px.len()), (4 * SIZE_ACROSS as u32, 3 * SIZE_ACROSS as u32, 4 * 12 * SIZE_ACROSS * SIZE_ACROSS));
        assert_eq!(px[3], 0, "no face in the top left corner");
        let at = |x: usize, y: usize| &px[(y * 4 * SIZE_ACROSS + x) * 4..][..4];
        let mid = SIZE_ACROSS + 4;
        assert!([[255, 0, 255, 255], [0, 0, 0, 255]].iter().any(|c| at(2 * SIZE_ACROSS + 4, mid) == c), "+z, in the middle: {:?}", at(2 * SIZE_ACROSS + 4, mid));
        assert_eq!(read_png(&dir.join("photo.png")), (PHOTO_W as u32, PHOTO_H as u32, photo.clone()));
        assert_eq!(read_png(&dir.join("lena.png")), (LENA_PIXELS as u32, LENA_PIXELS as u32, shown.clone()), "Lena as she is, every pixel");

        // One gone is made again, and only that one; one there is left as it is.
        std::fs::remove_file(dir.join("photo.png")).unwrap();
        std::fs::write(dir.join("lena.png"), b"left alone").unwrap();
        pictures(&dir, &room, &photo, &shown, false);
        assert_eq!(read_png(&dir.join("photo.png")).2, photo);
        assert_eq!(std::fs::read(dir.join("lena.png")).unwrap(), b"left alone");

        for name in [ROOM, PHOTO, SHOWN].into_iter().chain(PICTURES) {
            std::fs::remove_file(dir.join(name)).unwrap();
        }
        std::fs::remove_dir(&dir).unwrap();
    }

    #[test]
    fn a_musical_that_keeps_failing_is_tried_less_often() {
        assert_eq!(backoff("", 1000), None, "never failed");
        assert_eq!(backoff("1 1000", 1000 + 600), Some((1, 3000)), "an hour after the first");
        assert_eq!(backoff("1 1000", 1000 + 3600), None);
        assert_eq!(backoff("3 1000", 1000 + 3600 * 3), Some((3, 3600)), "four hours after the third");
        assert_eq!(backoff("40 1000", 1000 + 6 * 24 * 3600), Some((40, 24 * 3600)), "a week at most");
        assert_eq!(backoff("0 1000", 1000), None);
        assert_eq!(backoff("x 1000", 1000), None, "a file that isn't one is no reason to wait");
        let dir = std::env::temp_dir().join(format!("pms-novideo-tried-test-{}", std::process::id()));
        tried(&dir, false);
        tried(&dir, false);
        let kept = std::fs::read_to_string(dir.join(MUSICAL_TRIED)).unwrap();
        assert!(kept.starts_with("2 "), "{kept}");
        tried(&dir, true);
        assert!(!dir.join(MUSICAL_TRIED).exists());
        std::fs::remove_dir(&dir).unwrap();
    }

    #[test]
    fn a_tracers_lines_are_read_to_its_file() {
        let arena = pms_livinginabox::checkers();
        let mut out = b"device compute nvidia Example Card 9000\nprogress 0 10 2000 0\nrow 0 0 00\nprogress 0 20 4000 0\n".to_vec();
        out.extend_from_slice(format!("arena {}\n", arena.len()).as_bytes());
        out.extend_from_slice(&arena);
        let said = Mutex::new(Vec::<String>::new());
        let say = |l: &str| said.lock().unwrap().push(l.to_string());
        let got = read_musical(Job::Arena, Tracer::Card, std::io::Cursor::new(out), &say, Instant::now()).unwrap();
        assert_eq!(got, Some((arena.clone(), 4000)));
        let said = said.into_inner().unwrap();
        assert_eq!(said[0], "musical-on card nvidia Example Card 9000");
        assert!(said[2].starts_with(&format!("musical arena 20 {} 4000 ", Job::Arena.work())), "{}", said[2]);
        let unable = read_musical(Job::Stage, Tracer::Card, std::io::Cursor::new(b"unable no graphics card with Vulkan\n".to_vec()), &|_| {}, Instant::now());
        assert_eq!(unable, Ok(None));
        let short = read_musical(Job::Arena, Tracer::Processor, std::io::Cursor::new(format!("arena {}\n", arena.len()).into_bytes()), &|_| {}, Instant::now());
        assert!(short.is_err(), "a file cut short");
    }

    #[test]
    fn the_musicals_files_are_taken_whole_or_not_at_all() {
        let dir = std::env::temp_dir().join(format!("pms-novideo-musical-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(kept_musical(&dir), (None, None), "nothing kept, nothing taken: both are made");
        // A stage as baked (small, for the test: the same sets, fewer rays) is taken as it is; one damaged, refused.
        let stage = stage::bake(Numbers::SMALL, 2, &pms_livinginabox::Progress::default()).unwrap();
        let mut file = stage.file();
        std::fs::write(dir.join(STAGE), &file).unwrap();
        let arena = pms_livinginabox::checkers();
        std::fs::write(dir.join(ARENA), &arena).unwrap();
        let (s, a) = kept_musical(&dir);
        assert!(s.as_ref() == Some(&stage) && a.as_deref() == Some(&arena[..]), "both taken; the arena as long as the room's, its header the same");
        file[100] ^= 1;
        std::fs::write(dir.join(STAGE), &file).unwrap();
        std::fs::write(dir.join(ARENA), &arena[..arena.len() - 1]).unwrap();
        assert_eq!(kept_musical(&dir), (None, None), "the stage damaged, the arena cut short: both made again");
        // The arena's pictures, from what's kept, and only those not there unless it's every one.
        musical_pictures(&dir, None, Some(&arena), true);
        let (w, h, _) = read_png(&dir.join("arena.png"));
        assert_eq!((w, h), (4 * SIZE_ACROSS as u32, 3 * SIZE_ACROSS as u32));
        musical_pictures(&dir, Some(&stage), None, false);
        let (w, h, _) = read_png(&dir.join("stage.png"));
        assert_eq!((w as usize, h as usize), (stage.picture().0, stage.picture().1));
        assert_eq!((Job::Stage.whole(&stage.file()), Job::Stage.whole(&file), Job::Arena.whole(&arena)), (true, false, true));
        for name in [STAGE, ARENA].into_iter().chain(MUSICAL_PICTURES) {
            std::fs::remove_file(dir.join(name)).unwrap();
        }
        std::fs::remove_dir(&dir).unwrap();
    }
}
