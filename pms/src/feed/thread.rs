//! The feeds' thread: the one thread that puts up a channel's feed, never a set's own. A set whose remote's card is up gives it the
//! moment it's showing, each time it shows another (`publish`), and goes on with its own frames; the channel's screen is drawn for
//! it on a thread of the feed's own, the origin's (`Origin`: THC's, pimpcast.rs's `Feeder`; P&D's, money/feed.rs's; the set's own
//! channels', tv/feed.rs's; PTV's, iss/feed.rs's), and this sends what's newest of it through the broadcast signal (analog.rs);
//! or, the console's own picture (console.rs), down its component cable (component.rs); and presents what changed of the raster to
//! the card's surface (`Preview`), at the compositor's moment for it (pace.rs).
//!
//! It does all that on the card's own clock (`Clock`): 60 times a second, whatever the channel's own rate, as a tuner card put out
//! a field each 60th of a second whatever was on. Each tick takes each set's latest moment, if it's said one since, and puts up the
//! raster that tick makes: the composite signal's changes with every one, its fields' colour frames going through NTSC's sequence
//! by the clock's own count, so a channel holding still shows a living signal. What doesn't change with time (today's subtle
//! signal, the component cable) makes the same raster to the byte from the same screen, so with nothing new it's kept as it is,
//! and nothing's put up: 60 a second in effect. With nothing on the clock to do, the thread rests until a set says something.
//! The clock ticks half a tick after the sets' own (pms_screen's `tick`), so that a set moving at 60 has said each moment by the
//! tick that shows it; the moments keep their own timing, which the clock never changes. A tick it's too late for is dropped, and a
//! moment it was too late to draw before the next came is never drawn: it's always the set's moment now, a frame dropped rather
//! than a frame behind. It runs below the sets' threads' priority, only while a card is up, and lets go of all it held, the
//! surface, the clock and the letters, when none is.
//!
//! A picture of a channel can take longer than a tick to draw (PTV's news ~14 ms with the graphics card, a scene's first ~27 ms;
//! P&D's parts drawn 15 times a second up to 18 ms, on every fourth tick), and drawn on this thread, the tick it was drawn on put
//! its picture up late, and the next on time: a picture held a refresh or two too long, then one too short. Drawn on the origin's
//! thread, it's taken in when it's done, and every tick puts up its picture on time, with what's newest of what's finished.
//! P&D's, whose every 60th is its clock's alone, is drawn ahead (`AHEAD`), each 60th for the tick that shows it.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use pms_screen::Screen;

use super::analog::Chain;
use super::component::Component;
use super::console::Console;
#[cfg(test)]
use super::signal::Signal;
use super::{FEED_H, FEED_W, Input, Rect, SCREEN_H, SCREEN_W};
use pms_draw::straight::Frame;

/// What a set shows at a moment, as its feed needs it: THC's box's phase; P&D's 60th of a second; one of the set's own channels;
/// the static between channels; or the console.
#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Moment {
    Thc(crate::pimpcast::Moment),
    Money(crate::money::Moment),
    /// The test card, the crab, static or Captain Midnight (tv/feed.rs).
    Set(crate::tv::feed::Moment),
    /// Between channels: the tuner card tunes as the set does, and shows the same static from the same numbers (`from`); or, going
    /// to the console's channel (`component`), the capture card's other input has nothing to lock to yet.
    Tuning { from: u32, component: bool },
    /// The console, on its component cable.
    Console(ConsoleMoment),
    /// Number One: its main program, or what PTV's playing (iss/feed.rs).
    Iss(crate::iss::feed::Moment),
    /// pH1: the song that's on, or that there's none (ph1/).
    Ph1(crate::ph1::Moment),
    /// H$N: what's for sale (shop/).
    Shop(crate::shop::Moment),
}

/// The console as a set on its channel sees it: its process (another, and it's another console), how many of its own pictures
/// it's put up, whether it's putting out anything at all, and what's in it, for the card to say; and its screen, as the set has it
/// (in the studio, sandboxed, it can't be opened by its name).
#[derive(Clone, Default)]
pub(crate) struct ConsoleMoment {
    pub pid: u32,
    pub pictures: u64,
    pub on: bool,
    pub game: String,
    pub screen: Option<std::sync::Arc<pms_screen::Screen>>,
}

/// The same moment: the same screen, not only one like it.
impl PartialEq for ConsoleMoment {
    fn eq(&self, other: &ConsoleMoment) -> bool {
        let same = match (&self.screen, &other.screen) {
            (Some(a), Some(b)) => std::sync::Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        same && self.pid == other.pid && self.pictures == other.pictures && self.on == other.on && self.game == other.game
    }
}

impl std::fmt::Debug for ConsoleMoment {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ConsoleMoment").field("pid", &self.pid).field("pictures", &self.pictures).field("on", &self.on).field("game", &self.game).field("screen", &self.screen.is_some()).finish()
    }
}

impl Moment {
    /// When it was, as far as it says (ms since 1970): THC's box's moment, P&D's 60th of a second.
    fn at(&self) -> Option<u64> {
        match self {
            Moment::Thc(m) => Some(m.now().max(0) as u64),
            Moment::Money(m) => Some(m.ms()),
            _ => None,
        }
    }

    /// Which of the card's inputs it comes in on.
    pub(crate) fn input(&self) -> Input {
        match self {
            Moment::Console(_) | Moment::Tuning { component: true, .. } => Input::Component,
            _ => Input::Broadcast,
        }
    }
}

/// A set's latest, for the thread to draw: its name, its screen, its moment, and how many it's said.
type Todo = (String, Arc<Screen>, Moment, u64);

/// What a set has said: its screen, the latest moment it showed, how many it's said, and what its card's to say of what's on.
struct Slot {
    screen: Arc<Screen>,
    moment: Moment,
    said: u64,
    about: String,
}

/// The sets whose cards are up, by their names; and whether the thread's running.
#[derive(Default)]
struct Shared {
    slots: HashMap<String, Slot>,
    running: bool,
}

static SHARED: Mutex<Option<Shared>> = Mutex::new(None);
static WAKE: Condvar = Condvar::new();
/// Whether any set's card is up: a set without one says so every frame, with no lock taken.
static ANY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether any set's feed is being drawn: its card's up, or the Media Pimper's window, or Twaterama.
pub(crate) fn up() -> bool {
    ANY.load(std::sync::atomic::Ordering::Relaxed)
}

fn shared<T>(with: impl FnOnce(&mut Shared) -> T) -> T {
    let mut guard = SHARED.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    with(guard.get_or_insert_with(Shared::default))
}

/// The set called `name`, its card up, shows `moment` on `screen`: the feeds' thread draws it on the card's next tick, started if
/// it isn't running. (`_now`, the set's clock, isn't what the card goes by: it has a clock of its own.)
pub(crate) fn publish(name: &str, screen: &Arc<Screen>, moment: Moment, _now: u64) {
    let start = shared(|s| {
        let slot = s.slots.entry(name.to_string()).or_insert_with(|| Slot { screen: screen.clone(), moment: moment.clone(), said: 0, about: String::new() });
        if slot.said == 0 || slot.moment != moment {
            (slot.moment, slot.said) = (moment, slot.said + 1);
        }
        ANY.store(true, std::sync::atomic::Ordering::Relaxed);
        let start = !s.running;
        s.running = true;
        start
    });
    WAKE.notify_all();
    if start && let Err(e) = std::thread::Builder::new().name("feeds".into()).spawn(run) {
        crate::log(format!("TV: the feeds' thread couldn't start: {e}"));
        shared(|s| s.running = false);
    }
}

