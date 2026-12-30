//! The studio: the TVs drawn in a process of their own, pms-studio.exe, rather than in the daemon. What they hold (the park, the
//! city and its light, P&D's studio, NOVIDEO's room, the graphics card's device) goes when no TV's on the taskbar, and a crash in
//! the drawing doesn't take the daemon with it.
//!
//! The studio has every set's thread, the feeds and the console (`tv::Screens`, but for Twatch's sets, which stay with their
//! network in the daemon), and what feeds them: PTV's station, THC's weather, Earth's clouds. It never goes online itself: what
//! it fetches, the daemon fetches for it (`fetch`), so the proxy and its login never come here. What it can't do itself (open the
//! settings at a TV's page, raise a notice, save a setting) it says, and the daemon does.
//!
//! Between them, on the studio's stdin and stdout: messages, each a line, `<verb> <length> [<word> ...]`, and then that many bytes
//! of what goes with it (none, mostly). Words have no spaces in them; anything that might goes in the bytes. Its log lines come on
//! its stderr, and go into the daemon's log, each marked as the studio's.
//!
//! What it says is believed only as far as it has to be: it's sandboxed as something that may be taken over. So what it names is one of
//! what there is (a set, a game, a demo, a page), what it says is only so long, and what it can have done is done only so often.
//!
//! `PMS_STUDIO=0` keeps the TVs in the daemon, as they were, for measuring the one against the other.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError, mpsc};
use std::time::{Duration, Instant};

use crate::pipes::{Few, Mouth, Quota, clipped};

/// The most a message's bytes may be: more is taken as something gone wrong. The biggest is a fetch's answer (`FETCH_MOST`).
const MOST: usize = 16 << 20;
/// And the most of what the studio says to the daemon, which is far less: PTV's sky is a few KB. The daemon sets aside what a message
/// says it is, so this is what a studio gone wrong could make it hold.
const SAID_MOST: usize = 256 << 10;

/// One message: its verb, its words, and its bytes.
#[derive(Debug, PartialEq)]
struct Said {
    verb: String,
    words: Vec<String>,
    bytes: Vec<u8>,
}

impl Said {
    fn word(&self, i: usize) -> &str {
        self.words.get(i).map_or("", String::as_str)
    }

    fn flag(&self, i: usize) -> bool {
        self.word(i) == "1"
    }

    fn text(&self) -> String {
        String::from_utf8_lossy(&self.bytes).into_owned()
    }
}

/// Writes one message.
fn say(out: &mut impl Write, verb: &str, words: &[&str], bytes: &[u8]) -> std::io::Result<()> {
    let mut line = format!("{verb} {}", bytes.len());
    for (i, w) in words.iter().enumerate() {
        // The last may have nothing to say: it's heard as not there.
        debug_assert!((!w.is_empty() || i + 1 == words.len()) && !w.contains([' ', '\n', '\r']), "{w:?}");
        line.push(' ');
        line.push_str(w);
    }
    line.push('\n');
    out.write_all(line.as_bytes())?;
    out.write_all(bytes)?;
    out.flush()
}

/// The longest a message's words may be, in bytes: they're a few numbers and names.
const WORDS_MOST: u64 = 16 << 10;

/// Reads one message, of `most` bytes at most: none at the end, or at anything that isn't one.
fn hear(input: &mut impl BufRead, most: usize) -> Option<Said> {
    let mut line = String::new();
    if input.by_ref().take(WORDS_MOST).read_line(&mut line).ok()? == 0 || !line.ends_with('\n') {
        return None;
    }
    let mut words = line.trim_end().split(' ');
    let verb = words.next().filter(|v| !v.is_empty())?.to_owned();
    let len: usize = words.next()?.parse().ok().filter(|n| *n <= most)?;
    let words = words.map(str::to_owned).collect();
    let mut bytes = vec![0; len];
    input.read_exact(&mut bytes).ok()?;
    Some(Said { verb, words, bytes })
}

/// One message, for a `Mouth`.
fn message(verb: &str, words: &[&str], bytes: &[u8]) -> Vec<u8> {
    let mut whole = Vec::with_capacity(bytes.len() + 64);
    let _ = say(&mut whole, verb, words, bytes);
    whole
}

fn flag(on: bool) -> &'static str {
    if on { "1" } else { "0" }
}

// --- What crosses -------------------------------------------------------------------------------------------------------------

/// What the daemon fetches for the studio, each use with the kind it's fetched as and who it's fetched from: the station's position
/// (iss/mod.rs), THC's weather, Earth's clouds, and POOM's speed demos (demos.rs), their list and each demo. Whatever else it asks
/// for isn't fetched, nor from anybody else: it's told where the user is and what's playing, and has no other way to send that on.
const FETCHES: [(crate::net::Use, crate::fetch::Kind, &[&str]); 5] = {
    use crate::fetch::Kind;
    use crate::net::Use;
    const DEMOS: &[&str] = &["dsdarchive.com"];
    [
        (Use::Iss, Kind::Post, &["push.lightstreamer.com"]),
        (Use::Weather, Kind::Get, &["api.open-meteo.com", "api.weather.gov"]),
        (Use::Clouds, Kind::Jpeg, &["nowcoast.noaa.gov"]),
        (Use::Downloads, Kind::Get, DEMOS),
        (Use::Downloads, Kind::Lmp, DEMOS),
    ]
};

/// The most bytes a fetch for the studio may bring, which the daemon holds whole: what it fetches is no more than 4 MB (a speed
/// demo, Earth's clouds), and this is twice that.
const FETCH_MOST: usize = 8 << 20;
const _: () = assert!(FETCH_MOST < MOST, "a fetch's answer goes in one message");

/// One of `FETCHES`, by its use's name and its kind's on the pipe.
fn fetch_named(what: &str, kind: &str) -> Option<(crate::net::Use, crate::fetch::Kind, &'static [&'static str])> {
    FETCHES.into_iter().find(|(u, k, _)| format!("{u:?}") == what && format!("{k:?}") == kind)
}

/// How many of each may be under way for the studio at once: fetches, screens and consoles being made, and demos being checked. It
/// asks for a few at most.
const FETCHES_AT_ONCE: usize = 16;
const CONSOLES_AT_ONCE: usize = 2;
const CHECKS_AT_ONCE: usize = 4;

/// A time as seconds since 1970, and back (1970 itself, for one that's past what a time can be).
fn secs(t: std::time::SystemTime) -> String {
    t.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()).to_string()
}

fn time(secs: &str) -> std::time::SystemTime {
    std::time::UNIX_EPOCH.checked_add(Duration::from_secs(secs.parse().unwrap_or(0))).unwrap_or(std::time::UNIX_EPOCH)
}

// --- In the studio ------------------------------------------------------------------------------------------------------------

/// Whether this process is the studio.
static INSIDE: AtomicBool = AtomicBool::new(false);

/// Whether this process is the studio: then what goes online asks the daemon (`fetch`), and what starts a program says so.
pub fn inside() -> bool {
    INSIDE.load(Ordering::Relaxed)
}

/// Tells the daemon something, from the studio.
fn tell(verb: &str, words: &[&str], bytes: &[u8]) {
    let out = std::io::stdout();
    let mut out = out.lock();
    if let Err(e) = say(&mut out, verb, words, bytes) {
        crate::log(format!("studio: the daemon couldn't be told {verb}: {e}"));
    }
}

/// One of channel 1's keys pressed on a set's remote, for the daemon to press on whatever's playing.
pub(crate) fn deck(key: pms_screen::Deck) {
    tell("deck", &[&key.tune().to_string()], &[]);
}

/// A thing on the shopping channel bought, or sent back, by its number: the daemon's to do, which has the settings.
pub(crate) fn till(number: usize, bought: bool) {
    tell("till", &[&number.to_string(), flag(bought)], &[]);
}

/// What waits for an answer from the daemon: what asked; or, once that's given up, what's to be done with the answer when it comes.
enum Waiting {
    Asker(mpsc::Sender<Said>),
    Late(fn(Said)),
}

/// What's been asked of the daemon and not answered yet, each by its number.
static ASKED: Mutex<Option<HashMap<u64, Waiting>>> = Mutex::new(None);
static NEXT: AtomicU64 = AtomicU64::new(1);

/// Asks the daemon something, and waits for its answer, for no longer than `patience`: a message with the question's number first
/// among its words, which the daemon answers (`answer`) with that number first among its own. What it said, but for the number.
fn ask(verb: &str, words: &[&str], bytes: &[u8], patience: Duration) -> Result<Said, String> {
    ask_then(verb, words, bytes, patience, None)
}

/// `ask`, and an answer that comes after `patience` goes to `late`: for one that hands something over, which would otherwise be
/// left in this process with nothing that knows of it.
fn ask_then(verb: &str, words: &[&str], bytes: &[u8], patience: Duration, late: Option<fn(Said)>) -> Result<Said, String> {
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let (tx, rx) = mpsc::channel();
    ASKED.lock().unwrap_or_else(PoisonError::into_inner).get_or_insert_with(HashMap::new).insert(id, Waiting::Asker(tx));
    let number = id.to_string();
    tell(verb, &[&[number.as_str()], words].concat(), bytes);
    let got = rx.recv_timeout(patience);
    // Under the lock `answered` sends under: an answer has come by now, and is here, or it goes to `late`.
    let mut asked = ASKED.lock().unwrap_or_else(PoisonError::into_inner);
    let waiting = asked.get_or_insert_with(HashMap::new);
    waiting.remove(&id);
    got.or_else(|_| rx.try_recv()).map_err(|_| {
        if let Some(late) = late {
            waiting.insert(id, Waiting::Late(late));
        }
        format!("the daemon didn't answer ({verb})")
    })
}

/// An answer from the daemon (`ask`), to whatever's waiting for it.
fn answered(mut said: Said) {
    if said.words.is_empty() {
        return;
    }
    let Ok(id) = said.words.remove(0).parse::<u64>() else { return };
    let mut asked = ASKED.lock().unwrap_or_else(PoisonError::into_inner);
    match asked.get_or_insert_with(HashMap::new).remove(&id) {
        // Sent while the lock's held, for `ask_then`.
        Some(Waiting::Asker(tx)) => {
            let _ = tx.send(said);
        }
        Some(Waiting::Late(late)) => {
            drop(asked);
            late(said);
        }
        None => {}
    }
}

