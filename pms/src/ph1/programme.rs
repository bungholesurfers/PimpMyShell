//! pH1's running order: what's on when. A song has one design house from its first picture to its last (house.rs), a video every 24 seconds,
//! one of the house's idents or a show (show.rs) wherever one video gives way to the next, and its credits at both ends.
//!
//! All of it's worked out here, once, as the song goes on, and kept while it's on (`Desk`): the sets and the pop-out each ask (`Desk::brief`),
//! so they show the same. So is what's heard of it (`Ears`): the beat, how much goes on, when it stops dead. What varies goes by the song's own
//! number and how many times it's been on, never by chance alone, so a song that's on again has the next of everything.
//!
//! A play's clock begins where the song was when it was first seen, which isn't always at its start; and its first video 1.6 s after that, once
//! its first ident has come over whatever was on before.

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::Arc;

use pms_ears::{BANDS, Figures};

use super::cue::{Cue, Scene};
use super::house::{BEFORE, IDENTS};
use super::{Date, Song, houses, shows::Kind};
use crate::feed::motion::ease::chance;

/// How long each video's on, in ms.
pub(super) const TURN: i64 = 24_000;
/// How far into a play its first video comes: its first ident begins with it.
const FIRST: i64 = (BEFORE * 1000.0) as i64;
/// How long before the end the closing credits come up, and for how long they, and the opening ones, are; and how much sooner that is where the
/// headlines come after them.
const CLOSING: i64 = 10_500;
pub(super) const CREDITS_FOR: i64 = 8_000;
const SOONER: i64 = 5_500;
/// The last video comes at least this long before the closing credits do.
const LAST: i64 = 2_600;
/// Songs at least this long have closing credits.
const LONG: i64 = 60_000;
/// How far a song has to go from where it'd be, in ms, to have been put somewhere else; and for how long one's been seen, in seconds, once it can
/// have come round again.
const OFF: i64 = 1_500;
const SEEN: f64 = 10.0;
/// How many songs go by before a house comes again, and how many videos before one does, if it can be helped.
const HOUSES_KEPT: usize = 6;
const SCENES_KEPT: usize = Scene::PLACES.len();
/// How many dates are kept, for the back of a shirt.
const TOUR: usize = 8;

/// A number made of two, that looks like neither.
fn stir(a: u32, b: u32) -> u32 {
    let mut n = a.wrapping_mul(0x9e37_79b1) ^ b.wrapping_mul(0x85eb_ca6b) ^ 0x1656_67b1;
    n = (n ^ (n >> 15)).wrapping_mul(0x2c1b_3c6d);
    n = (n ^ (n >> 12)).wrapping_mul(0x297a_2d39);
    n ^ (n >> 15)
}

/// Something that's on between two videos, or over one: the ident's place at a cut (which), the exact middle of the song, or its end.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(super) enum Slot {
    Cut(i64),
    Half,
    End,
}

/// One of the videos of a play: which it is, and what varies in it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Turn {
    pub scene: Scene,
    pub seed: u32,
    /// Whether it's the one that may say IT'S OVER.
    pub over: bool,
}

/// One going of one song, from when it was first seen on until another's is.
struct Play {
    song: u64,
    seed: u32,
    /// Whether it's been counted, as one of the times its song's been on.
    counted: bool,
    /// When it was first seen, by the shared clock; and how many times it's been put back to its start since.
    begun: f64,
    start: u32,
    /// How far into the song it was first seen, in ms, and how far into the play its first video comes.
    from: i64,
    first: i64,
    /// Whose it is; and the cut another takes it over at, and who that is.
    house: usize,
    steal: Option<(i64, usize)>,
    /// Where its own place was known already.
    known: bool,
    turns: BTreeMap<i64, Turn>,
    shows: BTreeMap<Slot, Option<Kind>>,
    /// Whether its headlines are on at its end; and whether a place of its may say IT'S OVER, until one has.
    headlines: bool,
    over: bool,
    /// How long it was quiet before it, in seconds.
    silence: Option<f32>,
    /// How far in it was first heard, in seconds, and whether it's been heard without a gap since; its kicks, in seconds into it; its snares.
    heard: Option<f32>,
    whole: bool,
    kicks: Vec<f32>,
    snaps: u32,
    /// How far into the song it was at the last picture, and when that was.
    last: Option<(i64, f64)>,
}

/// The first cut past the middle of a song `long` ms long, of a play first seen `from` ms into it.
fn past_its_middle(long: i64, from: i64) -> i64 {
    (long / 2 - from - FIRST).max(0) / TURN + 1
}

impl Play {
    /// It's back at the start of its song, or near it, `from` ms in: its videos begin again, and what's heard counts from here. It's the same
    /// play for all that, with the house it had, and its song's been on no more often.
    fn anew(&mut self, long: i64, from: i64) {
        self.start += 1;
        self.from = self.from.min(from);
        if let Some((cut, _)) = &mut self.steal {
            *cut = past_its_middle(long, self.from);
        }
        self.shows.clear();
        (self.heard, self.whole, self.snaps, self.last) = (None, true, 0, None);
        self.kicks.clear();
    }
}

/// What's known of what's heard, that takes longer than a picture to know.
#[derive(Default)]
struct Ears {
    /// When there was last something, by the shared clock.
    last: Option<f64>,
    /// Since when there's been nothing.
    quiet: Option<f64>,
    kicks: u32,
    snaps: u32,
    snap_at: f64,
    /// The last kicks, and the last snares: when each was.
    fell: VecDeque<f64>,
    cracked: VecDeque<f64>,
    heat: f32,
    bands: [f32; BANDS],
    /// The last beat there was to speak of: how long it is, in seconds.
    beat: Option<f32>,
    /// How full the station's tank is, if it's been heard, as of when it was last looked up.
    tank: Option<(f64, Option<f32>)>,
}

/// How many kicks are kept.
const FELL: usize = 48;