/// The set called `name` has no card up (or is going): its feed stops, and its surface goes.
pub(crate) fn withdraw(name: &str) {
    if !ANY.load(std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    if shared(|s| s.slots.remove(name).is_some()) {
        WAKE.notify_all();
    }
}

/// What the card of the set called `name` is to say of what's on (crate::feed's `about`), if its feed's playing.
pub(crate) fn about(name: &str) -> String {
    if !ANY.load(std::sync::atomic::Ordering::Relaxed) {
        return String::new();
    }
    shared(|s| s.slots.get(name).map(|s| s.about.clone()).unwrap_or_default())
}

/// A feed being put up for a set: which of the set's moments it last had, the channel's screen as the origin's drawn it (`Origin`,
/// on a thread of its own) or the console's, the broadcast signal and the component cable, which of the two the raster that's up
/// came in on, what's changed of the raster that isn't up yet (the component cable's, or another input's raster, whole), and where
/// it goes.
struct Job {
    screen: Arc<Screen>,
    seen: u64,
    origin: Option<Origin>,
    /// The channel's screen as what the origin drew has made it, for the signal to take in.
    drawn: Vec<u8>,
    console: Option<Console>,
    signal: Chain,
    component: Option<Component>,
    input: Input,
    pending: Option<Vec<Rect>>,
    preview: Preview,
    /// What was last taken in, as `Frames` says it (P&D's 60th, THC's ms) with where P&D's ticker or THC's crawl was, and whether
    /// this tick took in anything; and whether P&D's being drawn on the clock's own ticks (while its set keeps up: `on_the_tick`).
    drew: i64,
    ticker: Option<i64>,
    took: bool,
    on_tick: bool,
    /// What the card says of what's playing (crate::feed's `about`), and of how much of it the player's reading: the bytes of
    /// pictures taken in since when, and what that came to a second, in thousands of bits.
    clip: String,
    read: u64,
    since: Option<Instant>,
    kbps: Option<u64>,
}

impl Job {
    fn new(screen: Arc<Screen>) -> Job {
        Job { screen, seen: 0, origin: None, drawn: vec![0; SCREEN_W * SCREEN_H * 4], console: None, signal: Chain::new(), component: None, input: Input::Broadcast, pending: None, preview: Preview::default(), drew: -1, ticker: None, took: false, on_tick: false, clip: String::new(), read: 0, since: None, kbps: None }
    }

    /// How much the player's reading, a second at a time: what the pictures it's taken in came to, all the rows of each that
    /// changed (four bytes a pixel), as the bit rate a player says it's playing at. Whether it's said something new.
    fn reading(&mut self) -> bool {
        let now = Instant::now();
        let since = *self.since.get_or_insert(now);
        let ms = now.duration_since(since).as_millis() as u64;
        if ms < 1000 {
            return false;
        }
        let kbps = Some(self.read * 8 / ms);
        (self.read, self.since) = (0, Some(now));
        let new = kbps != self.kbps;
        self.kbps = kbps;
        new
    }

    /// What the card's to say, now: the clip, and the bit rate once there's been a second of it.
    fn words(&self) -> String {
        if self.clip.is_empty() {
            return String::new();
        }
        format!("{}{}", self.clip, self.kbps.map(super::rate).unwrap_or_default())
    }

    /// Only what `moment` comes in with is kept: the console and the component cable while it's the console's, the origin's thread
    /// while it's a broadcast.
    fn keep_only(&mut self, moment: &Moment) {
        if !matches!(moment, Moment::Console(_)) {
            self.console = None;
        }
        if moment.input() != Input::Component {
            self.component = None;
        } else {
            self.origin = None;
        }
    }

    /// Whether the clock's to tick for it with no new moment: its raster changes by itself, its screen holding still (a composite
    /// signal's); or its channel's drawn on the clock's ticks (P&D's), or moves between the set's moments (PTV's bug fading), or the
    /// origin has drawn something not yet taken in; with a surface to put it on.
    fn moves(&self) -> bool {
        self.input == Input::Broadcast && (self.signal.moves() || self.on_tick || self.origin.as_ref().is_some_and(Origin::busy)) && self.preview.is_up()
    }

    /// Whether P&D's being drawn on the sets' tick `k`, its set keeping up (it's said one of the last few ticks); for the clock to
    /// tick each tick for it (the origin's thread draws it so, `next`).
    fn on_the_tick(&mut self, moment: &Moment, k: Option<u64>) {
        self.on_tick = matches!((moment, k), (Moment::Money(m), Some(k)) if mode() >= 1 && (-1..=KEEPING_UP).contains(&(k as i64 - m.tick())));
    }

    /// Whether `moment` is to be taken in on output frame `n`: always, but for a broadcast that's still broadcast, its chain down
    /// its ladder, between the ticks it takes a screen in on (analog.rs's `Ladder`).
    fn wants(&self, moment: &Moment, n: u64) -> bool {
        moment.input() != Input::Broadcast || self.input != Input::Broadcast || self.signal.takes_at(n)
    }

    /// The set's latest moment, the `said`th, at the sets' tick `k`: a broadcast's is told the origin's thread, which draws it (or,
    /// P&D's, the ticks ahead of it), for a tick to take in when it's done (`take_drawn`); the console's comes down its component
    /// cable, captured at once. What the card's to say of it, if there's anything new to say.
    fn take(&mut self, name: &str, moment: Moment, said: u64, k: u64) -> Option<String> {
        self.keep_only(&moment);
        let input = moment.input();
        let (parts, about) = match moment {
            Moment::Thc(_) | Moment::Money(_) | Moment::Set(_) | Moment::Iss(_) | Moment::Ph1(_) | Moment::Shop(_) | Moment::Tuning { component: false, .. } => {
                if self.origin.is_none() {
                    self.origin = Origin::start(name);
                }
                if let Some(o) = &self.origin {
                    o.tell(&moment, said, k);
                }
                (None, None)
            }
            Moment::Tuning { component: true, .. } => (Some(self.component.get_or_insert_with(Component::new).no_input().to_vec()), None),
            Moment::Console(c) => {
                let (console, component) = (self.console.get_or_insert_with(Console::new), self.component.get_or_insert_with(Component::new));
                let parts = if !c.on {
                    Some(component.no_input().to_vec())
                } else if let Some(changed) = console.draw(c.pid, c.screen.as_ref()) {
                    self.read += (changed.w * changed.h * 4) as u64;
                    Some(component.encode(console.pixels(), &[changed]).to_vec())
                } else if c.pictures == 0 {
                    // On, and nothing put out yet: black, with a picture's timing.
                    let changed = console.black();
                    self.read += (changed.w * changed.h * 4) as u64;
                    Some(component.encode(console.pixels(), &[changed]).to_vec())
                } else {
                    None
                };
                (parts, Some(super::about_console(&c.game)))
            }
        };
        // A raster that's come in on the other input goes up whole.
        if self.input != input {
            self.input = input;
            self.pending = Some(Vec::new());
        } else if let Some(parts) = parts.filter(|p| !p.is_empty()) {
            self.pending = merged(self.pending.take(), Some(parts));
        }
        about
    }

    /// What the origin's drawn for the sets' tick `k` and before (P&D's), or at all (every other channel's), taken in, in turn, into
    /// the signal, on output frame `n` if its chain takes a screen in then: the card's words, if they've anything new to say, and
    /// when the newest moment taken in was (`Moment::at`).
    fn take_drawn(&mut self, k: u64, n: u64) -> (Option<String>, Option<u64>) {
        self.took = false;
        let Some(origin) = self.origin.as_ref().filter(|_| self.input == Input::Broadcast && self.signal.takes_at(n)) else { return (None, None) };
        let (mut changed, mut about, mut at) = (None, None, None);
        for mut d in origin.take(k) {
            self.took = true;
            self.read += d.rows.len() as u64;
            (self.drew, self.ticker) = (d.drew, d.ticker);
            if let Some(parts) = d.changed.take() {
                d.unpack(&parts, &mut self.drawn);
                changed = merged(changed, Some(parts));
            }
            about = d.about.or(about);
            at = d.at.or(at);
        }
        if let Some(parts) = changed {
            let all = [Rect::new(0, 0, SCREEN_W, SCREEN_H)];
            self.signal.encode(&self.drawn, if parts.is_empty() { &all } else { &parts });
        }
        (about, at)
    }

    /// Output frame `n` of the card's clock, the sets' tick `k` whose time (to the µs since 1970) is `due`: what the origin's
    /// drawn by then taken in, as late as can be before the compositor's moment for its picture (pace.rs), the raster it makes put
    /// up then, as far as it's changed; nothing, if it hasn't. What `take_drawn` says.
    fn put_up(&mut self, name: &str, n: u64, k: Option<u64>, due: Option<u64>) -> (Option<String>, Option<u64>) {
        let paced = due.filter(|_| mode() >= 2 && self.preview.is_up()).and_then(|due| self.preview.slot(due));
        if let Some(p) = &paced {
            self.preview.wait_till(p.slot - TAKE_EARLY_US as i64 * qpf() / 1_000_000);
        }
        let said = k.map_or((None, None), |k| self.take_drawn(k, n));
        let began = cycles();
        let parts = match self.input {
            Input::Broadcast => merged(self.signal.output(n), self.pending.take()),
            Input::Component => self.pending.take(),
        };
        self.preview.show(name, &self.screen, raster(self.input, &self.signal, self.component.as_ref()), parts.as_deref(), paced);
        // What the signal and its present cost, for its ladder (analog.rs's `Ladder`).
        if self.input == Input::Broadcast {
            self.signal.spent(name, cycles() - began, counter());
        }
        said
    }

    /// No tick: its surface seen to, all the same (one being made, offered when it's come).
    fn see_to(&mut self, name: &str) {
        self.preview.show(name, &self.screen, raster(self.input, &self.signal, self.component.as_ref()), None, None);
    }
}

/// How long before the compositor's moment for a picture what the origin's drawn is taken in: the signal's time (on the graphics
/// card, a few ms of its passes) and its present.
const TAKE_EARLY_US: u64 = 4_000;

/// How many of the sets' ticks ahead of the card's clock P&D's screen is drawn (`Origin`): two, so that a picture that takes as
/// long as two ticks, after one that took little, is still in time for its tick; and how many drawn pictures wait to be taken in
/// at the most, the origin's thread resting till there's room.
const AHEAD: i64 = 2;
const DEPTH: usize = 3;

/// The channel's screen, drawn on a thread of its own, the origin's (`draws`), for a set whose card is up: whatever the set says,
/// told it by the feeds' thread each tick (`tell`), drawn as soon as it can be; P&D's, on the clock's own ticks, `AHEAD` of them.
/// What it draws waits for a tick to take it in (`take`), the rows that changed of each, in turn. It goes when its feed does, or
/// when the console's channel comes in on its component cable instead, and lets go of what it held (`forget`) when it does.
struct Origin {
    shared: Arc<Drawing>,
}

/// What the feeds' thread and the origin's share: the origin's worklist, and a word to it when that's changed.
struct Drawing {
    state: Mutex<Drawer>,
    wake: Condvar,
}

/// The origin's worklist: the set's latest moment, how many it's said, and the clock's latest tick (the sets' `k`); whether it's to
/// stop; what it's drawn and isn't taken in yet, oldest first; and whether its channel moves between the set's moments (PTV's bug
/// fading), for the clock to tick for it.
#[derive(Default)]
struct Drawer {
    moment: Option<Moment>,
    said: u64,
    tick: u64,
    stop: bool,
    drawn: VecDeque<Drawn>,
    moving: bool,
}

/// A picture of the channel, drawn: P&D's 60th it's of, if it's drawn on the clock's ticks; what changed of it since the picture
/// drawn before (no rects: all of it; none: nothing), and those rows of it, rect by rect; what the card's to say of it; when its
/// moment was (`Moment::at`); and what `Frames` says of it.
struct Drawn {
    tick: Option<i64>,
    changed: Option<Vec<Rect>>,
    rows: Vec<u8>,
    about: Option<String>,
    at: Option<u64>,
    drew: i64,
    ticker: Option<i64>,
}

impl Drawn {
    /// `screen`'s rows in `parts` (no rects: all of it), in a picture of `SCREEN_W` by `SCREEN_H`.
    fn pack(screen: &[u8], parts: &[Rect]) -> Vec<u8> {
        if parts.is_empty() {
            return screen.to_vec();
        }
        let mut rows = Vec::with_capacity(parts.iter().map(|r| r.w * r.h * 4).sum());
        for r in parts {
            for y in r.y..(r.y + r.h).min(SCREEN_H) {
                let (from, to) = ((y * SCREEN_W + r.x.min(SCREEN_W)) * 4, (y * SCREEN_W + (r.x + r.w).min(SCREEN_W)) * 4);
                rows.extend_from_slice(&screen[from..to]);
            }
        }
        rows
    }

    /// Its rows laid into `screen` where they came from, `parts` being what changed.
    fn unpack(&self, parts: &[Rect], screen: &mut [u8]) {
        if parts.is_empty() {
            screen.copy_from_slice(&self.rows);
            return;
        }
        let mut at = 0;
        for r in parts {
            for y in r.y..(r.y + r.h).min(SCREEN_H) {
                let (from, to) = ((y * SCREEN_W + r.x.min(SCREEN_W)) * 4, (y * SCREEN_W + (r.x + r.w).min(SCREEN_W)) * 4);
                screen[from..to].copy_from_slice(&self.rows[at..at + (to - from)]);
                at += to - from;
            }
        }
    }
}

fn lock(drawing: &Drawing) -> std::sync::MutexGuard<'_, Drawer> {
    drawing.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl Origin {
    /// One for the set called `name`, on a thread of its own: None if there's no thread to be had (its feed then shows nothing new).
    fn start(name: &str) -> Option<Origin> {
        let shared = Arc::new(Drawing { state: Mutex::new(Drawer::default()), wake: Condvar::new() });
        let theirs = shared.clone();
        match std::thread::Builder::new().name("feed origin".into()).spawn(move || draws(&theirs)) {
            Ok(_) => Some(Origin { shared }),
            Err(e) => {
                crate::log(format!("TV `{name}`: no thread to draw its feed's channel on: {e}"));
                None
            }
        }
    }

    /// The set's latest moment, the `said`th, at the sets' tick `k`.
    fn tell(&self, moment: &Moment, said: u64, k: u64) {
        let mut s = lock(&self.shared);
        if s.said != said || s.moment.is_none() {
            (s.moment, s.said) = (Some(moment.clone()), said);
        }
        s.tick = k;
        drop(s);
        self.shared.wake.notify_all();
    }

    /// What it's drawn for the sets' tick `k` and before (P&D's), or at all, oldest first, taken: there's room for more, then.
    fn take(&self, k: u64) -> Vec<Drawn> {
        let mut s = lock(&self.shared);
        let ready = s.drawn.iter().take_while(|d| d.tick.is_none_or(|t| t <= k as i64)).count();
        let out = s.drawn.drain(..ready).collect();
        drop(s);
        self.shared.wake.notify_all();
        out
    }

    /// Whether it's drawn something not yet taken in, or its channel moves between the set's moments.
    fn busy(&self) -> bool {
        let s = lock(&self.shared);
        !s.drawn.is_empty() || s.moving
    }
}

impl Drop for Origin {
    fn drop(&mut self) {
        lock(&self.shared).stop = true;
        self.shared.wake.notify_all();
    }
}

/// The channel's feeders as the origin's thread has them: one for whichever channel's on (each kept only while it is), what it
/// last drew (the set's count of moments, and P&D's 60th when it's drawn on the clock's ticks), and the clock's tick it last drew
/// on.
#[derive(Default)]
struct Feeders {
    thc: Option<crate::pimpcast::Feeder>,
    money: Option<crate::money::Feeder>,
    set: Option<crate::tv::feed::Feeder>,
    iss: Option<crate::iss::feed::Feeder>,
    ph1: Option<crate::ph1::Feeder>,
    shop: Option<crate::shop::Feeder>,
    said: Option<u64>,
    key: Option<i64>,
    tick: u64,
    /// When THC's forecast began on the wall clock (ms), as it's drawn on the clock's ticks (`snapped`).
    thc_from: Option<i64>,
    /// The next picture's to go whole: another channel's begun.
    whole: bool,
    /// Whether they're all in black and white.
    gray: crate::shop::gray::Gray,
    /// And whether there's film on the screen.
    film: crate::shop::film::Film,
}

impl Feeders {
    /// What's to be drawn next, from the set's latest moment (`moment`, its `said`th) at the sets' tick `k`, if anything is: P&D's,
    /// and THC's forecast, moved on to the next 60th they haven't drawn, from the clock's tick to `AHEAD` of it, while their set keeps
    /// up (P&D's said one of the last few ticks, THC's one of its forecast in the last quarter second); P&D's set held still (nobody
    /// here), held where it got to. Every other moment (THC's boot and crashes too) is the set's latest, once; and again on each tick
    /// while its channel moves between the set's moments. The moment, and its 60th if it's drawn on the clock's.
    fn next(&self, moment: &Moment, said: u64, k: u64) -> Option<(Moment, Option<i64>)> {
        let k = k as i64;
        if let Moment::Thc(m) = moment
            && mode() >= 1
            && let Some(from) = m.began()
            && (-50..=250).contains(&(tick_ms(k) - m.now()))
        {
            let from = followed(self.thc_from, from);
            let t = self.key.map_or(k, |last| (last + 1).max(k));
            return (t <= k + AHEAD).then(|| (Moment::Thc(m.from(from).at(tick_ms(t))), Some(t)));
        }
        // THC's set gone quiet in its forecast (its picture resting): held where it got to.
        if let Moment::Thc(m) = moment
            && mode() >= 1
            && m.began().is_some()
            && self.key.is_some()
        {
            return None;
        }
        if let Moment::Money(m) = moment
            && mode() >= 1
        {
            if (-1..=KEEPING_UP).contains(&(k - m.tick())) {
                let t = self.key.map_or(k, |last| (last + 1).max(k));
                return (t <= k + AHEAD).then(|| (Moment::Money(m.at(t)), Some(t)));
            }
            if self.key.is_some_and(|last| last > m.tick()) && self.money.is_some() {
                return None;
            }
        }
        let again = self.tick != k as u64 && self.moves_on(k as u64);
        (self.said != Some(said) || self.key.is_some() || again).then(|| (moment.clone(), None))
    }

    /// Whether the channel that's on moves between the set's moments, to be drawn again on each tick.
    fn moving(&self) -> bool {
        // PTV's bug, fading from colour to gray over a second, at 60 a second (iss/feed.rs lays only the bug again for that).
        self.gray.going() || self.film.going() || self.iss.as_ref().is_some_and(crate::iss::feed::Feeder::fading) || self.ph1.as_ref().is_some_and(crate::ph1::Feeder::moving) || self.shop.is_some()
    }

    /// And whether it's to be on the clock's tick `k`.
    fn moves_on(&self, k: u64) -> bool {
        if self.gray.going() || self.film.going() {
            return true;
        }
        match (&self.ph1, &self.shop) {
            (Some(f), _) => f.moves_on(k),
            (_, Some(f)) => f.moves_on(k),
            _ => self.moving(),
        }
    }

    /// `moment` drawn (P&D's or THC's forecast as its 60th `key`), its set's `said`th, on the sets' tick `k`: what changed, as a
    /// `Drawn`.
    fn draw(&mut self, moment: Moment, key: Option<i64>, said: u64, k: u64) -> Drawn {
        self.keep_only(&moment);
        let shop = matches!(moment, Moment::Shop(_));
        let at = moment.at();
        let drew = match &moment {
            Moment::Money(m) => m.tick(),
            Moment::Thc(m) => m.now(),
            _ => -1,
        };
        let thc_from = if let Moment::Thc(m) = &moment { m.began() } else { None };
        // Where THC's crawl is, for `Frames`: its pixel, a pixel each 60th of the forecast's time (pimpcast/feed.rs's crawl).
        let crawl = if let Moment::Thc(m) = &moment { m.began().map(|from| (m.now() - from) * 60 / 1000) } else { None };
        let (changed, pixels, about): (Option<Vec<Rect>>, &[u8], Option<String>) = match moment {
            Moment::Thc(m) => {
                let f = self.thc.get_or_insert_with(crate::pimpcast::Feeder::new);
                let changed = f.draw(m).map(<[Rect]>::to_vec);
                (changed, f.pixels(), Some(f.about(m.now())))
            }
            Moment::Money(m) => {
                let f = self.money.get_or_insert_with(|| crate::money::Feeder::new(SCREEN_W, SCREEN_H));
                let changed = f.draw(m).map(<[Rect]>::to_vec);
                (changed, f.pixels(), Some(crate::money::Feeder::about(m)))
            }
            Moment::Set(m) => {
                let f = self.set.get_or_insert_with(crate::tv::feed::Feeder::new);
                let changed = f.draw(m).map(<[Rect]>::to_vec);
                (changed, f.pixels(), Some(crate::tv::feed::about(m)))
            }
            Moment::Iss(m) => {
                let f = self.iss.get_or_insert_with(crate::iss::feed::Feeder::new);
                let changed = f.draw(&m).map(|r| vec![r]);
                (changed, f.pixels(), Some(crate::iss::feed::about(&m)))
            }
            Moment::Ph1(m) => {
                let f = self.ph1.get_or_insert_with(crate::ph1::Feeder::new);
                let changed = f.draw(&m).map(|r| vec![r]);
                (changed, f.pixels(), Some(super::about(&crate::ph1::about(&m))))
            }
            Moment::Shop(m) => {
                let f = self.shop.get_or_insert_with(crate::shop::Feeder::new);
                let changed = Some(f.draw());
                (changed, f.pixels(), Some(crate::shop::about(m)))
            }
            Moment::Tuning { from, .. } => {
                let f = self.set.get_or_insert_with(crate::tv::feed::Feeder::new);
                let changed = f.draw(crate::tv::feed::Moment::Snow(from)).map(<[Rect]>::to_vec);
                (changed, f.pixels(), None)
            }
            Moment::Console(_) => (None, &[], None),
        };
        // Another channel's first picture goes whole, whatever it says changed; and one that's losing its color, or getting it back.
        let changed = if (self.whole | self.gray.step() | self.film.step()) && !pixels.is_empty() { Some(Vec::new()) } else { changed };
        self.whole &= changed.is_none();
        let rows = changed.as_deref().map_or_else(Vec::new, |parts| Drawn::pack(&self.film.over(self.gray.over(pixels, SCREEN_W, shop)), parts));
        (self.said, self.key, self.tick) = (Some(said), key, k);
        if key.is_some() && thc_from.is_some() {
            self.thc_from = thc_from;
        }
        let ticker = self.money.as_ref().and_then(crate::money::Feeder::ticker_at).or(crawl);
        Drawn { tick: key, changed, rows, about, at, drew, ticker }
    }

    /// Only what `moment` draws with is kept: another channel's screen goes (and with THC's or P&D's, what's kept on this thread for
    /// them), so that coming back to one starts it afresh; and the next picture goes whole.
    fn keep_only(&mut self, moment: &Moment) {
        let (thc, money) = (matches!(moment, Moment::Thc(_)), matches!(moment, Moment::Money(_)));
        let set = matches!(moment, Moment::Set(_) | Moment::Tuning { .. });
        let (iss, ph1, shop) = (matches!(moment, Moment::Iss(_)), matches!(moment, Moment::Ph1(_)), matches!(moment, Moment::Shop(_)));
        let went = (!thc && self.thc.take().is_some()) | (!money && self.money.take().is_some());
        let others = (!set && self.set.take().is_some()) | (!iss && self.iss.take().is_some()) | (!ph1 && self.ph1.take().is_some()) | (!shop && self.shop.take().is_some());
        if went || others {
            (self.whole, self.key, self.thc_from) = (true, None, None);
        }
        if went {
            forget();
        }
    }
}

/// When the sets' tick `k` is, in ms since 1970: whole ms, rounded up, as pms_screen's `tick` has it.
fn tick_ms(k: i64) -> i64 {
    (k * 1000 + RATE as i64 - 1) / RATE as i64
}

/// THC's forecast's start (ms on the wall clock) moved by a few ms at most, so that the crawl on its feed, a pixel each 60th of the
/// forecast's time (pimpcast/feed.rs), steps once on each of the card's ticks: those are whole ms, rounded up, so each is up to 0.06
/// of a 60th after its own 60th, and from a start whose 60ths began just before the ticks' the crawl would step twice on one tick
/// and not at all on the next, now and then. From one whose 60ths begin half a 60th before, never.
fn snapped(from: i64) -> i64 {
    (from - 8..=from + 8).min_by_key(|s| ((-s * 60).rem_euclid(1000) - 500).abs()).unwrap_or(from)
}

/// Where THC's forecast is taken to have begun (`thc_from`, as it was last drawn on the clock's ticks), following where the set's
/// latest moment says it began (`from`). The set's forecast keeps its own time, its frames' times added up in whole ms, which runs
/// a little slower than the wall clock (measured, 1.8%): so it's followed a 60th at a time, its crawl holding still one picture
/// whenever the set's is a 60th behind (about once a second), rather than going back two pixels every two seconds; and taken
/// afresh where the set's has gone further off (another forecast, a set that's been away).
fn followed(was: Option<i64>, from: i64) -> i64 {
    match was {
        Some(a) if (from - a).abs() > 40 => snapped(from),
        Some(a) if from - a >= 12 => snapped(a + 17),
        Some(a) if a - from >= 12 => snapped(a - 17),
        Some(a) => a,
        None => snapped(from),
    }
}

/// The cycles the origins' threads have spent drawing, and the pictures they've drawn, all told, for `Timing` to say.
static DRAWING: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static PICTURES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The origin's thread: what the feeds' thread tells it, drawn as soon as there's room for it, till it's to stop.
fn draws(shared: &Drawing) {
    below_the_sets();
    let mut f = Feeders::default();
    loop {
        #[cfg(test)]
        bench::origin_turn();
        let next = {
            let mut s = lock(shared);
            loop {
                if s.stop {
                    break None;
                }
                s.moving = f.moving();
                if s.drawn.len() < DEPTH
                    && let Some(moment) = s.moment.clone()
                    && let Some((m, key)) = f.next(&moment, s.said, s.tick)
                {
                    break Some((m, key, s.said, s.tick));
                }
                s = shared.wake.wait(s).unwrap_or_else(std::sync::PoisonError::into_inner);
            }
        };
        let Some((moment, key, said, k)) = next else { break };
        let began = cycles();
        let d = f.draw(moment, key, said, k);
        DRAWING.fetch_add(cycles() - began, std::sync::atomic::Ordering::Relaxed);
        PICTURES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        #[cfg(test)]
        bench::ORIGIN.fetch_add(cycles() - began, std::sync::atomic::Ordering::Relaxed);
        let mut s = lock(shared);
        // Another channel's begun whole: what was drawn ahead of the one before is no use.
        if d.changed.as_ref().is_some_and(Vec::is_empty) {
            s.drawn.retain(|old| old.tick.is_none_or(|t| t <= k as i64));
        }
        s.drawn.push_back(d);
        drop(s);
        // The feeds' thread, resting till a set says something, has something to take in.
        WAKE.notify_all();
    }
    drop(f);
    forget();
}

/// Two lots of what's changed of a raster as one: none (`None`), some rows, or all of it (no rows).
fn merged(a: Option<Vec<Rect>>, b: Option<Vec<Rect>>) -> Option<Vec<Rect>> {
    match (a, b) {
        (Some(a), Some(b)) if a.is_empty() || b.is_empty() => Some(Vec::new()),
        (Some(mut a), Some(b)) => {
            a.extend(b);
            Some(a)
        }
        (a, b) => a.or(b),
    }
}

/// The raster that's up: the one that came in on the input that's in use, `input`.
fn raster<'a>(input: Input, signal: &'a Chain, component: Option<&'a Component>) -> Frame<'a> {
    match (input, component) {
        (Input::Component, Some(c)) => Frame::Pixels(c.raster()),
        _ => signal.frame(),
    }
}

/// How many of the sets' ticks behind the card's clock a set's moment may be and still be moved on to the tick (`on_the_tick`): a set
/// at 60, 30, 20 (where its pictures go through Explorer) or 10 frames a second (on battery), each a little late.
const KEEPING_UP: i64 = 8;

/// How long the thread waits for a set to say something when the clock has nothing to do, before looking again (a surface being
/// made, a card gone); and how long with no card up before it ends.
const LOOK: Duration = Duration::from_millis(50);
const LINGER: Duration = Duration::from_secs(2);

fn run() {
    below_the_sets();
    let mut jobs: HashMap<String, Job> = HashMap::new();
    let mut idle: Option<Instant> = None;
    let mut clock = Clock::new();
    let mut timing = Timing::new();
    let mut frames = Frames::new();
    loop {
        #[cfg(test)]
        bench::turn();
        // The clock's next tick, if there's anything for it to put up: a raster that changes by itself, or something a set's said
        // (a moment, a card gone). With neither, a rest until a set says something, and a look in now and then.
        let tick = if jobs.values().any(Job::moves) || heard(&jobs, LOOK) { Some(clock.wait()) } else { None };
        if let (Some(t), Some(_)) = (&mut timing, tick) {
            t.tick(clock.dropped);
        }
        let (woke, began) = (now_us() as i64 - clock.last.map_or(0, |k| at_us(k) as i64), cycles());
        let mut recorded = false;
        let (todo, gone) = {
            let mut guard = SHARED.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            let s = guard.get_or_insert_with(Shared::default);
            let gone: Vec<String> = jobs.keys().filter(|k| !s.slots.contains_key(*k)).cloned().collect();
            idle = if s.slots.is_empty() { Some(idle.unwrap_or_else(Instant::now)) } else { None };
            if s.slots.is_empty() && gone.is_empty() && jobs.is_empty() && idle.is_some_and(|at| at.elapsed() >= LINGER) {
                s.running = false;
                ANY.store(false, std::sync::atomic::Ordering::Relaxed);
                break;
            }
            let todo: Vec<Todo> = s.slots.iter().map(|(n, slot)| (n.clone(), slot.screen.clone(), slot.moment.clone(), slot.said)).collect();
            (todo, gone)
        };
        for name in gone {
            if let Some(mut job) = jobs.remove(&name) {
                job.preview.stop(&job.screen);
            }
        }
        if jobs.is_empty() {
            forget();
        }
        for (name, screen, moment, said) in todo {
            // A signal picked from the card's View menu: every feed's, from now (analog.rs).
            if let Some(which) = screen.take_signal() {
                super::analog::asked(which);
            }
            let job = jobs.entry(name.clone()).or_insert_with(|| Job::new(screen));
            job.preview.measuring = frames.is_some();
            // What the swap chain says of what's on the screen, asked at the tick's start as well as at its present: what was shown
            // between the two asks is seen too.
            let early = frames.as_ref().and(job.preview.straight.as_ref()).and_then(|s| s.shown().1);
            let Some(n) = tick else {
                // A look in, between ticks: a moment come since is the next tick's.
                job.see_to(&name);
                continue;
            };
            // The set's latest moment: a broadcast's told the origin's thread at each tick (which draws it, or P&D's on the clock's
            // own ticks, and moves its channel on between the set's moments), taken in when it's drawn; the console's taken in now,
            // unless the chain's down its ladder and won't take a screen in on this tick: then on the next that will, the latest by
            // then, and never one between.
            job.on_the_tick(&moment, clock.last);
            let broadcast = moment.input() == Input::Broadcast;
            let about = if broadcast || (job.seen != said && job.wants(&moment, n)) {
                job.seen = said;
                job.take(&name, moment, said, clock.last.unwrap_or(0))
            } else {
                None
            };
            let (drawn, at) = job.put_up(&name, n, clock.last, clock.last.map(due_us));
            if let (Some(t), Some(at)) = (&mut timing, at) {
                t.moment(at);
            }
            // What the card says stays as it was while there's nothing new to say (between channels); and its bit rate, a second at
            // a time.
            let fresh = about.or(drawn);
            let read = job.reading();
            if let Some(clip) = &fresh {
                job.clip.clone_from(clip);
            }
            if fresh.is_some() || read {
                let words = job.words();
                shared(|s| {
                    if let Some(slot) = s.slots.get_mut(&name)
                        && slot.about != words
                    {
                        slot.about = words;
                    }
                });
            }
            if let Some(f) = frames.as_mut().filter(|_| !recorded) {
                recorded = true;
                f.line(n, clock.last.unwrap_or(0), woke, job.took, job.drew, job.ticker, cycles() - began, job.preview.measured.take(), early);
            }
        }
    }
    for (_, mut job) in jobs {
        job.preview.stop(&job.screen);
    }
    forget();
}

/// Whether a set's said anything the thread hasn't had (a moment it hasn't drawn, a card up or gone): waiting up to `wait` for it
/// if not.
fn heard(jobs: &HashMap<String, Job>, wait: Duration) -> bool {
    let news = |s: &Shared| s.slots.iter().any(|(n, slot)| jobs.get(n).is_none_or(|j| j.seen != slot.said)) || jobs.keys().any(|k| !s.slots.contains_key(k)) || jobs.values().any(|j| j.origin.as_ref().is_some_and(Origin::busy));
    let mut guard = SHARED.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if news(guard.get_or_insert_with(Shared::default)) {
        return true;
    }
    guard = WAKE.wait_timeout(guard, wait).unwrap_or_else(std::sync::PoisonError::into_inner).0;
    news(guard.get_or_insert_with(Shared::default))
}

/// How many pictures the card's clock puts up a second; how long a tick is; and how long after each of the sets' own ticks at
/// that rate (pms_screen's `tick`) it ticks, in µs: half a tick, by when a set moving at 60 has said its moment.
pub(crate) const RATE: u64 = 60;
const PERIOD_US: u64 = 1_000_000 / RATE;
const LEAD_US: u64 = PERIOD_US / 2;

/// The card's clock: a tick each 60th of a second, on the sets' clock (the wall clock every process reads, at the same ticks as a
/// set at 60 draws on), and its own count of them, from its first (`wait`), which is what the signal's fields go by. It waits on a
/// timer of its own to the hundred microseconds, never spinning; a tick it's late for is dropped, the newest whose time has come
/// being the one it does, and its count goes on by those dropped as well, as a signal's fields went on whether or not anyone
/// caught them.
struct Clock {
    timer: Option<Timer>,
    last: Option<u64>,
    count: u64,
    /// How many ticks it's dropped, all told.
    dropped: u64,
}

impl Clock {
    fn new() -> Clock {
        Clock { timer: Timer::new(), last: None, count: 0, dropped: 0 }
    }

    /// Waits for the next tick: its count.
    fn wait(&mut self) -> u64 {
        loop {
            match due(now_us(), self.last) {
                Ok(tick) => {
                    self.dropped += self.last.map_or(0, |last| tick.saturating_sub(last + 1));
                    self.count = counted(self.count, self.last, tick);
                    self.last = Some(tick);
                    return self.count;
                }
                Err(us) => match &self.timer {
                    Some(timer) => timer.sleep(us),
                    None => std::thread::sleep(Duration::from_micros(us)),
                },
            }
        }
    }
}

/// The wall clock, in µs since 1970: what the sets' ticks are on.
fn now_us() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_micros() as u64)
}