/// `fetch::fetch`, in the studio: the daemon fetches it, and says what came.
pub(crate) fn fetch(what: crate::net::Use, kind: crate::fetch::Kind, url: &str, patience: Duration, redirects: u32, most: usize) -> Result<crate::fetch::Got, String> {
    // The daemon's own fetch gives up in its patience, and a little more for pms-fetch to start: then this does.
    let said = ask("fetch", &[&format!("{what:?}"), &format!("{kind:?}"), &patience.as_millis().to_string(), &redirects.to_string(), &most.to_string()], url.as_bytes(), patience + Duration::from_secs(30))?;
    if said.word(0) != "ok" {
        return Err(said.text());
    }
    Ok(crate::fetch::Got { status: said.word(1).parse().unwrap_or(0), width: said.word(2).parse().unwrap_or(0), height: said.word(3).parse().unwrap_or(0), body: said.bytes })
}

/// The screen called `name`, for a set to draw on: the daemon makes it, and hands it over. One a sandboxed studio made itself
/// would be its container's own, where Explorer wouldn't find it.
pub(crate) fn screen(name: &str) -> Result<pms_screen::Screen, String> {
    let said = ask("screen", &[], name.as_bytes(), Duration::from_secs(20))?;
    if said.word(0) != "ok" {
        return Err(said.text());
    }
    let n = |i: usize| said.word(i).parse::<usize>().unwrap_or(0);
    pms_screen::Screen::handed(n(1), n(2), n(3), true)
}

/// The console, started as `asked` says by the daemon, which can make its games' sandboxes, and handed over: its process, its job,
/// what it writes on its stderr and its screen. Ended when this process lets go of its job, as it would have been had it started it.
/// Which games are sandboxed is the daemon's to say, as the settings do, and which game it's started with is one the daemon finds.
pub(crate) fn start_console(asked: &crate::tv::ConsoleAsk) -> crate::tv::ConsoleStarted {
    use crate::tv::ConsoleStarted;
    let words = [asked.video.as_str(), flag(asked.on), flag(asked.attract)];
    let bytes = format!("{}\n{}", asked.efficient, asked.cartridge.said().to_string_lossy());
    let said = match ask_then("console", &words, bytes.as_bytes(), Duration::from_secs(60), Some(console_too_late)) {
        Ok(said) => said,
        Err(e) => return ConsoleStarted { poom: false, rock: false, console: Err(e) },
    };
    ConsoleStarted { poom: said.flag(1), rock: said.flag(2), console: console_handed(&said) }
}

/// The console the daemon's answer to `console` hands over (None: there's none, as the game can't be played).
fn console_handed(said: &Said) -> Result<Option<(pms_spawn::Child, Arc<pms_screen::Screen>)>, String> {
    match said.word(0) {
        "ok" if said.word(3) == "none" => Ok(None),
        "ok" => {
            let n = |i: usize| said.word(i).parse::<usize>().unwrap_or(0);
            // SAFETY: what the daemon put in this process for this, and nothing else has.
            let child = unsafe { pms_spawn::Child::adopt(n(5), n(6), said.word(4).parse().unwrap_or(0), Some(n(7)).filter(|h| *h != 0)) };
            pms_screen::Screen::handed(n(8), n(9), n(10), false).map(|screen| Some((child, Arc::new(screen))))
        }
        _ => Err(said.text()),
    }
}

/// The daemon's answer to `console` after it was given up on: the console it hands over is ended, and what it handed let go,
/// rather than left running with nothing that knows of it.
fn console_too_late(said: Said) {
    if let Ok(Some((mut child, _screen))) = console_handed(&said) {
        child.kill();
        crate::log("studio: the console was started after it was given up on: ended");
    }
}

/// What pms-poom.exe says, given `args` (`demos::poom`): the daemon runs it, in the game's sandbox. None if it took longer than
/// `patience`.
pub(crate) fn poom(args: &[&std::ffi::OsStr], patience: Duration) -> Result<Option<String>, String> {
    let bytes = args.iter().map(|a| a.to_string_lossy()).collect::<Vec<_>>().join("\n");
    let said = ask("poom", &[], bytes.as_bytes(), patience + Duration::from_secs(30))?;
    match said.word(0) {
        "ok" => Ok(Some(said.text())),
        "late" => Ok(None),
        _ => Err(said.text()),
    }
}

/// What the TVs were showing, as the daemon read it from the file beside the settings (tv.txt) as the studio started.
static STATE: Mutex<String> = Mutex::new(String::new());

