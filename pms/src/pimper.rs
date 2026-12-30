//! The Media Pimper in a window of its own: pinned from its card beside a TV's remote (the TAP's pimper.rs), it stays, wherever it's
//! put, until it's closed. The window's another program's, pms-twaterama's (its pimper.rs), one for each set that has one, in
//! Twaterama's sandbox; this starts it, tells it what the set says and hands it the set's pictures, passes on what it's asked for,
//! and keeps where it was left (`pimper.txt`, beside the settings), and whether it was open: it's back, where it was, when
//! PimpMyShell is.
//!
//! The picture's the same feed as the card's (crate::feed), asked for the same way, through the set's screen: only while the window
//! can be seen and is playing, and the display's on. Meanwhile the screen says that there's a window (`in_a_window`), and the
//! card stays away.
//!
//! What it's told, a line each: `text <what> <words>`; `channels\t<number>\t<name>...`; `place <x> <y> <width> <height> <largest>
//! <on top>`, or `card <x> <y>`, where the card was; `open front`, or `open quiet`, which doesn't take the keyboard; `front`; and,
//! as they change, `says <what>\t...`, the set's own words for the card, `channel <n>`, `power <0|1>`, `turns <0|1>` (whether the
//! picture's a camera's, to look round with) and `picture <handle>` (0: none). It says: `wants <0|1>`, whether it's to have the
//! picture; `placed ...`, as `place`; `signal <n>`, `tune <n>`, `step <1|-1>`, `on`, `look <across> <down> <wheel> <across> <down>`;
//! `closed`, by whoever's watching, or `ending`, as they sign out; and `note <words>`, for the log.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel, sync_channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use pms_screen::{Button, Screen};

use crate::pipes::{Mouth, Quota, clipped, next_line};

/// How often the set's looked at for a window: what it says, its picture's offer, and that it's still wanted.
const LOOK: Duration = Duration::from_millis(150);
/// The feed, at its own size (crate::feed's), as the card asks for it.
const FEED: (u32, u32) = (crate::feed::FEED_W as u32, crate::feed::FEED_H as u32);
/// How long a set's screen may take to be there: the TVs start after the daemon has.
const SCREEN: Duration = Duration::from_secs(120);
/// How much of what a window's said may wait for the thread that looks after it. It says a few things a second, or as many as the
/// mouse does.
const WAITING: usize = 256;
/// The most lines in the log that are a window's to cause, in a minute.
const LINES: u32 = 100;

/// Where a window is: its corner and its size, in the screen's pixels, as it is when it's neither the largest it can be nor put
/// away; whether it's that large; and whether it's kept on top of the others.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Place {
    at: (i32, i32),
    size: (i32, i32),
    largest: bool,
    on_top: bool,
}

impl Place {
    /// `<x> <y> <width> <height> <largest> <on top>`, as a window says it, and it's kept.
    fn read(text: &str) -> Option<Place> {
        let mut n = text.split_whitespace().map(|w| w.parse::<i32>().ok());
        let mut next = || n.next().flatten();
        let place = Place { at: (next()?, next()?), size: (next()?, next()?), largest: next()? != 0, on_top: next()? != 0 };
        // A window says it, from its sandbox: nothing no window could be.
        let (far, big) = (1 << 17, 1..=1 << 15);
        (place.at.0.abs() < far && place.at.1.abs() < far && big.contains(&place.size.0) && big.contains(&place.size.1)).then_some(place)
    }

    fn said(&self) -> String {
        format!("{} {} {} {} {} {}", self.at.0, self.at.1, self.size.0, self.size.1, u8::from(self.largest), u8::from(self.on_top))
    }
}

/// What's kept of a set's window: where it was, and whether it's open.
#[derive(Clone, PartialEq, Debug)]
struct Kept {
    set: String,
    place: Option<Place>,
    open: bool,
}