/// When the sets' tick `k` is (whole ms, rounded up, as pms_screen's `tick` has it), plus the card's lead, in µs since 1970.
fn at_us(k: u64) -> u64 {
    (k * 1000).div_ceil(RATE) * 1000 + LEAD_US
}

/// The card's tick for the sets' tick `k` to the µs, not rounded to the ms: what its pictures are paced by (pace.rs), every one a
/// 60th of a second after the one before.
fn due_us(k: u64) -> u64 {
    k * 1_000_000 / RATE + LEAD_US
}

/// What's done to keep the feed smooth: with `PMS_FEED_AB` set to a number of seconds, for comparing them under the same load,
/// each in turn for that long: nothing but the origin's own thread (0), P&D drawn on the clock's own ticks (1), and that and the
/// pictures put up at the compositor's moments (2), and each held as many refreshes as the next (3). Without it, all of it, always.
fn mode() -> u8 {
    static EVERY: std::sync::LazyLock<Option<u64>> = std::sync::LazyLock::new(|| std::env::var("PMS_FEED_AB").ok()?.parse().ok().filter(|s| *s > 0));
    match *EVERY {
        Some(every) => (now_us() / 1_000_000 / every % 4) as u8,
        None => 3,
    }
}

/// What the clock's to do at `now_us`, its last tick having been the sets' `last`: tick (Ok), the newest tick whose time has come,
/// any since the last dropped; or wait so many µs for the next (Err). A wall clock put back by more than a second is a new start.
fn due(now_us: u64, last: Option<u64>) -> Result<u64, u64> {
    let k = now_us.saturating_sub(LEAD_US) / 1000 * RATE / 1000;
    match last {
        Some(last) if k <= last && last <= k + RATE => Err(at_us(last + 1).saturating_sub(now_us).clamp(1, 2 * PERIOD_US)),
        _ => Ok(k),
    }
}

