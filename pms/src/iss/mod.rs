//! Channel 37, Number One: the International Space Station's urine tank, on the TV. NASA's ISSLive! telemetry, by way of
//! Lightstreamer, inspired by pISSStream (by Jaennaet), whose idea it is; none of its code. On the screen: an astronaut, his flag
//! planted, and the flag's the tank (look.rs).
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
//! - **What moves:** the flag rippling for 2 s when a new value comes (the pee sloshing, and a drop falling in if it rose), and
//!   the flush's whirlpool for 3 s; and, while somebody's at the PC, a little now and then (ambient.rs): the astronaut fidgets,
//!   the ISS goes over, lower thirds pop on, the bug drips. Between those, nothing is sent: each new picture costs Explorer a
//!   frame for the whole taskbar. Over it, as a TV show's graphics: LIVE, TAPE DELAY or LOS, top left.
//! - **A flush**, a drain from 30% or more reaching its bottom (plan.rs): FLUSH! on the flag while it's still low, for up to a
//!   quarter of an hour, a homage on a toilet, and a notification unless you've said not (`[iss] notify_flush`).
//! - **A click** takes the flag round the station's other water, 5 s each: the waste water, then the drinking water, then back.
//!   Switched off, it opens the settings where it's switched on.
//! - `PMS_ISS_SOURCE`, for trying it: a file whose text is taken as the server's answer, read again every few seconds and never
//!   sent anywhere, the channel on whatever the settings say. And `PMS_ISS_HERE`: somebody's taken to be at the PC (what's
//!   only done or shown while somebody is, a news flash or being live, can be tried on a PC nobody's touching).
//!
//! - **PTV's bumps** (bumps.rs, drawn by solid.rs) and **shows** (`SHOWS`) take the picture over for a while, by the programming
//!   clock (`CLOCK`, local time): a homage on the hour and its video's credit after it, the news at :07 and :37, an ident at :15,
//!   :30 and :45, a feature at :25 (late at night, the metal show); and an ident when somebody's back after ten minutes away, a
//!   homage on a toilet when the station flushes, and the showroom the first time the channel's watched in a run. Each kind's
//!   dealt round without repeats, by a hash of the day and the turn. "UP NEXT" says what's coming half a minute before, and the
//!   tape's tracking goes for two frames going into it. Only while somebody'd see one (switched on, not on battery, somebody at
//!   the PC, the set awake and in sight), each in its first minute or not at all, and those that come of something happening not
//!   on top of another. `[iss] bumps` says how often ("often", "hourly" for the homages on the hour only, or "off", which keeps
//!   the main program still too); `pms bump` and the key on the remote's card play one now, whatever it says.

mod ambient;
pub mod bumps;
mod crib;
pub mod look;
mod metal;
mod news;
pub mod plan;
mod planets;
mod reel;
mod solid;
mod stars;
mod throne;
pub mod tlcp;

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use crate::lang::iss as t;
use crate::tv::Canvas;
use look::{Card, Fill, OnAir, Scene, Tone};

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
/// How long the flag ripples, and the whirlpool turns, in ms; and how often a frame of either is drawn.
const RIPPLE_MS: i64 = 2000;
const WHIRL_MS: i64 = 3000;
const ANIMATED_MS: i64 = 66;
/// How long the tour shows each of the other tanks.
const TOUR_MS: i64 = 5000;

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
fn orbit(known: &tlcp::Known, now: i64) -> Option<Orbit> {
    let three = |items: [&str; 3]| -> Option<[f64; 3]> { Some([known.number(items[0], "Value")?, known.number(items[1], "Value")?, known.number(items[2], "Value")?]) };
    let (r, metres) = (three(tlcp::POSITION)?, three(tlcp::VELOCITY)?);
    let v = metres.map(|m| m / 1000.0);
    let size = |a: [f64; 3]| (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
    let at = known.number(tlcp::POSITION[0], "TimeStamp").and_then(|s| tlcp::when(s, now))?;
    ((6500.0..7500.0).contains(&size(r)) && (6.5..8.5).contains(&size(v))).then_some(Orbit { r, v, at })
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
    /// Counts the tank's new values: one more, and the flag ripples.
    pub seq: u64,
    /// When it was last emptied, as seen here.
    pub flushed: Option<i64>,
    /// When it'll be empty, while it drains (seconds since 1970), as the schedule last worked it out; and whether it's watched
    /// live.
    pub empty_at: Option<i64>,
    pub live: bool,
    /// The news flashes, which every set shares.
    pub flashes: Flashes,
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
}

static FEED: Mutex<Feed> = Mutex::new(Feed { now: Now { online: false, reading: None, checked: None, failures: 0, seq: 0, flushed: None, empty_at: None, live: false, flashes: Flashes { due: None, shown: None } }, plan: plan::Plan::new(), step: None, news: false, went: None, went_told: None });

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
}