/// `<open> <place, or - six times> <set>`, a line each.
fn read(text: &str) -> Vec<Kept> {
    text.lines()
        .filter_map(|line| {
            let mut words = line.splitn(8, ' ');
            let open = words.next()? == "1";
            let place: Vec<&str> = words.by_ref().take(6).collect();
            let set = words.next().filter(|s| !s.is_empty())?.to_string();
            Some(Kept { set, place: Place::read(&place.join(" ")), open })
        })
        .collect()
}

fn write(kept: &[Kept]) -> String {
    kept.iter().map(|k| format!("{} {} {}\n", u8::from(k.open), k.place.map_or_else(|| "- - - - - -".to_string(), |p| p.said()), k.set.replace(['\r', '\n'], " "))).collect()
}

/// What a window's thread hears.
enum Event {
    /// It said this.
    Said(String),
    /// It's ended.
    Gone,
    /// It's to come to the front.
    Front,
    /// It's to go, whoever's watching not having asked.
    Leave,
}

/// How a window ended.
#[derive(Clone, Copy, PartialEq, Debug)]
enum End {
    /// Closed, by whoever was watching.
    Closed,
    /// Told to go.
    Told,
    /// Gone with the session, as you signed out.
    Session,
    /// By itself, or it never opened.
    Failed,
}

/// A window's thread and the daemon's loop, between them.
#[derive(Default)]
struct Shared {
    place: Mutex<Option<Place>>,
    /// Its picture's being asked for.
    watched: AtomicBool,
}

struct Open {
    set: String,
    tell: Sender<Event>,
    shared: Arc<Shared>,
    thread: std::thread::JoinHandle<End>,
}

/// The windows there are, and what's kept of those there were.
#[derive(Default)]
pub(crate) struct Windows {
    open: Vec<Open>,
    kept: Option<Vec<Kept>>,
    /// Since one went with the session: none's started again while that ends.
    ending: Option<Instant>,
}

fn kept_file() -> PathBuf {
    crate::config::beside_config("pimper.txt")
}

impl Windows {
    /// The windows as they're to be, now: one for each set whose Media Pimper has been `pinned`, in front, and for each that had
    /// one when PimpMyShell last went, quietly; none for a set that isn't on the taskbar any more, or while there are none (`sets`,
    /// empty while PimpMyShell's paused).
    pub(crate) fn follow(&mut self, sets: &[String], active: bool, pinned: Vec<String>) {
        let mut kept = self.kept.take().unwrap_or_else(|| std::fs::read_to_string(kept_file()).map(|t| read(&t)).unwrap_or_default());
        let before = kept.clone();
        // Those that have ended.
        for i in (0..self.open.len()).rev() {
            let at = *self.open[i].shared.place.lock().unwrap_or_else(PoisonError::into_inner);
            let slot = slot(&mut kept, &self.open[i].set);
            slot.place = at.or(slot.place);
            if self.open[i].thread.is_finished() {
                let gone = self.open.remove(i);
                let end = gone.thread.join().unwrap_or(End::Failed);
                // One that ended by itself isn't started again by itself: it would only do that again.
                slot.open &= matches!(end, End::Told | End::Session);
                self.ending = if end == End::Session { Some(Instant::now()) } else { self.ending };
                crate::log(format!("Media Pimper: {}'s window {}", gone.set, match end {
                    End::Closed => "was closed",
                    End::Told => "went",
                    End::Session => "went as you signed out",
                    End::Failed => "ended by itself",
                }));
            }
        }
        // A set that's gone takes its window with it, for good; paused, it's back when PimpMyShell is.
        if active {
            kept.iter_mut().filter(|k| !sets.contains(&k.set)).for_each(|k| k.open = false);
        }
        for name in pinned.iter().filter(|name| active && sets.contains(name)) {
            slot(&mut kept, name).open = true;
        }
        for o in &self.open {
            if !active || !sets.contains(&o.set) {
                let _ = o.tell.send(Event::Leave);
            } else if pinned.contains(&o.set) {
                let _ = o.tell.send(Event::Front);
            }
        }
        let ending = self.ending.is_some_and(|at| at.elapsed() < Duration::from_secs(30));
        for k in kept.iter_mut().filter(|k| active && !ending && k.open && sets.contains(&k.set)) {
            if self.open.iter().any(|o| o.set == k.set) {
                continue;
            }
            match start(&k.set, k.place, pinned.contains(&k.set)) {
                Ok(open) => self.open.push(open),
                Err(e) => {
                    crate::log(format!("Media Pimper: no window for {}: {e}", k.set));
                    k.open = false;
                }
            }
        }
        if kept != before
            && let Err(e) = crate::config::write_whole(&kept_file(), write(&kept))
        {
            crate::log(format!("Media Pimper: couldn't keep where its windows are: {e}"));
        }
        self.kept = Some(kept);
    }