/// The clock's count at the sets' tick `tick`, it having been `count` at its last, `last`: on by as many ticks as have gone, and
/// by one at a new start.
fn counted(count: u64, last: Option<u64>, tick: u64) -> u64 {
    match last {
        Some(last) if tick > last => count + (tick - last),
        Some(_) => count + 1,
        None => 0,
    }
}

/// A waitable timer of the thread's own, to the hundred microseconds (a wait's own timeout goes by the system's tick, 15.6 ms
/// unless something's asked for finer).
struct Timer(windows::Win32::Foundation::HANDLE);

impl Timer {
    fn new() -> Option<Timer> {
        use windows::Win32::System::Threading::{CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, CreateWaitableTimerExW, TIMER_ALL_ACCESS};
        // SAFETY: a timer of no name, with no security of its own; closed when this goes.
        match unsafe { CreateWaitableTimerExW(None, windows_core::PCWSTR::null(), CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS.0) } {
            Ok(h) => Some(Timer(h)),
            Err(e) => {
                crate::log(format!("TV: the feeds' clock has no timer of its own, and sleeps ({e})"));
                None
            }
        }
    }

    /// Waits `us` µs.
    fn sleep(&self, us: u64) {
        use windows::Win32::System::Threading::{INFINITE, SetWaitableTimer, WaitForSingleObject};
        // In hundreds of nanoseconds, and less than none: from now, rather than a time of day.
        let due = -((us.min(1 << 40) * 10) as i64);
        // SAFETY: our own timer, waited on only while it's set.
        if unsafe { SetWaitableTimer(self.0, &due, 0, None, None, false) }.is_ok() {
            let _ = unsafe { WaitForSingleObject(self.0, INFINITE) };
        } else {
            std::thread::sleep(Duration::from_micros(us));
        }
    }
}

