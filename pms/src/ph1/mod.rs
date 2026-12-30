//! Channel 1: pH1, "MUSIC FIRST", the music video channel, which plays what the PC plays. Television never had a channel 1 to speak of
//! (it was taken off the air in 1948), and pH 1 is about as acid as anything gets, which on this TV is all anybody needs to hear.
//!
//! What's on is the song the PC's playing, as whatever plays it tells Windows (the daemon asks: playing.rs), with videos of our own to it
//! (video.rs, and a file for each place there is to film: place.rs). Fourteen made-up design houses (house.rs, houses/) have a song each, and
//! its idents, its credits, the facts that come up in it and the mark in the corner are in that house's style. Now and then there's a show in
//! an ident's place (show.rs, shows/). Which of all that is on when is programme.rs's to say, and room.rs puts a picture of it together. With
//! nothing playing, the channel does what music channels do then, which is anything but play music (boards/).
//!
//! It all moves by what pms-ears.exe hears: figures on a board, never the sound (pms-ears' lib.rs). With its listening switched off, or the
//! helper not there, it goes by the clock. The sets and the pop-out each draw their own, from the same song, the same board, the same clocks and
//! the same running order: so they're the same video, each at its own size, with nothing passed between them but the song (`Moment`).

mod backline;
mod boards;
mod card;
mod coat;
mod cue;
mod disco;
mod dish;
mod downstairs;
mod facts;
mod freeway;
mod fridge;
mod green;
mod house;
mod houses;
mod last_act;
mod live;
mod look;
mod merch;
mod mine;
mod moves;
mod place;
mod podcast;
mod programme;
mod room;
mod show;
mod shows;
mod slates;
mod soundhole;
mod sunnybottom;
pub(crate) mod tall;
mod ubend;
mod video;
mod wheel;
mod words;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use pms_ears::{Board, Figures};
use pms_screen::Deck;

use crate::feed::pace::Keeping;
use crate::feed::{Rect, SCREEN_H, SCREEN_W};
use crate::tv::Canvas;
use programme::Desk;
use room::Room;
use video::Video;

pub(crate) const CHANNEL: u32 = 1;

/// What's playing, as its player tells it.
#[derive(Clone, Default, PartialEq, Debug)]
pub(crate) struct Song {
    pub title: String,
    pub artist: String,
    pub album: String,
    /// What plays it, by its name.
    pub player: String,
    pub playing: bool,
    /// When it began, on the wall clock (ms), as far in as it is; or paused, how far in it is, for `playing` to say which.
    pub began: i64,
    /// How long it is, in ms: 0 where its player doesn't say.
    pub long: i64,
}

impl Song {
    /// How far in it is at `now` (ms).
    fn gone(&self, now: i64) -> i64 {
        if self.playing { (now - self.began).max(0) } else { self.began.max(0) }
    }