pub(crate) fn kept_state() -> String {
    STATE.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

/// Has the daemon keep what the TVs are showing, in the settings' folder, where the studio can't write.
pub(crate) fn keep_state(text: &str) {
    tell("keep", &[], text.as_bytes());
}

/// Whether the session's locked, as the daemon said at the last tick (`money::locked`).
static LOCKED: AtomicBool = AtomicBool::new(false);

pub(crate) fn locked() -> bool {
    LOCKED.load(Ordering::Relaxed)
}

/// THC's place file, as the daemon last said: how many times it's said, and what's in it (None: there's none).
static PLACE: Mutex<(u64, Option<String>)> = Mutex::new((0, None));

pub(crate) fn place() -> (u64, Option<String>) {
    PLACE.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

/// The settings opened at a TV's page (`page`): the daemon starts them, with your environment, not the studio's.
pub(crate) fn open_settings(page: &str) {
    tell("page", &[], page.as_bytes());
}

/// pms-studio.exe: the TVs, until the daemon says stop or goes. `--data <folder>`: where PimpMyShell keeps what's this PC's, which a
/// sandboxed studio can't tell from its environment.
pub fn main() {
    INSIDE.store(true, Ordering::Relaxed);
    let args: Vec<std::ffi::OsString> = std::env::args_os().collect();
    if let Some(at) = args.iter().position(|a| a == "--data")
        && let Some(dir) = args.get(at + 1)
    {
        pms_tap::data_in(PathBuf::from(dir));
    }
    crate::crash::install_apart();
    pms_draw::host(pms_draw::Host { log: |msg| crate::log(msg), shaders: shaders() });
    // What the daemon says, as it comes: what's fetched answered at once, the rest to this thread in turn.
    let (tx, rx) = mpsc::channel::<Said>();
    std::thread::Builder::new()
        .name("studio heard".into())
        .spawn(move || {
            let mut input = BufReader::new(std::io::stdin());
            while let Some(said) = hear(&mut input, MOST) {
                if said.verb == "answer" {
                    answered(said);
                } else if tx.send(said).is_err() {
                    return;
                }
            }
            let _ = tx.send(Said { verb: "stop".into(), words: Vec::new(), bytes: Vec::new() });
        })
        .expect("a thread to hear the daemon");
    crate::novideo::take_up_kept();
    let mut screens = crate::tv::Screens::default();
    let (mut config, mut path) = (None::<crate::config::Config>, PathBuf::new());
    let mut told = Told::default();
    while let Ok(said) = rx.recv() {
        match said.verb.as_str() {
            "path" => {
                path = PathBuf::from(said.text());
                crate::config::running_with(&path);
            }
            "config" => match crate::config::parse(&said.text()) {
                Ok(c) => {
                    if config.as_ref().is_none_or(|was| was.language != c.language) {
                        crate::speak(&c.language);
                    }
                    // (Its own efficiency mode is the daemon's to set, with its place among other programs: `efficiency::studio`.)
                    crate::efficiency::follow(&c);
                    config = Some(c);
                }
                Err(e) => crate::log(format!("studio: the settings it was given don't read ({e}); it keeps the last")),
            },
            "tick" => {
                let Some(c) = &config else { continue };
                let (active, battery) = (said.flag(0), said.flag(1));
                let pressure = crate::pressure::Pressure { ram: said.flag(2), vram: said.flag(3), game: said.flag(4), hidden: said.flag(5), way: crate::pressure::way() };
                LOCKED.store(said.flag(7), Ordering::Relaxed);
                crate::shop::stocked(crate::shop::Stock { has: said.word(8).parse().unwrap_or(0), out: said.word(9).parse().unwrap_or(0), when: std::array::from_fn(|i| said.word(10 + i).parse().unwrap_or(0)) });
                screens.update(c, &path, active, battery, pressure);
                let sets = if active { crate::tv::sets(c) } else { 0 };
                crate::weather::follow(c, &path, sets, battery);
                crate::iss::clouds::follow(sets, battery);
                crate::feed::analog::follow(c);
                told.tell(&mut screens, said.flag(6));
            }
            "dark" => crate::daemon::DISPLAY_OFF.store(said.flag(0), Ordering::Relaxed),
            // How far to make way for other programs.
            "way" => crate::pressure::told(crate::others::Way::of(said.word(0).parse().unwrap_or(0))),
            // The internet's out, since when and why, or it isn't: the cable guy's.
            "outage" => crate::outage::set(said.word(0).parse().ok().map(|since| crate::outage::Out { since, why: crate::outage::Why::named(said.word(1)) })),
            // Captain Midnight's breaking in, and what about.
            // What the PC's own programs have been up to, for P&D.
            "deals" => crate::money::deals::tell(crate::money::deals::heard(&said.text())),
            "trouble" => {
                if let Some(trouble) = crate::trouble::Trouble::heard(&said.text()) {
                    crate::trouble::begin(trouble);
                }
            }
            // The crab's out for a walk, or he isn't: which, by which side, since when, and when he's back; and out of which TV.
            "crab" => crate::crab::set(said.word(0).parse().ok().map(|which| crate::crab::Outing {
                which,
                right: said.flag(1),
                began: said.word(2).parse().unwrap_or(0),
                back: said.word(3).parse().ok(),
                set: said.text().into(),
            })),
            // What the PC's playing, or nothing; and the board its listener writes on, or that nobody listens: channel 1's.
            "song" => crate::ph1::plays(song_of(&said)),
            "board" => crate::ph1::hears(said.word(0).parse().ok().and_then(|n| {
                pms_ears::Board::from_handle(n).map(Arc::new).inspect_err(|e| crate::log(format!("studio: {e}"))).ok()
            })),
            "novideo" => crate::novideo::take_up_kept(),
            "state" => *STATE.lock().unwrap_or_else(PoisonError::into_inner) = said.text(),
            // PTV's files of yours, as the studio starts, before anything's drawn (they can't be taken once something's been).
            "ptv" => {
                let unread = (said.word(1) == "unread").then(|| said.text());
                let text = if unread.is_some() { String::new() } else { said.text() };
                crate::iss::skate::yours::take(said.word(0), &text, unread.as_deref());
            }
            "place" => *PLACE.lock().unwrap_or_else(PoisonError::into_inner) = (said.word(0).parse().unwrap_or(0), (said.word(1) != "none").then(|| said.text())),
            "stop" => break,
            other => crate::log(format!("studio: the daemon said `{other}`, which it doesn't know")),
        }
    }
    crate::log("studio: stopping");
    screens.stop();
}

/// What the studio's told the daemon that it only says when it changes.
#[derive(Default)]
struct Told {
    any: Option<bool>,
    /// Whether somebody's playing the console.
    played: bool,
    /// Whether a set's showing one of channel 1's videos.
    ph1: bool,
    /// Whether a channel's bigger picture is up somewhere.
    up: bool,
    sky: Option<(String, String)>,
    sky_at: Option<Instant>,
}

impl Told {
    /// Everything the TVs have for the daemon since the last tick. `carded`: whether its card of achievements is still to come
    /// on screen.
    fn tell(&mut self, screens: &mut crate::tv::Screens, carded: bool) {
        let asked = screens.take_asked();
        if asked.add_tv {
            tell("add_tv", &[], &[]);
        }
        for name in &asked.nuked {
            tell("nuke", &[], name.as_bytes());
        }
        if let Some(video) = asked.video {
            tell("video", &[video], &[]);
        }
        for name in screens.take_pinned() {
            tell("pin", &[], name.as_bytes());
        }
        if screens.take_spared() {
            tell("spared", &[], &[]);
        }
        if let Some(f) = screens.take_rock_software() {
            tell("rock_software", &[&secs(f.since), &secs(f.until), flag(f.once), flag(f.sandboxed)], f.why.as_bytes());
        }
        if let Some((why, game)) = screens.take_attract_news() {
            tell("attract", &[flag(why == crate::cartridges::Going::Played)], game.as_bytes());
        }
        if let Some(unlocked) = crate::achievements::to_show(carded) {
            tell("achievements", &[], unlocked.iter().map(|d| d.id).collect::<Vec<_>>().join(" ").as_bytes());
        }
        if let Some(level) = crate::iss::take_flushed() {
            tell("flushed", &[&level.to_string()], &[]);
        }
        if let Some((level, by)) = crate::iss::take_went() {
            tell("went", &[&level.to_string(), &by.to_string()], &[]);
        }
        if let Some(p) = crate::iss::passes::take_due() {
            let tank = crate::iss::now().reading.and_then(|r| r.urine);
            tell("pass", &[&p.minutes().to_string(), &p.from.to_string(), &p.high.to_string(), &tank.map(|t| t.to_string()).unwrap_or_default()], &[]);
        }
        if crate::iss::take_gi_asked() {
            tell("gi", &[], &[]);
        }
        if crate::money::take_interview_began() {
            tell("interview", &[], &[]);
        }
        if let Some(signal) = crate::feed::analog::take_asked() {
            tell("signal", &[signal], &[]);
        }
        let ph1 = crate::ph1::watched();
        if self.ph1 != ph1 {
            self.ph1 = ph1;
            tell("ph1", &[flag(ph1)], &[]);
        }
        let up = crate::feed::thread::up();
        if self.up != up {
            self.up = up;
            tell("up", &[flag(up)], &[]);
        }
        let any = screens.any();
        if self.any != Some(any) {
            self.any = Some(any);
            tell("any", &[flag(any)], &[]);
        }
        let played = screens.played();
        if self.played != played {
            self.played = played;
            tell("played", &[flag(played)], &[]);
        }
        // The sky under the station, for PTV's cards: every 10 s, if it's changed.
        if self.sky_at.is_none_or(|at| at.elapsed() >= Duration::from_secs(10)) {
            self.sky_at = Some(Instant::now());
            let sky = (crate::iss::sky_now().unwrap_or_default(), crate::iss::stars_now().unwrap_or_default());
            if self.sky.as_ref() != Some(&sky) {
                tell("sky", &[], format!("{}\n{}", sky.0, sky.1).as_bytes());
                self.sky = Some(sky);
            }
        }
    }
}

// --- Where it keeps things ----------------------------------------------------------------------------------------------------

/// The TVs' own folder, `%LOCALAPPDATA%\PimpMyShell\studio`: their light (skate-light.bin) and their shaders, wherever they're drawn.
/// The studio's sandbox may write there, and nowhere else.
pub fn own_dir() -> PathBuf {
    pms_tap::data_dir().join("studio")
}

/// Where the TVs' shaders are kept, compiled.
pub fn shaders() -> PathBuf {
    own_dir().join("shaders")
}

/// What was kept in PimpMyShell's folder before the TVs had one of their own (0.1.11), moved there, once: their shaders, and PTV's
/// light, so that neither's made again.
pub fn move_old() {
    let (data, own) = (pms_tap::data_dir(), own_dir());
    if own.exists() {
        return;
    }
    if let Err(e) = std::fs::create_dir_all(&own) {
        return crate::log(format!("studio: its folder couldn't be made: {e}"));
    }
    for name in ["shaders", "skate-light.bin"] {
        let (old, new) = (data.join(name), own.join(name));
        if old.exists()
            && let Err(e) = std::fs::rename(&old, &new)
        {
            crate::log(format!("studio: {name} couldn't be moved into its folder: {e}"));
        }
    }
}

// --- In the daemon ------------------------------------------------------------------------------------------------------------

/// What the studio's said that the daemon hasn't taken yet.
#[derive(Default)]
struct Heard {
    add_tv: bool,
    nuked: Vec<String>,
    pinned: Vec<String>,
    video: Option<&'static str>,
    spared: bool,
    rock_software: Option<crate::rock::Fallback>,
    attract: Option<(bool, String)>,
    achievements: Option<Vec<&'static crate::achievements::Def>>,
    flushed: Option<f32>,
    went: Option<(f32, f32)>,
    pass: Option<Over>,
    gi: bool,
    interview: bool,
    signal: Option<&'static str>,
    any: bool,
    played: bool,
    ph1: bool,
    /// A channel's bigger picture is up somewhere: the Media Pimper's, or Twaterama's.
    up: bool,
    /// What's been bought on the shopping channel, or sent back: the last said of each.
    till: Vec<(crate::shop::Item, bool)>,
}

/// The station's about to go over: for how many minutes, which way to look for it (degrees round from north through east), how high it
/// gets (degrees), and how full its tank is, if that's known.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Over {
    pub minutes: i64,
    pub from: f32,
    pub high: f32,
    pub tank: Option<f32>,
}

static HEARD: Mutex<Option<Heard>> = Mutex::new(None);
/// The studio that's running, to tell it what's playing the moment that changes.
static PLAYS: Mutex<Option<std::sync::Weak<Mouth>>> = Mutex::new(None);

/// What the PC's playing changed: the TVs are told, here or in the studio.
pub(crate) fn on_now(song: Option<&crate::ph1::Song>) {
    let to = PLAYS.lock().unwrap_or_else(PoisonError::into_inner).as_ref().and_then(std::sync::Weak::upgrade);
    match to {
        Some(to) => {
            say_song(&to, song);
        }
        None => crate::ph1::plays(song.cloned()),
    }
}

/// Tells the studio what's playing. Whether it was told.
fn say_song(to: &Mouth, song: Option<&crate::ph1::Song>) -> bool {
    to.say(match song {
        // Its names have no line in them but between one and the next (playing.rs's `tidy`).
        Some(s) => message("song", &[flag(s.playing), &s.began.to_string(), &s.long.to_string()], [&s.title, &s.artist, &s.album, &s.player].map(String::as_str).join("\n").as_bytes()),
        None => message("song", &[], &[]),
    })
}

/// What's playing, as `say_song` said it.
fn song_of(said: &Said) -> Option<crate::ph1::Song> {
    let text = said.text();
    let mut names = text.split('\n').map(str::to_string);
    let mut name = || names.next().unwrap_or_default();
    Some(crate::ph1::Song { playing: said.flag(0), began: said.word(1).parse().ok()?, long: said.word(2).parse().ok()?, title: name(), artist: name(), album: name(), player: name() })
}
/// PTV's sky under the station and its stars, as the studio last said: for its cards (`sky_now`, `stars_now`).
static SKY: Mutex<Option<(String, String)>> = Mutex::new(None);

/// The most a sky has of planets, or of stars (there are 176, and seven planets), and the longest one of them's said in.
const SKY_MOST: usize = 250;
const SKY_LONGEST: usize = 40;

/// The planets and the stars, as `sky` said them: Explorer makes something of each one for the card, so no more than a sky has, and
/// nothing that isn't one.
fn sky_said(text: &str) -> (String, String) {
    let (planets, stars) = text.split_once('\n').unwrap_or((text, ""));
    let some = |said: &str| said.split(',').map(str::trim).filter(|one| one.len() <= SKY_LONGEST && one.bytes().all(|b| b.is_ascii_graphic())).take(SKY_MOST).collect::<Vec<_>>().join(",");
    (some(planets), some(stars))
}

/// The sets that are the studio's to draw, as the settings had them when it was last told those: said here first, so a set that's added,
/// or has another name, is here by the time the studio asks for its screen. What it says of any other isn't taken.
static SETS: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Adds the set the studio named to `named`, once, if it's one of `sets`.
fn of_a_set(named: &mut Vec<String>, name: String, sets: &[String]) {
    if sets.contains(&name) && !named.contains(&name) {
        named.push(name);
    }
}

/// Adds the achievements in `said`, by their ids, to those `unlocked` that the daemon hasn't taken yet: each once.
fn unlock(unlocked: &mut Vec<&'static crate::achievements::Def>, said: &str) {
    for one in said.split(' ').filter_map(crate::achievements::by_id) {
        if !unlocked.iter().any(|d| d.id == one.id) {
            unlocked.push(one);
        }
    }
}

/// The most of what the studio may have the daemon do in a minute, each far over what the TVs ever ask: keep what they're showing (it's
/// said at every change of channel, and written to the disk), open the settings, start the console, and add a TV to the taskbar.
const MINUTE: Duration = Duration::from_secs(60);
const KEEPS: u32 = 600;
const PAGES_OPENED: u32 = 20;
const TVS_ADDED: u32 = 20;
const CONSOLES: u32 = 120;
/// And the most lines of its own in the daemon's log, whose busiest minute has a few hundred of everybody's.
const LINES: u32 = 1000;
/// The longest what the TVs are showing may be, in bytes: a line for each set.
const KEEP_MOST: usize = 64 << 10;

/// Logs that the studio said or asked for what no studio does, but not however often it does it.
fn strange(what: &str) {
    static SO_FAR: Mutex<Quota> = Mutex::new(Quota::new("studio: what it asks for that there isn't", 20, Duration::from_secs(3600)));
    if SO_FAR.lock().unwrap_or_else(PoisonError::into_inner).another() {
        crate::log(format!("studio: {what}"));
    }
}

fn heard<T>(f: impl FnOnce(&mut Heard) -> T) -> T {
    f(HEARD.lock().unwrap_or_else(PoisonError::into_inner).get_or_insert_with(Heard::default))
}

/// How long the studio lasts with no TV on the taskbar.
const IDLES: Duration = Duration::from_secs(30);
/// The most times it's started in `STARTS_IN`: after that, it waits that long.
const STARTS: usize = 3;
const STARTS_IN: Duration = Duration::from_secs(60);
/// How long it has to end when it's asked to, before it's killed. An instrumented build (PGO training) writes what it recorded as
/// it ends, which takes longer, and is lost if it's killed first.
const ENDS_IN: Duration = Duration::from_secs(if cfg!(pms_pgo) { 60 } else { 5 });
/// How long what it said last, once it's ended, has to be heard (`listen`): what the TVs were showing, to keep.
const HEARD_OUT: Duration = Duration::from_secs(2);
/// The settings' pages the studio may have opened (`page`): tv.rs's `open_settings`, from Number One and the PIMPBOX.
const PAGES: [&str; 2] = ["iss", "pimpbox"];

/// The TVs: in the studio, or here, as `PMS_STUDIO=0` says.
pub enum Tvs {
    Here(Box<crate::tv::Screens>),
    Apart(Box<Studio>),
}

impl Default for Tvs {
    fn default() -> Tvs {
        if std::env::var_os("PMS_STUDIO").is_some_and(|v| v == "0") {
            crate::log("TV: drawn in the daemon, as PMS_STUDIO=0 says (PTV's files of yours taken up now, and not again)");
            crate::iss::skate::yours::take_up();
            Tvs::Here(Box::default())
        } else {
            Tvs::Apart(Box::default())
        }
    }
}

/// The studio, as the daemon has it.
#[derive(Default)]
pub struct Studio {
    running: Option<Running>,
    /// The settings as it was last given them, and the display's state, and NOVIDEO's hand-over it last heard of.
    config: String,
    dark: Option<bool>,
    novideo: u64,
    /// The outage it was last told of.
    outage: Option<crate::outage::Out>,
    /// The last of Captain Midnight's visits it was told of.
    trouble: u64,
    /// The news of the PC's own programs it was last told of, for P&D.
    deals: u64,
    /// The crab's walk it was told of.
    outing: Option<crate::crab::Outing>,
    /// Whether it's been told what's playing since it started; and which board of the listener's it was last handed (0, none).
    song: bool,
    board: u64,
    /// Since when no TV's been on the taskbar; when it was started lately.
    none_since: Option<Instant>,
    starts: Vec<Instant>,
    /// When PTV's files of yours were last changed, as the studio that's there took them up.
    yours: Vec<Option<std::time::SystemTime>>,
    /// When THC's place file was written, as the studio was last told what it says (None: not yet), and how many times it's been told.
    place: Option<Option<std::time::SystemTime>>,
    place_said: u64,
    /// The language the settings were in last time: PTV's files' defaults are said again in another.
    language: String,
    /// How far it's been told to make way for other programs, and how it's been put among them (`efficiency::studio`).
    way: crate::others::Way,
    power: Option<u32>,
}

struct Running {
    child: pms_spawn::Child,
    to: Arc<Mouth>,
    /// Whether it was started in its sandbox.
    sandboxed: bool,
    /// What hears it (`listen`), and whether that's ended: then nothing it says is heard, and it's to be started again.
    listening: Option<std::thread::JoinHandle<()>>,
    unheard: Arc<AtomicBool>,
}

/// Says that what hears the studio has ended, however it ended (a panic too), as it's dropped.
struct Unheard(Arc<AtomicBool>);

impl Drop for Unheard {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Release);
    }
}

