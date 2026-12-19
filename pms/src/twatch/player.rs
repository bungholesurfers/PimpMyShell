//! The player process (pms-twatch), and how high it's allowed to go.
//!
//! A stream comes in renditions. The player gets the master playlist and Windows' adaptive source picks among them by itself as the
//! network allows, under a limit set here: the best the settings allow, one step lower for as long as the machine is busy or the
//! stream keeps stalling.

use std::io::{BufRead, Write};
use std::fs::File;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use pms_screen::Screen;

use super::Event;

/// Stalls this close together mean the network isn't keeping up.
const STALLS: usize = 2;
const STALL_WINDOW: Duration = Duration::from_secs(60);
/// How long a step down lasts before another can be taken, and how long things must stay quiet to go back up one.
const SETTLE: Duration = Duration::from_secs(30);
const RECOVER: Duration = Duration::from_secs(300);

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

/// The height of rendition to aim for so that a picture `lines` high has at least that many from its stream: the shortest of
/// `tiers` that's as tall, or else the tallest there is; with none known yet, the usual steps.
pub fn at_least(tiers: &[Tier], lines: u32) -> u32 {
    if tiers.is_empty() {
        return [720, 936, 1080, 1440, 2160].into_iter().find(|&h| h >= lines).unwrap_or(2160);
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
}

impl Pace {
    /// Within `best`: the highest rendition that's no bigger and no quicker. A stream with none as low (one Twitch doesn't
    /// transcode has only its source, say) plays the lowest it has, rather than nothing: a setting never stops a stream playing.
    pub fn new(tiers: Vec<Tier>, best: Quality, now: Instant) -> Pace {
        let top = tiers.iter().rposition(|t| t.height <= best.height && t.fps <= best.fps).unwrap_or(0);
        Pace { tiers, top, at: top, why: None, moved: now, began: now, stalls: Vec::new() }
    }

    /// The most it may ever use has changed.
    pub fn aim_for(&mut self, best: Quality, now: Instant) {
        let tiers = std::mem::take(&mut self.tiers);
        *self = Pace::new(tiers, best, now);
    }

    /// The stream stalled.
    pub fn stalled(&mut self, now: Instant) {
        self.stalls.push(now);
    }

    /// Checks on things: the new limit, if it should change.
    pub fn check(&mut self, busy: bool, now: Instant) -> Option<u32> {
        self.stalls.retain(|t| now.duration_since(*t) < STALL_WINDOW);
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
            self.why = trouble;
            self.stalls.clear();
        } else {
            if self.at >= self.top || waited < RECOVER {
                return None;
            }
            self.at += 1;
            if self.at == self.top {
                self.why = None;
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
    Rate(u32),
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
        "rate" => Said::Rate(rest.parse().ok()?),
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

/// A line of the wall's: which slot's stream said it, and what.
fn read_walled(line: &str) -> Option<(usize, Said)> {
    let (slot, rest) = line.split_once(' ')?;
    Some((slot.parse().ok().filter(|s| *s < SLOTS)?, read(rest)?))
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
    Own(pms_spawn::Child, File),
    /// The wall's: which of its slots, and which wall it was (they're numbered: one that's ended takes its streams with it).
    Walled(usize, u64),
}

/// The one player process for every set's stream.
struct Wall {
    number: u64,
    child: pms_spawn::Child,
    stdin: File,
    /// Whose each slot's stream is: the set, its stream's number, and where what it says goes.
    slots: Vec<Option<(usize, u64, Sender<Event>)>>,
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
static WALLS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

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
    for (set, id, events) in w.slots.drain(..).flatten() {
        let _ = events.send(Event::Player { set, id, said: said.clone() });
    }
    if w.child.wait_timeout(Duration::from_secs(2)).is_none() {
        crate::log(format!("twatch: the players' process {} hasn't ended 2 s after it was killed; not waiting for it", w.child.id()));
    }
}

/// Once a second or so: a wall that's had nothing to play for a while goes.
pub fn tidy(now: Instant) {
    if let Ok(mut wall) = WALL.lock()
        && wall.as_ref().is_some_and(|w| w.idle.is_some_and(|since| now.duration_since(since) > WALL_IDLES))
    {
        end(&mut wall);
    }
}

impl Player {
    /// Starts `url` playing, within `pace`, on a screen of its own. What it says goes to `events`, tagged with `set` and `id`.
    ///
    /// The player's a helper (pms-spawn): in a job that ends with the daemon, as its only process, with no console. The
    /// screen has no name, and is handed to it. The stream's address, which carries Twitch's token for it, and the proxy,
    /// which can carry a password, go down its stdin, never on its command line or in its environment, where any program
    /// could read them. Through the proxy, it goes as `session` (net::route_as): the somebody the stream was found as.
    ///
    /// `own_player`: Windows' MediaPlayer plays it, in a process of its own, the engine having failed on this channel.
    pub fn start(url: &str, session: Option<&crate::net::Session>, pace: &Pace, own_player: bool, set: usize, id: u64, events: Sender<Event>) -> Result<Player, String> {
        let how = tryout();
        if own_player || matches!(how.as_deref(), Some("apart" | "mediaplayer")) {
            return Player::start_own(url, session, pace, own_player, set, id, events);
        }
        match Player::start_walled(url, session, pace, set, id, events.clone()) {
            Ok(player) => Ok(player),
            Err(e) => {
                crate::log(format!("twatch: the one player for every set couldn't take another stream ({e}): this one gets a player of its own"));
                Player::start_own(url, session, pace, false, set, id, events)
            }
        }
    }

    /// As one of the wall's streams: the wall's started if it isn't there, or isn't as this stream needs it.
    fn start_walled(url: &str, session: Option<&crate::net::Session>, pace: &Pace, set: usize, id: u64, events: Sender<Event>) -> Result<Player, String> {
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
            let (Some(mut stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else { return Err("pms-twatch: no pipes".into()) };
            if let Some(how) = tryout() {
                let _ = writeln!(stdin, "player {how}");
            }
            let number = WALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
            std::thread::spawn(move || hear(number, stdout));
            crate::log(format!("Twatch TV: one player (pid {}) for every set's stream", child.id()));
            *wall = Some(Wall { number, child, stdin, slots: (0..SLOTS).map(|_| None).collect(), sandboxed, relayed: relayed.is_some(), idle: None });
        }
        let w = wall.as_mut().ok_or("no player")?;
        let slot = w.slots.iter().position(Option::is_none).ok_or("it has no room")?;
        let screen = Screen::unnamed()?;
        let (mapping, frame) = screen.handles();
        let (mapping, frame) = (pms_spawn::hand_to(w.child.handle(), mapping)?, pms_spawn::hand_to(w.child.handle(), frame)?);
        // Through the proxy, if that's where the video goes; sandboxed, by way of the relay in its container.
        let proxy = relayed.or_else(|| crate::net::route_as(crate::net::Use::Video, session)).map_or(String::new(), |p| format!("{slot} proxy {p}\n"));
        w.stdin.write_all(format!("{proxy}{slot} play {mapping} {frame} {} {} {url}\n", pace.limit(), pace.floor()).as_bytes()).and_then(|()| w.stdin.flush()).map_err(|e| format!("pms-twatch: {e}"))?;
        w.slots[slot] = Some((set, id, events));
        w.idle = None;
        Ok(Player { kind: Kind::Walled(slot, w.number), screen: Some(screen) })
    }

    /// In a process of its own, as every stream was before the wall: for Windows' MediaPlayer, and for trying things.
    fn start_own(url: &str, session: Option<&crate::net::Session>, pace: &Pace, own_player: bool, set: usize, id: u64, events: Sender<Event>) -> Result<Player, String> {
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
        let (Some(mut stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else { return Err("pms-twatch: no pipes".into()) };
        // Through the proxy, if that's where the video goes: then it fetches everything itself, not Windows.
        let proxy = relayed.or_else(|| crate::net::route_as(crate::net::Use::Video, session)).map_or(String::new(), |p| format!("proxy {p}\n"));
        let how = if own_player { "player mediaplayer\n".to_string() } else { tryout().filter(|how| how != "apart").map_or(String::new(), |how| format!("player {how}\n")) };
        stdin.write_all(format!("{proxy}{how}play {url}\n").as_bytes()).map_err(|e| format!("pms-twatch: {e}"))?;
        std::thread::spawn(move || {
            for line in std::io::BufReader::new(stdout).lines().map_while(Result::ok) {
                if let Some(said) = read(&line) {
                    let _ = events.send(Event::Player { set, id, said });
                }
            }
            let _ = events.send(Event::Player { set, id, said: Said::Ended });
        });
        Ok(Player { kind: Kind::Own(child, stdin), screen: Some(screen) })
    }

    pub fn tell(&mut self, line: &str) {
        match &mut self.kind {
            Kind::Own(_, stdin) => {
                let _ = writeln!(stdin, "{line}");
                let _ = stdin.flush();
            }
            Kind::Walled(slot, number) => {
                if let Ok(mut wall) = WALL.lock()
                    && let Some(w) = wall.as_mut().filter(|w| w.number == *number)
                {
                    let _ = writeln!(w.stdin, "{slot} {line}");
                    let _ = w.stdin.flush();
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

    /// In efficiency mode or out of it from now on (pms_spawn's `power`): whether Windows took it. The wall's one process
    /// for every stream: they're all told the same.
    pub fn power(&self, flags: u32) -> bool {
        match &self.kind {
            Kind::Own(child, _) => child.set_power(flags),
            Kind::Walled(_, number) => WALL.lock().is_ok_and(|wall| wall.as_ref().filter(|w| w.number == *number).is_some_and(|w| w.child.set_power(flags))),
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
    for line in std::io::BufReader::new(stdout).lines().map_while(Result::ok) {
        match read_walled(&line) {
            Some((slot, said)) => {
                let whose = WALL.lock().ok().and_then(|wall| wall.as_ref().filter(|w| w.number == number).and_then(|w| w.slots.get(slot).cloned().flatten()));
                if let Some((set, id, events)) = whose {
                    let _ = events.send(Event::Player { set, id, said });
                }
            }
            // What's about them all.
            None => {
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
                    let _ = writeln!(w.stdin, "{slot} stop");
                    let _ = w.stdin.flush();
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
        assert_eq!(read("fallback picture no picture 20 s after its first segment"), Some(Said::Fallback(Fallback::Picture, "no picture 20 s after its first segment".into())));
        assert_eq!(read("fallback start MSE didn't open"), Some(Said::Fallback(Fallback::Start, "MSE didn't open".into())));
        assert_eq!(read("fallback stopped error 3"), Some(Said::Fallback(Fallback::Stopped, "error 3".into())));
        assert_eq!(read("surface"), None);
        assert_eq!(read("what"), None);
    }
}