    /// A number of its own, the same each time it's on.
    fn number(&self) -> u64 {
        // FNV-1a.
        [&self.title, &self.artist].iter().flat_map(|s| s.bytes().chain([0])).fold(0xcbf2_9ce4_8422_2325, |n, b| (n ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
    }

    fn is(&self, other: &Song) -> bool {
        self.title == other.title && self.artist == other.artist
    }
}

/// A date on the tour: who played, and when that was, in minutes past midnight here.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Date {
    pub artist: Arc<str>,
    pub at: u32,
}

/// What's on, and what's next: for every set and the pop-out.
static DESK: LazyLock<Mutex<Desk>> = LazyLock::new(Mutex::default);
/// The board the listener writes on, if anybody listens.
static HEARD: Mutex<Option<Arc<Board>>> = Mutex::new(None);

fn desk() -> MutexGuard<'static, Desk> {
    DESK.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What's playing now, if anything is.
pub(crate) fn plays(song: Option<Song>) {
    desk().goes(song, pms_screen::now_ms() as i64, pms_ears::now());
}

/// How many dates have been played since PimpMyShell started.
pub(crate) fn dates() -> u32 {
    desk().dates
}

/// The last of them.
pub(crate) fn tour() -> Vec<Date> {
    desk().tour.iter().cloned().collect()
}

/// The board the listener writes on, or that nobody listens.
pub(crate) fn hears(board: Option<Arc<Board>>) {
    *HEARD.lock().unwrap_or_else(PoisonError::into_inner) = board;
}

/// Whether there's a song to show a video to.
pub(crate) fn is_on() -> bool {
    song().is_some_and(|s| s.playing)
}

fn song() -> Option<Arc<Song>> {
    desk().song.clone()
}

fn heard() -> Option<Option<Figures>> {
    let board = HEARD.lock().unwrap_or_else(PoisonError::into_inner).clone()?;
    Some(board.read())
}

/// When a set last drew a video, on the wall clock (ms).
static WATCHED_AT: AtomicU64 = AtomicU64::new(0);
/// How long after a set's last picture of one nobody's watching any more.
const WATCHED: u64 = 2000;

/// Whether a set's showing a video now: it's only then that anything needs to listen.
pub(crate) fn watched() -> bool {
    pms_screen::now_ms().saturating_sub(WATCHED_AT.load(Ordering::Relaxed)) < WATCHED
}

/// One of the channel's keys on a remote, for the player whose song it is: the daemon's to press (playing.rs).
pub(crate) fn press(key: Deck) {
    if crate::studio::inside() {
        crate::studio::deck(key);
    } else {
        crate::playing::press(key);
    }
}

/// What a set on the channel shows, for the pop-out to show the same: the song, or which board there is instead. The rest is the listener's, the
/// clocks' and the desk's to say.
#[derive(Clone, PartialEq, Debug, Default)]
pub(crate) struct Moment {
    song: Option<Arc<Song>>,
    board: Option<boards::Turn>,
}

/// For how long a paused song's picture goes on moving, by what its house does to it: a set's, and the pop-out's, in seconds.
const SETTLES: f64 = 1.5;
const RESTS: f64 = 120.0;

/// Since when a song's been paused, on the shared clock.
#[derive(Default)]
struct Paused(Option<(u64, f64)>);

impl Paused {
    /// For how long `song` has been, at `at`: none while it plays.
    fn long(&mut self, song: &Song, at: f64) -> Option<f64> {
        let whose = song.number();
        self.0 = (!song.playing).then(|| self.0.filter(|(was, _)| *was == whose).unwrap_or((whose, at)));
        self.0.map(|(_, since)| (at - since).max(0.0))
    }
}

/// The channel on a set.
#[derive(Default)]
pub(crate) struct Ph1 {
    /// What it's drawn in, and how big the set is that's for.
    room: Option<(Room, usize, usize)>,
    paused: Paused,
    /// What was last drawn, where it holds still: which board, or a song that's paused; the size it was drawn at; and whether the channel's
    /// number was over it.
    still: Option<(u64, usize, usize, bool)>,
    /// Whether each line of its words is in dark letters.
    dark: [bool; 2],
}

impl Ph1 {
    pub fn restart(&mut self) {
        (self.room, self.still) = (None, None);
    }

    pub fn moment(&self, now: i64) -> Moment {
        let mut desk = desk();
        let since = desk.stopped_at(now);
        Moment { song: desk.song.clone(), board: desk.song.is_none().then(|| boards::Turn::at(now, since).0) }
    }

    /// What the card beside the remote says (card.rs).
    pub fn card_words(&self) -> String {
        let song = song();
        card::lines(song.as_deref(), self.room.as_ref().and_then(|(room, ..)| room.on.as_ref()))
    }

    /// How long until its moment's another, in ms, as far as it's the clock's to say.
    pub fn feed_due(&self, now: i64) -> i64 {
        let mut desk = desk();
        if desk.song.is_some() { 1000 } else { boards::UP_MS - boards::Turn::at(now, desk.stopped_at(now)).1 }
    }

    /// How long until it next changes, in ms: 0 while there's a video on.
    pub fn due(&self, now: i64) -> i64 {
        let mut desk = desk();
        let since = desk.stopped_at(now);
        match &desk.song {
            Some(s) if s.playing || self.still.is_none() => 0,
            Some(_) => 1000,
            // It draws itself up, and then it's the next one's turn that's waited for.
            None => match boards::Turn::at(now, since).1 {
                up if up < boards::SET_UP_MS => 0,
                up => boards::UP_MS - up,
            },
        }
    }