impl Running {
    fn say(&self, verb: &str, words: &[&str], bytes: &[u8]) -> bool {
        self.to.say(message(verb, words, bytes))
    }
}

impl Tvs {
    /// Every second or so: what the settings say, and how things are. `carded`: the card of achievements is yet to come on screen.
    /// `playing`: the listener for channel 1's videos.
    #[allow(clippy::too_many_arguments, reason = "how everything is, once a second")]
    pub(crate) fn update(&mut self, config: &crate::config::Config, path: &Path, active: bool, battery: bool, pressure: crate::pressure::Pressure, carded: bool, playing: &crate::playing::Playing) {
        match self {
            Tvs::Here(screens) => {
                screens.update(config, path, active, battery, pressure);
                let sets = if active { crate::tv::sets(config) } else { 0 };
                crate::weather::follow(config, path, sets, battery);
                crate::iss::clouds::follow(sets, battery);
                crate::feed::analog::follow(config);
                crate::ph1::hears(playing.board().1.cloned());
                crate::shop::stocked(crate::shop::shelf::stock(config));
            }
            Tvs::Apart(studio) => studio.update(config, path, active, battery, pressure, carded, playing),
        }
    }

    pub fn take_asked(&mut self) -> crate::tv::Asked {
        match self {
            Tvs::Here(screens) => screens.take_asked(),
            Tvs::Apart(_) => heard(|h| crate::tv::Asked { add_tv: std::mem::take(&mut h.add_tv), nuked: std::mem::take(&mut h.nuked), video: h.video.take() }),
        }
    }

    pub fn take_pinned(&mut self) -> Vec<String> {
        match self {
            Tvs::Here(screens) => screens.take_pinned(),
            Tvs::Apart(_) => heard(|h| std::mem::take(&mut h.pinned)),
        }
    }

    pub fn take_spared(&mut self) -> bool {
        match self {
            Tvs::Here(screens) => screens.take_spared(),
            Tvs::Apart(_) => heard(|h| std::mem::take(&mut h.spared)),
        }
    }

    pub fn take_rock_software(&mut self) -> Option<crate::rock::Fallback> {
        match self {
            Tvs::Here(screens) => screens.take_rock_software(),
            Tvs::Apart(_) => heard(|h| h.rock_software.take()),
        }
    }

    /// Why ATTRACT stopped, if it's news: for a game played (or not), and the game it stopped on.
    pub fn take_attract_news(&mut self) -> Option<(bool, String)> {
        match self {
            Tvs::Here(screens) => screens.take_attract_news().map(|(why, game)| (why == crate::cartridges::Going::Played, game)),
            Tvs::Apart(_) => heard(|h| h.attract.take()),
        }
    }

    /// The card of the PIMPBOX's achievements unlocked, when it's to come up. `waiting`: one's still to come on screen.
    pub fn achievements(&mut self, waiting: bool) -> Option<crate::notices::Notice> {
        match self {
            Tvs::Here(_) => crate::achievements::card(waiting),
            Tvs::Apart(_) => heard(|h| h.achievements.take()).map(|unlocked| crate::notices::achievements(&unlocked)),
        }
    }

    pub fn take_flushed(&mut self) -> Option<f32> {
        match self {
            Tvs::Here(_) => crate::iss::take_flushed(),
            Tvs::Apart(_) => heard(|h| h.flushed.take()),
        }
    }

    pub fn take_went(&mut self) -> Option<(f32, f32)> {
        match self {
            Tvs::Here(_) => crate::iss::take_went(),
            Tvs::Apart(_) => heard(|h| h.went.take()),
        }
    }

    pub fn take_pass(&mut self) -> Option<Over> {
        match self {
            Tvs::Here(_) => crate::iss::passes::take_due().map(|p| Over { minutes: p.minutes(), from: p.from, high: p.high, tank: crate::iss::now().reading.and_then(|r| r.urine) }),
            Tvs::Apart(_) => heard(|h| h.pass.take()),
        }
    }

    pub fn take_gi_asked(&mut self) -> bool {
        match self {
            Tvs::Here(_) => crate::iss::take_gi_asked(),
            Tvs::Apart(_) => heard(|h| std::mem::take(&mut h.gi)),
        }
    }

    pub fn take_interview_began(&mut self) -> bool {
        match self {
            Tvs::Here(_) => crate::money::take_interview_began(),
            Tvs::Apart(_) => heard(|h| std::mem::take(&mut h.interview)),
        }
    }