impl Ears {
    /// What's on the board at `at`, taken in.
    fn hear(&mut self, f: &Figures, at: f64) {
        let dt = self.last.replace(at).map_or(0.0, |last| (at - last).clamp(0.0, 0.5)) as f32;
        if f.loud > 0.03 {
            self.quiet = None;
        } else if self.quiet.is_none() {
            self.quiet = Some(at);
        }
        if std::mem::replace(&mut self.kicks, f.kicks) != f.kicks && self.fell.back().is_none_or(|k| f.kick_at > *k) {
            self.fell.push_back(f.kick_at);
            self.fell.drain(..self.fell.len().saturating_sub(FELL));
        }
        if std::mem::replace(&mut self.snaps, f.snaps) != f.snaps {
            self.snap_at = at;
            self.cracked.push_back(at);
            self.cracked.drain(..self.cracked.len().saturating_sub(FELL));
        }
        self.heat += (f.loud - self.heat) * (1.0 - (-dt / 4.0).exp());
        let slowly = 1.0 - (-dt / 12.0).exp();
        self.bands.iter_mut().zip(f.bands).for_each(|(b, now)| *b += (now - *b) * slowly);
        if let Some(b) = f.beat.filter(|b| b.sure >= pms_ears::SURE && (0.25..=1.5).contains(&b.period)) {
            self.beat = Some(b.period as f32);
        }
    }

    /// Nothing's heard at `at`.
    fn nothing(&mut self, at: f64) {
        self.quiet = self.quiet.or(Some(at));
    }

    /// How long ago it stopped dead, in seconds, if it did: six of the last eight beats there were had a kick, and there's been none for two.
    fn stopped(&self, at: f64) -> Option<f32> {
        let (last, beat) = (*self.fell.back()?, f64::from(self.beat?));
        if at - last < beat * 2.0 {
            return None;
        }
        let had = self.fell.iter().map(|k| ((last - k) / beat).round() as i64).filter(|n| (0..8).contains(n)).fold(0u8, |all, n| all | 1 << n);
        (had.count_ones() >= 6).then_some((at - last) as f32)
    }

    /// How many of `all` there were a beat, over the last sixteen beats before `at`.
    fn a_beat(&self, all: &VecDeque<f64>, at: f64) -> f32 {
        let beat = f64::from(self.beat.unwrap_or(0.5));
        all.iter().filter(|k| at - **k < beat * 16.0).count() as f32 / 16.0
    }

    /// The place that goes with what's been heard lately, `hour` of the day; none, where nobody listens.
    fn place(&self, at: f64, hour: u32) -> Option<Scene> {
        self.last.filter(|last| at - last < 5.0)?;
        let Some(beat) = self.beat else { return Some(Scene::Wheel) };
        let (tempo, kicks, snares) = (60.0 / beat, self.a_beat(&self.fell, at), self.a_beat(&self.cracked, at));
        Some(match () {
            () if kicks > 0.75 && tempo >= 126.0 && snares < 0.3 => Scene::Ubend,
            // As fast and as steady, with somebody on the snare.
            () if kicks > 0.75 && tempo >= 126.0 && self.heat > 0.55 => Scene::Freeway,
            () if kicks > 0.75 && tempo >= 104.0 => if self.heat > 0.55 { Scene::Rave } else { Scene::Downstairs },
            () if self.heat > 0.6 && (112.0..=140.0).contains(&tempo) && snares >= 0.3 => Scene::Mud,
            // Nobody's drumming to speak of, and it's loud; or it's quiet, and nobody is at all.
            () if self.heat > 0.45 && kicks < 0.3 && snares < 0.3 => Scene::Opera,
            () if kicks < 0.15 && snares < 0.15 => Scene::Green,
            () if self.heat > 0.6 && (tempo > 140.0 || snares > 0.7) => if tempo > 150.0 { Scene::Backline } else { Scene::Dish },
            // Slow, with a snare to point at.
            () if (60.0..96.0).contains(&tempo) && (0.35..0.7).contains(&snares) => Scene::Podcast,
            () if (96.0..=120.0).contains(&tempo) && (0.35..0.7).contains(&snares) => Scene::Country,
            () if tempo < 90.0 || hour < 5 => Scene::Fridge,
            () => Scene::Mine,
        })
    }
}

/// What a picture's drawn by.
#[derive(Clone)]
pub(super) struct Brief {
    pub cue: Cue,
    /// How long a beat is, in seconds; how much has been going on lately, 0 to 1; and how long ago the song stopped dead, if it did.
    pub beat: f32,
    pub heat: f32,
    pub stopped: Option<f32>,
    /// Which play it is: another number for each. And how many times it's been put back to its start.
    pub play: u32,
    pub start: u32,
    /// How far into the song it is, in ms.
    pub into: i64,
    /// Which cut's the nearest that's come, or is about to: its number, and how many seconds ago it was (under 0: it's to come).
    pub cut: i64,
    pub t: f32,
    /// How long until the next cut, in seconds, if there's to be another.
    pub left: Option<f32>,
    /// The video that's on, and how far into it, in seconds; none before the first. And the one that's next, once its cut's about to come.
    pub video: Option<(i64, Turn, f32)>,
    pub next: Option<(i64, Turn)>,
    /// Whose the video is, and whose the ident; which of theirs that is, and this play's number to them, from that ident on and until then.
    pub house: usize,
    pub theirs: usize,
    pub ident: usize,
    pub seeds: (u32, u32),
    /// How long since the middle of the song, and since its end, in seconds, where there may be a show then.
    pub half: Option<f32>,
    pub end: Option<f32>,
    /// The closing credits, if they're up: for how long they've been, in ms.
    pub closing: Option<i64>,
    pub facts: Known,
}

/// What's known of the song, for the facts, the shows and the credits.
#[derive(Clone, Default, Debug)]
pub(super) struct Known {
    /// How many times it's been on since PimpMyShell started, and how many songs have been played to their end since.
    pub plays: u32,
    pub ended: u32,
    /// Whose it was first, and whose it is now, if somebody's taken it over.
    pub taken: Option<(usize, usize)>,
    /// Whether it's been heard from its start, and without a gap: only then are its kicks and snares all of them.
    pub whole: bool,
    /// Whether it's gone on from its start without being stopped, or put somewhere else.
    pub unbroken: bool,
    pub kicks: usize,
    pub snaps: u32,
    pub first_kick: Option<f32>,
    /// How long since the last kick there was, in seconds; and its beats a minute.
    pub since_kick: Option<f32>,
    pub tempo: Option<f32>,
    /// How loud each band's been lately, and whether anything's to be heard now.
    pub bands: [f32; BANDS],
    pub sounds: bool,
    pub silence: Option<f32>,
}

