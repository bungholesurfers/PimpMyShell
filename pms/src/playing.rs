//! What the PC's playing, for channel 1's videos (ph1/), and the listener they move by.
//!
//! What's on, and the keys for it, are Windows' own: whatever plays music or a film tells Windows what it is (it's what the volume keys'
//! flyout and a keyboard's play key go by), and Windows tells whoever asks, and passes on a press. It's asked only while there's a TV
//! on the taskbar, by a thread of its own (`run`), as some of it waits on the player. It never goes online, and it's never kept or logged:
//! the song's name goes to the TVs and nowhere else.
//!
//! The listener is pms-ears.exe, in the strictest sandbox there is that can hear anything. It hears the PC's own sound, never a microphone,
//! and all that comes of it is figures on a board (pms-ears' lib.rs), which the studio's handed too. It's there only while a set's
//! showing a video to something that's playing, and a while after, and only if the settings say so (`ph1_listens`): without it the
//! videos go by the clock.

use std::io::{BufReader, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use pms_ears::Board;
use pms_screen::Deck;
use windows::Foundation::TypedEventHandler;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Session, GlobalSystemMediaTransportControlsSessionManager as Manager, GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
};

use crate::ph1::Song;
use crate::sandbox::Helper;

/// The program.
pub const EARS: &str = "pms-ears.exe";

/// How often it's looked at anyway, though Windows says when something changes: not every player says all it should.
const LOOKS: Duration = Duration::from_secs(3);
/// How long before it's asked again, where Windows wouldn't say who knows.
const ASKS_AGAIN: Duration = Duration::from_secs(60);
/// How long the listener's kept once no set's showing a video: Smart-o-Matic may be back in a moment.
const LINGERS: Duration = Duration::from_secs(20);
/// The most times the listener's started in `STARTS_IN`, after which it waits that long.
const STARTS: usize = 3;
const STARTS_IN: Duration = Duration::from_secs(60);
/// The longest a name's taken for (a stream's title can go on and on), in letters.
const LONGEST: usize = 200;
/// How far apart two tellings of when a song began can be and be the same one, in ms: players round, each its own way.
const SAME: i64 = 700;

// --- What's on ----------------------------------------------------------------------------------------------------------------

/// What the thread that asks Windows is told, and what it last found.
#[derive(Default)]
struct Shared {
    song: Option<Song>,
    /// Whether it's to be there; whether it is.
    wanted: bool,
    running: bool,
    /// Something's changed, as Windows says; and the keys pressed since it last looked.
    news: bool,
    pressed: Vec<Deck>,
}

static SHARED: Mutex<Option<Shared>> = Mutex::new(None);
static WAKE: Condvar = Condvar::new();

fn shared() -> MutexGuard<'static, Option<Shared>> {
    SHARED.lock().unwrap_or_else(PoisonError::into_inner)
}

/// One of channel 1's keys on a remote, for the player whose song's on.
pub(crate) fn press(key: Deck) {
    let mut s = shared();
    let s = s.get_or_insert_default();
    if s.running && s.pressed.len() < 8 {
        s.pressed.push(key);
        WAKE.notify_all();
    }
}

/// Something about what's playing changed.
fn news() {
    if let Some(s) = shared().as_mut() {
        s.news = true;
        WAKE.notify_all();
    }
}

/// Tells `tell` what's on now, holding it so meanwhile: whoever tells it on tells the newest last.
pub(crate) fn with_song<T>(tell: impl FnOnce(Option<&Song>) -> T) -> T {
    tell(shared().as_ref().and_then(|s| s.song.as_ref()))
}

/// Whoever knows what's playing in Windows, asked for till there's one: none if this isn't wanted any more first. (Just after signing in,
/// it may not be there yet.)
fn manager() -> Option<Manager> {
    let mut said = false;
    loop {
        match Manager::RequestAsync().and_then(|asked| asked.join()) {
            Ok(m) => return Some(m),
            Err(e) if !said => {
                said = true;
                crate::log(format!("what's playing: Windows won't say ({e}); it's asked again each minute, and channel 1 has no videos till then"));
            }
            Err(_) => {}
        }
        let guard = WAKE.wait_timeout_while(shared(), ASKS_AGAIN, |s| s.as_ref().is_some_and(|s| s.wanted)).unwrap_or_else(PoisonError::into_inner).0;
        let mut guard = guard;
        if let Some(s) = guard.as_mut().filter(|s| !s.wanted) {
            s.running = false;
            return None;
        }
    }
}

