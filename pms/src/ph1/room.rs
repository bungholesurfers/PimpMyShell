//! A picture of a song on pH1, whole: its video, in its house's hands; what's over it; and what's between it and the next. A set and the
//! pop-out have one each (`Room`), and both go by the same running order (programme.rs).
//!
//! In this order, whatever's on: the video; what the house does to it; the mark in the corner, the credits and a fact; and an ident or a show
//! over all of that. What can't be seen isn't drawn. While the song's paused, the video's the picture it stopped on, and the house has it.

use std::rc::Rc;
use std::sync::{Mutex, PoisonError};

use pms_ears::Figures;

use super::Song;
use super::houses;
use super::house::{AFTER, Air, House, Span};
use super::merch::Merch;
use super::place::Go;
use super::programme::{CREDITS_FOR, Desk, Slot};
use super::show::{News, Show};
use super::shows::{self, Kind};
use super::boards::{self, Boards};
use super::card::{self, On};
use super::video::{Video, Which};
use super::words::Words;
use crate::feed::motion::sheet::Sheet;
use crate::feed::motion::Stage;
use crate::feed::shape::P;
use crate::feed::{SCREEN_H, SCREEN_W};
use crate::lang::ph1 as t;

/// All it's drawn with.
pub(super) struct Room {
    pub stage: Stage,
    pub video: Video,
    pub boards: Boards,
    /// The words over it: a set has its own (`words::on_a_set`).
    pub words: Option<Words>,
    /// Which play it's drawing, and which start of that; and the last picture there was before it.
    play: Option<(u32, u32)>,
    before: Option<Sheet>,
    /// The houses that are open: the one whose song it is, and one that's about to take it over. And which has been told what number.
    houses: Vec<(usize, Box<dyn House>)>,
    told: Option<(usize, u32)>,
    /// What's between two videos, where it isn't an ident, or that it is.
    show: Option<(Slot, Option<Open>)>,
    /// A picture out of the middle of each video so far, and how far into the song that was: no more than `STILLS`. Which one the last is of;
    /// and how many there have been.
    stills: Vec<(Rc<Sheet>, f32)>,
    stilled: Option<i64>,
    takes: usize,
    /// The video as it last was, before the house had it: which it was, where its faces were, and how much it wanted leaving alone.
    was: Option<Was>,
    /// The shirts for the crowd, once they're bought.
    merch: Merch,
    /// What it last drew of a song, for the card beside the remote; none while nothing's playing.
    pub on: Option<On>,
}

type Open = (Kind, Box<dyn Show>);

struct Was {
    which: Which,
    px: Vec<u8>,
    heads: Vec<(P, f32)>,
    bare: f32,
}

/// What of a picture the set's own letters go by.
pub(super) struct Shown {
    /// Whether there's a video to be seen, and nothing between two of them.
    pub plain: bool,
    /// The credits, if they're up: for how long they've been, in ms.
    pub credits: Option<i64>,
}

impl Room {
    pub fn new(w: usize, h: usize) -> Room {
        Room { stage: Stage::new(w, h), video: Video::default(), boards: Boards::default(), words: None, play: None, before: None, houses: Vec::new(), told: None, show: None, stills: Vec::new(), stilled: None, takes: 0, was: None, merch: Merch::default(), on: None }
    }

    /// A set's, `w` by `h`. All of it's made for a picture 4 by 3: a wide set has one as wide as it is, and shows the middle of it, as wide ones do.
    pub fn for_a_set(w: usize, h: usize) -> Room {
        Room::new(w, h.max((w * 3).div_ceil(4)))
    }

    /// What of its picture a set `h` high shows.
    pub fn seen(&self, h: usize) -> &[u8] {
        let row = self.stage.w * 4;
        &self.stage.pixels()[(self.stage.h - h) / 2 * row..][..h * row]
    }

    /// The pop-out's.
    pub fn pop_out(video: Video) -> Room {
        Room { video, words: Some(Words::default()), ..Room::new(SCREEN_W, SCREEN_H) }
    }

