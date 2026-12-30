//! Channel 37, Number One: the International Space Station's urine tank, on the TV. NASA's ISSLive! telemetry, by way of
//! Lightstreamer, inspired by pISSStream (by Jaennaet), whose idea it is; none of its code. On the screen: an astronaut on a
//! skateboard, in a skate park on the Moon, the tank's level on his HUD (skate/), and the channel's graphics over him (look.rs).
//!
//! - **Only when it's on.** It goes online (`Use::Iss`, by pms-fetch.exe, through the proxy when the network settings say) only
//!   while the settings say so (`[iss] online`, on unless you switch it off) and there's a TV on the taskbar; then in the
//!   background, whatever the TVs are showing, so that a flush is told and played when it happens. A TV on the channel costs
//!   no more requests: it shows the last.
//! - **How often follows the tank** (plan.rs): every 15 minutes while it fills; while it drains, a third of the time it'll take to
//!   empty (a minute to 15); every minute at the bottom; live (TLCP long polling, tlcp.rs) for the last percent, until it's
//!   empty. Away from the PC or on battery, twice as long between looks, and never live.
//! - **A look** is one POST, a snapshot of all five items, in a session that ends by itself (made to be kept no time at all). A
//!   live session's ended when it's done with, as the server would otherwise keep it a while.
//! - **It's somebody else's server**, and everybody's PimpMyShell watches the one tank. So: the first look of a run comes a
//!   little after it starts, by chance; live is short, never asks more than once in `POLL_FLOOR`, and is given up for the
//!   drain when its sessions keep being lost or it's gone on too long (`LIVE_MOST`); and a server that says no (an HTTP error,
//!   a session refused) is left alone for longer than one that only couldn't be reached (`failed`, `backoff`).
//! - **Live all the time**, for whoever asks for it (`[iss] always_live`, off unless you say): while somebody's at the PC and
//!   it isn't on battery, the session's held whatever the tank's doing, as pISSStream holds one for as long as it runs, so
//!   that somebody going is news the second it happens. A whole look every quarter of an hour still, for what live doesn't
//!   ask for (the other tanks).
//! - **What moves:** the skater, while somebody's at the PC: what he does is dealt by the clock (skate/), the same on every set,
//!   and a set shows it a step at a time (`SKATE_STEPS`: 15 pictures a second in a move and 5 at rest where the set's pictures go
//!   straight to the taskbar, 5 and 2 where each is a frame of XAML for the whole taskbar). What the station does shows whoever's
//!   there: a new value's number, for 2 s the LIVE box's dot blinking, and if it rose a drop into the HUD's sight glass and the
//!   bug's P filling; a flush's FLUSH!, and the bug down the drain for 3 s. He answers a flush with a wave at his next rest; a
//!   rise, by going to the restroom: off his board at a rest, settled, off the picture's nearer clear edge, gone
//!   30 s with TINKLE filling where he went, and back (skate/'s `restroom`); one rise in ten, with a shiver where he stands. And now and then
//!   (ambient.rs) the ISS goes over (once in a while a mystery ship), lower thirds pop on, the bug does one of its moves. With
//!   nobody at the PC, or the bumps off, he holds still, and nothing's sent but what the station does. Over it, as a TV show's
//!   graphics: LIVE, TAPE DELAY or LOS, top left; the number's arrow, up or down, for three hours after the tank last went that
//!   way; with the signal lost, the last level stays on the HUD, and the picture's grey. The station's other readings
//!   (the waste and drinking water, the processor, the signal, the last flush, the time) are its lower thirds a card at a time, and
//!   on the Media Pimper's card all at once besides, along a bottom line a set has no room for (look.rs's `Stats`): changing, they're
//!   never a picture for a set.
//! - **A flush**, a drain from 30% or more reaching its bottom (plan.rs): FLUSH! under the number while it's still low, for up to a
//!   quarter of an hour, a homage on a toilet, and a notification unless you've said not (`[iss] notify_flush`).
//! - **Over your house** (passes.rs): when it can be seen from the place chosen for THC, worked out here from where it is; THC
//!   forecasts it, he stops and waves, and there's a notification two minutes before unless you've said not (`[iss] notify_pass`).
//! - **Global illumination** (skate/gi.rs, `[iss] gi`, on unless you say, and a key on the card): the skate park lit as a game
//!   level of 2000 or so was by radiosity, its lightmaps baked on the processor in the background whenever the light's moved a
//!   degree (the real Sun, every two hours or so; the lamps are never off); floodlights round the park, the street's
//!   lamps lighting the road; what moves lit by probes. Off, it's lit flat as it always was.
//! - **The card's DEBOOG keys** besides PTV's bumps and the skate park's: a pee and a flush pretended (`pretend`), and a fake Sun on
//!   a clock of its own (moon.rs's `sky_ms`): a lunar hour back or on, sped up a thousandfold and more, or stopped.
//! - **A click** takes the HUD round the station's other water, 5 s each: the waste water, then the drinking water, then back.
//!   Switched off, it opens the settings where it's switched on.
//! - `PMS_ISS_SOURCE`, for trying it: a file whose text is taken as the server's answer, read again every few seconds and never
//!   sent anywhere, the channel on whatever the settings say. And `PMS_ISS_HERE`: somebody's taken to be at the PC (what's
//!   only done or shown while somebody is, a news flash or being live, can be tried on a PC nobody's touching).
//!
//! - **PTV's bumps** (bumps.rs, drawn by pms-draw's solid.rs) and **shows** (`SHOWS`) take the picture over for a while, by the programming
//!   clock (`CLOCK`, UTC: the station's): a homage on the hour and its video's credit after it, the news at :07 and :37, an ident at :15,
//!   :30 and :45, a feature at :25 (late at night, the metal show), and an ad break (ads.rs) at every junction there's room for,
//!   six an hour; and an ident when somebody's back after ten minutes away, a homage on a toilet when the station flushes, and the
//!   showroom the first time the channel's watched in a run. Each kind's dealt round without repeats, by a hash of the day and the
//!   turn. "UP NEXT" says what's coming half a minute before, the bug jumping up into its tab to call it (and dropping back into
//!   its corner after); the shows say YOU ARE WATCHING (reel.rs). Going into one, WE'LL BE RIGHT BACK over the picture frozen, the
//!   skater in the middle of whatever he was doing, then the tape's tracking for two frames, and RATED P
//!   ahead of a show (not the news, not a break); not ahead of the tank's own news, which has its alarm, nor on a set just tuned in. Only while somebody'd see one (switched on, not on battery, somebody at
//!   the PC, the set awake and in sight), each in its first minute or not at all, and those that come of something happening not
//!   on top of another. `[iss] bumps` says how often ("often", "quarterly" for the homage and the idents on the quarter hours only, or "off", which keeps
//!   the main program still too); `pms bump` and the key on the remote's card play one now, whatever it says.

mod ads;
mod ambient;
/// Its bug on the Media Pimper's card, high fidelity; and the shapes THC's cable company's logo is drawn with too.
pub(crate) mod badge;
pub mod bumps;
mod crib;
/// Earth, wherever PTV shows it: the real one, turned to where the station is over it and lit by where the Sun is.
pub(crate) mod earth;
/// Its feed, for the Media Pimper's card.
pub(crate) mod feed;
/// Its graphics drawn for its feed's size.
mod fine;
mod flare;
mod glow;
mod gpu;
pub mod look;
mod metal;
pub mod clouds;
mod moon;
mod standby;
mod mograph;
mod news;
pub mod passes;
pub mod plan;
mod planets;
mod reel;
/// Contact sheets of the whole schedule as the card has it, for looking at.
#[cfg(test)]
mod sheets;
/// The main program's picture: the astronaut a skater, in a park on the Moon, and his HUD.
pub(crate) mod skate;
mod stars;
mod throne;
pub mod tlcp;
mod unflushed;

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use crate::lang::iss as t;
use crate::tv::Canvas;
use look::{Card, Fill, OnAir, Scene, Tone, Trend};

/// Its channel.
pub const CHANNEL: u32 = pms_screen::ISS_CHANNEL;
/// How long the server's asked to hold a live poll for something to say (it has a limit of its own, 30 s).
const LONG_POLL_MS: u32 = 30_000;
/// The least from one live poll's start to the next's: whatever the server answers, and however soon.
const POLL_FLOOR: Duration = Duration::from_secs(10);
/// The longest it's live at a stretch: the last percent takes five or six minutes. Past this something's not as it seems
/// (a tank that sits there, a reading that never comes), and it's a look a minute for `NO_LIVE` instead.
const LIVE_MOST: Duration = Duration::from_secs(20 * 60);
/// How long it isn't live again after a stretch that went on too long, or that lost its session `LIVE_LOST` times.
const NO_LIVE: Duration = Duration::from_secs(30 * 60);
const LIVE_LOST: u32 = 2;
/// Live all the time (`[iss] always_live`): how often a whole look's made as well.
const WHOLE_LOOK: Duration = Duration::from_secs(15 * 60);
/// How long after it's switched on (PimpMyShell starting, mostly) the first look may come, in seconds: somewhere in here, by
/// chance, so that everybody who starts their PC on the hour doesn't ask together.
const FIRST_LOOK: (u64, u64) = (5, 60);
/// The flushed look stays this long after the flush, in seconds.
const FLUSH_SHOWN: i64 = 15 * 60;
/// Under this, it's still just been flushed.
const FLUSHED: f32 = 10.0;
/// This full, and the amber light's on.
const NEARLY_FULL: f32 = 90.0;
/// The urine processor's state while it's distilling.
const DISTILLING: u32 = 16;
/// How long a new value ripples through the channel's graphics (the LIVE box's dot blinking, the bug's P filled with what came
/// in), and how long the bug's down the drain with a flush, in ms; and how often a frame of either is drawn.
const RIPPLE_MS: i64 = 2000;
const WHIRL_MS: i64 = 3000;
const ANIMATED_MS: i64 = 66;
/// How long the picture of the park being made ready stays up at the least, once it's been seen.
const MAKING_LEAST: i64 = 900;
/// How long the tour shows each of the other tanks.
const TOUR_MS: i64 = 5000;
/// How long the arrow by the number says which way the tank last went, in seconds.
const TREND_FOR: i64 = 3 * 3600;

/// What's known of the station's water, as the last answer left it.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Reading {
    /// The urine tank, in percent, and when it last changed (seconds since 1970).
    pub urine: Option<f32>,
    pub urine_at: Option<i64>,
    /// The urine processor's state (`tlcp::PROCESSOR`), and since when.
    pub processor: Option<u32>,
    pub processor_at: Option<i64>,
    pub waste: Option<f32>,
    pub drinking: Option<f32>,
    /// Whether the ground has the station's signal.
    pub signal: Option<bool>,
    /// Where the station was and how it was moving, and when.
    pub orbit: Option<Orbit>,
}

/// The station's place (km from the Earth's middle) and its velocity (km/s), along axes fixed to the stars, as of `at`
/// (seconds since 1970).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Orbit {
    pub r: [f64; 3],
    pub v: [f64; 3],
    pub at: i64,
}

impl Reading {
    /// This, with what it says nothing of as `before` had it: a live reading has only the urine tank and its processor, and
    /// not when they last changed (tlcp.rs's `TANKS`); and a look's answer can come before all of its items have. A level
    /// that isn't what it was has changed now.
    fn keeping(mut self, before: &Reading) -> Reading {
        self.urine = self.urine.or(before.urine);
        self.processor = self.processor.or(before.processor);
        self.signal = self.signal.or(before.signal);
        self.orbit = self.orbit.or(before.orbit);
        self.waste = self.waste.or(before.waste);
        self.drinking = self.drinking.or(before.drinking);
        if self.urine_at.is_none() {
            self.urine_at = if self.urine == before.urine { before.urine_at } else { Some(unix()) };
        }
        if self.processor_at.is_none() {
            self.processor_at = if self.processor == before.processor { before.processor_at } else { Some(unix()) };
        }
        self
    }
}

fn reading(known: &tlcp::Known, now: i64) -> Reading {
    let level = |item| known.number(item, "Value").map(|v| v as f32);
    let at = |item| known.number(item, "TimeStamp").and_then(|s| tlcp::when(s, now));
    Reading {
        urine: level(tlcp::URINE),
        urine_at: at(tlcp::URINE),
        processor: known.number(tlcp::PROCESSOR, "Value").map(|v| v as u32),
        processor_at: at(tlcp::PROCESSOR),
        waste: level(tlcp::WASTE),
        drinking: level(tlcp::DRINKING),
        signal: known.get(tlcp::CLOCK, "Status.Class").map(|c| c == tlcp::SIGNAL),
        orbit: orbit(known, now),
    }
}

/// Where the station is, if all six numbers of it came, and they're a station's: some way above the ground, going round.
///
/// Each number has its own time stamp, and the six needn't be of one moment (an answer can have some of a second and some of
/// the next). So each is brought to the same whole second, the first's: a place by how it's moving, and how it's moving by how
/// it's pulled there (earth.rs's `pull`). Left as they came, a second's difference in one of the velocity's would be nine
/// metres a second of it, and the ground under the station a degree out an hour later. Stamps further apart than a few seconds
/// aren't one reading at all.
fn orbit(known: &tlcp::Known, now: i64) -> Option<Orbit> {
    let three = |items: [&str; 3], field: &str| -> Option<[f64; 3]> { Some([known.number(items[0], field)?, known.number(items[1], field)?, known.number(items[2], field)?]) };
    let (r, metres) = (three(tlcp::POSITION, "Value")?, three(tlcp::VELOCITY, "Value")?);
    let v = metres.map(|m| m / 1000.0);
    let stamped = |items: [&str; 3]| -> Option<[f64; 3]> {
        let s = three(items, "TimeStamp")?;
        Some([tlcp::exactly(s[0], now)?, tlcp::exactly(s[1], now)?, tlcp::exactly(s[2], now)?])
    };
    let (r_at, v_at) = (stamped(tlcp::POSITION)?, stamped(tlcp::VELOCITY)?);
    let at = r_at[0].round();
    if r_at.iter().chain(&v_at).any(|t| (t - at).abs() > 5.0) {
        return None;
    }
    let pulled = earth::pull(r);
    let r: [f64; 3] = std::array::from_fn(|i| r[i] + v[i] * (at - r_at[i]));
    let v: [f64; 3] = std::array::from_fn(|i| v[i] + pulled[i] * (at - v_at[i]));
    let size = |a: [f64; 3]| (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
    ((6500.0..7500.0).contains(&size(r)) && (6.5..8.5).contains(&size(v))).then_some(Orbit { r, v, at: at as i64 })
}

/// How it is now, for the sets to show.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Now {
    /// It's switched on.
    pub online: bool,
    pub reading: Option<Reading>,
    /// When the last answer came, in seconds since 1970.
    pub checked: Option<i64>,
    /// Checks in a row that got nothing.
    pub failures: u32,
    /// The last look was answered, with none of the station's values in it (`NOTHING`): the feed's gone quiet, and nothing's wrong here.
    pub silent: bool,
    /// Counts the tank's new values: one more, and the main program shows it's new.
    pub seq: u64,
    /// When it was last emptied, as seen here.
    pub flushed: Option<i64>,
    /// When it'll be empty, while it drains (seconds since 1970), as the schedule last worked it out; and whether it's watched
    /// live.
    pub empty_at: Option<i64>,
    pub live: bool,
    /// The news flashes, which every set shares.
    pub flashes: Flashes,
    /// Which way the tank last went (up: true), and when (seconds since 1970): up, somebody going; down, the processor draining it.
    /// A waver while it drains is neither.
    pub moved: Option<(bool, i64)>,
    /// The new value (`seq`) that's the tank put back as it really is, after a pee or a flush was pretended (`pretend`): if it's
    /// higher than the pretended, it isn't somebody going.
    pub unpretended: Option<u64>,
}

/// A rise of the tank: which of its new values it was (`Now::seq`), and when it came, in ms since 1970.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Rise {
    pub seq: u64,
    pub at_ms: i64,
}

impl Rise {
    /// Whether it's still news as of `now_ms`: a flash for a rise that nobody saw in time is old news.
    pub fn news(&self, now_ms: i64) -> bool {
        now_ms - self.at_ms < FLASH_STALE
    }
}

/// The news flashes, which every set shares: the tank's last rise that's worth one, and the last whose flash was on a set. A rise
/// is one piece of news, which every set that can shows, as a station's news is on every set at once; and a rise within
/// `FLASH_EVERY` of the last one that was shown isn't worth another, whichever set it was shown on. Kept here and not on the sets,
/// as a set's Number One starts afresh each time it's tuned in, and a set that wandered off and back would have its flash again.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Flashes {
    pub due: Option<Rise>,
    pub shown: Option<Rise>,
}

impl Flashes {
    /// The tank's gone up: a flash for it, unless there was one too lately.
    pub fn rose(&mut self, rise: Rise) {
        if self.shown.is_none_or(|s| rise.at_ms - s.at_ms >= FLASH_EVERY) {
            self.due = Some(rise);
        }
    }

    /// `rise`'s flash is on a set.
    pub fn aired(&mut self, rise: Rise) {
        self.shown = Some(rise);
    }
}

struct Feed {
    now: Now,
    /// The readings, and where the drain's got to: when to look next, and whether it's emptied.
    plan: plan::Plan,
    /// The schedule, as it was last worked out, and whether that was with nobody at the PC (or on battery).
    step: Option<(plan::Step, bool)>,
    /// A flush that's still to be told, for a notification.
    news: bool,
    /// Somebody going that's still to be told, for a notification: the level it rose to, by how much, and when (seconds
    /// since 1970); and when the last one that was told was.
    went: Option<(f32, f32, i64)>,
    went_told: Option<i64>,
    /// The tank as it really was, while a pee or a flush is pretended (`pretend`): the next answer's taken from that, not from
    /// what was pretended.
    pretended: Option<Real>,
}

/// The tank as it really was before a pee or a flush was pretended: its reading, its last flush, and which way it last went.
struct Real {
    reading: Option<Reading>,
    flushed: Option<i64>,
    moved: Option<(bool, i64)>,
}

static FEED: Mutex<Feed> = Mutex::new(Feed { now: Now { online: false, reading: None, checked: None, failures: 0, silent: false, seq: 0, flushed: None, empty_at: None, live: false, flashes: Flashes { due: None, shown: None }, moved: None, unpretended: None }, plan: plan::Plan::new(), step: None, news: false, went: None, went_told: None, pretended: None });

/// What the settings say, and whether it's on battery.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Wanted {
    /// How often the bumps come: which of `BUMPS`.
    bumps: usize,
    online: bool,
    notify: bool,
    battery: bool,
    /// Live whenever somebody's there, not only at the end of a drain (`[iss] always_live`).
    always: bool,
    /// A notification when somebody's gone (`[iss] notify_went`).
    notify_went: bool,
    /// And when it's about to go over your house (`[iss] notify_pass`).
    notify_pass: bool,
    /// Global illumination in the skate park (`[iss] gi`).
    gi: bool,
}

/// Before the settings are known: off, and quiet.
const QUIET: Wanted = Wanted { bumps: 2, online: false, notify: false, battery: false, always: false, notify_went: false, notify_pass: false, gi: true };
static WANTED: Mutex<Wanted> = Mutex::new(QUIET);
/// Whether the checker's running.
static RUNNING: AtomicBool = AtomicBool::new(false);
/// When the last check was begun, for a checker started again not to check again too soon.
static LAST_TRY: Mutex<Option<Instant>> = Mutex::new(None);

pub(crate) fn unix() -> i64 {
    #[cfg(test)]
    if let Some(at) = TEST_UNIX.with(std::cell::Cell::get) {
        return at;
    }
    (pms_screen::now_ms() / 1000) as i64
}

/// The file `PMS_ISS_SOURCE` names, if it names one: taken as the server's answer.
fn source() -> Option<std::path::PathBuf> {
    std::env::var_os("PMS_ISS_SOURCE").map(Into::into)
}

/// Takes up what the settings say, how many TVs there are (`sets`), and whether the PC's on battery: every second or so.
pub fn follow(config: &crate::config::Config, sets: usize, battery: bool) {
    let iss = config.iss.clone().unwrap_or_default();
    if let Ok(mut w) = WANTED.lock() {
        // It's on unless the settings say, so it only goes online where there's a TV to show it on: with none on the taskbar,
        // nobody's asked for the station's numbers, and nobody's server is asked for them.
        *w = Wanted { bumps: BUMPS.iter().position(|b| *b == iss.bumps).unwrap_or(0), online: iss.online && sets > 0, notify: iss.notify_flush, battery, always: iss.always_live, notify_went: iss.notify_went, notify_pass: iss.notify_pass, gi: iss.gi };
    }
    presence();
    passes::look_out();
    // Switched on, it looks in the background, whatever the TVs show.
    if switched_on() && !RUNNING.swap(true, Ordering::AcqRel) {
        // Started again should it panic, rather than left "running" with nothing looking.
        crate::crash::keep_running("iss", || false, checker);
    }
}

/// Whether it's switched on: shuffling only lands on it if it is.
pub fn switched_on() -> bool {
    source().is_some() || WANTED.lock().is_ok_and(|w| w.online)
}

/// How it is now.
pub fn now() -> Now {
    let mut now = FEED.lock().map(|f| f.now.clone()).unwrap_or_default();
    now.online = switched_on();
    now
}

/// The tank's rise whose news flash may break in now on a set that's showing another channel in Smart-o-Matic: one that's still
/// news, while somebody'd see its flash as they'd see a bump (switched on, not on battery, somebody at the PC, the bumps not off).
pub fn breaking() -> Option<Rise> {
    let rise = FEED.lock().ok()?.now.flashes.due?;
    let when = When::now();
    (rise.news(when.now_ms as i64) && when.seen && when.often < 2 && on_air("news-flash").is_some()).then_some(rise)
}

/// The flush that a set showing another channel in Smart-o-Matic cuts to Number One for, if there's one: when it was (seconds
/// since 1970). One that's only just happened (its homage has `FLUSH_GRACE` to start in), while somebody'd see it.
pub fn breaking_flush() -> Option<i64> {
    let flushed = FEED.lock().ok()?.now.flushed?;
    let when = When::now();
    (unix() - flushed < FLUSH_GRACE / 2 && when.seen && when.often < 2).then_some(flushed)
}

/// `rise`'s flash is on a set: another rise isn't news again for a while, on any set.
fn aired(rise: Rise) {
    if let Ok(mut feed) = FEED.lock() {
        feed.now.flashes.aired(rise);
    }
}

/// The planets in the sky of somebody standing under the station just now, and where each is, as the TAP's `sky=` has it
/// (`name:across:down`, with commas between; nothing at all if none's up): for PTV's cards, which are a window on that sky.
/// From where the station was at the last look, carried on along its orbit to now (planets.rs). None if no look's said where
/// it is yet, or the last that did is too old to go by: the card then has every planet, in a row.
pub fn sky_now() -> Option<String> {
    let (r, v, now) = over_now()?;
    Some(planets::sky(r, v, now).iter().map(|(planet, across, down)| format!("{}:{across:.3}:{down:.3}", planet.name())).collect::<Vec<_>>().join(","))
}

/// The stars in that sky, as the TAP's told them, to go in the card's `sky=` with the planets (`stars::said`): the real ones,
/// the brightest that are up, each where it is. None when `sky_now` has none: the card then has stars of its own, anywhere.
pub fn stars_now() -> Option<String> {
    let (r, v, _) = over_now()?;
    Some(stars::said(&stars::sky(r, v)))
}

/// Where the station is now and how it's moving (km and km/s, in its own frame), and when now is: from where it was at the
/// last look, carried on along its orbit (planets.rs). None if no look's said where it is yet, or the last that did is too
/// old to go by.
fn over_now() -> Option<([f64; 3], [f64; 3], i64)> {
    let orbit = FEED.lock().ok()?.now.reading.as_ref()?.orbit?;
    let now = unix();
    // Three hours on, what's left out of the working (the Earth's bulge, the air's drag) is still under a degree.
    if !(-600..=3 * 3600).contains(&(now - orbit.at)) {
        return None;
    }
    let (r, v) = planets::later(orbit.r, orbit.v, (now - orbit.at) as f64);
    Some((r, v, now))
}

/// How long a flush's notification waits for the TVs, in seconds: the alarm, and the homage on a toilet.
const NOTICE_AFTER: i64 = 12;

/// Somebody going that's still to be told, if the settings want it told (`[iss] notify_went`): the level the tank rose to,
/// and by how much. Once; after the TVs have had their news flash (`NOTICE_AFTER`), while somebody'd see that; and not at
/// all if it's old by the time it could be told (nobody was there).
pub fn take_went() -> Option<(f32, f32)> {
    let wanted = WANTED.lock().is_ok_and(|w| w.notify_went);
    let when = When::now();
    let mut feed = FEED.lock().ok()?;
    let (level, by, at) = feed.went?;
    let since = unix() - at;
    if when.seen && when.often < 2 && (0..NOTICE_AFTER).contains(&since) {
        return None;
    }
    feed.went = None;
    if !wanted || since > 5 * 60 {
        return None;
    }
    feed.went_told = Some(at);
    Some((level, by))
}

/// A flush that's still to be told, if the settings want it told: once. While somebody'd see it on a TV (as `breaking_flush`
/// has it), not for `NOTICE_AFTER`: a notification's card has the taskbar's meters make way, the TVs with them, and it came
/// half a second after the flush, over the very thing it was about.
pub fn take_flushed() -> Option<f32> {
    let when = When::now();
    let mut feed = FEED.lock().ok()?;
    if !feed.news {
        return None;
    }
    if when.seen && when.often < 2 && feed.now.flushed.is_some_and(|f| (0..NOTICE_AFTER).contains(&(unix() - f))) {
        return None;
    }
    feed.news = false;
    feed.now.reading.as_ref()?.urine
}

/// Whether the tank going from `before` to `level` is somebody going: it rose; and by two or more, if it's `draining`, where
/// a rise of one is only the level wavering on its way down.
fn went(before: f32, level: f32, draining: bool) -> bool {
    level - before >= if draining { 2.0 } else { 0.5 }
}

/// The tank as if the station had just done `what` (Number One's card's DEBOOG keys): somebody going, up 2%; or a flush, down
/// under `FLUSHED`. For trying what each shows, on every set at once, without waiting on the station: the sets see it as they'd
/// see the real thing (a pee's drop and its news flash; a flush's FLUSH! and its homage), but nobody's notified and the schedule
/// isn't touched. The next answer puts the tank back as it really is, and isn't taken for a pee or a flush itself.
pub fn pretend(what: pms_screen::Pretend) {
    if let Ok(mut feed) = FEED.lock() {
        pretended(&mut feed, what, unix());
    }
    crate::log(format!("Number One: a {} pretended, by the card's DEBOOG keys", if what == pms_screen::Pretend::Flush { "flush" } else { "pee" }));
}

fn pretended(feed: &mut Feed, what: pms_screen::Pretend, now: i64) {
    if feed.pretended.is_none() {
        feed.pretended = Some(Real { reading: feed.now.reading.clone(), flushed: feed.now.flushed, moved: feed.now.moved });
    }
    // Nothing heard from the station yet: as the design had it.
    let mut reading = feed.now.reading.clone().unwrap_or_default();
    let level = reading.urine.unwrap_or(29.0);
    let flush = what == pms_screen::Pretend::Flush;
    reading.urine = Some(if flush { (FLUSHED - 3.0).min(level) } else { (level + 2.0).min(100.0) });
    reading.urine_at = Some(now);
    reading.signal = Some(true);
    feed.now.reading = Some(reading);
    feed.now.seq += 1;
    feed.now.moved = Some((!flush, now));
    if flush {
        feed.now.flushed = Some(now);
    } else {
        // News whatever was lately: it's to be seen.
        feed.now.flashes.due = Some(Rise { seq: feed.now.seq, at_ms: now * 1000 });
    }
}