/// The thread that asks Windows what's on, there while it's wanted.
fn run() {
    let Some(manager) = manager() else { return };
    let changed = manager.CurrentSessionChanged(&TypedEventHandler::new(|_, _| {
        news();
        Ok(())
    }));
    let mut watched: Option<Watched> = None;
    let mut last: Option<Song> = None;
    loop {
        let session = one_that_plays(&manager);
        if watched.as_ref().map(|w| &w.session) != session.as_ref() {
            watched = session.map(Watched::new);
        }
        let found = watched.as_mut().and_then(|w| w.song(last.as_ref()));
        if found != last {
            last.clone_from(&found);
            let mut s = shared();
            let s = s.get_or_insert_default();
            s.song = found;
            crate::studio::on_now(s.song.as_ref());
        }
        let pressed = {
            let mut s = shared();
            loop {
                let Some(state) = s.as_mut() else { break Vec::new() };
                if !state.wanted {
                    (state.running, state.song) = (false, None);
                    state.pressed.clear();
                    crate::studio::on_now(None);
                    drop(s);
                    if let Ok(token) = changed {
                        let _ = manager.RemoveCurrentSessionChanged(token);
                    }
                    return;
                }
                if std::mem::take(&mut state.news) || !state.pressed.is_empty() {
                    break std::mem::take(&mut state.pressed);
                }
                let (guard, late) = WAKE.wait_timeout(s, LOOKS).unwrap_or_else(PoisonError::into_inner);
                s = guard;
                if late.timed_out() {
                    break Vec::new();
                }
            }
        };
        if let Some(w) = &watched {
            for key in pressed {
                // Whether the player did it isn't said here: what it does next is what the video shows.
                let _ = match key {
                    Deck::Back => w.session.TrySkipPreviousAsync(),
                    Deck::Play => w.session.TryTogglePlayPauseAsync(),
                    Deck::Next => w.session.TrySkipNextAsync(),
                }
                .and_then(|asked| asked.join());
            }
        }
    }
}

fn plays(session: &Session) -> bool {
    session.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()).is_ok_and(|s| s == Status::Playing)
}

/// The player whose song it is: the one Windows' own keys would go to, unless that's stopped and another's playing.
fn one_that_plays(manager: &Manager) -> Option<Session> {
    let current = manager.GetCurrentSession().ok();
    if current.as_ref().is_some_and(plays) {
        return current;
    }
    let another = manager.GetSessions().ok().and_then(|all| all.into_iter().find(plays));
    another.or(current)
}

/// A player, and what Windows is asked to say when it changes.
struct Watched {
    session: Session,
    /// Its name, as people know it.
    player: String,
    tokens: [windows::core::Result<i64>; 3],
    /// When its song was first seen, for one that doesn't say how far in it is (ms on the wall clock).
    since: i64,
}

impl Watched {
    fn new(session: Session) -> Watched {
        let tokens = [
            session.MediaPropertiesChanged(&TypedEventHandler::new(|_, _| {
                news();
                Ok(())
            })),
            session.PlaybackInfoChanged(&TypedEventHandler::new(|_, _| {
                news();
                Ok(())
            })),
            session.TimelinePropertiesChanged(&TypedEventHandler::new(|_, _| {
                news();
                Ok(())
            })),
        ];
        let player = session.SourceAppUserModelId().map(|id| crate::toasts::app_name(&id.to_string())).unwrap_or_default();
        Watched { session, player: tidy(&player), tokens, since: wall() }
    }

    /// What it's playing, if it says; `last` is what was on when it was last asked.
    fn song(&mut self, last: Option<&Song>) -> Option<Song> {
        let info = self.session.GetPlaybackInfo().ok()?;
        let playing = match info.PlaybackStatus().ok()? {
            Status::Playing => true,
            // On its way from one song to the next: as it was.
            Status::Changing => last.is_some_and(|l| l.playing),
            Status::Paused => false,
            // Stopped, or closed: nothing's on.
            _ => return None,
        };
        let about = self.session.TryGetMediaPropertiesAsync().and_then(|asked| asked.join()).ok()?;
        let text = |t: windows::core::Result<windows::core::HSTRING>| tidy(&t.unwrap_or_default().to_string());
        let (title, album) = (text(about.Title()), text(about.AlbumTitle()));
        let artist = Some(text(about.Artist())).filter(|a| !a.is_empty()).unwrap_or_else(|| text(about.AlbumArtist()));
        if title.is_empty() && artist.is_empty() {
            return None;
        }
        let was = last.filter(|l| l.title == title && l.artist == artist);
        if was.is_none() {
            self.since = wall();
        }
        let (into, long) = self.how_far();
        let began = began(playing, into, was, self.since, wall());
        Some(Song { title, artist, album, player: self.player.clone(), playing, began, long })
    }