/// Who decides.
#[derive(Default)]
pub(super) struct Desk {
    pub song: Option<Arc<Song>>,
    play: Option<Play>,
    ears: Ears,
    /// How many times each song's been on since PimpMyShell started, by its number, and the place that's its own: never kept past that, or said
    /// to anybody else.
    times: HashMap<u64, u32>,
    homes: HashMap<u64, Scene>,
    /// How many have been played to their end.
    ended: u32,
    /// Who's had a song lately, which videos have been on, and which shows: the last of each last.
    houses: VecDeque<usize>,
    scenes: VecDeque<Scene>,
    shows: VecDeque<Kind>,
    /// Whether the song before said IT'S OVER.
    over: bool,
    /// When the last song stopped, with nothing after it, on the wall clock (ms): `stopped_at` says it.
    pub since: i64,
    /// Who's played, and at what time of day, the last of them last: what's on the back of a tour shirt; and how many there've been.
    pub tour: VecDeque<Date>,
    pub dates: u32,
}

/// The places IT'S OVER can be said in.
const SAY_IT: [Scene; 9] = [Scene::Mine, Scene::Dish, Scene::Wheel, Scene::Backline, Scene::Fridge, Scene::Mud, Scene::Opera, Scene::Podcast, Scene::Green];
/// The big nights, of which there's never one after another.
const NIGHTS: [Scene; 6] = [Scene::Backline, Scene::Ubend, Scene::Dish, Scene::Mud, Scene::Opera, Scene::Freeway];
/// The places a song that's never been heard can open in.
const NEUTRAL: [Scene; 3] = [Scene::Rave, Scene::Downstairs, Scene::Wheel];

impl Desk {
    /// Has the song that's on know its place already.
    #[cfg(test)]
    pub fn at_home(&mut self, scene: Scene) {
        if let Some(p) = &mut self.play {
            self.homes.insert(p.song, scene);
            p.known = true;
        }
    }

    /// What's playing at `now` (ms on the wall clock; `at`, on the clock the listener shares), if anything is.
    pub fn goes(&mut self, song: Option<Song>, now: i64, at: f64) {
        let was = self.song.take();
        let Some(s) = song else {
            if was.is_some_and(|w| w.playing) {
                self.since = now;
            }
            return;
        };
        let other = was.as_ref().is_none_or(|w| !w.is(&s));
        let back = !other && was.as_ref().is_some_and(|w| w.playing && w.gone(now) - s.gone(now) > OFF) && s.gone(now) < 5_000;
        // From near its end, or well into it, back to its start: that's the same one again. But not where it's only just been seen: a player that
        // says what's on before it says how far in that is has a new song as far in as the last one was, for a moment.
        let again = back && was.as_ref().is_some_and(|w| w.gone(now) > 30_000) && self.play.as_ref().is_some_and(|p| at - p.begun >= SEEN);
        if (other || again) && let Some(w) = &was && w.playing && w.long > LONG && w.long - w.gone(now) < 12_000 && self.play.as_ref().is_some_and(|p| p.song == w.number() && p.from < 12_000) {
            self.ended += 1;
        }
        if s.playing {
            if other || again || self.play.as_ref().is_none_or(|p| p.song != s.number()) {
                self.begin(&s, now, at);
            } else if back && let Some(p) = &mut self.play {
                p.anew(s.long, s.gone(now));
            }
            if let Some(p) = self.play.as_mut().filter(|p| !p.counted) {
                p.counted = true;
                *self.times.entry(p.song).or_default() += 1;
                self.on_tour(&s.artist);
            }
        }
        self.song = Some(Arc::new(s));
    }

    /// Whether `song`'s what's playing, about as far in as that is. Whoever draws by what a set last said (the pop-out) can be a picture behind,
    /// with the song before, or this one before it was put somewhere else: that's not to begin a play, or to count in one.
    pub fn has(&self, song: &Song) -> bool {
        self.song.as_ref().is_some_and(|s| s.is(song) && (s.playing != song.playing || (s.began - song.began).abs() <= OFF))
    }

    /// When the last song stopped, for a board at `now` to go by: just now, if the clock's been put back to before that, or a board would
    /// hold still until it had come round to it again.
    pub fn stopped_at(&mut self, now: i64) -> i64 {
        if self.since > now + 1_000 {
            self.since = now;
        }
        self.since
    }

    /// The same act going on with its next song is the same night.
    fn on_tour(&mut self, artist: &str) {
        if self.tour.back().is_some_and(|d| *d.artist == *artist) {
            return;
        }
        let now = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
        self.tour.push_back(Date { artist: artist.into(), at: u32::from(now.wHour) * 60 + u32::from(now.wMinute) });
        self.dates += 1;
        if self.tour.len() > TOUR {
            self.tour.pop_front();
        }
    }