    /// `song`, `into` ms in, at `at` (the shared clock's seconds): `heard` is what's on the board, none if nobody listens. None, and the last
    /// picture left as it is, where that isn't what's on any more (`Desk::has`).
    pub fn play(&mut self, desk: &Mutex<Desk>, song: &Song, into: i64, at: f64, heard: Option<Option<Figures>>) -> Option<Shown> {
        let desk = || desk.lock().unwrap_or_else(PoisonError::into_inner);
        let paused = !song.playing;
        let b = {
            let mut desk = desk();
            if !desk.has(song) {
                return None;
            }
            desk.brief(song, into, at, if paused { Some(None) } else { heard })
        };
        let small = self.stage.small();
        let far = (song.long > 0).then_some((into as f32 / 1000.0, song.long as f32 / 1000.0));
        if self.play != Some((b.play, b.start)) {
            // Another play, or this one from its start again: its first ident begins on whatever was on.
            self.before = Some(still_of(&self.stage, 1));
            self.play = Some((b.play, b.start));
            (self.show, self.stilled, self.was, self.on) = (None, None, None, None);
            self.stills.clear();
            self.takes = 0;
        }
        self.houses.retain(|(n, _)| *n == b.house || *n == b.theirs);
        if crate::shop::shirted() {
            let dates = desk().dates;
            if let Some(dressed) = self.merch.plays(&song.artist, dates, || desk().tour.iter().cloned().collect()) {
                self.video.camera.dressed = Some(dressed);
            }
        } else if self.video.camera.dressed.take().is_some() {
            self.merch = Merch::default();
        }
        if crate::shop::tall() {
            self.video.camera.tall.get_or_insert_default().now = into as f32 / 1000.0;
        } else {
            self.video.camera.tall = None;
        }
        if let Some((n, turn)) = &b.next {
            self.video.ready((b.play, *n), turn, small);
        }

        // What there is between two videos, if it's that time.
        let slot = match (b.end, b.half) {
            (Some(end), _) if end > -7.0 => Slot::End,
            (_, Some(half)) if half.abs() < 4.0 => Slot::Half,
            _ => Slot::Cut(b.cut),
        };
        let now = match slot {
            Slot::End => b.end.unwrap_or(0.0),
            Slot::Half => b.half.unwrap_or(0.0),
            Slot::Cut(_) => b.t,
        };
        self.show.take_if(|(s, _)| *s != slot);
        let asks = self.show.is_none() && (now < 8.0 || !matches!(slot, Slot::Cut(_)));
        let may = if asks { desk().may(slot) } else { Err(None) };
        let wants = matches!(&may, Ok(all) if !all.is_empty()) || matches!(may, Err(Some(_))) || matches!(self.show, Some((_, Some(_))));
        let (kicks, bands) = if wants { let d = desk(); (d.kicks(), d.bands()) } else { Default::default() };
        let days = if wants { days() } else { [""; 5] };
        let stills = if wants { self.stills.clone() } else { Vec::new() };
        let news = News {
            cue: &b.cue,
            beat: b.beat,
            heat: b.heat,
            seed: b.play,
            title: &song.title,
            into: into as f32 / 1000.0,
            long: (song.long > 0).then_some(song.long as f32 / 1000.0),
            tempo: b.facts.tempo,
            bands,
            kicks: &kicks,
            stills: &stills,
            takes: self.takes,
            silence: b.facts.silence,
            days,
        };
        if asks {
            let mut there: Option<Open> = None;
            let settled = match may {
                Ok(all) => {
                    there = all.into_iter().map(|k| (k, shows::open(k, small))).find(|(_, s)| s.can(&news));
                    desk().settles(slot, there.as_ref().map(|s| s.0))
                }
                Err(settled) => settled,
            };
            // Another room said first, and has something else on: so has this one, if it knows enough for it.
            if there.as_ref().map(|s| s.0) != settled {
                there = settled.map(|k| (k, shows::open(k, small))).filter(|(_, s)| s.can(&news));
            }
            self.show = Some((slot, there));
        }
        let mut show = self.show.as_mut().and_then(|(_, s)| s.as_mut()).map(|s| &mut s.1);
        if self.told != Some((b.theirs, b.seeds.0)) {
            self.told = Some((b.theirs, b.seeds.0));
            open(&mut self.houses, b.theirs).begin(b.seeds.0);
        }
        let is = match (&show, slot) {
            (Some(s), _) => s.span(&news),
            (None, Slot::Cut(_)) => open(&mut self.houses, b.theirs).ident(b.ident),
            (None, _) => Span { before: 0.0, after: 0.0, covers: (0.0, 0.0) },
        };
        let on = now >= -is.before && now < is.after;
        let covered = on && is.covered(now);
        let opening = matches!(slot, Slot::Cut(0)).then(|| ((now - is.after) * 1000.0) as i64).filter(|ms| (0..CREDITS_FOR).contains(ms));
        let credits = opening.or(b.closing);
        // Until its next ident begins, a house goes by the number it had.
        let seed = if matches!(slot, Slot::Cut(_)) && now < -is.before { b.seeds.1 } else { b.seeds.0 };

        // The video, and what's over it.
        let mut heads = Vec::new();
        if !covered {
            match &b.video {
                None => {
                    if let Some(before) = &self.before {
                        put(before, &mut self.stage);
                    }
                }
                Some((n, turn, gone)) => {
                    let which = (b.play, *n);
                    let bare;
                    match self.was.as_ref().filter(|w| paused && w.which == which && w.px.len() == self.stage.pixels().len()) {
                        Some(was) => {
                            self.stage.pixels_mut().copy_from_slice(&was.px);
                            (heads, bare) = (was.heads.clone(), was.bare);
                        }
                        None => {
                            // Paused before anybody saw it: as the clock has it, for there to be something to see.
                            let first = if paused {
                                let mut desk = desk();
                                desk.has(song).then(|| desk.brief(song, into, at, None).cue)
                            } else {
                                None
                            };
                            let mark = open(&mut self.houses, b.house).mark();
                            let go = Go { cue: first.as_ref().unwrap_or(&b.cue), title: &song.title, artist: &song.artist, at: *gone, beat: b.beat, heat: b.heat, stopped: b.stopped, seed: turn.seed, over: turn.over, mark };
                            bare = self.video.draw(&mut self.stage, which, turn, &go).clamp(0.0, 1.0);
                            heads.clone_from(&self.video.camera.heads);
                            let was = self.was.get_or_insert_with(|| Was { which, px: Vec::new(), heads: Vec::new(), bare: 0.0 });
                            (was.which, was.bare) = (which, bare);
                            was.heads.clone_from(&heads);
                            was.px.clear();
                            was.px.extend_from_slice(self.stage.pixels());
                        }
                    }
                    // The last video stays on past its own end, and there are credits over it: the house has it back for those.
                    let back = ((gone - 24.0) / 1.5).max(b.closing.map_or(0.0, |ms| ms as f32 / 600.0)).clamp(0.0, 1.0);
                    let bare = bare * (1.0 - back);
                    let air = Air { cue: &b.cue, beat: b.beat, heat: b.heat, seed, still: None, heads: &heads, bare, song: far };
                    let house = open(&mut self.houses, b.house);
                    if bare < 1.0 {
                        house.treat(&mut self.stage, &air);
                    }
                    if !paused && (12.0..20.0).contains(gone) && bare < 0.1 && self.stilled != Some(*n) {
                        self.stilled = Some(*n);
                        self.stills.push((Rc::new(still_of(&self.stage, if small { 1 } else { 2 })), b.into as f32 / 1000.0));
                        self.takes += 1;
                        thinned(&mut self.stills);
                    }
                    if let Some(words) = self.words.as_mut().filter(|_| !paused) {
                        // The mark goes for whatever comes in an ident's place, and with the cut; and it's back once that's gone.
                        let mark = match slot {
                            Slot::Cut(_) if now < 0.0 => 1.0,
                            Slot::Cut(_) => (now - is.after.max(AFTER)) / 0.4,
                            _ if now < 0.0 => (-is.before - now) / 0.4,
                            _ => (now - is.after) / 0.4,
                        };
                        words.lay(&mut self.stage, house.as_mut(), song, &b, credits, mark.clamp(0.0, 1.0), &air);
                    }
                }
            }
        }
        if on {
            match &mut show {
                Some(s) => s.draw(&mut self.stage, &mut self.video.camera, now, &news),
                None => {
                    let still = self.before.as_ref().filter(|_| b.cut == 0);
                    let air = Air { cue: &b.cue, beat: b.beat, heat: b.heat, seed, still, heads: &heads, bare: 0.0, song: far };
                    open(&mut self.houses, b.theirs).lay(&mut self.stage, b.ident, now, &air);
                }
            }
        }
        if paused {
            let air = Air { cue: &b.cue, beat: b.beat, heat: b.heat, seed, still: None, heads: &heads, bare: 0.0, song: far };
            open(&mut self.houses, b.house).paused(&mut self.stage, t::PAUSE.t(), &air);
        }
        let stage = match (&self.show.as_ref().and_then(|(_, s)| s.as_ref()), b.closing) {
            (Some((kind, _)), _) if on => card::Stage::Show(*kind),
            _ if on => card::Stage::Ident(b.ident),
            (_, Some(_)) => card::Stage::Closing,
            _ if credits.is_some() => card::Stage::Opening,
            _ => card::Stage::Video,
        };
        // Paused, nothing's heard: what was, before it was.
        let was = self.on.filter(|_| paused);
        self.on = Some(On {
            house: if on && self.show.as_ref().is_none_or(|(_, s)| s.is_none()) { b.theirs } else { b.house },
            before: b.facts.taken.filter(|(_, to)| *to == b.house).map(|(from, _)| from),
            video: b.video.as_ref().map(|(n, turn, _)| (*n, turn.scene)),
            stage,
            next: b.left,
            into: b.into,
            // (Paused from the first, whether anybody would isn't known.)
            listens: was.map_or(heard.is_some() || paused, |w| w.listens),
            tempo: was.map_or(b.facts.tempo, |w| w.tempo),
            hits: (b.facts.kicks, b.facts.snaps),
            heat: was.map_or(b.heat, |w| w.heat),
        });
        Some(Shown { plain: !on && b.video.is_some(), credits })
    }