/// An answer's come: what's new in it, a flush if it's one.
fn took(feed: &mut Feed, r: Reading, now: i64, notify: bool) {
    // After a pee or a flush pretended, the tank as it really was is what this is measured against; and its new value, if it's
    // higher than the pretended, isn't somebody going.
    if let Some(real) = feed.pretended.take() {
        feed.now.reading = real.reading;
        feed.now.flushed = real.flushed;
        feed.now.moved = real.moved;
        feed.now.unpretended = Some(feed.now.seq + 1);
    }
    let before = feed.now.reading.as_ref().and_then(|r| r.urine);
    if let Some(level) = r.urine {
        if before != Some(level) {
            feed.now.seq += 1;
            // Gone up, and fresh: the first reading has nothing to have gone up from, and one the station says changed a while ago,
            // or that it has no signal for, is a tape of something old. A set on the channel sees the rise when it next looks;
            // one on another channel only learns of it from here (Tv::breaking_news).
            let fresh = r.urine_at.is_none_or(|at| now - at < FRESH) && r.signal != Some(false);
            // And not a waver: while it's draining the level goes up one and down again by itself (6, 7, 6, 7, 6 at the bottom),
            // and that's nobody going. Up two or more is, even then; and so is any rise while it fills.
            let draining = matches!(feed.step, Some((plan::Step { doing: plan::Doing::Draining(_), .. }, _)));
            // Which way it went, for the arrow by the number, as of when it did.
            if let Some(b) = before {
                if went(b, level, draining) {
                    feed.now.moved = Some((true, r.urine_at.unwrap_or(now)));
                } else if level < b {
                    feed.now.moved = Some((false, r.urine_at.unwrap_or(now)));
                }
            }
            if let Some(b) = before.filter(|b| went(*b, level, draining) && fresh) {
                feed.now.flashes.rose(Rise { seq: feed.now.seq, at_ms: now * 1000 });
                // And for a notification, no more often than a news flash comes.
                if feed.went_told.is_none_or(|told| (now - told) * 1000 >= FLASH_EVERY) {
                    feed.went = Some((level, level - b, now));
                }
            }
        }
        if r.signal != Some(false) {
            news::heard(now, level, r.processor);
        }
        if feed.plan.take(now, level, r.processor, r.signal != Some(false)) {
            feed.now.flushed = Some(now);
            feed.news |= notify;
            crate::log(format!("Number One: the ISS emptied its urine tank, down to {level}%"));
        }
    }
    feed.now.reading = Some(r);
    feed.now.checked = Some(now);
    (feed.now.failures, feed.now.silent) = (0, false);
}

/// A look, or a live poll, that got nothing: once for one that couldn't be reached, three times over for a server that
/// answered and said no (`REFUSED`), which is then left alone for 8 minutes the first time and an hour the second.
fn failed(why: &str) {
    if let Ok(mut feed) = FEED.lock() {
        let before = feed.now.failures;
        feed.now.failures = before.saturating_add(if why.starts_with(REFUSED) { 3 } else { 1 });
        feed.now.silent = why.starts_with(NOTHING);
        if before == 0 || (before < 3 && feed.now.failures >= 3) {
            crate::log(format!("Number One: no telemetry ({} in a row): {why}", feed.now.failures));
        }
    }
}

fn answered(reading: Reading) {
    let notify = WANTED.lock().is_ok_and(|w| w.notify);
    if let Ok(mut feed) = FEED.lock() {
        took(&mut feed, reading, unix(), notify);
    }
}

/// Fetches `url`, as text: or, trying it out, the file that stands in for the server.
fn ask(url: &str, patience: Duration) -> Result<String, String> {
    if let Some(file) = source() {
        return std::fs::read_to_string(&file).map_err(|e| format!("PMS_ISS_SOURCE: {e}"));
    }
    // A POST: the protocol's name in the address, and the rest as the body (pms-fetch sends what's after the `#`).
    let posted = url.replacen('&', "#", 1);
    let got = crate::fetch::fetch(crate::net::Use::Iss, crate::fetch::Kind::Post, &posted, patience, 0, 256 << 10)?;
    if got.status != 200 {
        return Err(format!("{REFUSED}HTTP {}", got.status));
    }
    Ok(String::from_utf8_lossy(&got.body).into_owned())
}

/// What a failure begins with when the server answered, and said no (an HTTP error, a session ended or refused): it's left
/// alone for longer than when it only couldn't be reached (`failed`).
const REFUSED: &str = "the server said no: ";

/// What a failure begins with when the server answered and had nothing to say of the station.
const NOTHING: &str = "an answer with nothing in it";

/// What a session's answer says: its id, if it's a new one, and what it knows now. An error if the session's over or refused.
fn read(answer: &str, subs: &[(u32, &'static [&'static str], &'static [&'static str])], known: &mut tlcp::Known) -> Result<(Option<String>, bool), String> {
    let (mut id, mut any) = (None, false);
    for line in tlcp::parse(answer) {
        match line {
            tlcp::Line::Session(s) => id = Some(s),
            tlcp::Line::Update { sub, item, fields } => {
                known.take(subs, sub, item, &fields);
                any = true;
            }
            tlcp::Line::End(why) => return Err(format!("{REFUSED}the session ended: {why}")),
            tlcp::Line::Refused(why) => return Err(format!("{REFUSED}refused: {why}")),
            tlcp::Line::Loop | tlcp::Line::Other => {}
        }
    }
    Ok((id, any))
}

/// One check: a snapshot of everything, then the session's ended.
fn check() {
    let subs = tlcp::subscriptions(false);
    let mut known = tlcp::Known::default();
    let answer = ask(&tlcp::snapshot(), Duration::from_secs(20));
    let kinds = answer.as_ref().map(|a| tlcp::kinds(a)).unwrap_or_default();
    match answer.and_then(|a| read(&a, &subs, &mut known)) {
        Ok(_) if !known.is_empty() => answered(with_last(&known)),
        // The server's there, and has none of the station's values: NASA isn't sending it any.
        Ok(_) => failed(&format!("{NOTHING} ({kinds})")),
        Err(e) => failed(&e),
    }
}

/// Ends a session, rather than leave it to time out. What comes of it doesn't matter.
fn end(session: &str) {
    if source().is_none() {
        let _ = ask(&tlcp::destroy(session), Duration::from_secs(10));
    }
}

/// A live session: its id, and what it knows.
struct Live {
    id: String,
    known: tlcp::Known,
}

/// What `known` comes to as a reading, with what it has nothing of as the last reading had it: live doesn't ask for the other
/// tanks or for when the level last changed, and a look's answer can be short of an item or two.
fn with_last(known: &tlcp::Known) -> Reading {
    let now = reading(known, unix());
    let before = FEED.lock().ok().and_then(|f| f.now.reading.clone());
    match before {
        Some(before) => now.keeping(&before),
        None => now,
    }
}

/// Live: a session made, or the next long poll of the one there is. Each takes up to half a minute, and never less than
/// `POLL_FLOOR`. False if it went wrong: no session to be had, or the one there was lost.
fn live(session: &mut Option<Live>) -> bool {
    let subs = tlcp::subscriptions(true);
    let began = Instant::now();
    let went = match session {
        None => {
            let mut known = tlcp::Known::default();
            match ask(&tlcp::live(), Duration::from_secs(20)).and_then(|a| read(&a, &subs, &mut known)) {
                Ok((Some(id), _)) => {
                    // The clock, for the signal: a subscription of its own.
                    if let Err(e) = ask(&tlcp::add_signal(&id), Duration::from_secs(20)).and_then(|a| read(&a, &subs, &mut known)) {
                        crate::log(format!("Number One: live, but without the signal: {e}"));
                    }
                    answered(with_last(&known));
                    *session = Some(Live { id, known });
                    crate::log("Number One: live (a session's held, and asked what's new)");
                    true
                }
                Ok((None, _)) => {
                    failed("no session");
                    false
                }
                Err(e) => {
                    failed(&e);
                    false
                }
            }
        }
        // Each answer, changes or none, is a reading: the time that passes without a fall counts too.
        Some(s) => match ask(&tlcp::poll(&s.id, LONG_POLL_MS), Duration::from_secs(60)).and_then(|a| read(&a, &subs, &mut s.known)) {
            Ok(_) => {
                answered(with_last(&s.known));
                true
            }
            // Lost: it counts as a failure, so that a server that takes sessions and then drops them isn't made a new one
            // every few seconds (with nothing counted here, the next session's snapshot would clear what had been).
            Err(e) => {
                crate::log(format!("Number One: the live session's over ({e})"));
                *session = None;
                failed(&e);
                false
            }
        },
    };
    // Never sooner than this, whatever came and however fast: an answer that comes at once, every time, isn't asked for at
    // the speed it comes.
    std::thread::sleep(POLL_FLOOR.saturating_sub(began.elapsed()));
    went
}

/// Looks at the station, as often as the tank wants (plan.rs), for as long as it's switched on.
fn checker() {
    let mut session: Option<Live> = None;
    // Live: since when, this stretch; how many times it's lost its session in it; and until when it isn't to be live again.
    let (mut live_since, mut live_lost, mut no_live_until): (Option<Instant>, u32, Option<Instant>) = (None, 0, None);
    // The first look of a run, a little while in: not everybody's at the moment their PCs start.
    if source().is_none() && LAST_TRY.lock().is_ok_and(|l| l.is_none()) {
        std::thread::sleep(Duration::from_secs(crate::update::random_secs(FIRST_LOOK)));
    }
    loop {
        let w = WANTED.lock().map(|w| *w).unwrap_or(QUIET);
        let trying = source().is_some();
        if !(w.online || trying) {
            if let Some(s) = session.take() {
                end(&s.id);
            }
            RUNNING.store(false, Ordering::Release);
            // Switched on again just then, and found it running.
            if switched_on() && !RUNNING.swap(true, Ordering::AcqRel) {
                continue;
            }
            return;
        }
        let away = AWAY.load(Ordering::Relaxed) || w.battery;
        let step = FEED.lock().map(|mut f| {
            let at = unix();
            let step = f.plan.next(at, away);
            f.step = Some((step, away));
            f.now.empty_at = if let plan::Doing::Draining(eta) = step.doing { Some(at + eta as i64) } else { None };
            f.now.live = step.mode == plan::Mode::Live;
            step
        });
        let Ok(step) = step else { return };
        let failures = FEED.lock().map(|f| f.now.failures).unwrap_or(0);
        // Asked to be live all the time: it is, while somebody's there (and never on battery), whatever the tank's doing.
        let always = w.always && !away && !trying;
        let mode = if always { plan::Mode::Live } else { step.mode };
        if always && let Ok(mut f) = FEED.lock() {
            f.now.live = true;
        }
        if mode != plan::Mode::Live {
            (live_since, live_lost) = (None, 0);
        }
        let live_allowed = no_live_until.is_none_or(|until| Instant::now() >= until);
        let every = match mode {
            // Live only while the server answers (one that's failing is given time, below), and not for ever: a stretch that's
            // gone on too long (unless that's what was asked for), or keeps losing its session, is given up for a while, for
            // a look a minute.
            plan::Mode::Live if !trying && failures < 2 && live_allowed => {
                let since = *live_since.get_or_insert_with(Instant::now);
                // All the time: a whole look now and then as well, for the tanks live doesn't ask for. It's a session of its
                // own, made and gone in a moment; the live one's kept.
                if always && session.is_some() && LAST_TRY.lock().is_ok_and(|l| l.is_none_or(|at| at.elapsed() >= WHOLE_LOOK)) {
                    if let Ok(mut l) = LAST_TRY.lock() {
                        *l = Some(Instant::now());
                    }
                    check();
                }
                if !live(&mut session) {
                    live_lost += 1;
                }
                if live_lost >= LIVE_LOST || (!always && since.elapsed() >= LIVE_MOST) {
                    crate::log(format!("Number One: no more live for {} minutes ({}): a look a minute instead", NO_LIVE.as_secs() / 60, if live_lost >= LIVE_LOST { "its session was lost twice" } else { "it's gone on too long" }));
                    (no_live_until, live_since, live_lost) = (Some(Instant::now() + NO_LIVE), None, 0);
                    if let Some(s) = session.take() {
                        end(&s.id);
                    }
                }
                continue;
            }
            // Trying it out, every few seconds: the file's there to be changed by hand.
            _ if trying => Duration::from_secs(3),
            plan::Mode::Live => Duration::from_secs(60),
            plan::Mode::Every(s) => Duration::from_secs(s.max(1) as u64),
        };
        let every = if trying { every } else { every.max(backoff(failures)) };
        if let Some(s) = session.take() {
            end(&s.id);
        }
        let due = LAST_TRY.lock().map(|l| l.is_none_or(|at| at.elapsed() >= every)).unwrap_or(true);
        if due {
            if let Ok(mut l) = LAST_TRY.lock() {
                *l = Some(Instant::now());
            }
            check();
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}

/// After `n` failed looks in a row (`failed` counts a refusal as three), at least this long before the next: 2, 4, 8, 16, 32
/// minutes, then an hour, and from the ninth six hours. The server's a public one that nobody pays for (Lightstreamer's
/// push.lightstreamer.com, relaying NASA's feed): one that's struggling, or saying no, isn't to be asked again and again by
/// everybody's PimpMyShell at once, and one that's gone for good isn't to be asked every hour for ever.
fn backoff(n: u32) -> Duration {
    match n {
        0 => Duration::ZERO,
        1..=8 => Duration::from_secs(60 * (1u64 << n.min(6)).min(60)),
        _ => Duration::from_secs(6 * 3600),
    }
}

/// Whether it's just been flushed, as of `at`: for a quarter of an hour, while the tank's still nearly empty.
fn flushing(now: &Now, at: i64) -> bool {
    let low = now.reading.as_ref().and_then(|r| r.urine).is_some_and(|v| v < FLUSHED);
    low && now.flushed.is_some_and(|f| at - f < FLUSH_SHOWN)
}

/// How full the tank is, 0 to 1, for the one he carries in the homages: as it was last heard, or as it was in the design.
pub fn tank_of(now: &Now) -> f32 {
    tank_heard(now).map_or(0.29, |v| v / 100.0)
}

/// How full it is in percent, as it was last heard, for what gives the figure: None if it hasn't been.
pub fn tank_heard(now: &Now) -> Option<f32> {
    now.reading.as_ref().and_then(|r| r.urine).map(|v| v.clamp(0.0, 100.0))
}

/// A level, as the HUD says it.
fn percent(level: Option<f32>) -> String {
    level.map_or_else(|| "??".to_string(), |v| format!("{}%", v.round() as i64))
}

/// Which of the other tanks the tour's on.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tank {
    Waste,
    Water,
}

/// The picture, as `now` has it as of `at` (seconds since 1970): on the tour, if it's on.
pub fn scene(now: &Now, tour: Option<Tank>, at: i64) -> Scene {
    use crate::lang::ptv as p;
    let plain = Scene::default();
    if !now.online {
        return Scene { words: p::OFF.t().into(), bar: Some(p::SEE_SETTINGS.t()), ..plain };
    }
    let Some(r) = now.reading.as_ref().filter(|_| now.failures < 3) else {
        // Nothing yet, or nothing for three checks running.
        let last = now.reading.as_ref().and_then(|r| r.urine);
        return Scene { words: if now.failures < 3 { "...".into() } else { "??".into() }, small: last.map(|v| percent(Some(v))), ..plain };
    };
    match tour {
        Some(Tank::Waste) => return Scene { level: r.waste.unwrap_or(0.0), fill: Fill::Waste, words: percent(r.waste), small: Some(p::FLAG_WASTE.t().into()), ..plain },
        Some(Tank::Water) => return Scene { level: r.drinking.unwrap_or(0.0), fill: Fill::Water, words: percent(r.drinking), small: Some(p::FLAG_DRINK.t().into()), ..plain },
        None => {}
    }
    let level = r.urine.unwrap_or(0.0);
    // The signal's lost: the last level stays big on the HUD, grey; LOS is in the box over the sky, and what's under the
    // number (how long it's been gone, a gag) is the main program's to say. It used to be LOS big and the level small, whose %
    // at one dot reads as a colon: "LOS 13:", a countdown.
    if r.signal == Some(false) {
        return Scene { level, words: percent(r.urine), lost: true, ..plain };
    }
    Scene {
        level,
        words: percent(r.urine),
        small: flushing(now, at).then(|| p::FLAG_FLUSH.t().into()),
        bubbles: r.processor == Some(DISTILLING),
        full: level >= NEARLY_FULL,
        ..plain
    }
}

/// Which way the tank last went, as of `at` (seconds since 1970), for the arrow by the main program's number: for three hours after
/// it went; not with the signal lost.
fn trend(now: &Now, at: i64) -> Option<Trend> {
    let lost = now.reading.as_ref().is_some_and(|r| r.signal == Some(false));
    now.moved.filter(|(_, moved)| at - moved < TREND_FOR && !lost).map(|(up, _)| if up { Trend::Up } else { Trend::Down })
}

/// What the main program's picture needs made ready, seen to on a thread of its own: as soon as there's a set on its way here.
pub fn get_ready() {
    if !cfg!(test) {
        skate::making::begin();
    }
}

/// Whether it is.
pub fn is_ready() -> bool {
    skate::making::done().is_none()
}

/// A while in which something else has the channel's picture: PTV's idents, its homages (bumps.rs), and its shows (`SHOWS`). Each
/// frame, `ms` after the last, it draws the whole picture if there's a new one (Some(true)), or has nothing new (Some(false)); or
/// it's over (None), and the tank's back. A frame that has nothing new costs nothing: send as few as what's moving needs.
pub(crate) trait Bump: Send {
    fn frame(&mut self, ms: i64, c: &mut Canvas) -> Option<bool>;

    /// How long after the last frame until the next may be new, in ms, so the set can rest until then: 0, the very next.
    fn due(&self) -> i64 {
        0
    }

    /// Once it's over: how far past its end the frame that found it over was, in ms, for what comes after it in a `Chain` to
    /// start that far in. One that doesn't know is taken to have ended on the frame.
    fn spare(&self) -> i64 {
        0
    }
}

/// Bumps one after another, each starting where the last left off: an ad break, a show with a break in it.
pub(crate) struct Chain {
    parts: std::collections::VecDeque<Box<dyn Bump>>,
    spare: i64,
}

impl Chain {
    pub(crate) fn of(parts: Vec<Box<dyn Bump>>) -> Box<dyn Bump> {
        Box::new(Chain { parts: parts.into(), spare: 0 })
    }
}

impl Bump for Chain {
    fn frame(&mut self, ms: i64, c: &mut Canvas) -> Option<bool> {
        let mut ms = ms;
        loop {
            let part = self.parts.front_mut()?;
            if let Some(drew) = part.frame(ms, c) {
                return Some(drew);
            }
            // Over: the next, from as far into it as this frame went past the end of the last.
            self.spare = part.spare();
            ms = self.spare;
            self.parts.pop_front();
        }
    }

    fn due(&self) -> i64 {
        self.parts.front().map_or(0, |p| p.due())
    }

    fn spare(&self) -> i64 {
        self.spare
    }
}

/// A black picture, held: the beat of nothing between two ads, as a real break has.
pub(crate) struct Black {
    held: i64,
    ms: i64,
    drawn: bool,
}

impl Black {
    pub(crate) fn of(held: i64) -> Box<dyn Bump> {
        Box::new(Black { held, ms: 0, drawn: false })
    }
}

impl Bump for Black {
    fn frame(&mut self, ms: i64, c: &mut Canvas) -> Option<bool> {
        self.ms += ms.max(0);
        if self.ms >= self.held {
            return None;
        }
        if self.drawn {
            return Some(false);
        }
        self.drawn = true;
        c.fill([0, 0, 0]);
        Some(true)
    }

    fn due(&self) -> i64 {
        (self.held - self.ms).max(0)
    }

    fn spare(&self) -> i64 {
        (self.ms - self.held).max(0)
    }
}

/// A card held on black, white letters a line each (look.rs's `slate`): RATED P, ahead of a show.
pub(crate) struct Slate {
    lines: Vec<&'static str>,
    held: i64,
    ms: i64,
    drawn: Option<(usize, usize)>,
}

impl Slate {
    pub(crate) fn of(lines: Vec<&'static str>, held: i64) -> Box<dyn Bump> {
        Box::new(Slate { lines, held, ms: 0, drawn: None })
    }
}

impl Bump for Slate {
    fn frame(&mut self, ms: i64, c: &mut Canvas) -> Option<bool> {
        self.ms += ms.max(0);
        if self.ms >= self.held {
            return None;
        }
        if self.drawn == Some((c.w, c.h)) {
            return Some(false);
        }
        self.drawn = Some((c.w, c.h));
        look::slate(c, &self.lines);
        Some(true)
    }

    fn due(&self) -> i64 {
        (self.held - self.ms).max(0)
    }

    fn spare(&self) -> i64 {
        (self.ms - self.held).max(0)
    }
}

/// How long viewer discretion is up ahead of the late show.
const RATED_MS: i64 = 1_200;

/// The show called `name` as PTV airs it: its open ahead of it (mograph.rs: PTV's bands over whatever was on, a card with its
/// title, and the bands off it into the show), and its rating in the top left over its first seconds, as US networks had a
/// program's rating at its start (it took over from the RATED P card that used to be ahead of the shows). PTV NEWS has its
/// own sting, so the bands alone, and no rating (news is exempt); the flash is urgent, and a break is ads: neither. Ahead of
/// HEADBLADDERS BALL, viewer discretion is advised first, as late-night TV did.
fn rated(name: &str, show: Box<dyn Bump>) -> Box<dyn Bump> {
    use crate::lang::ptv as p;
    if ["news-flash", BREAK].contains(&name) {
        return show;
    }
    let title = match name {
        "news" => None,
        "throne" => Some(throne::title_now().t()),
        "unflushed" => Some(crate::lang::ptv_shows::MYST_TITLE.t()),
        _ => SHOWS.iter().find(|s| s.name == name).map(|s| s.title.t()),
    };
    let title = title.map(full_name);
    let show = mograph::Dressed::open(name, title.as_deref(), show);
    if name == LATE {
        return Chain::of(vec![Slate::of(vec![p::DISCRETION_1.t(), p::DISCRETION_2.t(), p::DISCRETION_3.t(), p::DISCRETION_4.t()], RATED_MS), show]);
    }
    show
}

/// A show's name said whole, where there's room for it (the card's UP NEXT, a show's open, the card's caption): the metal show's,
/// HEADBLADDERS BALL after MTV's Headbangers Ball, is its logo's two words, where a set's 16-letter line has only the first.
pub(crate) fn full_name(line: &str) -> String {
    use crate::lang::ptv_news as n;
    if line == crate::lang::ptv::SHOW_METAL.t() { format!("{} {}", n::METAL_1.t(), n::METAL_2.t()) } else { line.to_string() }
}

/// How long WE'LL BE RIGHT BACK is up.
const RIGHT_BACK_MS: i64 = 2_000;

/// WE'LL BE RIGHT BACK's lines, as the language says it: four, or three and a blank.
pub(crate) fn right_back_lines() -> [&'static str; 4] {
    use crate::lang::ptv as p;
    [p::RIGHT_BACK_1.t(), p::RIGHT_BACK_2.t(), p::RIGHT_BACK_3.t(), p::RIGHT_BACK_4.t()]
}

/// WE'LL BE RIGHT BACK, ahead of whatever interrupts: a freeze frame with the words over it, held for two seconds, then the
/// tape's tracking torn over it for two frames, then what it was in front of. The card is `px` (BGRA, as big as the canvas it
/// was made for), or what `draw` makes at whatever size the canvas is: a show's own last picture, under the words. A canvas
/// it can't be shown on (it was made for another size, and there's nothing to make it again) goes straight on.
pub(crate) struct RightBack {
    px: Vec<u8>,
    draw: Option<Freeze>,
    ms: i64,
    drawn: Option<i64>,
    then: Box<dyn Bump>,
}

/// What makes a WE'LL BE RIGHT BACK card, `w` by `h` (BGRA).
pub(crate) type Freeze = Box<dyn Fn(usize, usize) -> Vec<u8> + Send>;

impl RightBack {
    pub(crate) fn over(px: Vec<u8>, then: Box<dyn Bump>) -> Box<dyn Bump> {
        Box::new(RightBack { px, draw: None, ms: 0, drawn: None, then })
    }

    pub(crate) fn drawn(draw: Freeze, then: Box<dyn Bump>) -> Box<dyn Bump> {
        Box::new(RightBack { px: Vec::new(), draw: Some(draw), ms: 0, drawn: None, then })
    }

    /// Which of its pictures it's on: the card (0), the tape's tracking over it (1 and 2), or done (None).
    fn step(&self) -> Option<i64> {
        if self.ms < RIGHT_BACK_MS {
            Some(0)
        } else {
            let n = (self.ms - RIGHT_BACK_MS) / GLITCH_FRAME_MS;
            (n < 2).then_some(n + 1)
        }
    }
}

impl Bump for RightBack {
    fn frame(&mut self, ms: i64, c: &mut Canvas) -> Option<bool> {
        let before = self.ms;
        self.ms += ms.max(0);
        if self.px.len() != c.px.len()
            && let Some(draw) = &self.draw
        {
            self.px = draw(c.w, c.h);
            self.drawn = None;
        }
        let end = RIGHT_BACK_MS + 2 * GLITCH_FRAME_MS;
        if let Some(step) = self.step().filter(|_| self.px.len() == c.px.len()) {
            if self.drawn == Some(step) {
                return Some(false);
            }
            self.drawn = Some(step);
            if step == 0 {
                c.px.copy_from_slice(&self.px);
            } else {
                look::tracking(c, &self.px, step as u32 - 1);
            }
            return Some(true);
        }
        let given = if before < end { (self.ms - end).max(0) } else { ms };
        self.ms = self.ms.max(end);
        self.then.frame(given, c)
    }

    fn due(&self) -> i64 {
        match self.step() {
            Some(step) if self.drawn != Some(step) => 0,
            Some(0) => RIGHT_BACK_MS - self.ms,
            Some(_) => GLITCH_FRAME_MS - (self.ms - RIGHT_BACK_MS).rem_euclid(GLITCH_FRAME_MS),
            None => self.then.due(),
        }
    }

    fn spare(&self) -> i64 {
        self.then.spare()
    }
}

/// How long from `ms` until the next frame of a picture at `fps`, frame f of which begins at f / `fps` seconds.
pub(crate) fn next_frame(ms: i64, fps: i64) -> i64 {
    let fps = fps.max(1);
    let f = ms.max(0) * fps / 1000;
    up(((f + 1) * 1000) as u64, fps as u64) as i64 - ms.max(0)
}

/// `a / b`, rounded up: a frame's first millisecond.
pub(crate) fn up(a: u64, b: u64) -> u64 {
    a.div_ceil(b.max(1))
}

/// How long a homage's credit is held over its last picture, in ms.
const CREDIT_MS: i64 = 6_000;

/// One of PTV's bumps, playing: 15 frames a second, each drawn when it's due, at whatever size the screen is then. A homage's
/// last picture is then held under its video's credit.
struct Playing {
    kind: bumps::Kind,
    ms: i64,
    /// The frame last drawn, and at what size.
    drawn: Option<(usize, usize, usize)>,
    /// How full the tank he carries is.
    tank: f32,
    /// A homage's credit, and its last picture, to hold.
    credit: Option<Vec<String>>,
    last: Vec<[u8; 3]>,
}

impl Playing {
    fn new(kind: bumps::Kind, tank: f32) -> Playing {
        Playing { kind, ms: 0, drawn: None, tank, credit: kind.is_homage().then(|| ambient::credit(kind)), last: Vec::new() }
    }

    fn put(c: &mut Canvas, picture: &[[u8; 3]]) {
        for (px, rgb) in c.px.as_chunks_mut::<4>().0.iter_mut().zip(picture) {
            *px = [rgb[2], rgb[1], rgb[0], 255];
        }
    }
}

impl Bump for Playing {
    fn frame(&mut self, ms: i64, c: &mut Canvas) -> Option<bool> {
        self.ms += ms;
        let frames = self.kind.frames();
        let f = (self.ms.max(0) * bumps::FPS as i64 / 1000) as usize;
        if f >= frames {
            // Its video's credit, over its last picture, held: one picture, or another if the screen's changed size.
            let lines = self.credit.as_ref()?;
            if self.ms >= frames as i64 * 1000 / bumps::FPS as i64 + CREDIT_MS {
                return None;
            }
            if self.drawn == Some((frames, c.w, c.h)) {
                return Some(false);
            }
            if self.drawn.is_none_or(|(_, w, h)| (w, h) != (c.w, c.h)) || self.last.len() != c.w * c.h {
                self.last = bumps::picture(self.kind, frames - 1, c.w, c.h, self.tank);
            }
            self.drawn = Some((frames, c.w, c.h));
            Self::put(c, &self.last);
            look::credit_over(c, lines);
            return Some(true);
        }
        if self.drawn == Some((f, c.w, c.h)) {
            return Some(false);
        }
        self.drawn = Some((f, c.w, c.h));
        let picture = bumps::picture(self.kind, f, c.w, c.h, self.tank);
        Self::put(c, &picture);
        if f + 1 == frames {
            self.last = picture;
        }
        Some(true)
    }

    fn due(&self) -> i64 {
        let end = up(self.kind.frames() as u64 * 1000, bumps::FPS as u64) as i64;
        if self.ms < end {
            next_frame(self.ms, bumps::FPS as i64)
        } else {
            // The credit's held, and then it's over.
            (end + CREDIT_MS - self.ms).max(0)
        }
    }

    fn spare(&self) -> i64 {
        let end = up(self.kind.frames() as u64 * 1000, bumps::FPS as u64) as i64 + if self.credit.is_some() { CREDIT_MS } else { 0 };
        (self.ms - end).max(0)
    }
}

/// What the tank's just done that PTV breaks in for: somebody went (it rose), or it's been flushed.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Alert {
    Went,
    Flushed,
}

