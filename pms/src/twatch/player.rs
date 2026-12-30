//! The player process (pms-twatch), and how high it's allowed to go.
//!
//! A stream comes in renditions. The player gets the master playlist and Windows' adaptive source picks among them by itself as the
//! network allows, under a limit set here: the best the settings allow, one step lower for as long as the machine is busy or the
//! stream keeps stalling.

use std::fs::File;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use pms_screen::Screen;

use super::Event;
use crate::pipes::{Mouth, next_line};

/// Stalls this close together mean the network isn't keeping up.
const STALLS: usize = 2;
const STALL_WINDOW: Duration = Duration::from_secs(60);
/// How long a step down lasts before another can be taken, and how long things must stay quiet to go back up one.
const SETTLE: Duration = Duration::from_secs(30);
const RECOVER: Duration = Duration::from_secs(300);
/// The same for one the player's no room for: it looks for itself whether what it asked for did any good before it asks again, and
/// says when there's room for one to go back up.
const CROWDED_SETTLE: Duration = Duration::from_secs(5);
const ROOM_RECOVER: Duration = Duration::from_secs(60);

/// A quality setting, like 720p60.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Quality {
    pub height: u32,
    pub fps: u32,
}

impl Quality {
    pub const USUAL: Quality = Quality { height: 480, fps: 30 };

    /// "720p60", or "480p", which means 30 frames a second.
    pub fn parse(text: &str) -> Option<Quality> {
        let (height, fps) = text.split_once('p')?;
        Some(Quality { height: height.parse().ok()?, fps: if fps.is_empty() { 30 } else { fps.parse().ok()? } })
    }
}

/// One rendition of a stream.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Tier {
    pub bandwidth: u32,
    pub height: u32,
    pub fps: u32,
}

impl Tier {
    pub fn name(&self) -> String {
        format!("{}p{}", self.height, self.fps)
    }
}

/// The video renditions in a master playlist, lowest first. Twitch calls them by name (`VIDEO="480p30"`, or "chunked" for the
/// source), and has an audio-only one, which has no picture and is never one of these: a rendition is known by its size and its
/// frames a second, and one without a size isn't video. The size is its shorter side, which is what "480p" means whichever way
/// up the picture is.
pub fn tiers(master: &str) -> Vec<Tier> {
    let mut out: Vec<Tier> = master
        .lines()
        .filter_map(|line| line.strip_prefix("#EXT-X-STREAM-INF:"))
        .filter_map(|attributes| {
            let get = |key: &str| attributes.split(',').find_map(|a| a.split_once('=').filter(|(k, _)| *k == key).map(|(_, v)| v.trim_matches('"')));
            if get("VIDEO") == Some("audio_only") {
                return None;
            }
            let (width, height) = get("RESOLUTION")?.split_once('x')?;
            let height = height.parse::<u32>().ok()?.min(width.parse().ok()?);
            // Without its frame rate, the rate its name says ("720p60"), or else 30.
            let named = get("VIDEO").and_then(Quality::parse).map(|q| q.fps as f32);
            let fps = get("FRAME-RATE").and_then(|f| f.parse::<f32>().ok()).or(named).unwrap_or(30.0).round() as u32;
            Some(Tier { bandwidth: get("BANDWIDTH")?.parse().ok()?, height, fps })
        })
        .collect();
    out.sort_by_key(|t| t.bandwidth);
    out.dedup();
    out
}

/// The heights a big stream usually comes in, for one whose own aren't known yet.
const USUAL_STEPS: [u32; 5] = [720, 936, 1080, 1440, 2160];

/// The next height up from `height` that a stream comes in, of `tiers`, up to `most`: `height` itself, if there's none.
pub fn step_up(tiers: &[Tier], height: u32, most: u32) -> u32 {
    let there: Vec<u32> = if tiers.is_empty() { USUAL_STEPS.to_vec() } else { tiers.iter().map(|t| t.height).collect() };
    there.into_iter().filter(|&h| h > height && h <= most).min().unwrap_or(height)
}

/// The height of rendition to aim for so that a picture `lines` high has at least that many from its stream: the shortest of
/// `tiers` that's as tall, or else the tallest there is; with none known yet, the usual steps.
pub fn at_least(tiers: &[Tier], lines: u32) -> u32 {
    if tiers.is_empty() {
        return USUAL_STEPS.into_iter().find(|&h| h >= lines).unwrap_or(2160);
    }
    tiers.iter().map(|t| t.height).filter(|&h| h >= lines).min().unwrap_or_else(|| tiers.iter().map(|t| t.height).max().unwrap_or(lines))
}

/// Why it's lower than it could be.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Why {
    Busy,
    Stalling,
}

/// How high a stream may go, right now.
pub struct Pace {
    /// The renditions, and the highest it may ever use and may use now, as indexes into them.
    pub tiers: Vec<Tier>,
    top: usize,
    pub at: usize,
    pub why: Option<Why>,
    moved: Instant,
    began: Instant,
    stalls: Vec<Instant>,
    /// There's no room to decode it as it is: it's to come a size smaller, or is this rendition already, by its bandwidth.
    crowded: Option<Option<u32>>,
    /// It's lower for want of room: it goes back up when there is some.
    for_room: bool,
}

impl Pace {
    /// Within `best`: the highest rendition that's no bigger and no quicker. A stream with none as low (one Twitch doesn't
    /// transcode has only its source, say) plays the lowest it has, rather than nothing: a setting never stops a stream playing.
    pub fn new(tiers: Vec<Tier>, best: Quality, now: Instant) -> Pace {
        let top = tiers.iter().rposition(|t| t.height <= best.height && t.fps <= best.fps).unwrap_or(0);
        Pace { tiers, top, at: top, why: None, moved: now, began: now, stalls: Vec::new(), crowded: None, for_room: false }
    }

    /// The most it may ever use has changed. One that's lower for want of room stays so, unless it's to go higher than before: it's
    /// tried with that at once.
    pub fn aim_for(&mut self, best: Quality, now: Instant) {
        let tiers = std::mem::take(&mut self.tiers);
        let was = std::mem::replace(self, Pace::new(tiers, best, now));
        if was.for_room && self.top <= was.top && was.at < self.top {
            (self.at, self.why, self.for_room, self.moved) = (was.at, was.why, true, was.moved);
        }
    }

    /// The stream stalled.
    pub fn stalled(&mut self, now: Instant) {
        self.stalls.push(now);
    }

    /// The player has no room to decode it as it is, on the card or the processor: it's to come smaller, or has started as rendition
    /// `at` already, by its bandwidth.
    pub fn crowded(&mut self, at: Option<u32>) {
        self.crowded = Some(at);
    }

    /// Checks on things: the new limit, if it should change.
    pub fn check(&mut self, busy: bool, now: Instant) -> Option<u32> {
        self.check_with(busy, now, take_spare)
    }