    /// Nothing's playing: the board there is instead, `t` seconds after it came up.
    pub fn board(&mut self, turn: boards::Turn, t: f32) {
        self.boards.draw(&mut self.stage, &mut self.video.camera, turn, t);
    }

    /// Nothing's playing any more: the next song's another play.
    pub fn rests(&mut self) {
        self.on = None;
        if self.play.take().is_some() {
            (self.show, self.was, self.stilled, self.told) = (None, None, None, None);
            self.stills.clear();
            self.houses.clear();
            // He's gone home too: a board's filmed by the same camera.
            self.video.camera.tall = None;
        }
    }
}

/// How many stills are kept: there's another every 24 seconds, for as long as a song's on, and a stream's one that never ends.
const STILLS: usize = 48;
/// How many of the newest are always all there: BEHIND has the last few in a row on its back.
const NEWEST: usize = 4;

/// `stills` with one fewer, where there are too many: the one that's least missed, for being the nearest to those either side of it. So what's
/// left is about as far apart all through the song, with the first of them first.
fn thinned<T>(stills: &mut Vec<(T, f32)>) {
    if stills.len() <= STILLS {
        return;
    }
    let apart = |i: usize| (stills[i + 1].1 - stills[i - 1].1).abs();
    let least = (1..stills.len() - NEWEST).min_by(|a, b| apart(*a).total_cmp(&apart(*b)));
    if let Some(i) = least {
        stills.remove(i);
    }
}