    /// `song` begins, or is first seen: who has it, and what of the rest can be known already.
    fn begin(&mut self, song: &Song, now: i64, at: f64) {
        let n = song.number();
        let plays = self.times.get(&n).copied().unwrap_or(0) + 1;
        let seed = stir((n ^ (n >> 32)) as u32, plays);
        let from = song.gone(now);
        let one_of = |what: u32, all: &[usize]| all[(chance(seed, what) * all.len() as f32) as usize % all.len()];
        let free: Vec<usize> = (0..houses::ALL).filter(|h| !self.houses.contains(h)).collect();
        let house = one_of(1, &free);
        // One long song in three is taken over by another house, at the first cut past its middle.
        let steal = (song.long >= 210_000 && chance(seed, 2) < 1.0 / 3.0 && from < song.long / 3).then(|| {
            let others: Vec<usize> = free.iter().copied().filter(|h| *h != house).collect();
            (past_its_middle(song.long, from), one_of(3, &others))
        });
        for h in [Some(house), steal.map(|s| s.1)].into_iter().flatten() {
            self.houses.push_back(h);
        }
        self.houses.drain(..self.houses.len().saturating_sub(HOUSES_KEPT));
        // Somebody says it, once a song at the most, and never two songs running.
        let said = std::mem::take(&mut self.over);
        let headlines = !said && song.long >= 90_000 && song.long < 3_600_000 && chance(seed, 4) < 0.2;
        let over = !said && !headlines && chance(seed, 5) < 0.4;
        self.over = headlines;
        let silence = self.ears.quiet.map(|q| (at - q) as f32).filter(|s| *s > 0.0);
        // Between two songs there's a curtain, now and then, if it was quiet between them: the song begins behind it.
        let between = from < 1_500 && silence.is_some_and(|s| (0.5..=3.0).contains(&s)) && chance(seed, 6) < 0.5;
        // The last song's kicks aren't this one's.
        (self.ears.fell, self.ears.cracked) = Default::default();
        self.play = Some(Play {
            song: n,
            seed,
            counted: false,
            begun: at,
            start: 0,
            from,
            first: if between { 0 } else { FIRST },
            house,
            steal,
            known: self.homes.contains_key(&n),
            turns: BTreeMap::new(),
            shows: BTreeMap::new(),
            headlines,
            over,
            silence,
            heard: None,
            whole: true,
            kicks: Vec::new(),
            snaps: 0,
            last: None,
        });
    }

    /// What a picture goes by, `into` ms into `song` at `at` (the shared clock's seconds): `heard` is what's on the board, none if nobody listens.
    pub fn brief(&mut self, song: &Song, into: i64, at: f64, heard: Option<Option<Figures>>) -> Brief {
        if self.play.as_ref().is_none_or(|p| p.song != song.number()) {
            // It's paused, and was before anybody looked.
            let now = if song.playing { song.began + into } else { 0 };
            self.begin(song, now, at);
        }
        self.listen(song, into, at, heard);
        let p = self.play.as_mut().expect("it's begun");
        if into < p.from {
            // It's been put back to before it was first seen.
            p.from = into;
        }
        let up = into - p.from;
        // The closing credits, and the last cut there is before them.
        let sooner = if p.headlines { SOONER } else { 0 };
        let closing = (song.long > LONG).then_some(song.long - CLOSING - sooner);
        let last = closing.map_or(i64::MAX, |c| ((c - LAST - p.from - p.first).div_euclid(TURN)).max(0));
        let cut = ((up - p.first + FIRST).div_euclid(TURN)).clamp(0, last);
        let t = (up - p.first - cut * TURN) as f32 / 1000.0;
        let steal = p.steal.filter(|(n, _)| *n >= 1 && *n <= last);
        let whose = |n: i64| steal.filter(|(from, _)| n >= *from).map_or((p.house, n), |(from, to)| (to, n - from));
        let showing = if t < 0.0 { cut - 1 } else { cut };
        let (theirs, nth) = whose(cut);
        let first = stir(p.seed, 7 + theirs as u32) as usize;
        // Every four of its idents, a house has another number to go by.
        let seed = |n: i64| {
            let (who, nth) = whose(n.max(0));
            stir(p.seed, 100 + who as u32 * 64 + (nth / IDENTS as i64) as u32)
        };
        let seeds = (seed(cut), seed(cut - 1));
        let (play, start, house, ident) = (p.seed, p.start, whose(showing.max(0)).0, (first + nth as usize) % IDENTS);
        // A player can stop saying how long it is: then there's no telling its end.
        let end = (p.headlines && song.long > 0).then(|| (into - song.long) as f32 / 1000.0);
        let half = p.half(song, closing).map(|middle| (into - middle) as f32 / 1000.0);
        let facts = Known {
            plays: self.times.get(&p.song).copied().unwrap_or(1).max(1),
            ended: self.ended,
            taken: steal.filter(|(from, _)| cut >= *from).map(|(_, to)| (p.house, to)),
            whole: p.whole && p.heard.is_some_and(|h| h < 3.0),
            unbroken: p.whole && p.from < 3_000,
            kicks: p.kicks.len(),
            snaps: p.snaps,
            first_kick: p.kicks.first().copied(),
            since_kick: self.ears.fell.back().map(|k| (at - k) as f32),
            tempo: self.ears.beat.filter(|_| matches!(heard, Some(Some(_)))).map(|b| 60.0 / b),
            sounds: heard.flatten().is_some_and(|f| f.hearing(at) && f.loud > 0.1),
            silence: p.silence,
            bands: self.ears.bands,
        };
        let closing = closing.map(|c| into - c).filter(|c| (0..CREDITS_FOR).contains(c));
        let video = (showing >= 0).then(|| (showing, self.turn(showing, at), if t < 0.0 { t + TURN as f32 / 1000.0 } else { t }));
        let next = (t < 0.0).then(|| (cut, self.turn(cut, at)));
        let scene = video.map_or_else(|| next.map_or(Scene::Tunnel, |(_, n)| n.scene), |(_, v, _)| v.scene);
        let cue = self.cue(into, at, heard, scene);
        let stopped = heard.flatten().and_then(|_| self.ears.stopped(at));
        let listens = heard.is_some();
        let left = if t < 0.0 { Some(-t) } else { (cut < last).then_some(TURN as f32 / 1000.0 - t) };
        Brief { left, cue, beat: self.ears.beat.filter(|_| listens).unwrap_or(0.5), heat: if listens { self.ears.heat } else { 0.5 }, stopped, play, start, into, cut, t, video, next, house, theirs, ident, seeds, half, end, closing, facts }
    }

    /// What's on the board, taken in: for the song that's on, and for what comes after.
    fn listen(&mut self, song: &Song, into: i64, at: f64, heard: Option<Option<Figures>>) {
        let Some(p) = &mut self.play else { return };
        // Put somewhere else in the song, or not looked at for a while: what was counted isn't all of it.
        let went = p.last.replace((into, at));
        if went.is_some_and(|(was, when)| ((into - was) as f64 / 1000.0 - (at - when)).abs() > OFF as f64 / 1000.0 || at - when > 3.0) {
            p.whole = false;
        }
        let Some(f) = heard.flatten().filter(|f| f.hearing(at)) else {
            self.ears.nothing(at);
            return;
        };
        if !song.playing {
            return;
        }
        let (kicks, snaps) = (self.ears.kicks, self.ears.snaps);
        let first = self.ears.last.is_none();
        self.ears.hear(&f, at);
        p.heard = p.heard.or(Some(into as f32 / 1000.0));
        if first {
            return;
        }
        let when = into as f32 / 1000.0 - (at - f.kick_at) as f32;
        if kicks != f.kicks && when >= 0.0 && p.kicks.last().is_none_or(|k| when > *k) && p.kicks.len() < 20_000 {
            p.kicks.push(when);
        }
        // More than a few at once is the listener begun again.
        let more = f.snaps.wrapping_sub(snaps);
        p.snaps += if more < 16 { more } else { 0 };
    }