impl Drop for Timer {
    fn drop(&mut self) {
        // SAFETY: our own handle, closed once.
        let _ = unsafe { windows::Win32::Foundation::CloseHandle(self.0) };
    }
}

/// With `PMS_FEED_TIMING` set (as composite/gpu.rs's own timing is): how the card's clock keeps time, said in the log every 10 s,
/// for looking at on a daemon that's running: its ticks and those it dropped, the thread's own cycles a second and the origins'
/// drawing, and how long after their own time the moments that say it (P&D's 60ths, THC's) were taken in.
struct Timing {
    since: Instant,
    cycles: u64,
    drawing: u64,
    pictures: u64,
    ticks: u64,
    dropped: u64,
    lags: u64,
    lag: u64,
    worst: u64,
}

impl Timing {
    fn new() -> Option<Timing> {
        std::env::var_os("PMS_FEED_TIMING")?;
        Some(Timing { since: Instant::now(), cycles: cycles(), drawing: DRAWING.load(std::sync::atomic::Ordering::Relaxed), pictures: PICTURES.load(std::sync::atomic::Ordering::Relaxed), ticks: 0, dropped: 0, lags: 0, lag: 0, worst: 0 })
    }

    /// A tick, the clock having dropped `dropped` all told.
    fn tick(&mut self, dropped: u64) {
        self.ticks += 1;
        if self.since.elapsed() >= Duration::from_secs(10) {
            let (s, spent) = (self.since.elapsed().as_secs_f64(), cycles() - self.cycles);
            let lags = if self.lags == 0 { String::new() } else { format!("; moments drawn {:.1} ms after their own time, {} at most", self.lag as f64 / self.lags as f64, self.worst) };
            let (drawing, pictures) = (DRAWING.load(std::sync::atomic::Ordering::Relaxed), PICTURES.load(std::sync::atomic::Ordering::Relaxed));
            crate::log(format!("TV: the feeds' clock: {} ticks in {s:.0} s, {} dropped, {:.1} M cycles a second of its thread and {:.1} M drawing {} pictures of the channel{lags}", self.ticks, dropped - self.dropped, spent as f64 / 1e6 / s, (drawing - self.drawing) as f64 / 1e6 / s, pictures - self.pictures));
            (self.since, self.cycles, self.drawing, self.pictures, self.ticks, self.dropped, self.lags, self.lag, self.worst) = (Instant::now(), cycles(), drawing, pictures, 0, dropped, 0, 0, 0);
        }
    }

    /// A moment of `at` (ms since 1970) drawn now.
    fn moment(&mut self, at: u64) {
        let lag = pms_screen::now_ms().saturating_sub(at);
        (self.lags, self.lag, self.worst) = (self.lags + 1, self.lag + lag, self.worst.max(lag));
    }
}

/// With `PMS_FEED_FRAMES` naming a file: a line in it for each of the card's ticks, for measuring how evenly a feed moves and how
/// it's shown, which the timing's sums can't say: the tick (the clock's count, the sets' tick, how late it woke), the channel's
/// moment drawn on it (P&D's 60th, THC's ms) and where P&D's ticker was, the thread's cycles, and round its present the
/// performance counter and what the swap chain and the compositor said of what reached the screen. Ten minutes of it at most.
struct Frames {
    out: std::io::BufWriter<std::fs::File>,
    lines: u32,
}

impl Frames {
    fn new() -> Option<Frames> {
        use std::io::Write;
        let path = std::env::var_os("PMS_FEED_FRAMES")?;
        let mut out = std::io::BufWriter::new(std::fs::File::create(&path).map_err(|e| crate::log(format!("TV: no file for the feed's frames: {e}"))).ok()?);
        let _ = writeln!(out, "n\tk\twoke_us\tfresh\tmoment\tticker\tcycles\tbefore\tafter\tpresents\tshown_present\tshown_refresh\tsync_refresh\tsync_qpc\tcreated\tcompleted\tstart\ttarget\tperiod\tqpf\tmode\tdue\tslot\tearly_present\tearly_refresh\tidle\tall");
        Some(Frames { out, lines: 0 })
    }

    /// Tick `n` (the sets' `k`, woken `woke` µs after its time): `fresh` if it drew a moment, the latest it drew (`moment`), the
    /// ticker's place, the cycles it spent, and what was measured round its present, if it presented.
    #[allow(clippy::too_many_arguments)]
    fn line(&mut self, n: u64, k: u64, woke: i64, fresh: bool, moment: i64, ticker: Option<i64>, cycles: u64, m: Option<Measured>, early: Option<pms_draw::straight::Shown>) {
        use std::io::Write;
        if self.lines >= 36_000 {
            return;
        }
        self.lines += 1;
        let o = |v: Option<String>| v.unwrap_or_else(|| "-".into());
        let m = m.unwrap_or_default();
        // The whole PC's processors' time so far, idle and all of it (100 ns): how busy it was, for telling a quiet stretch.
        let (mut idle, mut kernel, mut user) = (Default::default(), Default::default(), Default::default());
        // SAFETY: three plain times, written.
        let _ = unsafe { windows::Win32::System::Threading::GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) };
        let time = |t: windows::Win32::Foundation::FILETIME| (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime);
        let (idle, all) = (time(idle), time(kernel) + time(user));
        let shown = m.shown.map(|(p, r, s, q)| format!("{p}\t{r}\t{s}\t{q}")).unwrap_or_else(|| "-\t-\t-\t-".into());
        let comp = m.compositor.map(|(c, d, a, t, p)| format!("{c}\t{d}\t{a}\t{t}\t{p}")).unwrap_or_else(|| "-\t-\t-\t-\t-".into());
        let _ = writeln!(self.out, "{n}\t{k}\t{woke}\t{}\t{moment}\t{}\t{cycles}\t{}\t{}\t{}\t{shown}\t{comp}\t{}\t{}\t{}\t{}\t{}\t{}\t{idle}\t{all}", u8::from(fresh), o(ticker.map(|t| t.to_string())), m.before, m.after, o(m.presents.map(|p| p.to_string())), qpf(), mode(), m.due, m.slot, o(early.map(|e| e.0.to_string())), o(early.map(|e| e.1.to_string())));
        if self.lines.is_multiple_of(60) {
            let _ = self.out.flush();
        }
    }
}

/// The performance counter, and how many it counts a second.
pub(super) fn qpc() -> i64 {
    let mut c = 0i64;
    // SAFETY: a plain read of the counter.
    let _ = unsafe { windows::Win32::System::Performance::QueryPerformanceCounter(&mut c) };
    c
}

pub(super) fn qpf() -> i64 {
    let mut f = 0i64;
    // SAFETY: a plain read of the counter's rate.
    let _ = unsafe { windows::Win32::System::Performance::QueryPerformanceFrequency(&mut f) };
    f
}

