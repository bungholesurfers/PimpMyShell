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
    Note(String),
    /// Windows' Media Engine couldn't play it, so Windows' MediaPlayer does, which costs the PC more: how it failed, and why,
    /// for the log.
    Fallback(Fallback, String),
    /// A DirectComposition surface it presents each frame to, straight from the GPU: its handle, in the player (0: none any
    /// more), for Explorer to show.
    Surface(u64),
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
        "surface" => Said::Surface(rest.trim().parse().ok()?),
        _ => return None,
    })
}

/// A running player, drawing on a screen of its own.
pub struct Player {
    child: pms_spawn::Child,
    stdin: File,
    pub screen: Option<Screen>,
}

impl Player {
    /// Starts one, on the screen called `name`, within `pace`. What it says goes to `events`, tagged with `set` and `id`.
    ///
    /// It's a helper (pms-spawn): in a job that ends with the daemon, as its only process, with no console. Its screen has no
    /// name, and is handed to it. The stream's address, which carries Twitch's token for it, and the proxy, which can carry a
    /// password, go down its stdin before anything else, never on its command line or in its environment, where any program
    /// could read them. Through the proxy, it goes as `session` (net::route_as): the somebody the stream was found as.
    ///
    /// `own_player`: Windows' MediaPlayer plays it, the engine having failed on this channel partway through.
    pub fn start(url: &str, session: Option<&crate::net::Session>, pace: &Pace, own_player: bool, set: usize, id: u64, events: Sender<Event>) -> Result<Player, String> {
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
        // For trying things out: `mediaplayer` (Windows' MediaPlayer plays it, as before there was the engine), or `no-engine`
        // and `no-picture` (the engine fails that way, and MediaPlayer takes over, as it would for real).
        let how = std::env::var("PMS_TWATCH_PLAYER").ok().filter(|p| p.chars().all(|c| c.is_ascii_alphabetic() || c == '-')).map_or(String::new(), |p| format!("player {p}\n"));
        let how = if own_player { "player mediaplayer\n".to_string() } else { how };
        stdin.write_all(format!("{proxy}{how}play {url}\n").as_bytes()).map_err(|e| format!("pms-twatch: {e}"))?;
        std::thread::spawn(move || {
            for line in std::io::BufReader::new(stdout).lines().map_while(Result::ok) {
                if let Some(said) = read(&line) {
                    let _ = events.send(Event::Player { set, id, said });
                }
            }
            let _ = events.send(Event::Player { set, id, said: Said::Ended });
        });
        Ok(Player { child, stdin, screen: Some(screen) })
    }

    pub fn tell(&mut self, line: &str) {
        let _ = writeln!(self.stdin, "{line}");
        let _ = self.stdin.flush();
    }

    /// Its screen.
    pub fn screen(&mut self) -> Option<&Screen> {
        self.screen.as_ref()
    }

    /// In efficiency mode or out of it from now on (pms_spawn's `power`): whether Windows took it.
    pub fn power(&self, flags: u32) -> bool {
        self.child.set_power(flags)
    }

    /// Its process.
    pub fn pid(&self) -> u32 {
        self.child.id()
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        self.child.kill();
        // A player stuck in a driver doesn't end when it's killed, and waiting for it here would hold up its Twatch group's
        // thread, and through Group::stop the daemon's loop. It's been killed, and it's in its job: it goes when it can.
        if self.child.wait_timeout(std::time::Duration::from_secs(2)).is_none() {
            crate::log(format!("twatch: player {} hasn't ended 2 s after it was killed; not waiting for it", self.child.id()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(read("surface 1192"), Some(Said::Surface(1192)));
        assert_eq!(read("fallback picture no picture 20 s after its first segment"), Some(Said::Fallback(Fallback::Picture, "no picture 20 s after its first segment".into())));
        assert_eq!(read("fallback start MSE didn't open"), Some(Said::Fallback(Fallback::Start, "MSE didn't open".into())));
        assert_eq!(read("fallback stopped error 3"), Some(Said::Fallback(Fallback::Stopped, "error 3".into())));
        assert_eq!(read("surface"), None);
        assert_eq!(read("what"), None);
    }
}