    /// The cue for `at`: as it's heard; or by the clock, where nobody listens.
    fn cue(&mut self, into: i64, at: f64, heard: Option<Option<Figures>>, scene: Scene) -> Cue {
        // It changes a few times a day: looked up every ten seconds.
        if self.ears.tank.is_none_or(|(when, _)| (at - when).abs() > 10.0) {
            self.ears.tank = Some((at, crate::iss::tank_heard(&crate::iss::now())));
        }
        let tank = self.ears.tank.and_then(|(_, tank)| tank);
        let quiet = Cue { t: at, loud: 0.0, bands: [0.0; BANDS], kick: 0.0, snap: 0.0, kicks: 0, beat: 0, far: 0.0, scene, tank };
        let Some(heard) = heard else {
            // Two beats a second, and bands that come and go: nothing of the song's but how far in it is.
            let beats = into.max(0) as f64 / 500.0;
            let (beat, far) = (beats as u32, beats.fract() as f32);
            let kick = (-far * 4.0).exp();
            let bands = std::array::from_fn(|i| {
                let wave = ((at * (0.7 + i as f64 * 0.13) + i as f64 * 1.9).sin() * 0.5 + 0.5) as f32;
                (0.2 + 0.45 * wave) * (0.55 + 0.45 * if i < 4 { kick } else { (-((far + 0.5).fract()) * 3.0).exp() })
            });
            let snap = if beat % 2 == 1 { (-far * 6.0).exp() } else { 0.0 };
            return Cue { loud: 0.5, bands, kick, snap, kicks: beat, beat, far, ..quiet };
        };
        let Some(f) = heard.filter(|f| f.hearing(at)) else {
            return Cue { beat: (at * 2.0) as u32, far: (at * 2.0).fract() as f32, ..quiet };
        };
        let since = |t: f64| (at - t).max(0.0) as f32;
        let (beat, far) = f.beat_at(at).unwrap_or(((at * 2.0) as u32, (at * 2.0).fract() as f32));
        let kick = (-since(f.kick_at) * 7.0).exp() * (f.kick / 3.0).clamp(0.35, 1.0);
        Cue { loud: f.loud, bands: f.bands, kick, snap: (-since(self.ears.snap_at) * 9.0).exp(), kicks: f.kicks, beat, far, ..quiet }
    }

    /// The play's `n`th video: worked out as it's about to come, and the same from then on.
    fn turn(&mut self, n: i64, at: f64) -> Turn {
        let hour = || u32::from(unsafe { windows::Win32::System::SystemInformation::GetLocalTime() }.wHour);
        let Some(p) = &mut self.play else { return Turn { scene: Scene::Tunnel, seed: 0, over: false } };
        if let Some(t) = p.turns.get(&n) {
            return *t;
        }
        let before = p.turns.range(..n).next_back().map(|(_, t)| *t);
        let turn = if let Some(b) = before && p.steal.is_some_and(|(from, _)| from == n) {
            // The same room and the same mice, and somebody else's to do as they like with.
            Turn { over: false, ..b }
        } else {
            let seed = stir(p.seed, 1000 + n as u32);
            let last = before.map(|b| b.scene).or(self.scenes.back().copied());
            let two_places = p.turns.range(..n).rev().take(2).filter(|(_, t)| !t.scene.drawn()).count() == 2;
            // The one that's been off for longest, of those that can follow the last.
            let stale = |all: &[Scene]| {
                let can = |s: &Scene| Some(*s) != last && !(NIGHTS.contains(s) && last.is_some_and(|l| NIGHTS.contains(&l)));
                let ago = |s: &Scene| self.scenes.iter().rev().position(|x| x == s).unwrap_or(usize::MAX);
                all.iter().copied().filter(can).max_by(|a, b| ago(a).cmp(&ago(b)).then(chance(seed, *a as u32).total_cmp(&chance(seed, *b as u32)))).unwrap_or(Scene::Tunnel)
            };
            let home = self.homes.get(&p.song).copied();
            let scene = match (n, home) {
                (0, Some(home)) if p.known => home,
                (0, _) => if chance(seed, 60) < 0.6 { stale(&Scene::DRAWN) } else { stale(&NEUTRAL) },
                (_, None) => {
                    // By now it's been heard for a while: this is its own place, for as long as PimpMyShell runs.
                    let own = self.ears.place(at, hour()).unwrap_or(Scene::PLACES[(chance(p.seed ^ 0x51, 61) * Scene::PLACES.len() as f32) as usize % Scene::PLACES.len()]);
                    let own = if Some(own) == last || (NIGHTS.contains(&own) && last.is_some_and(|l| NIGHTS.contains(&l))) { stale(&Scene::PLACES) } else { own };
                    self.homes.insert(p.song, own);
                    own
                }
                _ if two_places => stale(&Scene::DRAWN),
                _ => stale(&Scene::PLACES),
            };
            let over = p.over && SAY_IT.contains(&scene);
            if over {
                p.over = false;
                self.over = true;
            }
            self.scenes.push_back(scene);
            self.scenes.drain(..self.scenes.len().saturating_sub(SCENES_KEPT));
            Turn { scene, seed, over }
        };
        p.turns.insert(n, turn);
        turn
    }