    /// How far in it is now, in ms, if it says; and how long it is (0 if it doesn't).
    fn how_far(&self) -> (Option<i64>, i64) {
        let Ok(t) = self.session.GetTimelineProperties() else { return (None, 0) };
        let ms = |t: windows::core::Result<windows::Foundation::TimeSpan>| t.map_or(0, |t| t.Duration / 10_000);
        let (start, end, at) = (ms(t.StartTime()), ms(t.EndTime()), ms(t.Position()));
        let long = end - start;
        // As of when it last said (ms on the wall clock: Windows counts from 1601). One that never has says that was then.
        let said = t.LastUpdatedTime().map_or(0, |t| t.UniversalTime / 10_000 - 11_644_473_600_000);
        let far = (said > 0 && long > 0).then(|| (at - start).max(0) + if plays(&self.session) { (wall() - said).max(0) } else { 0 });
        // Nothing's a day long but a stream that says any old thing.
        (far, if (1..24 * 3_600_000).contains(&long) { long } else { 0 })
    }
}

impl Drop for Watched {
    fn drop(&mut self) {
        let [about, playback, timeline] = &self.tokens;
        if let Ok(token) = about {
            let _ = self.session.RemoveMediaPropertiesChanged(*token);
        }
        if let Ok(token) = playback {
            let _ = self.session.RemovePlaybackInfoChanged(*token);
        }
        if let Ok(token) = timeline {
            let _ = self.session.RemoveTimelinePropertiesChanged(*token);
        }
    }
}

fn wall() -> i64 {
    pms_screen::now_ms() as i64
}

/// When the song began on the wall clock, as far in as it is; or, paused, how far in (`Song::began`). `into` is what its player says;
/// `was`, the same song as it last was; `since`, when it was first seen, and `now`, all in ms.
fn began(playing: bool, into: Option<i64>, was: Option<&Song>, since: i64, now: i64) -> i64 {
    // How far in it is by our own count, where its player doesn't say.
    let counted = was.map_or(now - since, |w| if w.playing { now - w.began } else { w.began });
    let into = into.unwrap_or(counted).max(0);
    let began = if playing { now - into } else { into };
    match was {
        Some(w) if w.playing == playing && (w.began - began).abs() < SAME => w.began,
        _ => began,
    }
}

/// `text` on one line, and no longer than anybody'd read.
fn tidy(text: &str) -> String {
    let line: String = text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    line.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(LONGEST).collect()
}

// --- The listener ---------------------------------------------------------------------------------------------------------------

/// The listener, as it runs.
struct Ears {
    child: pms_spawn::Child,
    /// Held for it to go on: it ends as this closes.
    _to: std::fs::File,
    board: Arc<Board>,
    sandboxed: bool,
}

/// What the daemon keeps of all this.
#[derive(Default)]
pub(crate) struct Playing {
    ears: Option<Ears>,
    /// Which board it is, counting from the daemon's start: none is 0.
    which: u64,
    watched_at: Option<Instant>,
    starts: Vec<Instant>,
}

impl Playing {
    /// Each second or so: asks Windows what's on while `tvs` (there's a TV on the taskbar, which is ours), and listens while a set's
    /// showing a video to it (`watched`), if the settings say so (`listens`).
    pub fn look(&mut self, tvs: bool, listens: bool, watched: bool) {
        {
            let mut s = shared();
            let s = s.get_or_insert_default();
            if s.wanted != tvs {
                s.wanted = tvs;
                WAKE.notify_all();
            }
            if tvs && !s.running {
                s.running = std::thread::Builder::new().name("what's playing".into()).spawn(run).is_ok();
            }
        }
        if watched {
            self.watched_at = Some(Instant::now());
        }
        let wanted = tvs && listens && self.watched_at.is_some_and(|t| t.elapsed() < LINGERS);
        if let Some(e) = &mut self.ears {
            if let Some(code) = e.child.try_wait() {
                crate::log(format!("ears: ended by itself (exit code {code:#x}); started again when it's wanted"));
                self.stop();
            } else if !wanted || e.sandboxed != crate::sandbox::wanted(Helper::Ears) {
                self.stop();
            }
        }
        if wanted && self.ears.is_none() {
            let now = Instant::now();
            self.starts.retain(|t| now.duration_since(*t) < STARTS_IN);
            if self.starts.len() < STARTS {
                self.starts.push(now);
                match listener() {
                    Ok(ears) => {
                        self.which += 1;
                        self.ears = Some(ears);
                    }
                    Err(e) => crate::log(format!("ears: couldn't be started: {e}")),
                }
            }
        }
    }

    /// The board that's written on, and which it is; nothing, and 0, while nobody listens.
    pub fn board(&self) -> (u64, Option<&Arc<Board>>) {
        self.ears.as_ref().map_or((0, None), |e| (self.which, Some(&e.board)))
    }

