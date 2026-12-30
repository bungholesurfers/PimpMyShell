//! The PIMPBOX: a console on a screen in the taskbar. It comes on with its boot animation (`boot`), plays a game, and puts
//! what the game draws on its screen (pms-screen), shrunk to the size the taskbar asks for, and in its window (`play`), its
//! display on your desktop, at the size of its video mode (`video`). The game is a program of its own beside this (`games`):
//! POOM (pms-poom.exe), Doom's games on `room`, a Rust port of the Doom engine; or ROCK (pms-rock.exe), the PIMPBOX's name for
//! Iliyas Jorio's port of Pangea Software's Cro-Mag Rally. It's apart so that the console and its window are still there when
//! a game ends: then it comes back on by itself, with a shorter animation, and plays the game again. Switched off (its
//! screen's power keys), it's dark, and its window stays. Before it comes on and after, and before a game's seen, there's a
//! moment of nothing, never the same length twice.
//!
//!   pms-pimpbox <iwad|rock> [screen] [parent process] [video mode] [on|off] [folder for compiled shaders]
//!               [--wads <folder>] [--rock <folder>] [--poom-sandbox <container>...] [--rock-sandbox <container>...]
//!               [--language <code>] [--efficient closed|always|never] [--attract on|off]
//!
//! The first is what's in it: an IWAD, for POOM, or `rock`. `--wads` is where IWADs may be taken from when another game's put
//! in (the first one's folder, without it); `--rock` is ROCK's home, its `Data` and its `saves` (without it, there's no ROCK
//! to put in). Each game's sandbox, if the daemon made one, is given as `--<game>-sandbox`.
//!
//! `--efficient` says when it and its game are in efficiency mode (pms-spawn's `power`): while its window is closed (all
//! anybody sees of it then is a picture the size of a stamp), always, or never (Windows decides, as for any program). Without
//! it, never.
//!
//! `--attract` says whether ATTRACT is going round its games (the daemon's cartridges.rs, which decides which game's next, and
//! counts a round): the console only says each demo or race its game begins (`POOM shows ...`, `ROCK shows a race`) and has
//! shown (`POOM showed demo <n>`, `ROCK showed race <n>`), which Smart-o-Matic goes by too, and when somebody plays. When that
//! stops it, and whenever its screen says it's been switched on or off (`attract\t<on|off|played|picked>`), it says so over its
//! picture (`notify`).
//!
//! With a parent (the daemon), it goes when the parent does (0 is none). The video mode is how big a picture the console
//! puts out, which is what its window shows: 480p unless it's told 720p or 1080i. The screen's video keys change it while
//! it's on. It starts switched on unless it's told off.
//!
//! Dev-only: `--rock-dev "<switches>"`, any number of times, puts those words on ROCK's command line (its `--dev-*`, in
//! pms-pimpbox/rock's Boot.cpp), for trying ROCK's falling back on a PC that has everything (games.rs). The daemon never
//! gives it.

#![windows_subsystem = "windows"]

mod boot;
mod capture;
mod games;
mod notify;
mod play;
mod sorry;
mod spinner;
mod taskicon;
mod video;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::{Duration, Instant};

use games::{Cartridge, Kind, Word};
use poom::link;
use link::{Pictures, Said};

use pms_screen::{Button, Screen};

/// Part of a frame whose rows are `stride` pixels long (the part `across` by `down` pixels that starts `left` pixels in),
/// averaged down to `width` by `height`, opaque. Every source pixel counts, so thin lines don't flicker as they would if
/// pixels were only picked.
fn shrink(source: &[u32], stride: usize, (left, across, down): (usize, usize, usize), width: usize, height: usize, out: &mut Vec<u8>) {
    out.clear();
    out.reserve(width * height * 4);
    for y in 0..height {
        let (top, bottom) = (y * down / height, ((y + 1) * down / height).max(y * down / height + 1));
        for x in 0..width {
            let (from, to) = (left + x * across / width, left + ((x + 1) * across / width).max(x * across / width + 1));
            let (mut b, mut g, mut r) = (0u32, 0u32, 0u32);
            for row in top..bottom {
                for &p in &source[row * stride + from..row * stride + to] {
                    b += p & 0xFF;
                    g += (p >> 8) & 0xFF;
                    r += (p >> 16) & 0xFF;
                }
            }
            let n = ((bottom - top) * (to - from)) as u32;
            out.extend_from_slice(&[(b / n) as u8, (g / n) as u8, (r / n) as u8, 255]);
        }
    }
}

/// Puts a picture on the taskbar's screen, at the size that asks for, whatever shape that is: `source` is `across` by
/// `down` pixels, to be seen `shape` times as wide as it's tall. Where the screen's narrower than the picture it gets the
/// middle of it; where it's wider, all of it, with black to each side.
fn show(screen: &Screen, source: &[u32], size: (usize, usize), shape: f32, shrunk: &mut Vec<u8>) {
    show_with(screen, source, size, shape, shrunk, |_, _| {});
}

/// `show`, with whatever `over` puts over the picture at the taskbar's size (the console's notifications).
fn show_with(screen: &Screen, source: &[u32], (across, down): (usize, usize), shape: f32, shrunk: &mut Vec<u8>, over: impl FnOnce(&mut [u8], (usize, usize))) {
    let (w, h) = screen.wanted().unwrap_or((64, 48));
    let (w, h) = (w as usize, h as usize);
    let asked = w as f32 / h as f32;
    if shape >= asked * 0.98 {
        let part = ((across as f32 * asked / shape).round() as usize).clamp(1, across);
        shrink(source, across, ((across - part) / 2, part, down), w, h, shrunk);
    } else {
        let wide = ((h as f32 * shape).round() as usize).clamp(1, w);
        let mut middle = Vec::new();
        shrink(source, across, (0, across, down), wide, h, &mut middle);
        shrunk.clear();
        shrunk.resize(w * h * 4, 0);
        shrunk.chunks_mut(4).for_each(|p| p[3] = 255);
        let left = (w - wide) / 2;
        for (to, from) in shrunk.chunks_mut(w * 4).zip(middle.chunks(wide * 4)) {
            to[left * 4..(left + wide) * 4].copy_from_slice(from);
        }
    }
    over(shrunk, (w, h));
    screen.publish(w as u32, h as u32, shrunk);
}

/// Its own picture, as it puts it out, for a capture of it that's wanted (pms-screen's `publish_own`: the Media Pimper's, on a TV's
/// card): `source`, `across` by `down` pixels, to be seen `shape` times as wide as it's tall. One bigger than there's room for (its
/// boot animation's and its wheel's, drawn at the video mode's size) is averaged down to fit first, its shape kept.
fn put_own(screen: &Screen, source: &[u32], (across, down): (usize, usize), shape: f32, fitted: &mut Vec<u32>) {
    let (most_w, most_h) = pms_screen::OWN_MOST;
    if across <= most_w && down <= most_h {
        screen.publish_own((across, down), shape, source);
        return;
    }
    let k = (most_w as f32 / across as f32).min(most_h as f32 / down as f32);
    let (w, h) = (((across as f32 * k) as usize).clamp(1, most_w), ((down as f32 * k) as usize).clamp(1, most_h));
    let mut bytes = Vec::new();
    shrink(source, across, (0, across, down), w, h, &mut bytes);
    fitted.clear();
    fitted.extend(bytes.chunks(4).map(|p| u32::from_le_bytes([p[0], p[1], p[2], 0])));
    screen.publish_own((w, h), shape, fitted);
}