    /// The channel at `now` (ms on the wall clock), with its number about to go over it or not. Whether anything changed.
    pub fn frame(&mut self, now: i64, c: &mut Canvas, number: bool) -> bool {
        let (song, since) = {
            let mut desk = desk();
            (desk.song.clone(), desk.stopped_at(now))
        };
        let at = pms_ears::now();
        let (turn, up) = boards::Turn::at(now, since);
        let still = match &song {
            Some(s) => self.paused.long(s, at).filter(|long| *long >= SETTLES).map(|_| s.number() | 1 << 63),
            None => (up >= boards::SET_UP_MS).then_some(turn.number()),
        }
        .map(|n| (n, c.w, c.h, number));
        if still.is_some() && self.still == still {
            return false;
        }
        self.still = still;
        let room = match &mut self.room {
            Some((r, w, h)) if (*w, *h) == (c.w, c.h) => r,
            room => &mut room.insert((Room::for_a_set(c.w, c.h), c.w, c.h)).0,
        };
        let Some(song) = song else {
            room.rests();
            room.board(turn, up as f32 / 1000.0);
            c.px.copy_from_slice(room.seen(c.h));
            words::board_on_a_set(c, turn);
            return true;
        };
        let Some(shown) = room.play(&DESK, &song, song.gone(now), at, if song.playing { heard() } else { None }) else {
            // Another's on, as of just now: the next picture's of that.
            self.still = None;
            return false;
        };
        c.px.copy_from_slice(room.seen(c.h));
        if song.playing {
            WATCHED_AT.store(pms_screen::now_ms(), Ordering::Relaxed);
        }
        // Between videos the picture says who it is by itself.
        if shown.plain || !song.playing {
            words::on_a_set(c, &song, shown.credits, &mut self.dark);
        }
        true
    }
}

/// The channel in the pop-out, on the feeds' thread.
pub(crate) struct Feeder {
    room: Room,
    paused: Paused,
    /// Whether it's a song that's paused; and whether for so long that its picture holds still.
    pause: bool,
    still: Option<u64>,
    keeping: Keeping,
}

impl Default for Feeder {
    fn default() -> Self {
        Feeder::new()
    }
}

impl Feeder {
    pub fn new() -> Feeder {
        Feeder { room: Room::pop_out(Video::on_gpu()), paused: Paused::default(), pause: false, still: None, keeping: Keeping::default() }
    }

    pub fn pixels(&self) -> &[u8] {
        self.room.stage.pixels()
    }

    /// Whether it moves between what the set says.
    pub fn moving(&self) -> bool {
        self.still.is_none()
    }

    /// Whether it's to be drawn again on the clock's tick `k`, moving: every one, or every other where they take too long, or the song's paused.
    pub fn moves_on(&self, k: u64) -> bool {
        self.moving() && self.keeping.on(k) && (!self.pause || k.is_multiple_of(2))
    }

    /// The screen for `m`, now, if it's changed: all of it does.
    pub fn draw(&mut self, m: &Moment) -> Option<Rect> {
        let now = pms_screen::now_ms() as i64;
        let began = Instant::now();
        let drawn = self.draw_at(&DESK, m, now, pms_ears::now(), heard());
        if self.moving() {
            self.keeping.drew(began.elapsed().as_secs_f32() * 1000.0);
        }
        drawn
    }

    fn draw_at(&mut self, desk: &Mutex<Desk>, m: &Moment, now: i64, at: f64, heard: Option<Option<Figures>>) -> Option<Rect> {
        let paused = m.song.as_ref().and_then(|s| self.paused.long(s, at));
        self.pause = paused.is_some();
        let still = m.song.as_ref().filter(|_| paused.is_some_and(|long| long >= RESTS)).map(|s| s.number());
        if still.is_some() && self.still == still {
            return None;
        }
        self.still = still;
        match &m.song {
            None => {
                self.room.rests();
                let since = desk.lock().unwrap_or_else(PoisonError::into_inner).stopped_at(now);
                let (turn, up) = boards::Turn::at(now, since);
                self.room.board(turn, up as f32 / 1000.0);
            }
            Some(song) => {
                if self.room.play(desk, song, song.gone(now), at, if song.playing { heard } else { None }).is_none() {
                    // Another's on, and the set hasn't said so yet: the last picture stays until it does.
                    self.still = None;
                    return None;
                }
            }
        }
        Some(Rect::new(0, 0, SCREEN_W, SCREEN_H))
    }
}

/// What the Media Pimper's title bar says is on.
pub(crate) fn about(m: &Moment) -> String {
    match &m.song {
        Some(s) if !s.title.is_empty() && !s.artist.is_empty() => format!("{} - {}", s.artist, s.title),
        Some(s) if !s.title.is_empty() => s.title.clone(),
        _ => crate::lang::ph1::CLIP.t().to_string(),
    }
}

#[cfg(test)]
mod tests;