/// The `n`th house, opened if it isn't.
fn open(houses: &mut Vec<(usize, Box<dyn House>)>, n: usize) -> &mut Box<dyn House> {
    let i = houses.iter().position(|h| h.0 == n).unwrap_or_else(|| {
        houses.push((n, houses::open(n)));
        houses.len() - 1
    });
    &mut houses[i].1
}

/// What's on `s`, as a picture `less` times smaller each way.
fn still_of(s: &Stage, less: usize) -> Sheet {
    let px = s.pixels().as_chunks::<4>().0;
    let all = (less * less) as u32;
    Sheet::new(s.w / less, s.h / less, |x, y| {
        let mut sum = [0u32; 3];
        for i in 0..less * less {
            let p = px[(y * less + i / less) * s.w + x * less + i % less];
            (0..3).for_each(|c| sum[c] += u32::from(p[2 - c]));
        }
        (sum.map(|c| (c / all) as u8), 1.0)
    })
}

/// A picture as big as `s`, onto it.
fn put(sheet: &Sheet, s: &mut Stage) {
    let wide = s.wide();
    s.ground([0, 0, 0]);
    s.sheet(sheet, [0.0, 0.0, wide, crate::feed::motion::TALL], &crate::feed::shape::Map::ID, crate::feed::motion::How::Over, 1.0);
}

/// The names of the days, today's first, as a forecast heads them.
fn days() -> [&'static str; 5] {
    let today = usize::from(unsafe { windows::Win32::System::SystemInformation::GetLocalTime() }.wDayOfWeek);
    let all: Vec<&'static str> = crate::lang::thc::DAYS.t().split_whitespace().collect();
    std::array::from_fn(|i| all.get((today + i) % 7).copied().unwrap_or(""))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_song_that_never_ends_has_no_more_stills_than_a_long_one() {
        let mut stills = Vec::new();
        for n in 0..5_000 {
            stills.push((n, n as f32 * 24.0 + 16.0));
            thinned(&mut stills);
            assert_eq!(stills.len(), STILLS.min(n + 1));
            assert_eq!(stills[0].0, 0, "the first stays");
            let newest = &stills[stills.len().saturating_sub(NEWEST)..];
            assert!(newest.iter().map(|s| s.0).eq(n + 1 - newest.len()..n + 1), "and the newest, all of them");
        }
        // And they're from all through it, not from one end.
        let apart = stills.windows(2).map(|two| two[1].1 - two[0].1).fold(0.0, f32::max);
        assert!(apart < 5_000.0 * 24.0 / STILLS as f32 * 2.5, "{apart} s at the most");
    }
}