/// How long a capture's asking for its own pictures lasts: it asks again well within it, for as long as it wants them.
const OWN_WANTED: u64 = 1500;

/// Leaves when `parent` ends, however it does. If it can't be watched, its job (pms-spawn) still ends this with it.
fn go_with(parent: u32) {
    use windows::Win32::System::Threading::{INFINITE, OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject};
    let Ok(handle) = (unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, parent) }) else { return };
    let handle = handle.0 as isize;
    std::thread::spawn(move || {
        unsafe { WaitForSingleObject(windows::Win32::Foundation::HANDLE(handle as *mut _), INFINITE) };
        leave();
    });
}

/// Up to four speed demos for the title loop of the game in `iwad`, picked anew each time: from those the daemon's checked play
/// in step on it (its demos.rs), which it lists in `demos\play.txt` among the games, `<game>\t<demo>` a line. None while speed
/// demos are switched off: then there's no list.
fn demos_for(iwad: &str) -> Vec<String> {
    use std::hash::{BuildHasher, Hasher};
    let Some(list) = std::path::Path::new(iwad).parent().map(|games| games.join("demos").join("play.txt")) else { return Vec::new() };
    let text = std::fs::read_to_string(list).unwrap_or_default();
    let mut demos: Vec<String> = text
        .lines()
        .filter_map(|l| l.split_once('\t'))
        .filter(|(game, demo)| game.eq_ignore_ascii_case(iwad) && std::path::Path::new(demo).is_file())
        .map(|(_, demo)| demo.to_string())
        .collect();
    let mut picked = Vec::new();
    while !demos.is_empty() && picked.len() < 4 {
        let mut dice = std::collections::hash_map::RandomState::new().build_hasher();
        dice.write_usize(picked.len());
        picked.push(demos.swap_remove((dice.finish() % demos.len() as u64) as usize));
    }
    if !picked.is_empty() {
        eprintln!("pms-pimpbox: POOM's title loop has {} speed demos", picked.len());
    }
    picked
}

/// What a game of `kind` said on its stderr, if it's one of its words (`games::word`): passed on where whatever started the
/// console keeps what it says, and true. `demos`: the speed demos POOM was given, to say which it's showing; `racing`, set
/// the first time ROCK says it is; `gl`, what ROCK says of its OpenGL, for whether its falling over is the card's doing;
/// `rounds`, counted up for each demo or race it's shown (a round of ATTRACT's is so many). False for anything else, which is
/// kept, for if it falls over.
fn heard(kind: Kind, line: &str, demos: &[String], racing: &AtomicBool, gl: &games::Heard, rounds: &AtomicU32) -> bool {
    let word = games::word(kind, line);
    gl.hear(&word);
    match word {
        // Which speed demo it's showing: said on, as the demo's file, for the PIMPBOX card to say whose run it is; or one of the
        // game's own, which is nobody's run; or none. For Smart-o-Matic too, which waits for the end of the one that's on.
        Word::Demo(Some(n)) => eprintln!("pms-pimpbox: POOM shows {}", demos.get(n).map_or("nothing", String::as_str)),
        Word::OwnDemo(_) => eprintln!("pms-pimpbox: POOM shows its own demo"),
        Word::Demo(None) => eprintln!("pms-pimpbox: POOM shows nothing"),
        // Which OpenGL it got: the card's, or Microsoft's own in software (it draws smaller then, which is still a core's
        // worth), and why; and how. Never which card: that's nobody's business in a log.
        Word::Drawing { card: true, size: (across, down) } => eprintln!("pms-pimpbox: ROCK draws with the graphics card's OpenGL, at {across}x{down}"),
        Word::Drawing { card: false, size: (across, down) } => eprintln!("pms-pimpbox: ROCK draws with Microsoft's software OpenGL (GDI Generic), at {across}x{down}"),
        Word::Software(why) => eprintln!("pms-pimpbox: ROCK draws in software because {why}"),
        Word::OpenGl(what) => eprintln!("pms-pimpbox: ROCK's OpenGL: {what}"),
        // Kept with its last words: where it was when it fell over, if it does.
        Word::TryingCard => return false,
        // Each race, as POOM's demos are said: and the first, for efficiency mode.
        Word::Racing => {
            if !racing.swap(true, Ordering::Relaxed) {
                eprintln!("pms-pimpbox: ROCK is racing");
            }
            eprintln!("pms-pimpbox: ROCK shows a race");
        }
        // A demo or a race over: ATTRACT's round is so many, and Smart-o-Matic goes, if it was waiting for it.
        Word::Shown(n) => {
            rounds.fetch_add(1, Ordering::Relaxed);
            eprintln!("pms-pimpbox: {} showed {} {n}", kind.name(), kind.show());
        }
        // Something that happened in a game somebody's playing: passed on as it was said, for the daemon's achievements.
        Word::Event(what) => eprintln!("pms-pimpbox: {} event {what}", kind.name()),
        Word::Other => return false,
    }
    true
}

/// Ends this process, and its game with it (its job).
fn leave() -> ! {
    // An instrumented build (PGO training) writes what it recorded first: exit, on Windows, ends the process before the
    // runtime would have.
    #[cfg(pms_pgo)]
    unsafe {
        unsafe extern "C" {
            fn __llvm_profile_write_file() -> i32;
        }
        __llvm_profile_write_file();
    }
    std::process::exit(0)
}

/// What the console's doing.
enum Doing {
    /// Switched off: nothing on its screen, and no game.
    Off,
    /// A moment of nothing: before it comes on, and after, and before a game's seen. Until when, and what then.
    Dark(Instant, Then),
    /// Coming on: the animation plays, and the game, started with it, loads behind it and waits.
    Booting(boot::Booting),
    Playing,
}

/// What comes after the dark.
#[derive(Clone, Copy)]
enum Then {
    /// It comes on: with the short animation, if it's only just been on; and in that, if the game fell over, a notice of it.
    Boot { short: bool, sorry: bool },
    Play,
}

/// Efficiency mode (pms-spawn's `power`) for the console and its game, as `--efficient` says, with its window `open` or not.
/// Its timers are left alone: the game keeps time by them.
fn efficiency(how: &str, open: bool) -> u32 {
    match how {
        "always" => pms_spawn::power::EFFICIENT,
        "closed" if !open => pms_spawn::power::EFFICIENT,
        _ => pms_spawn::power::WINDOWS,
    }
}

/// How long the dark lasts: from half a second to a whole one, and not the same twice.
fn a_moment() -> Instant {
    use std::hash::{BuildHasher, Hasher};
    let mut dice = std::collections::hash_map::RandomState::new().build_hasher();
    dice.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos()));
    Instant::now() + Duration::from_millis(500 + dice.finish() % 501)
}