/// What the compositor says of its frames: the latest it's begun and the latest it's done, and of that one when it began, the
/// display's refresh it was for, and how long a frame is (in the performance counter's counts).
fn compositor() -> Option<(u64, u64, u64, u64, u64)> {
    use windows::Win32::Graphics::DirectComposition::{COMPOSITION_FRAME_ID_COMPLETED, COMPOSITION_FRAME_ID_CREATED, COMPOSITION_FRAME_STATS, DCompositionGetFrameId, DCompositionGetStatistics};
    // SAFETY: plain questions, of the compositor of this session.
    let created = unsafe { DCompositionGetFrameId(COMPOSITION_FRAME_ID_CREATED) }.ok()?;
    let done = unsafe { DCompositionGetFrameId(COMPOSITION_FRAME_ID_COMPLETED) }.ok()?;
    let mut s = COMPOSITION_FRAME_STATS::default();
    unsafe { DCompositionGetStatistics(done, &mut s, 0, None, None) }.ok()?;
    Some((created, done, s.startTime, s.targetTime, s.framePeriod))
}

/// The processor's time-stamp counter, which the cycles a thread's had are counted in (as Windows counts them): a core's whole,
/// for a share of one. None where there isn't one.
fn counter() -> Option<u64> {
    #[cfg(target_arch = "x86_64")]
    {
        // SAFETY: every x86-64 processor has the instruction.
        Some(unsafe { core::arch::x86_64::_rdtsc() })
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        None
    }
}

/// This thread's own cycles so far.
fn cycles() -> u64 {
    use windows::Win32::System::{Threading::GetCurrentThread, WindowsProgramming::QueryThreadCycleTime};
    let mut c = 0u64;
    // SAFETY: the pseudo-handle of this thread.
    let _ = unsafe { QueryThreadCycleTime(GetCurrentThread(), &mut c) };
    c
}

/// What the feeds keep on this thread, let go: the letters laid down, P&D's sprites.
fn forget() {
    super::sans::forget();
    crate::money::forget();
}

/// This thread above the sets' for a while: to be woken on time to put up a picture (pace.rs), which takes it next to nothing. Back
/// below them when this goes.
struct Above(i32);

impl Above {
    fn the_sets() -> Above {
        use windows::Win32::System::Threading::{GetCurrentThread, GetThreadPriority, SetThreadPriority, THREAD_PRIORITY_HIGHEST};
        // SAFETY: the pseudo-handle of this thread, which needs no closing.
        let was = unsafe { GetThreadPriority(GetCurrentThread()) };
        let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST) };
        Above(was)
    }
}

impl Drop for Above {
    fn drop(&mut self) {
        use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY};
        // SAFETY: as above: back to what it was.
        let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY(self.0)) };
    }
}

/// For measuring what it costs (pace.rs's tests).
#[cfg(test)]
pub(super) fn above_the_sets() -> impl Drop {
    Above::the_sets()
}

/// This thread, below the sets': a set never waits on its feed.
pub(crate) fn below_the_sets() {
    use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL};
    // In a test it stays at the usual priority: what's tested is what it draws and when it ends, and a whole test run keeping every
    // core busy would starve a thread below it for seconds at a time.
    if cfg!(test) {
        return;
    }
    // SAFETY: the pseudo-handle of this thread, which needs no closing.
    if let Err(e) = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL) } {
        crate::log(format!("TV: the feeds' thread stays at the sets' priority ({e})"));
    }
}

/// Where a channel's feed goes, while the set's remote is up on it: straight to the Media Pimper's card on a surface of its own
/// (pms-draw's straight.rs), offered to the TAP as the screen's bigger picture (pms-screen's `offer_preview`, as Twatch TV's player offers its
/// own). Made when the feed starts and let go when it stops: a feed's two buffers on the GPU are 1.4 MB each, for nothing when
/// nobody's looking. With no surface to be had there's no picture in the card, and it says it's connecting; another's tried in a
/// minute.
#[derive(Default)]
pub(crate) struct Preview {
    straight: Option<pms_draw::straight::Straight>,
    making: Option<std::sync::mpsc::Receiver<Result<pms_draw::straight::Straight, String>>>,
    offer: u64,
    retry_at: Option<Instant>,
    /// With `PMS_FEED_FRAMES` (`Frames`): what's measured round its latest present.
    measuring: bool,
    measured: Option<Measured>,
    /// When its pictures go up (pace.rs), and the timer it waits on for that.
    pace: super::pace::Pace,
    timer: Option<Timer>,
}

/// When a picture's to go up (pace.rs): its tick's time and the compositor's moment for it (the performance counter's), and how
/// many refreshes it's to be held.
#[derive(Clone, Copy)]
struct Paced {
    due: i64,
    slot: i64,
    held: u32,
}

/// What's measured round a present, for `Frames`: the performance counter before and after it, and what the swap chain and the
/// compositor said just before it.
#[derive(Clone, Copy, Default)]
struct Measured {
    due: i64,
    slot: i64,
    before: i64,
    after: i64,
    presents: Option<u32>,
    shown: Option<pms_draw::straight::Shown>,
    compositor: Option<(u64, u64, u64, u64, u64)>,
}

impl Preview {
    /// Puts up the raster, `px`, of which only `parts` changed since the last; or, with nothing changed (None), sees only to its
    /// surface. Each turn while the card's open: a surface is made on a thread of its own, and the feed may hold still for a while
    /// (a phase that doesn't move), so one that's come since its last change is offered, and given the picture that's up, at once,
    /// not at the feed's next change, with the card saying it's connecting until then.
    fn show(&mut self, name: &str, screen: &Screen, px: Frame, parts: Option<&[Rect]>, paced: Option<Paced>) {
        let (w, h) = (FEED_W as u32, FEED_H as u32);
        let mut fresh = false;
        if self.straight.is_none() {
            match &self.making {
                Some(making) => match making.try_recv() {
                    Ok(Ok(s)) => {
                        self.offer = screen.offer_preview(std::process::id(), s.handle());
                        (self.straight, self.making, fresh) = (Some(s), None, true);
                        crate::log(format!("TV `{name}`: its feed goes to its card straight from the GPU"));
                    }
                    Ok(Err(e)) => return self.give_up(name, screen, &e),
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => return self.give_up(name, screen, "its thread went"),
                    Err(std::sync::mpsc::TryRecvError::Empty) => {}
                },
                None if self.retry_at.is_none_or(|at| Instant::now() >= at) => {
                    self.retry_at = None;
                    self.making = Some(pms_draw::straight::Straight::make(w, h));
                }
                None => {}
            }
        }
        // A surface that's just come goes up whole, as its first frames do anyway.
        let parts = if fresh { Some(&[][..]) } else { parts };
        if let (Some(s), Some(parts)) = (&mut self.straight, parts) {
            let mut m = Measured::default();
            if self.measuring {
                (m.presents, m.shown) = s.shown();
                m.compositor = compositor();
            }
            // At the compositor's moment for it, held as long as the one before (pace.rs); with the thread above the sets' for the
            // wait and the present, so that it's woken on time, and back below them after.
            let _above = paced.map(|_| Above::the_sets());
            if let Some(p) = paced {
                if self.timer.is_none() {
                    self.timer = Timer::new();
                }
                let timer = self.timer.as_ref();
                super::pace::until(p.slot, |us| match timer {
                    Some(t) => t.sleep(us),
                    None => std::thread::sleep(Duration::from_micros(us)),
                });
                (m.due, m.slot) = (p.due, p.slot);
            }
            m.before = qpc();
            let presented = s.present_held(w, h, px, parts, paced.map_or(0, |p| p.held));
            if self.measuring {
                m.after = qpc();
                self.measured = Some(m);
            }
            match presented {
                Ok(()) => {
                    #[cfg(test)]
                    bench::PRESENTED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                }
                Err(e) => self.give_up(name, screen, &e),
            }
        }
    }

    /// When the picture of the tick whose time is `due` (µs since 1970) is to go up (pace.rs): None where the compositor doesn't say
    /// where its frames are, and it goes up as soon as it's ready.
    fn slot(&mut self, due: u64) -> Option<Paced> {
        let grid = super::pace::Grid::now()?;
        let (wall, now, per_second) = (now_us() as i128, qpc(), qpf());
        let due = now - ((wall - due as i128) * i128::from(per_second) / 1_000_000) as i64;
        let (tick, least) = (per_second / RATE as i64, super::pace::LEAST_US as i64 * per_second / 1_000_000);
        Some(Paced { due, slot: self.pace.slot(grid, due, least, tick), held: if mode() >= 3 { grid.held(tick) } else { 0 } })
    }

    /// Waits till the performance counter's `at`, if it hasn't come, on its timer.
    fn wait_till(&mut self, at: i64) {
        if self.timer.is_none() {
            self.timer = Timer::new();
        }
        let timer = self.timer.as_ref();
        super::pace::until(at, |us| match timer {
            Some(t) => t.sleep(us),
            None => std::thread::sleep(Duration::from_micros(us)),
        });
    }

    /// Whether it has a surface to put pictures on.
    fn is_up(&self) -> bool {
        self.straight.is_some()
    }

    fn give_up(&mut self, name: &str, screen: &Screen, why: &str) {
        crate::log(format!("TV `{name}`: its feed can't go to its card ({why}); trying again in a minute"));
        self.stop(screen);
        self.retry_at = Some(Instant::now() + Duration::from_secs(60));
    }

    /// No feed: its surface is withdrawn, and goes.
    fn stop(&mut self, screen: &Screen) {
        if self.offer != 0 {
            screen.offer_preview(0, 0);
        }
        (self.straight, self.making, self.offer) = (None, None, 0);
    }
}

/// What the feeds' thread costs, measured as the daemon has it: its own cycles (`QueryThreadCycleTime`) and the pictures it's put
/// up, with a set publishing as one does, on the sets' device or the processor.
#[cfg(test)]
mod bench {
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

    use super::*;
    use crate::config::PIMPER_SIGNALS;

    /// The thread's cycles as of its latest turn, and how many pictures it's presented; and the origins' threads' cycles drawing,
    /// all told.
    pub(super) static SPENT: AtomicU64 = AtomicU64::new(0);
    pub(super) static PRESENTED: AtomicU64 = AtomicU64::new(0);
    pub(super) static ORIGIN: AtomicU64 = AtomicU64::new(0);
    /// Whether the thread draws on the sets' device, as the daemon's does (a test's renderers have only the device they're given).
    static ON_GPU: AtomicBool = AtomicBool::new(false);

    /// Each turn of the thread: its cycles said, and the device it's to draw on given it.
    pub(super) fn turn() {
        SPENT.store(cycles(), Relaxed);
        pms_draw::gpu::give(if ON_GPU.load(Relaxed) { pms_draw::straight::held() } else { None });
    }

    /// Each turn of an origin's thread: the device it's to draw on given it.
    pub(super) fn origin_turn() {
        pms_draw::gpu::give(if ON_GPU.load(Relaxed) { pms_draw::straight::held() } else { None });
    }