    /// `room` takes the room there is for one to go back up, if there's any.
    fn check_with(&mut self, busy: bool, now: Instant, room: impl FnOnce() -> bool) -> Option<u32> {
        self.stalls.retain(|t| now.duration_since(*t) < STALL_WINDOW);
        if let Some(to) = self.crowded.take_if(|to| to.is_some() || now.duration_since(self.moved) >= CROWDED_SETTLE) {
            let to = to.and_then(|bandwidth| self.tiers.iter().position(|t| t.bandwidth == bandwidth)).unwrap_or(self.at.saturating_sub(1));
            if to < self.at {
                (self.at, self.why, self.for_room, self.moved) = (to, Some(Why::Busy), true, now);
                self.stalls.clear();
                return Some(self.limit());
            }
        }
        let trouble = if busy {
            Some(Why::Busy)
        } else if self.stalls.len() >= STALLS {
            Some(Why::Stalling)
        } else {
            None
        };
        let waited = now.duration_since(self.moved);
        if trouble.is_some() {
            if self.at == 0 || waited < SETTLE {
                return None;
            }
            self.at -= 1;
            (self.why, self.for_room) = (trouble, false);
            self.stalls.clear();
        } else {
            if self.at >= self.top || waited < if self.for_room { ROOM_RECOVER } else { RECOVER } || (self.for_room && !room()) {
                return None;
            }
            self.at += 1;
            if self.at == self.top {
                (self.why, self.for_room) = (None, false);
            }
        }
        self.moved = now;
        Some(self.limit())
    }

    /// What the player is told, in bits a second: nothing if the stream has no renditions to choose among.
    pub fn limit(&self) -> u32 {
        self.tiers.get(self.at).map_or(0, |t| t.bandwidth)
    }

    /// The lowest with a picture.
    pub fn floor(&self) -> u32 {
        self.tiers.first().map_or(0, |t| t.bandwidth)
    }

    pub fn lowered(&self) -> bool {
        self.at < self.top
    }

    /// The rendition playing at `rate` bits a second.
    pub fn playing(&self, rate: u32) -> Option<&Tier> {
        self.tiers.iter().find(|t| t.bandwidth == rate)
    }

    /// Whether `rate` is below what it's allowed, which at first only means it hasn't got going.
    pub fn below(&self, rate: u32, now: Instant) -> bool {
        now.duration_since(self.began) > SETTLE && self.tiers.get(self.top).is_some_and(|t| rate != 0 && rate < t.bandwidth)
    }
}

/// What the player said.
#[derive(Clone, PartialEq, Debug)]
pub enum Said {
    Playing,
    Buffering,
    /// Its frames come too late to be shown, or did until it started again a few seconds back: as good as a stall.
    Late,
    /// There's no room to decode it as it is, beside the rest: it's to come smaller, if it can; or it's started smaller already, as the
    /// rendition with this bandwidth.
    Crowded(Option<u32>),
    Rate(u32),
    /// What decodes it: the graphics card, or the processor.
    On(bool),
    Failed(String),
    Ended,
    /// The one player for every set lost its graphics device (the card was reset): the stream starts again at once, on another.
    Lost,
    Note(String),
    /// Windows' Media Engine couldn't play it, so Windows' MediaPlayer does, which costs the PC more: how it failed, and why,
    /// for the log.
    Fallback(Fallback, String),
    /// A DirectComposition surface it presents each frame to, straight from the GPU: its handle, in the player (0: none any
    /// more), for Explorer to show; and the part of it that's this stream's, where it's the wall's, with every stream on it.
    Surface(u64, Option<pms_screen::Part>),
    /// A surface with a bigger picture of the stream on it, for the set's remote: its handle in the player (0: none any more).
    Preview(u64),
}

/// How Windows' Media Engine failed a stream that Windows' MediaPlayer plays instead.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Fallback {
    /// It couldn't start.
    Start,
    /// It started, the stream came, and no picture did.
    Picture,
    /// It played, and failed partway through: that player's ended, and the next one for the channel is told to have
    /// Windows' MediaPlayer play it.
    Stopped,
}

fn read(line: &str) -> Option<Said> {
    let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
    Some(match word {
        "playing" => Said::Playing,
        "buffering" => Said::Buffering,
        "late" => Said::Late,
        "crowded" => Said::Crowded(rest.trim().parse().ok()),
        "rate" => Said::Rate(rest.parse().ok()?),
        "on" => Said::On(rest.trim() == "card"),
        "failed" => Said::Failed(rest.to_string()),
        "ended" => Said::Ended,
        "note" => Said::Note(rest.to_string()),
        "fallback" => {
            let (how, why) = rest.split_once(' ').unwrap_or((rest, ""));
            let how = match how {
                "picture" => Fallback::Picture,
                "stopped" => Fallback::Stopped,
                _ => Fallback::Start,
            };
            Said::Fallback(how, why.to_string())
        }
        "preview" => Said::Preview(rest.trim().parse().ok()?),
        "surface" => {
            let mut numbers = rest.split_whitespace().map(|n| n.parse::<u64>().ok());
            let handle = numbers.next()??;
            let part: Vec<u32> = numbers.map(|n| n.and_then(|n| u32::try_from(n).ok())).collect::<Option<_>>()?;
            match part.as_slice() {
                [] => Said::Surface(handle, None),
                [left, top, width, height, across, down] => {
                    let part = pms_screen::Part { left: *left, top: *top, width: *width, height: *height, across: *across, down: *down };
                    Said::Surface(handle, Some(part).filter(pms_screen::Part::is_one))
                }
                _ => return None,
            }
        }
        _ => return None,
    })
}

/// How many of the wall's slots share a graphics device and a drawing thread there (pms-twatch's wall.rs, `EACH`).
const EACH: usize = 4;
/// How many slots, the first, Twaterama's own streams leave to the taskbar's sets while there are others: more than most have.
const OURS: usize = 8;

/// Which of the wall's slots a stream gets, of those `used`: the first that's free; or, for one of Twaterama's own (`aside`), the
/// first free in whichever group has the fewest, the taskbar's sets' own left out while there's room elsewhere: a few on each
/// device, rather than all on one.
fn room(used: &[bool], aside: bool) -> Option<usize> {
    let mut groups: Vec<(usize, &[bool])> = used.chunks(EACH).enumerate().map(|(i, e)| (i * EACH, e)).collect();
    if aside {
        groups.sort_by_key(|(first, e)| (*first < OURS, e.iter().filter(|u| **u).count()));
    }
    groups.iter().find_map(|(first, e)| e.iter().position(|u| !u).map(|i| first + i))
}

/// How many of the wall's streams that are smaller for want of room may come a size bigger again.
struct Spare {
    /// As it last said: None before it's said any.
    said: Option<u32>,
    /// When the last ones did, for as long as what it says mayn't have them in it yet.
    taken: Vec<Instant>,
}

/// How long that is: till the bigger one's come, and been counted.
const TAKES: Duration = Duration::from_secs(15);

impl Spare {
    fn take(&mut self, now: Instant) -> bool {
        self.taken.retain(|at| now.duration_since(*at) < TAKES);
        let any = self.said.is_none_or(|said| said as usize > self.taken.len());
        if any {
            self.taken.push(now);
        }
        any
    }
}