    /// Whether somebody may be watching one: its picture's wanted, and the display's on.
    pub(crate) fn watched(&self) -> bool {
        self.open.iter().any(|o| o.shared.watched.load(Ordering::Relaxed))
    }
}

impl Drop for Windows {
    fn drop(&mut self) {
        for o in &self.open {
            let _ = o.tell.send(Event::Leave);
        }
    }
}

/// What's kept of the window of `set`: made if there's nothing yet.
fn slot<'a>(kept: &'a mut Vec<Kept>, set: &str) -> &'a mut Kept {
    let at = kept.iter().position(|k| k.set == set).unwrap_or_else(|| {
        kept.push(Kept { set: set.to_string(), place: None, open: false });
        kept.len() - 1
    });
    &mut kept[at]
}

/// Starts the window of `set`, where it was (`place`), `asked` for just now or back by itself: on a thread of its own, which looks
/// after it till it ends.
fn start(set: &str, place: Option<Place>, asked: bool) -> Result<Open, String> {
    let (tell, events) = channel();
    let shared = Arc::new(Shared { place: Mutex::new(place), watched: AtomicBool::new(false) });
    let thread = {
        let (set, tell, shared) = (set.to_string(), tell.clone(), shared.clone());
        std::thread::Builder::new().name("Media Pimper".into()).spawn(move || {
            look_after(&set, place, asked, tell, &events, &shared).unwrap_or_else(|e| {
                crate::log(format!("Media Pimper: {set}'s window: {e}"));
                End::Failed
            })
        })
    }
    .map_err(|e| e.to_string())?;
    Ok(Open { set: set.to_string(), tell, shared, thread })
}

/// The set's screen, once it's there; None if the window's told to go first.
fn screen_of(set: &str, events: &Receiver<Event>) -> Result<Option<Screen>, String> {
    let since = Instant::now();
    loop {
        match Screen::open(set) {
            Ok(s) => return Ok(Some(s)),
            Err(e) if since.elapsed() > SCREEN => return Err(e),
            Err(_) => {}
        }
        if matches!(events.recv_timeout(LOOK), Ok(Event::Leave)) {
            return Ok(None);
        }
    }
}