    /// Nobody's to listen.
    pub fn stop(&mut self) {
        self.ears = None;
    }
}

/// Starts the listener, in its sandbox if the settings say so, with a new board to write on.
fn listener() -> Result<Ears, String> {
    let Some(exe) = crate::parts::path(EARS).filter(|p| p.is_file()) else {
        crate::parts::found_missing(EARS);
        return Err(format!("{EARS} isn't there"));
    };
    let board = Board::make()?;
    let sandboxed = crate::sandbox::wanted(Helper::Ears);
    let command = pms_spawn::Command::new(exe)
        .stdin(pms_spawn::Stdio::Piped)
        .stdout(pms_spawn::Stdio::Piped)
        .mitigations(pms_spawn::mitigate::USUAL)
        .power(crate::efficiency::flags(crate::efficiency::Part::Helpers))
        .ends_with_parent(!cfg!(pms_pgo));
    let command = if sandboxed {
        let made = crate::sandbox::container(Helper::Ears, &[], false);
        crate::sandbox::said(Helper::Ears, made.as_ref().err().map_or("", String::as_str));
        command.container(made?)
    } else {
        command
    };
    let mut child = command.spawn()?;
    let (Some(mut to), Some(from)) = (child.stdin.take(), child.stdout.take()) else { return Err("no pipes".into()) };
    let theirs = pms_spawn::hand_to(child.handle(), board.handle())?;
    writeln!(to, "board {theirs}").map_err(|e| e.to_string())?;
    // What it says is logged only the first time it's different: it's started and ended as the TVs come to the channel and go.
    std::thread::Builder::new()
        .name("ears said".into())
        .spawn(move || {
            static DEAF: AtomicBool = AtomicBool::new(false);
            let mut from = BufReader::new(from);
            while let Some(line) = crate::pipes::next_line(&mut from) {
                match line.as_deref().unwrap_or_default().split_once(' ') {
                    Some(("deaf", why)) if !DEAF.swap(true, Ordering::Relaxed) => crate::log(format!("ears: they can't hear what the PC plays ({why}); channel 1's videos go by the clock")),
                    Some(("hearing", _)) if DEAF.swap(false, Ordering::Relaxed) => crate::log("ears: they hear again"),
                    _ => {}
                }
            }
        })
        .map_err(|e| e.to_string())?;
    Ok(Ears { child, _to: to, board: Arc::new(board), sandboxed })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn when_a_song_began_holds_still_while_it_plays_and_moves_when_its_sought() {
        let song = |playing, began| Song { title: "Song".into(), playing, began, ..Song::default() };
        // Just seen, 30 s in, at noon.
        assert_eq!(began(true, Some(30_000), None, 1_000_000, 1_000_000), 970_000);
        // A second later its player rounds down: still the same start.
        assert_eq!(began(true, Some(30_600), Some(&song(true, 970_000)), 1_000_000, 1_001_000), 970_000);
        // Sought to its beginning.
        assert_eq!(began(true, Some(0), Some(&song(true, 970_000)), 1_000_000, 1_002_000), 1_002_000);
        // Paused at 40 s, and there it stays; then going on from there.
        assert_eq!(began(false, Some(40_000), Some(&song(true, 970_000)), 1_000_000, 1_010_000), 40_000);
        assert_eq!(began(false, Some(40_000), Some(&song(false, 40_000)), 1_000_000, 1_090_000), 40_000);
        assert_eq!(began(true, Some(40_000), Some(&song(false, 40_000)), 1_000_000, 1_100_000), 1_060_000);
    }

    #[test]
    fn a_player_that_doesnt_say_how_far_in_it_is_is_counted_for() {
        let song = |playing, began| Song { title: "Song".into(), playing, began, ..Song::default() };
        assert_eq!(began(true, None, None, 5_000, 5_000), 5_000, "it began when it was first seen");
        assert_eq!(began(true, None, Some(&song(true, 5_000)), 5_000, 65_000), 5_000);
        assert_eq!(began(false, None, Some(&song(true, 5_000)), 5_000, 65_000), 60_000, "paused a minute in");
        assert_eq!(began(false, None, Some(&song(false, 60_000)), 5_000, 95_000), 60_000);
        assert_eq!(began(true, None, Some(&song(false, 60_000)), 5_000, 100_000), 40_000, "and on from there");
    }

    #[test]
    fn names_are_a_line_and_no_longer_than_anybody_reads() {
        assert_eq!(tidy("  Two\r\nlines\tof it "), "Two lines of it");
        assert_eq!(tidy(&"la".repeat(400)).chars().count(), LONGEST);
        assert_eq!(tidy("\u{7}"), "");
    }
}