/// Before the settings are known: off, and quiet.
const QUIET: Wanted = Wanted { bumps: 2, online: false, notify: false, battery: false, always: false, notify_went: false };
static WANTED: Mutex<Wanted> = Mutex::new(QUIET);
/// Whether the checker's running.
static RUNNING: AtomicBool = AtomicBool::new(false);
/// When the last check was begun, for a checker started again not to check again too soon.
static LAST_TRY: Mutex<Option<Instant>> = Mutex::new(None);

fn unix() -> i64 {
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
        *w = Wanted { bumps: BUMPS.iter().position(|b| *b == iss.bumps).unwrap_or(0), online: iss.online && sets > 0, notify: iss.notify_flush, battery, always: iss.always_live, notify_went: iss.notify_went };
    }
    presence();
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

/// An answer's come: what's new in it, a flush if it's one.
fn took(feed: &mut Feed, r: Reading, now: i64, notify: bool) {
    let before = feed.now.reading.as_ref().and_then(|r| r.urine);
    if let Some(level) = r.urine {
        if before != Some(level) {
            feed.now.seq += 1;
            // Gone up, and fresh: the first reading has nothing to have gone up from, and one the station says changed a while ago,
            // or that it has no signal for, is a tape of something old. A set on the channel sees the rise when it next looks;
            // one on another channel only learns of it from here (Tv::breaking_news).
            let fresh = r.urine_at.is_none_or(|at| now - at < FRESH) && r.signal != Some(false);
            // And not a waver: while it's draining the level goes up one and down again by itself (6, 7, 6, 7, 6 at the bottom
            // on 17 November), and that's nobody going. Up two or more is, even then; and so is any rise while it fills.
            let draining = matches!(feed.step, Some((plan::Step { doing: plan::Doing::Draining(_), .. }, _)));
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
    feed.now.failures = 0;
}

/// A look, or a live poll, that got nothing: once for one that couldn't be reached, three times over for a server that
/// answered and said no (`REFUSED`), which is then left alone for 8 minutes the first time and an hour the second.
fn failed(why: &str) {
    if let Ok(mut feed) = FEED.lock() {
        let before = feed.now.failures;
        feed.now.failures = before.saturating_add(if why.starts_with(REFUSED) { 3 } else { 1 });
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
    match ask(&tlcp::snapshot(), Duration::from_secs(20)).and_then(|a| read(&a, &subs, &mut known)) {
        Ok(_) if !known.is_empty() => answered(with_last(&known)),
        Ok(_) => failed("an answer with nothing in it"),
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
            // every few seconds (as it was until 2026-11-28: nothing counted here, and the next session's snapshot cleared
            // what had been).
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
    now.reading.as_ref().and_then(|r| r.urine).map_or(0.29, |v| (v / 100.0).clamp(0.0, 1.0))
}

/// A level, as the flag says it.
fn percent(level: Option<f32>) -> String {
    level.map_or_else(|| "??".to_string(), |v| format!("{}%", v.round() as i64))
}

/// Which of the other tanks the tour's on.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tank {
    Waste,
    Water,
}

/// The picture, as `now` has it: on the tour, if it's on; `phase` and `ripple` for the flag (ripple: how much of it is left),
/// `turn` for a flush's whirlpool.
pub fn scene(now: &Now, tour: Option<Tank>, ripple: Option<(f32, f32)>, turn: f32, at: i64) -> Scene {
    let plain = Scene { ripple, ..Scene::default() };
    if !now.online {
        return Scene { words: "OFF".into(), bar: Some("SEE SETTINGS"), ripple: None, ..plain };
    }
    let Some(r) = now.reading.as_ref().filter(|_| now.failures < 3) else {
        // Nothing yet, or nothing for three checks running.
        let last = now.reading.as_ref().and_then(|r| r.urine);
        return Scene { words: if now.failures < 3 { "...".into() } else { "??".into() }, small: last.map(|v| percent(Some(v))), ripple: None, ..plain };
    };
    match tour {
        Some(Tank::Waste) => return Scene { level: r.waste.unwrap_or(0.0), fill: Fill::Waste, words: percent(r.waste), small: Some("WASTE".into()), ..plain },
        Some(Tank::Water) => return Scene { level: r.drinking.unwrap_or(0.0), fill: Fill::Water, words: percent(r.drinking), small: Some("DRINK".into()), ..plain },
        None => {}
    }
    let level = r.urine.unwrap_or(0.0);
    if r.signal == Some(false) {
        return Scene { level, words: "LOS".into(), small: Some(percent(r.urine)), lost: true, ..plain };
    }
    let flushing = flushing(now, at);
    Scene {
        level,
        words: percent(r.urine),
        small: flushing.then(|| "FLUSH!".into()),
        swirl: flushing.then_some(turn),
        bubbles: r.processor == Some(DISTILLING),
        full: level >= NEARLY_FULL,
        ..plain
    }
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
            px.copy_from_slice(&[rgb[2], rgb[1], rgb[0], 255]);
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
    for y in 0..h {
        for x in 0..w {
            if (x + y + on).div_euclid(stripe).rem_euclid(2) == 0 {
                rows.set(x, y, HAZARD);
            }
        }
    }
    // The plate: black, ruled in yellow, as wide as its words want; they're yellow, then white, four frames each.
    let wide = ((words.chars().count() as i64 * 4 - 1).max(0) * d + 6 * d).min(w);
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
                px.copy_from_slice(&[rgb[2], rgb[1], rgb[0], 255]);
            }
            return Some(true);
        }
        let given = if before < ALARM_MS { self.ms - ALARM_MS } else { ms };
        self.then.frame(given, c)
    }

    fn due(&self) -> i64 {
        if self.ms < ALARM_MS { next_frame(self.ms, ALARM_FPS) } else { self.then.due() }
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
}

/// How often the bumps come, as the settings say: "often" (the usual), "hourly" or "off".
pub const BUMPS: [&str; 3] = ["often", "hourly", "off"];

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

/// PTV's hour, local time: what plays when, in seconds into the hour. The hour's homage is the one that "hourly" keeps.
pub const CLOCK: [(i64, Prog); 7] = [(0, Prog::Homage), (7 * 60, Prog::Show("news")), (15 * 60, Prog::Ident), (25 * 60, Prog::Feature), (30 * 60, Prog::Ident), (37 * 60, Prog::Show("news")), (45 * 60, Prog::Ident)];
/// The feature at :25: from 22:00 to 02:00 the metal show, otherwise one of these, dealt round by the day and the hour.
const LATE: &str = "metal";
const LATE_FROM: i64 = 22;
const LATE_TO: i64 = 2;
const FEATURES: [&str; 2] = ["throne", "crib"];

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
pub(crate) const SHOWS: [Show; 5] = [
    Show { name: "news", title: crate::lang::ptv::SHOW_NEWS, play: Some(news::news) },
    Show { name: "metal", title: crate::lang::ptv::SHOW_METAL, play: Some(metal::metal) },
    Show { name: "throne", title: crate::lang::ptv::SHOW_THRONE, play: Some(throne::throne) },
    Show { name: "crib", title: crate::lang::ptv::SHOW_CRIB, play: Some(crib::crib) },
    // Not on the clock: it breaks in when the tank goes up.
    Show { name: "news-flash", title: crate::lang::ptv::SHOW_NEWS, play: Some(news::news_flash) },
];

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

/// What slot `i` of `CLOCK` plays, in the `hour`th hour of `day`; `often` as the settings say (not: the homage only). None for a
/// show that isn't made yet.
fn programme(i: usize, day: i64, hour: i64, often: bool) -> Option<Due> {
    use bumps::Kind;
    match CLOCK.get(i)?.1 {
        Prog::Homage => Some(Due::Bump(deal(&Kind::HOMAGES, day, hour, 1))),
        _ if !often => None,
        Prog::Ident => {
            let n = CLOCK[..i].iter().filter(|(_, p)| *p == Prog::Ident).count() as i64;
            Some(Due::Bump(deal(&Kind::IDENTS, day, hour * 3 + n, 2)))
        }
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
/// Somebody who hasn't touched the PC for this long isn't there; for this long, is away, and coming back is worth a bump.
const IDLE_MS: u64 = 60_000;
const AWAY_MS: u64 = 10 * 60_000;

/// Whether the PC's had nobody at it for a while, whether they're away, how many times somebody's come back after being away, and
/// when.
static IDLE: AtomicBool = AtomicBool::new(false);
static AWAY: AtomicBool = AtomicBool::new(false);
static BACK: AtomicU64 = AtomicU64::new(0);
static BACK_AT: AtomicU64 = AtomicU64::new(0);
/// The showroom's been shown, on first tuning in, this run.
static SHOWROOM: AtomicBool = AtomicBool::new(false);
/// Bumps asked for by hand, in order.
static ASKED: AtomicU64 = AtomicU64::new(0);

/// How long since anybody touched the keyboard or mouse, in ms.
fn idle_ms() -> u64 {
    use windows::Win32::System::SystemInformation::GetTickCount;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    let mut info = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    if !unsafe { GetLastInputInfo(&mut info) }.as_bool() {
        return 0;
    }
    u64::from(unsafe { GetTickCount() }.wrapping_sub(info.dwTime))
}

/// Whether anybody's at the PC, and whether they've just come back: every second or so.
fn presence() {
    // Trying it out (`PMS_ISS_HERE`): somebody's taken to be at the PC, whatever the keyboard and the mouse say.
    let idle = if std::env::var_os("PMS_ISS_HERE").is_some() { 0 } else { idle_ms() };
    IDLE.store(idle >= IDLE_MS, Ordering::Relaxed);
    if idle >= AWAY_MS {
        AWAY.store(true, Ordering::Relaxed);
    } else if idle < 3000 && AWAY.swap(false, Ordering::Relaxed) {
        BACK_AT.store(pms_screen::now_ms(), Ordering::Relaxed);
        BACK.fetch_add(1, Ordering::Relaxed);
    }
}

impl When {
    /// Now, here.
    pub fn now() -> When {
        let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
        let day = tlcp::days(i64::from(t.wYear), i64::from(t.wMonth), i64::from(t.wDay));
        let w = WANTED.lock().map(|w| *w).unwrap_or(QUIET);
        When {
            day,
            hour: i64::from(t.wHour),
            second: i64::from(t.wMinute) * 60 + i64::from(t.wSecond),
            often: w.bumps,
            seen: switched_on() && !w.battery && !IDLE.load(Ordering::Relaxed),
            back: (BACK.load(Ordering::Relaxed), BACK_AT.load(Ordering::Relaxed)),
            now_ms: pms_screen::now_ms(),
        }
    }

    /// Seconds into the day, here.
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
        let often = self.often == 0;
        (1..=CLOCK.len()).find_map(|ahead| {
            let at = self.slot() + ahead;
            let (i, hours) = (at % CLOCK.len(), (at / CLOCK.len()) as i64);
            let until = CLOCK[i].0 + hours * 3600 - self.second;
            let hour = self.hour + hours;
            let (day, hour) = (self.day + hour.div_euclid(24), hour.rem_euclid(24));
            if until > within || self.often >= 2 {
                return None;
            }
            programme(i, day, hour, often).filter(|due| keep(*due)).map(|due| (until, due))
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
    /// How long the flag's been rippling, and the whirlpool turning; when a drop fell into the pee, in ms since 1970.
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
    /// When its last bump ended, in ms since 1970: those that come of something happening wait a while after another.
    ended: Option<u64>,
    /// Since when (ms since 1970) the heavy rotation's credit has been up, and the signal's been lost.
    rotation: Option<i64>,
    lost_since: Option<i64>,
    /// How long, as of the last frame, until there may be something new (`due`).
    due: i64,
}

impl NumberOne {
    /// Tuned in.
    pub fn restart(&mut self) {
        *self = NumberOne::default();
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

    /// Plays `due` now, whatever was on, as `now` has it; with the tape's tracking going first, from the last picture.
    pub fn play(&mut self, due: Due, now: &Now) {
        let bump: Option<Box<dyn Bump>> = match due {
            Due::Bump(kind) => Some(Box::new(Playing::new(kind, tank_of(now)))),
            Due::Show(i) => SHOWS.get(i).and_then(|s| show(s.name, now)),
        };
        let Some(bump) = bump else { return };
        self.playing = Some(due);
        // The tank's news has the alarm ahead of it.
        let bump: Box<dyn Bump> = match self.alert.take() {
            Some(alert) => Box::new(Alarm { words: alert.words(), ms: 0, drawn: None, then: bump }),
            None => bump,
        };
        self.bump = Some(if self.still.is_empty() { bump } else { Box::new(Glitch { still: std::mem::take(&mut self.still), ms: 0, drawn: None, then: bump }) });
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
    /// somebody'd see it, and as often as the settings say (hourly: only the homages on the hour). Each in its first minute or not
    /// at all.
    fn bump_due(&mut self, now: &Now, when: &When, at: i64) -> Option<Due> {
        use bumps::Kind;
        // What's happened while it couldn't be shown isn't saved up for when it can.
        let back = self.back.replace(when.back.0);
        let i = when.slot();
        let slot = (when.day, when.hour, i);
        let new_slot = self.slot != Some(slot);
        self.slot = Some(slot);
        let flushed = now.flushed.filter(|f| at - f < FLUSH_GRACE && self.flush_bumped != Some(*f));
        if let Some(f) = flushed {
            self.flush_bumped = Some(f);
        }
        if !when.seen || when.often >= 2 {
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
        if new_slot
            && when.second - CLOCK[i].0 < SLOT_GRACE
            && let Some(due) = programme(i, when.day, when.hour, often)
        {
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
        if let Some((_, left)) = self.tour {
            due = due.min(left);
        }
        let dropping = self.dropped.map_or(i64::MAX, |d| at_ms - d);
        if (0..6 * ambient::DROP_STAGE_MS).contains(&dropping) {
            due = due.min(ambient::DROP_STAGE_MS - dropping % ambient::DROP_STAGE_MS);
        }
        if when.seen && when.often < 2 {
            due = due.min(ambient::due(at_ms));
            // The LIVE dot blinks while the ISS goes over.
            if ambient::moment(at_ms, false).pass.is_some() {
                due = due.min(500 - at_ms.rem_euclid(500));
            }
        }
        if let Some(on) = self.rotation.map(|from| at_ms - from).filter(|on| (0..ROTATION_MS).contains(on)) {
            due = due.min(ROTATION_MS / 2 - on % (ROTATION_MS / 2));
        }
        if let Some(left) = self.lost_since.map(|l| l + STAND_BY_MS - at_ms).filter(|left| *left > 0) {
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
        if self.bump.is_none()
            && watched
            && let Some(due) = self.bump_due(now, when, at)
        {
            crate::log(format!("Number One: PTV plays {}", due.name()));
            self.play(due, now);
            // It starts now, from its first frame, however long ago the set last looked.
            since_bump = 0;
        }
        if let Some(bump) = &mut self.bump {
            match bump.frame(since_bump, c) {
                Some(drew) => {
                    self.shown = None;
                    return drew;
                }
                None => {
                    self.bump = None;
                    self.ended = Some(when.now_ms);
                    // Back from a show, or now and then an ident: the heavy rotation's credit. A homage has had its own.
                    let credited = match self.playing.take() {
                        Some(Due::Show(_)) => true,
                        Some(Due::Bump(kind)) => !kind.is_homage() && hash(&[at, 36]).is_multiple_of(2),
                        None => false,
                    };
                    self.rotation = (credited && when.seen && when.often < 2).then_some(at_ms);
                }
            }
        }
        // A new value: the flag's planted again, and the pee sloshes; a drop falls in, if it rose. Not the one there was on tuning
        // in.
        let level = now.reading.as_ref().and_then(|r| r.urine);
        if self.seen != Some(now.seq) {
            if self.seen.is_some() {
                // From now, not from the last frame, which for a set that was resting is a while ago: the step below makes it 0.
                self.ripple = Some(-dt);
                if level.zip(self.level).is_some_and(|(new, old)| new > old) {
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
        let ripple = self.ripple.map(|t| (t as f32 * 0.0055, 1.0 - t as f32 / RIPPLE_MS as f32));
        let turn = self.whirl.map_or(0.0, |t| -(t as f32) * 0.004);
        let mut scene = scene(now, self.touring(), ripple, turn, at);
        self.dress(&mut scene, now, at_ms, when, watched);
        let key = (scene, c.w, c.h, number_up);
        if self.shown.as_ref() == Some(&key) {
            return false;
        }
        self.since = 0;
        look::draw(c, &key.0);
        self.still.clear();
        self.still.extend_from_slice(c.px);
        self.shown = Some(key);
        true
    }

    /// The main program as a TV show: what's live, the lower thirds and what's next, the credits, and what moves now and then
    /// (ambient.rs), over the plain picture.
    fn dress(&mut self, s: &mut Scene, now: &Now, at_ms: i64, when: &When, watched: bool) {
        use crate::lang::ptv as p;
        let at = at_ms.div_euclid(1000);
        s.drift = ambient::drift(at_ms);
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
        let m = if lively { ambient::moment(at_ms, level >= ambient::BURSTING_AT) } else { ambient::Moment::default() };
        let blink = self.ripple.is_some() || self.whirl.is_some() || m.pass.is_some();
        s.onair = Some(if lost {
            OnAir { words: p::LOS.t().into(), tone: Tone::Lost, dot: false }
        } else if fresh {
            OnAir { words: p::LIVE.t().into(), tone: Tone::Live, dot: !blink || (at_ms / 500) % 2 == 0 }
        } else {
            OnAir { words: p::DELAY.t().into(), tone: Tone::Delay, dot: false }
        });
        if self.tour.is_some() {
            return;
        }
        s.crossed = level >= ambient::BURSTING_AT && !lost;
        s.pose = m.pose;
        s.pass = m.pass;
        s.drip = m.drip;
        if s.ripple.is_none() {
            s.ripple = m.ripple;
        }
        s.drop = self.dropped.map(|d| (at_ms - d) / ambient::DROP_STAGE_MS).filter(|st| *st < 6).map(|st| st as u8);
        // The bottom left: the credit, the stand-by, what's next, a lower third; or the bug.
        if let Some(from) = self.rotation.filter(|from| at_ms - from < ROTATION_MS) {
            s.credit = Some(ambient::rotation(r.urine, (2 * (at_ms - from) / ROTATION_MS) as usize));
            return;
        }
        self.rotation = None;
        if self.lost_since.is_some_and(|l| at_ms - l < STAND_BY_MS) {
            s.lower = Some(Card { kicker: None, line: p::STAND_BY.t().into() });
            return;
        }
        let next = if watched && when.seen { when.next(NEXT_UP, |_| true) } else { None };
        if let Some((_, due)) = next {
            s.lower = Some(Card { kicker: Some(p::UP_NEXT.t().into()), line: due.title().into() });
            return;
        }
        if let Some((k, page)) = m.lower {
            // What's on next, but for the idents: a programme, not a station's own five seconds.
            let coming = when.next(3600, |due| !matches!(due, Due::Bump(kind) if !kind.is_homage())).map(|(until, due)| (when.clock() + until, due.title().to_string()));
            let cards = ambient::cards(now, at, when.clock(), fresh, coming);
            if !cards.is_empty() {
                s.lower = Some(cards[(k as usize * 2 + page) % cards.len()].clone());
            }
        }
    }
}

/// How long ago `then` was, or for how long, in words: minutes, or hours.
fn ago(seconds: i64) -> String {
    let minutes = (seconds.max(0) + 30) / 60;
    if minutes < 90 { t::MINUTES.with(&[("n", &minutes.max(1))]) } else { t::HOURS.with(&[("n", &((minutes + 30) / 60))]) }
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
        if now.failures >= 3 {
            lines.push(t::NO_ANSWER.with(&[("n", &now.failures)]));
        }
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
    lines.push(t::CREDIT.t().into());
    lines.iter().map(|l| format!("iss\t{}\n", l.replace(['\t', '\n'], " "))).collect()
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
        Feed { now: Now { online: true, ..Now::default() }, plan: plan::Plan::new(), step: None, news: false, went: None, went_told: None }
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
        let s = scene(&live, None, None, 0.0, 10);
        assert_eq!((s.words.as_str(), s.lost, s.bubbles, s.full, s.small.clone()), ("29%", false, false, false, None));
        let mut distilling = live.clone();
        distilling.reading.as_mut().unwrap().processor = Some(16);
        assert!(scene(&distilling, None, None, 0.0, 10).bubbles);
        let mut full = live.clone();
        full.reading.as_mut().unwrap().urine = Some(94.0);
        assert!(scene(&full, None, None, 0.0, 10).full);
        let mut lost = live.clone();
        lost.reading.as_mut().unwrap().signal = Some(false);
        let s = scene(&lost, None, None, 0.0, 10);
        assert_eq!((s.words.as_str(), s.small.as_deref(), s.lost), ("LOS", Some("29%"), true));
        let mut flushed = Now { flushed: Some(5), ..live.clone() };
        assert_eq!(scene(&flushed, None, None, 0.3, 10).small, None, "back over a tenth, it's over");
        flushed.reading.as_mut().unwrap().urine = Some(4.0);
        let s = scene(&flushed, None, None, 0.3, 10);
        assert_eq!((s.small.as_deref(), s.swirl), (Some("FLUSH!"), Some(0.3)));
        assert_eq!(scene(&flushed, None, None, 0.3, 5 + FLUSH_SHOWN).small, None, "and then back to live");
        let none = Now { online: true, failures: 3, reading: Some(fixture()), ..Now::default() };
        let s = scene(&none, None, None, 0.0, 10);
        assert_eq!((s.words.as_str(), s.small.as_deref()), ("??", Some("29%")));
        assert_eq!(scene(&Now { online: true, ..Now::default() }, None, None, 0.0, 0).words, "...", "nothing yet");
        let off = scene(&Now::default(), None, None, 0.0, 0);
        assert_eq!((off.words.as_str(), off.bar), ("OFF", Some("SEE SETTINGS")));
        let waste = scene(&live, Some(Tank::Waste), None, 0.0, 10);
        assert_eq!((waste.words.as_str(), waste.fill), ("81%", Fill::Waste));
        let water = scene(&live, Some(Tank::Water), None, 0.0, 10);
        assert_eq!((water.words.as_str(), water.fill, water.small.as_deref()), ("67%", Fill::Water, Some("DRINK")));
    }

    #[test]
    fn it_holds_still_but_for_a_new_value_and_a_flush() {
        let (w, h) = (64, 48);
        let mut px = vec![0; w * h * 4];
        let mut one = NumberOne::default();
        let mut now = Now { online: true, reading: Some(fixture()), checked: Some(10), seq: 1, ..Now::default() };
        let mut frame = |one: &mut NumberOne, now: &Now, at: i64| one.frame_as(33, &mut Canvas { w, h, px: &mut px }, false, now, at * 1000, &quiet(at * 1000), false);
        assert!(frame(&mut one, &now, 10), "the first picture");
        assert!(!frame(&mut one, &now, 10), "and nothing new after it");
        // A new value: it ripples for two seconds, a frame every 66 ms or so, then holds still again.
        now.seq = 2;
        let mut frames = 0;
        for _ in 0..120 {
            frames += usize::from(frame(&mut one, &now, 10));
        }
        assert!((20..=40).contains(&frames), "{frames}");
        assert!(!frame(&mut one, &now, 10));
        // A flush: the whirlpool, then still.
        now.flushed = Some(10);
        now.reading.as_mut().unwrap().urine = Some(4.0);
        now.seq = 3;
        assert!(frame(&mut one, &now, 11));
        let mut frames = 0;
        for _ in 0..200 {
            frames += usize::from(frame(&mut one, &now, 11));
        }
        assert!((30..=60).contains(&frames), "{frames}");
        // Tuned in again during the flush: it turns again; then, a quarter of an hour on, it's plain.
        one.restart();
        assert!(frame(&mut one, &now, 12));
        assert!((0..5).any(|_| frame(&mut one, &now, 12 + FLUSH_SHOWN)), "back to live");
        assert_eq!(scene(&now, None, None, 0.0, 12 + FLUSH_SHOWN).small, None);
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
        assert!(lines.lines().all(|l| l.starts_with("iss\t")));
        assert!(lines.contains("pISSStream") && lines.contains("Jaennaet") && lines.contains("Lightstreamer"));
        assert_eq!(ago(30), t::MINUTES.with(&[("n", &1)]));
        assert_eq!(ago(3 * 3600), t::HOURS.with(&[("n", &3)]));
    }

    #[test]
    fn each_round_of_bumps_has_each_once() {
        use bumps::Kind;
        for day in [20_000, 20_001] {
            for round in 0..3 {
                let mut seen: Vec<Kind> = (0..7).map(|i| deal(&Kind::IDENTS, day, round * 7 + i, 2)).collect();
                seen.sort_by_key(|k| k.index());
                assert_eq!(seen, Kind::IDENTS, "day {day}, round {round}");
            }
        }
        let a: Vec<Kind> = (0..7).map(|i| deal(&Kind::IDENTS, 20_000, i, 2)).collect();
        let b: Vec<Kind> = (0..7).map(|i| deal(&Kind::IDENTS, 20_000, 7 + i, 2)).collect();
        let c: Vec<Kind> = (0..7).map(|i| deal(&Kind::IDENTS, 20_001, i, 2)).collect();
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
        assert_eq!(one.bump_due(&now, &at(7, 6), 0), None, "and it's not kept for later");
        let mut hourly = NumberOne::default();
        assert_eq!(hourly.bump_due(&now, &When { often: 1, ..at(9, 5) }, 0), None, "hourly: no idents");
        assert!(homage(hourly.bump_due(&now, &When { often: 1, ..at(12, 5) }, 0)));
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
            drawn += usize::from(one.frame_as(16, &mut Canvas { w, h, px: &mut px }, false, &now, 10_000, &quiet(10_000), false));
            other |= one.bumping() && px != still;
            ms += 16;
            assert!(ms < 10_000);
        }
        assert!(other, "the bump's picture, not the tank's");
        assert!((60..=73).contains(&drawn), "15 frames a second, not 60, and two of the tape's tracking: {drawn}");
        assert!((4500..4800).contains(&ms), "{ms}");
        assert_eq!(px, still, "and then the tank's back");
        assert!(!one.frame_as(16, &mut Canvas { w, h, px: &mut px }, false, &now, 10_000, &quiet(10_000), false), "holding still");
    }

    #[test]
    fn the_clock_plays_what_it_says_and_waits_for_shows_not_made_yet() {
        use bumps::Kind;
        assert!(CLOCK.windows(2).all(|w| w[0].0 < w[1].0) && CLOCK[0] == (0, Prog::Homage), "in order, the homage on the hour");
        assert_eq!(CLOCK.iter().filter(|(_, p)| *p == Prog::Ident).count(), 3);
        for (_, prog) in CLOCK {
            if let Prog::Show(name) = prog {
                assert!(SHOWS.iter().any(|s| s.name == name), "{name} is in SHOWS");
            }
        }
        assert!(FEATURES.iter().chain([&LATE]).all(|f| SHOWS.iter().any(|s| s.name == *f)));
        // Until a show's made, its slot plays nothing.
        let news = CLOCK.iter().position(|(_, p)| *p == Prog::Show("news")).unwrap();
        assert_eq!(programme(news, 20_000, 9, true), on_air("news").map(Due::Show));
        assert!(homage(programme(0, 20_000, 9, false)), "hourly keeps the homage");
        assert_eq!(programme(2, 20_000, 9, false), None, "and only that");
        assert!(ident(programme(2, 20_000, 9, true)));
        // Late at night, the feature's the metal show; by day, the others, dealt.
        for hour in [22, 23, 0, 1] {
            assert_eq!(feature(20_000, hour), LATE);
        }
        let day: Vec<&str> = (2..22).map(|h| feature(20_000, h)).collect();
        assert!(day.iter().all(|f| FEATURES.contains(f)) && FEATURES.iter().all(|f| day.contains(f)));
        // The idents of an hour and the next ones are dealt round without repeats.
        let slots: Vec<usize> = (0..CLOCK.len()).filter(|i| CLOCK[*i].1 == Prog::Ident).collect();
        let mut idents: Vec<Kind> = (0..3).flat_map(|h| slots.iter().map(move |i| (h, *i))).filter_map(|(h, i)| if let Some(Due::Bump(k)) = programme(i, 20_000, h, true) { Some(k) } else { None }).take(7).collect();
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
        assert_eq!(at(23, 3590).next(30, all).map(|(_, d)| d), programme(0, 20_001, 0, true), "and past midnight, the next day's");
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
        let still = px.clone();
        // On the :15, the ident, after two frames of the tape's tracking going over the picture as it was.
        assert!(one.frame_as(33, &mut Canvas { w, h, px: &mut px }, false, &now, 1_000_033, &when(15 * 60), true));
        assert!(one.bumping());
        let glitched = px.clone();
        assert_ne!(glitched, still);
        let same = glitched.chunks(4).zip(still.chunks(4)).filter(|(a, b)| a == b).count();
        assert!(same > w * h / 3, "the old picture, torn: {same}");
        let mut frames = 1;
        for _ in 0..6 {
            frames += usize::from(one.frame_as(33, &mut Canvas { w, h, px: &mut px }, false, &now, 1_000_033, &when(15 * 60), true));
        }
        assert!((3..=4).contains(&frames), "two of the tape, then the ident's: {frames}");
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
    /// never; with `playing` played first. The tank goes up at `rise`, and a resting set is told then (in the daemon it's within a
    /// rest). How many times it woke, and the pictures it sent, with when.
    fn watched_for(from: i64, ms: i64, rise: i64, playing: Option<Due>, resting: bool) -> (usize, Vec<(i64, Vec<u8>)>) {
        let (w, h) = (85, 48);
        let mut px = vec![0; w * h * 4];
        let mut one = NumberOne::default();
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

    #[test]
    fn resting_it_shows_every_change_no_later_than_watching_every_frame() {
        // Twenty minutes with the ISS going over in the middle and a rise after it, fidgets, cards and all; then a bump, and a show.
        let pass = (1_795_000_000_000i64..).step_by(1000).find(|at| ambient::moment(*at, false).pass.is_some()).unwrap();
        // The shows that are the same each time they're made: the news reads the clock and the desk, and says what it's aired.
        let shows = ["metal", "throne", "crib"].map(|name| SHOWS.iter().position(|s| s.name == name).map(Due::Show));
        let mut runs = vec![(pass - 600_000, 1_200_000, None), (pass + 900_000, 20_000, Some(Due::Bump(bumps::Kind::Tumble))), (pass + 900_000, 20_000, Some(Due::Bump(bumps::Kind::Showroom)))];
        runs.extend(shows.map(|show| (pass + 900_000, 30_000, show)));
        for (from, ms, playing) in runs {
            let rise = pass + 30_000;
            let (awake_woke, awake) = watched_for(from, ms, rise, playing, false);
            let (rested_woke, rested) = watched_for(from, ms, rise, playing, true);
            let (awake, rested) = (changes(awake), changes(rested));
            assert!(awake.len() > 10, "something happens: {}", awake.len());
            assert_eq!(awake.len(), rested.len(), "the same pictures: {:?} against {:?}", awake.iter().map(|p| p.0).collect::<Vec<_>>(), rested.iter().map(|p| p.0).collect::<Vec<_>>());
            for ((a, pa), (r, pr)) in awake.iter().zip(&rested) {
                assert!(pa == pr && *r >= *a && r - a <= 17, "at {a} ms watching every frame, {r} ms resting");
            }
            println!("{ms} ms, {playing:?}: {awake_woke} frames looked at, against {rested_woke} resting, for {} pictures", rested.len());
            if playing.is_none() {
                assert!(rested_woke * 10 < awake_woke, "{rested_woke} against {awake_woke}");
            }
        }
    }

    /// Frames sent in an hour of the main program, as `now` and `when` have it: what it costs Explorer.
    fn an_hour(now: &Now, when: When, w: usize, h: usize) -> usize {
        let mut px = vec![0; w * h * 4];
        let mut one = NumberOne::default();
        let mut now = now.clone();
        let (from, mut t, mut frames) = (1_795_000_000_000i64, 0, 0);
        while t < 3_600_000 {
            let at_ms = from + t;
            now.checked = Some(at_ms / 1000 - 60);
            frames += usize::from(one.frame_as(50, &mut Canvas { w, h, px: &mut px }, false, &now, at_ms, &When { now_ms: at_ms as u64, ..when }, false));
            t += 50;
        }
        frames
    }

    #[test]
    fn an_hour_of_it_costs_about_three_hundred_frames() {
        let when = When { day: 20_000, hour: 3, second: 100, often: 0, seen: true, back: (0, 0), now_ms: 0 };
        let mut r = fixture();
        let filling = Now { online: true, reading: Some(r.clone()), seq: 1, ..Now::default() };
        r.urine = Some(91.0);
        r.processor = Some(DISTILLING);
        let bursting = Now { reading: Some(r.clone()), ..filling.clone() };
        r.signal = Some(false);
        let lost = Now { reading: Some(r), ..filling.clone() };
        for (what, now) in [("filling", &filling), ("bursting", &bursting), ("lost", &lost)] {
            let n = an_hour(now, when, 85, 48);
            println!("{what}: {n} frames an hour");
            assert!((150..=340).contains(&n), "{what}: {n}");
        }
        assert!(an_hour(&filling, When { seen: false, ..when }, 85, 48) <= 2, "nobody about: still");
        assert!(an_hour(&filling, When { often: 2, ..when }, 85, 48) <= 2, "the bumps off: still");
    }
}