/// Where the daemon said a game's things are, beyond the IWADs: ROCK's home, with its `Data` and its `saves`.
#[derive(Clone, Default)]
struct Homes {
    rock: Option<PathBuf>,
}

/// The game, as the console has hold of it.
struct Game {
    kind: Kind,
    child: pms_spawn::Child,
    /// Whether it's been told to stand still.
    resting: bool,
    /// The last things it said on its way: why it fell over, if it does.
    said: std::sync::Arc<std::sync::Mutex<std::collections::VecDeque<String>>>,
    /// It's said it's showing a race (ROCK): it may be in efficiency mode from now on.
    racing: Arc<AtomicBool>,
    /// The efficiency mode it was last put in (pms-spawn's `power`).
    power: u32,
    /// ROCK's OpenGL, and whether its falling over is the card's doing, to start it again in software (games.rs).
    drawing: Option<games::Drawing>,
    /// For ATTRACT and Smart-o-Matic: how many demos or races it's said it's shown, how many of those have been seen to here, and
    /// how long it's been awake since the last (and since when it's been awake now, if it is).
    rounds: Arc<AtomicU32>,
    rounds_seen: u32,
    awake: Duration,
    awake_from: Option<Instant>,
}

impl Game {
    /// Starts the game in `cartridge` (its program, `program`), standing still, putting its pictures up in `pictures`: in
    /// `sandbox`, if it's given one, and then with its kind's mitigations too (without windows or drawing, for POOM). It's a
    /// helper (pms-spawn): its own job inside the console's, its only process, and the pictures' handle and its two pipes all
    /// it has of the console's. POOM's title loop plays the speed demos the daemon checked; ROCK starts in its self-running
    /// demo. `power`: the efficiency mode it's to be in, which ROCK isn't put in until it's racing.
    fn start(program: &Path, cartridge: &Cartridge, homes: &Homes, pictures: &Pictures, sandbox: Option<&pms_spawn::Container>, power: u32) -> Option<Game> {
        let kind = cartridge.kind();
        let name = kind.name();
        if !program.is_file() {
            eprintln!("pms-pimpbox: {name} didn't start: there's no {} beside the console", kind.exe());
            return None;
        }
        let handle = match pms_spawn::Shared::new(pictures.handle()) {
            Ok(h) => h,
            Err(e) => {
                eprintln!("pms-pimpbox: {name} didn't start: {e}");
                return None;
            }
        };
        // What the one before it left isn't this one's: it's gone (ended, and waited for), so nothing's drawing meanwhile.
        pictures.clear();
        let mut demos = Vec::new();
        let (gl, mut drawing) = (Arc::new(games::Heard::default()), None);
        let command = pms_spawn::Command::new(program);
        let command = match cartridge {
            Cartridge::Poom(iwad) => {
                demos = demos_for(iwad);
                command.args([iwad.as_str(), &handle.number().to_string()]).args(&demos)
            }
            Cartridge::Rock => {
                let Some(home) = &homes.rock else {
                    eprintln!("pms-pimpbox: ROCK didn't start: the console wasn't told where it is");
                    return None;
                };
                let (data, saves) = (home.join("Data"), home.join("saves"));
                // The graphics card's OpenGL, unless it's been seen to fall over here lately: then Microsoft's in software.
                let chosen = games::Drawing::choose(home, sandbox.is_some(), gl.clone());
                let command = command
                    .arg("--data")
                    .arg(&data)
                    .arg("--save")
                    .arg(&saves)
                    .args(["--pictures".to_string(), handle.number().to_string(), "--attract".into(), "--seed".into(), games::seed().to_string()])
                    .args(chosen.args())
                    .args(games::dev())
                    .current_dir(&saves);
                drawing = Some(chosen);
                command
            }
        };
        // Not in efficiency mode until it's said it's racing, for one that loads slowly in it.
        let power = if kind.loads_in_a_hurry() { pms_spawn::power::WINDOWS } else { power };
        let spawned = command
            .inherit(&handle)
            .stdin(pms_spawn::Stdio::Piped)
            .stderr(pms_spawn::Stdio::Piped)
            // The console's own job has these limits, and holds the game too: Windows won't have them on a job inside it as well.
            .ui_limits(false)
            .power(power)
            // An instrumented build (PGO training) lets the game end by itself, as its input closes with the console: killed with
            // it, it would never write what it recorded.
            .ends_with_parent(!cfg!(pms_pgo));
        // Only sandboxed: switched off, the sandbox is all of it, so that a PC whose security software won't have a program
        // without win32k still has a switch that brings the game back.
        let spawned = match sandbox {
            Some(c) => spawned.container(c.clone()).mitigations(kind.mitigations()),
            None => spawned,
        }
        .spawn();
        match spawned {
            Ok(mut child) => {
                // Said where whatever started the console keeps what it says: a game that's only just started hasn't been
                // played, whatever the one before it was.
                eprintln!("pms-pimpbox: {name} started");
                // What it says is kept, the last of it: it's only wanted if it falls over.
                let said = std::sync::Arc::new(std::sync::Mutex::new(std::collections::VecDeque::new()));
                let racing = Arc::new(AtomicBool::new(false));
                let rounds = Arc::new(AtomicU32::new(0));
                if let Some(from) = child.stderr.take() {
                    let (said, racing, rounds) = (said.clone(), racing.clone(), rounds.clone());
                    std::thread::spawn(move || {
                        for line in std::io::BufRead::lines(std::io::BufReader::new(from)).map_while(Result::ok) {
                            if heard(kind, &line, &demos, &racing, &gl, &rounds) {
                                continue;
                            }
                            if let Ok(mut said) = said.lock() {
                                if said.len() == 40 {
                                    said.pop_front();
                                }
                                said.push_back(line);
                            }
                        }
                    });
                }
                Some(Game { kind, child, resting: true, said, racing, power, drawing, rounds, rounds_seen: 0, awake: Duration::ZERO, awake_from: None })
            }
            Err(e) => {
                eprintln!("pms-pimpbox: {name} didn't start: {e}");
                None
            }
        }
    }

    /// Puts it in the efficiency mode `wanted` (pms-spawn's `power`), if it isn't already: one that loads slowly in it, only
    /// once it's racing.
    fn set_power(&mut self, wanted: u32) {
        let wanted = if self.kind.loads_in_a_hurry() && !self.racing.load(Ordering::Relaxed) { pms_spawn::power::WINDOWS } else { wanted };
        if wanted != self.power {
            self.power = wanted;
            self.child.set_power(wanted);
        }
    }