    /// A set with its card up, publishing `moment(i)` every `every` (on the sets' clock's ticks), for `warm` and then `measure`:
    /// what the feeds' thread spent over the second part, in M cycles a second, and the pictures it put up a second.
    /// And the screens taken into its chain a second, and the step of the ladder it ended on.
    fn run_for(name: &str, screen: &Arc<Screen>, every: u32, moment: &dyn Fn(u64) -> Moment, warm: Duration, measure: Duration) -> (f64, f64, f64, usize) {
        use super::super::analog::{STEP, TAKEN};
        let began = Instant::now();
        let mut marks = None;
        let mut i = 0;
        loop {
            let now = pms_screen::now_ms();
            publish(name, screen, moment(i), now);
            i += 1;
            if marks.is_none() && began.elapsed() >= warm {
                marks = Some((SPENT.load(Relaxed) + ORIGIN.load(Relaxed), PRESENTED.load(Relaxed), TAKEN.load(Relaxed), Instant::now()));
            }
            if began.elapsed() >= warm + measure {
                break;
            }
            let next = pms_screen::tick(now, every, 0);
            std::thread::sleep(Duration::from_millis(next.saturating_sub(pms_screen::now_ms())));
        }
        let (spent, presented, taken, at) = marks.unwrap();
        let secs = at.elapsed().as_secs_f64();
        let out = ((SPENT.load(Relaxed) + ORIGIN.load(Relaxed) - spent) as f64 / 1e6 / secs, (PRESENTED.load(Relaxed) - presented) as f64 / secs, (TAKEN.load(Relaxed) - taken) as f64 / secs, STEP.load(Relaxed));
        withdraw(name);
        out
    }