/// A window, from its start to its end.
fn look_after(set: &str, place: Option<Place>, asked: bool, tell: Sender<Event>, events: &Receiver<Event>, shared: &Shared) -> Result<End, String> {
    let Some(screen) = screen_of(set, events)? else { return Ok(End::Told) };
    let exe = std::env::current_exe().map_err(|e| e.to_string())?.with_file_name("pms-twaterama.exe");
    let mut command = pms_spawn::Command::new(exe).arg("--pimper").stdin(pms_spawn::Stdio::Piped).stdout(pms_spawn::Stdio::Piped).power(crate::efficiency::flags(crate::efficiency::Part::Helpers));
    let sandboxed = crate::sandbox::wanted(crate::sandbox::Helper::Twaterama);
    if sandboxed {
        command = command.container(crate::sandbox::container(crate::sandbox::Helper::Twaterama, &[], false).inspect_err(|e| crate::sandbox::said(crate::sandbox::Helper::Twaterama, e))?);
    }
    let mut child = command.spawn()?;
    if sandboxed {
        crate::sandbox::said(crate::sandbox::Helper::Twaterama, "");
    }
    // The click on its card's pin may bring something to the front, and hands that on to it; one that's back by itself doesn't.
    let front = asked && may_come_forward(child.id());
    let (Some(stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else { return Err("no pipes".into()) };
    let to = Mouth::new(stdin, "the Media Pimper")?;
    // Each thing it says has a place among those waiting first, given back as it's heard (`Window::next`). With none left, the thread
    // that reads it waits, and then the window does, its pipe full: never the daemon's loop, whose words come the same way without one.
    // The places go with `Window`, and with them that thread, whatever it was waiting for.
    let (places, waiting) = sync_channel(WAITING);
    std::thread::spawn(move || {
        let mut stdout = std::io::BufReader::new(stdout);
        while let Some(line) = next_line(&mut stdout) {
            if let Some(line) = line
                && (places.send(()).is_err() || tell.send(Event::Said(line)).is_err())
            {
                return;
            }
        }
        let _ = tell.send(Event::Gone);
    });
    crate::log(format!("Media Pimper: a window for {set} (pid {})", child.id()));
    let mut one = Window { screen, to, child, waiting, lines: Quota::new("Media Pimper: its window's lines in the log", LINES, Duration::from_secs(60)), passer: crate::surfaces::Passer::default(), wants: false, asking: false, shown: 0, failed: None, language: "", said: BTreeMap::new(), told: BTreeMap::new(), turns: false };
    // Told of the set first, so that it opens with its words on it.
    one.look(shared);
    one.to.say(match place {
        Some(p) => format!("place {}\n", p.said()),
        None => format!("card {} {}\n", one.screen.card_at().0, one.screen.card_at().1),
    });
    one.to.say(format!("open {}\n", if front { "front" } else { "quiet" }));
    let end = one.run(events, shared);
    shared.watched.store(false, Ordering::Relaxed);
    one.screen.no_window();
    if one.asking {
        one.screen.want_preview(0, 0);
    }
    Ok(end)
}

/// Whether process `pid` may come to the front, as this one may.
fn may_come_forward(pid: u32) -> bool {
    unsafe { windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(pid) }.is_ok()
}

fn one_line(text: &str) -> String {
    text.replace(['\r', '\n', '\t'], " ")
}

/// A window that's open.
struct Window {
    screen: Screen,
    to: Mouth,
    child: pms_spawn::Child,
    /// A place taken for each thing it's said that's still to be heard.
    waiting: Receiver<()>,
    /// What it may still have the log say.
    lines: Quota,
    passer: crate::surfaces::Passer,
    /// Whether it's to have the picture (it can be seen, and is playing), and whether the set's being asked for it.
    wants: bool,
    asking: bool,
    /// The offer of the picture it's been handed (0: none), and one that couldn't be, and when that was last tried.
    shown: u64,
    failed: Option<(u64, Instant)>,
    /// The language it's been told its words in.
    language: &'static str,
    /// The set's words for the card, as last passed on, by what they are; and the rest it's been told of.
    said: BTreeMap<String, String>,
    told: BTreeMap<&'static str, String>,
    /// The picture's a camera's, to look round with.
    turns: bool,
}

/// How long it has to go once it's told to, before it's ended; and once it's said itself that it's closed.
const LEAVING: Duration = Duration::from_secs(2);
const CLOSING: Duration = Duration::from_secs(5);
/// How long till a picture that couldn't be handed over is tried again.
const AGAIN: Duration = Duration::from_secs(1);

impl Window {
    /// What's next, waited for `patience` at most. What it's said leaves its place to another.
    fn next(&self, events: &Receiver<Event>, patience: Duration) -> Result<Event, RecvTimeoutError> {
        let event = events.recv_timeout(patience)?;
        if matches!(event, Event::Said(_)) {
            let _ = self.waiting.try_recv();
        }
        Ok(event)
    }

    fn run(&mut self, events: &Receiver<Event>, shared: &Shared) -> End {
        let (mut closed, mut ending, mut looked) = (None::<Instant>, false, Instant::now());
        loop {
            match self.next(events, LOOK.saturating_sub(looked.elapsed())) {
                Ok(Event::Said(line)) => {
                    if line == "closed" {
                        closed = closed.or(Some(Instant::now()));
                    } else if line == "ending" {
                        ending = true;
                    } else {
                        self.heard(&line, shared);
                    }
                    if closed.is_none() && looked.elapsed() < LOOK {
                        continue;
                    }
                }
                Ok(Event::Gone) | Err(RecvTimeoutError::Disconnected) => return if closed.is_some() { End::Closed } else if ending { End::Session } else { End::Failed },
                Ok(Event::Front) => {
                    may_come_forward(self.child.id());
                    self.to.say("front\n");
                }
                Ok(Event::Leave) => {
                    self.to.say("close\n");
                    let since = Instant::now();
                    while since.elapsed() < LEAVING && !matches!(self.next(events, LEAVING), Ok(Event::Gone) | Err(_)) {}
                    return End::Told;
                }
                Err(RecvTimeoutError::Timeout) => {}
            }
            looked = Instant::now();
            if self.to.stuck() {
                crate::log("Media Pimper: its window's stopped reading, and is ended");
                return End::Failed;
            }
            match closed {
                Some(at) if at.elapsed() > CLOSING => {
                    crate::log("Media Pimper: its window said it was closed and stayed, and is ended");
                    return End::Closed;
                }
                Some(_) => {}
                None => self.look(shared),
            }
        }
    }

    /// What it says: from its sandbox, so only believed as far as it's something it may ask for.
    fn heard(&mut self, line: &str, shared: &Shared) {
        let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
        let n = || rest.trim().parse::<i32>().ok();
        match word {
            "wants" => self.wants = n() == Some(1),
            "placed" => {
                if let Some(p) = Place::read(rest) {
                    *shared.place.lock().unwrap_or_else(PoisonError::into_inner) = Some(p);
                }
            }
            "signal" => {
                if let Some(n) = n().and_then(|n| u32::try_from(n).ok()).filter(|n| (*n as usize) < crate::config::PIMPER_SIGNALS.len()) {
                    self.screen.ask_signal(n);
                }
            }
            // Only a channel: what else a screen takes for one (pms-screen's BUMP and on) isn't this window's to ask for.
            "tune" => {
                if let Some((channel, _)) = pms_screen::CHANNELS.iter().find(|(c, _)| n().is_some_and(|n| i64::from(n) == i64::from(*c))) {
                    self.switch_on();
                    self.screen.tune(*channel);
                }
            }
            "step" => self.screen.press(if n() == Some(-1) { Button::ChannelDown } else { Button::ChannelUp }),
            "on" => self.switch_on(),
            "look" => {
                let by: Vec<i32> = rest.split_whitespace().filter_map(|w| w.parse().ok()).map(|n: i32| n.clamp(-10_000, 10_000)).collect();
                if let ([dx, dy, wheel, sx, sy], true) = (by.as_slice(), self.turns) {
                    if (*dx, *dy, *wheel) != (0, 0, 0) {
                        self.screen.look(*dx, *dy, *wheel);
                    }
                    if (*sx, *sy) != (0, 0) {
                        self.screen.slide(*sx, *sy);
                    }
                }
            }
            "note" if self.lines.another() => crate::log(format!("Media Pimper: its window: {}", clipped(rest, 200))),
            _ => {}
        }
    }

    fn switch_on(&self) {
        if !self.screen.status().tv_on {
            self.screen.press(Button::TvPower);
        }
    }

    /// Tells it `what`, if that's changed.
    fn tell(&mut self, what: &'static str, now: String) {
        if self.told.get(what) != Some(&now) {
            self.to.say(format!("{what} {now}\n"));
            self.told.insert(what, now);
        }
    }

    /// Its words, in the language of now: its own, the channels' names, and what any set says, for one that's off, which says nothing.
    fn words(&mut self, channel: u32) {
        use crate::lang::pimper as t;
        for (what, words) in [("on_top", t::ON_TOP), ("full_screen", t::FULL_SCREEN), ("off", t::OFF)] {
            self.to.say(format!("text {what} {}\n", one_line(words.t())));
        }
        self.to.say(format!("channels{}\n", pms_screen::CHANNELS.iter().map(|(n, _)| format!("\t{n}\t{}", one_line(&crate::tv::channel_name(*n)))).collect::<String>()));
        for line in crate::feed::card_words(crate::feed::Input::of(channel)).lines().filter_map(|l| l.strip_prefix("pimper\t")) {
            self.to.say(format!("says {line}\n"));
        }
        // What the set says itself goes over that, all of it again.
        self.said.values_mut().for_each(String::clear);
    }

    /// Looks at the set: what it says that's new is passed on, and its picture's asked for and handed over.
    fn look(&mut self, shared: &Shared) {
        self.screen.in_a_window();
        let (status, info) = (self.screen.status(), self.screen.info());
        let language = crate::lang::language().code;
        if self.language != language {
            self.language = language;
            self.words(status.channel);
        }
        self.turns = status.tv_on && status.channel == pms_screen::ISS_CHANNEL;
        self.tell("power", u8::from(status.tv_on).to_string());
        self.tell("channel", status.channel.to_string());
        self.tell("turns", u8::from(self.turns).to_string());
        for line in news(&info, &mut self.said) {
            self.to.say(format!("says {line}\n"));
        }
        let dark = crate::daemon::DISPLAY_OFF.load(Ordering::Relaxed) || crate::money::locked();
        let asking = self.wants && status.tv_on && !dark;
        shared.watched.store(asking, Ordering::Relaxed);
        if asking {
            self.screen.want_preview(FEED.0, FEED.1);
            self.screen.watch();
        } else if self.asking {
            self.screen.want_preview(0, 0);
        }
        self.asking = asking;
        let (n, from, handle) = self.screen.preview();
        let n = if handle == 0 || !asking { 0 } else { n };
        if n != self.shown && self.failed.is_none_or(|(of, at)| of != n || at.elapsed() >= AGAIN) {
            let theirs = if n == 0 { Ok(0) } else { self.passer.pass(from, handle, self.child.handle()) };
            match theirs {
                Ok(theirs) => {
                    self.to.say(format!("picture {theirs}\n"));
                    (self.shown, self.failed) = (n, None);
                }
                // None meanwhile; and it's said once of each offer, however often that's tried.
                Err(e) => {
                    if self.failed.is_none_or(|(of, _)| of != n) && self.lines.another() {
                        crate::log(format!("Media Pimper: the picture couldn't be handed to its window: {e}"));
                    }
                    if self.shown != 0 {
                        self.to.say("picture 0\n");
                    }
                    (self.shown, self.failed) = (0, Some((n, Instant::now())));
                }
            }
        }
    }
}

/// What's new in what a set says for the card (its `info`'s `pimper` lines) since `said`, which is brought up to date: each changed line,
/// `<what>\t...`, and the bare name of each that's gone.
fn news(info: &str, said: &mut BTreeMap<String, String>) -> Vec<String> {
    let now: BTreeMap<String, String> = info.lines().filter_map(|l| l.strip_prefix("pimper\t")).filter_map(|l| l.split_once('\t')).map(|(what, says)| (what.to_string(), says.to_string())).collect();
    let mut out: Vec<String> = now.iter().filter(|(what, says)| said.get(*what) != Some(says)).map(|(what, says)| format!("{what}\t{says}")).collect();
    out.extend(said.keys().filter(|what| !now.contains_key(*what)).cloned());
    *said = now;
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn where_a_window_was_is_kept_whatever_its_set_is_called() {
        let kept = vec![
            Kept { set: "TV".into(), place: Some(Place { at: (-1200, 40), size: (656, 603), largest: false, on_top: true }), open: true },
            Kept { set: "the other TV ".into(), place: None, open: false },
            Kept { set: "2".into(), place: Some(Place { at: (0, 0), size: (900, 800), largest: true, on_top: false }), open: false },
        ];
        assert_eq!(read(&write(&kept)), kept);
        assert_eq!(read(&write(&kept).replace('\n', "\r\n")), kept, "whatever its lines end in");
        assert!(read("").is_empty() && read("rubbish\n\n1 2 3\n").is_empty());
        // One that's gone wrong is as if it had never been put anywhere.
        assert_eq!(read("1 5 5 0 20 0 0 TV\n"), [Kept { set: "TV".into(), place: None, open: true }]);
    }

    #[test]
    fn a_window_only_says_places_a_window_could_be() {
        assert_eq!(Place::read("10 20 656 603 1 0"), Some(Place { at: (10, 20), size: (656, 603), largest: true, on_top: false }));
        for bad in ["", "10 20 656 603 1", "10 20 0 603 1 0", "10 20 -5 603 1 0", "10 20 99999999 603 1 0", "2147483647 20 656 603 0 0", "a b c d e f"] {
            assert_eq!(Place::read(bad), None, "{bad}");
        }
    }

    #[test]
    fn only_whats_new_is_passed_on() {
        let mut said = BTreeMap::new();
        let first = news("alone\t0\npimper\tclip\tBAD MONEY\npimper\trate\t270 Kbps\npimper\tview\t1\tone\ttwo\n", &mut said);
        assert_eq!(first, ["clip\tBAD MONEY", "rate\t270 Kbps", "view\t1\tone\ttwo"]);
        assert!(news("pimper\tclip\tBAD MONEY\npimper\trate\t270 Kbps\npimper\tview\t1\tone\ttwo\niss\tother\n", &mut said).is_empty());
        assert_eq!(news("pimper\tclip\tBAD MONEY\npimper\tview\t2\tone\ttwo\n", &mut said), ["view\t2\tone\ttwo", "rate"], "and what's gone, by its name alone");
    }

    /// A window of the set called `name`, told on `to`.
    fn window(name: &str, to: std::fs::File) -> Window {
        let child = pms_spawn::Command::new(std::env::current_exe().unwrap()).arg("--list").arg("nothing-is-called-this").stdout(pms_spawn::Stdio::Null).spawn().unwrap();
        Window { screen: Screen::open(name).unwrap(), to: Mouth::new(to, "a test").unwrap(), child, waiting: sync_channel(1).1, lines: Quota::new("a test", 10, Duration::from_secs(60)), passer: crate::surfaces::Passer::default(), wants: false, asking: false, shown: 0, failed: None, language: "", said: BTreeMap::new(), told: BTreeMap::new(), turns: false }
    }

    #[test]
    fn in_another_language_all_its_words_are_said_again() {
        let name = format!("test-pimper-words-{}", std::process::id());
        let set = Screen::create(&name).unwrap();
        set.set_info("alone\t0\npimper\tclip\tBAD MONEY\n");
        let (told, to) = std::io::pipe().unwrap();
        let (mut one, shared) = (window(&name, std::os::windows::io::OwnedHandle::from(to).into()), Shared::default());
        one.look(&shared);
        one.look(&shared);
        one.language = "another";
        one.look(&shared);
        drop(one);
        let told = std::io::read_to_string(told).unwrap();
        for words in ["text on_top ", "text off ", "channels\t", "says menu\t", "says clip\tBAD MONEY\n"] {
            assert_eq!(told.matches(words).count(), 2, "{words:?} in {told}");
        }
        assert!(told.rfind("says clip").unwrap() > told.rfind("says menu").unwrap(), "the set's own words go over what any says");
    }

    #[test]
    fn a_window_asks_only_for_what_it_may() {
        let name = format!("test-pimper-{}", std::process::id());
        let set = Screen::create(&name).unwrap();
        set.set_status(pms_screen::Status { channel: 401, tv_on: true, ..Default::default() });
        let (mut one, shared) = (window(&name, std::fs::File::options().write(true).open("NUL").unwrap()), Shared::default());
        // A channel there is, and none of what else a screen would take for one.
        one.heard("tune 99", &shared);
        assert_eq!(set.take_tune(), Some(99));
        for no in [6, pms_screen::BUMP, pms_screen::SKATE, pms_screen::TILL] {
            one.heard(&format!("tune {no}"), &shared);
            assert_eq!(set.take_tune(), None, "{no}");
        }
        one.heard("signal 2", &shared);
        assert_eq!(set.take_signal(), Some(2));
        one.heard("signal 99", &shared);
        one.heard("signal -1", &shared);
        assert_eq!(set.take_signal(), None);
        // The camera's only looked round with where there is one.
        one.heard("look 5 6 120 0 0", &shared);
        assert_eq!(set.take_look(), [0; 5]);
        one.turns = true;
        one.heard("look 5 6 120 7 99999999", &shared);
        assert_eq!(set.take_look(), [5, 6, 120, 7, 10_000]);
        // It's switched on for a channel, if it's off, and not off.
        one.heard("on", &shared);
        assert_eq!(set.presses(Button::TvPower), 0);
        set.set_status(pms_screen::Status { channel: 401, tv_on: false, ..Default::default() });
        one.heard("tune 5", &shared);
        assert_eq!((set.presses(Button::TvPower), set.take_tune()), (1, Some(5)));
        one.heard("placed 5 6 700 640 0 1", &shared);
        assert_eq!(shared.place.lock().unwrap().unwrap().at, (5, 6));
        // Looked at, the set knows there's a window, and its picture's asked for only while the window can be seen.
        one.look(&shared);
        assert!(set.windowed_within(1_000) && set.preview_wanted().is_none());
        set.set_status(pms_screen::Status { channel: 401, tv_on: true, ..Default::default() });
        one.heard("wants 1", &shared);
        one.look(&shared);
        // (Not while the session's locked: nobody's at a build server's desktop.)
        assert_eq!(set.preview_wanted().is_some(), shared.watched.load(Ordering::Relaxed));
        // One that can't be handed over (this is no picture) isn't taken for one that it has, but tried again, in a while.
        let nul = std::fs::File::open("NUL").unwrap();
        let offer = set.offer_preview(std::process::id(), std::os::windows::io::AsRawHandle::as_raw_handle(&nul) as u64);
        one.look(&shared);
        if shared.watched.load(Ordering::Relaxed) {
            assert!(one.shown == 0 && one.failed.is_some_and(|f| f.0 == offer));
        }
        one.heard("wants 0", &shared);
        one.look(&shared);
        assert!(set.preview_wanted().is_none());
    }

    #[test]
    fn only_so_much_of_what_a_window_says_waits() {
        let name = format!("test-pimper-waits-{}", std::process::id());
        let _set = Screen::create(&name).unwrap();
        let mut one = window(&name, std::fs::File::options().write(true).open("NUL").unwrap());
        let (places, waiting) = sync_channel(2);
        one.waiting = waiting;
        let (tell, events) = channel();
        for _ in 0..2 {
            places.try_send(()).unwrap();
            tell.send(Event::Said("on".into())).unwrap();
        }
        assert!(places.try_send(()).is_err(), "no more till one's heard");
        // The daemon's own words need no place.
        tell.send(Event::Front).unwrap();
        assert!(matches!(one.next(&events, LOOK), Ok(Event::Said(_))) && places.try_send(()).is_ok() && places.try_send(()).is_err());
        assert!(matches!(one.next(&events, LOOK), Ok(Event::Said(_))) && matches!(one.next(&events, LOOK), Ok(Event::Front)));
        assert!(matches!(one.next(&events, Duration::ZERO), Err(RecvTimeoutError::Timeout)));
        // With the window gone, whoever's waiting for a place waits no longer.
        while places.try_send(()).is_ok() {}
        let reading = std::thread::spawn(move || places.send(()));
        drop(one);
        assert!(reading.join().unwrap().is_err());
    }

    #[test]
    fn only_a_set_there_is_has_a_window() {
        let mut windows = Windows { open: Vec::new(), kept: Some(Vec::new()), ending: None };
        windows.follow(&[], true, vec!["no such TV".into()]);
        assert!(windows.kept.as_ref().is_some_and(Vec::is_empty) && windows.open.is_empty());
    }
}