    /// Keeps ATTRACT's clock for it: how long it's been awake since it last said it showed a demo or a race. Past the longest one
    /// of those takes (`Kind::longest_show`), it's said one's over anyway, so that a game that's stuck, or one that can't say, is
    /// gone round all the same, and Smart-o-Matic goes on. Asleep, nothing's shown, and the clock doesn't go.
    fn round_clock(&mut self) {
        let now = Instant::now();
        let said = self.rounds.load(Ordering::Relaxed);
        if said != self.rounds_seen {
            (self.rounds_seen, self.awake) = (said, Duration::ZERO);
        }
        if let Some(from) = self.awake_from.take() {
            self.awake += now - from;
        }
        if !self.resting {
            self.awake_from = Some(now);
        }
        if self.awake >= self.kind.longest_show() {
            self.awake = Duration::ZERO;
            self.rounds_seen = self.rounds.fetch_add(1, Ordering::Relaxed) + 1;
            eprintln!("pms-pimpbox: {} showed {} {} (it said nothing of one in {} s awake)", self.kind.name(), self.kind.show(), self.rounds_seen, self.kind.longest_show().as_secs());
        }
    }

    /// Tells it something. False if it isn't there to be told.
    fn tell(&mut self, said: Said) -> bool {
        self.child.stdin.as_mut().is_some_and(|to| to.write_all(&said.pack()).and_then(|()| to.flush()).is_ok())
    }

    /// Whether it's ended; and if it has, whether it ended as a game does that's been quit, or fell over.
    fn over(&mut self) -> Option<bool> {
        match self.child.try_wait() {
            None => None,
            Some(code) => {
                let how = format!("exit code {code:#x}");
                if let Some(drawing) = &mut self.drawing {
                    drawing.ended(code);
                }
                if code != 0 {
                    // Said where whatever started the console keeps what it says: how it ended, and its last words.
                    std::thread::sleep(Duration::from_millis(60));
                    let words: Vec<String> = self.said.lock().map(|said| said.iter().filter(|l| !l.trim().is_empty()).cloned().collect()).unwrap_or_default();
                    let last: Vec<String> = words.iter().rev().take(12).rev().cloned().collect();
                    // Its last words once, however many times running it says them: one that falls over every time it's
                    // started says the same each time, and the record needn't.
                    static BEFORE: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
                    let mut before = BEFORE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                    let name = self.kind.name();
                    if *before == last && !last.is_empty() {
                        eprintln!("pms-pimpbox: {name} fell over again ({how}), saying what it said before");
                    } else {
                        eprintln!("pms-pimpbox: {name} fell over ({how})");
                        for line in &last {
                            eprintln!("pms-pimpbox: {name} said: {line}");
                        }
                        *before = last;
                    }
                }
                Some(code == 0)
            }
        }
    }

    /// It's put up a picture (ROCK's first counts, for whether falling over is the card's doing).
    fn pictured(&mut self) {
        if let Some(drawing) = &mut self.drawing {
            drawing.pictured();
        }
    }

    /// It fell over: whether it's ROCK, with the graphics card's OpenGL before it showed anything or only just, to be started
    /// again at once in software, as it will be until the console starts again (for a week, the second time: games.rs). Only
    /// ever once.
    fn falls_back(&self) -> bool {
        self.drawing.as_ref().is_some_and(games::Drawing::fall_back)
    }

    /// Ends it, there and then.
    fn end(mut self) {
        self.child.kill();
        self.child.wait();
    }
}