impl Alert {
    /// What the alarm says, in the TV's letters.
    fn words(self) -> &'static str {
        match self {
            Alert::Went => crate::lang::ptv_news::ALERT_WENT.t(),
            Alert::Flushed => crate::lang::ptv_news::ALERT_FLUSHED.t(),
        }
    }
}

/// The alarm, ahead of the news it's for: for a second and a bit the whole picture is hazard stripes, yellow and black, racing
/// across it, with what's happened on a black plate in the middle, its letters going from yellow to white and back. It's
/// there to be seen out of the corner of an eye, on a picture the size of a postage stamp: hard edges, the two colors
/// furthest apart, and all of it moving. Nothing in it is left to chance; and nothing in it changes more than three times a
/// second at any one spot (the stripes pass a spot two and a half times a second, the letters change as often), which is as
/// often as anything on a screen should flash.
struct Alarm {
    words: &'static str,
    ms: i64,
    drawn: Option<i64>,
    then: Box<dyn Bump>,
}

const ALARM_MS: i64 = 1200;
const ALARM_FPS: i64 = 20;
const HAZARD: [u8; 3] = [255, 212, 0];

/// The alarm's frame `f`, for a picture `w` by `h`.
fn alarm(words: &str, f: i64, w: usize, h: usize) -> bumps::Rows {
    let d = bumps::Sc::new(w, h).dot;
    let (w, h) = (w as i64, h as i64);
    let black = [0, 0, 0];
    // The stripes: at 45 degrees, a quarter of the picture's height each, on by a quarter of one a frame.
    let stripe = (h / 4).max(4 * d);
    let on = f * stripe / 4;
    let mut rows = bumps::Rows { px: vec![black; (w * h) as usize], w, h };
    // On the feed, its edges smooth, as a graphics package's were at 480 lines: the stripes, the plate's corners and its rule.
    if fine::fine() {
        let (wide, tall) = ((fine::width(words, d) + 6 * d).min(w), 11 * d);
        let (left, top) = ((w - wide) / 2, (h - tall) / 2);
        let (s, half) = (stripe as f32, stripe as f32 / 2.0);
        let b = [left as f32, top as f32, (left + wide) as f32, (top + tall) as f32];
        let r = d as f32 * 0.8;
        for y in 0..h {
            for x in 0..w {
                let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                // Across the stripes, from the middle of a yellow one: smooth where it meets the black.
                let v = fx + fy + on as f32 - half + s;
                let c = v - (v / (2.0 * s)).floor() * 2.0 * s - s;
                let yellow = ((half - c.abs()) * std::f32::consts::FRAC_1_SQRT_2 + 0.5).clamp(0.0, 1.0);
                let mut col = if yellow >= 1.0 {
                    HAZARD
                } else if yellow <= 0.0 {
                    black
                } else {
                    pms_draw::solid::mix(black, HAZARD, yellow)
                };
                if (left - 1..=left + wide).contains(&x) && (top - 1..=top + tall).contains(&y) {
                    let sd = reel::sd_box(fx, fy, b, r);
                    col = pms_draw::solid::mix(pms_draw::solid::mix(col, HAZARD, (0.5 - sd).clamp(0.0, 1.0)), black, (0.5 - (sd + d as f32)).clamp(0.0, 1.0));
                }
                rows.px[(y * w + x) as usize] = col;
            }
        }
        rows.text(words, top + 3 * d, if (f / 4) % 2 == 0 { HAZARD } else { [255, 255, 255] }, d, None, None);
        return rows;
    }
    for y in 0..h {
        for x in 0..w {
            if (x + y + on).div_euclid(stripe).rem_euclid(2) == 0 {
                rows.set(x, y, HAZARD);
            }
        }
    }
    // The plate: black, ruled in yellow, as wide as its words want; they're yellow, then white, four frames each.
    let wide = (fine::width(words, d) + 6 * d).min(w);
    let (tall, left) = (11 * d, (w - wide) / 2);
    let top = (h - tall) / 2;
    for y in top..top + tall {
        for x in left..left + wide {
            let rule = y < top + d || y >= top + tall - d || x < left + d || x >= left + wide - d;
            rows.set(x, y, if rule { HAZARD } else { black });
        }
    }
    rows.text(words, top + 3 * d, if (f / 4) % 2 == 0 { HAZARD } else { [255, 255, 255] }, d, None, None);
    rows
}

impl Bump for Alarm {
    fn frame(&mut self, ms: i64, c: &mut Canvas) -> Option<bool> {
        let before = self.ms;
        self.ms += ms.max(0);
        if self.ms < ALARM_MS {
            let f = self.ms * ALARM_FPS / 1000;
            if self.drawn == Some(f) {
                return Some(false);
            }
            self.drawn = Some(f);
            let rows = alarm(self.words, f, c.w.max(1), c.h.max(1));
            for (px, rgb) in c.px.as_chunks_mut::<4>().0.iter_mut().zip(rows.px) {
                *px = [rgb[2], rgb[1], rgb[0], 255];
            }
            return Some(true);
        }
        let given = if before < ALARM_MS { self.ms - ALARM_MS } else { ms };
        self.then.frame(given, c)
    }

    fn due(&self) -> i64 {
        if self.ms < ALARM_MS { next_frame(self.ms, ALARM_FPS) } else { self.then.due() }
    }

    fn spare(&self) -> i64 {
        self.then.spare()
    }
}

/// Going into a bump: the main program's last picture, its tape's tracking gone for two frames; then the bump.
struct Glitch {
    still: Vec<u8>,
    ms: i64,
    drawn: Option<i64>,
    then: Box<dyn Bump>,
}

const GLITCH_FRAME_MS: i64 = 67;

impl Bump for Glitch {
    fn frame(&mut self, ms: i64, c: &mut Canvas) -> Option<bool> {
        let before = self.ms;
        self.ms += ms;
        if self.ms < 2 * GLITCH_FRAME_MS && self.still.len() == c.px.len() {
            let n = self.ms / GLITCH_FRAME_MS;
            if self.drawn == Some(n) {
                return Some(false);
            }
            self.drawn = Some(n);
            look::tracking(c, &self.still, n as u32);
            return Some(true);
        }
        let given = if before < 2 * GLITCH_FRAME_MS { (self.ms - 2 * GLITCH_FRAME_MS).max(0) } else { ms };
        self.then.frame(given, c)
    }

    fn due(&self) -> i64 {
        if self.ms < 2 * GLITCH_FRAME_MS { GLITCH_FRAME_MS - self.ms.rem_euclid(GLITCH_FRAME_MS) } else { self.then.due() }
    }

    fn spare(&self) -> i64 {
        self.then.spare()
    }
}

/// How often the bumps come, as the settings say: "often" (the usual: the whole clock, something every five minutes or so, the
/// shows and the ad breaks with it), "quarterly" (one on each quarter hour: the hour's homage and the idents, nothing else; it
/// was "hourly", the homage alone, until 0.1.11) or "off".
pub const BUMPS: [&str; 3] = ["often", "quarterly", "off"];

/// A hash of `k`, for dealing the bumps: the same every time.
fn hash(k: &[i64]) -> u32 {
    let mut h: u32 = 2_166_136_261;
    for v in k {
        for b in v.to_le_bytes() {
            h = (h ^ u32::from(b)).wrapping_mul(16_777_619);
        }
    }
    h ^= h >> 15;
    h.wrapping_mul(0x2C1B_3C6D) ^ (h >> 12)
}

/// Which of `n` things is the `turn`th on `day`: each round of them in an order of its own, the day's and the round's, so that
/// none comes again until all have been. `deck` keeps one kind of turn from another.
fn deal_of(n: usize, day: i64, turn: i64, deck: i64) -> usize {
    let len = n.max(1) as i64;
    let (round, at) = (turn.div_euclid(len), turn.rem_euclid(len));
    let mut order: Vec<(u32, usize)> = (0..n.max(1)).map(|i| (hash(&[day, round, deck, i as i64]), i)).collect();
    order.sort_unstable();
    order[at as usize].1
}

/// The `turn`th of `kinds` on `day`, as `deal_of` deals them.
pub fn deal(kinds: &[bumps::Kind], day: i64, turn: i64, deck: i64) -> bumps::Kind {
    kinds[deal_of(kinds.len(), day, turn, deck).min(kinds.len().saturating_sub(1))]
}

// --- The programming clock ------------------------------------------------------------------------------------------------------

/// What a slot of PTV's hour plays.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Prog {
    /// A homage, and its credit after it.
    Homage,
    Ident,
    /// One of `SHOWS`, by its name.
    Show(&'static str),
    /// The feature: late at night `LATE`, otherwise one of `FEATURES`, dealt.
    Feature,
}

/// PTV's hour, UTC (the station's clock, `When::now`): what plays when, in seconds into the hour. The hour's homage and the idents are what "quarterly" keeps. And an ad
/// break (`BREAK`) at every junction there's room for: a minute before each show and the feature, and between what's left, but
/// not in the five minutes from the feature to the :30 ident, which would crowd them; each over well before the next is
/// announced.
pub const CLOCK: [(i64, Prog); 13] = [
    (0, Prog::Homage),
    (6 * 60, Prog::Show(BREAK)),
    (7 * 60, Prog::Show("news")),
    (11 * 60, Prog::Show(BREAK)),
    (15 * 60, Prog::Ident),
    (24 * 60, Prog::Show(BREAK)),
    (25 * 60, Prog::Feature),
    (30 * 60, Prog::Ident),
    (36 * 60, Prog::Show(BREAK)),
    (37 * 60, Prog::Show("news")),
    (41 * 60, Prog::Show(BREAK)),
    (45 * 60, Prog::Ident),
    (52 * 60, Prog::Show(BREAK)),
];
/// The ad break's name, in `SHOWS`.
const BREAK: &str = "break";
/// The feature at :25: from 22:00 to 02:00 UTC (the station's night) the metal show, otherwise one of these, dealt round by the day and the hour.
const LATE: &str = "metal";
const LATE_FROM: i64 = 22;
const LATE_TO: i64 = 2;
const FEATURES: [&str; 3] = ["throne", "crib", "unflushed"];

/// A show of PTV's: its name (for `pms bump` and the clock), what it's called on screen (`UP NEXT`), and what plays it, if it's
/// been made: a show is a `Bump`, made from how it is now when it starts.
pub(crate) struct Show {
    pub name: &'static str,
    pub title: crate::lang::ptv::Id,
    pub play: Option<Play>,
}

/// What starts a show: from how it is now, the show, playing.
pub(crate) type Play = fn(&Now) -> Box<dyn Bump>;

/// Every show the clock names. One that isn't made yet (`play: None`) is left out wherever it's due, as if its slot weren't there;
/// putting one on the air is its line here: `play: Some(news::news)`, for a `fn news(now: &Now) -> Box<dyn Bump>`.
pub(crate) const SHOWS: [Show; 7] = [
    Show { name: "news", title: crate::lang::ptv::SHOW_NEWS, play: Some(news::news) },
    Show { name: "metal", title: crate::lang::ptv::SHOW_METAL, play: Some(metal::metal) },
    Show { name: "throne", title: crate::lang::ptv::SHOW_THRONE, play: Some(throne::throne) },
    Show { name: "crib", title: crate::lang::ptv::SHOW_CRIB, play: Some(crib::crib) },
    // Not on the clock: it breaks in when the tank goes up.
    Show { name: "news-flash", title: crate::lang::ptv::SHOW_NEWS, play: Some(news::news_flash) },
    // A word from our sponsors: two ads (ads.rs). UP NEXT says so.
    Show { name: BREAK, title: crate::lang::ptv::SHOW_BREAK, play: Some(ads::pod) },
    // The true-mystery show, a feature (unflushed.rs).
    Show { name: "unflushed", title: crate::lang::ptv::SHOW_UNFLUSHED, play: Some(unflushed::unflushed) },
];

/// Whether the ads inside the shows play: as the bumps come, only "often".
pub(crate) fn ads_on() -> bool {
    WANTED.lock().is_ok_and(|w| w.bumps == 0)
}

/// The show called `name`, as it'd start now: None if there's none, or it isn't made yet.
pub(crate) fn show(name: &str, now: &Now) -> Option<Box<dyn Bump>> {
    SHOWS.iter().find(|s| s.name == name)?.play.map(|play| play(now))
}

/// Which of `SHOWS` is called `name` (or `show-<name>`), if it's made.
fn on_air(name: &str) -> Option<usize> {
    let name = name.strip_prefix("show-").unwrap_or(name);
    SHOWS.iter().position(|s| s.name == name && s.play.is_some())
}

/// What's due, or asked for: one of the bumps, or one of `SHOWS`, by its place there.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Due {
    Bump(bumps::Kind),
    Show(usize),
}

impl Due {
    pub fn name(self) -> &'static str {
        match self {
            Due::Bump(kind) => kind.name(),
            Due::Show(i) => SHOWS.get(i).map_or("?", |s| s.name),
        }
    }

    /// What `UP NEXT` calls it.
    fn title(self) -> &'static str {
        use crate::lang::ptv as p;
        match self {
            Due::Bump(kind) if kind.is_homage() => p::SHOW_HOMAGE.t(),
            Due::Bump(_) => p::SHOW_IDENT.t(),
            Due::Show(i) => SHOWS.get(i).map_or("", |s| s.title.t()),
        }
    }
}

/// The feature at :25, the `hour`th of `day`.
fn feature(day: i64, hour: i64) -> &'static str {
    if !(LATE_TO..LATE_FROM).contains(&hour) { LATE } else { FEATURES[deal_of(FEATURES.len(), day, hour, 6)] }
}

/// What slot `i` of `CLOCK` plays, in the `hour`th hour of `day`; `often` as the settings say (which of `BUMPS`): all of it, the
/// quarter hours' (the homage and the idents), or nothing. None for a show that isn't made yet.
fn programme(i: usize, day: i64, hour: i64, often: usize) -> Option<Due> {
    use bumps::Kind;
    match CLOCK.get(i)?.1 {
        _ if often >= 2 => None,
        Prog::Homage => Some(Due::Bump(deal(&Kind::HOMAGES, day, hour, 1))),
        Prog::Ident => {
            let n = CLOCK[..i].iter().filter(|(_, p)| *p == Prog::Ident).count() as i64;
            Some(Due::Bump(deal(&Kind::IDENTS, day, hour * 3 + n, 2)))
        }
        _ if often != 0 => None,
        Prog::Show(name) => on_air(name).map(Due::Show),
        Prog::Feature => on_air(feature(day, hour)).map(Due::Show),
    }
}

/// When it is, for the bumps: today (days since 1970, here), the hour and how many seconds into it, how often the settings say
/// (which of `BUMPS`), whether anybody'd see one (switched on, not on battery, somebody at the PC), and the last time somebody came
/// back to it after a while away (how many times, and when, in ms since 1970).
#[derive(Clone, Copy, Debug)]
pub struct When {
    pub day: i64,
    pub hour: i64,
    pub second: i64,
    pub often: usize,
    pub seen: bool,
    pub back: (u64, u64),
    pub now_ms: u64,
}

/// How far into its slot a bump may start: one that's missed is skipped, not saved up.
const SLOT_GRACE: i64 = 60;
/// How long before a slot `UP NEXT` says what's coming.
const NEXT_UP: i64 = 30;
/// How soon after somebody's back, and after a flush, theirs may start.
const BACK_GRACE: u64 = 30_000;
const FLUSH_GRACE: i64 = 60;
/// How long after a bump one that comes of something happening (somebody back, a flush, the showroom) may start: not one on top
/// of another. The clock's aren't held back.
const BETWEEN: u64 = 120_000;
/// Somebody who hasn't touched the PC for this long is away, and coming back is worth a bump. Whether anybody's there to see the
/// channel at all is the TVs' (money's `here`, the same ten minutes, and the Media Pimper's card): a viewer who sits watching
/// without touching the mouse is still watching.
const AWAY_MS: u64 = 10 * 60_000;

/// Whether nobody may be watching (money's `here`), whether they're away, how many times somebody's come back after being away,
/// and when.
static IDLE: AtomicBool = AtomicBool::new(false);
static AWAY: AtomicBool = AtomicBool::new(false);
static BACK: AtomicU64 = AtomicU64::new(0);
static BACK_AT: AtomicU64 = AtomicU64::new(0);
/// The showroom's been shown, on first tuning in, this run.
static SHOWROOM: AtomicBool = AtomicBool::new(false);
/// Bumps asked for by hand, in order.
static ASKED: AtomicU64 = AtomicU64::new(0);

/// How long since anybody touched the keyboard or mouse.
pub fn idle() -> std::time::Duration {
    std::time::Duration::from_millis(idle_ms())
}

/// The same, in ms.
fn idle_ms() -> u64 {
    use windows::Win32::System::SystemInformation::GetTickCount;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    let mut info = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    if !unsafe { GetLastInputInfo(&mut info) }.as_bool() {
        return 0;
    }
    u64::from(unsafe { GetTickCount() }.wrapping_sub(info.dwTime))
}

/// Whether somebody'd see what PTV plays, for its bumps and its skater (`When::seen`): it's switched on, and a Media Pimper card's
/// up (whoever has it up is watching, on battery or not), or somebody may be at the PC (`here`) and it isn't on battery.
fn seen(on: bool, battery: bool, here: bool, card: bool) -> bool {
    on && (card || (here && !battery))
}

/// Whether anybody's at the PC, and whether they've just come back: every second or so.
fn presence() {
    // Trying it out (`PMS_ISS_HERE`): somebody's taken to be at the PC, whatever the keyboard and the mouse say.
    let idle = if std::env::var_os("PMS_ISS_HERE").is_some() { 0 } else { idle_ms() };
    IDLE.store(!crate::money::here(), Ordering::Relaxed);
    if idle >= AWAY_MS {
        AWAY.store(true, Ordering::Relaxed);
    } else if idle < 3000 && AWAY.swap(false, Ordering::Relaxed) {
        BACK_AT.store(pms_screen::now_ms(), Ordering::Relaxed);
        BACK.fetch_add(1, Ordering::Relaxed);
    }
}

#[cfg(test)]
thread_local! {
    /// For a test: when it's taken to be, in place of the PC's clock, so that what the shows deal by the day (episodes, ads,
    /// segments) is the same whatever day the test runs on.
    pub(crate) static TEST_NOW: std::cell::Cell<Option<When>> = const { std::cell::Cell::new(None) };
    /// The same for the station's clock (seconds since 1970), which the news and the shows read the readings' ages by.
    pub(crate) static TEST_UNIX: std::cell::Cell<Option<i64>> = const { std::cell::Cell::new(None) };
}

impl When {
    /// Now, on the station's clock: UTC, as the ISS keeps it (the crew's day, and PTV's schedule and every time of day it shows,
    /// go by it, wherever the PC is).
    pub fn now() -> When {
        #[cfg(test)]
        if let Some(at) = TEST_NOW.with(std::cell::Cell::get) {
            return at;
        }
        let t = unsafe { windows::Win32::System::SystemInformation::GetSystemTime() };
        let day = tlcp::days(i64::from(t.wYear), i64::from(t.wMonth), i64::from(t.wDay));
        let w = WANTED.lock().map(|w| *w).unwrap_or(QUIET);
        When {
            day,
            hour: i64::from(t.wHour),
            second: i64::from(t.wMinute) * 60 + i64::from(t.wSecond),
            often: w.bumps,
            seen: seen(switched_on(), w.battery, !IDLE.load(Ordering::Relaxed), crate::tv::card_up()),
            back: (BACK.load(Ordering::Relaxed), BACK_AT.load(Ordering::Relaxed)),
            now_ms: pms_screen::now_ms(),
        }
    }

    /// Seconds into the day, UTC.
    fn clock(&self) -> i64 {
        self.hour * 3600 + self.second
    }

    /// Which of `CLOCK`'s slots it's in.
    fn slot(&self) -> usize {
        CLOCK.iter().rposition(|(at, _)| *at <= self.second).unwrap_or(0)
    }

    /// The next slot that plays something `keep` takes, within `within` seconds: how long until it, and what. As the settings have
    /// it.
    fn next(&self, within: i64, keep: impl Fn(Due) -> bool) -> Option<(i64, Due)> {
        (1..=CLOCK.len()).find_map(|ahead| {
            let at = self.slot() + ahead;
            let (i, hours) = (at % CLOCK.len(), (at / CLOCK.len()) as i64);
            let until = CLOCK[i].0 + hours * 3600 - self.second;
            let hour = self.hour + hours;
            let (day, hour) = (self.day + hour.div_euclid(24), hour.rem_euclid(24));
            if until > within || self.often >= 2 {
                return None;
            }
            programme(i, day, hour, self.often).filter(|due| keep(*due)).map(|due| (until, due))
        })
    }
}

/// `pms bump [<name>|next] [<tv>]`: one of the bumps or shows (or the next of them all), now, on the TV called `tv`, or on every TV
/// the settings have. Each goes to Number One's channel for it, and stays there after.
pub fn bump_now(which: Option<&str>, tv: Option<&str>) -> Result<String, String> {
    let code = match which {
        None | Some("next") => pms_screen::BUMP_ANY,
        Some(name) => match (bumps::Kind::from_name(name), on_air(name)) {
            (Some(kind), _) => pms_screen::BUMP + kind.index() as u32,
            (None, Some(i)) => pms_screen::BUMP + SHOW_CODES + i as u32,
            (None, None) => {
                let names: Vec<&str> = bumps::Kind::ALL.iter().map(|k| k.name()).chain(SHOWS.iter().filter(|s| s.play.is_some()).map(|s| s.name)).collect();
                let soon: Vec<&str> = SHOWS.iter().filter(|s| s.play.is_none()).map(|s| s.name).collect();
                return Err(if soon.contains(&name.strip_prefix("show-").unwrap_or(name)) { format!("{name} isn't on the air yet") } else { format!("no bump or show called {name}: {} (and soon {})", names.join(", "), soon.join(", ")) });
            }
        },
    };
    let sets: Vec<String> = match tv {
        Some(tv) => vec![tv.to_string()],
        None => crate::config::load(&crate::config::default_path())
            .map(|c| c.meters.into_iter().filter(|m| m.style == crate::config::Style::Screen && m.set.as_deref() != Some("twatch")).map(|m| m.label).collect())
            .unwrap_or_else(|_| vec!["TV".to_string()]),
    };
    let mut told = Vec::new();
    for set in &sets {
        if let Ok(screen) = pms_screen::Screen::open(set) {
            screen.tune(code);
            told.push(set.as_str());
        }
    }
    if told.is_empty() {
        return Err(format!("no TV to show it on (looked for {}): is the daemon running?", sets.join(", ")));
    }
    Ok(format!("PTV's on {}", told.join(", ")))
}

/// Asked for as a channel, past `pms_screen::BUMP`: a show from here on, by its place in `SHOWS`.
const SHOW_CODES: u32 = 0x100;

/// Whether the card's key for global illumination's been pressed since the daemon last asked: the settings get it (daemon.rs's
/// `do_what_the_tvs_asked`).
static GI_ASKED: AtomicBool = AtomicBool::new(false);

/// One of Number One's card's keys for the park's sky and light: global illumination switched, in the settings; or the DEBOOG
/// keys' fake Sun (moon.rs's `sun_key`).
pub fn sky_key(key: pms_screen::SkyKey) {
    if key == pms_screen::SkyKey::Gi {
        GI_ASKED.store(true, Ordering::Release);
    } else {
        moon::sun_key(key, pms_screen::now_ms() as i64);
    }
}

/// Whether global illumination's been asked to be switched, once.
pub fn take_gi_asked() -> bool {
    GI_ASKED.swap(false, Ordering::AcqRel)
}

/// Whether the settings have global illumination on.
pub fn gi() -> bool {
    WANTED.lock().is_ok_and(|w| w.gi)
}

/// One of Number One's card's keys for the skate park, pressed (skate/control.rs).
pub fn skate_control(key: pms_screen::Control) {
    skate::control::press(key);
}

/// The Media Pimper's picture dragged, or its wheel turned (pms-screen's `take_look`): the skate park's free camera looks round, or
/// its flying one flies.
pub fn skate_look(by: [i32; 5]) {
    skate::control::look(by);
}