    /// What may be on in `slot`, the likeliest first: one's to be tried after the other, and what comes of it told (`settles`). None, where
    /// that's been done, with what came of it.
    pub fn may(&self, slot: Slot) -> Result<Vec<Kind>, Option<Kind>> {
        let Some(p) = &self.play else { return Err(None) };
        if let Some(settled) = p.shows.get(&slot) {
            return Err(*settled);
        }
        Ok(match slot {
            Slot::End => vec![Kind::Headlines],
            Slot::Half => vec![Kind::Halftime],
            Slot::Cut(0) if p.first == 0 => vec![Kind::Between],
            // One cut in three has a show: never the first, nor the one the song changes hands at.
            Slot::Cut(n) if n >= 1 && (n + i64::from(p.seed % 3)) % 3 == 2 && p.steal.is_none_or(|(from, _)| from != n) => {
                let mut all = [Kind::Weather, Kind::Remember, Kind::Record, Kind::Behind, Kind::Temptation, Kind::Liftoff];
                let ago = |k: &Kind| self.shows.iter().rev().position(|x| x == k).unwrap_or(usize::MAX);
                all.sort_by(|a, b| ago(b).cmp(&ago(a)).then(chance(p.seed, 70 + *a as u32).total_cmp(&chance(p.seed, 70 + *b as u32))));
                all.to_vec()
            }
            Slot::Cut(_) => Vec::new(),
        })
    }

    /// What came of trying them: whoever's first to say so is right.
    pub fn settles(&mut self, slot: Slot, what: Option<Kind>) -> Option<Kind> {
        let Some(p) = &mut self.play else { return None };
        if let Some(settled) = p.shows.get(&slot) {
            return *settled;
        }
        p.shows.insert(slot, what);
        if let Some(kind) = what {
            self.shows.push_back(kind);
            self.shows.drain(..self.shows.len().saturating_sub(9));
        }
        what
    }

    /// What's been settled on so far.
    #[cfg(test)]
    pub fn shown(&self) -> Vec<(Slot, Option<Kind>)> {
        self.play.iter().flat_map(|p| p.shows.iter().filter(|s| s.1.is_some()).map(|(a, b)| (*a, *b))).collect()
    }

    /// The song's kicks so far, in seconds into it: none, where it wasn't heard from its start.
    pub fn kicks(&self) -> Vec<f32> {
        self.play.as_ref().filter(|p| p.whole && p.heard.is_some_and(|h| h < 3.0)).map(|p| p.kicks.clone()).unwrap_or_default()
    }

    /// How loud each band's been over the last while, the lowest first.
    pub fn bands(&self) -> [f32; BANDS] {
        self.ears.bands
    }
}

