//! The games the console plays, each a program of its own beside it, and what's in it now (a `Cartridge`): which game, and for
//! POOM which of Doom's games. All of them speak the same link (poom::link, and LINK.md for a
//! game's side): their pictures in the memory the console makes, what's done at its window down their stdin, and their words
//! up their stderr. What differs is here: the program, its command line, how its picture's seen, its sandbox's mitigations,
//! and what its words mean.
//!
//! - **POOM** (pms-poom.exe): Doom's games on room, a Rust port of the Doom engine. `pms-poom <iwad> <pictures> [demo...]`.
//!   Draws nothing itself, so sandboxed it starts without windows or drawing at all (win32k off).
//! - **ROCK** (pms-rock.exe): the PIMPBOX's name for Iliyas Jorio's port of Pangea Software's Cro-Mag Rally (the licence grants
//!   no trademark). It draws with OpenGL, so sandboxed it keeps win32k, and loses fonts and low-label images instead.
//!
//! ROCK's OpenGL (`Drawing`): the graphics card's, where its driver will have it, and Microsoft's software one where it won't.
//! ROCK sees for itself what the card's hasn't got, and does without it a step at a time (pms-pimpbox/rock's sdl_stand_in.c);
//! what it can't see coming is a driver that falls over. So when ROCK falls over with the card's OpenGL before it's shown
//! anything (or only just), the console starts it again at once in software, once, and keeps it there until the console itself
//! starts again. One fall can be bad luck (a card's OpenGL can hang as it starts, while other programs start video on the
//! same card): so that's only remembered in ROCK's home (`card-fell-once.txt`), for a week. Falling
//! over so a second time within that week, with the same graphics driver and ROCK's sandbox as it was, is no bad luck: then
//! later starts go straight to software (`software.txt`) until a week's gone by from the second, the graphics driver changes, or
//! ROCK's sandbox is switched on or off. Either way it's said (the daemon raises a notice, the settings and the PIMPBOX card
//! say so), and deleting what was written (the settings' "try the card again") has the next start try the card, this console
//! or the next. It's never tried round and round: a game that falls over in software too falls over as any game does, a
//! quarter of a minute and more between tries.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// A game the console can play.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Poom,
    Rock,
}

impl Kind {
    /// What it's called where the console says what it's doing: `POOM started`, `ROCK played`.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Poom => "POOM",
            Kind::Rock => "ROCK",
        }
    }

    /// Its program, beside the console.
    pub fn exe(self) -> &'static str {
        match self {
            Kind::Poom => "pms-poom.exe",
            Kind::Rock => "pms-rock.exe",
        }
    }

    /// How wide a picture `size` of it is to be seen, against how tall: Doom's was 4:3 on a screen of its day, whatever its
    /// pixels' shape; ROCK's pixels are square, at either size it draws.
    pub fn shape(self, (across, down): (usize, usize)) -> f32 {
        match self {
            Kind::Poom => 4.0 / 3.0,
            Kind::Rock => across as f32 / down.max(1) as f32,
        }
    }

    /// The mitigations it's started with in its sandbox, beyond the usual: POOM draws nothing, and is started without win32k.
    /// ROCK draws with OpenGL, which needs it; but it does without fonts other than Windows' own, and images marked low, both
    /// tried with the graphics card's driver. Never without dynamic code (ACG): NVIDIA's driver falls over making its context.
    /// And ROCK's strict handle checks aren't set as it starts but by ROCK itself, once its OpenGL has started, as Chromium and
    /// Firefox do for their GPU processes: a graphics driver may trip them while it starts.
    /// Once on they stay on: nothing can turn them off again.
    pub fn mitigations(self) -> u64 {
        use pms_spawn::mitigate::*;
        match self {
            Kind::Poom => USUAL | NO_WIN32K,
            Kind::Rock => (USUAL & !STRICT_HANDLES) | NO_FONTS | NO_LOW_LABEL_IMAGES,
        }
    }

    /// Whether it's kept out of efficiency mode until it's showing something that moves: ROCK, until it says it's racing. One
    /// start in efficiency mode took most of a minute to load on a busy PC, where it takes a second otherwise.
    pub fn loads_in_a_hurry(self) -> bool {
        self == Kind::Rock
    }

    /// What it shows by itself, one at a time, as the console says it's shown one (`POOM showed demo 2`): POOM's demos, its speed
    /// demos or the game's own, and ROCK's races. ATTRACT's round is so many of them, and Smart-o-Matic waits for one to end.
    pub fn show(self) -> &'static str {
        match self {
            Kind::Poom => "demo",
            Kind::Rock => "race",
        }
    }

    /// How long one of its demos or races may go on, awake, without its saying it's shown one (`Word::Shown`), before the console
    /// says so itself: longer than nearly any takes (a demo of the game's own, a minute or two, a speed demo mostly less, and the
    /// odd one more; a race of about 50 s), for one that's stuck. As long, for POOM's round of two demos, as its whole title loop
    /// had when that was its round. A game that can't say would get 30 seconds.
    pub fn longest_show(self) -> std::time::Duration {
        match self {
            Kind::Poom => std::time::Duration::from_secs(6 * 60),
            Kind::Rock => std::time::Duration::from_secs(4 * 60),
        }
    }
}

/// What's in the console: a game, and for POOM, the IWAD it plays.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Cartridge {
    Poom(String),
    Rock,
}

/// How ROCK is written where a cartridge is: on the console's command line, and in what its screen says (`game\trock`).
pub const ROCK: &str = "rock";

impl Cartridge {
    pub fn kind(&self) -> Kind {
        match self {
            Cartridge::Poom(_) => Kind::Poom,
            Cartridge::Rock => Kind::Rock,
        }
    }

    /// As it's written on the console's command line and on its screen: an IWAD's path, or `rock`.
    pub fn parse(said: &str) -> Cartridge {
        if said.eq_ignore_ascii_case(ROCK) { Cartridge::Rock } else { Cartridge::Poom(said.to_string()) }
    }
}