fn main() {
    // Tried by a version about to be switched to (pms's rehearsal.rs): it's here, and that's all.
    if std::env::args_os().nth(1).is_some_and(|a| a == "--rehearse") {
        std::process::exit(61);
    }
    pms_screen::started();
    let args: Vec<String> = std::env::args().collect();
    games::take_dev(&args);
    // What it says, in the language PimpMyShell speaks: `--language <code>`, from the daemon. English otherwise.
    if let Some(at) = args.iter().position(|a| a == "--language").and_then(|at| args.get(at + 1)).and_then(|code| pms_lang::find(code)) {
        pms_lang::set(at);
    }
    let Some(mut cartridge) = args.get(1).map(|first| Cartridge::parse(first)) else {
        eprintln!("usage: pms-pimpbox <iwad|rock> [screen] [parent process] [video mode] [on|off]");
        std::process::exit(2);
    };
    // Its screen: handed to it by the daemon, as `handles:<memory>:<event>`, or by name, run by hand.
    let screen = match args.get(2).map_or("pimpbox", String::as_str) {
        given if given.starts_with("handles:") => {
            let numbers: Vec<usize> = given["handles:".len()..].split(':').filter_map(|n| n.parse().ok()).collect();
            match numbers.as_slice() {
                [mapping, event] => Screen::from_handles(*mapping, *event),
                _ => Err(format!("{given}: not two handles")),
            }
        }
        name => Screen::create(name),
    };
    let screen = match screen {
        Ok(s) => Arc::new(s),
        Err(e) => {
            eprintln!("pms-pimpbox: {e}");
            std::process::exit(1);
        }
    };
    if let Some(parent) = args.get(3).and_then(|p| p.parse().ok()).filter(|p| *p != 0) {
        go_with(parent);
    }
    video::set(args.get(4).map_or("", String::as_str));
    let option = |name: &str| args.iter().position(|a| a == name).and_then(|at| args.get(at + 1)).map(PathBuf::from);
    // Where IWADs come from, and ROCK's home, as the daemon said.
    let wads = option("--wads").or_else(|| match &cartridge {
        Cartridge::Poom(iwad) => Path::new(iwad).parent().map(Path::to_path_buf),
        Cartridge::Rock => None,
    });
    let homes = Homes { rock: option("--rock") };
    // Another game is only ever another IWAD in that folder, or ROCK where the daemon said it is: whatever else the screen
    // says isn't.
    let a_game = |c: &Cartridge| match c {
        Cartridge::Poom(wad) => {
            let wad = Path::new(wad);
            wad.parent().map(Path::to_path_buf) == wads && wad.extension().is_some_and(|x| x.eq_ignore_ascii_case("wad")) && wad.is_file()
        }
        Cartridge::Rock => homes.rock.is_some(),
    };
    // Each game's sandbox, if the daemon made one: `--poom-sandbox <container SID> <capability SIDs> <0|1 for LPAC> <folder>`,
    // and `--rock-sandbox` the same, the SIDs in hexadecimal.
    let sandbox_given = |kind: Kind| args.iter().position(|a| *a == format!("--{}-sandbox", kind.name().to_ascii_lowercase()));
    let sandbox_of = |kind: Kind| {
        let at = sandbox_given(kind)?;
        let from_hex = |s: &str| (0..s.len()).step_by(2).map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok()).collect::<Option<Vec<u8>>>();
        let sid = from_hex(args.get(at + 1)?)?;
        let capabilities = args.get(at + 2)?.split(',').filter(|s| !s.is_empty()).map(from_hex).collect::<Option<Vec<_>>>()?;
        Some(pms_spawn::Container { sid, capabilities, lpac: args.get(at + 3)? == "1", folder: PathBuf::from(args.get(at + 4)?) })
    };
    let sandboxes = [sandbox_of(Kind::Poom), sandbox_of(Kind::Rock)];
    // One that's to be in a sandbox isn't started out of it, because what was said of it can't be read.
    if let Some(kind) = [Kind::Poom, Kind::Rock].into_iter().zip(&sandboxes).find_map(|(kind, read)| (read.is_none() && sandbox_given(kind).is_some()).then_some(kind)) {
        eprintln!("pms-pimpbox: {}'s sandbox isn't said as it should be: not started", kind.name());
        std::process::exit(1);
    }
    let sandbox = |kind: Kind| sandboxes[usize::from(kind == Kind::Rock)].as_ref();
    // Each game's program, beside this.
    let program = |kind: Kind| std::env::current_exe().map(|me| me.with_file_name(kind.exe())).unwrap_or_else(|_| PathBuf::from(kind.exe()));
    let pictures = match Pictures::unnamed() {
        Ok(p) => p,
        Err(e) => {
            eprintln!("pms-pimpbox: {e}");
            std::process::exit(1);
        }
    };
    let kept = args.get(6).map(std::path::PathBuf::from);
    let started = Instant::now();
    let mut clicks = screen.clicks();
    let keys = [Button::Video480, Button::Video720, Button::Video1080, Button::ConsoleOn, Button::ConsoleOff, Button::ConsoleGame];
    let mut pressed = keys.map(|key| screen.presses(key));
    // Switched on, unless it's told it starts off: a moment of nothing, and then it comes on.
    let mut doing = if args.get(5).is_some_and(|a| a == "off") { Doing::Off } else { Doing::Dark(a_moment(), Then::Boot { short: false, sorry: false }) };
    let mut game: Option<Game> = None;
    // The newest picture of whatever's on; and room to work in, its own pictures' too.
    let (mut seen, mut picture) = (0u64, Vec::new());
    let (mut out, mut shrunk, mut fitted) = (Vec::new(), Vec::new(), Vec::new());
    // When the game last fell over, or couldn't be started: it isn't tried again sooner than the notice of that takes,
    // whether or not there was a notice (with no graphics card there's none, and nothing else to slow it).
    let mut fell: Option<Instant> = None;
    let try_again = |fell: &mut Option<Instant>| {
        let soonest = fell.map_or_else(Instant::now, |at| at + Duration::from_secs(12));
        *fell = Some(Instant::now());
        a_moment().max(soonest)
    };
    // When it's in efficiency mode, and whether its window was open when that was last seen to.
    let efficient = args.iter().position(|a| a == "--efficient").and_then(|at| args.get(at + 1)).cloned().unwrap_or_else(|| "never".into());
    let mut efficient_for: Option<bool> = None;
    // Somebody's pressed a key or a button at the game that's going: said once for each game, for whoever decides what can be
    // closed, and for ATTRACT, which that ends.
    let mut played = false;
    let mut shown_dark = Instant::now() - Duration::from_secs(1);
    // Whether ATTRACT's going round the games, as far as the console knows; what's said over the picture (ATTRACT going off, say);
    // the size of the game's newest picture, once there is one, and when it was last put up.
    let mut attract = args.iter().position(|a| a == "--attract").and_then(|at| args.get(at + 1)).is_some_and(|a| a == "on");
    let mut notify = notify::Notify::default();
    let (mut shown_size, mut drawn): (Option<(usize, usize)>, Instant) = (None, Instant::now());
    // Keys asked for on its screen, as if they'd been pressed at its window (for trying it: `pms attract key`).
    let mut asked: Vec<Said> = Vec::new();
    // The last of the achievements the daemon's said were unlocked that's been said over the picture (they're numbered).
    let mut achieved = 0u64;
    loop {
        // A click on the screen opens the window, whatever's on, or nothing.
        let now_clicks = screen.clicks();
        if now_clicks != clicks {
            clicks = now_clicks;
            if let Doing::Booting(booting) = &doing {
                booting.want();
            }
            play::open();
            shown_dark = Instant::now() - Duration::from_secs(1);
        }
        let mut next = None;
        // Its keys: the picture's another size from now on, and so is the window; and it's switched on, or off.
        let now_pressed = keys.map(|key| screen.presses(key));
        for (i, key) in keys.iter().enumerate().filter(|(i, _)| now_pressed[*i] != pressed[*i]) {
            match key {
                Button::Video480 | Button::Video720 | Button::Video1080 if video::name() != video::MODES[i].0 => {
                    video::set(video::MODES[i].0);
                    if let Doing::Booting(booting) = &doing {
                        booting.set_mode(video::mode());
                    }
                    play::fit_mode();
                    shown_dark = Instant::now() - Duration::from_secs(1);
                }
                Button::ConsoleOn if matches!(doing, Doing::Off) => next = Some(Doing::Dark(a_moment(), Then::Boot { short: false, sorry: false })),
                Button::ConsoleOff if !matches!(doing, Doing::Off) => {
                    // Off: whatever it was doing ends there and then, the game or its own coming on, and whatever was on
                    // its screen goes with it. Its window stays.
                    if let Doing::Booting(booting) = &doing {
                        booting.stop();
                    }
                    if let Some(game) = game.take() {
                        game.end();
                    }
                    next = Some(Doing::Off);
                    shown_dark = Instant::now() - Duration::from_secs(1);
                }
                // Another game: which, its screen says. Switched on, the one that's going ends, and it comes back on with
                // the new one the short way, as it's been on all along. Switched off, it's only what it'll play.
                Button::ConsoleGame => {
                    let info = screen.info();
                    // ATTRACT, as the daemon has it now: said over the picture, if that's not how it was here. Stopped by somebody
                    // playing, it's said already, the moment they did.
                    if let Some(now) = info.lines().find_map(|l| l.strip_prefix("attract\t")) {
                        let on = now.trim() == "on";
                        if on != attract {
                            attract = on;
                            notify.say(match now.trim() {
                                "on" => notify::What::AttractOn,
                                "played" => notify::What::Played,
                                "picked" => notify::What::Picked,
                                _ => notify::What::AttractOff,
                            });
                        }
                    }
                    // Keys as if they'd been pressed at its window: `key\t<the game's number for it>`, for trying it.
                    for key in info.lines().filter_map(|l| l.strip_prefix("key\t")?.trim().parse::<u8>().ok()) {
                        asked.extend([Said::Key { down: true, key }, Said::Key { down: false, key }]);
                    }
                    // Achievements unlocked, each said over the picture once, in turn: `achievement\t<number>\t<points>\t<name>`.
                    let mut unlocked: Vec<(u64, notify::What)> = info.lines().filter_map(notify::achievement).filter(|(n, _)| *n > achieved).collect();
                    unlocked.sort_by_key(|(n, _)| *n);
                    for (n, what) in unlocked {
                        achieved = n;
                        notify.queue(what);
                    }
                    // `game\t` and an IWAD's path or `rock`; or, from a daemon before there was more than POOM, `wad\t` and an IWAD's.
                    let said = info.lines().find_map(|l| l.strip_prefix("game\t").map(Cartridge::parse).or_else(|| l.strip_prefix("wad\t").map(|w| Cartridge::Poom(w.to_string()))));
                    let Some(other) = said else { continue };
                    if other == cartridge || !a_game(&other) {
                        continue;
                    }
                    cartridge = other;
                    if !matches!(doing, Doing::Off) {
                        if let Doing::Booting(booting) = &doing {
                            booting.stop();
                        }
                        if let Some(game) = game.take() {
                            game.end();
                        }
                        // The one it had fell over, and its notice was to come: it still does, before the new one (ATTRACT going on
                        // from a game that's down), but without the wait for trying the same one again.
                        let sorry = matches!(doing, Doing::Dark(_, Then::Boot { sorry: true, .. }));
                        next = Some(Doing::Dark(a_moment(), Then::Boot { short: true, sorry }));
                        shown_dark = Instant::now() - Duration::from_secs(1);
                    }
                }
                _ => {}
            }
        }
        pressed = now_pressed;
        // Switched on or off, it's that from here on: not what it was until the next time round.
        if let Some(next) = next.take() {
            doing = next;
        }
        // The mouse is the game's while there's a game, and yours otherwise.
        play::playing(matches!(doing, Doing::Playing));
        // In efficiency mode or not, as the window is, for the console and its game alike (it isn't inherited).
        let open = play::is_open();
        // Open, its window's watched, as a TV showing it is: for the daemon, whose achievements count the time ATTRACT's watched.
        if open {
            screen.watch();
        }
        let power = efficiency(&efficient, open);
        if efficient_for != Some(open) {
            efficient_for = Some(open);
            pms_spawn::set_own_power(power);
        }
        // Its game as it is, once it may be (ROCK, once it's racing): it says when that's already so.
        if let Some(game) = &mut game {
            game.set_power(power);
        }
        let said = play::messages();
        let watched = screen.watched_within(1500) || play::is_open() || started.elapsed() < Duration::from_secs(3);
        // A capture of what it puts out (pms-screen's own pictures), while one's wanted: nothing at all while it's off, and what's
        // on otherwise, black included.
        let own = screen.own_wanted_within(OWN_WANTED);
        screen.set_own_on(!matches!(doing, Doing::Off));
        match &doing {
            Doing::Off | Doing::Dark(..) => {
                // Nothing, on the taskbar and in the window: said now and then, as either may have only just looked.
                if shown_dark.elapsed() >= Duration::from_millis(250) {
                    shown_dark = Instant::now();
                    let (w, h) = screen.wanted().unwrap_or((64, 48));
                    shrunk.clear();
                    shrunk.resize((w * h * 4) as usize, 0);
                    shrunk.chunks_mut(4).for_each(|p| p[3] = 255);
                    screen.publish(w, h, &shrunk);
                    if play::is_open() {
                        let (w, h) = video::mode();
                        out.clear();
                        out.resize(w * h, 0);
                        play::draw(&out, (w, h));
                    }
                    // Its moment of dark is black with a picture's timing: a capture of it is black, not no signal.
                    if own && matches!(doing, Doing::Dark(..)) {
                        put_own(&screen, &[0; 64 * 48], (64, 48), 4.0 / 3.0, &mut fitted);
                    }
                }
                if let Doing::Dark(until, then) = &doing
                    && Instant::now() >= *until
                    && next.is_none()
                {
                    next = Some(match *then {
                        Then::Boot { short, sorry } => {
                            // The game's started with the animation, to load behind it; it stands still until it's seen. Nobody's
                            // played it, and it's put up no picture.
                            seen = 0;
                            (played, shown_size) = (false, None);
                            if let Some(old) = game.take() {
                                old.end();
                            }
                            let kind = cartridge.kind();
                            game = Game::start(&program(kind), &cartridge, &homes, &pictures, sandbox(kind), efficiency(&efficient, play::is_open()));
                            let booting = boot::start(screen.clone(), video::mode(), short, sorry, kept.clone());
                            if play::is_open() {
                                booting.want();
                            }
                            Doing::Booting(booting)
                        }
                        Then::Play if game.is_some() => Doing::Playing,
                        // There's no game to play: it couldn't be started. Said, the way one falling over is.
                        Then::Play => {
                            eprintln!("pms-pimpbox: {} is down: it couldn't be started", cartridge.kind().name());
                            Doing::Dark(try_again(&mut fell), Then::Boot { short: true, sorry: true })
                        }
                    });
                }
            }
            Doing::Booting(booting) if booting.spinning() => {
                // Its shader's being compiled: the wheel, on the taskbar and in the window, until it's ready.
                if shown_dark.elapsed() >= Duration::from_millis(16) {
                    shown_dark = Instant::now();
                    let size = video::mode();
                    spinner::draw(&mut out, size, started.elapsed().as_secs_f32());
                    show(&screen, &out, size, size.0 as f32 / size.1 as f32, &mut shrunk);
                    if play::is_open() {
                        play::draw(&out, size);
                    }
                    if own {
                        put_own(&screen, &out, size, size.0 as f32 / size.1 as f32, &mut fitted);
                    }
                }
            }
            Doing::Booting(booting) => {
                // Its pictures are made for the window, and for a capture of it while one's wanted.
                if own {
                    booting.want();
                }
                if (play::is_open() || own)
                    && let Some((newer, its_size)) = booting.latest(seen, &mut picture)
                {
                    seen = newer;
                    if play::is_open() {
                        play::draw(&picture, its_size);
                    }
                    if own {
                        put_own(&screen, &picture, its_size, its_size.0 as f32 / its_size.1.max(1) as f32, &mut fitted);
                    }
                }
                // Whatever was done at the window meanwhile was done at nothing: the game doesn't get it. And after it,
                // a moment of nothing again, before the game's seen.
                if booting.over() && next.is_none() {
                    seen = 0;
                    shown_dark = Instant::now() - Duration::from_secs(1);
                    next = Some(Doing::Dark(a_moment(), Then::Play));
                }
            }
            Doing::Playing => {
                let Some(playing) = game.as_mut() else { unreachable!() };
                let mut said = said;
                said.append(&mut asked);
                // A key, or a mouse button, at the game: somebody's playing. That ends ATTRACT, which is said at once.
                let pressed = |s: &Said| match s {
                    Said::Key { down, .. } => *down,
                    Said::Mouse { buttons, .. } => *buttons != 0,
                    _ => false,
                };
                if !played && said.iter().any(pressed) {
                    played = true;
                    eprintln!("pms-pimpbox: {} played", playing.kind.name());
                    if attract {
                        attract = false;
                        notify.say(notify::What::Played);
                    }
                }
                let mut there = said.into_iter().all(|said| playing.tell(said));
                if watched == playing.resting {
                    playing.resting = !watched;
                    there &= playing.tell(if watched { Said::Wake } else { Said::Rest });
                }
                playing.round_clock();
                let newer = pictures.newest(seen, &mut picture);
                if let Some((n, size)) = newer {
                    (seen, shown_size) = (n, Some(size));
                    playing.pictured();
                }
                // With something said over it, it's put up again as that moves, whether or not the game's put up a newer.
                let moving = notify.saying().is_some() && drawn.elapsed() >= Duration::from_millis(33);
                if let Some(size) = shown_size.filter(|_| newer.is_some() || moving) {
                    drawn = Instant::now();
                    let at = notify.at();
                    // In its own shape: Doom's picture was 4:3 on a screen of its day, whatever its pixels' shape.
                    let shape = playing.kind.shape(size);
                    // Its own picture, for a capture of it: as the game drew it; or, with something said over it, as it goes out,
                    // 4:3 at 640 by 480, what's said drawn over that, as a console's notices were in its video.
                    if own && let Some(t) = at {
                        let frame = (pms_screen::OWN_MOST.0, pms_screen::OWN_MOST.1);
                        let mut composed = Vec::new();
                        video::compose_to(&picture, size, shape, frame, &mut composed);
                        notify.over(&mut composed, frame, t);
                        put_own(&screen, &composed, frame, frame.0 as f32 / frame.1 as f32, &mut fitted);
                    } else if own && newer.is_some() {
                        put_own(&screen, &picture, size, shape, &mut fitted);
                    }
                    show_with(&screen, &picture, size, shape, &mut shrunk, |px, on| {
                        if let Some(t) = at {
                            notify.over_bytes(px, on, t);
                        }
                    });
                    if play::is_open() {
                        video::compose(&picture, size, shape, &mut out);
                        if let Some(t) = at {
                            notify.over(&mut out, video::mode(), t);
                        }
                        play::draw(&out, video::mode());
                    }
                }
                let ended = playing.over().or((!there).then_some(false));
                if let Some(quit) = ended
                    && next.is_none()
                {
                    // The game's over, and the console comes back on by itself, as one does: a moment of nothing, the short
                    // animation, and the game again. If it wasn't quit but fell over, that's said on the way: which also
                    // means one that falls over every time is a quarter of a minute and more between tries, not a blur. But ROCK
                    // that fell over with the graphics card's OpenGL before it showed anything, or only just, comes back on at
                    // once in software, with no notice: only ever once (games.rs), and a fall after that waits as any does.
                    let again = !quit && playing.falls_back();
                    // Down, for ATTRACT, which passes it by: not ROCK going on in software.
                    if !quit && !again {
                        eprintln!("pms-pimpbox: {} is down: it's tried again after the notice", playing.kind.name());
                    }
                    game = None;
                    shown_dark = Instant::now() - Duration::from_secs(1);
                    played = false;
                    if again {
                        fell = Some(Instant::now());
                    }
                    next = Some(Doing::Dark(if quit || again { a_moment() } else { try_again(&mut fell) }, Then::Boot { short: true, sorry: !quit && !again }));
                }
            }
        }
        if let Some(next) = next {
            doing = next;
        }
        // What's over the picture in the window, if it's moving.
        play::tick();
        // The window's icon: the boot animation's colors while it plays (from the moment of dark before the long one, which is
        // where it starts), and the program file's orange otherwise.
        if let Some(h) = play::window() {
            let look = match &doing {
                Doing::Booting(booting) => booting.look(),
                Doing::Dark(_, Then::Boot { short: false, .. }) => pimpbox_boot::Look::Rain,
                _ => pimpbox_boot::Look::Mark,
            };
            taskicon::show(h, look);
        }
        // With no one watching and nothing to show them, there's no hurry; but while it boots, its icon's changing, and the
        // taskbar asks the window for each new one, which it answers only between these.
        let booting = matches!(doing, Doing::Booting(_) | Doing::Dark(_, Then::Boot { short: false, .. }));
        std::thread::sleep(Duration::from_millis(if watched || booting { 4 } else { 100 }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The stand-in game (examples/stub_game.rs), which `cargo test` builds beside the tests.
    fn stub() -> PathBuf {
        let me = std::env::current_exe().expect("the tests");
        // In the profile's own folder, however deep in it Cargo puts the tests.
        me.ancestors().map(|dir| dir.join("examples").join("stub_game.exe")).find(|exe| exe.is_file()).expect("examples/stub_game.exe is built with the tests")
    }

    /// A folder for ROCK's home, of the test's own, with its `Data` and `saves`: taken away by its files' exact names.
    struct Home(PathBuf);

    impl Home {
        fn new(what: &str, software: bool) -> Home {
            let home = std::env::temp_dir().join(format!("pms-pimpbox-test-{what}-{}", std::process::id()));
            std::fs::create_dir_all(home.join("Data")).unwrap();
            std::fs::create_dir_all(home.join("saves")).unwrap();
            if software {
                std::fs::write(home.join("Data").join("software"), "").unwrap();
            }
            Home(home)
        }
    }

    impl Drop for Home {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(self.0.join("Data").join("software"));
            let _ = std::fs::remove_file(self.0.join("Data").join("falls-on-card"));
            let _ = std::fs::remove_file(self.0.join("saves").join("stub.txt"));
            let _ = std::fs::remove_file(self.0.join(games::REMEMBERED));
            let _ = std::fs::remove_file(self.0.join(games::FELL_ONCE));
            for folder in ["Data", "saves", ""] {
                let _ = std::fs::remove_dir(self.0.join(folder));
            }
        }
    }

    /// Waits up to five seconds for `ready`.
    fn soon(mut ready: impl FnMut() -> bool) -> bool {
        let until = Instant::now() + Duration::from_secs(5);
        while Instant::now() < until {
            if ready() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        false
    }

    /// ROCK as the console starts it and plays it, with the stand-in in its place: its command line, resting until woken, its
    /// pictures at its own size, its words, efficiency mode only once it's racing, and its falling over said with its last words.
    #[test]
    fn rock_is_started_and_seen_as_the_interface_says() {
        assert!(stub().is_file(), "{} wasn't built", stub().display());
        for software in [false, true] {
            let home = Home::new(if software { "software" } else { "card" }, software);
            let pictures = Pictures::unnamed().unwrap();
            // What the game before it left is cleared for it.
            pictures.put_sized(&vec![1; 10 * 10], (10, 10));
            let homes = Homes { rock: Some(home.0.clone()) };
            let mut game = Game::start(&stub(), &Cartridge::Rock, &homes, &pictures, None, pms_spawn::power::EFFICIENT).expect("it starts");
            assert_eq!(game.power, pms_spawn::power::WINDOWS, "not in efficiency mode while it loads");
            let mut seen = Vec::new();
            std::thread::sleep(Duration::from_millis(300));
            assert_eq!(pictures.newest(0, &mut seen), None, "it rests until it's woken, and nothing of the last game's is left");
            assert!(game.tell(Said::Wake));
            let size = if software { (320, 200) } else { (640, 400) };
            assert!(soon(|| pictures.newest(0, &mut seen).is_some_and(|(_, at)| at == size)), "a picture at {size:?}");
            assert_eq!(seen.len(), size.0 * size.1);
            assert_eq!(Kind::Rock.shape(size), 1.6, "seen with square pixels");
            assert!(soon(|| game.racing.load(Ordering::Relaxed)), "it says it's racing");
            game.set_power(pms_spawn::power::EFFICIENT);
            assert_eq!(game.power, pms_spawn::power::EFFICIENT, "and then it may be in efficiency mode");
            assert!(home.0.join("saves").join("stub.txt").is_file(), "it writes where it's told, which is where it's started");
            assert!(game.over().is_none());
            if software {
                // Its stdin closing ends it, as a game that's been quit.
                drop(game.child.stdin.take());
                assert!(soon(|| game.over() == Some(true)), "it ended well");
            } else {
                assert!(game.tell(Said::Key { down: true, key: b'q' }));
                let mut how = None;
                assert!(soon(|| {
                    how = game.over();
                    how.is_some()
                }));
                assert_eq!(how, Some(false), "it fell over");
                let said = game.said.lock().unwrap().clone();
                assert!(said.iter().any(|l| l == "pms-rock: falling over on purpose") && said.iter().any(|l| l.contains("no word")), "its last words are kept: {said:?}");
                assert!(!said.iter().any(|l| l.starts_with("pms-rock: drawing") || l == "pms-rock: racing"), "and its words aren't: {said:?}");
            }
        }
    }

    /// What ATTRACT's rounds are counted in, and Smart-o-Matic waits for: each demo or race a game says it's shown is counted (and
    /// said on, as `POOM showed demo <n>`, `ROCK showed race <n>`), and each it begins is said (POOM's speed demos, its own, and
    /// ROCK's races alike); and the console's own clock says one's over for a game that's said nothing of one for longer than any
    /// takes, counting only while it's awake.
    #[test]
    fn a_games_rounds_are_counted_for_attract() {
        let (racing, gl, rounds) = (AtomicBool::new(false), games::Heard::default(), AtomicU32::new(0));
        assert!(heard(Kind::Poom, "pms-poom: attract: shown 1", &[], &racing, &gl, &rounds));
        assert!(heard(Kind::Rock, "pms-rock: attract: shown 1, and a key ended it", &[], &racing, &gl, &rounds));
        assert_eq!(rounds.load(Ordering::Relaxed), 2);
        for began in ["pms-poom: showing demo 0", "pms-poom: showing its own demo 3", "pms-poom: showing no demo"] {
            assert!(heard(Kind::Poom, began, &["1.lmp".into()], &racing, &gl, &rounds), "{began}");
        }
        assert!(heard(Kind::Rock, "pms-rock: racing", &[], &racing, &gl, &rounds) && heard(Kind::Rock, "pms-rock: racing", &[], &racing, &gl, &rounds));
        assert_eq!(rounds.load(Ordering::Relaxed), 2, "beginning one isn't one shown");
        assert_eq!((Kind::Poom.show(), Kind::Rock.show()), ("demo", "race"));
        let home = Home::new("rounds", false);
        let pictures = Pictures::unnamed().unwrap();
        let mut game = Game::start(&stub(), &Cartridge::Rock, &Homes { rock: Some(home.0.clone()) }, &pictures, None, pms_spawn::power::WINDOWS).expect("it starts");
        assert!(game.tell(Said::Wake));
        game.resting = false;
        assert!(soon(|| game.rounds.load(Ordering::Relaxed) >= 1), "a race shown is a round");
        game.round_clock();
        assert_eq!(game.awake, Duration::ZERO, "and its clock starts again");
        game.child.kill();
        game.child.wait();
        // Asleep, past the longest race, the clock doesn't go; awake, it says one's over.
        let said = game.rounds.load(Ordering::Relaxed);
        (game.rounds_seen, game.resting, game.awake_from) = (said, true, None);
        game.awake = game.kind.longest_show() - Duration::from_millis(5);
        std::thread::sleep(Duration::from_millis(20));
        game.round_clock();
        assert_eq!(game.rounds.load(Ordering::Relaxed), said, "asleep");
        game.resting = false;
        game.round_clock();
        std::thread::sleep(Duration::from_millis(20));
        game.round_clock();
        assert_eq!((game.rounds.load(Ordering::Relaxed), game.awake), (said + 1, Duration::ZERO), "awake");
    }

    /// POOM's command line is as it was: the IWAD, the pictures' handle, and the speed demos the daemon checked.
    #[test]
    fn poom_is_started_as_it_was() {
        let home = Home::new("poom", false);
        let iwad = home.0.join("Data").join("software");
        std::fs::write(&iwad, "IWAD").unwrap();
        let pictures = Pictures::unnamed().unwrap();
        let mut game = Game::start(&stub(), &Cartridge::Poom(iwad.to_string_lossy().into_owned()), &Homes::default(), &pictures, None, pms_spawn::power::WINDOWS).expect("it starts");
        assert!(game.tell(Said::Wake));
        let mut seen = Vec::new();
        assert!(soon(|| pictures.newest(0, &mut seen).is_some_and(|(_, at)| at == (link::ACROSS, link::DOWN))));
        assert!(!game.racing.load(Ordering::Relaxed));
        game.end();
        // Without ROCK's home, there's no ROCK.
        assert!(Game::start(&stub(), &Cartridge::Rock, &Homes::default(), &pictures, None, 0).is_none());
        assert!(Game::start(&home.0.join("no such game.exe"), &Cartridge::Rock, &Homes { rock: Some(home.0.clone()) }, &pictures, None, 0).is_none());
    }

    /// ROCK that falls over with the graphics card's OpenGL before its first picture is started again in software, passed to it
    /// as `--gl software` while the console runs, and the fall remembered in its home; and only once, however it goes after.
    #[test]
    fn rock_that_falls_over_with_the_card_comes_back_in_software_once() {
        let home = Home::new("fallback", false);
        std::fs::write(home.0.join("Data").join("falls-on-card"), "").unwrap();
        let homes = Homes { rock: Some(home.0.clone()) };
        let pictures = Pictures::unnamed().unwrap();
        let mut game = Game::start(&stub(), &Cartridge::Rock, &homes, &pictures, None, pms_spawn::power::WINDOWS).expect("it starts");
        let mut how = None;
        assert!(soon(|| {
            how = game.over();
            how.is_some()
        }));
        assert_eq!(how, Some(false), "it fell over with the card");
        assert!(game.falls_back(), "and that's the card's doing");
        assert!(!game.falls_back(), "once");
        let remembered = games::Remembered::read(&home.0, games::FELL_ONCE).expect("remembered in its home");
        assert!(!remembered.sandboxed && remembered.why.contains("before its first picture") && remembered.why.contains("0xc0000005"), "{remembered:?}");
        assert!(remembered.console.is_some_and(|(pid, _)| pid == std::process::id()) && !home.0.join(games::REMEMBERED).exists(), "once, for this console");
        // Again: told software, it draws at software's size, and falling over now isn't falling back.
        let mut game = Game::start(&stub(), &Cartridge::Rock, &homes, &pictures, None, pms_spawn::power::WINDOWS).expect("it starts again");
        assert!(game.tell(Said::Wake));
        let mut seen = Vec::new();
        assert!(soon(|| pictures.newest(0, &mut seen).is_some_and(|(_, at)| at == (320, 200))), "in software");
        game.pictured();
        assert!(game.tell(Said::Key { down: true, key: b'q' }));
        assert!(soon(|| game.over().is_some()));
        assert!(!game.falls_back(), "never round and round");
        assert!(home.0.join(games::FELL_ONCE).is_file() && !home.0.join(games::REMEMBERED).exists());
    }
}