    /// The card up on a still channel (the test card, its set publishing every 250 ms, as one at rest does), one moving in part (the
    /// crab, 60 a second) and one moving whole (static, 60 a second), through each signal, on the sets' device and on the processor.
    #[test]
    #[ignore = "measures"]
    fn what_the_card_costs_the_feeds_thread_a_second() {
        use crate::tv::feed::Moment as Own;
        let screen = Arc::new(Screen::create(&format!("test-bench-{}", std::process::id())).unwrap());
        /// A kind of picture: what it's called, how many moments its set says a second, and its moments.
        type Kind = (&'static str, u32, fn(u64) -> Moment);
        let kinds: [Kind; 3] = [
            ("still", 4, |_| Moment::Set(Own::Bars)),
            ("crab", 60, |i| Moment::Set(Own::Crab { x: (i as f32 * 0.004) % 1.0, y: (i as f32 * 0.003) % 1.0, color: [255, 64, 129] })),
            ("static", 60, |i| Moment::Set(Own::Snow(i as u32 * 7919 + 1))),
        ];
        let measure = Duration::from_secs(std::env::var("PMS_BENCH_SECS").ok().and_then(|s| s.parse().ok()).unwrap_or(5));
        // With `PMS_BENCH_PROCESSOR` set, the processor's alone.
        let paths: &[bool] = if std::env::var_os("PMS_BENCH_PROCESSOR").is_some() { &[false] } else { &[true, false] };
        // The shaders compiled and the device made first, unmeasured.
        ON_GPU.store(true, Relaxed);
        super::super::analog::asked(PIMPER_SIGNALS.iter().position(|s| *s == "comb").unwrap() as u32);
        run_for("test-bench-warm", &screen, 60, &kinds[1].2, Duration::from_secs(if paths[0] { 8 } else { 2 }), Duration::from_millis(100));
        for &gpu in paths {
            ON_GPU.store(gpu, Relaxed);
            for (s, signal) in PIMPER_SIGNALS.iter().enumerate() {
                super::super::analog::asked(s as u32);
                for (kind, every, moment) in &kinds {
                    let name = format!("test-bench-{gpu}-{signal}-{kind}");
                    // On the processor, long enough first for its ladder to settle.
                    let warm = Duration::from_millis(if gpu { 1500 } else { 9000 });
                    let (mc, fps, taken, step) = run_for(&name, &screen, *every, moment, warm, measure);
                    println!("{:9} {signal:10} {kind:7} {mc:8.1} M cycles/s {fps:6.1} pictures/s {:7.2} M cycles a picture {taken:5.1} screens/s step {step}", if gpu { "gpu" } else { "processor" }, mc / fps.max(0.1));
                }
            }
        }
        let _ = super::super::analog::take_asked();
    }

    /// P&D's card in real time, as the daemon has it, through a shot of each kind (`PMS_FEED_SHOT` for some of them): how many of its
    /// 60ths a second are drawn and taken in, of the 60 it's to move at where the graphics card draws its studio.
    #[test]
    #[ignore = "measures"]
    fn p_and_d_s_card_in_real_time() {
        let screen = Arc::new(Screen::create(&format!("test-bench-money-{}", std::process::id())).unwrap());
        let pick = std::env::var("PMS_FEED_SHOT").unwrap_or_default();
        ON_GPU.store(true, Relaxed);
        for (i, (shot, ms)) in crate::money::shots::each().into_iter().filter(|(n, _)| n.contains(pick.as_str())).enumerate() {
            // The first with the shaders compiled before it.
            let warm = if i == 0 { 8000 } else { 2000 };
            crate::money::shots::put_on(ms, warm);
            let (mc, fps, taken, _) = run_for(&format!("test-bench-money-{i}"), &screen, 60, &|_| Moment::Money(crate::money::shots::now()), Duration::from_millis(warm as u64), Duration::from_secs(3));
            println!("{shot:30} {taken:5.1} drawn a second, {fps:5.1} put up, {mc:7.1} M cycles/s");
        }
    }

    /// H$N's card in real time, its set saying what's up every 50 ms: how many a second of the 60 it's to move at are put up.
    #[test]
    #[ignore = "measures"]
    fn the_shopping_channels_card_in_real_time() {
        let screen = Arc::new(Screen::create(&format!("test-bench-shop-{}", std::process::id())).unwrap());
        ON_GPU.store(true, Relaxed);
        let set = crate::shop::Shop::default();
        for i in 0..6 {
            let (mc, fps, _, _) = run_for("test-bench-shop", &screen, 20, &|_| Moment::Shop(set.moment(pms_screen::now_ms() as i64)), Duration::from_secs(if i == 0 { 8 } else { 0 }), Duration::from_secs(5));
            println!("{fps:5.1} put up a second, {mc:7.1} M cycles/s");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// PTV's bug fading back to gray (iss/badge.rs, a second): the origin's feeders draw the card again on each of the clock's ticks
    /// while it fades, the set saying nothing new, only the bug's box each time; and stop when it's gray.
    #[test]
    fn ptvs_bug_fading_is_drawn_again_on_each_tick_and_only_its_box() {
        use crate::iss::look::{Bug, Move, Scene};
        crate::iss::badge::tests_clock(Some(0.0));
        let scene = |bug| Moment::Iss(crate::iss::feed::Moment::Main(Box::new(Scene { level: 57.0, words: "57%".into(), bug, ..Scene::default() }), 0));
        let (shine, rest) = (scene(Bug { mv: Some((Move::Shine, 3)), ..Bug::default() }), scene(Bug::default()));
        let mut f = Feeders::default();
        // A move, its color coming in; then at rest, its color going.
        let (m, key) = f.next(&shine, 1, 1).expect("a moment");
        f.draw(m, key, 1, 1);
        crate::iss::badge::tests_clock(Some(300.0));
        let (m, key) = f.next(&rest, 2, 2).expect("another");
        f.draw(m, key, 2, 2);
        let mut ticks = 0;
        for k in 3..200u64 {
            crate::iss::badge::tests_clock(Some(300.0 + (k - 2) as f64 * 1000.0 / 60.0));
            let Some((m, key)) = f.next(&rest, 2, k) else { break };
            let changed = f.draw(m, key, 2, k).changed.expect("the bug's box");
            assert!(changed.len() == 1 && changed[0].w < 120 && changed[0].h < 120, "{changed:?}");
            ticks += 1;
        }
        // A second's worth at 60 a second, give or take a tick: every one of them.
        assert!((58..=62).contains(&ticks), "{ticks}");
        assert!(!f.moving() && f.next(&rest, 2, 300).is_none());
        crate::iss::badge::tests_clock(None);
    }

    /// The card's clock: its ticks half a tick after the sets' own at 60 (pms_screen's `tick`); the newest whose time has come done,
    /// any before it dropped, and its count going on by them; otherwise a wait for the next, to the µs, and never more than a tick
    /// or two at a time.
    #[test]
    fn the_cards_clock_ticks_sixty_a_second_on_the_sets_ticks_and_drops_what_its_late_for() {
        let k = 105_890_000_007u64;
        for k in [k, k + 1, k + 2] {
            let set = (k * 1000).div_ceil(RATE);
            assert_eq!(at_us(k), set * 1000 + LEAD_US);
            assert_eq!(pms_screen::tick(set - 1, RATE as u32, 0), set, "the sets' tick {k}");
        }
        let at = at_us(k);
        // Its first: the newest whose time has come.
        assert_eq!((due(at, None), due(at + 5_000, None), due(at - 1, None)), (Ok(k), Ok(k), Ok(k - 1)));
        // Done: a wait for the next.
        assert_eq!(due(at + 5_000, Some(k)), Err(at_us(k + 1) - at - 5_000));
        assert!(matches!(due(at, Some(k)), Err(us) if (16_000..=17_000).contains(&us)));
        // On time, and a little late: the next. Late by more than a tick: the newest, those between dropped.
        assert_eq!((due(at_us(k + 1), Some(k)), due(at_us(k + 1) + 9_000, Some(k))), (Ok(k + 1), Ok(k + 1)));
        assert_eq!(due(at_us(k + 4) + 100, Some(k)), Ok(k + 4));
        assert_eq!((counted(0, None, k), counted(3, Some(k), k + 1), counted(7, Some(k), k + 4)), (0, 4, 11));
        // The wall clock put back: a little, a wait, a couple of ticks at most at a time; more than a second, a new start.
        assert!(matches!(due(at - 100_000, Some(k)), Err(us) if us <= 2 * PERIOD_US));
        assert_eq!(due(at - 3_000_000, Some(k)), Ok(k - 180));
        assert_eq!(counted(11, Some(k), k - 180), 12);

        // A second of it, each tick's work taking `work` µs: how many ticks are done, and what its count's come to.
        let second = |work: u64| -> (u64, u64) {
            let (mut now, mut last, mut count, mut done) = (at, None, 0, 0);
            while now < at + 1_000_000 {
                match due(now, last) {
                    Ok(tick) => {
                        (count, last, done) = (counted(count, last, tick), Some(tick), done + 1);
                        now += work;
                    }
                    Err(us) => now += us,
                }
            }
            (done, count)
        };
        assert_eq!(second(2_000), (60, 59), "sixty a second");
        // Work that takes longer than a tick: a tick dropped now and then, and the count, which the fields go by, keeps time.
        let (done, count) = second(20_000);
        assert!((49..=51).contains(&done) && (58..=60).contains(&count), "{done} done, counted to {count}");
    }

    /// THC's forecast on the clock's ticks: from whatever start, snapped, its crawl's 60ths (a pixel each) step once on each tick,
    /// never twice on one and not at all on the next; and the start moves a few ms at most.
    #[test]
    fn thcs_crawl_steps_once_a_tick_from_any_start() {
        let k0 = 105_890_000_000i64;
        for from in (tick_ms(k0) - 3000..tick_ms(k0) - 2000).step_by(7) {
            let a = snapped(from);
            assert!((a - from).abs() <= 8);
            let px = |k: i64| (tick_ms(k) - a) * 60 / 1000;
            assert!((k0..k0 + 600).all(|k| px(k + 1) - px(k) == 1), "from {from}");
        }
        // Following a set whose forecast runs 1.8% slow (its moments every three ticks): a pixel a tick, but for a picture held
        // still now and then, never going back.
        let (mut a, mut steps) = (None, std::collections::HashMap::new());
        let mut last = None;
        for k in k0..k0 + 3000 {
            let set_from = tick_ms(k0) - 2500 + ((k - k0) as f64 * 1000.0 / 60.0 * 0.018) as i64;
            if (k - k0) % 3 == 0 {
                a = Some(followed(a, set_from));
            }
            let px = (tick_ms(k) - a.unwrap()) * 60 / 1000;
            if let Some(was) = last {
                *steps.entry(px - was).or_insert(0) += 1;
            }
            last = Some(px);
        }
        assert!(steps.keys().all(|s| *s == 0 || *s == 1) && steps.get(&0).is_some_and(|n| (40..70).contains(n)), "{steps:?}");
        // Unsnapped, some starts step twice now and then.
        let bad = (tick_ms(k0) - 3000..tick_ms(k0) - 2000).filter(|from| (k0..k0 + 600).any(|k| (tick_ms(k + 1) - from) * 60 / 1000 - (tick_ms(k) - from) * 60 / 1000 != 1)).count();
        assert!(bad > 0);
    }

    /// The sets' own pictures, for holding them byte for byte while the feeds change: THC's set (64 by 48) through its boot and
    /// forecast, a frame every 16 ms, and P&D's (64 by 48 and 85 by 48) a frame every 250 ms through a whole loop and a bit: a hash of
    /// each, printed, to compare before and after a change.
    #[test]
    #[ignore = "prints, for comparing"]
    fn the_sets_pictures_hashed() {
        let hash = |h: &mut u64, px: &[u8]| {
            for b in px {
                *h = (*h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3);
            }
        };
        let mut cast = crate::pimpcast::PimpCast::new();
        let (mut h, mut drawn) = (0xcbf2_9ce4_8422_2325u64, 0);
        let mut px = vec![0u8; 64 * 48 * 4];
        for _ in 0..41_000 / 16 {
            if cast.frame(16, &mut crate::tv::Canvas { w: 64, h: 48, px: &mut px }) {
                hash(&mut h, &px);
                drawn += 1;
            }
        }
        println!("THC set 64x48: {drawn} frames, {h:016x}");
        for (w, hh) in [(64, 48), (85, 48)] {
            let mut m = crate::money::Money::default();
            m.set_straight(true);
            let (mut h, mut drawn) = (0xcbf2_9ce4_8422_2325u64, 0);
            let mut px = vec![0u8; w * hh * 4];
            for i in 0..1400u64 {
                if m.frame(1_764_349_200_000 + i * 250, &mut crate::tv::Canvas { w, h: hh, px: &mut px }, false) {
                    hash(&mut h, &px);
                    drawn += 1;
                }
            }
            println!("P&D set {w}x{hh}: {drawn} frames, {h:016x}");
        }
    }

    /// A feed's surface is seen to on a turn the feed holds still, as on one it changes: what came of making one is taken then,
    /// not at the feed's next change, which may be a while.
    #[test]
    fn a_feeds_surface_is_seen_to_while_it_holds_still() {
        let name = format!("test-preview-{}", std::process::id());
        let screen = Screen::create(&name).unwrap();
        let (made, making) = std::sync::mpsc::channel();
        let mut preview = Preview { making: Some(making), ..Preview::default() };
        let px = vec![0u8; FEED_W * FEED_H * 4];
        preview.show("", &screen, Frame::Pixels(&px), None, None);
        assert!(preview.making.is_some() && preview.retry_at.is_none(), "nothing yet");
        made.send(Err("no device".into())).unwrap();
        preview.show("", &screen, Frame::Pixels(&px), None, None);
        assert!(preview.making.is_none() && preview.retry_at.is_some(), "heard, with nothing new in the feed");
    }

    /// On a machine with a GPU: a surface made while a feed holds still is offered, and has the picture that's up, without waiting
    /// for the feed to change.
    #[test]
    #[ignore = "needs a GPU"]
    fn a_surface_made_while_a_feed_holds_still_is_offered_at_once() {
        let name = format!("test-preview-gpu-{}", std::process::id());
        let (screen, explorer) = (Screen::create(&name).unwrap(), Screen::open(&name).unwrap());
        let mut preview = Preview::default();
        let px = vec![0x40u8; FEED_W * FEED_H * 4];
        // The feed's first picture, which begins the surface; then nothing new.
        preview.show("", &screen, Frame::Pixels(&px), Some(&[]), None);
        let started = Instant::now();
        while preview.straight.is_none() && started.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(20));
            preview.show("", &screen, Frame::Pixels(&px), None, None);
        }
        assert!(preview.straight.is_some() && preview.offer != 0 && explorer.preview().2 != 0, "made, and offered, with nothing new in the feed");
        preview.stop(&screen);
    }

    /// What each of the new feeds costs the feeds' thread a picture: drawing the channel's screen, and sending it through the
    /// broadcast signal (or down the component cable), in ms of the thread's own cycles at this PC's clock and by the clock.
    #[test]
    #[ignore = "measures"]
    fn what_a_picture_of_each_feed_costs() {
        use windows::Win32::System::{Threading::GetCurrentThread, WindowsProgramming::QueryThreadCycleTime};
        let cycles = || {
            let mut c = 0u64;
            let _ = unsafe { QueryThreadCycleTime(GetCurrentThread(), &mut c) };
            c
        };
        let report = |name: &str, n: usize, ms: f64, mc: f64| println!("{name:28} {n:4} pictures: {:6.2} ms, {:6.2} M cycles a picture", ms / n.max(1) as f64, mc / n.max(1) as f64);
        let run = |name: &str, n: usize, mut one: Box<dyn FnMut(usize) -> bool>| {
            let (t, c) = (Instant::now(), cycles());
            let drawn = (0..n).filter(|i| one(*i)).count();
            report(name, drawn, t.elapsed().as_secs_f64() * 1000.0, (cycles() - c) as f64 / 1e6);
        };
        use crate::tv::feed::{Feeder, Moment as Own};
        let mut f = Feeder::new();
        let mut s = Signal::new();
        run("crab, moving", 240, Box::new(move |i| f.draw(Own::Crab { x: (i as f32 * 0.004) % 1.0, y: (i as f32 * 0.003) % 1.0, color: [255, 64, 129] }).map(<[Rect]>::to_vec).is_some_and(|p| !s.encode(f.pixels(), &p).is_empty())));
        let (mut f, mut s) = (Feeder::new(), Signal::new());
        run("static", 120, Box::new(move |i| f.draw(Own::Snow(i as u32 * 7919 + 1)).map(<[Rect]>::to_vec).is_some_and(|p| !s.encode(f.pixels(), &p).is_empty())));
        let (mut f, mut s) = (Feeder::new(), Signal::new());
        run("captain midnight", 240, Box::new(move |i| f.draw(Own::Midnight { tape: i as u32 * 16, from: i as u32 * 31 + 5, rows: 48, wide: 64, says: crate::tv::Says::Hbo }).map(<[Rect]>::to_vec).is_some_and(|p| !s.encode(f.pixels(), &p).is_empty())));
        let (mut c, mut comp) = (super::super::console::Console::new(), Component::new());
        run("console, a whole frame", 120, Box::new(move |_| {
            let whole = c.black();
            !comp.encode(c.pixels(), &[whole]).is_empty()
        }));
        // PTV: the main program, and a bump and a show played at 15 a second, drawn at the feed's size by solid.
        let now = crate::iss::Now { online: true, ..crate::iss::Now::default() };
        for due in crate::iss::feed::tests_dues() {
            let recipe = std::sync::Arc::new(crate::iss::feed::tests_recipe(due, &now));
            let (mut f, mut s) = (crate::iss::feed::Feeder::new(), Signal::new());
            let name = format!("PTV {}", due.name());
            run(&name, 90, Box::new(move |i| f.draw(&crate::iss::feed::Moment::Bump { serial: 1, recipe: recipe.clone(), ms: i as i64 * 67, set: (85, 48) }).is_some_and(|p| !s.encode(f.pixels(), &[p]).is_empty())));
        }
    }

    /// The thread, for a set: what it draws comes from the set's latest moment, a moment it was too late for never drawn, and its
    /// card's words with it; when the card's gone, the thread lets go and ends. Each is waited for as long as a whole test run on a
    /// busy PC might keep the thread waiting (it's done as soon as it's so): a debug build drawing THC's screen beside the rest.
    #[test]
    fn the_thread_draws_the_latest_moment_and_ends_when_no_card_is_up() {
        const BOUND: Duration = Duration::from_secs(180);
        let name = format!("test-feeds-{}", std::process::id());
        let screen = Arc::new(Screen::create(&name).unwrap());
        let mut cast = crate::pimpcast::PimpCast::new();
        let mut px = vec![0u8; 64 * 48 * 4];
        let wall = 1_764_446_400_000;
        for dt in [16, 16, 16] {
            cast.frame(dt, &mut crate::tv::Canvas { w: 64, h: 48, px: &mut px });
            publish(&name, &screen, Moment::Thc(cast.moment(wall)), wall as u64);
        }
        // The thread's had the last of them, and says what's on.
        let began = Instant::now();
        while about(&name).is_empty() && began.elapsed() < BOUND {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(about(&name).contains("pimper\tclip\t"), "{:?} after {:?}", about(&name), began.elapsed());
        withdraw(&name);
        let began = Instant::now();
        while shared(|s| s.running) && began.elapsed() < BOUND {
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(!shared(|s| s.running), "it ends once no card's up");
    }
}