/// What a game's words on its stderr are to the console.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Word {
    /// POOM's showing the `n`th of the speed demos it was given, or no demo at all (its title, a page, or it's being played).
    Demo(Option<usize>),
    /// POOM's showing one of the game's own demos (its DEMO<n>), none of those it was given.
    OwnDemo(usize),
    /// ROCK has its OpenGL: the graphics card's, or Microsoft's software one (GDI Generic); and the size it draws at.
    Drawing { card: bool, size: (usize, usize) },
    /// ROCK's starting the graphics card's OpenGL: from now on, falling over is the card's doing, not its data's.
    TryingCard,
    /// ROCK's drawing in software, and why: told to, or the card's OpenGL can't be had or gives nothing back.
    Software(String),
    /// What ROCK's OpenGL is, and how it draws and reads back: `4.6, from AMD: into a framebuffer object, ...` (never the card).
    OpenGl(String),
    /// ROCK's showing a race: from now on, it may be in efficiency mode.
    Racing,
    /// It's shown its `n`th demo or race to its end (`Kind::show`): ROCK a race of its self-running demo, POOM a demo of its title
    /// loop, whichever. ATTRACT's round is so many.
    Shown(u32),
    /// Something's happened in a game somebody's playing, for the PIMPBOX's achievements: `kill monster=troop weapon=pistol`,
    /// `finished place=1 ...` (the interface's section 5 has them all), as it was said.
    Event(String),
    /// Anything else: kept, for when it falls over.
    Other,
}

/// What a game says happened (`pms-<game>: event <what>`), if it's as an event's words are: short, and only letters, digits,
/// spaces and `=/.-_`. The daemon reads it as carefully again: it's what a sandboxed program said.
fn event(what: &str) -> Word {
    let what = what.trim_end();
    let fits = !what.is_empty() && what.len() <= 200 && what.bytes().all(|b| b.is_ascii_alphanumeric() || b" =/.-_".contains(&b));
    if fits { Word::Event(what.to_string()) } else { Word::Other }
}

/// What `line`, said by a game of `kind` on its stderr, means.
pub fn word(kind: Kind, line: &str) -> Word {
    // What happens in a game somebody's playing, for the achievements: each game's own.
    let events = match kind {
        Kind::Poom => "pms-poom: event ",
        Kind::Rock => "pms-rock: event ",
    };
    if let Some(what) = line.strip_prefix(events) {
        return event(what);
    }
    match kind {
        Kind::Poom => {
            if let Some(n) = line.strip_prefix("pms-poom: showing demo ").and_then(|n| n.trim().parse::<usize>().ok()) {
                return Word::Demo(Some(n));
            }
            if line.starts_with("pms-poom: showing no demo") {
                return Word::Demo(None);
            }
            if let Some(n) = line.strip_prefix("pms-poom: showing its own demo ").and_then(|n| n.trim().parse::<usize>().ok()) {
                return Word::OwnDemo(n);
            }
            if let Some(n) = line.strip_prefix("pms-poom: attract: shown ").and_then(|n| n.trim().parse().ok()) {
                return Word::Shown(n);
            }
            Word::Other
        }
        Kind::Rock => {
            let Some(said) = line.strip_prefix("pms-rock: ") else { return Word::Other };
            let said = said.trim_end();
            if let Some(how) = said.strip_prefix("drawing ") {
                let (card, size) = how.split_once(' ').unwrap_or((how, ""));
                let size = size.split_once('x').and_then(|(a, d)| Some((a.trim().parse().ok()?, d.trim().parse().ok()?)));
                return match (card, size) {
                    ("gpu", Some(size)) => Word::Drawing { card: true, size },
                    ("software", Some(size)) => Word::Drawing { card: false, size },
                    _ => Word::Other,
                };
            }
            if said == "racing" {
                return Word::Racing;
            }
            if said == "trying gpu" {
                return Word::TryingCard;
            }
            if let Some(why) = said.strip_prefix("software, because ") {
                return Word::Software(why.to_string());
            }
            if let Some(what) = said.strip_prefix("OpenGL ").filter(|w| w.starts_with(|c: char| c.is_ascii_digit())) {
                return Word::OpenGl(what.to_string());
            }
            if let Some(n) = said.strip_prefix("attract: shown ").and_then(|n| n.split(|c: char| !c.is_ascii_digit()).next()).and_then(|n| n.parse().ok()) {
                return Word::Shown(n);
            }
            Word::Other
        }
    }
}

/// A number the console's games take as given, different each time: for ROCK's self-running demo, which track and car.
pub fn seed() -> u32 {
    use std::hash::{BuildHasher, Hasher};
    let mut dice = std::collections::hash_map::RandomState::new().build_hasher();
    dice.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos()));
    dice.finish() as u32
}

/// What ROCK has said of its OpenGL as it started, heard on the thread that reads its stderr (`hear`), for `Drawing` to go by
/// if it falls over.
#[derive(Default, Debug)]
pub struct Heard {
    /// It's started the graphics card's OpenGL.
    trying_card: AtomicBool,
    /// It's drawing in software, whatever it was told.
    software: AtomicBool,
    /// Its OpenGL's version and vendor, as it said them: `4.6, from AMD`.
    opengl: Mutex<String>,
}

impl Heard {
    pub fn hear(&self, word: &Word) {
        match word {
            Word::TryingCard => self.trying_card.store(true, Ordering::Relaxed),
            Word::Drawing { card: false, .. } | Word::Software(_) => self.software.store(true, Ordering::Relaxed),
            Word::OpenGl(what) => {
                if let Ok(mut opengl) = self.opengl.lock() {
                    *opengl = what.split(':').next().unwrap_or_default().to_string();
                }
            }
            _ => {}
        }
    }
}

/// The file in ROCK's home that says it draws in software on this PC for a week, as the console found when the card's OpenGL
/// fell over a second time within a week. pms/src/rock.rs reads it too, for the settings and the daemon to say, and deletes it
/// when you ask for the card to be tried again. ROCK's sandbox may read it, and not write it: it's the console's.
pub const REMEMBERED: &str = "software.txt";

/// And the one that says the card's OpenGL fell over here once, for a week: what tells a second fall from bad luck. It names the
/// console that fell back (`console`), which keeps ROCK in software while it runs; pms/src/rock.rs reads that for the settings
/// and the daemon, and deletes it with `software.txt`.
pub const FELL_ONCE: &str = "card-fell-once.txt";