    pub fn take_signal_asked(&mut self) -> Option<&'static str> {
        match self {
            Tvs::Here(_) => crate::feed::analog::take_asked(),
            Tvs::Apart(_) => heard(|h| h.signal.take()),
        }
    }

    /// What's been bought on the shopping channel, and what's been sent back.
    pub(crate) fn take_shopped(&mut self) -> Vec<(crate::shop::Item, bool)> {
        match self {
            Tvs::Here(_) => crate::shop::shelf::take_asked(),
            Tvs::Apart(_) => heard(|h| std::mem::take(&mut h.till)),
        }
    }

    /// Whether a set's showing one of channel 1's videos.
    pub fn on_ph1(&self) -> bool {
        match self {
            Tvs::Here(_) => crate::ph1::watched(),
            Tvs::Apart(_) => heard(|h| h.ph1),
        }
    }

    /// Whether any TV's on the taskbar.
    pub fn any(&self) -> bool {
        match self {
            Tvs::Here(screens) => screens.any(),
            Tvs::Apart(_) => heard(|h| h.any),
        }
    }

    /// Whether somebody's playing the console.
    pub fn played(&self) -> bool {
        match self {
            Tvs::Here(screens) => screens.played(),
            Tvs::Apart(_) => heard(|h| h.played),
        }
    }

    pub fn stop(&mut self) {
        match self {
            Tvs::Here(screens) => screens.stop(),
            Tvs::Apart(studio) => studio.end("the daemon's stopping"),
        }
    }

    /// The studio, if it was started in its sandbox and that's been switched off since, or out of it and it's been switched on,
    /// ended now, to be started again as the settings say: before a sandbox switched off is taken down, which would take its
    /// folders away from it while it ran.
    pub fn follow_sandbox(&mut self) {
        if let Tvs::Apart(studio) = self {
            studio.follow_sandbox();
        }
    }
}

/// The planets in the sky under the station, for PTV's cards: from the studio, if the TVs are there.
pub fn sky_now() -> Option<String> {
    match SKY.lock().unwrap_or_else(PoisonError::into_inner).as_ref() {
        Some((planets, _)) => Some(planets.clone()),
        None => crate::iss::sky_now(),
    }
}

/// And the stars.
pub fn stars_now() -> Option<String> {
    match SKY.lock().unwrap_or_else(PoisonError::into_inner).as_ref() {
        Some((_, stars)) => Some(stars.clone()),
        None => crate::iss::stars_now(),
    }
}

impl Studio {
    #[allow(clippy::too_many_arguments, reason = "how everything is, once a second")]
    fn update(&mut self, config: &crate::config::Config, path: &Path, active: bool, battery: bool, pressure: crate::pressure::Pressure, carded: bool, playing: &crate::playing::Playing) {
        let now = Instant::now();
        *SETS.lock().unwrap_or_else(PoisonError::into_inner) = crate::tv::set_names(config);
        if let Some(r) = &mut self.running
            && let Some(code) = r.child.try_wait()
        {
            crate::log(format!("studio: ended by itself (exit code {code:#x}); started again when it's wanted"));
            self.running = None;
            heard(|h| (h.any, h.played, h.ph1, h.up) = (false, false, false, false));
        }
        // Nothing it says is heard any more (it said something that isn't a message, or what heard it fell over): it'd go on deaf,
        // until what it says filled the pipe and it stopped. Ended, and started again as it would be.
        if self.running.as_ref().is_some_and(|r| r.unheard.load(Ordering::Acquire)) {
            self.end("what it says is no longer heard");
        }
        // Nor reads what it's told: it's hung.
        if self.running.as_ref().is_some_and(|r| r.to.stuck()) {
            self.end("it's stopped reading what it's told");
        }
        self.follow_sandbox();
        // Started while there's a TV on the taskbar, and kept a while after the last goes.
        if crate::tv::sets(config) > 0 {
            self.none_since = None;
        } else {
            if self.running.is_some() && self.none_since.get_or_insert(now).elapsed() >= IDLES {
                self.end("no TV's been on the taskbar for 30 s");
            }
            if self.running.is_none() {
                return;
            }
        }
        if self.running.is_none() {
            self.starts.retain(|t| now.duration_since(*t) < STARTS_IN);
            if self.starts.len() >= STARTS {
                return;
            }
            self.starts.push(now);
            if let Err(e) = self.start(path) {
                crate::log(format!("studio: couldn't be started: {e}"));
                return;
            }
        }
        // PTV's files of yours, changed: they're taken up as the studio starts, so it starts again.
        if self.running.is_some() && crate::iss::skate::yours::stamp() != self.yours {
            self.end("PTV's files in the settings' ptv folder changed");
            return;
        }
        if config.language != self.language {
            if !self.language.is_empty() {
                crate::iss::skate::yours::write();
            }
            self.language.clone_from(&config.language);
        }
        let Some(r) = &self.running else { return };
        let mut said = true;
        // THC's place, as its file now says, each time it's written: the studio can't read the settings' folder.
        let place = crate::config::place_path(path);
        let written = std::fs::metadata(&place).and_then(|m| m.modified()).ok();
        if self.place != Some(written) {
            self.place = Some(written);
            self.place_said += 1;
            let n = self.place_said.to_string();
            said &= match std::fs::read_to_string(&place) {
                Ok(text) => r.say("place", &[&n], text.as_bytes()),
                Err(_) => r.say("place", &[&n, "none"], &[]),
            };
        }
        let text = crate::config::to_toml(config).unwrap_or_default();
        if text != self.config {
            said &= r.say("config", &[], text.as_bytes());
            self.config = text;
        }
        if self.dark != Some(crate::daemon::DISPLAY_OFF.load(Ordering::Relaxed)) {
            let off = crate::daemon::DISPLAY_OFF.load(Ordering::Relaxed);
            said &= r.say("dark", &[flag(off)], &[]);
            self.dark = Some(off);
        }
        let outage = crate::outage::now();
        if self.outage != outage {
            self.outage = outage;
            said &= match outage {
                Some(out) => r.say("outage", &[&out.since.to_string(), out.why.map_or("", crate::outage::Why::name)], &[]),
                None => r.say("outage", &[], &[]),
            };
        }
        if let Some((which, trouble, _)) = crate::trouble::now().filter(|(which, ..)| *which != self.trouble) {
            self.trouble = which;
            said &= r.say("trouble", &[], trouble.said().as_bytes());
        }
        let (which, deals) = crate::money::deals::told();
        if self.deals != which {
            self.deals = which;
            said &= r.say("deals", &[], crate::money::deals::said(&deals).as_bytes());
        }
        let outing = crate::crab::now();
        if self.outing != outing {
            said &= match &outing {
                Some(o) => r.say("crab", &[&o.which.to_string(), flag(o.right), &o.began.to_string(), &o.back.map(|b| b.to_string()).unwrap_or_default()], o.set.as_bytes()),
                None => r.say("crab", &[], &[]),
            };
            self.outing = outing;
        }
        // What's playing is told as it changes (`on_now`): here, only the first time.
        if !self.song {
            self.song = true;
            *PLAYS.lock().unwrap_or_else(PoisonError::into_inner) = Some(Arc::downgrade(&r.to));
            said &= crate::playing::with_song(|song| say_song(&r.to, song));
        }
        let (which, board) = playing.board();
        if self.board != which {
            self.board = which;
            said &= match board.map(|b| pms_spawn::hand_to(r.child.handle(), b.handle())) {
                Some(Ok(theirs)) => r.say("board", &[&theirs.to_string()], &[]),
                _ => r.say("board", &[], &[]),
            };
        }
        if crate::novideo::handed() != self.novideo {
            self.novideo = crate::novideo::handed();
            said &= r.say("novideo", &[], &[]);
        }
        if self.way != pressure.way {
            self.way = pressure.way;
            said &= r.say("way", &[&pressure.way.number().to_string()], &[]);
        }
        // Its place among other programs, and whether it's in efficiency mode: asked for again till all of it's been done, as it has
        // nothing on the graphics card at first.
        let power = crate::efficiency::studio(heard(|h| h.up));
        if self.power != Some(power) && crate::efficiency::put(&r.child, power) {
            self.power = Some(power);
        }
        let p = pressure;
        let stock = crate::shop::shelf::stock(config);
        let shelf: Vec<String> = [i64::from(stock.has), i64::from(stock.out)].into_iter().chain(stock.when).map(|n| n.to_string()).collect();
        let mut words = vec![flag(active), flag(battery), flag(p.ram), flag(p.vram), flag(p.game), flag(p.hidden), flag(carded), flag(crate::money::locked())];
        words.extend(shelf.iter().map(String::as_str));
        said &= r.say("tick", &words, &[]);
        if !said {
            crate::log("studio: it couldn't be told how things are: it's ended, and started again when it's wanted");
            self.end("it stopped listening");
        }
    }