/// What to play when one's asked for by hand (a remote's key, `pms bump`), as `which` (the tune's code, past `pms_screen::BUMP`)
/// says: a bump by its place in `bumps::Kind::ALL`, a show past `SHOW_CODES`; or anything else, the next of everything there is.
pub fn asked_for(which: u32) -> Due {
    if let Some(kind) = bumps::Kind::ALL.get(which as usize) {
        return Due::Bump(*kind);
    }
    if let Some(i) = which.checked_sub(SHOW_CODES).map(|i| i as usize).filter(|i| SHOWS.get(*i).is_some_and(|s| s.play.is_some())) {
        return Due::Show(i);
    }
    let shows: Vec<usize> = (0..SHOWS.len()).filter(|i| SHOWS[*i].play.is_some()).collect();
    let day = (pms_screen::now_ms() / 86_400_000) as i64;
    let n = deal_of(bumps::Kind::ALL.len() + shows.len(), day, ASKED.fetch_add(1, Ordering::Relaxed) as i64, 9);
    bumps::Kind::ALL.get(n).map_or_else(|| Due::Show(shows[n - bumps::Kind::ALL.len()]), |k| Due::Bump(*k))
}

/// How long after a rise its news flash breaks in (the drop's fallen in by then), how long it may wait for somebody to see it,
/// and how long till another rise gets one.
const FLASH_AFTER: i64 = 3_000;
const FLASH_STALE: i64 = 60_000;
const FLASH_EVERY: i64 = 15 * 60_000;
/// How long the heavy rotation's credit is up over the main program, and how long the stand-by card when the signal goes.
const ROTATION_MS: i64 = 6_000;
const STAND_BY_MS: i64 = 20_000;
/// How long the technical difficulties slide is the whole picture when the signal goes, before the stand-by.
const SLIDE_MS: i64 = 4_000;
/// The longest the mystery ship's visit goes on, in seconds: its lower third's up only if UP NEXT won't need the bottom left
/// before it's over.
const CAPTION_SPAN: i64 = 7;
/// A reading younger than this is live; older, a tape delay.
const FRESH: i64 = 20 * 60;

/// The channel on one set: what it last showed, and what's moving on it.
#[derive(Default)]
pub struct NumberOne {
    /// The last picture sent, at its size, and whether the channel's number was over it; and its pixels, for a glitch.
    shown: Option<(Scene, usize, usize, bool)>,
    still: Vec<u8>,
    /// The tank's new values, as far as it's shown them, and the level it last saw.
    seen: Option<u64>,
    level: Option<f32>,
    /// How long a new value's been rippling through the graphics, and the bug's been down the drain with a flush (`RIPPLE_MS`,
    /// `WHIRL_MS`); when a drop last fell into the sight glass (the tank went up), in ms since 1970.
    ripple: Option<i64>,
    whirl: Option<i64>,
    dropped: Option<i64>,
    /// The flush it's shown.
    flush_seen: Option<i64>,
    /// The tour: which tank, and how much longer.
    tour: Option<(Tank, i64)>,
    /// Since the last frame of what's moving.
    since: i64,
    bump: Option<Box<dyn Bump>>,
    /// What's playing, or last played.
    playing: Option<Due>,
    /// The slot of the clock whose bump it's had its chance at (day, hour, slot), the last coming back it's seen, and the flush it's
    /// bumped.
    slot: Option<(i64, i64, usize)>,
    back: Option<u64>,
    flush_bumped: Option<i64>,
    /// When the tank's last rise is due its news flash (news.rs), once the drop's fallen in, in ms since 1970; and the rise.
    flash_at: Option<(i64, Rise)>,
    /// What the next bump played is the news of, if it's the tank's news: it gets the alarm first.
    alert: Option<Alert>,
    /// The next bump played is the showroom's welcome, on tuning in: nothing's being interrupted, so no WE'LL BE RIGHT BACK.
    welcome: bool,
    /// When its last bump ended, in ms since 1970: those that come of something happening wait a while after another.
    ended: Option<u64>,
    /// Since when (ms since 1970) the heavy rotation's credit has been up, and the signal's been lost.
    rotation: Option<i64>,
    lost_since: Option<i64>,
    /// Till when something else last had the bottom left (the credit, the stand-by), ms since 1970: the bug only calls UP NEXT
    /// if the corner was its own when the half minute began.
    taken: Option<i64>,
    /// When the bug drops back into its corner after a bump (ms since 1970), and whether it comes up out of the drain instead,
    /// after a toilet.
    home: Option<(i64, bool)>,
    /// Since when (ms since 1970) it's shown the park being made ready, if it is.
    making: Option<i64>,
    /// A picture being made, before it's known to be a new one.
    scratch: Vec<u8>,
    /// How long, as of the last frame, until there may be something new (`due`).
    due: i64,
    /// For its feed (feed.rs): the scene of the main program's last picture, which a bump may come in over; how many bumps it's
    /// started, what the one playing was made of (with its twin), how far into it it is (ms), and the size it's drawn at; and the
    /// set's clock at its last frame (ms since 1970), for what drifts on the card.
    still_of: Option<look::Scene>,
    clock: i64,
    serial: u64,
    recipe: Option<std::sync::Arc<feed::Recipe>>,
    bump_ms: i64,
    bump_size: (usize, usize),
    /// The skater (skate/): whether the set's pictures go straight to the taskbar on the graphics card, where he steps faster;
    /// when the tank was last flushed as this set saw it (ms since 1970), for him to answer; and his moment as last shown, held
    /// while nobody's there to see him move.
    straight: bool,
    flushed_at: Option<i64>,
    skater: skate::Moment,
    /// How far into the clock's bump that's due it is, in ms, on a set that's just tuned in after it began (`bump_due`): it's joined
    /// there, as a set that stayed on the channel shows it. And whether it's just been tuned in (`restart`), for that.
    late: i64,
    tuned_in: bool,
    /// The last picture of what PTV played (BGRA, the set's size), and when it ended (ms since 1970): the main program comes back
    /// pushed in over it by PTV's bands (mograph.rs).
    left: Vec<u8>,
    back_in: Option<i64>,
}

/// How long after the last thing PTV played on a set the skater taps his board, with nothing on since: eight minutes.
const BORED_MS: i64 = 8 * 60_000;

/// How often the skater's picture steps on a set, in the sets' sixtieths: while he's up to something and at rest, where its pictures
/// go straight to the taskbar on the graphics card (15 a second, the bumps' own rate, and 5); and where each is a frame of XAML for
/// the whole taskbar (5 and 2 and a half). Each rest's step is one of the others' too.
const SKATE_STEPS: [(i64, i64); 2] = [(12, 24), (4, 12)];

/// The first ms of the sets' `k`th sixtieth (since 1970), which a set woken on its ticks looks at.
fn sixtieth_ms(k: i64) -> i64 {
    (k * 1000 + 59).div_euclid(60)
}

impl NumberOne {
    /// Whether its pictures go straight to the taskbar on the graphics card (pms-draw's straight.rs), where a frame costs Explorer nothing:
    /// the skater steps 15 times a second in a move there, and 5 where each one's a frame of XAML for the whole taskbar.
    pub fn set_straight(&mut self, straight: bool) {
        self.straight = straight;
    }

    /// How far apart the skater's picture steps in the sets' `k`th sixtieth, in those, as he was when it last did: wide apart at rest at his
    /// spot, and close the rest of the time, or while the camera's on something else that moves.
    fn skate_step(&self, k: i64) -> i64 {
        let (moving, resting) = SKATE_STEPS[usize::from(self.straight)];
        // (By the resting steps, so that a set that rests and one that doesn't change over at the same one.)
        if self.skater.resting() && !skate::elsewhere(sixtieth_ms(k - k.rem_euclid(resting))) { resting } else { moving }
    }

    /// The skater's moment as a set shows it at `at_ms` (ms since 1970): his last step's, and never one before what it's shown.
    fn skate_shown(&self, at_ms: i64) -> i64 {
        let k = (at_ms * 60).div_euclid(1000);
        let ms = sixtieth_ms(k - k.rem_euclid(self.skate_step(k)));
        if (0..1000).contains(&(self.skater.ms - ms)) { self.skater.ms } else { ms }
    }

    /// How long from `at_ms` until his next step, in ms: to that sixtieth's own moment, short of the whole ms a set's tick is rounded
    /// up to, so that a set resting this long wakes on that tick and not the one after (`pms_screen::tick`).
    fn skate_due(&self, at_ms: i64) -> i64 {
        let k = (at_ms * 60).div_euclid(1000);
        let step = self.skate_step(k);
        (((k - k.rem_euclid(step) + step) * 1000).div_euclid(60) - at_ms).max(1)
    }

    /// The skater's part of `scene` at `at_ms`: his moment, stepped as often as he moves and held where it was while nobody's
    /// there to see; what he's to answer (a rise, a flush, for a quarter of a minute after); and the session's score.
    fn skating(&mut self, scene: &Scene, at_ms: i64, when: &When) -> skate::Moment {
        let live = when.seen && scene.slide.is_none() && scene.stand_by.is_none();
        if !live && self.skater.ms != 0 {
            return self.skater.held();
        }
        let ms = self.skate_shown(at_ms);
        // As of his own moment, not the set's: it comes and goes on one of his steps, whenever the set looks.
        let lately = |t: Option<i64>| t.filter(|t| (0..15_000).contains(&(ms - t)));
        // Left alone: eight minutes after the last thing PTV played on this set, his board's tapped.
        let bored = lately(self.ended.map(|e| e as i64 + BORED_MS));
        let ask = skate::Ask { mood: skate::mood(scene), went: lately(self.dropped), flush: lately(self.flushed_at), bored, over: lately(passes::next().map(|p| p.begins * 1000)), ..skate::Ask::default() };
        self.skater = skate::Moment::live(ms, ask, self.flush_seen, ambient::season(when.day));
        if live { self.skater.clone() } else { self.skater.held() }
    }

    /// Tuned in: what the clock's playing is joined where it's got to (`bump_due`).
    pub fn restart(&mut self) {
        *self = NumberOne { tuned_in: true, ..NumberOne::default() };
    }

    /// What it's showing, for its feed to show the same: the bump that's playing and how far into it it is, or the main program's
    /// scene; none before its first picture.
    pub(crate) fn feed_moment(&self) -> Option<feed::Moment> {
        match (&self.bump, &self.recipe) {
            (Some(_), Some(recipe)) => Some(feed::Moment::Bump { serial: self.serial, recipe: recipe.clone(), ms: self.bump_ms, set: self.bump_size }),
            (Some(_), None) => None,
            (None, _) => self.shown.as_ref().map(|(scene, ..)| feed::Moment::Main(Box::new(scene.clone()), self.clock - self.clock.rem_euclid(feed::DRIFT_MS))),
        }
    }

    /// How long until its feed moves next, in ms: as the set does, and on the main program, the card's next step of what drifts
    /// on it (glow.rs). Only while a card's up does the set look in this often.
    pub(crate) fn feed_due(&self) -> i64 {
        if self.bump.is_none() && self.shown.is_some() { self.due.min(feed::DRIFT_MS - self.clock.rem_euclid(feed::DRIFT_MS)) } else { self.due }
    }

    /// A click: the next of the station's other tanks, and back.
    pub fn tour(&mut self) {
        self.tour = match self.tour {
            None => Some((Tank::Waste, TOUR_MS)),
            Some((Tank::Waste, _)) => Some((Tank::Water, TOUR_MS)),
            Some((Tank::Water, _)) => None,
        };
    }

    pub fn touring(&self) -> Option<Tank> {
        self.tour.map(|t| t.0)
    }

    /// Plays `due` now, whatever was on, as `now` has it: WE'LL BE RIGHT BACK over the last picture, frozen, then the tape's
    /// tracking torn over that, then it. Not the card ahead of the tank's own news (the alarm's ahead of that: urgent news doesn't
    /// say it'll be right back, and the tracking's over the picture as it was), and neither, on a set just tuned in, when
    /// there's no picture yet or it's the showroom's welcome.
    pub fn play(&mut self, due: Due, now: &Now) {
        let bump: Option<Box<dyn Bump>> = match due {
            Due::Bump(kind) => Some(Box::new(Playing::new(kind, tank_of(now)))),
            Due::Show(i) => SHOWS.get(i).and_then(|s| show(s.name, now).map(|b| rated(s.name, b))),
        };
        let Some(bump) = bump else { return };
        self.playing = Some(due);
        self.home = None;
        let alert = self.alert.take();
        let welcome = std::mem::take(&mut self.welcome);
        // The tank's news has the alarm ahead of it.
        let bump: Box<dyn Bump> = match alert {
            Some(alert) => Box::new(Alarm { words: alert.words(), ms: 0, drawn: None, then: bump }),
            None => bump,
        };
        // What its feed's twin is made of: the same, coming in over the same.
        // An ad break's the one just dealt on this thread, if it is one.
        let dealt = matches!(due, Due::Show(i) if SHOWS.get(i).is_some_and(|s| s.name == BREAK)).then(ads::last_dealt).flatten();
        let recipe = |front: feed::Front| feed::Recipe { due, now: now.clone(), alert, front, twin: std::sync::Mutex::new(None), dealt };
        self.serial += 1;
        self.bump_ms = 0;
        if self.still.is_empty() {
            self.bump = Some(bump);
            self.keep_recipe(recipe(feed::Front::Nothing));
            return;
        }
        let still = std::mem::take(&mut self.still);
        let card = if alert.is_none() && !welcome { self.right_back() } else { None };
        let front = match &card {
            Some((_, frozen)) => feed::Front::RightBack(frozen.clone()),
            None => self.still_of.clone().map_or(feed::Front::Nothing, feed::Front::Glitch),
        };
        self.bump = Some(match card {
            Some((px, _)) => RightBack::over(px, bump),
            None => Box::new(Glitch { still, ms: 0, drawn: None, then: bump }),
        });
        self.keep_recipe(recipe(front));
    }

    /// Keeps what the bump that's starting was made of, for its feed, with its twin of what's played made now, as the set's was
    /// made, from the same moment: the card may open while it plays.
    fn keep_recipe(&mut self, recipe: feed::Recipe) {
        if let Some(twin) = recipe.played()
            && let Ok(mut made) = recipe.twin.lock()
        {
            *made = Some(twin);
        }
        self.recipe = Some(std::sync::Arc::new(recipe));
    }

    /// WE'LL BE RIGHT BACK over the main program's last picture, frozen, the skater in the middle of whatever he was doing, at
    /// its size (BGRA); and the scene that's frozen, for its feed to freeze the same. Its lower third and credit, and his HUD
    /// (the tank's number, the score, the trick: the words are set where they are, on a set and on the card), are dropped so the
    /// words read; the LIVE box stays (frozen, and LIVE), and so do the bug and the card's bottom line, nothing on it lit. None
    /// with nothing shown to freeze.
    fn right_back(&self) -> Option<(Vec<u8>, Scene)> {
        let (scene, w, h, _) = self.shown.as_ref()?;
        let s = Scene { skate: skate::Moment { bare: true, ..scene.skate.held() }, slide: None, ..scene.uncaptioned() };
        let mut px = vec![0u8; w * h * 4];
        let mut c = Canvas { w: *w, h: *h, px: &mut px };
        look::draw(&mut c, &s);
        look::right_back(&mut c, &right_back_lines());
        Some((px, s))
    }

    /// Whether a bump's playing.
    pub fn bumping(&self) -> bool {
        self.bump.is_some()
    }

    /// The tank's just gone up, and the set's cut to the channel for it from another (Smart-o-Matic): PTV NEWS breaks in at once,
    /// with no drop to wait for, as that fell in while the set was elsewhere.
    pub fn break_in(&mut self, rise: Rise) {
        let Some(i) = on_air("news-flash") else { return };
        aired(rise);
        self.alert = Some(Alert::Went);
        self.play(Due::Show(i), &now());
    }

    /// Whether a news flash is due or playing: Smart-o-Matic doesn't leave in the middle of the news.
    pub fn flashing(&self) -> bool {
        self.flash_at.is_some() || (self.bump.is_some() && self.playing.is_some() && self.playing == on_air("news-flash").map(Due::Show))
    }

    /// What's due, as of `when`, if anything: the clock's, by its slots; an ident when somebody's back after ten minutes or more
    /// away; a homage on a toilet when the station flushes; and the showroom when the channel's first tuned to, each run. Only if
    /// somebody'd see it, and as often as the settings say (quarterly: only the homage and the idents on the quarter hours). Each in its first minute or not
    /// at all.
    fn bump_due(&mut self, now: &Now, when: &When, at: i64) -> Option<Due> {
        use bumps::Kind;
        // What's happened while it couldn't be shown isn't saved up for when it can.
        let back = self.back.replace(when.back.0);
        let i = when.slot();
        let slot = (when.day, when.hour, i);
        let new_slot = self.slot != Some(slot);
        let tuned_in = std::mem::take(&mut self.tuned_in) && self.slot.is_none();
        self.slot = Some(slot);
        let flushed = now.flushed.filter(|f| at - f < FLUSH_GRACE && self.flush_bumped != Some(*f));
        if let Some(f) = flushed {
            self.flush_bumped = Some(f);
        }
        if !when.seen {
            // Nobody's there to see it: whatever the clock has on, a set will join it where it's got to when somebody's back, as one
            // just tuned in does (the daemon started while they were away, or they were away while it played).
            self.slot = None;
            self.tuned_in = true;
            return None;
        }
        if when.often >= 2 {
            return None;
        }
        // The tank just went up: PTV NEWS breaks in, a few seconds after the drop's fallen in, at most once in a while. A rise that
        // nobody saw in time is old news.
        if let Some((t, rise)) = self.flash_at.filter(|(t, _)| when.now_ms as i64 >= *t) {
            self.flash_at = None;
            if (when.now_ms as i64) - t < FLASH_STALE && let Some(i) = on_air("news-flash") {
                aired(rise);
                self.alert = Some(Alert::Went);
                return Some(Due::Show(i));
            }
        }
        let often = when.often == 0;
        // The clock's runs on the wall clock, watched or not: a set that's just tuned in after its slot began joins it where it's
        // got to (`late`), and only has the main program if it's over by then. Not an ad break after its first minute: which break
        // it is goes by that minute (ads.rs's `pod_turn`), and it's over by then or nearly.
        let into = when.second - CLOCK[i].0;
        if new_slot
            && (into < SLOT_GRACE || (tuned_in && CLOCK[i].1 != Prog::Show(BREAK)))
            && let Some(due) = programme(i, when.day, when.hour, when.often)
        {
            // A set that stayed had WE'LL BE RIGHT BACK and the tape's tracking in front of it first (`play`).
            self.late = if tuned_in { (into * 1000 + (when.now_ms % 1000) as i64 - (RIGHT_BACK_MS + 2 * GLITCH_FRAME_MS)).max(0) } else { 0 };
            // Somebody who's just back still has their ident, after what's joined (or at once, if that's over already). And what's
            // joined comes in as it does on a set just tuned in: straight in, no WE'LL BE RIGHT BACK over the last picture (`play`),
            // whose time `late` has already taken off.
            if tuned_in {
                self.back = back;
                self.still.clear();
            }
            return Some(due);
        }
        // The flush is what the channel's for: its alarm and its homage don't wait their turn behind whatever's just played.
        if often && let Some(f) = flushed {
            self.alert = Some(Alert::Flushed);
            return Some(Due::Bump(deal(&Kind::TOILETS, when.day, f, 4)));
        }
        if !often || self.ended.is_some_and(|e| when.now_ms.saturating_sub(e) < BETWEEN) {
            return None;
        }
        if back.is_some_and(|b| b != when.back.0) && when.now_ms.saturating_sub(when.back.1) < BACK_GRACE {
            return Some(Due::Bump(deal(&Kind::IDENTS, when.day, when.back.0 as i64, 3)));
        }
        if !SHOWROOM.swap(true, Ordering::Relaxed) {
            self.welcome = true;
            return Some(Due::Bump(Kind::Showroom));
        }
        None
    }

    /// The next frame into `c`, if there's anything new, `dt` ms after the last. `watched`: past the run through the channels,
    /// where a bump may start.
    pub(crate) fn frame(&mut self, dt: i64, c: &mut Canvas, number_up: bool, watched: bool) -> bool {
        let when = When::now();
        self.frame_as(dt, c, number_up, &now(), when.now_ms as i64, &when, watched)
    }

    /// How long until it may have something new, in ms, as of the last frame (0: the very next): so a set can rest until then.
    pub fn due(&self) -> i64 {
        self.due
    }

    #[allow(clippy::too_many_arguments)]
    fn frame_as(&mut self, dt: i64, c: &mut Canvas, number_up: bool, now: &Now, at_ms: i64, when: &When, watched: bool) -> bool {
        let drew = self.draw_as(dt, c, number_up, now, at_ms, when, watched);
        self.due = self.due_after(at_ms, when);
        self.clock = at_ms;
        drew
    }