/// How long ROCK stays in software after the card's OpenGL fell over a second time, before it's tried again; and how long the
/// first fall is remembered, for a second to be counted against.
const REMEMBERED_FOR: u64 = 7 * 24 * 60 * 60;

/// How soon ROCK has to fall over with the card's OpenGL for that to count as the card's doing: before it's put up a picture,
/// and this soon after it started (it loads, and draws while it does, in a second or two; one that falls over later, while
/// it's resting with nobody watching, isn't falling over at its first frames); or this soon after its first picture.
const EARLY_UNSEEN: Duration = Duration::from_secs(60);
const EARLY_SEEN: Duration = Duration::from_secs(10);

/// ROCK's homes (there's one) that have fallen back to software since the console started, each with the file that says so
/// (`FELL_ONCE`, or `REMEMBERED` for a second fall), if it could be written: they stay in software while it runs, so that it's
/// never tried round and round. Unless that file's been deleted since: you've asked for the card to be tried again.
static FELL_BACK: Mutex<Vec<(PathBuf, Option<&'static str>)>> = Mutex::new(Vec::new());

/// Whether ROCK's fallen back to software here since the console started, and the file that says so, if it could be written.
fn fell_back_here(home: &Path) -> Option<Option<&'static str>> {
    FELL_BACK.lock().ok()?.iter().find(|(h, _)| h == home).map(|(_, file)| *file)
}

/// What `software.txt` or `card-fell-once.txt` says: since when ROCK's drawn in software here (seconds since 1970), whether it
/// fell over in its sandbox, the graphics drivers then (`drivers`), and why.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Remembered {
    pub since: u64,
    pub sandboxed: bool,
    pub drivers: String,
    pub why: String,
    /// `software.txt`'s: when the card's OpenGL first fell over here, within the week before `since`. One without it was
    /// written by a console from before a second fall was what it took (0.1.10 and before), for one fall: it's taken as that.
    pub first: Option<u64>,
    /// `card-fell-once.txt`'s: the console that fell back, which keeps ROCK in software while it runs: its process's number, and
    /// when it started (FILETIME ticks), which tell it from another given the same number later.
    pub console: Option<(u32, u64)>,
}

impl Remembered {
    /// What `file` (`REMEMBERED` or `FELL_ONCE`) in ROCK's home says, if it's there and says when.
    pub fn read(home: &Path, file: &str) -> Option<Remembered> {
        let text = std::fs::read_to_string(home.join(file)).ok()?;
        let value = |key: &str| text.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix('\t')).map(str::trim);
        let console = value("console").and_then(|c| c.split_once(char::is_whitespace)).and_then(|(pid, started)| Some((pid.trim().parse().ok()?, started.trim().parse().ok()?)));
        Some(Remembered {
            since: value("since")?.parse().ok()?,
            sandboxed: value("sandboxed") == Some("yes"),
            drivers: value("drivers").unwrap_or_default().to_string(),
            why: value("why").unwrap_or_default().to_string(),
            first: value("first").and_then(|f| f.parse().ok()),
            console,
        })
    }

    /// Written whole, as `file` (`REMEMBERED` or `FELL_ONCE`): by way of a file beside it, so that one cut short is never what's
    /// read.
    pub fn write(&self, home: &Path, file: &str) -> Result<(), String> {
        let about = if file == FELL_ONCE {
            "# The graphics card's OpenGL fell over here once as ROCK started, and the PIMPBOX's console that wrote this (`console`) has it\n# draw with Microsoft's software OpenGL until it starts again. Falling over so again within a week of `since` has it draw so\n# here for a week."
        } else {
            "# ROCK draws with Microsoft's software OpenGL on this PC: its graphics card's fell over here twice within a week (`first`, then\n# `since`). The PIMPBOX's console wrote this, and tries the card's again a week after `since`, once the graphics driver changes,\n# or if this is deleted."
        };
        let mut text = format!("{about}\nsince\t{}\nsandboxed\t{}\ndrivers\t{}\nwhy\t{}\n", self.since, if self.sandboxed { "yes" } else { "no" }, self.drivers, self.why.replace(['\n', '\r', '\t'], " "));
        if let Some(first) = self.first {
            text.push_str(&format!("first\t{first}\n"));
        }
        if let Some((pid, started)) = self.console {
            text.push_str(&format!("console\t{pid} {started}\n"));
        }
        let (to, writing) = (home.join(file), home.join(format!("{file}.new")));
        std::fs::write(&writing, text).and_then(|()| std::fs::rename(&writing, &to)).map_err(|e| {
            let _ = std::fs::remove_file(&writing);
            format!("{file}: {e}")
        })
    }

    pub fn forget(home: &Path, file: &str) {
        let _ = std::fs::remove_file(home.join(file));
    }

    /// Why it's no longer to be gone by, if it isn't: a week's gone by (or the clock's gone back past it), ROCK's sandbox has been
    /// switched on or off since, or the graphics drivers aren't the ones it fell over with.
    pub fn stale(&self, now: u64, sandboxed: bool, drivers: &str) -> Option<String> {
        if now < self.since || now - self.since >= REMEMBERED_FOR {
            return Some("a week has gone by since it fell over with it".into());
        }
        if sandboxed != self.sandboxed {
            return Some(format!("its sandbox is switched {} now, and it fell over {} it", if sandboxed { "on" } else { "off" }, if self.sandboxed { "in" } else { "out of" }));
        }
        if !drivers.is_empty() && drivers != self.drivers {
            return Some("the graphics driver has changed since it fell over with it".into());
        }
        None
    }

    /// The day it's tried again by, at the latest.
    fn until(&self) -> String {
        local_day(self.since + REMEMBERED_FOR)
    }
}