static SPARE: std::sync::Mutex<Spare> = std::sync::Mutex::new(Spare { said: None, taken: Vec::new() });

/// How many streams there may be there, when there have turned out to be too many however small they come.
static FITS: AtomicUsize = AtomicUsize::new(usize::MAX);

/// How many of its streams the graphics card's decoding, and how many the processor.
static DECODING: std::sync::Mutex<(u32, u32)> = std::sync::Mutex::new((0, 0));

/// How many streams the graphics card's decoding, and how many the processor. One that Windows' MediaPlayer plays, in a process of
/// its own, is in neither: it doesn't say which it uses.
pub fn decoding() -> (u32, u32) {
    DECODING.lock().map_or((0, 0), |d| *d)
}

fn set_decoding(card: u32, processor: u32) {
    if let Ok(mut decoding) = DECODING.lock() {
        *decoding = (card, processor);
    }
}

/// Takes the room there is for one stream to come a size bigger, if there's any.
fn take_spare() -> bool {
    SPARE.lock().is_ok_and(|mut spare| spare.take(Instant::now()))
}

/// How many streams the PC keeps up with at once: as many as you like, till there have been too many.
pub fn fits() -> usize {
    FITS.load(Ordering::Relaxed)
}

/// What the wall's found this PC's graphics card and processors to take (pms-twatch's share.rs), kept from one time to the next so
/// that it needn't be found out again, by falling behind: a number for which card it is, that says nothing else of it, and how much
/// each takes, in millions of pixels a second (0: nothing's been found out about that one).
fn managed_file() -> std::path::PathBuf {
    pms_tap::data_dir().join("twatch-decoding.txt")
}

/// Those three.
type Managed = (u64, f32, f32);

/// Those, from what the wall said or the file has: None if that isn't what they are.
fn managed(words: &str) -> Option<Managed> {
    let mut words = words.split_whitespace();
    let got = (words.next()?.parse().ok()?, words.next()?.parse().ok()?, words.next()?.parse().ok()?);
    (words.next().is_none() && got.1 >= 0.0 && got.2 >= 0.0 && f32::max(got.1, got.2) > 0.0 && f32::max(got.1, got.2) < 1e6).then_some(got)
}

/// How long what's been found out has to have stood for the wall to say so (share.rs's `STOOD`), a little less.
const MANAGED_EVERY: Duration = Duration::from_secs(50);

/// A line of the wall's that's about every stream's decoding, and no one's: whether it was one.
fn about_room(line: &str) -> bool {
    let Some((word, rest)) = line.split_once(' ') else { return false };
    match word {
        "spare" => {
            if let Ok(mut spare) = SPARE.lock() {
                spare.said = Some(rest.trim().parse().unwrap_or(0));
            }
        }
        "fits" => {
            let fits = rest.trim().parse().unwrap_or(SLOTS);
            let fits = if fits >= SLOTS { usize::MAX } else { fits.max(1) };
            if FITS.swap(fits, Ordering::Relaxed) == fits {
                return true;
            }
            crate::log(if fits >= SLOTS { "Twatch TV: the players: as many streams as there are places for again".to_string() } else { format!("Twatch TV: the players: this PC keeps up with {fits} streams at once, however small they come") });
        }
        "decoding" => {
            let mut counts = rest.split_whitespace().map(|n| n.parse().unwrap_or(0).min(SLOTS as u32));
            set_decoding(counts.next().unwrap_or(0), counts.next().unwrap_or(0));
        }
        "managed" => {
            // Only when it's something new, and no oftener than it could have been found out again.
            static KEPT: std::sync::Mutex<Option<(Instant, Managed)>> = std::sync::Mutex::new(None);
            let new = |found: &Managed| {
                let Ok(mut kept) = KEPT.lock() else { return false };
                let new = kept.as_ref().is_none_or(|(at, was)| was != found && at.elapsed() > MANAGED_EVERY);
                if new {
                    *kept = Some((Instant::now(), *found));
                }
                new
            };
            if let Some((card, takes, processor)) = managed(rest).filter(new) {
                // In streams of 720p60, which is what there mostly is.
                for (what, much) in [("graphics card", takes), ("processor", processor)].into_iter().filter(|(_, much)| *much > 0.0) {
                    crate::log(format!("Twatch TV: the players: the {what} keeps up with about {:.1} times 720p60", much / 55.3));
                }
                if let Err(e) = crate::config::write_whole(&managed_file(), format!("{card} {takes:.0} {processor:.0}\n")) {
                    crate::log(format!("Twatch TV: couldn't keep how many streams this PC keeps up with: {e}"));
                }
            }
        }
        _ => return false,
    }
    true
}

/// How many bytes of video every player's fetched in all, as each says (`traffic`).
static TRAFFIC: AtomicU64 = AtomicU64::new(0);

/// How many bytes of video the players have fetched since PimpMyShell started: it only ever goes up.
pub fn traffic() -> u64 {
    TRAFFIC.load(Ordering::Relaxed)
}

/// Whether `line` is how much more has come to a player, which is added up here: it's no one stream's.
fn came(line: &str) -> bool {
    let Some(count) = line.strip_prefix("traffic ") else { return false };
    TRAFFIC.fetch_add(count.trim().parse::<u32>().unwrap_or(0).into(), Ordering::Relaxed);
    true
}

/// A line of the wall's: which slot's stream said it, and what.
fn read_walled(line: &str) -> Option<(usize, Said)> {
    let (slot, rest) = line.split_once(' ')?;
    Some((slot.parse().ok().filter(|s| *s < SLOTS)?, read(rest)?))
}

/// `<slot> as <number>`: which slot's lines are stream `number`'s from here on.
fn begins(line: &str) -> Option<(usize, u64)> {
    let (slot, id) = line.split_once(" as ")?;
    Some((slot.parse().ok()?, id.parse().ok()?))
}

/// A stream that's playing, drawing on a screen of its own: one of the streams the one player process for every set plays
/// (pms-twatch's wall, which has why there's one for them all), or, where that can't be or Windows' MediaPlayer has to play
/// it, a player process of its own.
pub struct Player {
    kind: Kind,
    pub screen: Option<Screen>,
}

enum Kind {
    /// A process of its own, and what it's told on.
    Own(pms_spawn::Child, Mouth),
    /// The wall's: which of its slots, and which wall it was (they're numbered: one that's ended takes its streams with it).
    Walled(usize, u64),
}

/// The one player process for every set's stream.
struct Wall {
    number: u64,
    child: pms_spawn::Child,
    to: Mouth,
    /// Whose each slot's stream is: its number, where what it says goes, and whether what's said there is its own by now, the wall
    /// having said its number back (`as`): until then it's what the stream before it there said last.
    slots: Vec<Option<(u64, Sender<Event>, bool)>>,
    /// How it was started: sandboxed, and through the relay. A stream that needs it otherwise needs another.
    sandboxed: bool,
    relayed: bool,
    /// Since when it's had nothing to play.
    idle: Option<Instant>,
}