    /// Starts it, and what hears it: as a helper (pms-spawn), in its sandbox if the settings say so, in efficiency mode as they say
    /// of the daemon, whose the TVs were. It starts no program itself: what it would (the console, POOM's checks) it asks of the
    /// daemon, which can make their sandboxes.
    fn start(&mut self, path: &Path) -> Result<(), String> {
        // PTV's files of yours made here, where they're not there yet: one the studio made would be one changed since it started.
        crate::iss::skate::yours::write();
        let exe = std::env::current_exe().map_err(|e| e.to_string())?.with_file_name("pms-studio.exe");
        let command = pms_spawn::Command::new(exe)
            .arg("--data")
            .arg(pms_tap::data_dir())
            .stdin(pms_spawn::Stdio::Piped)
            .stdout(pms_spawn::Stdio::Piped)
            .stderr(pms_spawn::Stdio::Piped)
            .power(crate::efficiency::flags(crate::efficiency::Part::Daemon));
        // What's set for trying a build, or training one (PGO), of where things are and what's done: the studio's to mean the same
        // folders, and do the same, as the daemon. Each only if it's set.
        let command = PASSED.iter().fold(command, |c, name| match std::env::var_os(name) {
            Some(value) => c.env(name, value),
            None => c,
        });
        let sandboxed = crate::sandbox::wanted(crate::sandbox::Helper::Studio);
        let command = if sandboxed {
            let folders = sandboxed_folders();
            let folders: Vec<(&Path, bool)> = folders.iter().map(|(p, w)| (p.as_path(), *w)).collect();
            let container = crate::sandbox::container(crate::sandbox::Helper::Studio, &folders, false).inspect_err(|e| crate::sandbox::said(crate::sandbox::Helper::Studio, e))?;
            command.container(container)
        } else {
            command
        };
        let mut child = command.spawn()?;
        if sandboxed {
            crate::sandbox::said(crate::sandbox::Helper::Studio, "");
        }
        let (Some(to), Some(from), Some(log)) = (child.stdin.take(), child.stdout.take(), child.stderr.take()) else {
            child.kill();
            return Err("no pipes".into());
        };
        let to = Arc::new(Mouth::new(to, "the studio")?);
        // Its own handle to the studio's process, for what it hands over while it hears it: the one the studio's Running has goes
        // when that's dropped.
        let process = Arc::new(pms_spawn::Shared::new(child.handle() as usize)?);
        let unheard = Arc::new(AtomicBool::new(false));
        let mut r = Running { child, to: to.clone(), sandboxed, listening: None, unheard: unheard.clone() };
        crate::log(format!("studio: started (pid {}): the TVs are drawn there", r.child.id()));
        let settings = path.to_path_buf();
        let listening = std::thread::Builder::new().name("studio said".into()).spawn(move || {
            let _unheard = Unheard(unheard);
            listen(from, &to, &settings, &process);
        });
        r.listening = Some(listening.map_err(|e| e.to_string())?);
        std::thread::Builder::new()
            .name("studio's log".into())
            .spawn(move || {
                let (mut log, mut lines) = (BufReader::new(log), Quota::new("studio: its lines in the log", LINES, MINUTE));
                while let Some(line) = crate::pipes::next_line(&mut log) {
                    // (Tracing, it says some for every picture: they're what's wanted.)
                    if crate::trace() || lines.another() {
                        crate::log_line("studio", line.as_deref().unwrap_or("a line too long to log"));
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        // Where the settings are; what the TVs were showing; and PTV's files of yours, before anything's drawn.
        let state = std::fs::read_to_string(crate::tv::state_file()).unwrap_or_default();
        let mut said = r.say("path", &[], path.to_string_lossy().as_bytes()) && r.say("state", &[], state.as_bytes());
        for (name, text, unread) in crate::iss::skate::yours::laid() {
            said &= match unread {
                Some(why) => r.say("ptv", &[name, "unread"], why.as_bytes()),
                None => r.say("ptv", &[name, "laid"], text.as_bytes()),
            };
        }
        if !said {
            return Err("it didn't take where the settings are, nor what's beside them".into());
        }
        (self.config, self.dark, self.novideo, self.yours, self.place, self.outage) = (String::new(), None, crate::novideo::handed(), crate::iss::skate::yours::stamp(), None, None);
        (self.song, self.board, self.deals, self.outing) = (false, 0, 0, None);
        (self.way, self.power) = (crate::others::Way::Clear, None);
        *SKY.lock().unwrap_or_else(PoisonError::into_inner) = None;
        self.running = Some(r);
        Ok(())
    }

    /// Ends it: asks, and if it hasn't in `ENDS_IN`, kills it. Then what it said last is heard, if it's quick (`HEARD_OUT`): what the
    /// TVs were showing, which it says as it ends, is kept before anything goes on without it.
    fn end(&mut self, why: &str) {
        let Some(mut r) = self.running.take() else { return };
        crate::log(format!("studio: ending, as {why}"));
        let _ = r.say("stop", &[], &[]);
        if r.child.wait_timeout(ENDS_IN).is_none() {
            r.child.kill();
            crate::log(format!("studio: it hadn't ended {} s after it was asked to: killed", ENDS_IN.as_secs()));
        }
        if let Some(listening) = r.listening.take() {
            let since = Instant::now();
            while !listening.is_finished() && since.elapsed() < HEARD_OUT {
                std::thread::sleep(Duration::from_millis(10));
            }
            if listening.is_finished() {
                let _ = listening.join();
            } else {
                crate::log(format!("studio: what it said last wasn't all heard {} s after it ended", HEARD_OUT.as_secs()));
            }
        }
        heard(|h| (h.any, h.played, h.ph1, h.up) = (false, false, false, false));
        *SKY.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }

    /// Ended, if it was started in its sandbox and that's switched off now, or out of it and it's switched on: started again as
    /// the settings say, when it's next wanted.
    fn follow_sandbox(&mut self) {
        let wanted = crate::sandbox::wanted(crate::sandbox::Helper::Studio);
        if self.running.as_ref().is_some_and(|r| r.sandboxed != wanted) {
            self.end(if wanted { "its sandbox is switched on" } else { "its sandbox is switched off" });
        }
    }
}

/// What's set, for trying a build or training one, that the studio's given too (`Studio::start`): where the console's games are,
/// ROCK's home and NOVIDEO's folder; where PTV's station is read from, and someone always being here; drawing with the processor;
/// writing the feeds' frames out; tracing.
const PASSED: [&str; 8] = ["PMS_POOM_HOME", "PMS_ROCK_HOME", "PMS_NOVIDEO_DIR", "PMS_ISS_SOURCE", "PMS_ISS_HERE", "PMS_SOLID", "PMS_FEED_FRAMES", "PMS_TRACE"];

/// What the studio's sandbox may reach of PimpMyShell's (and whether it may write there): its own folder (the light, the shaders);
/// NOVIDEO's, for the room as it was traced; the console's home and its games' folder, for what's in it, its demos and the game
/// chosen; the PIMPBOX's achievements; ROCK's home, to tell whether ROCK's there and how it draws. Each made first, so that it can be
/// let in: one that's made later would be one the studio can't see.
fn sandboxed_folders() -> Vec<(PathBuf, bool)> {
    let folders = let_in();
    for (folder, _) in &folders {
        let _ = std::fs::create_dir_all(folder);
    }
    folders
}

fn let_in() -> Vec<(PathBuf, bool)> {
    let mut folders = vec![(own_dir(), true), (crate::novideo::dir(), false), (crate::wads::home(), true), (crate::wads::dir(), true), (crate::wads::achievements().with_file_name(""), true), (crate::rock::home(), false)];
    folders.dedup_by(|a, b| a.0 == b.0);
    folders
}

/// The folders the studio's sandbox is let into (`sandboxed_folders`), for taking that away again.
pub(crate) fn shared_folders() -> Vec<PathBuf> {
    let_in().into_iter().map(|(folder, _)| folder).collect()
}

/// What the studio says, as it says it, until it ends. `process`: the studio's, to hand it what it asks for.
fn listen(from: std::fs::File, to: &Arc<Mouth>, path: &Path, process: &Arc<pms_spawn::Shared>) {
    let mut from = BufReader::new(from);
    let (fetches, consoles, checks) = (Few::new(FETCHES_AT_ONCE), Few::new(CONSOLES_AT_ONCE), Few::new(CHECKS_AT_ONCE));
    let (mut keeps, mut pages, mut starts) = (Quota::new("studio: what the TVs are showing", KEEPS, MINUTE), Quota::new("studio: the settings opened", PAGES_OPENED, MINUTE), Quota::new("studio: the console asked for", CONSOLES, MINUTE));
    let mut added = Quota::new("studio: TVs added", TVS_ADDED, MINUTE);
    let too_many = |said: &Said| answer(to, said.word(0), &(vec!["err".into()], b"the studio asked for too many at once".to_vec()));
    while let Some(said) = hear(&mut from, SAID_MOST) {
        match said.verb.as_str() {
            "fetch" => {
                let Some(one) = fetches.another() else {
                    too_many(&said);
                    continue;
                };
                let to = to.clone();
                let _ = std::thread::Builder::new().name("studio fetch".into()).spawn(move || {
                    let _one = one;
                    fetch_for(&said, &to);
                });
            }
            "screen" => {
                let got = screen_for(&said.text(), process);
                answer(to, said.word(0), &got);
            }
            "console" => {
                let Some(one) = consoles.another().filter(|_| starts.another()) else {
                    too_many(&said);
                    continue;
                };
                let (to, process) = (to.clone(), process.clone());
                let _ = std::thread::Builder::new().name("studio console".into()).spawn(move || {
                    let _one = one;
                    let got = console_for(&said, &process);
                    answer(&to, said.word(0), &got);
                });
            }
            "poom" => {
                let Some(one) = checks.another() else {
                    too_many(&said);
                    continue;
                };
                let to = to.clone();
                let _ = std::thread::Builder::new().name("studio poom".into()).spawn(move || {
                    let _one = one;
                    let ran = checked(&said.text(), &crate::cartridges::list(), &crate::demos::folder()).and_then(|args| crate::demos::poom_here(&args.iter().map(std::ffi::OsString::as_os_str).collect::<Vec<_>>()));
                    let got = match ran {
                        Ok(Some(out)) => (vec!["ok".to_string()], out.into_bytes()),
                        Ok(None) => (vec!["late".to_string()], Vec::new()),
                        Err(e) => (vec!["err".to_string()], e.into_bytes()),
                    };
                    answer(&to, said.word(0), &got);
                });
            }
            "keep" => {
                if said.bytes.len() <= KEEP_MOST
                    && keeps.another()
                    && let Err(e) = crate::config::write_whole(&crate::tv::state_file(), said.text())
                {
                    crate::log(format!("TV: couldn't keep what the TVs were showing: {e}"));
                }
            }
            "page" => match PAGES.into_iter().find(|p| said.bytes == p.as_bytes()) {
                Some(page) if pages.another() => crate::tv::open_settings(path, page),
                Some(_) => {}
                None => strange("it asked for a page of the settings there isn't"),
            },
            "deck" => {
                if let Some(key) = said.word(0).parse().ok().and_then(pms_screen::Deck::from_tune) {
                    crate::playing::press(key);
                }
            }
            "ph1" => heard(|h| h.ph1 = said.flag(0)),
            "up" => heard(|h| h.up = said.flag(0)),
            // Only what's sold there, whatever it says.
            "till" => {
                if let Some(item) = said.word(0).parse().ok().and_then(crate::shop::Item::of_number) {
                    heard(|h| {
                        h.till.retain(|(i, _)| *i != item);
                        h.till.push((item, said.flag(1)));
                    });
                }
            }
            "add_tv" if added.another() => heard(|h| h.add_tv = true),
            "add_tv" => {}
            "nuke" => heard(|h| of_a_set(&mut h.nuked, said.text(), &SETS.lock().unwrap_or_else(PoisonError::into_inner))),
            "pin" => heard(|h| of_a_set(&mut h.pinned, said.text(), &SETS.lock().unwrap_or_else(PoisonError::into_inner))),
            "video" => heard(|h| h.video = crate::config::CONSOLE_VIDEO.iter().copied().find(|v| *v == said.word(0))),
            "spared" => heard(|h| h.spared = true),
            "rock_software" => heard(|h| h.rock_software = Some(crate::rock::Fallback { since: time(said.word(0)), until: time(said.word(1)), once: said.flag(2), sandboxed: said.flag(3), why: clipped(&said.text(), 300) })),
            // The game's name is on the notice.
            "attract" => heard(|h| h.attract = Some((said.flag(0), clipped(&said.text(), 100)))),
            "achievements" => heard(|h| unlock(h.achievements.get_or_insert_with(Vec::new), &said.text())),
            "flushed" => heard(|h| h.flushed = said.word(0).parse().ok()),
            "went" => heard(|h| h.went = said.word(0).parse().ok().zip(said.word(1).parse().ok())),
            "pass" => heard(|h| {
                h.pass = match (said.word(0).parse(), said.word(1).parse(), said.word(2).parse()) {
                    (Ok(minutes), Ok(from), Ok(high)) => Some(Over { minutes, from, high, tank: said.word(3).parse().ok() }),
                    _ => None,
                }
            }),
            "gi" => heard(|h| h.gi = true),
            "interview" => heard(|h| h.interview = true),
            "signal" => heard(|h| h.signal = crate::config::PIMPER_SIGNALS.iter().copied().find(|s| *s == said.word(0))),
            "any" => heard(|h| h.any = said.flag(0)),
            "played" => heard(|h| h.played = said.flag(0)),
            "sky" => *SKY.lock().unwrap_or_else(PoisonError::into_inner) = Some(sky_said(&said.text())),
            other => strange(&format!("it said `{}`, which the daemon doesn't know", clipped(other, 40))),
        }
    }
}

/// Answers what the studio asked (`ask`), by its number `id`: `got`'s words, and its bytes.
fn answer(to: &Mouth, id: &str, got: &(Vec<String>, Vec<u8>)) {
    let words: Vec<&str> = std::iter::once(id).chain(got.0.iter().map(String::as_str)).collect();
    to.say_in_turn(message("answer", &words, &got.1));
}

/// What pms-poom.exe is run with, for what the studio asked of it (demos.rs), a line each: a game's maps, or a demo played on one.
/// The game's one that's here (`all`), and the demo one in `demos`, as the daemon has them: by its name alone, as a path of the
/// studio's choosing could have you signed in to a server of its choosing. Nothing else is asked of it.
fn checked(asked: &str, all: &[crate::cartridges::Cartridge], demos: &Path) -> Result<Vec<std::ffi::OsString>, String> {
    let here = |wad: &str| match known_cartridge(wad, all) {
        Some(crate::cartridges::Cartridge::Poom(wad)) => Some(wad.into_os_string()),
        _ => None,
    };
    // Its name's its number (demos.rs's `Demo::lmp`): nothing else, which could mean another folder.
    let demo_here = |demo: &str| {
        let name = Path::new(demo).file_name()?.to_str()?;
        let number = name.strip_suffix(".lmp")?;
        (!number.is_empty() && number.bytes().all(|b| b.is_ascii_digit())).then(|| demos.join(name).into_os_string())
    };
    let args = match asked.split('\n').collect::<Vec<_>>()[..] {
        ["--maps", wad] => here(wad).map(|wad| vec!["--maps".into(), wad]),
        ["--check", wad, demo] => here(wad).zip(demo_here(demo)).map(|(wad, demo)| vec!["--check".into(), wad, demo]),
        _ => None,
    };
    args.ok_or_else(|| "the studio asked for a game that isn't here, or for something else of it".into())
}

/// Fetches what the studio asked for, if it's what it fetches (`FETCHES`), and no more than `FETCH_MOST` of it; and says what came.
fn fetch_for(said: &Said, to: &Mouth) {
    let most = said.word(5).parse().unwrap_or(0);
    let got = match fetch_named(said.word(1), said.word(2)) {
        Some(_) if most > FETCH_MOST => Err(format!("the studio asked for a fetch of up to {most} bytes, more than it may")),
        Some((.., hosts)) if !crate::net::is_to(&said.text(), hosts) => Err("the studio asked for a fetch from somebody it isn't let ask".into()),
        Some((what, kind, _)) => {
            let patience = Duration::from_millis(said.word(3).parse().unwrap_or(20_000));
            crate::fetch::fetch(what, kind, &said.text(), patience, said.word(4).parse().unwrap_or(0), most)
        }
        None => Err(format!("the studio asked for a fetch it can't: {} {}", said.word(1), said.word(2))),
    };
    let got = match got {
        Ok(g) => (vec!["ok".into(), g.status.to_string(), g.width.to_string(), g.height.to_string()], g.body),
        Err(e) => (vec!["err".into()], e.into_bytes()),
    };
    answer(to, said.word(0), &got);
}

/// Makes the screen called `name` for one of the studio's sets (`SETS`), and hands it over: its memory, its event and the event that
/// pokes it, by the numbers the studio has them by. No other's: Twatch's sets, the console and the crab have screens too.
fn screen_for(name: &str, process: &pms_spawn::Shared) -> (Vec<String>, Vec<u8>) {
    if !SETS.lock().unwrap_or_else(PoisonError::into_inner).iter().any(|set| set == name) {
        return (vec!["err".into()], b"there's no set called that now".to_vec());
    }
    let handed = pms_screen::Screen::create(name).and_then(|screen| {
        let (mapping, event) = screen.handles();
        let to = |h: usize| if h == 0 { Ok(0) } else { pms_spawn::hand_to(process.number() as _, h) };
        Ok([to(mapping)?, to(event)?, to(screen.poke_handle())?])
    });
    match handed {
        Ok(h) => (["ok".to_string()].into_iter().chain(h.iter().map(usize::to_string)).collect(), Vec::new()),
        Err(e) => (vec!["err".into()], format!("{name}: {e}").into_bytes()),
    }
}

/// The game the studio asks the console to be started with, as the daemon finds it among those that are here (`all`, as
/// `cartridges::list` has them): POOM's by its WAD, in the daemon's own folder for them; ROCK, if it's here. None for anything else.
fn known_cartridge(said: &str, all: &[crate::cartridges::Cartridge]) -> Option<crate::cartridges::Cartridge> {
    use crate::cartridges::Cartridge;
    let asked = Cartridge::from_said(said);
    let same_wad = |c: &Cartridge| match (c, &asked) {
        (Cartridge::Poom(here), Cartridge::Poom(there)) => here.file_name().zip(there.file_name()).is_some_and(|(a, b)| a.eq_ignore_ascii_case(b)),
        _ => false,
    };
    all.iter().find(|c| **c == asked).or_else(|| all.iter().find(|c| same_wad(c))).cloned()
}

/// Starts the console as the studio asked (`start_console`), and hands it over: its process, its job, its stderr and its screen.
/// Its job then ends with the studio's hold on it, as if the studio had started it. Which of its games are sandboxed is as the
/// settings say here, and the game's one that's here: what the studio says of either isn't taken, so that a studio that had been
/// taken over couldn't have a game started out of its sandbox, nor on a file of its choosing. Not all handed over, it's ended.
fn console_for(said: &Said, process: &pms_spawn::Shared) -> (Vec<String>, Vec<u8>) {
    use crate::sandbox::Helper;
    let text = said.text();
    let (efficient, cartridge) = text.split_once('\n').unwrap_or((&text, ""));
    let Some(cartridge) = known_cartridge(cartridge, &crate::cartridges::list()) else {
        strange("it asked for the console with a game that isn't here: not started");
        return (vec!["ok".into(), "1".into(), "1".into(), "none".into()], Vec::new());
    };
    // Only what the settings can say: both go on the console's command line.
    let (video, efficient) = (said.word(1), efficient);
    if !crate::config::CONSOLE_VIDEO.contains(&video) || !crate::config::PIMPBOX_EFFICIENT.contains(&efficient) {
        return (vec!["err".into(), "1".into(), "1".into()], b"the studio asked for the console some way there isn't".to_vec());
    }
    let asked = crate::tv::ConsoleAsk {
        cartridge,
        video: video.to_string(),
        on: said.flag(2),
        efficient: efficient.to_string(),
        attract: said.flag(3),
        sandboxes: (crate::sandbox::wanted(Helper::Poom), crate::sandbox::wanted(Helper::Rock)),
        parent: unsafe { windows::Win32::System::Threading::GetProcessId(windows::Win32::Foundation::HANDLE(process.number() as _)) },
    };
    let started = crate::tv::start_console(&asked);
    let (poom, rock) = (flag(started.poom).to_string(), flag(started.rock).to_string());
    let handed = started.console.and_then(|console| {
        let Some((mut child, screen)) = console else { return Ok(None) };
        let to = |h: usize| if h == 0 { Ok(0) } else { pms_spawn::hand_to(process.number() as _, h) };
        // Its process and its job, to wait for and to end, and for nothing else: the console isn't in a sandbox, and the studio is.
        let (its_process, its_job) = child.hand_to(process.number() as _)?;
        // Held until it's handed over: it's closed here after.
        let err = child.stderr.take();
        let stderr = err.as_ref().map_or(0, |e| std::os::windows::io::AsRawHandle::as_raw_handle(e) as usize);
        let (mapping, event) = screen.handles();
        let handles = (|| Ok::<_, String>([its_process, its_job, to(stderr)?, to(mapping)?, to(event)?, to(screen.poke_handle())?]))();
        match handles {
            Ok(handles) => Ok(Some((child.id(), handles))),
            Err(e) => {
                child.kill();
                Err(e)
            }
        }
    });
    match handed {
        Ok(Some((pid, h))) => (["ok".to_string(), poom, rock, "started".into(), pid.to_string()].into_iter().chain(h.iter().map(usize::to_string)).collect(), Vec::new()),
        Ok(None) => (vec!["ok".into(), poom, rock, "none".into()], Vec::new()),
        Err(e) => (vec!["err".into(), poom, rock], e.into_bytes()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_comes_out_as_it_went_in() {
        let mut wire = Vec::new();
        say(&mut wire, "fetch", &["7", "Iss", "Post"], b"https://example.test/a b\nc").unwrap();
        say(&mut wire, "tick", &["1", "0"], &[]).unwrap();
        let mut input = std::io::Cursor::new(wire);
        assert_eq!(hear(&mut input, MOST), Some(Said { verb: "fetch".into(), words: vec!["7".into(), "Iss".into(), "Post".into()], bytes: b"https://example.test/a b\nc".to_vec() }));
        assert_eq!(hear(&mut input, MOST), Some(Said { verb: "tick".into(), words: vec!["1".into(), "0".into()], bytes: Vec::new() }));
        assert_eq!(hear(&mut input, MOST), None);
        // One that says more than there is, or more than may be, isn't one.
        assert_eq!(hear(&mut std::io::Cursor::new(b"page 9\nshort".to_vec()), MOST), None);
        assert_eq!(hear(&mut std::io::Cursor::new(format!("page {}\n", MOST + 1).into_bytes()), MOST), None);
        // The daemon hears no more than the studio has to say, though it's all there.
        let sky = |n: usize| std::io::Cursor::new(message("sky", &[], &vec![b'x'; n]));
        assert!(hear(&mut sky(SAID_MOST), SAID_MOST).is_some() && hear(&mut sky(SAID_MOST + 1), SAID_MOST).is_none());
    }

    #[test]
    fn a_studio_that_makes_things_up_changes_little() {
        // A set there is, once.
        let sets = ["TV".to_string(), "TV 2".to_string()];
        let mut named = Vec::new();
        for name in ["TV 2", "TV 2", "TV 3", "clock", "", "TV 2"] {
            of_a_set(&mut named, name.into(), &sets);
        }
        assert_eq!(named, ["TV 2"]);
        // The sky as it is goes through as it is; one that's a flood doesn't.
        let sky = "mars:0.500:0.250,moon:0.100:0.900\n*a+1.2:0.123:0.456,*b-0.1:0.001:0.999";
        assert_eq!(sky_said(sky), ("mars:0.500:0.250,moon:0.100:0.900".into(), "*a+1.2:0.123:0.456,*b-0.1:0.001:0.999".into()));
        assert_eq!(sky_said("\n"), (String::new(), String::new()));
        assert_eq!(sky_said("moon:0.100:0.900"), ("moon:0.100:0.900".into(), String::new()));
        let (planets, stars) = sky_said(&format!("{}\n{},x:0:0\tlink=calc.exe,moon:0.1:0.9\n", "*a+1.2:0.1:0.4,".repeat(9000), "x".repeat(9000)));
        assert!(planets.split(',').count() == SKY_MOST && stars == "moon:0.1:0.9", "{} {stars}", planets.len());
        // An achievement once, however often it's said.
        let mut unlocked = Vec::new();
        let first = crate::achievements::ALL[0].id;
        unlock(&mut unlocked, &format!("{first} {first} no-such-thing"));
        unlock(&mut unlocked, first);
        assert_eq!(unlocked.len(), 1);
    }

    #[test]
    fn only_what_the_studio_fetches_goes_by_its_names() {
        for (u, k, from) in FETCHES {
            assert!(fetch_named(&format!("{u:?}"), &format!("{k:?}")).is_some_and(|(back, kind, hosts)| back == u && format!("{kind:?}") == format!("{k:?}") && hosts == from));
        }
        // Twitch's, the updates', a download to keep, and a use with a kind that isn't its own, aren't.
        for (u, k) in [("Live", "Picture"), ("Video", "Get"), ("Updates", "Head"), ("Downloads", "Stream"), ("Downloads", "Download"), ("Iss", "Get"), ("Elsewhere", "Get"), ("Weather", "Ftp")] {
            assert!(fetch_named(u, k).is_none(), "{u} {k}");
        }
    }

    #[test]
    fn what_it_fetches_is_from_who_its_use_is_from() {
        let from = |what: &str, kind: &str, url: &str| fetch_named(what, kind).is_some_and(|(.., hosts)| crate::net::is_to(url, hosts));
        // Each address the TVs' own code makes.
        assert!(from("Iss", "Post", crate::iss::tlcp::SERVER));
        assert!(from("Weather", "Get", crate::weather::openmeteo::FORECAST) && from("Weather", "Get", crate::weather::nws::API));
        assert!(from("Clouds", "Jpeg", crate::iss::clouds::URL));
        assert!(crate::demos::ADDRESSES.iter().all(|a| from("Downloads", "Get", a) && from("Downloads", "Lmp", a)));
        for elsewhere in ["https://example.com/?at=home", "http://api.weather.gov/", "https://api.weather.gov.example.com/", "https://api.weather.gov@example.com/", "https://api.weather.gov:8443/", "https://example.com\\api.weather.gov", "HTTPS://api.weather.gov/", ""] {
            assert!(!from("Weather", "Get", elsewhere), "{elsewhere}");
        }
    }

    #[test]
    fn a_line_of_words_that_never_ends_isnt_waited_for() {
        assert_eq!(hear(&mut BufReader::new(std::io::repeat(b'x')), MOST), None);
        assert_eq!(hear(&mut std::io::Cursor::new(b"tick 0 1".to_vec()), MOST), None, "cut short");
    }

    #[test]
    fn a_time_comes_back_to_the_second() {
        let t = std::time::UNIX_EPOCH + Duration::from_secs(1_800_000_000);
        assert_eq!(time(&secs(t)), t);
        // One past what a time can be is 1970, not a panic.
        assert_eq!(time(&u64::MAX.to_string()), std::time::UNIX_EPOCH);
    }

    #[test]
    fn the_console_is_started_only_with_a_game_thats_here() {
        use crate::cartridges::Cartridge;
        let dir = PathBuf::from(r"C:\here\wads");
        let all = [Cartridge::Poom(dir.join("freedoom1.wad")), Cartridge::Poom(dir.join("DOOM2.WAD"))];
        assert_eq!(known_cartridge(&dir.join("freedoom1.wad").to_string_lossy(), &all), Some(all[0].clone()));
        // The same WAD, by a folder the studio says otherwise: the daemon's own.
        assert_eq!(known_cartridge(r"C:\there\wads\doom2.wad", &all), Some(all[1].clone()));
        assert_eq!(known_cartridge(r"C:\there\wads\evil.wad", &all), None);
        assert_eq!(known_cartridge("", &all), None);
        // ROCK only when it's here.
        assert_eq!(known_cartridge("rock", &all), None);
        assert_eq!(known_cartridge("rock", &[Cartridge::Rock]), Some(Cartridge::Rock));
        // And POOM's asked only what the TVs ask it, of one of those.
        let demos = dir.join("demos");
        assert_eq!(checked("--maps\nC:\\there\\wads\\doom2.wad", &all, &demos), Ok(vec!["--maps".into(), dir.join("DOOM2.WAD").into_os_string()]));
        // On a demo that's among the demos here, wherever the studio says it is.
        let check = |demo: &str| checked(&format!("--check\n{}\n{demo}", dir.join("freedoom1.wad").display()), &all, &demos);
        for demo in [&*demos.join("12345.lmp").to_string_lossy(), r"\\example.test\share\12345.lmp", r"C:\elsewhere\12345.lmp", r"..\12345.lmp", "12345.lmp"] {
            assert_eq!(check(demo), Ok(vec!["--check".into(), dir.join("freedoom1.wad").into_os_string(), demos.join("12345.lmp").into_os_string()]), "{demo}");
        }
        for not in ["--maps", "", "..", r"C:\here\wads\demos", "demos.toml", ".lmp", "a.lmp:b.lmp", r"C:\demos\c:a.lmp", "a.lmp ", "12345.lmp/.."] {
            assert!(check(not).is_err(), "{not}");
        }
        for not in ["--maps\nC:\\there\\evil.wad", "--check\nC:\\there\\evil.wad\n12345.lmp", "--run\nfreedoom1.wad", "--maps", ""] {
            assert!(checked(not, &all, &demos).is_err(), "{not}");
        }
    }

    #[test]
    fn an_answer_that_comes_late_goes_to_what_was_left_for_it() {
        static GOT: Mutex<Vec<Vec<String>>> = Mutex::new(Vec::new());
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        ASKED.lock().unwrap().get_or_insert_with(HashMap::new).insert(id, Waiting::Late(|said| GOT.lock().unwrap().push(said.words)));
        answered(Said { verb: "answer".into(), words: vec![id.to_string(), "ok".into()], bytes: Vec::new() });
        answered(Said { verb: "answer".into(), words: vec![id.to_string(), "again".into()], bytes: Vec::new() });
        assert_eq!(*GOT.lock().unwrap(), vec![vec!["ok".to_string()]]);
    }

    #[test]
    fn an_answer_goes_to_what_asked_by_its_number_and_no_further() {
        let (tx, rx) = mpsc::channel();
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        ASKED.lock().unwrap().get_or_insert_with(HashMap::new).insert(id, Waiting::Asker(tx));
        // Another's number, and one that isn't a number, go nowhere; its own comes without the number.
        answered(Said { verb: "answer".into(), words: vec![(id + 1_000_000).to_string(), "ok".into()], bytes: Vec::new() });
        answered(Said { verb: "answer".into(), words: vec!["seven".into()], bytes: Vec::new() });
        answered(Said { verb: "answer".into(), words: Vec::new(), bytes: Vec::new() });
        assert!(rx.try_recv().is_err());
        answered(Said { verb: "answer".into(), words: vec![id.to_string(), "ok".into(), "1".into()], bytes: b"what".to_vec() });
        assert_eq!(rx.try_recv().unwrap(), Said { verb: "answer".into(), words: vec!["ok".into(), "1".into()], bytes: b"what".to_vec() });
        // Answered, it's no longer waited for: a second answer by the same number goes nowhere.
        assert!(!ASKED.lock().unwrap().as_ref().unwrap().contains_key(&id));
    }

    #[test]
    fn what_the_studio_may_reach_is_never_the_settings() {
        let settings = crate::config::config_dir();
        for (folder, _) in let_in() {
            assert!(!folder.starts_with(&settings), "{}", folder.display());
        }
        assert!(let_in().iter().any(|(f, write)| *f == own_dir() && *write));
        // Nor what the console loads: it's in no sandbox.
        assert!(let_in().iter().all(|(f, _)| !crate::wads::shaders().starts_with(f)));
    }
}