/// Seconds since 1970, now.
fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// This console, as `card-fell-once.txt` names it: its process's number, and when it started (FILETIME ticks).
fn this_console() -> (u32, u64) {
    use windows::Win32::Foundation::FILETIME;
    use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
    let (mut started, mut ended, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
    let _ = unsafe { GetProcessTimes(GetCurrentProcess(), &mut started, &mut ended, &mut kernel, &mut user) };
    (std::process::id(), (u64::from(started.dwHighDateTime) << 32) | u64::from(started.dwLowDateTime))
}

/// A day as `2001-02-03`, from seconds since 1970, as it is here (Windows' time zone, with its summer time on that day); in UTC,
/// and saying so, if Windows can't say.
fn local_day(seconds: u64) -> String {
    let ticks = (seconds + 11_644_473_600) * 10_000_000;
    let file = [ticks as u32, (ticks >> 32) as u32];
    let (mut utc, mut here) = ([0u16; 8], [0u16; 8]);
    let made = unsafe { FileTimeToSystemTime(file.as_ptr(), utc.as_mut_ptr()) != 0 && SystemTimeToTzSpecificLocalTime(std::ptr::null(), utc.as_ptr(), here.as_mut_ptr()) != 0 };
    // SYSTEMTIME: year, month, day of the week, day, ...
    if made { format!("{:04}-{:02}-{:02}", here[0], here[1], here[3]) } else { format!("{} UTC", day(seconds)) }
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn FileTimeToSystemTime(file: *const u32, system: *mut u16) -> i32;
    fn SystemTimeToTzSpecificLocalTime(zone: *const std::ffi::c_void, utc: *const u16, local: *mut u16) -> i32;
}

/// A day as `2001-02-03` (UTC), from seconds since 1970.
fn day(seconds: u64) -> String {
    // Howard Hinnant's days-to-civil, for the days since 1970.
    let z = (seconds / 86_400) as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

/// ROCK's OpenGL for one start of it: told to draw in software (`--gl software`) or not, and what it's heard to say, for
/// whether falling over then is the card's doing (`fall_back`).
pub struct Drawing {
    home: PathBuf,
    sandboxed: bool,
    told_software: bool,
    started: Instant,
    first_picture: Option<Instant>,
    code: Option<u32>,
    heard: Arc<Heard>,
}

impl Drawing {
    /// How ROCK, at home in `home` and in its sandbox or not, is to start: with the card's OpenGL, unless it fell over with it
    /// since the console started, or twice here lately, as the drivers are now. What's remembered that no longer holds is
    /// forgotten, and that's said.
    pub fn choose(home: &Path, sandboxed: bool, heard: Arc<Heard>) -> Drawing {
        let told_software = Drawing::told_software(home, sandboxed, now(), &drivers());
        Drawing { home: home.to_path_buf(), sandboxed, told_software, started: Instant::now(), first_picture: None, code: None, heard }
    }

    /// `choose`'s answer, `now` (seconds since 1970) with the drivers as they are (`drivers`).
    fn told_software(home: &Path, sandboxed: bool, now: u64, drivers: &str) -> bool {
        match fell_back_here(home) {
            // What said so has been deleted since: you've asked for the card to be tried again (or its data was removed).
            Some(Some(file)) if !home.join(file).is_file() => {
                if let Ok(mut homes) = FELL_BACK.lock() {
                    homes.retain(|(h, _)| h != home);
                }
                eprintln!("pms-pimpbox: ROCK tries the graphics card's OpenGL again, as what kept it in software has been deleted");
            }
            Some(_) => {
                eprintln!("pms-pimpbox: ROCK draws with Microsoft's software OpenGL, as the graphics card's fell over since the console started");
                return true;
            }
            None => {}
        }
        // The card's fallen over here once: that's counted for a week, with these drivers and the sandbox as it was.
        if let Some(once) = Remembered::read(home, FELL_ONCE)
            && let Some(why) = once.stale(now, sandboxed, drivers)
        {
            Remembered::forget(home, FELL_ONCE);
            eprintln!("pms-pimpbox: ROCK forgets that the graphics card's OpenGL fell over here once: {why}");
        }
        let Some(remembered) = Remembered::read(home, REMEMBERED) else { return false };
        // One from before a second fall was what it took: one fall, which is counted as such from now on.
        if remembered.first.is_none() {
            Remembered::forget(home, REMEMBERED);
            match remembered.stale(now, sandboxed, drivers) {
                Some(why) => eprintln!("pms-pimpbox: ROCK tries the graphics card's OpenGL again: {why}"),
                None => {
                    if Remembered::read(home, FELL_ONCE).is_none() {
                        let _ = Remembered { console: None, ..remembered }.write(home, FELL_ONCE);
                    }
                    eprintln!("pms-pimpbox: ROCK tries the graphics card's OpenGL again: it fell over here once, and it takes twice within a week to keep it in software");
                }
            }
            return false;
        }
        match remembered.stale(now, sandboxed, drivers) {
            Some(why) => {
                Remembered::forget(home, REMEMBERED);
                eprintln!("pms-pimpbox: ROCK tries the graphics card's OpenGL again: {why}");
                false
            }
            None => {
                eprintln!(
                    "pms-pimpbox: ROCK draws with Microsoft's software OpenGL, as the graphics card's fell over here twice within a week, the last time on {} ({}): the card's is tried again from {}, or once the graphics driver changes",
                    local_day(remembered.since),
                    remembered.why,
                    remembered.until()
                );
                true
            }
        }
    }

    /// What goes on its command line for it.
    pub fn args(&self) -> &'static [&'static str] {
        if self.told_software { &["--gl", "software"] } else { &[] }
    }

    /// It's put up a picture: the first counts.
    pub fn pictured(&mut self) {
        self.first_picture.get_or_insert_with(Instant::now);
    }

    /// It's ended, with this exit code.
    pub fn ended(&mut self, code: u32) {
        self.code = Some(code);
    }

    /// It fell over: whether that was the graphics card's OpenGL's doing, early on, so that it's to be started again at once in
    /// software, as it will be until the console starts again; or, the second time within a week, here for a week (remembered,
    /// and said). Only ever once: not if it was told software, or chose it itself, or fell over before it tried the card (its
    /// data, say), or later than its first frames.
    pub fn fall_back(&self) -> bool {
        self.fall_back_at(now(), &drivers())
    }

    /// `fall_back`, `now` (seconds since 1970) with the drivers as they are (`drivers`).
    fn fall_back_at(&self, now: u64, drivers: &str) -> bool {
        let heard = &self.heard;
        if self.told_software || fell_back_here(&self.home).is_some() || heard.software.load(Ordering::Relaxed) || !heard.trying_card.load(Ordering::Relaxed) {
            return false;
        }
        let (when, early) = match self.first_picture {
            None => ("before its first picture".to_string(), self.started.elapsed() < EARLY_UNSEEN),
            Some(at) => (format!("{} s after its first picture", at.elapsed().as_secs()), at.elapsed() < EARLY_SEEN),
        };
        if !early {
            return false;
        }
        let code = self.code.map_or(String::new(), |c| format!(", exit code {c:#x}{}", if c == 0xC000_0005 { " (an access violation)" } else { "" }));
        let opengl = heard.opengl.lock().map(|o| o.clone()).unwrap_or_default();
        let with = if opengl.is_empty() { String::new() } else { format!(", with OpenGL {opengl}") };
        let why = format!("it fell over {when}{code}{with}, {}", if self.sandboxed { "in its sandbox" } else { "with its sandbox switched off" });
        let fell = Remembered { since: now, sandboxed: self.sandboxed, drivers: drivers.to_string(), why: why.clone(), first: None, console: None };
        // Once before, within the week, with these drivers and the sandbox as it is: that's no bad luck, and it's a week.
        let before = Remembered::read(&self.home, FELL_ONCE).filter(|once| once.stale(now, self.sandboxed, drivers).is_none());
        let (written, kept) = match before {
            Some(before) => {
                let week = Remembered { first: Some(before.since), ..fell };
                match week.write(&self.home, REMEMBERED) {
                    Ok(()) => {
                        Remembered::forget(&self.home, FELL_ONCE);
                        (Some(REMEMBERED), format!("and, as it fell over so here on {} too, draws so here from now on, until {} or the graphics driver changes", local_day(before.since), week.until()))
                    }
                    Err(e) => (None, format!("until the console starts again, though its falling over so twice couldn't be remembered for its next start ({e})")),
                }
            }
            None => {
                let once = Remembered { console: Some(this_console()), ..fell };
                match once.write(&self.home, FELL_ONCE) {
                    Ok(()) => (Some(FELL_ONCE), format!("until the console starts again; if it falls over so again by {}, it draws so here for a week", once.until())),
                    Err(e) => (None, format!("until the console starts again, though that couldn't be remembered ({e})")),
                }
            }
        };
        if let Ok(mut homes) = FELL_BACK.lock() {
            homes.push((self.home.clone(), written));
        }
        eprintln!("pms-pimpbox: ROCK fell over with the graphics card's OpenGL ({why}): starting it again with Microsoft's software OpenGL, {kept}");
        true
    }
}

/// What the graphics drivers here are, as a short mark: each display adapter's device, its driver's version and the OpenGL
/// driver it names, as Windows keeps them for it, hashed together. Only ever compared, to tell when they change: never said
/// or written down but as the mark, as what it's made from names the card.
pub fn drivers() -> String {
    let mut found: Vec<Vec<u8>> = Vec::new();
    for i in 0..64 {
        let mut device = DisplayDevice { cb: size_of::<DisplayDevice>() as u32, ..DisplayDevice::default() };
        if unsafe { EnumDisplayDevicesW(std::ptr::null(), i, &mut device, 0) } == 0 {
            break;
        }
        let key = String::from_utf16_lossy(&device.key[..device.key.iter().position(|c| *c == 0).unwrap_or(device.key.len())]);
        // `\Registry\Machine\System\CurrentControlSet\Control\Video\{...}\0000`: under HKEY_LOCAL_MACHINE.
        let Some(at) = key.to_ascii_lowercase().find(r"\registry\machine\").map(|at| at + r"\registry\machine\".len()) else { continue };
        let mut mark = key[at..].to_ascii_lowercase().into_bytes();
        for value in ["MatchingDeviceId", "DriverVersion", "OpenGLDriverName"] {
            mark.push(0);
            mark.extend(registry_value(&key[at..], value));
        }
        if !found.contains(&mark) {
            found.push(mark);
        }
    }
    if found.is_empty() {
        return String::new();
    }
    found.sort();
    let hash = found.iter().flatten().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0000_0100_0000_01b3));
    format!("{hash:016x}")
}