impl Play {
    /// The middle of the song, in ms, where there's a halftime then: where that's nowhere near a cut, or what comes with one.
    fn half(&self, song: &Song, closing: Option<i64>) -> Option<i64> {
        let middle = song.long / 2;
        if !(100_000..1_200_000).contains(&song.long) || self.from > middle - 10_000 || closing.is_none_or(|c| middle + 4_000 > c) {
            return None;
        }
        let t = (middle - self.from - self.first).rem_euclid(TURN);
        (11_000..=18_700).contains(&t).then_some(middle)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(title: &str, long: i64) -> Song {
        Song { title: title.into(), artist: "The Alkalines".into(), playing: true, began: 1_000_000, long, ..Song::default() }
    }

    /// A play of `song` from its start, looked at every tenth of a second: what each picture went by.
    fn all_of(desk: &mut Desk, song: &Song) -> Vec<Brief> {
        desk.goes(Some(song.clone()), song.began, 100.0);
        (0..song.long / 100).map(|i| desk.brief(song, i * 100, 100.0 + i as f64 / 10.0, None)).collect()
    }

    #[test]
    fn a_song_has_an_ident_first_and_its_videos_after_that() {
        let mut desk = Desk::default();
        let s = song("Song Number 3", 200_000);
        let all = all_of(&mut desk, &s);
        assert!(all[0].video.is_none() && all[0].cut == 0 && all[0].t == -1.6);
        assert!(all[16].video.is_some_and(|(n, _, at)| n == 0 && at.abs() < 1e-3), "its first video, 1.6 s in");
        for (i, b) in all.iter().enumerate().skip(17) {
            let (n, _, at) = b.video.unwrap();
            let into = i as f32 / 10.0;
            assert!((n as f32 * 24.0 + at + 1.6 - into).abs() < 0.01, "{into} s in: video {n}, {at} s into it");
        }
        // The last cut's well before the closing credits.
        let last = all.last().unwrap().video.unwrap().0;
        assert_eq!(last, 7, "seven more after the first, and the last one goes on to the end");
        assert!(all.iter().filter(|b| b.closing.is_some()).all(|b| b.t > 2.4));
        assert_eq!(all.iter().filter(|b| b.closing.is_some()).count(), 80);
    }

    #[test]
    fn no_video_comes_twice_running_and_no_big_night_follows_another() {
        let mut desk = Desk::default();
        let mut on = Vec::new();
        for i in 0..40 {
            let s = Song { began: 1_000_000 + i * 300_000, ..song(&format!("Song Number {i}"), 200_000) };
            let mut last = -1;
            for b in all_of(&mut desk, &s) {
                if let Some((n, turn, _)) = b.video && n != last {
                    last = n;
                    on.push(turn.scene);
                }
            }
        }
        for two in on.windows(2) {
            assert_ne!(two[0], two[1]);
            assert!(!(NIGHTS.contains(&two[0]) && NIGHTS.contains(&two[1])), "{two:?}");
        }
        for s in Scene::ALL {
            let n = on.iter().filter(|x| **x == s).count();
            assert!(n * 30 > on.len(), "{s:?} is on now and then: {n} of {}", on.len());
        }
        let drawn = on.iter().filter(|s| s.drawn()).count() as f32 / on.len() as f32;
        assert!((0.2..0.5).contains(&drawn), "about one in three is drawn: {drawn}");
    }

    #[test]
    fn a_house_has_a_song_to_itself_and_not_the_next_one() {
        let mut desk = Desk::default();
        let mut last: Option<usize> = None;
        let (mut all, mut taken) = ([0; houses::ALL], 0);
        for i in 0..200 {
            let s = Song { began: 1_000_000 + i * 300_000, ..song(&format!("Song Number {i}"), 240_000) };
            desk.goes(Some(s.clone()), s.began, i as f64 * 300.0);
            let (first, end) = (desk.brief(&s, 0, i as f64 * 300.0, None), desk.brief(&s, 230_000, i as f64 * 300.0 + 230.0, None));
            assert_ne!(Some(first.house), last, "song {i}");
            last = Some(end.house);
            all[first.house] += 1;
            assert_eq!(end.facts.taken, (first.house != end.house).then_some((first.house, end.house)));
            taken += usize::from(first.house != end.house);
        }
        assert!(all.iter().all(|n| *n > 5), "each has some: {all:?}");
        assert!((40..100).contains(&taken), "about one in three is taken over: {taken}");
    }

    #[test]
    fn a_house_that_takes_a_song_over_has_the_same_video() {
        let mut desk = Desk::default();
        let (s, all) = (0..99).map(|i| song(&format!("Song Number {i}"), 240_000)).map(|s| (s.clone(), all_of(&mut desk, &s))).find(|(_, all)| all.last().unwrap().facts.taken.is_some()).unwrap();
        let at = all.iter().position(|b| b.house != all[0].house).unwrap();
        let (a, b) = (all[at - 1].video.unwrap(), all[at].video.unwrap());
        assert_eq!((a.0 + 1, a.1.scene, a.1.seed), (b.0, b.1.scene, b.1.seed));
        assert!(at as i64 * 100 > s.long / 2, "past its middle: {at}");
        assert_eq!(all[at].ident, all[at - 5].ident, "the ident between them is one");
        assert_eq!(all[at - 5].theirs, all[at].house, "and it's the new one's");
    }

    #[test]
    fn the_same_song_again_is_another_play_and_a_seek_isnt() {
        let mut desk = Desk::default();
        let s = song("Song Number 3", 200_000);
        desk.goes(Some(s.clone()), s.began, 0.0);
        let one = desk.brief(&s, 1000, 1.0, None);
        // Forward, and back a little.
        for (now, began) in [(1_010_000, 950_000), (1_020_000, 970_000)] {
            desk.goes(Some(Song { began, ..s.clone() }), now, 10.0);
        }
        let two = desk.brief(&s, 50_000, 20.0, None);
        assert_eq!((one.play, one.house, two.facts.plays), (two.play, two.house, 1));
        // Round again, from its end.
        desk.goes(Some(Song { began: 1_170_500, ..s.clone() }), 1_170_600, 170.0);
        let three = desk.brief(&s, 100, 170.0, None);
        assert_ne!(three.play, one.play);
        assert_eq!((three.facts.plays, three.facts.ended), (2, 1));
        assert!(three.t < 0.0 && three.cut == 0, "from its first ident: {} {}", three.cut, three.t);
    }

    #[test]
    fn a_song_put_back_to_its_start_soon_after_it_began_is_the_same_play_from_its_first_ident() {
        // Put back by whoever's listening, 8 s in; and one whose player says it's as far in as the last song was, for a second.
        for (seen, back) in [(0, 8_000), (200_000, 1_000)] {
            let mut desk = Desk::default();
            let s = song("Song Number 3", 240_000);
            let now = s.began + seen;
            desk.goes(Some(s.clone()), now, 50.0);
            let one = desk.brief(&s, seen, 50.0, None);
            let at = 50.0 + back as f64 / 1000.0;
            let again = Song { began: now + back, ..s.clone() };
            desk.goes(Some(again.clone()), now + back, at);
            let two = desk.brief(&again, 0, at, None);
            assert_eq!((two.play, two.house, two.facts.plays, two.facts.ended), (one.play, one.house, 1, 0), "seen {seen} ms in");
            assert_eq!((one.start, two.start), (0, 1), "and it's told that it begins again");
            assert!(two.cut == 0 && two.t == -1.6 && two.video.is_none() && two.facts.unbroken, "seen {seen} ms in: {} {}", two.cut, two.t);
        }
    }

    #[test]
    fn a_song_put_back_to_its_start_is_taken_over_past_its_middle_still() {
        let taken = (0..99).find_map(|i| {
            let mut desk = Desk::default();
            let s = song(&format!("Song Number {i}"), 240_000);
            desk.goes(Some(s.clone()), s.began + 70_000, 0.0);
            desk.play.as_ref().is_some_and(|p| p.steal.is_some()).then_some((desk, s))
        });
        let (mut desk, s) = taken.unwrap();
        desk.goes(Some(Song { began: s.began + 75_000, ..s }), 1_075_000, 5.0);
        assert_eq!(desk.play.and_then(|p| p.steal).map(|(cut, _)| cut), Some(5), "121.6 s in");
    }

    #[test]
    fn a_player_that_stops_saying_how_long_a_song_is_has_no_headlines() {
        let mut desk = Desk::default();
        let s = (0..99).map(|i| song(&format!("Song Number {i}"), 200_000)).find(|s| {
            desk.goes(Some(s.clone()), s.began, 0.0);
            desk.brief(s, 1_000, 1.0, None).end.is_some()
        });
        let s = Song { long: 0, ..s.unwrap() };
        desk.goes(Some(s.clone()), s.began + 2_000, 2.0);
        assert_eq!(desk.brief(&s, 2_000, 2.0, None).end, None);
    }

    #[test]
    fn a_board_comes_up_again_when_the_clocks_put_back() {
        let mut desk = Desk::default();
        desk.goes(Some(song("Song Number 3", 200_000)), 1_000_000, 0.0);
        desk.goes(None, 2_000_000, 1_000.0);
        assert_eq!(desk.stopped_at(1_999_990), 2_000_000, "whoever read the clock a moment sooner");
        assert_eq!(desk.stopped_at(2_004_000), 2_000_000);
        assert_eq!(desk.stopped_at(1_000_000), 1_000_000);
        assert_eq!(desk.stopped_at(1_009_500), 1_000_000, "and it's counted from there");
    }

    #[test]
    fn a_song_first_seen_in_its_middle_begins_there() {
        let mut desk = Desk::default();
        let s = song("Song Number 3", 200_000);
        desk.goes(Some(s.clone()), s.began + 70_000, 0.0);
        let b = desk.brief(&s, 70_000, 0.0, None);
        assert!(b.cut == 0 && b.t == -1.6 && b.video.is_none());
        let b = desk.brief(&s, 20_000, 1.0, None);
        assert!(b.cut == 0 && b.t == -1.6, "and put back before that, there");
    }

    #[test]
    fn its_over_is_said_once_a_song_and_never_two_running() {
        let mut desk = Desk::default();
        let mut said = Vec::new();
        for i in 0..120 {
            let s = Song { began: 1_000_000 + i * 300_000, ..song(&format!("Song Number {i}"), 200_000) };
            let all = all_of(&mut desk, &s);
            let mut in_places: Vec<i64> = all.iter().filter_map(|b| b.video).filter(|v| v.1.over).map(|v| v.0).collect();
            in_places.dedup();
            let headlines = all[0].end.is_some();
            assert!(in_places.len() + usize::from(headlines) <= 1, "song {i}");
            said.push(in_places.len() + usize::from(headlines) == 1);
        }
        assert!(said.windows(2).all(|w| !(w[0] && w[1])));
        assert!(said.iter().filter(|s| **s).count() > 20);
    }

    #[test]
    fn a_show_is_on_at_one_cut_in_three_at_the_most() {
        let mut desk = Desk::default();
        let s = song("Song Number 5", 400_000);
        let _ = all_of(&mut desk, &s);
        let cuts: Vec<i64> = (0..15).filter(|n| desk.may(Slot::Cut(*n)).is_ok_and(|all| !all.is_empty())).collect();
        assert!(cuts.len() <= 5 && !cuts.contains(&0), "{cuts:?}");
        let n = cuts[0];
        assert_eq!(desk.settles(Slot::Cut(n), Some(Kind::Record)), Some(Kind::Record));
        assert_eq!(desk.settles(Slot::Cut(n), None), Some(Kind::Record), "whoever was first");
        assert_eq!(desk.may(Slot::Cut(n)), Err(Some(Kind::Record)));
        assert_eq!(desk.may(Slot::Cut(cuts[1])).unwrap().last(), Some(&Kind::Record), "and that one not again for a while");
    }

    /// A drum machine's figures at `t`, 120 a minute, that stops at `stops`.
    fn drums(t: f64, stops: f64) -> Figures {
        let n = (t.min(stops) / 0.5) as u32;
        Figures { at: t, loud: 0.8, bands: [0.5; BANDS], kicks: n + 1, kick_at: f64::from(n) * 0.5, kick: 3.0, snaps: n / 2, beat: Some(pms_ears::Beat { period: 0.5, at: (t / 0.5).floor() * 0.5, count: (t / 0.5) as u32, sure: 0.6 }) }
    }

    #[test]
    fn it_hears_the_song_stop_and_come_back() {
        let mut desk = Desk::default();
        let s = song("Song Number 3", 200_000);
        desk.goes(Some(s.clone()), s.began, 0.0);
        let mut stopped = Vec::new();
        for i in 1..300 {
            let t = f64::from(i) / 10.0;
            let f = if t < 25.0 { drums(t, 20.1) } else { drums(t, 99.0) };
            stopped.push(desk.brief(&s, i64::from(i) * 100, t, Some(Some(f))).stopped);
        }
        let first = stopped.iter().position(Option::is_some).unwrap() + 1;
        assert!((210..=211).contains(&first), "two beats after the last one, at 20 s: {first}");
        assert!((stopped[239].unwrap() - 4.0).abs() < 0.05, "{:?}", stopped[239]);
        assert!(stopped[251..].iter().all(Option::is_none), "and it's back");
        let b = desk.brief(&s, 30_000, 30.0, Some(Some(drums(30.0, 99.0))));
        assert!(b.facts.whole && (45..60).contains(&b.facts.kicks), "{:?}", b.facts);
        assert_eq!(b.facts.tempo, Some(120.0));
        assert_eq!(desk.kicks().len(), b.facts.kicks);
        // Put somewhere else, what's been counted isn't all of it.
        assert!(!desk.brief(&s, 90_000, 30.1, Some(Some(drums(30.1, 99.0)))).facts.whole);
        assert!(desk.kicks().is_empty());
    }

    #[test]
    fn a_song_has_a_place_that_goes_with_it() {
        let ears = |bpm: f32, kicks: usize, snares: usize, heat: f32| {
            let beat = 60.0 / f64::from(bpm);
            let of = |n: usize| (0..n).map(|i| 100.0 - i as f64 * beat * 16.0 / n.max(1) as f64).collect();
            Ears { last: Some(100.0), beat: Some(beat as f32), fell: of(kicks), cracked: of(snares), heat, ..Ears::default() }
        };
        assert_eq!(ears(132.0, 16, 0, 0.6).place(100.0, 12), Some(Scene::Ubend));
        assert_eq!(ears(120.0, 16, 8, 0.6).place(100.0, 12), Some(Scene::Rave));
        assert_eq!(ears(120.0, 16, 8, 0.3).place(100.0, 12), Some(Scene::Downstairs));
        assert_eq!(ears(180.0, 8, 8, 0.8).place(100.0, 12), Some(Scene::Backline));
        assert_eq!(ears(128.0, 8, 8, 0.8).place(100.0, 12), Some(Scene::Mud));
        assert_eq!(ears(100.0, 2, 1, 0.6).place(100.0, 12), Some(Scene::Opera));
        assert_eq!(ears(104.0, 8, 8, 0.4).place(100.0, 12), Some(Scene::Country));
        assert_eq!(ears(80.0, 8, 8, 0.4).place(100.0, 12), Some(Scene::Podcast));
        assert_eq!(ears(134.0, 16, 8, 0.7).place(100.0, 12), Some(Scene::Freeway));
        assert_eq!(ears(90.0, 1, 0, 0.2).place(100.0, 12), Some(Scene::Green));
        assert_eq!(ears(70.0, 4, 2, 0.3).place(100.0, 12), Some(Scene::Fridge));
        assert_eq!(ears(125.0, 6, 2, 0.3).place(100.0, 12), Some(Scene::Mine));
        assert_eq!(Ears { last: Some(100.0), ..Ears::default() }.place(100.0, 12), Some(Scene::Wheel), "no beat at all");
        assert_eq!(Ears::default().place(100.0, 12), None, "nobody listens");
    }
}