/// How many streams the wall has room for (pms-twatch's SLOTS).
const SLOTS: usize = 32;
/// How long the wall stays with nothing to play: a set that's between two streams finds it still there.
const WALL_IDLES: Duration = Duration::from_secs(30);

static WALL: std::sync::Mutex<Option<Wall>> = std::sync::Mutex::new(None);
static WALLS: AtomicU64 = AtomicU64::new(0);

/// `PMS_TWATCH_PLAYER`, for trying things out: `apart` (each stream in a process of its own, as before there was the wall),
/// `mediaplayer` (Windows' MediaPlayer plays it, as before there was the engine), or `no-engine`, `no-picture` and `stops`
/// (the engine fails that way, and MediaPlayer takes over, as it would for real).
fn tryout() -> Option<String> {
    std::env::var("PMS_TWATCH_PLAYER").ok().filter(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
}

/// Ends the wall, if there's one: its streams are over (each set hears so, and starts again as it sees fit). For when the
/// way the video goes changes, or the sandbox, and when the sets are done.
pub fn end_wall() {
    if let Ok(mut wall) = WALL.lock() {
        end(&mut wall);
    }
}

fn end(wall: &mut Option<Wall>) {
    end_saying(wall, Said::Ended);
}

/// The one player for every set ended, and each of its streams told it's `said`.
fn end_saying(wall: &mut Option<Wall>, said: Said) {
    let Some(mut w) = wall.take() else { return };
    w.child.kill();
    set_decoding(0, 0);
    for (id, events, _) in w.slots.drain(..).flatten() {
        let _ = events.send(Event::Player { id, said: said.clone() });
    }
    if w.child.wait_timeout(Duration::from_secs(2)).is_none() {
        crate::log(format!("twatch: the players' process {} hasn't ended 2 s after it was killed; not waiting for it", w.child.id()));
    }
}

/// Once a second or so: a wall that's had nothing to play for a while goes, and one that's stopped reading what it's told (a
/// graphics driver that never came back from something, say): its streams start again on another.
pub fn tidy(now: Instant) {
    let Ok(mut wall) = WALL.lock() else { return };
    let stuck = wall.as_ref().is_some_and(|w| w.to.stuck());
    if stuck {
        crate::log("Twatch TV: the one player for every set has stopped reading what it's told: ended, and its streams start again");
    }
    if stuck || wall.as_ref().is_some_and(|w| w.idle.is_some_and(|since| now.duration_since(since) > WALL_IDLES)) {
        end(&mut wall);
    }
}

impl Player {
    /// One that's nobody's, and does nothing it's told: for the sets' own tests.
    #[cfg(test)]
    pub(super) fn stand_in() -> Player {
        Player { kind: Kind::Walled(0, u64::MAX), screen: None }
    }

    /// Starts `url` playing, within `pace`, on a screen of its own. What it says goes to `events`, tagged with `id`.
    ///
    /// The player's a helper (pms-spawn): in a job that ends with the daemon, as its only process, with no console. The
    /// screen has no name, and is handed to it. The stream's address, which carries Twitch's token for it, and the proxy,
    /// which can carry a password, go down its stdin, never on its command line or in its environment, where any program
    /// could read them. Through the proxy, it goes as `session` (net::route_as): the somebody the stream was found as.
    ///
    /// `own_player`: Windows' MediaPlayer plays it, in a process of its own, the engine having failed on this channel. `aside`: it's
    /// one of Twaterama's own, away from the taskbar's sets' (`room`).
    #[allow(clippy::too_many_arguments)]
    pub fn start(url: &str, session: Option<&crate::net::Session>, pace: &Pace, own_player: bool, aside: bool, id: u64, events: Sender<Event>) -> Result<Player, String> {
        let how = tryout();
        if own_player || matches!(how.as_deref(), Some("apart" | "mediaplayer")) {
            return Player::start_own(url, session, pace, own_player, id, events);
        }
        match Player::start_walled(url, session, pace, aside, id, events.clone()) {
            Ok(player) => Ok(player),
            Err(e) => {
                crate::log(format!("twatch: the one player for every set couldn't take another stream ({e}): this one gets a player of its own"));
                Player::start_own(url, session, pace, false, id, events)
            }
        }
    }

    /// As one of the wall's streams: the wall's started if it isn't there, or isn't as this stream needs it.
    fn start_walled(url: &str, session: Option<&crate::net::Session>, pace: &Pace, aside: bool, id: u64, events: Sender<Event>) -> Result<Player, String> {
        let sandbox = crate::sandbox::for_online(crate::sandbox::Helper::Twatch, crate::net::Use::Video, session, &[])?;
        let (sandboxed, relayed) = (sandbox.is_some(), sandbox.as_ref().and_then(|(_, relayed)| relayed.clone()));
        let mut wall = WALL.lock().map_err(|_| "the players' lock")?;
        // One that's ended by itself, or was started another way (the sandbox switched, the proxy come or gone), is done with.
        if wall.as_mut().is_some_and(|w| w.child.try_wait().is_some() || (w.sandboxed, w.relayed) != (sandboxed, relayed.is_some())) {
            end(&mut wall);
        }
        if wall.is_none() {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?.with_file_name("pms-twatch.exe");
            let command = pms_spawn::Command::new(exe).arg("--wall").stdin(pms_spawn::Stdio::Piped).stdout(pms_spawn::Stdio::Piped).power(crate::efficiency::flags(crate::efficiency::Part::Twatch));
            let mut child = match sandbox {
                Some((container, _)) => command.container(container),
                None => command,
            }
            .spawn()?;
            let (Some(stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else { return Err("pms-twatch: no pipes".into()) };
            let to = Mouth::new(stdin, "the players")?;
            if let Some(how) = tryout() {
                to.say(format!("player {how}\n"));
            }
            if let Ok(mut spare) = SPARE.lock() {
                (spare.said, spare.taken) = (None, Vec::new());
            }
            FITS.store(usize::MAX, Ordering::Relaxed);
            set_decoding(0, 0);
            if let Some((card, takes, processor)) = std::fs::read_to_string(managed_file()).ok().and_then(|kept| managed(&kept)) {
                to.say(format!("room {card} {takes:.0} {processor:.0}\n"));
            }
            let number = WALLS.fetch_add(1, Ordering::Relaxed) + 1;
            std::thread::spawn(move || hear(number, stdout));
            crate::log(format!("Twatch TV: one player (pid {}) for every set's stream", child.id()));
            *wall = Some(Wall { number, child, to, slots: (0..SLOTS).map(|_| None).collect(), sandboxed, relayed: relayed.is_some(), idle: None });
        }
        let w = wall.as_mut().ok_or("no player")?;
        let slot = room(&w.slots.iter().map(Option::is_some).collect::<Vec<_>>(), aside).ok_or("it has no room")?;
        let screen = Screen::unnamed()?;
        let (mapping, frame) = screen.handles();
        let mapping = pms_spawn::hand_to(w.child.handle(), mapping)?;
        let frame = pms_spawn::hand_to(w.child.handle(), frame).inspect_err(|_| pms_spawn::take_back(w.child.handle(), mapping))?;
        // Through the proxy, if that's where the video goes; sandboxed, by way of the relay in its container.
        let proxy = relayed.or_else(|| crate::net::route_as(crate::net::Use::Video, session)).map_or(String::new(), |p| format!("{slot} proxy {p}\n"));
        if !w.to.say(format!("{slot} as {id}\n{proxy}{slot} play {mapping} {frame} {} {} {url}\n", pace.limit(), pace.floor())) {
            return Err("pms-twatch isn't listening".into());
        }
        w.slots[slot] = Some((id, events, false));
        w.idle = None;
        Ok(Player { kind: Kind::Walled(slot, w.number), screen: Some(screen) })
    }

    /// In a process of its own, as every stream was before the wall: for Windows' MediaPlayer, and for trying things.
    fn start_own(url: &str, session: Option<&crate::net::Session>, pace: &Pace, own_player: bool, id: u64, events: Sender<Event>) -> Result<Player, String> {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?.with_file_name("pms-twatch.exe");
        let screen = Screen::unnamed()?;
        let (mapping, frame) = screen.handles();
        let (mapping, frame) = (pms_spawn::Shared::new(mapping)?, pms_spawn::Shared::new(frame)?);
        let sandbox = crate::sandbox::for_online(crate::sandbox::Helper::Twatch, crate::net::Use::Video, session, &[])?;
        // Sandboxed, through a proxy, it goes by way of the relay in its container: the address it's given is that.
        let command = pms_spawn::Command::new(exe)
            .arg("--screen")
            .args([mapping.number().to_string(), frame.number().to_string(), pace.limit().to_string(), pace.floor().to_string()])
            .inherit(&mapping)
            .inherit(&frame)
            .stdin(pms_spawn::Stdio::Piped)
            .stdout(pms_spawn::Stdio::Piped)
            .power(crate::efficiency::flags(crate::efficiency::Part::Twatch));
        let (command, relayed) = match sandbox {
            Some((c, relayed)) => (command.container(c), relayed),
            None => (command, None),
        };
        let mut child = command.spawn()?;
        let (Some(stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else { return Err("pms-twatch: no pipes".into()) };
        let to = Mouth::new(stdin, "a player")?;
        // Through the proxy, if that's where the video goes: then it fetches everything itself, not Windows.
        let proxy = relayed.or_else(|| crate::net::route_as(crate::net::Use::Video, session)).map_or(String::new(), |p| format!("proxy {p}\n"));
        let how = if own_player { "player mediaplayer\n".to_string() } else { tryout().filter(|how| how != "apart").map_or(String::new(), |how| format!("player {how}\n")) };
        if !to.say(format!("{proxy}{how}play {url}\n")) {
            return Err("pms-twatch isn't listening".into());
        }
        std::thread::spawn(move || {
            let mut stdout = std::io::BufReader::new(stdout);
            while let Some(line) = next_line(&mut stdout) {
                let Some(line) = line.filter(|line| !came(line)) else { continue };
                if let Some(said) = read(&line) {
                    let _ = events.send(Event::Player { id, said });
                }
            }
            let _ = events.send(Event::Player { id, said: Said::Ended });
        });
        Ok(Player { kind: Kind::Own(child, to), screen: Some(screen) })
    }

    pub fn tell(&mut self, line: &str) {
        match &mut self.kind {
            Kind::Own(_, to) => {
                to.say(format!("{line}\n"));
            }
            Kind::Walled(slot, number) => {
                if let Ok(mut wall) = WALL.lock()
                    && let Some(w) = wall.as_mut().filter(|w| w.number == *number)
                {
                    w.to.say(format!("{slot} {line}\n"));
                }
            }
        }
    }

    /// Whether it's one of the wall's streams: one the engine can't play is over then, and Windows' MediaPlayer needs a
    /// player of its own to play it in.
    pub fn walled(&self) -> bool {
        matches!(self.kind, Kind::Walled(..))
    }

    /// Its screen.
    pub fn screen(&mut self) -> Option<&Screen> {
        self.screen.as_ref()
    }

    /// In efficiency mode or out of it from now on, or behind other programs (pms_spawn's `power`): whether that's been done, or is to
    /// be asked for again (`efficiency::put`). The wall's one process for every stream: they're all told the same.
    pub fn power(&self, flags: u32) -> bool {
        match &self.kind {
            Kind::Own(child, _) => crate::efficiency::put(child, flags),
            Kind::Walled(_, number) => WALL.lock().is_ok_and(|wall| wall.as_ref().filter(|w| w.number == *number).is_some_and(|w| crate::efficiency::put(&w.child, flags))),
        }
    }

    /// Hands `handle`, one of its process's, to process `to` (pms_spawn's `pass`): the number `to` has it by.
    pub fn pass(&self, handle: u64, to: std::os::windows::io::RawHandle) -> Result<usize, String> {
        match &self.kind {
            Kind::Own(child, _) => pms_spawn::pass(child.handle(), handle as usize, to),
            Kind::Walled(_, number) => {
                let wall = WALL.lock().map_err(|_| "the players' lock")?;
                let w = wall.as_ref().filter(|w| w.number == *number).ok_or("its player's gone")?;
                pms_spawn::pass(w.child.handle(), handle as usize, to)
            }
        }
    }

    /// Its process: 0 if that's a wall that's gone.
    pub fn pid(&self) -> u32 {
        match &self.kind {
            Kind::Own(child, _) => child.id(),
            Kind::Walled(_, number) => WALL.lock().ok().and_then(|wall| wall.as_ref().filter(|w| w.number == *number).map(|w| w.child.id())).unwrap_or(0),
        }
    }
}

/// What wall `number` says, until it ends: each stream's lines to whoever has its slot; then, if it ended by itself, the end
/// of every stream it had.
fn hear(number: u64, stdout: File) {
    let mut lost = false;
    let mut stdout = std::io::BufReader::new(stdout);
    while let Some(line) = next_line(&mut stdout) {
        let Some(line) = line else { continue };
        if let Some((slot, id)) = begins(&line) {
            if let Ok(mut wall) = WALL.lock()
                && let Some(Some(whose)) = wall.as_mut().filter(|w| w.number == number).and_then(|w| w.slots.get_mut(slot))
                && whose.0 == id
            {
                whose.2 = true;
            }
            continue;
        }
        match read_walled(&line) {
            Some((slot, said)) => {
                let whose = WALL.lock().ok().and_then(|wall| wall.as_ref().filter(|w| w.number == number).and_then(|w| w.slots.get(slot).cloned().flatten()));
                if let Some((id, events, true)) = whose {
                    let _ = events.send(Event::Player { id, said });
                }
            }
            // What's about them all.
            None => {
                // What there's room for is the wall's that's there now: the last words of one before it say nothing of that.
                let ours = || WALL.lock().is_ok_and(|wall| wall.as_ref().is_some_and(|w| w.number == number));
                if came(&line) || (ours() && about_room(&line)) {
                    continue;
                }
                if let Some(note) = line.strip_prefix("note ") {
                    crate::log(format!("Twatch TV: the players: {note}"));
                } else if let Some(why) = line.strip_prefix("lost ") {
                    crate::log(format!("Twatch TV: the players lost their graphics device: {why}; every stream starts again on a new one"));
                    lost = true;
                }
            }
        }
    }
    if let Ok(mut wall) = WALL.lock()
        && wall.as_ref().is_some_and(|w| w.number == number)
    {
        if lost {
            end_saying(&mut wall, Said::Lost);
        } else {
            crate::log("Twatch TV: the one player for every set ended by itself: its streams start again");
            end(&mut wall);
        }
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        match &mut self.kind {
            Kind::Own(child, _) => {
                child.kill();
                // A player stuck in a driver doesn't end when it's killed, and waiting for it here would hold up its Twatch
                // group's thread, and through Group::stop the daemon's loop. It's been killed, and it's in its job: it goes
                // when it can.
                if child.wait_timeout(std::time::Duration::from_secs(2)).is_none() {
                    crate::log(format!("twatch: player {} hasn't ended 2 s after it was killed; not waiting for it", child.id()));
                }
            }
            Kind::Walled(slot, number) => {
                if let Ok(mut wall) = WALL.lock()
                    && let Some(w) = wall.as_mut().filter(|w| w.number == *number)
                {
                    w.to.say(format!("{slot} stop\n"));
                    w.slots[*slot] = None;
                    if w.slots.iter().all(Option::is_none) {
                        w.idle = Some(Instant::now());
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn twaterama_s_own_streams_go_where_there_are_fewest_and_the_taskbar_s_in_the_first() {
        let mut used = [false; SLOTS];
        for n in 0..7 {
            assert_eq!(room(&used, false), Some(n));
            used[n] = true;
        }
        let mut own = Vec::new();
        for _ in 0..12 {
            let slot = room(&used, true).unwrap();
            used[slot] = true;
            own.push(slot);
        }
        assert_eq!(own, [8, 12, 16, 20, 24, 28, 9, 13, 17, 21, 25, 29], "two on each");
        assert_eq!(room(&used, false), Some(7), "the taskbar's next still in one of its own");
        used[8..].fill(true);
        assert_eq!(room(&used, true), Some(7), "anywhere, when there's nowhere else");
        used.fill(true);
        assert_eq!((room(&used, true), room(&used, false)), (None, None));
    }

    #[test]
    fn a_tv_gets_the_shortest_rendition_at_least_as_tall_as_it_wants() {
        let tier = |height, fps| Tier { bandwidth: height * fps * 100, height, fps };
        let tiers = vec![tier(160, 30), tier(360, 30), tier(480, 30), tier(720, 30), tier(720, 60), tier(1080, 60)];
        assert_eq!(at_least(&tiers, 828), 1080, "a bit above, not below");
        assert_eq!(at_least(&tiers, 720), 720);
        assert_eq!(at_least(&tiers, 1656), 1080, "no taller than the stream has");
        assert_eq!(at_least(&tiers, 400), 480);
        assert_eq!(at_least(&[], 800), 936, "the usual steps before the stream's are known");
        assert_eq!(at_least(&[], 3000), 2160);
    }

    const HD: Quality = Quality { height: 720, fps: 60 };

    const MASTER: &str = "#EXTM3U\n\
        #EXT-X-MEDIA:TYPE=VIDEO,GROUP-ID=\"chunked\",NAME=\"1080p60 (source)\"\n\
        #EXT-X-STREAM-INF:BANDWIDTH=6500000,RESOLUTION=1920x1080,CODECS=\"avc1.64002A,mp4a.40.2\",VIDEO=\"chunked\",FRAME-RATE=60.000\nhttps://a/1080.m3u8\n\
        #EXT-X-STREAM-INF:BANDWIDTH=3400000,AVERAGE-BANDWIDTH=9,RESOLUTION=1280x720,VIDEO=\"720p60\",FRAME-RATE=60.000\nhttps://a/720p60.m3u8\n\
        #EXT-X-STREAM-INF:BANDWIDTH=1400000,RESOLUTION=852x480,VIDEO=\"480p30\",FRAME-RATE=30.000\nhttps://a/480.m3u8\n\
        #EXT-X-STREAM-INF:BANDWIDTH=160000,CODECS=\"mp4a.40.2\",VIDEO=\"audio_only\"\nhttps://a/audio.m3u8\n";

    fn pace(best: Quality, now: Instant) -> Pace {
        Pace::new(tiers(MASTER), best, now)
    }

    #[test]
    fn a_master_playlist_gives_its_video_renditions_lowest_first() {
        let got = tiers(MASTER);
        assert_eq!(got.iter().map(Tier::name).collect::<Vec<_>>(), ["480p30", "720p60", "1080p60"]);
        assert_eq!(got[1].bandwidth, 3_400_000, "BANDWIDTH, not AVERAGE-BANDWIDTH");
        assert!(tiers("nonsense").is_empty());
    }

    #[test]
    fn qualities_read_as_written() {
        assert_eq!(Quality::parse("720p60"), Some(HD));
        assert_eq!(Quality::parse("480p"), Some(Quality { height: 480, fps: 30 }));
        assert_eq!(Quality::parse("best"), None);
    }

    #[test]
    fn it_goes_no_higher_than_the_setting_allows() {
        let now = Instant::now();
        assert_eq!(pace(HD, now).limit(), 3_400_000);
        assert_eq!(pace(Quality { height: 1080, fps: 60 }, now).limit(), 6_500_000);
        assert_eq!(pace(Quality { height: 720, fps: 30 }, now).limit(), 1_400_000, "720p60 is too much for 720p30");
        assert_eq!(pace(HD, now).floor(), 1_400_000, "the audio-only one isn't a picture");
    }

    #[test]
    fn a_busy_machine_steps_it_down_and_quiet_brings_it_back() {
        let t0 = Instant::now();
        let mut p = pace(HD, t0);
        assert_eq!(p.check(true, t0 + Duration::from_secs(5)), None, "it's only just started");
        assert_eq!(p.check(true, t0 + SETTLE), Some(1_400_000));
        assert!(p.lowered());
        assert_eq!(p.why, Some(Why::Busy));
        assert_eq!(p.check(true, t0 + SETTLE * 3), None, "there's nowhere lower");
        assert_eq!(p.check(false, t0 + SETTLE + Duration::from_secs(10)), None);
        assert_eq!(p.check(false, t0 + SETTLE + RECOVER), Some(3_400_000));
        assert!(!p.lowered());
        assert_eq!(p.why, None);
        assert_eq!(p.check(false, t0 + SETTLE + RECOVER * 3), None, "no higher than it may go");
    }

    #[test]
    fn one_that_s_smaller_for_want_of_room_stays_so_whatever_size_it_s_shown_at_unless_that_s_bigger() {
        let (t0, full) = (Instant::now(), Quality { height: 1080, fps: 60 });
        let mut p = pace(full, t0);
        p.crowded(Some(1_400_000));
        assert_eq!(p.check(false, t0), Some(1_400_000));
        // Shown smaller, but not as small as it is: it isn't to go up to that by itself, with no room.
        p.aim_for(HD, t0 + Duration::from_secs(5));
        assert_eq!((p.limit(), p.why), (1_400_000, Some(Why::Busy)));
        assert_eq!(p.check_with(false, t0 + RECOVER * 2, || false), None);
        assert_eq!(p.check_with(false, t0 + RECOVER * 2, || true), Some(3_400_000));
        // Bigger than ever, as the one you're watching is: tried with that at once.
        p.crowded(Some(1_400_000));
        p.check(false, t0 + RECOVER * 2);
        p.aim_for(full, t0 + RECOVER * 2);
        assert_eq!((p.limit(), p.why), (6_500_000, None));
    }

    #[test]
    fn there_s_room_for_as_many_as_was_said_and_again_once_they_ve_been_counted() {
        let t0 = Instant::now();
        let mut spare = Spare { said: None, taken: Vec::new() };
        assert!((0..40).all(|_| spare.take(t0)), "nothing's been said");
        spare = Spare { said: Some(2), taken: Vec::new() };
        assert!(spare.take(t0) && spare.take(t0) && !spare.take(t0));
        // It's said only when it changes: two still, those two having come and there being room for more.
        assert!(!spare.take(t0 + TAKES / 2) && spare.take(t0 + TAKES));
        spare.said = Some(0);
        assert!(!spare.take(t0 + TAKES * 9));
    }

    #[test]
    fn one_there_s_no_room_to_decode_steps_down_once_each_time_it_s_said() {
        let t0 = Instant::now();
        let mut p = pace(HD, t0);
        p.crowded(None);
        let second = Duration::from_secs(1);
        assert_eq!(p.check(false, t0 + second), None, "not the moment it's started");
        assert_eq!(p.check(false, t0 + CROWDED_SETTLE), Some(1_400_000), "but it isn't forgotten");
        assert_eq!(p.why, Some(Why::Busy));
        assert_eq!(p.check(false, t0 + SETTLE), None);
        // As small as it comes.
        p.crowded(None);
        assert_eq!(p.check(false, t0 + SETTLE + second), None);
        // Back up once there's room, and not before, however long that takes.
        let later = t0 + CROWDED_SETTLE + ROOM_RECOVER;
        assert_eq!(p.check_with(false, later - second, || panic!("it's too soon to ask")), None);
        assert_eq!(p.check_with(false, later + 10 * RECOVER, || false), None);
        assert_eq!(p.check_with(false, later + 10 * RECOVER, || true), Some(3_400_000));
        assert_eq!((p.why, p.lowered()), (None, false));
    }

    #[test]
    fn one_that_started_smaller_for_want_of_room_is_taken_at_its_word() {
        let t0 = Instant::now();
        let mut p = pace(Quality { height: 1080, fps: 60 }, t0);
        p.crowded(Some(1_400_000));
        assert_eq!(p.check(false, t0), Some(1_400_000), "two sizes down, at once");
        assert!(p.lowered());
        // One that's down for another reason goes back up as before, whatever room there is.
        let mut p = pace(HD, t0);
        assert_eq!(p.check(true, t0 + SETTLE), Some(1_400_000));
        assert_eq!(p.check_with(false, t0 + SETTLE + RECOVER, || panic!("it has nothing to do with room")), Some(3_400_000));
    }

    #[test]
    fn what_the_pc_was_found_to_take_reads_back_and_nonsense_isnt_taken() {
        assert_eq!(managed("1234567890123456789 1200 1100"), Some((1234567890123456789, 1200.0, 1100.0)));
        assert_eq!(managed("1 1200 0"), Some((1, 1200.0, 0.0)), "nothing known of the processor");
        for bad in ["", "1", "1 2", "1 2 3 4", "x 2 3", "1 NaN 3", "1 inf 3", "1 -2 3", "1 0 0", "1 1e9 3"] {
            assert_eq!(managed(bad), None, "{bad}");
        }
        assert!(!about_room("traffic 5") && !about_room("note spare 3") && !about_room("lost"));
        // And how many each is decoding: never more than there are places for, and nothing counted that isn't a number.
        for (said, are) in [("decoding 12 4", (12, 4)), ("decoding 9 99999", (9, SLOTS as u32)), ("decoding x", (0, 0)), ("decoding 0 3", (0, 3))] {
            assert!(about_room(said));
            assert_eq!(decoding(), are, "{said}");
        }
        set_decoding(0, 0);
    }

    #[test]
    fn stalls_close_together_step_it_down_and_stray_ones_dont() {
        let t0 = Instant::now();
        let mut p = pace(HD, t0);
        p.stalled(t0);
        assert_eq!(p.check(false, t0 + SETTLE), None, "one's nothing");
        p.stalled(t0 + STALL_WINDOW * 2);
        assert_eq!(p.check(false, t0 + STALL_WINDOW * 2), None, "nor two far apart");
        p.stalled(t0 + STALL_WINDOW * 2 + Duration::from_secs(1));
        assert_eq!(p.check(false, t0 + STALL_WINDOW * 2 + Duration::from_secs(2)), Some(1_400_000));
        assert_eq!(p.why, Some(Why::Stalling));
    }

    #[test]
    fn a_stream_getting_going_is_not_a_stream_held_back() {
        let t0 = Instant::now();
        let p = pace(HD, t0);
        assert!(!p.below(1_400_000, t0 + Duration::from_secs(5)));
        assert!(p.below(1_400_000, t0 + SETTLE * 2));
        assert!(!p.below(3_400_000, t0 + SETTLE * 2));
        assert!(!p.below(0, t0 + SETTLE * 2), "nothing's known yet");
    }

    /// A master playlist as Twitch gives it: each rendition its `VIDEO` name, size, rate and bandwidth, and the audio-only one.
    fn twitch(renditions: &[(&str, &str, &str, u32)]) -> String {
        let mut out = String::from("#EXTM3U\n#EXT-X-TWITCH-INFO:NODE=\"video-edge\",MANIFEST-NODE-TYPE=\"weaver_cluster\"\n");
        for (name, size, rate, bandwidth) in renditions {
            let shown = if *name == "chunked" { "1080p60 (source)" } else { *name };
            out += &format!("#EXT-X-MEDIA:TYPE=VIDEO,GROUP-ID=\"{name}\",NAME=\"{shown}\",AUTOSELECT=YES,DEFAULT=YES\n");
            out += &format!("#EXT-X-STREAM-INF:BANDWIDTH={bandwidth},RESOLUTION={size},CODECS=\"avc1.4D401F,mp4a.40.2\",VIDEO=\"{name}\",FRAME-RATE={rate}\nhttps://a/{name}.m3u8\n");
        }
        out + "#EXT-X-MEDIA:TYPE=VIDEO,GROUP-ID=\"audio_only\",NAME=\"audio_only\",AUTOSELECT=NO,DEFAULT=NO\n#EXT-X-STREAM-INF:BANDWIDTH=160000,CODECS=\"mp4a.40.2\",VIDEO=\"audio_only\"\nhttps://a/audio_only.m3u8\n"
    }

    /// Under each of the settings' qualities, lowest first, what plays, and the lowest it may step down to.
    fn under_each(master: &str) -> Vec<(String, String)> {
        let now = Instant::now();
        super::super::QUALITIES
            .iter()
            .map(|q| {
                let p = Pace::new(tiers(master), Quality::parse(q).unwrap(), now);
                assert!(p.limit() > 160_000 && p.floor() > 160_000, "{q}: a picture, never the audio alone, and a limit");
                (p.playing(p.limit()).unwrap().name(), p.playing(p.floor()).unwrap().name())
            })
            .collect()
    }

    fn each(names: [&str; 6], floor: &str) -> Vec<(String, String)> {
        names.iter().map(|n| (n.to_string(), floor.to_string())).collect()
    }

    #[test]
    fn a_transcoded_stream_plays_the_best_under_each_setting() {
        let master = twitch(&[
            ("chunked", "1920x1080", "60.000", 6_500_000),
            ("720p60", "1280x720", "60.000", 3_400_000),
            ("480p30", "852x480", "30.000", 1_400_000),
            ("360p30", "640x360", "30.000", 630_000),
            ("160p30", "284x160", "30.000", 230_000),
        ]);
        assert_eq!(tiers(&master).iter().map(Tier::name).collect::<Vec<_>>(), ["160p30", "360p30", "480p30", "720p60", "1080p60"], "and not the audio");
        // 720p is 720p at 30 frames a second, which this stream hasn't: 480p30 is the best that fits.
        assert_eq!(under_each(&master), each(["160p30", "360p30", "480p30", "480p30", "720p60", "1080p60"], "160p30"));
    }

    #[test]
    fn a_stream_with_only_its_source_plays_it_whatever_the_setting() {
        let source = twitch(&[("chunked", "1920x1080", "60.000", 6_500_000)]);
        assert_eq!(under_each(&source), each(["1080p60"; 6], "1080p60"));
        let small = twitch(&[("chunked", "1280x720", "30.000", 2_500_000)]);
        assert_eq!(under_each(&small), each(["720p30"; 6], "720p30"));
    }

    #[test]
    fn a_stream_with_a_few_plays_the_best_that_fits_or_else_its_lowest() {
        let master = twitch(&[("chunked", "1920x1080", "60.000", 6_500_000), ("480p30", "852x480", "30.000", 1_400_000), ("360p30", "640x360", "30.000", 630_000)]);
        assert_eq!(under_each(&master), each(["360p30", "360p30", "480p30", "480p30", "480p30", "1080p60"], "360p30"));
        // And source with one of 60 frames a second under it: 720p at 30 has nothing to fit, nor has 160p.
        let quick = twitch(&[("chunked", "1920x1080", "60.000", 6_500_000), ("720p60", "1280x720", "60.000", 3_400_000)]);
        assert_eq!(under_each(&quick), each(["720p60", "720p60", "720p60", "720p60", "720p60", "1080p60"], "720p60"));
    }

    #[test]
    fn a_rendition_is_known_by_its_shorter_side_and_its_name_when_it_has_no_rate() {
        let master = "#EXTM3U\n\
            #EXT-X-STREAM-INF:BANDWIDTH=6000000,RESOLUTION=1080x1920,VIDEO=\"chunked\",FRAME-RATE=30.000\nhttps://a/s.m3u8\n\
            #EXT-X-STREAM-INF:BANDWIDTH=3400000,RESOLUTION=1280x720,VIDEO=\"720p60\"\nhttps://a/720.m3u8\n\
            #EXT-X-STREAM-INF:BANDWIDTH=200000,RESOLUTION=284x160,VIDEO=\"audio_only\"\nhttps://a/audio.m3u8\n";
        assert_eq!(tiers(master).iter().map(Tier::name).collect::<Vec<_>>(), ["720p60", "1080p30"], "upright, and audio by its name");
    }

    #[test]
    fn a_stream_with_no_renditions_has_no_limit() {
        let p = Pace::new(Vec::new(), HD, Instant::now());
        assert_eq!((p.limit(), p.floor()), (0, 0));
    }

    #[test]
    fn what_the_player_says_is_understood() {
        assert_eq!(read("playing 1280 720"), Some(Said::Playing));
        assert_eq!(read("rate 3400000"), Some(Said::Rate(3_400_000)));
        assert_eq!(read("late"), Some(Said::Late));
        assert_eq!(read("crowded"), Some(Said::Crowded(None)));
        assert_eq!(read("crowded 1400000"), Some(Said::Crowded(Some(1_400_000))));
        // What's come is every stream's, and only added up: one that isn't a number adds nothing.
        let before = traffic();
        assert!(came("traffic 1500") && came("traffic -3") && !came("0 rate 1500"));
        assert!(traffic() >= before + 1500);
        assert_eq!(read_walled("traffic 1500"), None);
        assert_eq!(read("failed it broke badly"), Some(Said::Failed("it broke badly".into())));
        assert_eq!(read("surface 1192"), Some(Said::Surface(1192, None)));
        let part = pms_screen::Part { left: 87, top: 0, width: 85, height: 48, across: 435, down: 100 };
        assert_eq!(read("surface 2532 87 0 85 48 435 100"), Some(Said::Surface(2532, Some(part))));
        assert_eq!(read("surface 2532 87 0 85"), None, "half a part is no surface");
        assert_eq!(read("preview 3120"), Some(Said::Preview(3120)));
        // The wall's lines say whose they are first.
        assert_eq!(read_walled("3 rate 1327200"), Some((3, Said::Rate(1_327_200))));
        assert_eq!(read_walled("1 surface 2532 87 0 85 48 435 100"), Some((1, Said::Surface(2532, Some(part)))));
        assert_eq!(read_walled("note frames: not straight to the taskbar"), None, "one that's about them all");
        assert_eq!(read_walled("32 playing 852 480"), None, "there's no such slot");
        assert_eq!(begins("3 as 118"), Some((3, 118)));
        assert_eq!((begins("3 rate 118"), begins("3 failed it went as 4")), (None, None));
        assert_eq!(read("fallback picture no picture 20 s after its first segment"), Some(Said::Fallback(Fallback::Picture, "no picture 20 s after its first segment".into())));
        assert_eq!(read("fallback start MSE didn't open"), Some(Said::Fallback(Fallback::Start, "MSE didn't open".into())));
        assert_eq!(read("fallback stopped error 3"), Some(Said::Fallback(Fallback::Stopped, "error 3".into())));
        assert_eq!(read("surface"), None);
        assert_eq!(read("what"), None);
    }
}