/// A value under HKEY_LOCAL_MACHINE\`key`, as it's stored, whatever its type: nothing if it isn't there.
fn registry_value(key: &str, value: &str) -> Vec<u8> {
    let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
    let (key, value) = (wide(key), wide(value));
    let mut size = 0u32;
    // RRF_RT_ANY, and not expanded: as it is.
    let flags = 0x0000_ffff | 0x1000_0000;
    if unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, key.as_ptr(), value.as_ptr(), flags, std::ptr::null_mut(), std::ptr::null_mut(), &mut size) } != 0 || size == 0 {
        return Vec::new();
    }
    let mut data = vec![0u8; size as usize];
    if unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, key.as_ptr(), value.as_ptr(), flags, std::ptr::null_mut(), data.as_mut_ptr().cast(), &mut size) } != 0 {
        return Vec::new();
    }
    data.truncate(size as usize);
    data
}

/// DISPLAY_DEVICEW.
#[repr(C)]
struct DisplayDevice {
    cb: u32,
    name: [u16; 32],
    string: [u16; 128],
    flags: u32,
    id: [u16; 128],
    key: [u16; 128],
}

impl Default for DisplayDevice {
    fn default() -> DisplayDevice {
        DisplayDevice { cb: 0, name: [0; 32], string: [0; 128], flags: 0, id: [0; 128], key: [0; 128] }
    }
}

const HKEY_LOCAL_MACHINE: isize = 0x8000_0002u32 as i32 as isize;

#[link(name = "user32")]
unsafe extern "system" {
    fn EnumDisplayDevicesW(device: *const u16, index: u32, info: *mut DisplayDevice, flags: u32) -> i32;
}

#[link(name = "advapi32")]
unsafe extern "system" {
    fn RegGetValueW(key: isize, sub: *const u16, value: *const u16, flags: u32, kind: *mut u32, data: *mut std::ffi::c_void, size: *mut u32) -> i32;
}