    /// How long from `at_ms` until there may be something new, after a frame: a bump's next frame; the next step of what's moving,
    /// on the main program; the next beat or pass, if they're shown; the credit's next page and the stand-by's end; and at the
    /// latest the next second, which is all the rest goes by.
    fn due_after(&self, at_ms: i64, when: &When) -> i64 {
        if let Some(bump) = &self.bump {
            return bump.due();
        }
        if self.shown.is_none() {
            return 0;
        }
        let mut due = 1000 - at_ms.rem_euclid(1000);
        if self.ripple.is_some() || self.whirl.is_some() {
            due = due.min(ANIMATED_MS - self.since);
        }
        let mood = self.mood(self.level.unwrap_or(0.0), when);
        if let Some((_, left)) = self.tour {
            due = due.min(left);
        }
        let dropping = self.dropped.map_or(i64::MAX, |d| at_ms - d);
        if (0..6 * ambient::DROP_STAGE_MS).contains(&dropping) {
            due = due.min(ambient::DROP_STAGE_MS - dropping % ambient::DROP_STAGE_MS);
        }
        // The skater's next step, while he's seen: he's the main program, not a bump, so the bumps switched off don't stop him. Not
        // while the stand-by card's up: he's under it.
        let standing_by = self.shown.as_ref().is_some_and(|(s, ..)| s.stand_by.is_some());
        if self.shown.as_ref().is_some_and(|(s, ..)| s.making.is_some()) {
            return due.min(look::MAKING_MS - at_ms.rem_euclid(look::MAKING_MS));
        }
        if when.seen && !standing_by {
            due = due.min(self.skate_due(at_ms));
        }
        if when.seen && when.often < 2 {
            due = due.min(ambient::due(at_ms, mood));
            // The LIVE dot blinks while the ISS goes over.
            if ambient::moment(at_ms, mood).pass.is_some() {
                due = due.min(500 - at_ms.rem_euclid(500));
            }
            // The bug calling UP NEXT, a frame every 100 ms; and coming back after a bump.
            if let Some((until, _)) = when.next(NEXT_UP, |_| true)
                && let Some(since) = call_since(until, at_ms).filter(|since| *since < i64::from(look::CALL_FRAMES - 1) * look::CALL_MS)
            {
                due = due.min(look::CALL_MS - since % look::CALL_MS);
            }
            // PTV's bands pushing the main program in after a bump: their next step.
            if let Some(next) = self.back_in.and_then(|b| mograph::push_next(b, at_ms)) {
                // To that sixtieth's own moment, short of the whole ms a set's tick is rounded up to, as the skater's steps are.
                due = due.min(((next * 1000).div_euclid(60) - at_ms).max(1));
            }
            if let Some((from, _)) = self.home {
                let age = at_ms - from;
                if let Some(left) = if age < 0 { Some(-age) } else { look::BACK_MS.iter().find(|end| age < **end).map(|end| end - age) } {
                    due = due.min(left);
                }
            }
        }
        if let Some(on) = self.rotation.map(|from| at_ms - from).filter(|on| (0..ROTATION_MS).contains(on)) {
            due = due.min(ROTATION_MS / 2 - on % (ROTATION_MS / 2));
        }
        // The technical difficulties slide's end, and the stand-by's.
        if let Some(left) = self.lost_since.into_iter().flat_map(|l| [l + SLIDE_MS, l + STAND_BY_MS]).map(|end| end - at_ms).find(|left| *left > 0) {
            due = due.min(left);
        }
        // A flash that's due but nobody's there to see is looked at again each second, with the rest.
        if let Some(left) = self.flash_at.map(|(t, _)| t - when.now_ms as i64).filter(|left| *left > 0) {
            due = due.min(left);
        }
        due.max(0)
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_as(&mut self, dt: i64, c: &mut Canvas, number_up: bool, now: &Now, at_ms: i64, when: &When, watched: bool) -> bool {
        let at = at_ms.div_euclid(1000);
        let mut since_bump = dt;
        // A bump of the clock's joined where it's got to (`late`), which may be over already: then it was never on this set.
        let mut joined = None;
        if self.bump.is_none()
            && watched
            && let Some(due) = self.bump_due(now, when, at)
        {
            self.play(due, now);
            // It starts now, from its first frame, however long ago the set last looked; or where the clock has it, joined.
            since_bump = std::mem::take(&mut self.late);
            if since_bump > 0 {
                joined = Some(due);
            } else {
                crate::log(format!("Number One: PTV plays {}", due.name()));
            }
        }
        if let Some(bump) = &mut self.bump {
            self.bump_ms += since_bump;
            self.bump_size = (c.w, c.h);
            match bump.frame(since_bump, c) {
                Some(drew) => {
                    if let Some(due) = joined {
                        crate::log(format!("Number One: PTV joins {} {} s in", due.name(), since_bump / 1000));
                    }
                    self.shown = None;
                    if drew {
                        self.left.clear();
                        self.left.extend_from_slice(c.px);
                    }
                    return drew;
                }
                None if joined.is_some() => {
                    self.bump = None;
                    self.recipe = None;
                    self.playing = None;
                }
                None => {
                    self.bump = None;
                    self.recipe = None;
                    self.ended = Some(when.now_ms);
                    // Back to the main program behind PTV's bands, from what it last showed, while somebody's there to see it.
                    self.back_in = (when.seen && when.often < 2 && self.left.len() == c.px.len()).then_some(at_ms);
                    // Back from a show, or now and then an ident: the heavy rotation's credit. A homage has had its own.
                    let drain = matches!(self.playing, Some(Due::Bump(kind)) if bumps::Kind::TOILETS.contains(&kind));
                    let credited = match self.playing.take() {
                        Some(Due::Show(_)) => true,
                        Some(Due::Bump(kind)) => !kind.is_homage() && hash(&[at, 36]).is_multiple_of(2),
                        None => false,
                    };
                    self.rotation = (credited && when.seen && when.often < 2).then_some(at_ms);
                    // And the bug drops back into its corner: once PTV's bands have gone by, or as the credit goes.
                    let pushed = if self.back_in.is_some() { mograph::PUSH_MS } else { 0 };
                    self.home = Some((self.rotation.map_or(at_ms + pushed, |from| from + ROTATION_MS), drain));
                }
            }
        }
        // A new value: it ripples through the graphics, and a drop falls into the sight glass, if it rose. Not the one there was on
        // tuning in.
        let level = now.reading.as_ref().and_then(|r| r.urine);
        if self.seen != Some(now.seq) {
            if self.seen.is_some() {
                // From now, not from the last frame, which for a set that was resting is a while ago: the step below makes it 0.
                self.ripple = Some(-dt);
                if level.zip(self.level).is_some_and(|(new, old)| new > old) && now.unpretended != Some(now.seq) {
                    self.dropped = Some(at_ms);
                    // If it's news (Flashes, which every set shares, say whether), a few seconds on.
                    if let Some(rise) = now.flashes.due.filter(|r| r.seq == now.seq) {
                        self.flash_at = Some((at_ms + FLASH_AFTER, rise));
                    }
                }
            }
            self.seen = Some(now.seq);
            self.level = level;
        }
        let flushed = now.flushed.filter(|_| flushing(now, at));
        if flushed.is_some() && self.flush_seen != flushed {
            self.flush_seen = flushed;
            self.whirl = Some(-dt);
            self.flushed_at = Some(at_ms);
        }
        let step = |t: Option<i64>, end: i64| t.map(|t| t + dt).filter(|t| *t < end);
        let moving = self.ripple.is_some() || self.whirl.is_some();
        self.ripple = step(self.ripple, RIPPLE_MS);
        self.whirl = step(self.whirl, WHIRL_MS);
        if let Some((tank, left)) = self.tour {
            self.tour = (left > dt).then_some((tank, left - dt)).or_else(|| (tank == Tank::Waste).then_some((Tank::Water, TOUR_MS)));
        }
        self.since += dt;
        if moving && self.since < ANIMATED_MS && self.shown.is_some() {
            return false;
        }
        let mut scene = scene(now, self.touring(), at);
        self.dress(&mut scene, now, at_ms, when, watched);
        // The park, still being made ready where this is the first that's shown of it: how that's getting on meanwhile, never the
        // static held (skate/making.rs).
        let whole = scene.slide.is_some() || scene.stand_by.is_some();
        let mut making = if whole { None } else { skate::making::done() };
        if let Some(from) = self.making {
            // Once it's been seen, it's there long enough to be read.
            making = making.or((0..MAKING_LEAST).contains(&(at_ms - from)).then_some(100));
        }
        self.making = making.and(self.making.or(Some(at_ms)));
        scene.making = making.map(|done| look::Making { done, step: at_ms.div_euclid(look::MAKING_MS) });
        if scene.making.is_none() {
            scene.skate = self.skating(&scene, at_ms, when);
            scene.working = if when.seen && !whole { skate::gi::working() } else { None };
        }
        scene.wipe = self.back_in.and_then(|b| mograph::push_step_on(b, at_ms));
        if scene.wipe.is_none() {
            self.back_in = None;
        }
        let key = (scene, c.w, c.h, number_up);
        if self.shown.as_ref() == Some(&key) {
            return false;
        }
        // What only the Media Pimper's card has room for (the bottom line) changing is no picture for a set: its scene's kept, for
        // the card.
        if let Some((shown, w, h, up)) = &mut self.shown
            && (*w, *h, *up) == (c.w, c.h, number_up)
            && shown.same_on_a_set(&key.0)
        {
            *shown = key.0;
            self.still_of = Some(shown.clone());
            return false;
        }
        self.since = 0;
        let size = self.shown.as_ref().is_some_and(|(_, w, h, up)| (*w, *h, *up) == (c.w, c.h, number_up));
        self.scratch.resize(c.px.len(), 0);
        look::draw(&mut Canvas { w: c.w, h: c.h, px: &mut self.scratch }, &key.0);
        if let Some(step) = key.0.wipe
            && self.left.len() == self.scratch.len()
        {
            mograph::push(&mut Canvas { w: c.w, h: c.h, px: &mut self.scratch }, &self.left, mograph::push_at(step, 0.0), mograph::LIGHT);
        }
        self.shown = Some(key);
        // Another scene that looks as the last did (the bug walked off a small picture, say) isn't another picture.
        if size && self.scratch == self.still {
            return false;
        }
        c.px.copy_from_slice(&self.scratch);
        std::mem::swap(&mut self.still, &mut self.scratch);
        self.still_of = self.shown.as_ref().map(|(scene, ..)| scene.clone());
        true
    }

    /// What the channel's beats go by (ambient.rs), with the tank `level` full, as of `when`: and whether the signal's lost.
    fn mood(&self, level: f32, when: &When) -> ambient::Mood {
        ambient::Mood { level, late: !(LATE_TO..LATE_FROM).contains(&when.hour), lost: self.lost_since.is_some() }
    }

    /// Whether a lower third of the main program's own, whose beat began at `began` (ms since 1970), may have the bottom left as of
    /// `at_ms`: it was free when the beat began (no credit, no stand-by, the bug not dropping back in after a bump), and UP NEXT won't
    /// need it before the beat's over. The same as the bug's call into UP NEXT asks.
    fn corner_free(&self, began: i64, at_ms: i64, when: &When, watched: bool) -> bool {
        let soon = if watched && when.seen { when.next(NEXT_UP + CAPTION_SPAN, |_| true) } else { None };
        // The slot's time in ms: `until` is whole seconds from this one.
        let up_next = soon.map(|(until, _)| at_ms.div_euclid(1000) * 1000 + (until - NEXT_UP) * 1000);
        self.taken.is_none_or(|t| t <= began) && self.home.is_none_or(|(from, _)| from + look::BACK_MS[2] <= began) && up_next.is_none_or(|t| t >= began + CAPTION_SPAN * 1000)
    }

    /// The main program as a TV show: what's live, the lower thirds and what's next, the credits, and what moves now and then
    /// (ambient.rs), over the plain picture.
    fn dress(&mut self, s: &mut Scene, now: &Now, at_ms: i64, when: &When, watched: bool) {
        use crate::lang::ptv as p;
        let at = at_ms.div_euclid(1000);
        let Some(r) = now.reading.as_ref().filter(|_| now.online && now.failures < 3) else {
            self.lost_since = None;
            return;
        };
        let lost = r.signal == Some(false);
        if !lost {
            self.lost_since = None;
        } else if self.lost_since.is_none() {
            self.lost_since = Some(at_ms);
        }
        let fresh = now.live || (now.failures == 0 && now.checked.is_some_and(|c| at - c < FRESH));
        let level = r.urine.unwrap_or(0.0);
        let lively = when.seen && when.often < 2;
        let mood = self.mood(level, when);
        let m = if lively { ambient::moment(at_ms, mood) } else { ambient::Moment::default() };
        // Lost: under the last level, how long it's been gone and a gag, by turns, as of whatever picture's sent (never a reason to
        // send one); and its first seconds, while somebody's there, the technical difficulties slide.
        if let Some(l) = self.lost_since {
            s.aside = look::Aside(Some(los_line(l, at_ms)));
            if lively && at_ms - l < SLIDE_MS {
                s.slide = Some([p::STANDBY_1.t().into(), p::STANDBY_2.t().into()]);
            } else {
                s.stand_by = Some([p::STANDBY_1.t().into(), p::STANDBY_2.t().into(), p::STAND_BY.t().into()]);
            }
        }
        let blink = self.ripple.is_some() || self.whirl.is_some() || m.pass.is_some();
        s.onair = Some(if lost {
            OnAir { words: p::LOS.t().into(), tone: Tone::Lost, dot: false }
        } else if fresh {
            OnAir { words: p::LIVE.t().into(), tone: Tone::Live, dot: !blink || (at_ms / 500) % 2 == 0 }
        } else {
            OnAir { words: p::DELAY.t().into(), tone: Tone::Delay, dot: false }
        });
        // The station's other readings, for the bottom line where there's room for it (the Media Pimper's card): as they're said, a
        // minute at a time.
        s.stats = look::Stats {
            waste: r.waste.map(|v| v.round() as i64),
            drink: r.drinking.map(|v| v.round() as i64),
            processor: r.processor.filter(|state| ambient::processor_word(*state).is_some()).zip(r.processor_at).map(|(state, since)| (state, look::Span::of(at - since))),
            signal: r.signal,
            flush: match now.empty_at.filter(|e| *e > at) {
                Some(empty) => Some(look::Flush::Empty((when.clock() + empty - at).div_euclid(60))),
                None => now.flushed.map(|f| if at - f < FLUSH_SHOWN { look::Flush::Now } else { look::Flush::Ago(look::Span::of(at - f)) }),
            },
            miles: crate::shop::your_miles().map(|n| n / 100 * 100),
            clock: Some(when.clock().div_euclid(60)),
            spot: None,
        };
        if self.tour.is_some() {
            return;
        }
        // The main program's own: the news's and the ads' pictures of it have no arrow.
        s.trend = trend(now, at);
        s.crossed = level >= ambient::BURSTING_AT && !lost;
        s.pass = m.pass;
        s.ufo = m.ufo;
        s.drop = self.dropped.map(|d| (at_ms - d) / ambient::DROP_STAGE_MS).filter(|st| *st < 6).map(|st| st as u8);
        // The bottom left: the credit, the stand-by, what's next, a lower third; or the bug.
        if let Some(from) = self.rotation.filter(|from| at_ms - from < ROTATION_MS) {
            self.taken = Some(from + ROTATION_MS);
            s.credit = Some(ambient::rotation(r.urine, (2 * (at_ms - from) / ROTATION_MS) as usize));
            return;
        }
        self.rotation = None;
        if let Some(l) = self.lost_since.filter(|l| at_ms - l < STAND_BY_MS) {
            self.taken = Some(l + STAND_BY_MS);
            s.lower = Some(Card { kicker: None, line: p::STAND_BY.t().into(), bug: false });
            return;
        }
        let next = if watched && when.seen { when.next(NEXT_UP, |_| true) } else { None };
        if let Some((until, due)) = next {
            let card = Card { kicker: Some(p::UP_NEXT.t().into()), line: due.title().into(), bug: true };
            // The bug calls it, in its first second or so; if the corner was its own when the half minute began, nothing else in
            // it, and somebody's there. Otherwise it's the card, cut to.
            if let Some(since) = call_since(until, at_ms).filter(|since| lively && *since < i64::from(look::CALL_FRAMES - 1) * look::CALL_MS) {
                let began = at_ms - since;
                let then = ambient::moment(began, mood);
                if self.taken.is_none_or(|t| t <= began) && then.lower.is_none() && then.caption.is_none() {
                    s.call = Some((since / look::CALL_MS) as u8);
                }
            }
            s.lower = Some(card);
            return;
        }
        if let Some((k, page)) = m.lower {
            // What's on next, but for the idents: a programme, not a station's own five seconds.
            let coming = when.next(3600, |due| !matches!(due, Due::Bump(kind) if !kind.is_homage())).map(|(until, due)| (when.clock() + until, due.title().to_string()));
            let mut cards = ambient::cards(now, at, when.clock(), fresh, coming);
            if let Some(begins) = moon::eclipse_ahead(at).filter(|_| cards.len() > 2) {
                cards.insert(1, (ambient::eclipse_card(when.clock() + begins - at), None));
            }
            if !cards.is_empty() {
                // And on the bottom line, where it's drawn, the reading it says is lit.
                let (card, stat) = cards[(k as usize * 2 + page) % cards.len()].clone();
                s.lower = Some(card);
                s.stats.spot = stat;
                return;
            }
        }
        // The mystery ship's own lower third, and the mug's while he drinks it, and his wave's (as of the step of his that's shown): if
        // the corner's free for it, as the bug's call has it.
        let his = match () {
            () if !lively => None,
            () if let Some((into, all)) = moon::watching(at_ms) => (into > 5.0).then_some((ambient::Caption::Eclipse(all), at_ms)),
            () if self.skater.waving() => Some((ambient::Caption::Wave, at_ms)),
            () if self.skater.brewing() => Some((ambient::Caption::Brew, at_ms)),
            () => None,
        };
        if let Some((caption, _)) = m.caption.filter(|(c, _)| *c == ambient::Caption::Ufo).or(his).filter(|(_, began)| self.corner_free(*began, at_ms, when, watched)) {
            s.lower = Some(Card { kicker: None, line: caption.line().into(), bug: false });
            return;
        }
        // The bug has the corner: dressed for the day; its moves, now and then, but a drip with the signal lost; its P filling as
        // the tank goes up, and down the drain with a flush, in the pictures those send anyway; and back after a bump.
        s.bug.season = ambient::season(when.day);
        if lively {
            s.bug.mv = m.bug.filter(|(mv, _)| !lost || *mv == look::Move::Drip);
        }
        if let (Some(dropped), Some(_)) = (self.dropped, self.ripple)
            && (0..RIPPLE_MS).contains(&(at_ms - dropped))
        {
            s.bug.rise = Some((((at_ms - dropped) / ambient::DROP_STAGE_MS + 1) as u8).min(look::fill_rows(level)));
        }
        if let Some(whirl) = self.whirl {
            s.bug.flush = Some(look::flushing(whirl));
        }
        if let Some((from, drain)) = self.home {
            match at_ms - from {
                age if age >= look::BACK_MS[2] => self.home = None,
                age if age >= 0 && lively => s.bug.back = Some((look::BACK_MS.iter().position(|end| age < *end).unwrap_or(2) as u8, drain)),
                _ => {}
            }
        }
    }
}

/// The gags under the last level while the signal's lost, nine letters at most: the HUD's small line, at one dot.
const LOS_GAGS: [crate::lang::ptv::Id; 8] = {
    use crate::lang::ptv as p;
    [p::LOS_BRB, p::LOS_AFK, p::LOS_LAG, p::LOS_PING, p::LOS_HELLO, p::LOS_PAUSED, p::LOS_DISC, p::LOS_BARS]
};

/// The line under the last level as of `at_ms`, with the signal lost since `since` (ms since 1970): ten seconds of how long it's
/// been gone (m:ss, then minutes and hours past ten), then ten of a gag, the gags dealt round without repeats from when it went.
/// It changes only with pictures that are sent anyway, so it may as well count the seconds. The level, small, was taken for a
/// countdown: here's a real one.
fn los_line(since: i64, at_ms: i64) -> String {
    use crate::lang::ptv as p;
    let gone = (at_ms - since).max(0) / 1000;
    let turn = gone / 10;
    if turn % 2 == 0 {
        let time = if gone < 600 { format!("{}:{:02}", gone / 60, gone % 60) } else { ambient::span(gone) };
        p::LOS_FOR.with(&[("time", &time)])
    } else {
        LOS_GAGS[deal_of(LOS_GAGS.len(), since, turn / 2, 42)].t().into()
    }
}

/// How far into the half minute of UP NEXT it is, in ms, `until` seconds before the slot (as `When::next` says it) and at `at_ms`:
/// the seconds here and in UTC are the same seconds, as time zones are whole minutes. None outside it.
fn call_since(until: i64, at_ms: i64) -> Option<i64> {
    (0..=NEXT_UP).contains(&until).then(|| (NEXT_UP - until) * 1000 + at_ms.rem_euclid(1000))
}

/// How long ago `then` was, or for how long, in words: minutes, or hours.
fn ago(seconds: i64) -> String {
    let minutes = (seconds.max(0) + 30) / 60;
    if minutes < 90 { t::MINUTES.with(&[("n", &minutes.max(1))]) } else { t::HOURS.with(&[("n", &((minutes + 30) / 60))]) }
}

/// Why there's no newer reading, for the card: the feed's gone quiet, or it hasn't been reached for a while.
fn why_nothing(now: &Now) -> Option<String> {
    if now.silent && (now.reading.is_none() || now.failures >= 3) {
        return Some(t::NO_FEED.t().into());
    }
    (now.failures >= 3).then(|| t::NO_ANSWER.with(&[("n", &now.failures)]))
}

/// What the TV's remote says of it, a line each: for its card beside the remote, in the screen's `info`, each line begun `iss\t`.
pub fn remote_lines(touring: Option<Tank>) -> String {
    let now = now();
    let at = unix();
    let mut lines: Vec<String> = Vec::new();
    if !now.online {
        lines.push(t::OFF.t().into());
    } else {
        match now.reading.as_ref() {
            None if now.failures == 0 => lines.push(t::TUNING.t().into()),
            None => {}
            Some(r) => {
                let level = r.urine.map(|v| v.round() as i64);
                lines.push(match level {
                    Some(v) if r.urine.unwrap_or(0.0) >= NEARLY_FULL => t::TANK_FULL.with(&[("level", &v)]),
                    Some(v) => t::TANK.with(&[("level", &v)]),
                    None => t::TANK_UNKNOWN.t().into(),
                });
                if flushing(&now, at) {
                    lines.push(t::FLUSHED.t().into());
                }
                let state = match r.processor {
                    Some(DISTILLING) => Some(t::DISTILLING),
                    Some(2) => Some(t::STOPPED),
                    Some(4) => Some(t::SHUT_DOWN),
                    Some(8) => Some(t::MAINTENANCE),
                    Some(32) => Some(t::STANDBY),
                    Some(64) => Some(t::IDLE),
                    Some(128) => Some(t::STARTING),
                    _ => None,
                };
                if let Some(state) = state {
                    lines.push(state.with(&[("time", &r.processor_at.map_or_else(|| "?".to_string(), |since| ago(at - since)))]));
                }
                if r.signal == Some(false) {
                    lines.push(t::SIGNAL_LOST.t().into());
                }
                lines.push(t::WATER.with(&[("waste", &percent(r.waste)), ("drinking", &percent(r.drinking))]));
            }
        }
        lines.extend(why_nothing(&now));
        if let Some(checked) = now.checked {
            lines.push(if at - checked < 45 { t::CHECKED_NOW.t().into() } else { t::CHECKED.with(&[("time", &ago(at - checked))]) });
        }
        // What the schedule's doing now.
        if let Some((step, away)) = FEED.lock().ok().and_then(|f| f.step) {
            let minutes = |s: i64| ((s + 30) / 60).max(1);
            lines.push(match (step.doing, step.mode) {
                (_, plan::Mode::Live) => t::SCHED_LIVE.t().into(),
                (plan::Doing::Draining(eta), plan::Mode::Every(s)) => t::SCHED_DRAINING.with(&[("time", &ago(eta as i64)), ("n", &minutes(s))]),
                (plan::Doing::Filling, plan::Mode::Every(s)) => t::SCHED_FILLING.with(&[("n", &minutes(s))]),
            });
            if away {
                lines.push(t::SCHED_AWAY.t().into());
            }
        }
        lines.push(match touring {
            Some(Tank::Waste) => t::TOUR_WASTE.t().into(),
            Some(Tank::Water) => t::TOUR_WATER.t().into(),
            None => t::TOUR.t().into(),
        });
    }
    // How the skate park's seen, as the card's keys have it; and the fake Sun, while it's on.
    lines.push(skate::control::said());
    if let Some((high, speed, frozen)) = moon::fake_said(pms_screen::now_ms() as i64) {
        let speed = if frozen { t::FAKE_SUN_FROZEN.t().to_string() } else { t::FAKE_SUN_SPEED.with(&[("n", &(speed as u64))]) };
        lines.push(t::FAKE_SUN.with(&[("high", &format!("{high:.0}")), ("speed", &speed)]));
    }
    lines.push(t::CREDIT.t().into());
    // And what the card's switches say, each on a line of its own kind (the card's keys show them, not its lines).
    let on = |b: bool| if b { "on" } else { "off" };
    let mut said: String = lines.iter().map(|l| format!("iss\t{}\n", l.replace(['\t', '\n'], " "))).collect();
    said += &format!("iss_gi\t{}\niss_sun\t{}\niss_gi_said\t{}\n", on(gi()), on(moon::faked()), gi_said(gi()));
    said
}

/// What the card says under its key for global illumination: what's going on with the skate park's light, and where it was worked
/// out (on the graphics card, or the processor).
fn gi_said(on: bool) -> String {
    use skate::gi::{Doing, Made};
    if !on {
        return t::GI_SAID_OFF.t().into();
    }
    let place = |card: bool| if card { t::GI_CARD.t() } else { t::GI_PROCESSOR.t() };
    match skate::gi::state() {
        (Doing::Waiting, _) => t::GI_SAID_WAITING.t().into(),
        (Doing::OnCard, _) => t::GI_SAID_BAKING.with(&[("where", &place(true))]),
        (Doing::OnProcessor, _) => t::GI_SAID_BAKING.with(&[("where", &place(false))]),
        (Doing::Nothing, Some((Made::Kept, _, _))) => t::GI_SAID_KEPT.t().into(),
        (Doing::Nothing, Some((how, took, since))) => {
            let took = took.as_secs_f64();
            let took = if took < 0.1 { format!("{took:.2}") } else { format!("{took:.1}") };
            t::GI_SAID_DONE.with(&[("time", &ago(since.as_secs() as i64)), ("where", &place(how == Made::Card)), ("took", &took)])
        }
        (Doing::Nothing, None) => t::GI_SAID_NONE.t().into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Reading {
        let subs = tlcp::subscriptions(false);
        let mut known = tlcp::Known::default();
        read(tlcp::FIXTURE, &subs, &mut known).unwrap();
        reading(&known, 1_795_000_000)
    }

    fn feed() -> Feed {
        Feed { now: Now { online: true, ..Now::default() }, plan: plan::Plan::new(), step: None, news: false, went: None, went_told: None, pretended: None }
    }

    /// Nobody about: no bumps, and nothing moving but what the data says.
    fn quiet(at_ms: i64) -> When {
        When { day: 20_000, hour: 3, second: 100, often: 0, seen: false, back: (0, 0), now_ms: at_ms as u64 }
    }

    fn homage(due: Option<Due>) -> bool {
        matches!(due, Some(Due::Bump(kind)) if kind.is_homage())
    }

    fn ident(due: Option<Due>) -> bool {
        matches!(due, Some(Due::Bump(kind)) if !kind.is_homage())
    }

    #[test]
    fn a_failing_server_is_given_longer_and_longer_and_one_that_says_no_longer_still() {
        let mins = |n| backoff(n).as_secs() / 60;
        assert_eq!(backoff(0), Duration::ZERO);
        assert_eq!((1..=8).map(mins).collect::<Vec<_>>(), [2, 4, 8, 16, 32, 60, 60, 60]);
        assert_eq!((mins(9), mins(1000)), (360, 360), "gone for good: four times a day, not every hour for ever");
        // The pictures PTV's cards show are put where the TAP looks for them, under the names it looks for.
        assert_eq!(crate::tray::PTV_ART.map(|(name, _)| name), pms_tap::SCENE_ART);
        assert!(crate::tray::PTV_ART.iter().all(|(_, png)| png.starts_with(b"\x89PNG")));
        // Somebody going is to be told (a notification, if it's wanted): the level, and by how much; and not again for a
        // quarter of an hour, however many go.
        let mut f = feed();
        let reading = |level: f32| Reading { urine: Some(level), signal: Some(true), ..Default::default() };
        took(&mut f, reading(40.0), 1000, false);
        assert_eq!(f.went, None, "the first reading has nothing to have risen from");
        took(&mut f, reading(42.0), 1900, false);
        assert_eq!(f.went, Some((42.0, 2.0, 1900)));
        (f.went, f.went_told) = (None, Some(1900));
        took(&mut f, reading(43.0), 2500, false);
        assert_eq!(f.went, None, "ten minutes on: not again yet");
        took(&mut f, reading(45.0), 1900 + 15 * 60, false);
        assert_eq!(f.went, Some((45.0, 2.0, 1900 + 15 * 60)));
        // The tank going up is somebody going; up one while it drains is the level wavering.
        assert!(went(44.0, 45.0, false) && went(44.0, 46.0, true) && !went(6.0, 7.0, true) && !went(44.0, 44.0, false) && !went(44.0, 43.0, false));
        // The alarm: yellow and black both, the same every time, and moving from one frame to the next.
        let (a, b) = (alarm("FLUSH ALERT", 0, 128, 96), alarm("FLUSH ALERT", 1, 128, 96));
        assert_eq!(a.px, alarm("FLUSH ALERT", 0, 128, 96).px);
        assert_ne!(a.px, b.px);
        let yellow = a.px.iter().filter(|p| **p == HAZARD).count();
        assert!(yellow > a.px.len() / 4 && yellow < a.px.len() * 3 / 4, "{yellow} of {}", a.px.len());
        assert_eq!(alarm("X", 3, 1, 1).px.len(), 1, "however small the picture");
        // A refusal counts for three: 8 minutes, an hour, then six hours at a time.
        assert_eq!([3, 6, 9].map(mins), [8, 60, 360]);
        // What live doesn't ask for is as the last look had it; a level that's changed has changed now.
        let before = Reading { urine: Some(7.0), urine_at: Some(100), processor: Some(16), processor_at: Some(50), waste: Some(81.0), drinking: Some(66.0), signal: Some(true), orbit: None };
        let same = Reading { urine: Some(7.0), processor: Some(16), signal: Some(true), ..Default::default() }.keeping(&before);
        assert_eq!(same, before);
        // A look that came back with only the waste water in it: the rest is as it was.
        assert_eq!(Reading { waste: Some(82.0), ..Default::default() }.keeping(&before), Reading { waste: Some(82.0), ..before.clone() });
        let fallen = Reading { urine: Some(6.0), processor: Some(16), signal: Some(true), ..Default::default() }.keeping(&before);
        assert_eq!((fallen.urine, fallen.waste, fallen.drinking, fallen.processor_at), (Some(6.0), Some(81.0), Some(66.0), Some(50)));
        assert!(fallen.urine_at.is_some_and(|at| at > 100));
    }

    #[test]
    fn the_fixture_reads_as_the_station_was() {
        let r = fixture();
        assert_eq!(r.urine, Some(29.0));
        assert_eq!(r.processor, Some(32), "standby");
        assert_eq!((percent(r.waste), percent(r.drinking)), ("81%".to_string(), "67%".to_string()));
        assert_eq!(r.signal, Some(true));
        // 7718.118 is day 321 (the 17th of November), 14:07 GMT.
        let at = r.urine_at.unwrap();
        assert_eq!((at.rem_euclid(86_400) / 3600, at.rem_euclid(3600) / 60), (14, 7));
    }

    #[test]
    fn a_pee_or_a_flush_pretended_shows_as_one_and_the_next_answer_puts_it_back() {
        let mut f = feed();
        let at = |level: f32| Reading { urine: Some(level), signal: Some(true), ..Reading::default() };
        took(&mut f, at(40.0), 1000, true);
        let (seq, news) = (f.now.seq, f.news);
        // A pee: up 2%, a new value, news, and up.
        pretended(&mut f, pms_screen::Pretend::Pee, 1100);
        assert_eq!((f.now.reading.as_ref().and_then(|r| r.urine), f.now.seq), (Some(42.0), seq + 1));
        assert_eq!((f.now.flashes.due.map(|r| r.seq), f.now.moved), (Some(seq + 1), Some((true, 1100))));
        // A flush on top: down under FLUSHED, flushed now; nobody notified, and the plan's as it was.
        pretended(&mut f, pms_screen::Pretend::Flush, 1200);
        assert!(f.now.reading.as_ref().and_then(|r| r.urine).is_some_and(|v| v < FLUSHED));
        assert!(flushing(&f.now, 1200));
        assert_eq!((f.now.flushed, f.news), (Some(1200), news));
        // The station says 40% still: back as it was, not a rise from the flush, nor a flush.
        took(&mut f, at(40.0), 1300, true);
        assert_eq!((f.now.reading.as_ref().and_then(|r| r.urine), f.now.flushed, f.pretended.is_none()), (Some(40.0), None, true));
        assert!(f.went.is_none() && !f.news, "nobody went, nothing flushed");
        // And it's 41% by the next: that new value isn't somebody going on a set that saw the pretended flush.
        pretended(&mut f, pms_screen::Pretend::Flush, 1400);
        took(&mut f, at(41.0), 1500, true);
        assert_eq!(f.now.unpretended, Some(f.now.seq));
    }

    #[test]
    fn a_drain_to_its_bottom_is_a_flush_and_only_once() {
        let mut f = feed();
        let at = |level: f32| Reading { urine: Some(level), signal: Some(true), ..Reading::default() };
        let mut t = 0;
        for level in [20.0, 25.0, 22.0, 18.0, 12.0, 9.0, 8.0] {
            t += 330;
            took(&mut f, at(level), t, true);
        }
        assert_eq!(f.now.flushed, None, "never 30% or more: no flush");
        for level in [45.0, 40.0, 30.0, 20.0, 12.0, 10.0, 8.0, 6.0, 5.0] {
            t += 330;
            took(&mut f, at(level), t, true);
        }
        assert_eq!(f.now.flushed, Some(t), "down to the bottom");
        assert!(f.news);
        let flushed = t;
        for level in [6.0, 5.0, 6.0, 9.0] {
            t += 330;
            took(&mut f, at(level), t, true);
        }
        assert_eq!(f.now.flushed, Some(flushed), "once for each drain");
        let mut quiet = feed();
        for (i, level) in [70.0, 50.0, 30.0, 10.0, 5.0].into_iter().enumerate() {
            took(&mut quiet, at(level), i as i64 * 330, false);
        }
        assert!(quiet.now.flushed.is_some() && !quiet.news, "seen, but nobody asked to be told");
    }

    #[test]
    fn a_new_value_counts_and_the_same_one_does_not() {
        let mut f = feed();
        let at = |level: f32| Reading { urine: Some(level), ..Reading::default() };
        took(&mut f, at(29.0), 1, false);
        took(&mut f, at(29.0), 2, false);
        assert_eq!(f.now.seq, 1);
        took(&mut f, at(30.0), 3, false);
        assert_eq!((f.now.seq, f.now.checked, f.now.failures), (2, Some(3), 0));
    }

    #[test]
    fn a_rise_is_news_now_and_then_but_not_the_first_reading_nor_a_stale_one() {
        let mut f = feed();
        let at = |level: f32, changed: i64| Reading { urine: Some(level), urine_at: Some(changed), signal: Some(true), ..Reading::default() };
        let t = 1_795_000_000;
        took(&mut f, at(29.0, t), t, false);
        assert_eq!(f.now.flashes.due, None, "the first reading has nothing to have gone up from");
        took(&mut f, at(28.0, t + 900), t + 900, false);
        assert_eq!(f.now.flashes.due, None, "down isn't news");
        took(&mut f, at(30.0, t + 1800 - 25 * 60), t + 1800, false);
        assert_eq!(f.now.flashes.due, None, "a rise the station had 25 minutes ago is a tape");
        took(&mut f, Reading { signal: Some(false), ..at(31.0, t + 2700) }, t + 2700, false);
        assert_eq!(f.now.flashes.due, None, "and so is one with no signal");
        took(&mut f, at(32.0, t + 3600), t + 3600, false);
        let rise = f.now.flashes.due.expect("news");
        assert_eq!(rise, Rise { seq: f.now.seq, at_ms: (t + 3600) * 1000 });
        assert!(rise.news(rise.at_ms + FLASH_STALE - 1) && !rise.news(rise.at_ms + FLASH_STALE), "for a minute");
        // Shown on a set: another within a quarter of an hour isn't news, on any set; then it is again.
        f.now.flashes.aired(rise);
        took(&mut f, at(33.0, t + 4200), t + 4200, false);
        assert_eq!(f.now.flashes.due, Some(rise), "ten minutes on: still the last");
        took(&mut f, at(34.0, t + 4500), t + 4500, false);
        assert_eq!(f.now.flashes.due.map(|r| r.seq), Some(f.now.seq), "a quarter of an hour on: news");
        // One that nobody saw doesn't hold the next back.
        let unseen = f.now.flashes.due;
        took(&mut f, at(35.0, t + 4560), t + 4560, false);
        assert!(f.now.flashes.due != unseen && f.now.flashes.due.map(|r| r.seq) == Some(f.now.seq));
    }

    #[test]
    fn each_state_has_its_look() {
        let live = Now { online: true, reading: Some(fixture()), checked: Some(10), ..Now::default() };
        let s = scene(&live, None, 10);
        assert_eq!((s.words.as_str(), s.lost, s.bubbles, s.full, s.small.clone()), ("29%", false, false, false, None));
        let mut distilling = live.clone();
        distilling.reading.as_mut().unwrap().processor = Some(16);
        assert!(scene(&distilling, None, 10).bubbles);
        let mut full = live.clone();
        full.reading.as_mut().unwrap().urine = Some(94.0);
        assert!(scene(&full, None, 10).full);
        let mut lost = live.clone();
        lost.reading.as_mut().unwrap().signal = Some(false);
        let s = scene(&lost, None, 10);
        assert_eq!((s.words.as_str(), s.small.as_deref(), s.lost), ("29%", None, true), "the last level, big and grey: LOS is in the box");
        let mut flushed = Now { flushed: Some(5), ..live.clone() };
        assert_eq!(scene(&flushed, None, 10).small, None, "back over a tenth, it's over");
        flushed.reading.as_mut().unwrap().urine = Some(4.0);
        assert_eq!(scene(&flushed, None, 10).small.as_deref(), Some(crate::lang::ptv::FLAG_FLUSH.t()));
        assert_eq!(scene(&flushed, None, 5 + FLUSH_SHOWN).small, None, "and then back to live");
        // On the card: a feed that's quiet is said at once with nothing known, and after a few looks with something; one that can't be
        // reached, after a few.
        let quiet = |failures, reading| why_nothing(&Now { online: true, failures, silent: true, reading, ..Now::default() });
        assert_eq!((quiet(1, None), quiet(1, Some(fixture())), quiet(3, Some(fixture()))), (Some(t::NO_FEED.t().into()), None, Some(t::NO_FEED.t().into())));
        assert_eq!(why_nothing(&Now { online: true, failures: 2, ..Now::default() }), None);
        assert_eq!(why_nothing(&Now { online: true, failures: 3, ..Now::default() }), Some(t::NO_ANSWER.with(&[("n", &3)])));
        let none = Now { online: true, failures: 3, reading: Some(fixture()), ..Now::default() };
        let s = scene(&none, None, 10);
        assert_eq!((s.words.as_str(), s.small.as_deref()), ("??", Some("29%")));
        assert_eq!(scene(&Now { online: true, ..Now::default() }, None, 0).words, "...", "nothing yet");
        let off = scene(&Now::default(), None, 0);
        assert_eq!((off.words.as_str(), off.bar), (crate::lang::ptv::OFF.t(), Some(crate::lang::ptv::SEE_SETTINGS.t())));
        let waste = scene(&live, Some(Tank::Waste), 10);
        assert_eq!((waste.words.as_str(), waste.fill), ("81%", Fill::Waste));
        let water = scene(&live, Some(Tank::Water), 10);
        assert_eq!((water.words.as_str(), water.fill, water.small.as_deref()), ("67%", Fill::Water, Some(crate::lang::ptv::FLAG_DRINK.t())));
        // Which way it last went, by the number, for three hours: not with the signal lost; and not in the scene the news and the ads
        // draw their picture of it from, only on the main program (`dress`).
        let went = |up: bool, ago: i64| Now { moved: Some((up, 10_000 - ago)), ..live.clone() };
        assert_eq!(trend(&went(true, 3600), 10_000), Some(Trend::Up));
        assert_eq!(trend(&went(false, 60), 10_000), Some(Trend::Down));
        assert_eq!(trend(&went(true, TREND_FOR), 10_000), None);
        assert_eq!(scene(&went(true, 60), None, 10_000).trend, None);
        let mut lost = went(true, 60);
        lost.reading.as_mut().unwrap().signal = Some(false);
        assert_eq!(trend(&lost, 10_000), None);
    }

    #[test]
    fn the_arrow_follows_somebody_going_and_the_drain_but_not_a_waver() {
        let mut f = feed();
        let at = |level: f32| Reading { urine: Some(level), signal: Some(true), ..Reading::default() };
        took(&mut f, at(30.0), 1_000, false);
        assert_eq!(f.now.moved, None, "nothing to have gone from");
        took(&mut f, at(31.0), 2_000, false);
        assert_eq!(f.now.moved, Some((true, 2_000)));
        took(&mut f, at(29.0), 3_000, false);
        assert_eq!(f.now.moved, Some((false, 3_000)));
        // Draining, up one is the level wavering: still down.
        f.step = Some((plan::Step { doing: plan::Doing::Draining(3600.0), mode: plan::Mode::Every(300) }, false));
        took(&mut f, at(30.0), 4_000, false);
        assert_eq!(f.now.moved, Some((false, 3_000)));
    }

    #[test]
    fn with_nobody_there_it_holds_still_but_for_a_new_value_and_a_flush() {
        let (w, h) = (64, 48);
        let mut px = vec![0; w * h * 4];
        // Nobody at the PC, on either kind of set. (Somebody there with the bumps switched off sees him skate: he's the main
        // program, not a bump; `an_hour_of_the_skater_costs_what_his_steps_do_and_nothing_with_nobody_there` has that.)
        for (who, straight) in [(quiet(0), false), (quiet(0), true)] {
            let mut one = NumberOne::default();
            one.set_straight(straight);
            let mut now = Now { online: true, reading: Some(fixture()), checked: Some(10), seq: 1, ..Now::default() };
            // Looked at every 33 ms from `from` (ms since 1970) for `ms`: how many pictures it sent.
            let mut run = |one: &mut NumberOne, now: &Now, from: i64, ms: i64| {
                (0..ms / 33).filter(|k| one.frame_as(33, &mut Canvas { w, h, px: &mut px }, false, now, from + k * 33, &When { now_ms: (from + k * 33) as u64, ..who }, false)).count()
            };
            assert_eq!(run(&mut one, &now, 10_000, 100), 1, "the first picture");
            assert_eq!(run(&mut one, &now, 10_100, 600_000), 0, "and nothing after it, ten minutes long: the skater holds still");
            assert!(one.shown.as_ref().is_some_and(|(s, ..)| !s.skate.live && s.skate.ms == 10_000), "where he was when the set tuned in");
            // A new value, up one: its number and the bug's P filled, a drop into the sight glass a stage at a time, the LIVE box's
            // dot blinking, for two seconds; then still again. A dozen pictures, where the flag's ripple was thirty.
            now.seq = 2;
            now.reading.as_mut().unwrap().urine = Some(30.0);
            let rise = run(&mut one, &now, 700_000, 3_000);
            assert!((8..=14).contains(&rise), "a rise: {rise} pictures");
            assert_eq!(run(&mut one, &now, 703_000, 60_000), 0, "and still");
            // A flush: FLUSH! under the number, and the bug down the drain and back for three seconds; then still.
            now.flushed = Some(800);
            now.reading.as_mut().unwrap().urine = Some(4.0);
            now.seq = 3;
            let flush = run(&mut one, &now, 800_000, 4_000);
            assert!((18..=34).contains(&flush), "a flush: {flush} pictures");
            assert_eq!(run(&mut one, &now, 804_000, 60_000), 0, "and still");
            assert!(one.shown.as_ref().is_some_and(|(s, ..)| !s.skate.live && s.skate.ms == 10_000 && s.skate.ask.went.is_none() && s.skate.ask.flush.is_none()), "he hasn't moved, nor been told");
            // Tuned in again during the flush: a picture; then, a quarter of an hour on, it's plain.
            one.restart();
            assert_eq!(run(&mut one, &now, 805_000, 100), 1);
            assert!(run(&mut one, &now, (800 + FLUSH_SHOWN) * 1000, 200) >= 1, "back to live");
            assert_eq!(scene(&now, None, 800 + FLUSH_SHOWN).small, None);
        }
    }

    #[test]
    fn a_click_tours_the_water_and_comes_back() {
        let (w, h) = (64, 48);
        let mut px = vec![0; w * h * 4];
        let now = Now { online: true, reading: Some(fixture()), checked: Some(10), seq: 1, ..Now::default() };
        let mut one = NumberOne::default();
        one.frame_as(33, &mut Canvas { w, h, px: &mut px }, false, &now, 10_000, &quiet(10_000), false);
        one.tour();
        assert_eq!(one.touring(), Some(Tank::Waste));
        let mut seen = vec![];
        for _ in 0..400 {
            one.frame_as(33, &mut Canvas { w, h, px: &mut px }, false, &now, 10_000, &quiet(10_000), false);
            if seen.last() != Some(&one.touring()) {
                seen.push(one.touring());
            }
        }
        assert_eq!(seen, [Some(Tank::Waste), Some(Tank::Water), None], "five seconds each, then the tank");
        one.tour();
        one.tour();
        one.tour();
        assert_eq!(one.touring(), None, "a click each skips on");
    }

    #[test]
    fn the_remote_says_where_it_comes_from() {
        let lines = remote_lines(None);
        // Its lines, and what its two switches are (the card's keys say them).
        assert!(lines.lines().all(|l| ["iss\t", "iss_gi\t", "iss_sun\t", "iss_gi_said\t"].iter().any(|p| l.starts_with(p))));
        assert_eq!(lines.lines().filter(|l| l.starts_with("iss_gi\t") || l.starts_with("iss_sun\t")).count(), 2);
        // And what global illumination's doing, under its key: a line of its own, not empty.
        let gi: Vec<&str> = lines.lines().filter_map(|l| l.strip_prefix("iss_gi_said\t")).collect();
        assert!(gi.len() == 1 && !gi[0].is_empty(), "{gi:?}");
        assert!(lines.contains("pISSStream") && lines.contains("Jaennaet") && lines.contains("Lightstreamer"));
        assert_eq!(ago(30), t::MINUTES.with(&[("n", &1)]));
        assert_eq!(ago(3 * 3600), t::HOURS.with(&[("n", &3)]));
    }

    #[test]
    fn each_round_of_bumps_has_each_once() {
        use bumps::Kind;
        let n = Kind::IDENTS.len() as i64;
        for day in [20_000, 20_001] {
            for round in 0..3 {
                let mut seen: Vec<Kind> = (0..n).map(|i| deal(&Kind::IDENTS, day, round * n + i, 2)).collect();
                seen.sort_by_key(|k| k.index());
                assert_eq!(seen, Kind::IDENTS, "day {day}, round {round}");
            }
        }
        let a: Vec<Kind> = (0..n).map(|i| deal(&Kind::IDENTS, 20_000, i, 2)).collect();
        let b: Vec<Kind> = (0..n).map(|i| deal(&Kind::IDENTS, 20_000, n + i, 2)).collect();
        let c: Vec<Kind> = (0..n).map(|i| deal(&Kind::IDENTS, 20_001, i, 2)).collect();
        assert!(a != b || a != c, "each round, and each day, has an order of its own");
        assert_eq!(deal(&Kind::HOMAGES, 20_000, 5, 1), deal(&Kind::HOMAGES, 20_000, 5, 1), "and it's the same every time");
    }

    #[test]
    fn bumps_come_when_they_are_due_and_only_then() {
        use bumps::Kind;
        SHOWROOM.store(true, Ordering::Relaxed);
        let now = Now { online: true, ..Now::default() };
        let at = |quarter: i64, into: i64| When { day: 20_000, hour: quarter / 4, second: quarter % 4 * 900 + into, often: 0, seen: true, back: (0, 0), now_ms: 1_000_000 };
        let mut one = NumberOne::default();
        assert!(homage(one.bump_due(&now, &at(4, 10), 0)), "on the hour, a homage");
        assert_eq!(one.bump_due(&now, &at(4, 20), 0), None, "once");
        assert!(ident(one.bump_due(&now, &at(5, 5), 0)), "a quarter past, an ident");
        assert_eq!(one.bump_due(&now, &at(6, 90), 0), None, "a minute late: missed, and not saved up");
        assert_eq!(one.bump_due(&now, &at(6, 91), 0), None);
        assert_eq!(one.bump_due(&now, &When { seen: false, ..at(7, 5) }, 0), None, "nobody to see it");
        assert!(ident(one.bump_due(&now, &at(7, 6), 0)), "and somebody back joins it where the clock has it");
        assert_eq!(one.bump_due(&now, &at(7, 7), 0), None, "once");
        let mut quarterly = NumberOne::default();
        assert!(ident(quarterly.bump_due(&now, &When { often: 1, ..at(9, 5) }, 0)), "quarterly: the idents");
        assert!(homage(quarterly.bump_due(&now, &When { often: 1, ..at(12, 5) }, 0)), "and the homage");
        let mut off = NumberOne::default();
        assert_eq!(off.bump_due(&now, &When { often: 2, ..at(12, 5) }, 0), None, "off");
        // Somebody back after a while away: an ident; but not one who came back before the set was looking.
        let mut gap = NumberOne { ended: Some(1_000_000 - BETWEEN / 2), back: Some(0), ..NumberOne::default() };
        assert_eq!(gap.bump_due(&now, &When { back: (1, 999_000), ..at(10, 300) }, 0), None, "not on top of another");
        assert!(gap.bump_due(&now, &at(12, 3), 0).is_some(), "but the hour's is the hour's");
        let mut back = NumberOne::default();
        assert_eq!(back.bump_due(&now, &When { back: (3, 999_000), ..at(10, 300) }, 0), None);
        assert!(ident(back.bump_due(&now, &When { back: (4, 999_000), ..at(10, 301) }, 0)));
        assert_eq!(back.bump_due(&now, &When { back: (5, 900_000), ..at(10, 302) }, 0), None, "too long ago");
        // A flush: a homage on a toilet, once.
        let mut flush = NumberOne::default();
        let flushed = Now { flushed: Some(1000), ..now.clone() };
        assert!(matches!(flush.bump_due(&flushed, &at(11, 300), 1010), Some(Due::Bump(k)) if Kind::TOILETS.contains(&k)));
        assert_eq!(flush.bump_due(&flushed, &at(11, 301), 1011), None);
        assert_eq!(NumberOne::default().bump_due(&flushed, &at(11, 300), 1000 + FLUSH_GRACE), None, "a flush that's old news");
    }

    #[test]
    fn a_bump_takes_the_picture_then_hands_it_back() {
        let (w, h) = (64, 48);
        let mut px = vec![0; w * h * 4];
        let now = Now { online: true, reading: Some(fixture()), checked: Some(10), seq: 1, ..Now::default() };
        let mut one = NumberOne::default();
        one.frame_as(33, &mut Canvas { w, h, px: &mut px }, false, &now, 10_000, &quiet(10_000), false);
        let still = px.clone();
        one.play(Due::Bump(bumps::Kind::Tumble), &now);
        let (mut drawn, mut ms, mut other) = (0, 0, false);
        while one.bumping() {
            drawn += usize::from(one.frame_as(16, &mut Canvas { w, h, px: &mut px }, false, &now, 10_000 + ms, &quiet(10_000 + ms), false));
            other |= one.bumping() && px != still;
            ms += 16;
            assert!(ms < 12_000);
        }
        assert!(other, "the bump's picture, not the tank's");
        // WE'LL BE RIGHT BACK (a picture held two seconds) and two of the tape's tracking over it, then the ident at 15 a second.
        assert!((61..=74).contains(&drawn), "15 frames a second, not 60, the card and two of the tape's tracking: {drawn}");
        assert!((6500..6800).contains(&ms), "{ms}");
        // Back, with nobody there: the main program as it was, the skater where he was; and holding still.
        assert!(px == still, "the picture it left");
        assert!(!one.frame_as(16, &mut Canvas { w, h, px: &mut px }, false, &now, 12_000 + ms, &quiet(12_000 + ms), false), "holding still");
    }

    #[test]
    fn right_back_freezes_the_skater_as_he_was_and_after_the_break_he_is_where_the_clock_has_him() {
        let (w, h) = (85, 48);
        let mut px = vec![0; w * h * 4];
        // Somebody's there, and he's moving.
        let from = 1_795_000_000_000i64;
        let now = Now { online: true, reading: Some(fixture()), checked: Some(from / 1000 - 60), seq: 1, ..Now::default() };
        let seen = |at: i64| When { seen: true, ..quiet(at) };
        let mut one = NumberOne::default();
        let mut at = from;
        while at < from + 3_000 {
            one.frame_as(16, &mut Canvas { w, h, px: &mut px }, false, &now, at, &seen(at), false);
            at += 16;
        }
        let (last, picture) = (one.shown.as_ref().map(|s| s.0.clone()).unwrap(), px.clone());
        assert!(last.skate.live && (from + 2_400..from + 3_000).contains(&last.skate.ms), "{:?}", last.skate);
        // A bump: WE'LL BE RIGHT BACK over the last scene, its skater at the moment he was at, his HUD dropped for the card's words;
        // and the same scene for its feed to freeze.
        one.play(Due::Bump(bumps::Kind::Tumble), &now);
        let frozen = match one.recipe.as_ref().map(|r| &r.front) {
            Some(feed::Front::RightBack(scene)) => scene.clone(),
            _ => panic!("no card"),
        };
        assert_eq!(frozen.skate, skate::Moment { bare: true, ..last.skate.held() });
        assert_eq!(frozen, Scene { lower: None, call: None, credit: None, skate: frozen.skate.clone(), stats: look::Stats { spot: None, ..last.stats.clone() }, ..last.clone() });
        assert!(one.frame_as(0, &mut Canvas { w, h, px: &mut px }, false, &now, at, &seen(at), false));
        let mut card = vec![0; w * h * 4];
        look::draw(&mut Canvas { w, h, px: &mut card }, &frozen);
        look::right_back(&mut Canvas { w, h, px: &mut card }, &right_back_lines());
        assert!(px == card && px != picture, "the card: the frozen scene under its words");
        // Held, the skater with it, while the clock goes on: nothing new for its two seconds.
        for _ in 0..(RIGHT_BACK_MS - 100) / 16 {
            at += 16;
            assert!(!one.frame_as(16, &mut Canvas { w, h, px: &mut px }, false, &now, at, &seen(at), false));
        }
        // After the break he's where the clock has him now, not where he was frozen.
        while one.bumping() {
            at += 16;
            one.frame_as(16, &mut Canvas { w, h, px: &mut px }, false, &now, at, &seen(at), false);
            assert!(at < from + 20_000);
        }
        let back = one.shown.as_ref().map(|s| s.0.skate.clone()).unwrap();
        assert!(back.live && back.ms > last.skate.ms + 6_000 && back.ms <= at && at - back.ms <= 500, "{back:?} at {at}");
    }

    #[test]
    fn a_set_back_on_the_channel_joins_the_clock_where_a_set_that_stayed_is() {
        // Leave a channel, come back five seconds later, and time's gone on there as if nobody'd left.
        // A set that stays on PTV through the ident at a quarter past, and one that left and comes back five seconds into it: from
        // then on they show the same picture, frame for frame. Until then, a set tuning in had the ident from its start if it was in
        // its first minute, or the main program; and leaving and coming back started it again.
        SHOWROOM.store(true, Ordering::Relaxed);
        let (w, h) = (85, 48);
        let hour = 1_795_000_000_000i64.div_euclid(3_600_000) * 3_600_000;
        let now = Now { online: true, reading: Some(fixture()), checked: Some(hour / 1000 - 60), seq: 1, ..Now::default() };
        let slot = CLOCK.iter().find(|(_, p)| *p == Prog::Ident).map(|(at, _)| *at).unwrap();
        let when = |at: i64| When { day: 20_000, hour: 9, second: (at - hour) / 1000, often: 0, seen: true, back: (0, 0), now_ms: at as u64 };
        let (mut stayed, mut back) = (NumberOne::default(), NumberOne::default());
        back.restart();
        let (mut a, mut b) = (vec![0; w * h * 4], vec![0; w * h * 4]);
        let mut at = hour + (slot - 60) * 1000;
        while at < hour + slot * 1000 + 5_000 {
            stayed.frame_as(20, &mut Canvas { w, h, px: &mut a }, false, &now, at, &when(at), true);
            at += 20;
        }
        assert!(stayed.bumping(), "the ident's on");
        let mut same = 0;
        while stayed.bumping() {
            stayed.frame_as(20, &mut Canvas { w, h, px: &mut a }, false, &now, at, &when(at), true);
            back.frame_as(20, &mut Canvas { w, h, px: &mut b }, false, &now, at, &when(at), true);
            assert!(back.bumping() || !stayed.bumping(), "joined, at {} ms into the slot", at - hour - slot * 1000);
            if stayed.bumping() {
                assert!(a == b, "the same picture, {} ms into the slot", at - hour - slot * 1000);
                same += 1;
            }
            at += 20;
        }
        assert!(same > 50, "{same}");
        // Back after it's over, it isn't played again: the main program, where the clock has him.
        let mut late = NumberOne::default();
        late.restart();
        late.frame_as(20, &mut Canvas { w, h, px: &mut b }, false, &now, at + 1_000, &when(at + 1_000), true);
        assert!(!late.bumping() && late.shown.is_some());
    }

    #[test]
    fn a_set_nobody_could_see_joins_the_clock_when_somebodys_back() {
        // A set that sat on PTV while nobody was there (or was made then, as the daemon started), and somebody's back five seconds
        // into the ident at a quarter past: it joins the ident where a set that was watched all along has it, frame for frame,
        // rather than the main program until the next slot.
        SHOWROOM.store(true, Ordering::Relaxed);
        let (w, h) = (85, 48);
        let hour = 1_795_000_000_000i64.div_euclid(3_600_000) * 3_600_000;
        let now = Now { online: true, reading: Some(fixture()), checked: Some(hour / 1000 - 60), seq: 1, ..Now::default() };
        let slot = CLOCK.iter().find(|(_, p)| *p == Prog::Ident).map(|(at, _)| *at).unwrap();
        let back_at = hour + slot * 1000 + 5_000;
        let when = |at: i64, seen: bool| When { day: 20_000, hour: 9, second: (at - hour) / 1000, often: 0, seen, back: (0, 0), now_ms: at as u64 };
        let (mut watched, mut away) = (NumberOne::default(), NumberOne::default());
        let (mut a, mut b) = (vec![0; w * h * 4], vec![0; w * h * 4]);
        // One at a time, as nobody's there is so for every set or none (the bumps' starts are the channel's, not a set's).
        let mut at = hour + (slot - 60) * 1000;
        while at < back_at {
            away.frame_as(20, &mut Canvas { w, h, px: &mut b }, false, &now, at, &when(at, false), true);
            at += 20;
        }
        at = hour + (slot - 60) * 1000;
        while at < back_at {
            watched.frame_as(20, &mut Canvas { w, h, px: &mut a }, false, &now, at, &when(at, true), true);
            at += 20;
        }
        assert!(watched.bumping() && !away.bumping(), "the ident's on, where somebody could see it");
        let mut same = 0;
        while watched.bumping() {
            watched.frame_as(20, &mut Canvas { w, h, px: &mut a }, false, &now, at, &when(at, true), true);
            away.frame_as(20, &mut Canvas { w, h, px: &mut b }, false, &now, at, &when(at, true), true);
            if watched.bumping() {
                assert!(away.bumping() && a == b, "the same picture, {} ms into the slot", at - hour - slot * 1000);
                same += 1;
            }
            at += 20;
        }
        assert!(same > 50, "{same}");
    }

    #[test]
    fn the_clock_plays_what_it_says_and_waits_for_shows_not_made_yet() {
        use bumps::Kind;
        assert!(CLOCK.windows(2).all(|w| w[0].0 < w[1].0) && CLOCK[0] == (0, Prog::Homage), "in order, the homage on the hour");
        assert_eq!(CLOCK.iter().filter(|(_, p)| *p == Prog::Ident).count(), 3);
        // A break before each show and the feature, and between what's left but where it would crowd them.
        let breaks: Vec<usize> = (0..CLOCK.len()).filter(|i| CLOCK[*i].1 == Prog::Show(BREAK)).collect();
        assert_eq!(breaks.len(), 6);
        for i in (0..CLOCK.len()).filter(|i| matches!(CLOCK[*i].1, Prog::Feature | Prog::Show("news"))) {
            assert_eq!(CLOCK[i - 1].1, Prog::Show(BREAK), "a break before {:?}", CLOCK[i].1);
        }
        for i in breaks {
            // Over (two ads and the catchphrase, under 25 s) well before what's next is announced; and not on the heels of what
            // was before it.
            let (before, next) = (CLOCK[i - 1].0, CLOCK.get(i + 1).map_or(3600, |n| n.0));
            assert!(next - CLOCK[i].0 >= 25 + NEXT_UP && CLOCK[i].0 - before >= 60, "the break at {}", CLOCK[i].0);
        }
        for (_, prog) in CLOCK {
            if let Prog::Show(name) = prog {
                assert!(SHOWS.iter().any(|s| s.name == name), "{name} is in SHOWS");
            }
        }
        assert!(FEATURES.iter().chain([&LATE]).all(|f| SHOWS.iter().any(|s| s.name == *f)));
        // Until a show's made, its slot plays nothing.
        let news = CLOCK.iter().position(|(_, p)| *p == Prog::Show("news")).unwrap();
        assert_eq!(programme(news, 20_000, 9, 0), on_air("news").map(Due::Show));
        assert!(homage(programme(0, 20_000, 9, 1)), "quarterly keeps the homage");
        let first_ident = CLOCK.iter().position(|(_, p)| *p == Prog::Ident).unwrap();
        let first_break = CLOCK.iter().position(|(_, p)| *p == Prog::Show(BREAK)).unwrap();
        assert!(ident(programme(first_ident, 20_000, 9, 1)), "and the idents on the quarter hours");
        assert_eq!(programme(first_break, 20_000, 9, 1), None, "but no ads");
        assert_eq!(programme(news, 20_000, 9, 1), None, "nor shows");
        assert_eq!(programme(0, 20_000, 9, 2), None, "and off, nothing");
        assert!(ident(programme(first_ident, 20_000, 9, 0)));
        assert_eq!(programme(first_break, 20_000, 9, 0), on_air(BREAK).map(Due::Show), "but the breaks, often");
        // Late at night, the feature's the metal show; by day, the others, dealt.
        for hour in [22, 23, 0, 1] {
            assert_eq!(feature(20_000, hour), LATE);
        }
        let day: Vec<&str> = (2..22).map(|h| feature(20_000, h)).collect();
        assert!(day.iter().all(|f| FEATURES.contains(f)) && FEATURES.iter().all(|f| day.contains(f)));
        // The idents of an hour and the next ones are dealt round without repeats.
        let slots: Vec<usize> = (0..CLOCK.len()).filter(|i| CLOCK[*i].1 == Prog::Ident).collect();
        let mut idents: Vec<Kind> = (0..3).flat_map(|h| slots.iter().map(move |i| (h, *i))).filter_map(|(h, i)| if let Some(Due::Bump(k)) = programme(i, 20_000, h, 0) { Some(k) } else { None }).take(7).collect();
        idents.sort_by_key(|k| k.index());
        idents.dedup();
        assert_eq!(idents.len(), 7, "{idents:?}");
        assert_eq!(on_air("nonsense"), None);
    }

    #[test]
    fn up_next_looks_ahead_round_the_hour_and_the_day() {
        let at = |hour: i64, second: i64| When { day: 20_000, hour, second, often: 0, seen: true, back: (0, 0), now_ms: 0 };
        let all = |_: Due| true;
        assert!(matches!(at(9, 15 * 60 - 20).next(30, all), Some((20, d)) if ident(Some(d))));
        assert_eq!(at(9, 15 * 60 - 40).next(30, all), None, "not yet");
        assert!(matches!(at(9, 3590).next(30, all), Some((10, d)) if homage(Some(d))), "the next hour's homage");
        assert_eq!(at(23, 3590).next(30, all).map(|(_, d)| d), programme(0, 20_001, 0, 0), "and past midnight, the next day's");
        assert_eq!(When { often: 2, ..at(9, 3590) }.next(30, all), None, "off");
    }

    #[test]
    fn half_a_minute_before_it_says_whats_next_and_the_tape_tracks_going_in() {
        SHOWROOM.store(true, Ordering::Relaxed);
        let (w, h) = (85, 48);
        let mut px = vec![0; w * h * 4];
        let now = Now { online: true, reading: Some(fixture()), checked: Some(1_000), seq: 1, ..Now::default() };
        let when = |second: i64| When { day: 20_000, hour: 9, second, often: 0, seen: true, back: (0, 0), now_ms: 1_000_000 };
        let mut one = NumberOne::default();
        // Half a minute to the :15: UP NEXT, and the ident's name.
        one.frame_as(33, &mut Canvas { w, h, px: &mut px }, false, &now, 1_000_000, &when(15 * 60 - 25), true);
        let lower = one.shown.as_ref().and_then(|s| s.0.lower.clone());
        assert_eq!(lower.map(|c| (c.kicker, c.line)), Some((Some(crate::lang::ptv::UP_NEXT.t().into()), crate::lang::ptv::SHOW_IDENT.t().into())));
        // On the :15: WE'LL BE RIGHT BACK, over the picture as it was, frozen: cream letters in the upper left, the LIVE box
        // still there.
        assert!(one.frame_as(33, &mut Canvas { w, h, px: &mut px }, false, &now, 1_000_033, &when(15 * 60), true));
        assert!(one.bumping());
        let card = px.clone();
        let cream = (0..h / 2).flat_map(|y| (0..w / 2).map(move |x| (x, y))).filter(|(x, y)| look::tests::at(&card, w, *x, *y) == look::CREAM).count();
        assert!(cream > 20, "the card's words: {cream}");
        let red = (0..6).flat_map(|y| (0..w / 3).map(move |x| (x, y))).filter(|(x, y)| look::tests::at(&card, w, *x, *y) == [200, 32, 42]).count();
        assert!(red > 20, "the LIVE box: {red}");
        // Held for two seconds, nothing new.
        let mut ms = 33;
        while ms < 33 + RIGHT_BACK_MS - 50 {
            ms += 33;
            assert!(!one.frame_as(33, &mut Canvas { w, h, px: &mut px }, false, &now, 1_000_000 + ms, &when(15 * 60 + 1), true));
        }
        // Then the tape's tracking, torn over the card, for two frames; then the ident.
        let mut torn = Vec::new();
        for _ in 0..8 {
            ms += 33;
            if one.frame_as(33, &mut Canvas { w, h, px: &mut px }, false, &now, 1_000_000 + ms, &when(15 * 60 + 2), true) {
                torn.push(px.clone());
            }
        }
        assert!((3..=4).contains(&torn.len()), "two of the tape, then the ident's: {}", torn.len());
        let same = torn[0].chunks(4).zip(card.chunks(4)).filter(|(a, b)| a == b).count();
        assert!(torn[0] != card && same > w * h / 3, "the card, torn: {same}");
    }

    /// Number One from `from` (ms since 1970, on a whole second, `second` seconds into the hour) for `ms`, looked at every 16 ms or
    /// resting till it's due: the pictures it sends, each with when and the scene it is.
    fn around(one: &mut NumberOne, from: i64, second: i64, ms: i64, resting: bool) -> Vec<(i64, Scene)> {
        let (w, h) = (85, 48);
        let mut px = vec![0; w * h * 4];
        let now = Now { online: true, reading: Some(fixture()), checked: Some(from / 1000 - 60), seq: 1, ..Now::default() };
        let (mut at, mut last, mut sent) = (from, from, Vec::new());
        while at < from + ms {
            let when = When { day: 20_000, hour: 9, second: second + (at - from) / 1000, often: 0, seen: true, back: (0, 0), now_ms: at as u64 };
            if one.frame_as(at - last, &mut Canvas { w, h, px: &mut px }, false, &now, at, &when, true) {
                sent.push((at - from, one.shown.as_ref().map(|s| s.0.clone()).unwrap_or_default()));
            }
            last = at;
            at = if resting { pms_screen::tick(at as u64, 60, one.due().min(250) as u64) as i64 } else { at + 16 };
        }
        sent
    }

    #[test]
    fn the_bug_calls_up_next_a_frame_at_a_time_and_sits_in_its_tab() {
        SHOWROOM.store(true, Ordering::Relaxed);
        // From a second before the half minute to the :15's, a bump's beat-free moment: the bug at rest, then its call.
        let from = (1_795_000_000_000i64..).step_by(1000).find(|at| (0..3000).step_by(50).all(|ms| ambient::moment(at + ms, ambient::Mood::default()) == ambient::Moment::default())).unwrap();
        for resting in [false, true] {
            let sent = around(&mut NumberOne::default(), from, 15 * 60 - 31, 2_500, resting);
            // (Each frame of it as it's first sent: the skater's steps send it again.)
            let mut calls: Vec<(i64, Option<u8>)> = sent.iter().filter(|(_, s)| s.lower.is_some()).map(|(at, s)| (*at, s.call)).collect();
            calls.dedup_by_key(|(_, f)| *f);
            let want: Vec<(i64, Option<u8>)> = (0..look::CALL_FRAMES).map(|f| (1000 + i64::from(f) * look::CALL_MS, (f + 1 < look::CALL_FRAMES).then_some(f))).collect();
            assert_eq!(calls.len(), want.len(), "resting {resting}: {calls:?}");
            for ((at, f), (want_at, want_f)) in calls.iter().zip(&want) {
                assert!(f == want_f && (*want_at..=want_at + 17).contains(at), "resting {resting}: {calls:?}");
            }
            // It ends on the card: UP NEXT, with the bug in its tab.
            let card = sent.last().and_then(|(_, s)| s.lower.clone()).unwrap();
            assert!(card.bug && card.kicker.as_deref() == Some(crate::lang::ptv::UP_NEXT.t()), "{card:?}");
        }
        // Tuned in a second into the half minute: the card, cut to.
        let late = around(&mut NumberOne::default(), from, 15 * 60 - 29, 1_000, false);
        assert!(late.iter().all(|(_, s)| s.call.is_none()) && late[0].1.lower.is_some());
        // Nor when the credit had the corner as the half minute began, though it's gone a moment after.
        let mut credited = NumberOne { rotation: Some(from + 1000 + 200 - ROTATION_MS), ..NumberOne::default() };
        let sent = around(&mut credited, from, 15 * 60 - 31, 2_000, false);
        assert!(sent.iter().all(|(_, s)| s.call.is_none()) && sent.iter().any(|(_, s)| s.lower.is_some()), "the card, cut to");
        // And nobody about, no UP NEXT at all.
        let mut nobody = NumberOne::default();
        let mut px = vec![0; 85 * 48 * 4];
        let now = Now { online: true, reading: Some(fixture()), checked: Some(from / 1000), seq: 1, ..Now::default() };
        nobody.frame_as(16, &mut Canvas { w: 85, h: 48, px: &mut px }, false, &now, from, &When { day: 20_000, hour: 9, second: 15 * 60 - 30, often: 0, seen: false, back: (0, 0), now_ms: from as u64 }, true);
        assert!(nobody.shown.as_ref().is_some_and(|s| s.0.lower.is_none() && s.0.call.is_none()));
    }

    #[test]
    fn after_a_bump_the_bug_drops_back_into_its_corner() {
        let from = (1_795_000_000_000i64..).step_by(1000).find(|at| (0..9000).step_by(50).all(|ms| ambient::moment(at + ms, ambient::Mood::default()) == ambient::Moment::default())).unwrap();
        // Each frame of its coming back, as it's first sent (the skater's steps send it again).
        let backs = |sent: &[(i64, Scene)]| {
            let mut all = sent.iter().filter_map(|(at, s)| s.bug.back.map(|b| (*at, b))).collect::<Vec<_>>();
            all.dedup_by_key(|(_, b)| *b);
            all
        };
        // A homage: from above, the splat, at rest; a toilet's, up out of the drain.
        for (kind, drain) in [(bumps::Kind::Spacewalk, false), (bumps::Kind::Throne, true)] {
            let mut one = NumberOne { bump: Some(Black::of(50)), playing: Some(Due::Bump(kind)), ..NumberOne::default() };
            let sent = around(&mut one, from, 100, 1_000, true);
            let back = backs(&sent);
            assert_eq!(back.iter().map(|(_, b)| *b).collect::<Vec<_>>(), [(0, drain), (1, drain), (2, drain)], "{kind:?}: {back:?}");
            assert!(back.windows(2).all(|w| w[1].0 - w[0].0 <= look::BACK_MS[0] + 17), "{back:?}");
            assert!(sent.last().is_some_and(|(_, s)| s.bug == look::Bug::default()), "and at rest");
        }
        // After a show, as the heavy rotation's credit goes.
        let mut one = NumberOne { bump: Some(Black::of(50)), playing: Some(Due::Show(0)), ..NumberOne::default() };
        let back = backs(&around(&mut one, from, 100, 8_000, true));
        assert!(back.len() == 3 && (ROTATION_MS..ROTATION_MS + 200).contains(&back[0].0), "{back:?}");
    }

    #[test]
    fn no_right_back_before_the_tanks_own_news_nor_on_a_set_just_tuned_in() {
        let (w, h) = (85, 48);
        let now = Now { online: true, reading: Some(fixture()), checked: Some(1_000), seq: 1, ..Now::default() };
        let cream = |px: &[u8]| (0..h / 2).flat_map(|y| (0..w / 2).map(move |x| (x, y))).filter(|(x, y)| look::tests::at(px, w, *x, *y) == look::CREAM).count();
        // Its first third of a second, after the main program (or not, `shown`), as pictures.
        let first = |one: &mut NumberOne, due: Due, shown: bool| -> Vec<Vec<u8>> {
            let mut px = vec![0; w * h * 4];
            if shown {
                one.frame_as(33, &mut Canvas { w, h, px: &mut px }, false, &now, 1_000_000, &quiet(1_000_000), false);
            }
            one.play(due, &now);
            let mut kept = Vec::new();
            for k in 0..20 {
                if one.frame_as(if k == 0 { 0 } else { 16 }, &mut Canvas { w, h, px: &mut px }, false, &now, 1_000_000, &quiet(1_000_000), false) {
                    kept.push(px.clone());
                }
            }
            kept
        };
        let carded = |pictures: &[Vec<u8>]| pictures.iter().any(|p| cream(p) > 20);
        assert!(carded(&first(&mut NumberOne::default(), Due::Bump(bumps::Kind::Tumble), true)), "a bump over the main program: the card");
        // The tank's own news: the tape's tracking, and straight into the alarm.
        let flash = on_air("news-flash").map(Due::Show).unwrap();
        let pictures = first(&mut NumberOne { alert: Some(Alert::Went), ..NumberOne::default() }, flash, true);
        assert!(!carded(&pictures), "no card ahead of the news flash");
        assert!(pictures.iter().any(|p| p.chunks(4).any(|c| [c[2], c[1], c[0]] == HAZARD)), "the alarm");
        assert!(!carded(&first(&mut NumberOne { alert: Some(Alert::Flushed), ..NumberOne::default() }, Due::Bump(bumps::Kind::Throne), true)), "nor the flush's");
        // A set just tuned in: nothing on it to freeze; and the showroom's welcome isn't interrupting anything.
        assert!(!carded(&first(&mut NumberOne::default(), Due::Bump(bumps::Kind::Tumble), false)), "nothing shown yet");
        assert!(!carded(&first(&mut NumberOne { welcome: true, ..NumberOne::default() }, Due::Bump(bumps::Kind::Showroom), true)), "the welcome");
    }

    /// The pictures `b` sends at 85 by 48, played to its end.
    fn pictures(mut b: Box<dyn Bump>) -> usize {
        let (w, h) = (85, 48);
        let mut px = vec![0u8; w * h * 4];
        let (mut sent, mut ms) = (0, 0);
        while let Some(drew) = b.frame(16, &mut Canvas { w, h, px: &mut px }) {
            sent += usize::from(drew);
            ms += 16;
            assert!(ms < 120_000);
        }
        sent
    }

    #[test]
    fn an_hour_of_ptvs_clock_costs_about_a_thousand_pictures() {
        // An hour of the clock, by day (a pimp or a crib for the feature) and by night (the metal show): every bump and show as it
        // plays, going in with the tape's tracking (two pictures) and now WE'LL BE RIGHT BACK (one), RATED P ahead of the feature
        // (one), and the heavy rotation's credit after a show (three). Before the breaks and the card, and with them, and the
        // feature's act break.
        let now = Now { online: true, reading: Some(fixture()), checked: Some(1_000), seq: 1, ..Now::default() };
        for hour in [9, 23] {
            let (mut before, mut after) = (0, 0);
            for (i, (at, prog)) in CLOCK.iter().enumerate() {
                // The shows deal what they play (the ads, the episode, the news's segment) by the time it is: the slot's own, on
                // the test's day, rather than whatever day the test runs.
                TEST_NOW.with(|t| t.set(Some(When { day: 20_000, hour, second: *at, often: 0, seen: true, back: (0, 0), now_ms: 0 })));
                let Some(due) = programme(i, 20_000, hour, 0) else { continue };
                let (b, show): (Box<dyn Bump>, bool) = match due {
                    Due::Bump(kind) => (Box::new(Playing::new(kind, 0.29)), false),
                    Due::Show(s) => (rated(SHOWS[s].name, show(SHOWS[s].name, &now).unwrap()), true),
                };
                let n = pictures(b) + 2 + if show { 3 } else { 0 };
                after += n + 1;
                if due != on_air(BREAK).map(Due::Show).unwrap() {
                    before += n;
                }
                if *prog == Prog::Feature && ["throne", "crib", "unflushed"].contains(&feature(20_000, hour)) {
                    after += 3 + pictures(ads::act_break(&now));
                }
            }
            println!("hour {hour}: {before} pictures of bumps and shows before the breaks, {after} with them");
            // About 700 before: the homage and its credit 153, three idents 220, two news 90, the feature 210 to 240.
            // With them: six breaks of two ads, about 110 each with their card, the beat of black and the
            // rotation's credit after; the feature's act break, about 50; and the card ahead of the rest: as
            // many as there's room for. YOU ARE WATCHING is in the shows' pictures: 11 more for each news, the throne and the
            // metal show, none for the crib.
            assert!((450..=900).contains(&before), "{before}");
            assert!((1100..=2000).contains(&after), "{after}");
        }
        TEST_NOW.with(|t| t.set(None));
    }

    #[test]
    fn a_homage_ends_under_its_videos_credit() {
        let (w, h) = (85, 48);
        let mut px = vec![0; w * h * 4];
        let now = Now { online: true, reading: Some(fixture()), checked: Some(10), seq: 1, ..Now::default() };
        let mut one = NumberOne::default();
        one.play(Due::Bump(bumps::Kind::Orbit), &now);
        let (mut drawn, mut ms, mut last) = (0, 0, Vec::new());
        while one.bumping() {
            if one.frame_as(20, &mut Canvas { w, h, px: &mut px }, false, &now, 10_000, &quiet(10_000), false) && one.bumping() {
                drawn += 1;
                last = px.clone();
            }
            ms += 20;
            assert!(ms < 20_000);
        }
        assert_eq!(drawn, 151, "its 150, and one with the credit, held");
        assert!((15_900..16_100).contains(&ms), "{ms}");
        assert!(ambient::credit(bumps::Kind::Orbit).contains(&crate::lang::ptv::TITLE_ORBIT.t().to_string()));
        let mut plain = vec![0; w * h * 4];
        Playing::put(&mut Canvas { w, h, px: &mut plain }, &bumps::picture(bumps::Kind::Orbit, 149, w, h, tank_of(&now)));
        assert_ne!(last, plain, "the credit's over it");
    }

    #[test]
    fn pms_bump_knows_the_bumps_and_the_shows() {
        assert_eq!(asked_for(3), Due::Bump(bumps::Kind::ALL[3]));
        // A show that isn't made is the next of everything instead.
        assert!(match asked_for(SHOW_CODES) {
            Due::Bump(_) => true,
            Due::Show(i) => SHOWS[i].play.is_some(),
        });
        assert!(bump_now(Some("nonsense"), Some("no such tv")).is_err_and(|e| e.contains("ident-tumble") && e.contains("news")));
        if on_air("news").is_none() {
            assert!(bump_now(Some("news"), Some("no such tv")).is_err_and(|e| e.contains("on the air")));
        }
    }

    /// Number One for `ms` from `from`, as a set runs it at 60 frames a second: resting until it's due (`due`, at most 250 ms), or
    /// never; with `playing` played first; its pictures going straight to the taskbar (`straight`) or not. The tank goes up at
    /// `rise`, and a resting set is told then (in the daemon it's within a rest). How many times it woke, and the pictures it sent,
    /// with when.
    fn watched_for(from: i64, ms: i64, rise: i64, playing: Option<Due>, resting: bool, straight: bool) -> (usize, Vec<(i64, Vec<u8>)>) {
        let (w, h) = (85, 48);
        let mut px = vec![0; w * h * 4];
        let mut one = NumberOne::default();
        one.set_straight(straight);
        let when = When { day: 20_000, hour: 3, second: 100, often: 0, seen: true, back: (0, 0), now_ms: 0 };
        let mut r = fixture();
        let mut now = Now { online: true, reading: Some(r.clone()), seq: 1, ..Now::default() };
        if let Some(due) = playing {
            one.play(due, &now);
        }
        let (mut at, mut last, mut wakes, mut sent) = (from, from, 0, Vec::new());
        while at < from + ms {
            if at >= rise && now.seq == 1 {
                r.urine = r.urine.map(|u| u + 1.0);
                // News, as took() would have it: the flash comes too.
                now = Now { reading: Some(r.clone()), seq: 2, flashes: Flashes { due: Some(Rise { seq: 2, at_ms: at }), shown: None }, ..now };
            }
            now.checked = Some(at / 1000 - 60);
            let drew = one.frame_as(at - last, &mut Canvas { w, h, px: &mut px }, false, &now, at, &When { now_ms: at as u64, ..when }, false);
            (last, wakes) = (at, wakes + 1);
            if drew {
                sent.push((at - from, px.clone()));
            }
            let wait = if resting && !drew { one.due().min(250) } else { 0 };
            let next = pms_screen::tick(at as u64, 60, wait as u64) as i64;
            at = if (at + 1..next).contains(&rise) { pms_screen::tick(rise as u64 - 1, 60, 0) as i64 } else { next };
        }
        (wakes, sent)
    }

    /// The pictures sent, each with when, one after another the same left out.
    fn changes(sent: Vec<(i64, Vec<u8>)>) -> Vec<(i64, Vec<u8>)> {
        let mut kept: Vec<(i64, Vec<u8>)> = Vec::new();
        for (at, px) in sent {
            if kept.last().is_none_or(|(_, last)| *last != px) {
                kept.push((at, px));
            }
        }
        kept
    }

    /// When the ISS next goes over, from the tests' moment.
    fn a_pass() -> i64 {
        (1_795_000_000_000i64..).step_by(1000).find(|at| ambient::moment(*at, ambient::Mood::default()).pass.is_some()).unwrap()
    }

    /// Ten minutes with the ISS going over in the middle and a rise after it, the skater, the cards and all, on a set whose pictures
    /// are frames of XAML.
    #[test]
    fn resting_it_shows_every_change_no_later_than_watching_every_frame() {
        rests_as_it_watches(&[(a_pass() - 300_000, 600_000, None, false)]);
    }

    /// Four of them on one whose pictures go straight to the taskbar.
    #[test]
    fn resting_it_shows_every_change_straight_to_the_taskbar() {
        rests_as_it_watches(&[(a_pass() - 60_000, 240_000, None, true)]);
    }

    /// A bump, and a show: the shows that are the same each time they're made, as the news reads the clock and the desk, and says what
    /// it's aired.
    #[test]
    fn resting_it_shows_every_change_of_the_bumps_and_shows() {
        let at = a_pass() + 900_000;
        rests_as_it_watches(&[(at, 20_000, Some(Due::Bump(bumps::Kind::Tumble)), false), (at, 20_000, Some(Due::Bump(bumps::Kind::Showroom)), true)]);
        let shows = ["metal", "throne", "crib"].map(|name| SHOWS.iter().position(|s| s.name == name).map(Due::Show));
        rests_as_it_watches(&shows.map(|show| (at, 30_000, show, false)));
    }

    /// Each of `runs` (from when, for how long, what plays first, and whether its pictures go straight to the taskbar) on a set that
    /// rests and on one that looks at every frame: the same pictures, each no later.
    fn rests_as_it_watches(runs: &[(i64, i64, Option<Due>, bool)]) {
        let pass = a_pass();
        for (from, ms, playing, straight) in runs.iter().cloned() {
            let rise = pass + 30_000;
            // (Side by side, each on a thread of its own, as a set is: some of what's on is kept by the thread.)
            let [(awake_woke, awake), (rested_woke, rested)] = std::thread::scope(|s| {
                [false, true].map(|resting| s.spawn(move || watched_for(from, ms, rise, playing, resting, straight))).map(|set| set.join().unwrap())
            });
            let (awake, rested) = (changes(awake), changes(rested));
            assert!(awake.len() > 10, "something happens: {}", awake.len());
            assert_eq!(awake.len(), rested.len(), "the same pictures: {:?} against {:?}", awake.iter().map(|p| p.0).collect::<Vec<_>>(), rested.iter().map(|p| p.0).collect::<Vec<_>>());
            for ((a, pa), (r, pr)) in awake.iter().zip(&rested) {
                assert!(pa == pr && *r >= *a && r - a <= 17, "at {a} ms watching every frame, {r} ms resting");
            }
            println!("{ms} ms, {playing:?}, straight {straight}: {awake_woke} frames looked at, against {rested_woke} resting, for {} pictures", rested.len());
            // A set that rests wakes for his steps (and once more after each picture, to see there's no other), and little else: a
            // fifth as often at most where they're 5 a second. Where they're 15 he's in a move most of the time now (a line every
            // round, the pogo), so it's two wakes a picture and at most one more a second, and never half as often as watching.
            if playing.is_none() {
                if straight {
                    assert!(rested_woke < 2 * rested.len() + ms as usize / 1000 && rested_woke * 2 < awake_woke, "{rested_woke} against {awake_woke}, for {} pictures", rested.len());
                } else {
                    assert!(rested_woke * 5 < awake_woke, "{rested_woke} against {awake_woke}");
                }
            }
        }
    }

    /// The pictures sent in `minutes` of the main program with nothing playing, as `now` and `when` have it, on a set whose pictures
    /// go straight to the taskbar (`straight`) or are each a frame of XAML for the whole taskbar: woken as a set is, resting till
    /// it's due (a quarter second at most) on the ticks of 60 a second. And how many steps the skater's picture had in them
    /// (`SKATE_STEPS`).
    fn pictures_in(minutes: i64, now: &Now, when: When, straight: bool, w: usize, h: usize) -> (usize, usize) {
        let mut px = vec![0; w * h * 4];
        let mut one = NumberOne::default();
        one.set_straight(straight);
        let mut now = now.clone();
        let from = 1_795_000_000_000i64;
        let (mut at, mut last, mut sent, mut steps) = (from, from, 0, 0);
        while at < from + minutes * 60_000 {
            now.checked = Some(at / 1000 - 60);
            let stood = one.skater.ms;
            sent += usize::from(one.frame_as(at - last, &mut Canvas { w, h, px: &mut px }, false, &now, at, &When { now_ms: at as u64, ..when }, false));
            steps += usize::from(one.skater.ms != stood);
            last = at;
            at = pms_screen::tick(at as u64, 60, one.due().min(250) as u64) as i64;
        }
        (sent, steps)
    }

    /// Half an hour of PTV on a set, the clock and all, from `second` seconds into the day: the main program's pictures, and the bumps'
    /// and shows'. Three sets have ten minutes of it each, side by side: one set's half hour is by far the longest of all the tests.
    fn half_an_hour_on_a_set(second: i64) -> (usize, usize) {
        std::thread::scope(|s| {
            let thirds = [0, 600, 1_200].map(|later| s.spawn(move || ten_minutes_on_a_set(second + later)));
            thirds.map(|t| t.join().unwrap()).into_iter().fold((0, 0), |(main, bumped), (m, b)| (main + m, bumped + b))
        })
    }

    /// Ten of them: every picture it sends, resting until it's due as a set does, with somebody there to see it.
    fn ten_minutes_on_a_set(second: i64) -> (usize, usize) {
        let mut why = std::collections::BTreeMap::<&str, usize>::new();
        SHOWROOM.store(true, Ordering::Relaxed);
        let (w, h) = (85, 48);
        let mut px = vec![0; w * h * 4];
        let mut one = NumberOne::default();
        let mut now = Now { online: true, reading: Some(fixture()), checked: Some(1_000), seq: 1, ..Now::default() };
        let from = 1_795_000_000_000i64.div_euclid(3_600_000) * 3_600_000;
        let (mut at, mut last, mut main, mut bumped) = (from, from, 0, 0);
        while at < from + 600_000 {
            let clock = second + (at - from) / 1000;
            let when = When { day: 20_000, hour: clock.div_euclid(3600), second: clock.rem_euclid(3600), often: 0, seen: true, back: (0, 0), now_ms: at as u64 };
            // What's in the shows goes by this clock too, not by the hour the test's run at.
            TEST_NOW.set(Some(when));
            TEST_UNIX.set(Some(at / 1000));
            now.checked = Some(at / 1000 - 60);
            if one.frame_as(at - last, &mut Canvas { w, h, px: &mut px }, false, &now, at, &when, true) {
                if one.shown.is_some() { main += 1 } else { bumped += 1 }
                if let Some((s, ..)) = &one.shown {
                    let k = if s.call.is_some() { "call" } else if s.bug.back.is_some() { "back" } else if s.bug.mv.is_some() { "move" } else if s.lower.as_ref().is_some_and(|l| l.bug) { "up next" } else if s.credit.is_some() { "credit" } else if s.lower.is_some() { "lower" } else { "other" };
                    *why.entry(k).or_default() += 1;
                }
            }
            last = at;
            at = pms_screen::tick(at as u64, 60, one.due().min(250) as u64) as i64;
        }
        TEST_NOW.set(None);
        TEST_UNIX.set(None);
        println!("{why:?}");
        (main, bumped)
    }

    /// Half an hour of the clock on a set whose pictures are frames of XAML, with somebody there. Before the skater the main program
    /// was 380 to 580 pictures an hour (the beats' 350 to 400, the bug's calls of UP NEXT and its coming back after each bump); now
    /// it's his steps for as long as the main program's on, some nine tenths of the time, five a second in a move and two at rest:
    /// about 16,000 an hour, where five a second all through would be 18,000 (the camera's three seconds easing round to the home
    /// shot after each move are stepped as a move is). The bumps and shows are what they were, some 1,100 to 1,300 an hour, YOU ARE
    /// WATCHING a dozen of those.
    fn a_set_costs_what_its_parts_do(second: i64) {
        let (main, bumped) = half_an_hour_on_a_set(second);
        println!("half an hour on a set from {second} s: {main} pictures of the main program, {bumped} of bumps and shows, {} in all", main + bumped);
        assert!((4_000..=8_750).contains(&main), "{main}");
        assert!((400..=900).contains(&bumped), "{bumped}");
    }

    /// By day, over the hour (a feature).
    #[test]
    fn a_set_costs_what_its_parts_do_by_day() {
        a_set_costs_what_its_parts_do(9 * 3600 - 60);
    }

    /// By night, over the other half of it (the metal show).
    #[test]
    fn a_set_costs_what_its_parts_do_by_night() {
        a_set_costs_what_its_parts_do(23 * 3600 + 29 * 60);
    }

    #[test]
    fn a_viewer_who_sits_still_or_has_the_card_up_sees_him_skate() {
        // A viewer sitting still, the mouse left alone, mustn't see the set and the Media Pimper's card freeze on one picture:
        // a minute, or nine, without the keyboard or the mouse is somebody watching; ten is somebody gone, but never with the card up.
        let when = When { day: 20_000, hour: 3, second: 100, often: 0, seen: true, back: (0, 0), now_ms: 0 };
        let filling = Now { online: true, reading: Some(fixture()), seq: 1, ..Now::default() };
        let skating = |seen: bool| pictures_in(1, &filling, When { seen, ..when }, true, 64, 48).0;
        for idle in [0, 61_000, 2 * 60_000, 9 * 60_000] {
            let here = crate::money::watching(idle, false, false);
            assert!(seen(true, false, here, false), "{idle} ms without the mouse is still somebody watching");
            assert!(skating(seen(true, false, here, false)) > 100, "and he skates on");
        }
        let gone = crate::money::watching(10 * 60_000, false, false);
        assert!(!seen(true, false, gone, false) && skating(seen(true, false, gone, false)) <= 2, "away: he holds still");
        // The card up, he's watched: gone or not, on battery or not, the display or the lock aside.
        for (here, battery) in [(true, false), (false, false), (true, true), (false, true)] {
            assert!(seen(true, battery, here, true), "the card's up");
        }
        assert!(skating(seen(true, true, gone, true)) > 100, "on the card he skates on");
        // On battery with nobody's card up, as before: still. And switched off, nothing.
        assert!(!seen(true, true, true, false) && !seen(false, false, true, true));
    }

    /// Somebody there and nothing playing, for the skater's cost; and the tank filling.
    fn filling() -> (When, Now) {
        (When { day: 20_000, hour: 3, second: 100, often: 0, seen: true, back: (0, 0), now_ms: 0 }, Now { online: true, reading: Some(fixture()), seq: 1, ..Now::default() })
    }

    /// Ten minutes of the main program with somebody there and nothing playing. Before the skater an hour of it was 350 to 400
    /// pictures: the beats' (lower thirds, the bug's moves, the astronaut's fidgets and gags) and the ISS going over. Now it's the
    /// skater's steps: 15 a second in a move and 5 at rest where the set's pictures go straight to the taskbar on the graphics card (a
    /// frame costs Explorer nothing there), 5 and 2 where each is a frame of XAML for the whole taskbar; and over them what's left of
    /// the beats, most of them on a step of his anyway. No more than his steps and the beats': he's never drawn faster than
    /// `SKATE_STEPS` says.
    fn the_skater_costs_his_steps(straight: bool) {
        let (when, filling) = filling();
        let (sent, steps) = pictures_in(10, &filling, when, straight, 64, 48);
        let (moving, resting) = SKATE_STEPS[usize::from(straight)];
        println!("ten minutes, filling, straight {straight}: {sent} pictures, for {steps} steps of his (in a move all through it would be {}, at rest all through {})", 36_000 / moving, 36_000 / resting);
        assert!(steps as i64 <= 36_000 / moving && steps as i64 >= 36_000 / resting, "{steps}");
        assert!(sent <= steps + 70 && sent >= steps / 2, "{sent} pictures for {steps} steps");
    }

    #[test]
    fn the_skater_costs_what_his_steps_do_straight_to_the_taskbar() {
        the_skater_costs_his_steps(true);
    }

    #[test]
    fn the_skater_costs_what_his_steps_do_in_xaml() {
        the_skater_costs_his_steps(false);
    }

    #[test]
    fn the_skater_costs_nothing_with_nobody_there_and_next_to_nothing_with_no_signal() {
        let (when, filling) = filling();
        // Nearly full while the processor distills, where each picture is a frame of XAML. And with the signal lost, the stand-by card
        // (standby.rs) after its slide: still, he's under it, so next to nothing.
        let mut r = fixture();
        r.urine = Some(91.0);
        r.processor = Some(DISTILLING);
        let bursting = Now { reading: Some(r.clone()), ..filling.clone() };
        let (sent, steps) = pictures_in(5, &bursting, when, false, 64, 48);
        println!("five minutes, bursting: {sent} pictures, for {steps} steps of his");
        assert!(sent <= steps + 50 && sent >= steps / 3, "bursting: {sent} pictures for {steps} steps");
        r.signal = Some(false);
        let lost = Now { reading: Some(r), ..filling.clone() };
        let (sent, _) = pictures_in(10, &lost, when, false, 64, 48);
        assert!(sent <= 60, "lost: {sent} pictures");
        for straight in [true, false] {
            // With nobody there, he holds still on either kind of set: the first picture, and no more.
            assert!(pictures_in(60, &filling, When { seen: false, ..when }, straight, 64, 48).0 <= 2, "nobody about: still");
            // With the bumps switched off, he skates as he does with them on: he's the main program, not a bump.
            let (sent, steps) = pictures_in(3, &filling, When { often: 2, ..when }, straight, 64, 48);
            assert!(sent >= steps / 2 && sent <= steps + 40, "the bumps off: {sent} pictures for {steps} steps");
        }
    }

    /// For measuring: an hour of the main program on a set, with somebody there and no bumps, woken as a set wakes (at most every
    /// 250 ms, tv.rs's `REST_MS`, sooner when it's due, on the ticks of 60 a second), each wake taking the station's state as a set's
    /// does (a copy of it): this thread's cycles a second, the pictures it sent and how often it woke. Filling, distilling while
    /// nearly full, and lost; at 100% and 200%. Without what tv.rs and the screen add to a frame, the same before and after.
    #[test]
    #[ignore = "a bench: prints what the main program costs a set"]
    fn bench_the_main_program_on_a_set() {
        use windows::Win32::System::{Threading::GetCurrentThread, WindowsProgramming::QueryThreadCycleTime};
        let cycles = || {
            let mut c = 0u64;
            let _ = unsafe { QueryThreadCycleTime(GetCurrentThread(), &mut c) };
            c
        };
        let mut r = fixture();
        let filling = Now { online: true, reading: Some(r.clone()), checked: Some(1_000), seq: 1, ..Now::default() };
        r.urine = Some(91.0);
        r.processor = Some(DISTILLING);
        let bursting = Now { reading: Some(r.clone()), ..filling.clone() };
        r.signal = Some(false);
        let lost = Now { reading: Some(r), ..filling.clone() };
        for (what, now) in [("filling", &filling), ("full, distilling", &bursting), ("lost", &lost)] {
            for (w, h) in [(85, 48), (170, 96)] {
                let mut px = vec![0; w * h * 4];
                let mut one = NumberOne::default();
                let from = 1_795_000_000_000i64.div_euclid(3_600_000) * 3_600_000;
                let (mut at, mut last, mut pictures, mut wakes) = (from, from, 0, 0);
                let c0 = cycles();
                while at < from + 3_600_000 {
                    let when = When { day: 20_000, hour: 15, second: (at - from) / 1000, often: 0, seen: true, back: (0, 0), now_ms: at as u64 };
                    let mut now = now.clone();
                    now.checked = Some(at / 1000 - 60);
                    let drew = one.frame_as(at - last, &mut Canvas { w, h, px: &mut px }, false, &now, at, &when, false);
                    pictures += usize::from(drew);
                    wakes += 1;
                    last = at;
                    let rest = if drew { 0 } else { one.due().clamp(0, 250) };
                    at = pms_screen::tick(at as u64, 60, rest as u64) as i64;
                }
                let spent = cycles() - c0;
                println!("{what:17} {w}x{h}: {:7.0} k cycles a second, {pictures:4} pictures and {wakes:6} wakes an hour, {:5.1} k cycles a wake", spent as f64 / 3600.0 / 1000.0, spent as f64 / wakes as f64 / 1000.0);
            }
        }
    }

    #[test]
    fn lost_the_hud_keeps_the_level_and_says_how_long_its_been_gone_and_a_gag() {
        use crate::lang::ptv as p;
        let since = 1_795_000_000_000;
        let gags: Vec<&str> = LOS_GAGS.iter().map(|g| g.t()).collect();
        assert_eq!(los_line(since, since + 400), p::LOS_FOR.with(&[("time", &"0:00")]));
        assert!(gags.contains(&los_line(since, since + 12_000).as_str()));
        assert_eq!(los_line(since, since + 2 * 60_000 + 27_000), p::LOS_FOR.with(&[("time", &"2:27")]));
        assert_eq!(los_line(since, since + 11 * 60_000 + 5_000), p::LOS_FOR.with(&[("time", &ambient::span(665))]), "minutes, past ten");
        // The gags dealt round, all of them before any again.
        let mut dealt: Vec<String> = (0..LOS_GAGS.len() as i64).map(|n| los_line(since, since + (20 * n + 10) * 1000)).collect();
        dealt.sort();
        dealt.dedup();
        assert_eq!(dealt.len(), LOS_GAGS.len());
        // Every one of them is nine letters at most at one dot (the HUD's small line, at the smallest size), in every language.
        for l in 0..crate::lang::LANGUAGES.len() {
            for line in LOS_GAGS.iter().map(|g| g.of(l).to_string()).chain(["9:50", "99H"].map(|time| crate::lang::fill(p::LOS_FOR.of(l), &[("time", &time)]))) {
                assert!(look::text_width(&line, 1) <= 37 && look::fits(&line), "{line:?}");
            }
        }
        // On a set: the slide for its first four seconds while somebody's there, then the level, grey, with the line under it.
        SHOWROOM.store(true, Ordering::Relaxed);
        let (w, h) = (85, 48);
        let mut px = vec![0; w * h * 4];
        let mut r = fixture();
        r.signal = Some(false);
        let now = Now { online: true, reading: Some(r), checked: Some(since / 1000 - 60), seq: 1, ..Now::default() };
        let seen = When { day: 20_000, hour: 9, second: 1000, often: 0, seen: true, back: (0, 0), now_ms: since as u64 };
        let mut one = NumberOne::default();
        one.frame_as(16, &mut Canvas { w, h, px: &mut px }, false, &now, since, &seen, true);
        let first = one.shown.as_ref().map(|s| s.0.clone()).unwrap();
        assert!(first.slide.is_some() && first.words == "29%" && first.lost);
        one.frame_as(16, &mut Canvas { w, h, px: &mut px }, false, &now, since + SLIDE_MS, &When { second: 1004, now_ms: (since + SLIDE_MS) as u64, ..seen }, true);
        let after = one.shown.as_ref().map(|s| s.0.clone()).unwrap();
        assert!(after.slide.is_none() && after.aside.0.is_some() && after.lower.is_some(), "the stand-by's lower third, the line under the level");
        let mut nobody = NumberOne::default();
        nobody.frame_as(16, &mut Canvas { w, h, px: &mut px }, false, &now, since, &When { seen: false, ..seen }, true);
        assert!(nobody.shown.as_ref().is_some_and(|s| s.0.slide.is_none()), "nobody about: no slide");
    }

    #[test]
    fn the_mystery_ships_lower_third_needs_the_corner_free_as_the_bugs_call_does() {
        SHOWROOM.store(true, Ordering::Relaxed);
        let mood = ambient::Mood { level: 29.0, ..ambient::Mood::default() };
        // The mystery ship with its sample taken, some way into a day (it comes every three hours).
        let start = 1_795_000_000_000i64;
        let at = (start..).step_by(250).find(|at| ambient::moment(*at, mood).caption.is_some()).unwrap();
        let (caption, began) = ambient::moment(at, mood).caption.unwrap();
        let from = began.div_euclid(1000) * 1000 - 2000;
        let captioned = |sent: &[(i64, Scene)]| sent.iter().any(|(_, s)| s.lower.as_ref().is_some_and(|l| l.line == caption.line()));
        // The corner's free: it's up, in place of the bug.
        assert!(captioned(&around(&mut NumberOne::default(), from, 1000, 9_000, true)), "{caption:?}");
        // The credit had the corner as its beat began: not at all, though the credit's gone a moment after.
        let mut credited = NumberOne { rotation: Some(began + 300 - ROTATION_MS), ..NumberOne::default() };
        assert!(!captioned(&around(&mut credited, from, 1000, 9_000, true)));
        // UP NEXT is due before the beat's over: not at all, and UP NEXT has the corner when it's due.
        let slot = 15 * 60;
        let second = slot - NEXT_UP - 2 - (began - from) / 1000;
        let sent = around(&mut NumberOne::default(), from, second, 9_000, true);
        assert!(!captioned(&sent) && sent.iter().any(|(_, s)| s.lower.as_ref().is_some_and(|l| l.bug)), "UP NEXT's");
    }

    #[test]
    fn a_rise_drops_into_the_sight_glass_and_a_flush_takes_the_bug_down_the_drain_and_the_skater_is_told_of_both() {
        let (w, h) = (85, 48);
        let mut px = vec![0; w * h * 4];
        let mut one = NumberOne::default();
        // Somebody's there, at a moment with none of the channel's beats on for a while.
        let from = (1_795_000_000_000i64..).step_by(1000).find(|at| (0..12_000).step_by(50).all(|ms| ambient::moment(at + ms, ambient::Mood::default()) == ambient::Moment::default())).unwrap();
        let mut now = Now { online: true, reading: Some(fixture()), checked: Some(from / 1000 - 60), seq: 1, ..Now::default() };
        // The scenes of the pictures it sends, looked at every 33 ms from `at` for `ms`.
        let mut run = |one: &mut NumberOne, now: &Now, at: i64, ms: i64| -> Vec<Scene> {
            (0..ms / 33).filter_map(|k| one.frame_as(33, &mut Canvas { w, h, px: &mut px }, false, now, at + k * 33, &When { seen: true, ..quiet(at + k * 33) }, false).then(|| one.shown.as_ref().map(|s| s.0.clone())).flatten()).collect()
        };
        // Each thing `of` the scenes had, in order, one after another the same left out.
        fn steps<T: PartialEq>(sent: &[Scene], of: impl Fn(&Scene) -> Option<T>) -> Vec<T> {
            let mut all: Vec<T> = sent.iter().filter_map(of).collect();
            all.dedup();
            all
        }
        assert!(!run(&mut one, &now, from, 100).is_empty());
        // It goes up: the new number at once, a drop into the sight glass a stage at a time, and the bug's P filled with it, a row
        // at a time, for the two seconds; and the skater's told when, for his next rest (skate/).
        now.seq = 2;
        now.reading.as_mut().unwrap().urine = Some(30.0);
        let sent = run(&mut one, &now, from + 1_000, 4_000);
        assert!(sent.iter().all(|s| s.words == "30%") && sent[0].drop == Some(0), "{:?}", sent[0]);
        assert_eq!(steps(&sent, |s| s.drop), [0, 1, 2, 3, 4, 5]);
        assert_eq!(steps(&sent, |s| s.bug.rise), [1, 2], "30%: two of its six rows");
        assert_eq!(steps(&sent, |s| s.skate.ask.went), [from + 1_000]);
        let shown = |one: &NumberOne| one.shown.as_ref().map(|s| s.0.clone()).unwrap();
        let last = shown(&one);
        assert!(last.drop.is_none() && last.bug.rise.is_none() && last.skate.live && last.skate.ms > from + 4_000, "{last:?}");
        // A flush: FLUSH! under the number, the bug down the drain, round it and back up, and the skater told.
        now.flushed = Some(from / 1000 + 6);
        now.reading.as_mut().unwrap().urine = Some(4.0);
        now.seq = 3;
        let sent = run(&mut one, &now, from + 6_000, 5_000);
        assert!(sent.iter().all(|s| s.small.as_deref() == Some(crate::lang::ptv::FLAG_FLUSH.t())));
        let frames = steps(&sent, |s| s.bug.flush);
        assert_eq!(frames[..7], [0, 1, 2, 3, 4, 5, 6], "sinking: {frames:?}");
        assert_eq!(frames[frames.len() - 4..], [10, 11, 12, 13], "and back up: {frames:?}");
        assert!(frames[7..frames.len() - 4].iter().all(|f| (6..10).contains(f)), "the drain turning: {frames:?}");
        assert_eq!(steps(&sent, |s| s.skate.ask.flush), [from + 6_000]);
        assert!(sent.last().is_some_and(|s| s.bug.flush.is_none()));
        // And a quarter of a minute on, he's no longer told of either.
        run(&mut one, &now, from + 22_000, 1_000);
        assert!(shown(&one).skate.ask.went.is_none() && shown(&one).skate.ask.flush.is_none(), "{:?}", shown(&one).skate);
    }

    /// With its card up on the main program, the set looks in at the card's pace (`feed_due`) to give the feed its clock; what a look
    /// that draws nothing costs the set's thread, for measuring (built optimized).
    #[test]
    #[ignore = "measures"]
    fn what_looking_in_for_the_card_costs_the_set() {
        let (w, h) = (85, 48);
        let mut px = vec![0; w * h * 4];
        let mut one = NumberOne::default();
        let at = 1_795_000_000_000i64.div_euclid(60_000) * 60_000;
        let now = Now { online: true, reading: Some(fixture()), checked: Some(at / 1000 - 60), seq: 1, flushed: Some(at / 1000 - 3 * 3600), ..Now::default() };
        let when = |at: i64| When { day: 20_000, hour: 16, second: 40 * 60 + (at / 1000).rem_euclid(5), often: 0, seen: false, back: (0, 0), now_ms: at as u64 };
        one.frame_as(16, &mut Canvas { w, h, px: &mut px }, false, &now, at, &when(at), false);
        let (c, mut drew, n) = (gpu::cycles(), 0, 1000);
        for i in 1..=n {
            let t = at + i * feed::DRIFT_MS;
            drew += usize::from(one.frame_as(feed::DRIFT_MS, &mut Canvas { w, h, px: &mut px }, false, &now, t, &when(t), false));
            assert!(one.feed_due() <= feed::DRIFT_MS && one.feed_moment().is_some());
        }
        println!("a look in: {:.3} M cycles ({drew} of {n} drew a picture)", (gpu::cycles() - c) as f64 / 1e6 / n as f64);
    }

    #[test]
    fn the_bottom_line_rides_the_scene_for_the_card_and_is_never_a_picture_for_a_set() {
        let (w, h) = (85, 48);
        let mut px = vec![0; w * h * 4];
        let mut one = NumberOne::default();
        let at = 1_795_000_000_000i64.div_euclid(60_000) * 60_000 - 1_000;
        let now = Now { online: true, reading: Some(fixture()), checked: Some(at / 1000 - 60), seq: 1, flushed: Some(at / 1000 - 3 * 3600), ..Now::default() };
        // Nobody about, so that nothing else moves, nor the skater: a second to 16:40, and 16:40.
        let when = |at: i64, second: i64| When { day: 20_000, hour: 16, second, often: 0, seen: false, back: (0, 0), now_ms: at as u64 };
        let stats = |one: &NumberOne| match one.feed_moment() {
            Some(feed::Moment::Main(scene, _)) => scene.stats,
            _ => look::Stats::default(),
        };
        assert!(one.frame_as(16, &mut Canvas { w, h, px: &mut px }, false, &now, at, &when(at, 39 * 60 + 59), false));
        let before = stats(&one);
        assert_eq!((before.waste, before.drink, before.signal, before.clock), (Some(81), Some(67), Some(true), Some(16 * 60 + 39)));
        assert_eq!((before.processor.map(|p| p.0), before.flush), (Some(32), Some(look::Flush::Ago(look::Span::Hours(3)))));
        assert!(!one.frame_as(1_000, &mut Canvas { w, h, px: &mut px }, false, &now, at + 1_000, &when(at + 1_000, 40 * 60), false), "no picture for the set");
        assert_eq!(stats(&one).clock, Some(16 * 60 + 40), "but the card's told");
        // A lower third saying one of them has it lit on the line.
        let mood = ambient::Mood { level: 29.0, ..ambient::Mood::default() };
        let card = (at..).step_by(100).find(|t| ambient::moment(*t, mood).lower.is_some()).unwrap();
        let mut lit = NumberOne::default();
        let seen = When { seen: true, now_ms: card as u64, ..when(card, 1000) };
        lit.frame_as(16, &mut Canvas { w, h, px: &mut px }, false, &now, card, &seen, false);
        let (scene, ..) = lit.shown.clone().unwrap();
        let said = scene.lower.map(|l| l.line).unwrap_or_default();
        match stats(&lit).spot {
            Some(look::Stat::Waste) => assert!(said.contains("81")),
            Some(look::Stat::Drink) => assert!(said.contains("67")),
            Some(look::Stat::Processor | look::Stat::Flush) => assert!(!said.is_empty()),
            Some(look::Stat::Signal | look::Stat::Miles) => panic!("{said}"),
            None => assert!(said == crate::lang::ptv::FROM_ORBIT.t() || said.is_empty(), "{said}"),
        }
    }

    #[test]
    fn an_open_comes_ahead_of_a_show_but_not_the_news_nor_a_break() {
        let (w, h) = (85, 48);
        let now = Now { online: true, reading: Some(fixture()), checked: Some(1_000), seq: 1, ..Now::default() };
        let card = |lines: &[&str]| {
            let mut px = vec![0; w * h * 4];
            look::slate(&mut Canvas { w, h, px: &mut px }, lines);
            px
        };
        use crate::lang::ptv as p;
        // The open's card: its disc of PEE yellow, a good part of the picture.
        let opened = |pictures: &[Vec<u8>]| pictures.iter().any(|px| px.chunks(4).filter(|c| [c[2], c[1], c[0]] == look::PEE).count() > w * h / 8);
        let discretion = card(&[p::DISCRETION_1.t(), p::DISCRETION_2.t(), p::DISCRETION_3.t(), p::DISCRETION_4.t()]);
        // The pictures of its first six seconds, after the main program: the card, the tape's tracking, and then what plays.
        let first = |name: &str| -> Vec<Vec<u8>> {
            let mut px = vec![0; w * h * 4];
            let mut one = NumberOne::default();
            one.frame_as(33, &mut Canvas { w, h, px: &mut px }, false, &now, 1_000_000, &quiet(1_000_000), false);
            one.play(Due::Show(on_air(name).unwrap()), &now);
            let mut kept = Vec::new();
            for k in 0..400 {
                if one.frame_as(if k == 0 { 0 } else { 16 }, &mut Canvas { w, h, px: &mut px }, false, &now, 1_000_000, &quiet(1_000_000), false) {
                    kept.push(px.clone());
                }
            }
            kept
        };
        for name in ["throne", "crib", "unflushed"] {
            assert!(opened(&first(name)), "{name}");
        }
        let late = first(LATE);
        assert!(late.contains(&discretion) && opened(&late), "the metal show: viewer discretion, then its open");
        for name in ["news", BREAK] {
            let pictures = first(name);
            assert!(!opened(&pictures) && !pictures.contains(&discretion), "{name}");
        }
    }
}