/// Dev-only: what the console's command line has as `--rock-dev "<switches>"` (which the daemon never gives it) goes on ROCK's,
/// word by word: Boot.cpp's `--dev-*`, for trying on a PC that has everything what ROCK does on one that hasn't.
static DEV: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();

pub fn take_dev(args: &[String]) {
    let _ = DEV.set(dev_from(args));
}

fn dev_from(args: &[String]) -> Vec<String> {
    args.windows(2).filter(|w| w[0] == "--rock-dev").flat_map(|w| w[1].split_whitespace().map(str::to_string)).collect()
}

pub fn dev() -> &'static [String] {
    DEV.get().map_or(&[], Vec::as_slice)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cartridge_is_rock_or_an_iwad() {
        assert_eq!(Cartridge::parse("rock"), Cartridge::Rock);
        assert_eq!(Cartridge::parse("ROCK"), Cartridge::Rock);
        assert_eq!(Cartridge::parse(r"C:\games\doom2.wad"), Cartridge::Poom(r"C:\games\doom2.wad".into()));
        assert_eq!(Cartridge::parse(r"C:\games\rock").kind(), Kind::Poom, "a path is a path, whatever it ends in");
    }

    #[test]
    fn each_game_is_seen_in_its_own_shape() {
        assert_eq!(Kind::Poom.shape((640, 400)), 4.0 / 3.0);
        assert_eq!(Kind::Rock.shape((640, 400)), 1.6);
        assert_eq!(Kind::Rock.shape((320, 200)), 1.6);
        assert_eq!(Kind::Rock.shape((320, 0)), 320.0, "a size that can't be is no division by nothing");
    }

    #[test]
    fn rock_keeps_win32k_and_poom_doesnt() {
        use pms_spawn::mitigate::*;
        assert_ne!(Kind::Poom.mitigations() & NO_WIN32K, 0);
        assert_eq!(Kind::Rock.mitigations() & NO_WIN32K, 0, "OpenGL needs user32 and gdi32");
        let rest = USUAL & !STRICT_HANDLES;
        assert_eq!(Kind::Rock.mitigations() & (NO_FONTS | NO_LOW_LABEL_IMAGES | rest), NO_FONTS | NO_LOW_LABEL_IMAGES | rest);
        assert_eq!(Kind::Rock.mitigations() & STRICT_HANDLES, 0, "ROCK turns those on itself, once its OpenGL's started");
        assert_ne!(Kind::Poom.mitigations() & STRICT_HANDLES, 0);
    }

    /// The words, as pms-pimpbox/LINK.md writes them down.
    #[test]
    fn a_games_words_are_read_as_the_interface_says() {
        assert_eq!(word(Kind::Poom, "pms-poom: showing demo 2"), Word::Demo(Some(2)));
        assert_eq!(word(Kind::Poom, "pms-poom: showing no demo"), Word::Demo(None));
        assert_eq!(word(Kind::Poom, "pms-poom: showing its own demo 3"), Word::OwnDemo(3));
        assert_eq!(word(Kind::Poom, "pms-poom: showing its own demo"), Word::Other);
        assert_eq!(word(Kind::Poom, "pms-rock: racing"), Word::Other, "each game's own words only");
        assert_eq!(word(Kind::Poom, "pms-poom: attract: shown 2"), Word::Shown(2));
        assert_eq!(word(Kind::Poom, "pms-rock: attract: shown 2"), Word::Other);
        assert_eq!(word(Kind::Rock, "pms-rock: drawing gpu 640x400"), Word::Drawing { card: true, size: (640, 400) });
        assert_eq!(word(Kind::Rock, "pms-rock: drawing software 320x200\r"), Word::Drawing { card: false, size: (320, 200) });
        assert_eq!(word(Kind::Rock, "pms-rock: drawing gpu"), Word::Other);
        assert_eq!(word(Kind::Rock, "pms-rock: drawing crayon 1x1"), Word::Other);
        assert_eq!(word(Kind::Rock, "pms-rock: racing"), Word::Racing);
        assert_eq!(word(Kind::Rock, "pms-rock: attract: shown 3"), Word::Shown(3));
        assert_eq!(word(Kind::Rock, "pms-rock: attract: shown 4, and a key ended it"), Word::Shown(4));
        assert_eq!(word(Kind::Rock, "game: attract: shown 1"), Word::Other);
        assert_eq!(word(Kind::Rock, "pms-rock: stdin closed: the game ends"), Word::Other);
        // What it says of its OpenGL as it starts.
        assert_eq!(word(Kind::Rock, "pms-rock: trying gpu"), Word::TryingCard);
        assert_eq!(word(Kind::Rock, "pms-rock: software, because it was told to (--gl software)"), Word::Software("it was told to (--gl software)".into()));
        assert_eq!(word(Kind::Rock, "pms-rock: OpenGL 4.6, from AMD: into a framebuffer object, read back through pixel-pack buffers"), Word::OpenGl("4.6, from AMD: into a framebuffer object, read back through pixel-pack buffers".into()));
        assert_eq!(word(Kind::Rock, "pms-rock: OpenGL: it has no framebuffer objects (OpenGL 2.0)"), Word::Other, "how it does without something is kept, for if it falls over");
        assert_eq!(word(Kind::Poom, "pms-rock: trying gpu"), Word::Other);
        // What happens in a game somebody's playing, for the achievements: each game's own, and only as its words are.
        assert_eq!(word(Kind::Poom, "pms-poom: event kill monster=troop weapon=pistol"), Word::Event("kill monster=troop weapon=pistol".into()));
        assert_eq!(word(Kind::Rock, "pms-rock: event finished place=1 of=6 track=2 mode=practice difficulty=hard\r"), Word::Event("finished place=1 of=6 track=2 mode=practice difficulty=hard".into()));
        assert_eq!(word(Kind::Rock, "pms-poom: event kill monster=troop weapon=pistol"), Word::Other);
        assert_eq!(word(Kind::Poom, "pms-poom: event kill\tmonster"), Word::Other);
        assert_eq!(word(Kind::Poom, "pms-poom: event "), Word::Other);
        assert_eq!(word(Kind::Poom, &format!("pms-poom: event {}", "x".repeat(201))), Word::Other);
    }

    /// A folder for ROCK's home, of the test's own, taken away by its files' exact names.
    struct Home(PathBuf);

    impl Home {
        fn new(what: &str) -> Home {
            let home = std::env::temp_dir().join(format!("pms-pimpbox-games-test-{what}-{}", std::process::id()));
            std::fs::create_dir_all(&home).unwrap();
            Home(home)
        }
    }

    impl Drop for Home {
        fn drop(&mut self) {
            for file in [REMEMBERED, FELL_ONCE] {
                let _ = std::fs::remove_file(self.0.join(file));
            }
            let _ = std::fs::remove_dir(&self.0);
        }
    }

    #[test]
    fn a_day_is_written_as_the_calendar_has_it() {
        assert_eq!(day(0), "1970-01-01");
        assert_eq!(day(1_795_910_400 + 86_399), "2026-11-29");
        assert_eq!(day(951_782_400), "2000-02-29");
        assert_eq!(day(1_735_603_200), "2024-12-31");
        assert_eq!(day(4_107_542_400), "2100-03-01");
        // Here, it's the same day give or take one, written the same way.
        let (utc, here) = (day(1_795_910_400 + 43_200), local_day(1_795_910_400 + 43_200));
        assert!(here == utc || here == "2026-11-28" || here == "2026-11-30", "{here}");
    }

    /// What's remembered comes back as it was written, and stops counting after a week, when the sandbox is switched, or when the
    /// drivers change; and one somebody's spoilt isn't gone by at all.
    #[test]
    fn what_rock_falling_back_leaves_is_read_back_and_goes_stale() {
        let home = Home::new("remembered");
        assert_eq!(Remembered::read(&home.0, REMEMBERED), None);
        let r = Remembered { since: 1_795_910_400, sandboxed: true, drivers: "00ff00ff00ff00ff".into(), why: "it fell over\tbefore its first picture\n".into(), first: Some(1_795_900_000), console: None };
        r.write(&home.0, REMEMBERED).unwrap();
        let back = Remembered::read(&home.0, REMEMBERED).unwrap();
        assert_eq!(back, Remembered { why: "it fell over before its first picture".into(), ..r.clone() }, "one line, whatever it says");
        assert!(!home.0.join(format!("{REMEMBERED}.new")).exists());
        // The one fall's, with the console that fell back.
        let once = Remembered { first: None, console: Some((4321, 134_090_000_000_000_000)), ..back.clone() };
        once.write(&home.0, FELL_ONCE).unwrap();
        assert_eq!(Remembered::read(&home.0, FELL_ONCE), Some(once.clone()));
        assert!(std::fs::read_to_string(home.0.join(FELL_ONCE)).unwrap().contains("console\t4321 134090000000000000\n"));
        assert_eq!(r.stale(r.since + 60, true, &r.drivers), None);
        assert_eq!(r.stale(r.since + 60, true, ""), None, "drivers that can't be told are no change");
        assert!(r.stale(r.since + REMEMBERED_FOR, true, &r.drivers).is_some_and(|w| w.contains("week")));
        assert!(r.stale(r.since - 1, true, &r.drivers).is_some_and(|w| w.contains("week")), "a clock that's gone back");
        assert!(r.stale(r.since + 60, false, &r.drivers).is_some_and(|w| w.contains("switched off now") && w.contains("in it")));
        assert!(r.stale(r.since + 60, true, "1111111111111111").is_some_and(|w| w.contains("driver")));
        assert_eq!(r.until(), local_day(r.since + REMEMBERED_FOR));
        std::fs::write(home.0.join(REMEMBERED), "since\tyesterday\n").unwrap();
        assert_eq!(Remembered::read(&home.0, REMEMBERED), None);
        for file in [REMEMBERED, FELL_ONCE] {
            Remembered::forget(&home.0, file);
            assert!(!home.0.join(file).exists());
        }
    }

    fn drawing(home: &Path, told_software: bool) -> Drawing {
        Drawing { home: home.to_path_buf(), sandboxed: true, told_software, started: Instant::now(), first_picture: None, code: Some(0xC000_0005), heard: Arc::new(Heard::default()) }
    }

    /// One that tried the card, and fell over before its first picture.
    fn fell_with_the_card(home: &Path) -> Drawing {
        let d = drawing(home, false);
        d.heard.hear(&Word::TryingCard);
        d.heard.hear(&Word::OpenGl("4.6, from AMD: into a framebuffer object, read back through pixel-pack buffers".into()));
        d
    }

    /// The console starting again: what it kept of falling back is gone.
    fn console_restarts(home: &Path) {
        FELL_BACK.lock().unwrap().retain(|(h, _)| h != home);
    }

    /// Falling over is the card's doing only after ROCK's tried the card, in hardware, early on: then it falls back to software,
    /// once, until the console starts again; and every start after that, in this console, is told software, so it never goes
    /// round and round.
    #[test]
    fn rock_falls_back_to_software_once_for_what_the_card_did() {
        let home = Home::new("fallback");
        // Before it tried the card (its data, say): not the card's doing.
        let d = drawing(&home.0, false);
        assert!(!d.fall_back());
        // In software, by itself (no driver): neither.
        d.heard.hear(&Word::TryingCard);
        d.heard.hear(&Word::Software("there's no graphics card's OpenGL to be had here".into()));
        assert!(!d.fall_back());
        // Told software: never again.
        let d = drawing(&home.0, true);
        d.heard.hear(&Word::TryingCard);
        assert!(!d.fall_back());
        // With the card, well after its first picture: a game falling over, as any does.
        let mut d = drawing(&home.0, false);
        d.heard.hear(&Word::TryingCard);
        d.first_picture = Some(Instant::now() - Duration::from_secs(30));
        assert!(!d.fall_back());
        assert!(!home.0.join(REMEMBERED).exists() && !home.0.join(FELL_ONCE).exists());
        // With the card, before its first picture: it falls back, and that's remembered with why, and which console it was.
        let mut d = fell_with_the_card(&home.0);
        d.heard.hear(&Word::Drawing { card: true, size: (640, 400) });
        d.pictured();
        assert!(d.fall_back());
        let once = Remembered::read(&home.0, FELL_ONCE).expect("remembered");
        assert!(once.sandboxed && once.why.contains("0xc0000005") && once.why.contains("4.6, from AMD") && !once.why.contains("framebuffer"), "{once:?}");
        assert!(once.since.abs_diff(now()) < 60 && once.console == Some(this_console()) && once.first.is_none());
        assert!(!home.0.join(REMEMBERED).exists(), "once isn't a week");
        // Only once, though the same is said again.
        assert!(!d.fall_back());
        // From now on it's told software, while this console runs.
        assert_eq!(Drawing::choose(&home.0, true, Arc::default()).args(), ["--gl", "software"]);
        // Unless what says so is deleted (the settings' "try the card again"): then the card, at its next start.
        Remembered::forget(&home.0, FELL_ONCE);
        assert!(Drawing::choose(&home.0, true, Arc::default()).args().is_empty(), "asked to try the card again");
        assert_eq!(fell_back_here(&home.0), None);
        // A console that's started again tries the card, the one fall remembered.
        once.write(&home.0, FELL_ONCE).unwrap();
        assert!(Drawing::choose(&home.0, true, Arc::default()).args().is_empty(), "the card, after one fall");
        assert!(home.0.join(FELL_ONCE).is_file(), "and the fall's still counted");
    }

    /// A second fall with the card's OpenGL within a week of the first, as the drivers and the sandbox were, keeps ROCK in software
    /// for a week from the second; one after a week, or with other drivers or the sandbox switched, is a first fall again.
    #[test]
    fn rock_stays_in_software_for_a_week_only_after_the_second_fall() {
        let home = Home::new("second");
        // Not this PC's own: one with no display adapter has none, and nothing to tell other drivers by.
        let marks = "2222222222222222".to_string();
        let now = now();
        let earlier = Remembered { since: now - 3 * 24 * 3600, sandboxed: true, drivers: marks.clone(), why: "it fell over before its first picture".into(), first: None, console: Some((1, 1)) };
        // A first fall more than a week ago, or with other drivers, or out of the sandbox, doesn't count.
        for stale in [Remembered { since: now - REMEMBERED_FOR - 60, ..earlier.clone() }, Remembered { drivers: "1111111111111111".into(), ..earlier.clone() }, Remembered { sandboxed: false, ..earlier.clone() }] {
            stale.write(&home.0, FELL_ONCE).unwrap();
            assert!(fell_with_the_card(&home.0).fall_back_at(now, &marks));
            assert!(!home.0.join(REMEMBERED).exists(), "{stale:?}");
            assert_eq!(Remembered::read(&home.0, FELL_ONCE).map(|o| o.since), Some(now), "a first fall again");
            console_restarts(&home.0);
        }
        // Three days after the first: a week, from the second, with the first written down; and the one fall's record goes.
        earlier.write(&home.0, FELL_ONCE).unwrap();
        assert!(fell_with_the_card(&home.0).fall_back_at(now, &marks));
        let week = Remembered::read(&home.0, REMEMBERED).expect("a week");
        assert_eq!((week.since, week.first, week.console), (now, Some(earlier.since), None));
        assert!(!home.0.join(FELL_ONCE).exists());
        assert!(Drawing::told_software(&home.0, true, now, &marks), "while this console runs");
        console_restarts(&home.0);
        assert!(Drawing::told_software(&home.0, true, now + 3600, &marks), "and after it, by the file");
        assert!(Drawing::told_software(&home.0, true, now + REMEMBERED_FOR - 1, &marks));
        // A week on, the card; and what was remembered is gone.
        assert!(!Drawing::told_software(&home.0, true, now + REMEMBERED_FOR, &marks));
        assert!(!home.0.join(REMEMBERED).exists());
        // So with its sandbox switched off since.
        week.write(&home.0, REMEMBERED).unwrap();
        assert!(!Drawing::told_software(&home.0, false, now + 60, &marks));
        assert!(!home.0.join(REMEMBERED).exists());
        // One from before, which one fall wrote (no `first`): that one fall, counted as such, and the card.
        Remembered { first: None, ..week.clone() }.write(&home.0, REMEMBERED).unwrap();
        assert!(!Drawing::told_software(&home.0, true, now + 60, &marks));
        assert!(!home.0.join(REMEMBERED).exists());
        let counted = Remembered::read(&home.0, FELL_ONCE).expect("counted as one fall");
        assert_eq!((counted.since, counted.console), (now, None));
        // Deleted (the settings' "try the card again") while the console that fell back runs: the card, at the next start; and a fall
        // then is a first one again.
        Remembered::forget(&home.0, FELL_ONCE);
        assert!(fell_with_the_card(&home.0).fall_back_at(now, &marks));
        assert!(home.0.join(FELL_ONCE).is_file());
        console_restarts(&home.0);
        assert!(fell_with_the_card(&home.0).fall_back_at(now + 60, &marks));
        assert!(home.0.join(REMEMBERED).is_file());
        Remembered::forget(&home.0, REMEMBERED);
        assert!(!Drawing::told_software(&home.0, true, now + 120, &marks));
        assert_eq!(fell_back_here(&home.0), None);
    }

    #[test]
    fn the_drivers_mark_is_the_same_each_time_and_says_nothing() {
        let (a, b) = (drivers(), drivers());
        assert_eq!(a, b);
        assert!(a.is_empty() || (a.len() == 16 && a.bytes().all(|c| c.is_ascii_hexdigit())), "{a}");
    }

    #[test]
    fn dev_switches_go_on_word_by_word() {
        let args: Vec<String> = ["pms-pimpbox", "rock", "--rock-dev", "--dev-fall card", "--rock-dev", "--dev-no-pbo", "--rock-dev"].iter().map(|s| s.to_string()).collect();
        assert_eq!(dev_from(&args), ["--dev-fall", "card", "--dev-no-pbo"]);
        assert!(dev_from(&args[..2]).is_empty(), "none, unless it's given some");
    }
}
