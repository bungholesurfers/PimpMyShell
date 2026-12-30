//! PTV NEWS, on Number One: an 80s music-news desk reading the station's bladder like it's the week in rock. PJ Mellow Yellow
//! (big yellow hair, shades, a teal blazer with the sleeves rolled: "if it's yellow, let it mellow") behind the desk, the tank's
//! number and its meter in the box over her shoulder (the main program's HUD's own, as a graphic of the news's), and the stories as captions popped on whole, two lines at a time, made from the readings: how many
//! times the crew's gone since the last news, how much the tank's changed, the processor, the drain's end, the station's other
//! water. A stinger opens it (PTV / NEWS in big block letters, slamming together over a sunburst) and closes it.
//!
//! Its editions, as the tank has it: TANK WATCH, a special report, at 90% and over; WORLD PREMIERE: THE FLUSH, the flush counted
//! down, when it's draining and due to be empty within half an hour; and the NEWS FLASH, a cut-in of a few seconds when somebody's
//! just been.
//!
//! What it costs is what moves: the stinger at 15 frames a second for a second; at the desk, a picture for each caption and one
//! more as the PJ shuts her mouth and looks up again (a nod, at 5 a second), and nothing in between: under 40 pictures in 20 s
//! or so.
//!
//! The shows' machinery is here too, for metal.rs: a show is beats, each a still or a few frames, and a picture's only drawn when
//! the beat or its frame is new (`Show`); a host built of boxes (`host`), and the lower third (`band`).

use std::collections::VecDeque;
use std::sync::LazyLock;
#[cfg(not(test))]
use std::sync::Mutex;

use super::bumps::{Rows, Sc, halved, solid, sunburst};
use super::look::{self, Scene};
use pms_draw::solid::{Ctx, Mesh, Rgb, Side, all, color, cube, ease, noise, one, place, shade, textured};
use super::{Bump, DISTILLING, NEARLY_FULL, Now, Tank, plan};
use crate::lang::ptv_news as t;
use crate::tv::{Canvas, glyph};

pub(super) const PEE: Rgb = [246, 210, 46];
pub(super) const RED: Rgb = [200, 32, 42];
pub(super) const INK: Rgb = [0, 0, 0];
pub(super) const WHITE: Rgb = [255, 255, 255];
const SIDE: Rgb = [30, 143, 214];
const AMBER: Rgb = [255, 120, 40];
const SKIN: Rgb = [226, 172, 130];
const TEAL: Rgb = [26, 156, 160];
const PINK: Rgb = [246, 120, 176];
const SHADES: Rgb = [16, 16, 20];
const LIPS: Rgb = [150, 40, 60];
const PAPER: Rgb = [244, 242, 232];
const WALL: Rgb = [18, 16, 44];

// --- What the desk's heard -------------------------------------------------------------------------------------------------------

/// The urine tank as the news has followed it: each rise (a visit, as it's counted), the last level, since when it's been heard
/// at all, and the last news, when and at what level.
#[derive(Default, Debug)]
pub(super) struct Desk {
    rises: VecDeque<(i64, f32)>,
    /// Each fall, as the rises are: the processor's turn, for the score.
    falls: VecDeque<(i64, f32)>,
    last: Option<f32>,
    began: Option<i64>,
    aired: Option<(i64, f32)>,
}

/// How long rises are kept, and how far back "since" goes.
const KEPT: i64 = 24 * 3600;
const LONGEST: i64 = 12 * 3600;
/// A news this soon after the last one counts from further back.
const SOONEST: i64 = 20 * 60;

#[cfg(not(test))]
static DESK: Mutex<Desk> = Mutex::new(EMPTY);
const EMPTY: Desk = Desk { rises: VecDeque::new(), falls: VecDeque::new(), last: None, began: None, aired: None };

/// The desk, for `f` to read or tell.
fn desk<T>(f: impl FnOnce(&mut Desk) -> T) -> Option<T> {
    #[cfg(not(test))]
    return DESK.lock().ok().map(|mut desk| f(&mut desk));
    // A test's own: what one's heard would be another's news, and its length.
    #[cfg(test)]
    {
        thread_local! {
            static DESK: std::cell::RefCell<Desk> = const { std::cell::RefCell::new(EMPTY) };
        }
        DESK.with_borrow_mut(|desk| Some(f(desk)))
    }
}

/// The last rise in the station's night before `at`, as the desk heard it: when, and by how much (unflushed.rs's case).
pub(super) fn last_night(at: i64) -> Option<(i64, f32)> {
    desk(|desk| desk.night_rise(at)).flatten()
}

/// A reading of the urine tank, as it comes (mod.rs's `took`): `level` at `at`, the processor as it was.
pub(super) fn heard(at: i64, level: f32, processor: Option<u32>) {
    desk(|desk| desk.hear(at, level, processor));
}

impl Desk {
    fn hear(&mut self, at: i64, level: f32, processor: Option<u32>) {
        self.began.get_or_insert(at);
        // A rise is somebody going; but while the processor's draining it, the level wobbles a percent either way, and only a
        // jump is.
        if let Some(last) = self.last
            && level > last
            && (processor != Some(DISTILLING) || level - last >= 2.0)
        {
            self.rises.push_back((at, level - last));
        }
        if let Some(last) = self.last
            && level < last
        {
            self.falls.push_back((at, last - level));
        }
        self.last = Some(level);
        for kept in [&mut self.rises, &mut self.falls] {
            while kept.front().is_some_and(|(t, _)| at - t > KEPT) {
                kept.pop_front();
            }
        }
    }

    /// The last rise in the station's night (21:30 to 06:00 GMT, its own clock: the crew asleep) of the day before `at`: when, and
    /// by how much.
    pub(super) fn night_rise(&self, at: i64) -> Option<(i64, f32)> {
        let night = |t: i64| !(6 * 3600..21 * 3600 + 1800).contains(&t.rem_euclid(86_400));
        self.rises.iter().rev().find(|(t, _)| at - t <= KEPT && *t <= at && night(*t)).copied()
    }

    /// Since when the news counts, as of `at`: the last news, unless it was only just now; or as far back as it's heard, up to 12
    /// hours. None if it hasn't heard for long enough to say.
    fn since(&self, at: i64) -> Option<i64> {
        let aired = self.aired.map(|(t, _)| t).filter(|t| at - t >= SOONEST && at - t <= LONGEST);
        aired.or_else(|| self.began.filter(|b| at - b >= 30 * 60).map(|b| b.max(at - LONGEST)))
    }
}

// --- What's news -----------------------------------------------------------------------------------------------------------------

/// What the news is made of: the readings, and what the desk's heard.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Facts {
    pub level: Option<f32>,
    pub lost: bool,
    pub processor: Option<u32>,
    /// How long the processor's been as it is, in seconds.
    pub processor_for: Option<i64>,
    pub waste: Option<f32>,
    pub drinking: Option<f32>,
    /// Draining: how long until it's empty, in seconds.
    pub eta: Option<f32>,
    /// How many times the crew's gone since when.
    pub went: Option<(usize, i64)>,
    /// How much the tank's changed since the last news.
    pub change: Option<f32>,
    /// How long ago it was flushed, if that was in the last hour.
    pub flushed: Option<i64>,
    /// The last rise: by how much, and how long ago.
    pub rise: Option<(f32, i64)>,
    /// Since when `went` counts, the tank's rises (the crew's points) and its falls (the processor's).
    pub score: Option<(usize, usize)>,
    /// When it is (seconds since 1970), and how far east of GMT, in seconds, for saying it.
    pub at: i64,
    pub offset: i64,
}

impl Facts {
    /// As `now` has it, with what `desk` has heard and the schedule as it stands, at `at`.
    fn of(now: &Now, desk: &Desk, step: Option<plan::Step>, at: i64, offset: i64) -> Facts {
        let r = now.reading.as_ref().filter(|_| now.failures < 3);
        let level = r.and_then(|r| r.urine);
        let since = desk.since(at);
        Facts {
            level,
            lost: r.is_some_and(|r| r.signal == Some(false)),
            processor: r.and_then(|r| r.processor),
            processor_for: r.and_then(|r| r.processor_at).map(|p| at - p),
            waste: r.and_then(|r| r.waste),
            drinking: r.and_then(|r| r.drinking),
            eta: step.and_then(|s| match s.doing {
                plan::Doing::Draining(eta) => Some(eta),
                plan::Doing::Filling => None,
            }),
            went: since.map(|s| (desk.rises.iter().filter(|(t, _)| *t > s && *t <= at).count(), s)),
            change: desk.aired.filter(|(t, _)| at - t <= LONGEST).and_then(|(_, then)| level.map(|l| l - then)),
            flushed: now.flushed.map(|f| at - f).filter(|ago| (0..3600).contains(ago)),
            rise: desk.rises.back().map(|(t, by)| (*by, at - t)),
            score: since.map(|s| {
                let count = |d: &VecDeque<(i64, f32)>| d.iter().filter(|(t, _)| *t > s && *t <= at).count();
                (count(&desk.rises), count(&desk.falls))
            }),
            at,
            offset,
        }
    }
}

/// What the box over the PJ's shoulder shows: one of the station's tanks, its number and meter as the main program's HUD has them;
/// or the amber light.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Ots {
    Urine,
    Waste,
    Water,
    Amber,
}

/// A caption: its two lines (the second may be empty), and what the box shows meanwhile.
#[derive(Clone, PartialEq, Debug)]
pub(super) struct Card {
    pub lines: [String; 2],
    pub ots: Ots,
}

fn card(a: impl Into<String>, b: impl Into<String>, ots: Ots) -> Card {
    Card { lines: [a.into(), b.into()], ots }
}

/// A time of day, `offset` seconds east of UTC: 16:40.
pub(super) fn clock(at: i64, offset: i64) -> String {
    let s = (at + offset).rem_euclid(86_400);
    format!("{:02}:{:02}", s / 3600, s % 3600 / 60)
}

/// How long, in words: minutes, or hours.
pub(super) fn span(seconds: i64) -> String {
    let minutes = (seconds.max(0) + 30) / 60;
    if minutes < 90 { t::MINUTES.with(&[("n", &minutes.max(1))]) } else { t::HOURS.with(&[("n", &((minutes + 30) / 60))]) }
}

fn pct(level: f32) -> i64 {
    level.round().clamp(0.0, 999.0) as i64
}

/// Which news it is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Edition {
    News,
    /// At 90% and over.
    Watch,
    /// Draining, and empty within half an hour.
    Premiere,
}

/// Empty this soon, and it's the premiere.
const PREMIERE_ETA: f32 = 30.0 * 60.0;

impl Facts {
    fn edition(&self) -> Edition {
        if self.level.is_some_and(|l| l >= NEARLY_FULL) && !self.lost {
            Edition::Watch
        } else if self.eta.is_some_and(|e| e < PREMIERE_ETA) && !self.lost {
            Edition::Premiere
        } else {
            Edition::News
        }
    }

    /// The stories, most pressing first, each a card or two; `deal` picks which of the station's other water leads.
    fn stories(&self, deal: u64) -> Vec<Vec<Card>> {
        let mut out: Vec<Vec<Card>> = Vec::new();
        if self.lost {
            out.push(vec![card(t::LOST_1.t(), t::LOST_2.t(), Ots::Urine)]);
        }
        if self.flushed.is_some() {
            out.push(vec![card(t::FLUSHED_1.t(), t::FLUSHED_2.t(), Ots::Urine)]);
        }
        if let Some(level) = self.level.filter(|l| *l >= NEARLY_FULL) {
            out.push(vec![card(t::FULL_1.with(&[("level", &pct(level))]), t::FULL_2.t(), Ots::Amber)]);
        }
        let changed = self.change.zip(self.level).map(|(by, level)| {
            let n = pct(by.abs());
            let first = if n == 0 {
                t::STEADY.t().to_string()
            } else if by > 0.0 {
                t::UP.with(&[("n", &n)])
            } else {
                t::DOWN.with(&[("n", &n)])
            };
            card(first, t::NOW_AT.with(&[("level", &pct(level))]), Ots::Urine)
        });
        let mut visits = Vec::new();
        if let Some((n, since)) = self.went {
            let first = match n {
                0 => t::WENT_NONE.t().to_string(),
                1 => t::WENT_ONCE.t().to_string(),
                n => t::WENT.with(&[("n", &n.min(99))]),
            };
            visits.push(card(first, t::SINCE.with(&[("time", &clock(since, self.offset))]), Ots::Urine));
        }
        visits.extend(changed);
        if !visits.is_empty() {
            out.push(visits);
        }
        if let Some(eta) = self.eta {
            out.push(vec![card(t::ETA_1.with(&[("time", &span(eta as i64))]), t::ETA_2.with(&[("time", &clock(self.at + eta as i64, self.offset))]), Ots::Urine)]);
        }
        let how_long = self.processor_for.map(span).unwrap_or_default();
        match self.processor {
            // Draining, the end of it is the story.
            Some(DISTILLING) if self.eta.is_none() => out.push(vec![card(t::RUNNING_1.t(), t::RUNNING_2.with(&[("time", &how_long)]), Ots::Urine)]),
            Some(2 | 4 | 32 | 64) => out.push(vec![card(t::STOPPED_1.t(), t::STOPPED_2.with(&[("time", &how_long)]), Ots::Urine)]),
            Some(8) => out.push(vec![card(t::FIXING_1.t(), t::FIXING_2.t(), Ots::Urine)]),
            _ => {}
        }
        let mut water = Vec::new();
        if let Some(d) = self.drinking {
            water.push(vec![card(t::DRINK.with(&[("level", &pct(d))]), if d >= 30.0 { t::DRINK_OK.t() } else { t::DRINK_LOW.t() }, Ots::Water)]);
        }
        if let Some(w) = self.waste {
            water.push(vec![card(t::WASTE.with(&[("level", &pct(w))]), t::WASTE_2.t(), Ots::Waste)]);
        }
        if water.len() == 2 && deal % 2 == 1 {
            water.swap(0, 1);
        }
        out.extend(water);
        out
    }

    /// The cards it reads, after the greeting and before the goodbye: four or five, the most pressing first.
    fn rundown(&self, deal: u64) -> Vec<Card> {
        let mut cards = Vec::new();
        for story in self.stories(deal) {
            if cards.len() >= 4 {
                break;
            }
            cards.extend(story);
        }
        cards.truncate(5);
        if cards.is_empty() {
            cards.push(card(t::QUIET_1.t(), t::QUIET_2.t(), Ots::Urine));
        }
        cards
    }
}

// --- A show: beats, drawn when they change ----------------------------------------------------------------------------------------

/// A beat of a show: when it starts (ms in), and while it's on, how many frames a second it has and how many in all; after the
/// last it holds still. A still is one frame.
pub(super) struct Beat<W> {
    pub at: i64,
    pub fps: i64,
    pub frames: i64,
    pub what: W,
}

pub(super) fn still<W>(at: i64, what: W) -> Beat<W> {
    Beat { at, fps: 1, frames: 1, what }
}

/// What draws a show's beats: `what`, its frame `f` (counted at the beat's rate), at the screen's size.
pub(super) trait Paint<W>: Send {
    fn paint(&mut self, what: &W, f: i64, fps: i64, sc: &Sc) -> Rows;
}

/// A show, playing: its beats, when it ends (ms), what draws them, how far in it is, and the picture last drawn (its beat, its
/// frame, YOU ARE WATCHING's step, and at what size); and when YOU ARE WATCHING's along the top (ms in), and the show's name.
pub(super) struct Show<W, P> {
    beats: Vec<Beat<W>>,
    end: i64,
    painter: P,
    ms: i64,
    drawn: Option<(usize, i64, Option<usize>, usize, usize)>,
    watching: Option<(i64, crate::lang::ptv::Id)>,
}

impl<W, P> Show<W, P> {
    pub(super) fn new(beats: Vec<Beat<W>>, end: i64, painter: P) -> Show<W, P> {
        Show { beats, end, painter, ms: 0, drawn: None, watching: None }
    }

    /// With YOU ARE WATCHING along the top from `from` ms in, saying `title`: where its own band has the bottom.
    pub(super) fn watching(self, from: i64, title: crate::lang::ptv::Id) -> Show<W, P> {
        Show { watching: Some((from, title)), ..self }
    }

    /// Which beat it is, and its frame, `ms` in.
    fn at(&self, ms: i64) -> Option<(usize, i64)> {
        let i = self.beats.iter().rposition(|b| b.at <= ms)?;
        let b = &self.beats[i];
        Some((i, ((ms - b.at) * b.fps / 1000).min(b.frames - 1)))
    }
}

impl<W: Send, P: Paint<W>> Bump for Show<W, P> {
    fn frame(&mut self, ms: i64, c: &mut Canvas) -> Option<bool> {
        self.ms += ms.max(0);
        if self.ms >= self.end {
            return None;
        }
        let (i, f) = self.at(self.ms)?;
        let push = self.watching.and_then(|(from, title)| super::reel::push_step(self.ms - from).map(|step| (step, title)));
        if self.drawn == Some((i, f, push.map(|p| p.0), c.w, c.h)) {
            return Some(false);
        }
        self.drawn = Some((i, f, push.map(|p| p.0), c.w, c.h));
        let b = &self.beats[i];
        let sc = Sc::new(c.w.max(1), c.h.max(1));
        let mut rows = self.painter.paint(&b.what, f, b.fps, &sc);
        if let Some((step, title)) = push {
            super::reel::push(&mut rows, &sc, crate::lang::ptv::WATCHING.t(), title.t(), step);
        }
        for (px, rgb) in c.px.as_chunks_mut::<4>().0.iter_mut().zip(rows.px) {
            *px = [rgb[2], rgb[1], rgb[0], 255];
        }
        Some(true)
    }

    /// The beat's next frame, or the next beat, or the end, whichever's first: a still beat holds for as long as it's up.
    fn due(&self) -> i64 {
        let ms = self.ms;
        let mut due = self.end - ms;
        if let Some(next) = self.beats.iter().map(|b| b.at).filter(|at| *at > ms).min() {
            due = due.min(next - ms);
        }
        if let Some((i, f)) = self.at(ms) {
            let b = &self.beats[i];
            if f + 1 < b.frames {
                due = due.min(b.at + super::up((f.max(0) + 1) as u64 * 1000, b.fps.max(1) as u64) as i64 - ms);
            }
        }
        if let Some(next) = self.watching.and_then(|(from, _)| super::reel::push_next(ms - from)) {
            due = due.min(next);
        }
        due.max(0)
    }

    fn spare(&self) -> i64 {
        (self.ms - self.end).max(0)
    }
}

// --- Letters -----------------------------------------------------------------------------------------------------------------------

/// How wide `text` is, `d` pixels a dot: the dots', or on the feed, its smooth letters' (fine.rs).
pub(super) fn text_width(text: &str, d: i64) -> i64 {
    super::fine::width(text, d)
}

/// `text` at `d` pixels a dot, its top left at (`x`, `y`): `face`, standing out `deep` pixels down and to the right in `side`,
/// edged in ink: block letters, as a stinger's are.
pub(super) fn extruded(rows: &mut Rows, text: &str, (x, y): (i64, i64), d: i64, (face, side): (Rgb, Rgb), deep: i64) {
    if super::fine::fine() {
        return super::fine::extruded(rows, text, (x, y), d, (face, side), deep, INK);
    }
    let mut lit = Vec::new();
    for (i, ch) in text.chars().enumerate() {
        for (ry, row) in glyph(ch).iter().enumerate() {
            for rx in 0..3 {
                if row & (4 >> rx) != 0 {
                    lit.push((x + (i as i64 * 4 + rx) * d, y + ry as i64 * d));
                }
            }
        }
    }
    let square = |rows: &mut Rows, (px, py): (i64, i64), grow: i64, col: Rgb| {
        for ey in -grow..d + grow {
            for ex in -grow..d + grow {
                rows.set(px + ex, py + ey, col);
            }
        }
    };
    let line = (d / 3).max(1);
    for k in (0..=deep).rev() {
        for p in &lit {
            square(rows, (p.0 + k, p.1 + k), line, INK);
        }
    }
    for k in (1..=deep).rev() {
        for p in &lit {
            square(rows, (p.0 + k, p.1 + k), 0, shade(side, 1.0 - 0.35 * k as f32 / deep as f32));
        }
    }
    for p in &lit {
        square(rows, *p, 0, face);
    }
}

/// Chrome, from the top of a letter (0) to its foot (1): sky, a bright band, the horizon dark, the ground light again.
pub(super) fn chrome(v: f32) -> Rgb {
    const STOPS: [(f32, Rgb); 6] = [(0.0, [250, 252, 255]), (0.3, [178, 196, 224]), (0.5, [70, 76, 110]), (0.56, [236, 226, 210]), (0.8, [184, 168, 150]), (1.0, [250, 244, 236])];
    let v = v.clamp(0.0, 1.0);
    let i = STOPS.iter().rposition(|(at, _)| *at <= v).unwrap_or(0).min(STOPS.len() - 2);
    let ((a, ca), (b, cb)) = (STOPS[i], STOPS[i + 1]);
    pms_draw::solid::mix(ca, cb, (v - a) / (b - a))
}

/// `text` at `d` pixels a dot, its top left at (`x`, `y`): chrome, edged in `edge`, and, `spiked`, a point up off each letter's
/// top, as a metal band's are.
pub(super) fn chrome_text(rows: &mut Rows, text: &str, x: i64, y: i64, d: i64, edge: Rgb, spiked: bool) {
    if super::fine::fine() {
        return super::fine::chrome(rows, text, (x, y), d, edge, spiked, chrome);
    }
    let mut lit = Vec::new();
    for (i, ch) in text.chars().enumerate() {
        let g = glyph(ch);
        for (ry, row) in g.iter().enumerate() {
            for rx in 0..3 {
                if row & (4 >> rx) != 0 {
                    lit.push((i as i64 * 4 + rx, ry as i64));
                }
            }
        }
        // A spike off the top row's first dot, leaning right.
        if spiked && g[0] != 0 {
            let rx = (0..3).find(|rx| g[0] & (4 >> rx) != 0).unwrap_or(0);
            lit.push((i as i64 * 4 + rx, -1));
        }
    }
    let line = (d / 2).max(1);
    for (cx, cy) in &lit {
        for ey in -line..d + line {
            for ex in -line..d + line {
                rows.set(x + cx * d + ex, y + cy * d + ey, edge);
            }
        }
    }
    for (cx, cy) in &lit {
        for ey in 0..d {
            for ex in 0..d {
                let v = ((cy * d + ey) as f32 + 0.5) / (5 * d) as f32;
                rows.set(x + cx * d + ex, y + cy * d + ey, if *cy < 0 { [255, 255, 255] } else { chrome(v) });
            }
        }
    }
}

// --- Over the picture: the box, the bands ---------------------------------------------------------------------------------------

/// The screen's 4:3 part, where the scene's laid out: its left and top, in pixels.
pub(super) fn origin(sc: &Sc) -> (i64, i64) {
    (((sc.w as f32 - 64.0 * sc.s) / 2.0).floor() as i64, ((sc.h as f32 - 48.0 * sc.s) / 2.0).floor() as i64)
}

/// The lower third: a black band to the screen's foot under a red rule, `lines` on it (the first in `first`), and PTV's bug
/// beside them where there's room; with none, the lines are in the middle, and no bug.
pub(super) fn band(rows: &mut Rows, sc: &Sc, lines: &[String; 2], first: Rgb) {
    let shown: Vec<&String> = lines.iter().filter(|l| !l.is_empty()).collect();
    // Its words, and the bug, where the graphics go; the band itself to the screen's foot and sides. Kept to title safe (the
    // feed's), a line too long for it has smaller letters, as a broadcast's would.
    let (left, _, right, foot) = super::bumps::graphics(rows.w, rows.h);
    // On the feed the bug has the band's right end (fine.rs's `bug_corner`): its words from title safe's left to short of that.
    let corner = super::fine::bug_corner(rows.h as usize, (right, foot)).map(|c| c.0 - sc.t);
    let d = if super::fine::fine() {
        (1..=sc.t).rev().find(|d| shown.iter().all(|l| text_width(l, *d) <= corner.unwrap_or(right) - left)).unwrap_or(1)
    } else {
        let longest = shown.iter().map(|l| text_width(l, 1)).max().unwrap_or(0);
        if (left, right) != (0, rows.w) && longest * sc.dot > right - left { ((right - left) / longest.max(1)).max(1) } else { sc.dot }
    };
    let n = shown.len().max(1) as i64;
    let tall = 2 * d + n * 5 * d + (n - 1) * 2 * d + 2 * d;
    let top = foot - tall;
    for y in top..rows.h {
        for x in 0..rows.w {
            let c = rows.get(x, y);
            rows.set(x, y, shade(c, 0.16));
        }
    }
    for y in top - d..top {
        for x in 0..rows.w {
            rows.set(x, y, RED);
        }
    }
    let wide = shown.iter().map(|l| text_width(l, d)).max().unwrap_or(0);
    let bug = left + 13 * d;
    let room = corner.is_some() || bug + wide + d <= right;
    let x = match corner {
        Some(end) => left + (end - left - wide) / 2,
        None if room => bug + (right - bug - wide) / 2,
        None => left + (right - left - wide) / 2,
    };
    for (i, line) in shown.iter().enumerate() {
        let col = if i == 0 && lines[0] == **line { first } else { WHITE };
        rows.text(line, top + 2 * d + i as i64 * 7 * d, col, d, Some(x), None);
    }
    if room {
        rows.bug(d);
    }
}

/// A band across the top, `tall` dots, of `col`: under a title.
fn top_band(rows: &mut Rows, d: i64, col: Rgb) -> i64 {
    // To the top of the picture, as tall again as title safe's margin on the feed.
    let tall = super::bumps::graphics(rows.w, rows.h).1 + 9 * d;
    for y in 0..tall {
        for x in 0..rows.w {
            rows.set(x, y, col);
        }
    }
    for x in 0..rows.w {
        rows.set(x, tall, INK);
    }
    tall
}

/// What the tank's graphic stands on, from its top to its foot: in the box over the PJ's shoulder, a newscast's deep blue panel;
/// in Madame P's crystal ball (ads.rs), the mist.
pub(super) const PANEL: (Rgb, Rgb) = ([34, 50, 124], [12, 20, 64]);
pub(super) const MIST: (Rgb, Rgb) = ([70, 30, 112], [26, 8, 46]);

/// The tank of `scene` as a graphic of its own, `w` by `h`: its number and its meter as the main program's HUD has them (skate/'s
/// `gauge`: the number as big as fits, the sight glass under it filled to the level in what the tank holds), on `ground`, in the
/// middle `room` of the picture each way (all of a box; less of a ball's square, whose corners aren't in the ball). For the box
/// over the PJ's shoulder, and the crystal ball; drawn for the size it's asked at, in the TVs' letters on a set and the card's own
/// on the card. The feed's last few are kept, as a box over a shoulder shows the same for a whole show.
pub(super) fn tank_picture(scene: &Scene, w: i64, h: i64, ground: (Rgb, Rgb), room: f32) -> Vec<Rgb> {
    let (w, h) = (w.max(1) as usize, h.max(1) as usize);
    let (gw, gh) = (((w as f32 * room).round() as usize).clamp(1, w), ((h as f32 * room).round() as usize).clamp(1, h));
    let fine = super::fine::fine();
    if fine && let Some(px) = TANKS.with_borrow(|kept| kept.iter().find(|(s, of, _)| s == scene && *of == (w, h, gw, ground)).map(|(.., px)| px.clone())) {
        return px;
    }
    let mut px = vec![0u8; w * h * 4];
    for (y, row) in px.chunks_exact_mut(w * 4).enumerate() {
        let c = pms_draw::solid::mix(ground.0, ground.1, (y as f32 + 0.5) / h as f32);
        row.as_chunks_mut::<4>().0.iter_mut().for_each(|p| *p = [c[2], c[1], c[0], 255]);
    }
    // Where there's room for it at a dot (the smallest set's box is 24 by 18): a picture smaller than any set's has its ground alone.
    if gw >= 12 && gh >= 16 {
        // The part of the ground it stands on, cut out, drawn on, and put back.
        let (gx, gy) = ((w - gw) / 2, (h - gh) / 2);
        let mut part: Vec<u8> = (gy..gy + gh).flat_map(|y| px[(y * w + gx) * 4..(y * w + gx + gw) * 4].iter().copied()).collect();
        super::skate::gauge(&mut Canvas { w: gw, h: gh, px: &mut part }, scene);
        for (j, row) in part.chunks_exact(gw * 4).enumerate() {
            px[((gy + j) * w + gx) * 4..((gy + j) * w + gx + gw) * 4].copy_from_slice(row);
        }
    }
    let out: Vec<Rgb> = px.as_chunks::<4>().0.iter().map(|p| [p[2], p[1], p[0]]).collect();
    if fine {
        TANKS.with_borrow_mut(|kept| {
            kept.insert(0, (scene.clone(), (w, h, gw, ground), out.clone()));
            kept.truncate(3);
        });
    }
    out
}

/// A tank's graphic, kept: what of; how big, how wide its gauge and on what ground; and it.
type Kept = (Scene, (usize, usize, usize, (Rgb, Rgb)), Vec<Rgb>);

thread_local! {
    /// The tanks' graphics made last on the feed (`tank_picture`), the latest first. As many as a news shows (the urine tank, the
    /// waste, the drinking water).
    static TANKS: std::cell::RefCell<Vec<Kept>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// What the feed keeps of the news, let go with it (feed.rs).
pub(crate) fn forget() {
    TANKS.set(Vec::new());
}

/// The box over the shoulder on the feed: `pic` (`w` by `h`) with its top left at (`x0`, `y0`), in a thin frame of brushed metal
/// lit from above, a dark line round it and round the picture, its shadow soft, down and to the right; and the amber light, big, if
/// it's on (`amber`).
fn ots_fine(rows: &mut Rows, sc: &Sc, (x0, y0, w, h): (i64, i64, i64, i64), pic: &[Rgb], amber: Option<Rgb>) {
    use super::reel::{mix3, sd_box, smooth_shape};
    let dot = sc.dot as f32;
    let frame = (dot * 0.5).round().max(2.0);
    let inner = [x0 as f32, y0 as f32, (x0 + w) as f32, (y0 + h) as f32];
    let b = [inner[0] - frame, inner[1] - frame, inner[2] + frame, inner[3] + frame];
    let reach = (dot * 1.2).ceil() as i64;
    smooth_shape(rows, (b[0] as i64 - 1, b[1] as i64 - 1, b[2] as i64 + reach, b[3] as i64 + reach), |fx, fy| {
        let sd = sd_box(fx, fy, b, frame * 0.8);
        let shadow = (0.5 - sd_box(fx - dot * 0.35, fy - dot * 0.45, b, frame) / (dot * 0.6)).clamp(0.0, 1.0) * 0.55;
        let t = ((fy - b[1]) / (b[3] - b[1])).clamp(0.0, 1.0);
        let metal = mix3(mix3([240, 243, 250], [178, 186, 204], t), [120, 128, 148], ((fx - b[0]) / (b[2] - b[0]) - 0.5).abs() * 0.4);
        // A dark line at its outside and round the picture.
        let edge = (1.0 - (-sd - 0.5)).clamp(0.0, 1.0).max((1.0 - (sd_box(fx, fy, inner, 0.0) - 0.75).abs()).clamp(0.0, 1.0));
        [(mix3(metal, [16, 20, 32], edge * 0.85), (0.5 - sd).clamp(0.0, 1.0)), ([0, 0, 0], shadow)]
    });
    for y in 0..h {
        for x in 0..w {
            rows.set(x0 + x, y0 + y, pic[(y * w + x) as usize]);
        }
    }
    // The amber light: a lamp, lit, with its glow on the picture.
    if let Some(col) = amber {
        let (cx, cy, r) = ((x0 + w) as f32 - 4.0 * dot, y0 as f32 + 4.0 * dot, 2.4 * dot);
        let reach = (r * 2.2).ceil() as i64;
        smooth_shape(rows, (cx as i64 - reach, cy as i64 - reach, cx as i64 + reach, cy as i64 + reach), |fx, fy| {
            let d = (fx - cx).hypot(fy - cy);
            let lamp = mix3([255, 236, 190], col, ((d - r * 0.2) / (r * 0.8)).clamp(0.0, 1.0));
            let glow = (1.0 - (d - r) / (r * 1.2)).clamp(0.0, 1.0).powi(2) * 0.6;
            [(lamp, (r - d + 0.5).clamp(0.0, 1.0)), (col, glow)]
        });
    }
}

/// The box over the PJ's shoulder, its top `top` units down: framed, with `ots` in it (`lit`: the amber light's on).
fn ots_box(rows: &mut Rows, sc: &Sc, scenes: &Scenes, ots: Ots, lit: bool, top: f32) {
    let (ox, oy) = origin(sc);
    let (x0, y0) = (ox + (3.0 * sc.s).round() as i64, oy + (top * sc.s).round() as i64);
    let (w, h) = (((24.0 * sc.s).round() as i64).max(4), ((18.0 * sc.s).round() as i64).max(3));
    let scene = match ots {
        Ots::Urine | Ots::Amber => &scenes.urine,
        Ots::Waste => &scenes.waste,
        Ots::Water => &scenes.water,
    };
    // On the feed, a 2000s newscast's over-the-shoulder box, inside title safe.
    if super::fine::own_sizes() {
        let (left, top_safe, ..) = super::bumps::graphics(rows.w, rows.h);
        return ots_fine(rows, sc, (x0.max(left + sc.dot / 2), y0.max(top_safe + sc.dot / 2), w, h), &tank_picture(scene, w, h, PANEL, 1.0), (ots == Ots::Amber && lit).then_some(AMBER));
    }
    let pic = tank_picture(scene, w, h, PANEL, 1.0);
    let line = sc.dot;
    let frame = if ots == Ots::Amber && lit { AMBER } else { [214, 218, 230] };
    for y in y0 - 2 * line..y0 + h + 2 * line {
        for x in x0 - 2 * line..x0 + w + 2 * line {
            let outer = y < y0 - line || y >= y0 + h + line || x < x0 - line || x >= x0 + w + line;
            rows.set(x, y, if outer { INK } else { frame });
        }
    }
    for y in 0..h {
        for x in 0..w {
            rows.set(x0 + x, y0 + y, pic[(y * w + x) as usize]);
        }
    }
    // The amber light, big: the tank's nearly full.
    if ots == Ots::Amber && lit {
        let (cx, cy, r) = (x0 + w - 4 * line, y0 + 4 * line, 2 * line + line / 2);
        for y in -r..=r {
            for x in -r..=r {
                if x * x + y * y <= r * r {
                    rows.set(cx + x, cy + y, if x * x + y * y <= (r - line).max(0).pow(2) { [255, 200, 120] } else { AMBER });
                }
            }
        }
    }
}

// --- The cast: a host, of boxes ------------------------------------------------------------------------------------------------

/// How a host looks: their skin, their hair and how it's worn, their jacket and what's under it, and whether the sleeves are
/// rolled up.
#[derive(Clone, Copy)]
pub(super) struct Look {
    pub skin: Rgb,
    pub hair: Rgb,
    pub style: Hair,
    pub jacket: Rgb,
    pub shirt: Rgb,
    pub rolled: bool,
}

/// How the hair's worn: big and up, as the 80s wore it, and bigger yet in zero-g (a tower); long and down, a headbanger's;
/// slicked back, a lawyer's; wrapped in a turban, a psychic's; short, with a fringe.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Hair {
    Big,
    Tower,
    Long,
    Slick,
    Turban,
    Short,
}

/// How a host is: their head's nod (forward is less than 0) and tilt, the mouth open, the hair swung past the head (forward is
/// less than 0), and each arm (forward, out, the elbow's bend) with its hand making the horns or not.
#[derive(Clone, Copy, Default)]
pub(super) struct Pose {
    pub nod: f32,
    pub tilt: f32,
    pub talk: bool,
    pub swing: f32,
    pub arms: [(f32, f32, f32); 2],
    pub horns: [bool; 2],
}

/// PJ Mellow Yellow.
pub(super) const MELLOW: Look = Look { skin: SKIN, hair: PEE, style: Hair::Big, jacket: TEAL, shirt: PINK, rolled: true };

/// The head, from the top of the neck: face, shades, mouth and hair.
fn head(look: &Look, p: &Pose) -> Mesh {
    let mut h = cube([-0.15, 0.0, -0.15], [0.15, 0.38, 0.15], all(color(look.skin)), false);
    let black = all(color(SHADES).unlit());
    h.extend(cube([-0.16, 0.2, -0.19], [0.16, 0.28, -0.15], &black, false));
    h.extend(cube([0.05, 0.245, -0.195], [0.11, 0.27, -0.19], all(color(WHITE).unlit()), false));
    h.extend(cube([-0.06, 0.07, -0.162], [0.06, if p.talk { 0.14 } else { 0.1 }, -0.15], all(color(LIPS).unlit()), false));
    let hair = all(color(look.hair));
    match look.style {
        Hair::Long => {
            // From the crown, down the back and past the shoulders either side; swinging as the head goes.
            let mut long = cube([-0.18, -0.04, -0.18], [0.18, 0.08, 0.19], &hair, false);
            long.extend(cube([-0.2, -0.72, 0.08], [0.2, 0.0, 0.21], &hair, false));
            for side in [-1.0f32, 1.0] {
                let (a, b) = (0.13 * side, 0.21 * side);
                long.extend(cube([a.min(b), -0.66, -0.13], [a.max(b), 0.0, 0.17], &hair, false));
            }
            h.extend(place(&long, [1.0; 3], [p.swing, 0.0, 0.0], [0.0, 0.36, 0.0]));
        }
        Hair::Big | Hair::Tower => {
            // Big, and up: a tower of it, wings at the sides, a fringe. In zero-g, nothing holds it down: twice the tower.
            h.extend(cube([-0.26, 0.3, -0.2], [0.26, 0.6, 0.24], &hair, false));
            h.extend(cube([-0.2, 0.58, -0.14], [0.2, 0.68, 0.2], &hair, false));
            if look.style == Hair::Tower {
                h.extend(cube([-0.22, 0.66, -0.16], [0.22, 0.92, 0.22], &hair, false));
                h.extend(cube([-0.15, 0.9, -0.1], [0.15, 1.04, 0.16], &hair, false));
                h.extend(cube([-0.07, 1.02, -0.04], [0.07, 1.1, 0.1], &hair, false));
            }
            for side in [-1.0f32, 1.0] {
                let (a, b) = (0.14 * side, 0.29 * side);
                h.extend(cube([a.min(b), -0.08, -0.1], [a.max(b), 0.42, 0.24], &hair, false));
            }
            h.extend(cube([-0.15, 0.31, -0.2], [0.15, 0.37, -0.15], &hair, false));
        }
        Hair::Slick => {
            // Combed back close over the crown, a little lift at the front, and down the back of the head.
            h.extend(cube([-0.165, 0.33, -0.16], [0.165, 0.43, 0.17], &hair, false));
            h.extend(cube([-0.15, 0.36, -0.175], [0.15, 0.45, -0.1], &hair, false));
            h.extend(cube([-0.165, 0.12, 0.1], [0.165, 0.4, 0.17], &hair, false));
            for side in [-1.0f32, 1.0] {
                let (a, b) = (0.15 * side, 0.165 * side);
                h.extend(cube([a.min(b), 0.24, -0.08], [a.max(b), 0.38, 0.15], &hair, false));
            }
        }
        Hair::Turban => {
            // Wound round and up, a jewel at its front.
            h.extend(cube([-0.2, 0.3, -0.2], [0.2, 0.5, 0.2], &hair, false));
            h.extend(cube([-0.16, 0.5, -0.16], [0.16, 0.6, 0.16], &hair, false));
            h.extend(cube([-0.1, 0.6, -0.1], [0.1, 0.65, 0.1], all(color(shade(look.hair, 0.8))), false));
            h.extend(cube([-0.045, 0.36, -0.215], [0.045, 0.46, -0.2], all(color([236, 190, 60]).unlit()), false));
            h.extend(cube([-0.025, 0.385, -0.22], [0.025, 0.435, -0.214], all(color([220, 30, 60]).unlit()), false));
        }
        Hair::Short => {
            // Short all over, a fringe to the shades.
            h.extend(cube([-0.17, 0.3, -0.17], [0.17, 0.44, 0.17], &hair, false));
            h.extend(cube([-0.155, 0.28, -0.18], [0.155, 0.34, -0.15], &hair, false));
            h.extend(cube([-0.17, 0.08, 0.08], [0.17, 0.34, 0.17], &hair, false));
        }
    }
    place(&h, [1.0; 3], [p.nod, 0.0, p.tilt], [0.0, 0.62, 0.0])
}

/// An arm, from its shoulder: its sleeve (rolled to the elbow, or not), the hand, and the horns if it's making them.
fn arm(look: &Look, (fwd, out, elbow): (f32, f32, f32), horns: bool, side: f32) -> Mesh {
    let sleeve = all(color(look.jacket));
    let skin = all(color(look.skin));
    let mut upper = cube([-0.075, -0.28, -0.075], [0.075, 0.03, 0.075], &sleeve, false);
    let mut fore = if look.rolled {
        let mut f = cube([-0.07, -0.08, -0.07], [0.07, 0.0, 0.07], all(color(WHITE)), false);
        f.extend(cube([-0.055, -0.25, -0.055], [0.055, -0.08, 0.055], &skin, false));
        f
    } else {
        cube([-0.07, -0.25, -0.07], [0.07, 0.0, 0.07], &sleeve, false)
    };
    fore.extend(cube([-0.06, -0.34, -0.06], [0.06, -0.25, 0.06], &skin, false));
    if horns {
        for x in [-0.055f32, 0.025] {
            fore.extend(cube([x, -0.47, -0.02], [x + 0.03, -0.34, 0.02], &skin, false));
        }
    }
    upper.extend(place(&fore, [1.0; 3], [elbow, 0.0, 0.0], [0.0, -0.28, 0.0]));
    place(&upper, [1.0; 3], [fwd, 0.0, out * side], [0.31 * side, 0.5, 0.0])
}

/// How far a host's waist is off the floor, standing.
pub(super) const LEG: f32 = 0.8;

/// A host's legs, from the waist (the origin) down to boots on the floor `LEG` below: trousers, and each leg its swing at the hip
/// (forward is more than 0) and its knee's bend (back is less than 0). Two boxes and a boot each, for the hosts' full shots.
pub(super) fn legs(trousers: Rgb, boots: Rgb, stride: [(f32, f32); 2]) -> Mesh {
    let mut m = cube([-0.24, -0.12, -0.14], [0.24, 0.0, 0.14], all(color(trousers)), false);
    for (i, side) in [-1.0f32, 1.0].into_iter().enumerate() {
        let (hip, knee) = stride[i];
        let mut shin = cube([-0.085, -0.3, -0.085], [0.085, 0.0, 0.085], all(color(trousers)), false);
        shin.extend(cube([-0.095, -0.4, -0.18], [0.095, -0.28, 0.1], all(color(boots)), false));
        let mut thigh = cube([-0.1, -0.4, -0.1], [0.1, 0.0, 0.1], all(color(trousers)), false);
        thigh.extend(place(&shin, [1.0; 3], [knee, 0.0, 0.0], [0.0, -0.4, 0.0]));
        m.extend(place(&thigh, [1.0; 3], [hip, 0.0, 0.0], [0.12 * side, -0.02, 0.0]));
    }
    m
}

/// A host standing, in a full shot: as `host`, on `legs`, the feet at the origin.
pub(super) fn standing(look: &Look, p: &Pose, (trousers, boots): (Rgb, Rgb), stride: [(f32, f32); 2]) -> Mesh {
    let mut m = place(&host(look, p), [1.0; 3], [0.0; 3], [0.0, LEG, 0.0]);
    m.extend(place(&legs(trousers, boots, stride), [1.0; 3], [0.0; 3], [0.0, LEG, 0.0]));
    m
}

/// A host, from the waist up, facing us (-z), the waist at the origin.
pub(super) fn host(look: &Look, p: &Pose) -> Mesh {
    let jacket = all(color(look.jacket));
    let mut m = cube([-0.25, 0.0, -0.14], [0.25, 0.56, 0.14], &jacket, false);
    // Shoulder pads.
    m.extend(cube([-0.35, 0.43, -0.15], [0.35, 0.58, 0.15], &jacket, false));
    // What's under the jacket, between its lapels.
    m.extend(cube([-0.08, 0.04, -0.152], [0.08, 0.5, -0.14], all(color(look.shirt)), false));
    m.extend(cube([-0.06, 0.56, -0.06], [0.06, 0.66, 0.06], all(color(look.skin)), false));
    m.extend(head(look, p));
    for (i, side) in [-1.0f32, 1.0].into_iter().enumerate() {
        m.extend(arm(look, p.arms[i], p.horns[i], side));
    }
    m
}

// --- The set -----------------------------------------------------------------------------------------------------------------------

pub(super) fn desk_front(_: &Ctx, _: [i32; 2], _u: f32, v: f32, _o: [f32; 3]) -> Rgb {
    if v > 0.93 {
        [200, 204, 216]
    } else if (0.5..0.7).contains(&v) {
        PEE
    } else if (0.42..0.45).contains(&v) || (0.76..0.79).contains(&v) {
        PINK
    } else {
        [26, 32, 78]
    }
}

/// The wall behind the desk: record sleeves, eight to a row, in the colors of 1985, a record peeking out of some.
pub(super) fn sleeves(_: &Ctx, _: [i32; 2], _u: f32, _v: f32, o: [f32; 3]) -> Rgb {
    const COLORS: [Rgb; 7] = [[220, 60, 150], [40, 190, 200], [240, 200, 60], [140, 70, 200], [240, 110, 60], [60, 120, 220], [230, 230, 236]];
    let size = 0.46;
    let (gx, gy) = ((o[0] / size).floor(), (o[1] / size).floor());
    let (fx, fy) = ((o[0] / size).rem_euclid(1.0), (o[1] / size).rem_euclid(1.0));
    if !(0.08..0.92).contains(&fx) || !(0.08..0.92).contains(&fy) {
        return WALL;
    }
    let n = noise(&[gx as i64, gy as i64, 7]);
    let c = COLORS[n as usize % COLORS.len()];
    let (dx, dy) = (fx - 0.5, fy - 0.5);
    if n % 3 == 0 && dx * dx + dy * dy < 0.09 {
        return if dx * dx + dy * dy < 0.012 { shade(c, 0.5) } else { [24, 24, 28] };
    }
    shade(c, 0.34)
}

/// The desk, and the wall behind it.
static SET: LazyLock<Mesh> = LazyLock::new(|| {
    let mut set = cube([-2.6, 0.0, -0.95], [2.6, 0.78, -0.35], move |s| Some(match s {
        Side::Front => textured(desk_front),
        Side::Top => color([214, 216, 226]),
        _ => color([40, 46, 96]),
    }), false);
    set.extend(cube([-5.0, -1.0, 1.2], [5.0, 4.0, 1.3], one(Side::Front, textured(sleeves).unlit(), color(WALL)), false));
    set
});

/// The PJ at the desk: talking (a nod, the mouth open) or not, or shuffling the papers; seen from the floor's camera, halved.
fn studio(sc: &Sc, talk: bool, shuffle: bool) -> Rows {
    let cam = sc.cam([-0.25, 1.5, -3.9], [0.05, 1.07, 0.0], 34.0);
    let mut fr = sc.frame(solid(WALL));
    let arms = if shuffle { [(0.9, 0.15, 1.0), (0.9, 0.15, 1.0)] } else { [(0.35, 0.12, 1.15), (0.35, 0.12, 1.15)] };
    let pose = Pose { nod: if talk { -0.12 } else { 0.0 }, tilt: if talk { 0.05 } else { 0.0 }, talk, arms, ..Pose::default() };
    let at = [0.62, 0.66, 0.0];
    let mut mesh = SET.clone();
    mesh.extend(place(&host(&MELLOW, &pose), [1.0; 3], [0.0, -0.18, 0.0], at));
    // The news, on paper: on the desk, or held up and squared off on it.
    let paper = all(color(PAPER));
    if shuffle {
        mesh.extend(place(&cube([-0.2, 0.0, -0.01], [0.2, 0.36, 0.01], &paper, false), [1.0; 3], [0.25, -0.18, 0.0], [at[0] - 0.05, 0.8, -0.52]));
    } else {
        mesh.extend(place(&cube([-0.24, 0.78, -0.3], [0.24, 0.8, 0.0], &paper, false), [1.0; 3], [0.0, -0.18, 0.0], [at[0] - 0.05, 0.0, -0.4]));
    }
    fr.draw(&mesh, &cam, 0.62, &Ctx::default());
    halved(&fr, sc)
}

/// How the stinger's colored: the news's yellow and blue, or the special report's red and white.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Tone {
    News,
    Special,
}

/// The stinger: its two words in block letters, the first in from the left and the second from the right, slamming together
/// with a flash and a shake, over a sunburst that stops turning as they settle; frame `f` at 15 a second.
pub(super) fn sting(sc: &Sc, words: &[String; 2], tone: Tone, f: i64) -> Rows {
    let t = f as f32 / 15.0;
    const SLAM: f32 = 0.6;
    let (top, low, bg) = match tone {
        Tone::News => ((PEE, SIDE), (WHITE, RED), ([190, 22, 34], [22, 6, 10])),
        Tone::Special => ((AMBER, [150, 20, 20]), (WHITE, RED), ([200, 20, 30], [50, 0, 6])),
    };
    let spin = t.min(SLAM + 0.6) * 1.4;
    let flash = (SLAM..SLAM + 1.0 / 15.0).contains(&t);
    let mut rows = if flash { halved(&sc.frame(solid(WHITE)), sc) } else { halved(&sc.frame(sunburst(sc, bg.0, bg.1, spin, 14.0)), sc) };
    // As big as both fit: each word five dots tall, two between them.
    let widest = words.iter().map(|w| text_width(w, 1)).max().unwrap_or(1).max(1);
    let d = ((rows.w * 9 / 10) / widest).min(rows.h * 8 / 10 / 12).max(1);
    let deep = (d * 2 / 3).max(1);
    let k = ease(t / SLAM);
    let shake = if t >= SLAM { (2.5 * d as f32 * (-(t - SLAM) * 9.0).exp() * (t * 60.0).sin()) as i64 } else { 0 };
    let y0 = (rows.h - 12 * d) / 2 + shake;
    for (i, word) in words.iter().enumerate() {
        let x = (rows.w - text_width(word, d)) / 2;
        let from = if i == 0 { -rows.w * 3 / 4 } else { rows.w * 3 / 4 };
        let x = x + (from as f32 * (1.0 - k)) as i64;
        extruded(&mut rows, word, (x, y0 + i as i64 * 7 * d), d, if i == 0 { top } else { low }, deep);
    }
    rows
}

// --- PTV NEWS ----------------------------------------------------------------------------------------------------------------------

/// The tanks the box over the shoulder can show, each as the main program would have it: the urine tank, the waste water, the
/// drinking water.
struct Scenes {
    urine: Scene,
    waste: Scene,
    water: Scene,
}

impl Scenes {
    fn of(now: &Now, at: i64) -> Scenes {
        // The main program as it is at that second, the skater where the clock has him: what the news wipes in over.
        let urine = Scene { skate: super::skate::Moment { ms: at * 1000, ..Default::default() }, ..super::scene(now, None, at) };
        Scenes { urine, waste: super::scene(now, Some(Tank::Waste), at), water: super::scene(now, Some(Tank::Water), at) }
    }
}

/// What's over the desk shot: nothing, a red NEWS FLASH strap, or the premiere's chrome band.
#[derive(Clone, PartialEq, Debug)]
enum Over {
    Nothing,
    Flash,
    Premiere,
}

/// A beat of the news.
enum What {
    /// The stinger, slamming together; and as it came to rest.
    Sting([String; 2], Tone),
    Logo([String; 2], Tone),
    /// At the desk: the caption, the first line's color, what's over it; the first frame talking, the second not.
    Desk { card: Card, first: Rgb, over: Over },
    /// The countdown at the desk: a picture a second, from `from` seconds to go.
    Countdown { from: i64 },
    /// Squaring off the papers, the goodbye still up.
    Shuffle(Card),
    /// The main program, with the flash's red band wiping across it, frame by frame.
    Wipe,
    /// The live remote: the man at the tank, outside, saying `lines`; jolted, the satellite's delay over, on the first frame; and
    /// which of the remote's pictures it is, for the hand-held's wobble.
    Remote { lines: [String; 2], jolt: bool, take: i64 },
    /// Channel 5's forecast, full screen, a picture a second.
    Forecast,
}

/// What a regular edition has besides its stories, dealt by the edition (`segment_of`): the live remote, the weather from channel
/// 5, the score; and now and then, to end on, the news from Earth.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Segment {
    Remote,
    Weather,
    Score,
}

const SEGMENTS: [Segment; 3] = [Segment::Remote, Segment::Weather, Segment::Score];

struct News {
    scenes: Scenes,
    over: Over,
    /// The tank's level, for the remote's tank.
    tank: f32,
    /// THC's feed, while the weather's on in the news on the Media Pimper's card.
    thc: Option<Box<crate::pimpcast::Feeder>>,
}

impl Paint<What> for News {
    fn paint(&mut self, what: &What, f: i64, _fps: i64, sc: &Sc) -> Rows {
        // The graphics package's size: the band, its strap, its words.
        let d = sc.t;
        let ots_top = |over: &Over| if *over == Over::Nothing { 3.0 } else { 11.0 };
        match what {
            What::Sting(words, tone) => sting(sc, words, *tone, f),
            What::Logo(words, tone) => sting(sc, words, *tone, 30),
            What::Desk { card, first, over } => {
                let mut rows = studio(sc, f == 0, false);
                News::over_desk(&mut rows, sc, over);
                ots_box(&mut rows, sc, &self.scenes, card.ots, f % 2 == 0, ots_top(over));
                band(&mut rows, sc, &card.lines, *first);
                rows
            }
            What::Countdown { from } => {
                let mut rows = studio(sc, f == 0, false);
                News::over_desk(&mut rows, sc, &Over::Premiere);
                ots_box(&mut rows, sc, &self.scenes, Ots::Urine, false, ots_top(&Over::Premiere));
                let left = (from - f).max(0);
                let lines = [t::PREMIERE_2.t().to_string(), t::COUNTDOWN.with(&[("time", &format!("{}:{:02}", left / 60, left % 60))])];
                band(&mut rows, sc, &lines, PEE);
                rows
            }
            What::Shuffle(card) => {
                let mut rows = studio(sc, false, f % 2 == 0);
                News::over_desk(&mut rows, sc, &self.over);
                ots_box(&mut rows, sc, &self.scenes, card.ots, false, ots_top(&self.over));
                band(&mut rows, sc, &card.lines, WHITE);
                rows
            }
            What::Wipe => {
                let mut px = vec![0u8; sc.w * sc.h * 4];
                // The main program, as it's shown: on the feed, its graphics in title safe.
                let mut c = Canvas { w: sc.w, h: sc.h, px: &mut px };
                match super::bumps::graphics_box(sc.w, sc.h) {
                    Some(inside) => look::draw_within(&mut c, &self.scenes.urine, inside),
                    None => look::draw(&mut c, &self.scenes.urine),
                }
                let mut rows = Rows { px: px.chunks(4).map(|p| [p[2], p[1], p[0]]).collect(), w: sc.w as i64, h: sc.h as i64 };
                // Across from the left, a third of the way a frame.
                let reach = rows.w * (f + 1) / 3;
                let tall = 9 * d;
                // Over the moon, under the HUD's meter: the number stays to be read.
                let y0 = (origin(sc).1 + (33.0 * sc.s) as i64).min(rows.h - tall);
                for y in y0..y0 + tall {
                    for x in 0..reach.min(rows.w) {
                        rows.set(x, y, if y == y0 || y == y0 + tall - 1 { INK } else { RED });
                    }
                }
                if f >= 2 {
                    rows.text(t::FLASH.t(), y0 + 2 * d, WHITE, d, None, None);
                }
                rows
            }
            What::Remote { lines, jolt, take } => {
                let mut rows = remote(sc, self.tank, *jolt && f == 0, f % 2 == 1, take * 7 + f);
                band(&mut rows, sc, lines, WHITE);
                rows
            }
            What::Forecast if super::fine::fine() && sc.w == crate::feed::SCREEN_W && sc.h == crate::feed::SCREEN_H && !super::glow::as_it_was() => {
                // On the feed, THC's own feed's screen at the same moment of its forecast, as the card on channel 5 has it: its words
                // in type, not the set's dots ten times as big.
                let thc = self.thc.get_or_insert_with(|| Box::new(crate::pimpcast::Feeder::new()));
                thc.draw(crate::pimpcast::Moment::forecast(pms_screen::now_ms() as i64, 400 + f * 1000));
                Rows { px: thc.pixels().chunks(4).map(|p| [p[2], p[1], p[0]]).collect(), w: sc.w as i64, h: sc.h as i64 }
            }
            What::Forecast => {
                // The PimpCast's own picture, past its boot: the forecast, which is always the same, its crawl going by.
                let mut px = vec![0u8; sc.w * sc.h * 4];
                crate::pimpcast::PimpCast::new().frame(PIMPCAST_BOOT + 400 + f * 1000, &mut Canvas { w: sc.w, h: sc.h, px: &mut px });
                Rows { px: px.chunks(4).map(|p| [p[2], p[1], p[0]]).collect(), w: sc.w as i64, h: sc.h as i64 }
            }
        }
    }
}

/// How long the PimpCast's boot is, before its forecast (pimpcast.rs's `BOOT`).
const PIMPCAST_BOOT: i64 = 3000;

/// A microphone, in a reporter's hand: its handle, and the red foam ball.
static MIC: LazyLock<Mesh> = LazyLock::new(|| {
    let mut m = cube([-0.03, -0.12, -0.03], [0.03, 0.08, 0.03], all(color([40, 40, 46])), false);
    m.extend(cube([-0.075, 0.08, -0.075], [0.075, 0.23, 0.075], all(color([230, 30, 40])), false));
    m
});

/// The live remote: outside the station, the reporter (the astronaut, a microphone at his visor) floating by a huge tank at the
/// real level, Earth below, the LIVE box up in the corner. Staring and nodding (`nod`) through the satellite's delay, or `jolt`ed
/// out of it. Each picture its own hand-held wobble, `take`.
fn remote(sc: &Sc, tank: f32, jolt: bool, nod: bool, take: i64) -> Rows {
    use super::bumps::{Pose as Suit, Prop, TANK, astronaut, held, sky};
    let w = super::reel::handheld(take as f32 * 1.37, 1.0);
    let cam = sc.cam(pms_draw::solid::add([0.2, 0.25, -2.75], pms_draw::solid::mul(w, 2.5)), [0.15, 0.12, 0.0], 45.0);
    let mut fr = sc.frame(sky(&cam, Some(pms_draw::solid::norm([0.15, -0.85, 0.4])), 0.95));
    let a = 1.75;
    let pose = Suit { yaw: -0.25, arms: [(a, 0.1), (0.35, 0.25)], prop: Prop::None, nod: if jolt { 0.3 } else if nod { -0.12 } else { 0.0 }, spin: (0.0, if jolt { 0.2 } else { 0.05 }), legs: Some([(0.25, -0.4), (-0.1, -0.2)]), ..Suit::default() };
    let pos = [-0.55, -0.85 + if jolt { 0.12 } else { 0.0 }, -0.2];
    let mut m = astronaut(pos, &pose);
    m.extend(super::throne::worn(&pose, pos, &[], &place(&MIC, [1.0; 3], [-0.4, 0.0, 0.0], held(a))));
    m.extend(place(&TANK, [3.2; 3], [0.0, -0.35, 0.0], [0.85, 0.1, 0.9]));
    fr.draw(&m, &cam, 0.6, &Ctx { tank: tank.clamp(0.0, 1.0), ..Ctx::default() });
    let mut rows = halved(&fr, sc);
    // LIVE, in a red box up in the corner, clear of him, at the graphics package's size.
    let d = sc.t;
    let (ox, oy) = origin(sc);
    let word = crate::lang::ptv::LIVE.t();
    let (x0, y0) = ((sc.w as i64 - ox.max(0) - 2 * d - text_width(word, d) - 4 * d).max(0), oy.max(0) + 2 * d);
    for y in y0..y0 + 9 * d {
        for x in x0..x0 + text_width(word, d) + 4 * d {
            rows.set(x, y, RED);
        }
    }
    rows.text(word, y0 + 2 * d, WHITE, d, Some(x0 + 2 * d), None);
    rows
}

impl News {
    /// What's over the desk shot, up top.
    fn over_desk(rows: &mut Rows, sc: &Sc, over: &Over) {
        let d = sc.t;
        match over {
            Over::Nothing => {}
            Over::Flash => {
                let top = top_band(rows, d, RED) - 9 * d;
                rows.text(t::FLASH.t(), top + 2 * d, WHITE, d, None, None);
            }
            Over::Premiere => {
                let top = top_band(rows, d, [16, 14, 30]) - 9 * d;
                let words = t::PREMIERE_1.t();
                chrome_text(rows, words, (rows.w - text_width(words, d)) / 2, top + 2 * d, d, [120, 20, 60], false);
            }
        }
    }
}

/// Each caption's this long, and the goodbye, the papers and the closing stinger.
const CARD_MS: i64 = 2500;
const STING_MS: i64 = 1800;

/// What a regular edition has besides its stories: a segment, and the news from Earth to end on.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(super) struct Extras {
    pub segment: Option<Segment>,
    pub meanwhile: bool,
}

/// About how long a regular edition runs, in ms: its stories are cut to fit round its segment, but two are always read.
const EDITION_MS: i64 = 27_500;

/// The segment's beats, from `at`: and where it ends.
fn segment_beats(segment: Segment, facts: &Facts, beats: &mut Vec<Beat<What>>, mut at: i64, over: &Over) -> i64 {
    let talk = |at: i64, a: &str, b: &str| Beat { at, fps: 5, frames: 2, what: What::Desk { card: card(a, b, Ots::Urine), first: WHITE, over: over.clone() } };
    let remote = |at: i64, a: &str, b: String, jolt: bool, take: i64, frames: i64| Beat { at, fps: if jolt { 5 } else { 1 }, frames, what: What::Remote { lines: [a.to_string(), b], jolt, take } };
    match segment {
        Segment::Remote => {
            // Over to the man at the tank, and the satellite's delay: he stares, nodding, then jolts and says the level. That's it.
            let level = t::REMOTE_LEVEL.with(&[("level", &facts.level.map_or(0, pct))]);
            beats.push(talk(at, t::REMOTE_1.t(), t::REMOTE_2.t()));
            at += CARD_MS;
            beats.push(remote(at, t::REMOTE_WAIT.t(), String::new(), false, 1, 2));
            at += 2000;
            beats.push(remote(at, t::REMOTE_THANKS.t(), level, true, 2, 2));
            at += CARD_MS;
            beats.push(talk(at, t::REMOTE_THAT.t(), ""));
            at += 1500;
            beats.push(remote(at, t::REMOTE_YES.t(), t::REMOTE_BACK.t().to_string(), false, 3, 1));
            at += 2000;
        }
        Segment::Weather => {
            // Channel 5's forecast, which is always the same; and the weather up there.
            beats.push(talk(at, t::WEATHER_1.t(), t::WEATHER_2.t()));
            at += CARD_MS;
            beats.push(Beat { at, fps: 1, frames: 3, what: What::Forecast });
            at += 2500;
            beats.push(talk(at, t::WEATHER_3.t(), t::WEATHER_4.t()));
            at += CARD_MS;
            beats.push(talk(at, t::WEATHER_5.t(), t::WEATHER_6.t()));
            at += CARD_MS;
        }
        Segment::Score => {
            // The crew's points, the tank's rises; the processor's, its falls.
            let (crew, processor) = facts.score.unwrap_or((0, 0));
            let verdict = match crew.cmp(&processor) {
                std::cmp::Ordering::Greater => t::SCORE_CREW_WINS.t(),
                std::cmp::Ordering::Less => t::SCORE_PROC_WINS.t(),
                std::cmp::Ordering::Equal => t::SCORE_TIE.t(),
            };
            beats.push(talk(at, t::SCORE_1.t(), &t::SCORE_CREW.with(&[("n", &crew.min(99))])));
            at += CARD_MS;
            beats.push(talk(at, &t::SCORE_PROC.with(&[("n", &processor.min(99))]), verdict));
            at += CARD_MS;
        }
    }
    at
}

/// How long a segment runs, in ms.
fn segment_ms(segment: Segment) -> i64 {
    match segment {
        Segment::Remote => CARD_MS + 2000 + CARD_MS + 1500 + 2000,
        Segment::Weather => 3 * CARD_MS + 2500,
        Segment::Score => 2 * CARD_MS,
    }
}

/// The news from Earth: how long it runs.
const MEANWHILE_MS: i64 = CARD_MS + 1500;

/// The news, as `facts` make it, with a regular edition's `extras`: its beats, and when it ends.
fn rundown_beats(facts: &Facts, edition: Edition, deal: u64, extras: Extras) -> (Vec<Beat<What>>, i64, Over) {
    let over = if edition == Edition::Premiere { Over::Premiere } else { Over::Nothing };
    let talk = |at: i64, card: Card, first: Rgb, over: &Over| Beat { at, fps: 5, frames: 2, what: What::Desk { card, first, over: over.clone() } };
    let mut beats = Vec::new();
    let (words, tone) = match edition {
        Edition::Watch => ([t::WATCH_1.t().to_string(), t::WATCH_2.t().to_string()], Tone::Special),
        _ => ([t::STING_1.t().to_string(), t::STING_2.t().to_string()], Tone::News),
    };
    beats.push(Beat { at: 0, fps: 15, frames: 18, what: What::Sting(words.clone(), tone) });
    let mut at = STING_MS;
    // The premiere's countdown says when it'll be empty.
    let told = if edition == Edition::Premiere { Facts { eta: None, ..facts.clone() } } else { facts.clone() };
    let mut cards = told.rundown(deal);
    let mut meanwhile = false;
    match edition {
        Edition::News => {
            beats.push(talk(at, card(t::SHOW.t(), t::PJ.t(), Ots::Urine), PEE, &over));
            at += CARD_MS;
            beats.push(talk(at, card(t::MOTTO_1.t(), t::MOTTO_2.t(), Ots::Urine), WHITE, &over));
            at += CARD_MS;
            // The segment, and the stories cut to fit round it, three at least; and the news from Earth to end on, in place of the
            // last story if it doesn't fit otherwise, but only if there's room.
            let fixed = at + CARD_MS + 700 + 1200 + extras.segment.map_or(0, segment_ms);
            cards.truncate((((EDITION_MS - fixed) / CARD_MS).max(3) as usize).min(5));
            let fits = |cards: &Vec<Card>| fixed + cards.len() as i64 * CARD_MS + MEANWHILE_MS <= EDITION_MS + 1500;
            if extras.meanwhile && !fits(&cards) && cards.len() > 3 {
                cards.pop();
            }
            meanwhile = extras.meanwhile && fits(&cards);
            if let Some(segment) = extras.segment {
                at = segment_beats(segment, facts, &mut beats, at, &over);
            }
        }
        Edition::Watch => {
            beats.push(talk(at, card(t::SPECIAL.t(), t::WATCH.t(), Ots::Amber), PEE, &over));
            at += CARD_MS;
            // The tank's the story; the light blinks while it's told, twice a second.
            if let Some(i) = cards.iter().position(|c| c.ots == Ots::Amber) {
                let c = cards.remove(i);
                beats.push(Beat { at, fps: 2, frames: 6, what: What::Desk { card: c, first: AMBER, over: over.clone() } });
                at += CARD_MS + 500;
            }
        }
        Edition::Premiere => {
            beats.push(talk(at, card(t::SHOW.t(), t::PJ.t(), Ots::Urine), PEE, &over));
            at += CARD_MS;
            let from = facts.eta.unwrap_or(0.0) as i64 - (at / 1000);
            let long = 2 * CARD_MS;
            beats.push(Beat { at, fps: 1, frames: long / 1000, what: What::Countdown { from } });
            at += long;
        }
    }
    for c in cards {
        beats.push(talk(at, c, WHITE, &over));
        at += CARD_MS;
    }
    if meanwhile {
        beats.push(talk(at, card(t::MEANWHILE_1.t(), t::MEANWHILE_2.t(), Ots::Urine), WHITE, &over));
        at += CARD_MS;
        beats.push(talk(at, card(t::MEANWHILE_3.t(), "", Ots::Urine), WHITE, &over));
        at += 1500;
    }
    let bye = if edition == Edition::Premiere { card(t::PREMIERE_BYE_1.t(), t::PREMIERE_BYE_2.t(), Ots::Urine) } else { card(t::BYE_1.t(), t::BYE_2.t(), Ots::Urine) };
    beats.push(talk(at, bye.clone(), WHITE, &over));
    at += CARD_MS;
    beats.push(Beat { at, fps: 5, frames: 3, what: What::Shuffle(bye) });
    at += 700;
    // The stinger again, as it came to rest.
    beats.push(Beat { at, fps: 1, frames: 1, what: What::Logo(words, tone) });
    at += 1200;
    (beats, at, over)
}

/// The cut-in: the red band wipes across the main program, and the PJ says who went.
fn flash_beats(facts: &Facts) -> (Vec<Beat<What>>, i64) {
    let level = facts.level.map(pct).unwrap_or(0);
    let now_at = t::NOW_AT.with(&[("level", &level)]);
    let rise = facts.rise.filter(|(by, ago)| *by >= 0.5 && *ago < 20 * 60).map(|(by, _)| pct(by).max(1));
    let (first, second) = match rise {
        Some(n) => (card(t::FLASH_WENT.t(), t::UP.with(&[("n", &n)]), Ots::Urine), card(now_at, t::DEVELOPING.t(), Ots::Urine)),
        None => (card(t::FLASH_WENT.t(), now_at, Ots::Urine), card(t::DEVELOPING.t(), "", Ots::Urine)),
    };
    let talk = |at: i64, card: Card| Beat { at, fps: 5, frames: 2, what: What::Desk { card, first: WHITE, over: Over::Flash } };
    (vec![Beat { at: 0, fps: 15, frames: 3, what: What::Wipe }, talk(400, first), talk(3000, second)], 5800)
}

/// A hash of `k`, for picking: the same every time.
fn deal(k: &[i64]) -> u64 {
    k.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, v| (h ^ (*v as u64)).wrapping_mul(0x0100_0000_01b3))
}

/// Seconds east of UTC that PTV's times of day are told in: none. It's space: PTV keeps the station's clock, which is UTC (the
/// ISS's own is GMT), not the PC's, wherever the PC is.
pub(super) fn offset() -> i64 {
    0
}

/// The facts as of now, the news's own and the schedule's.
fn facts_now(now: &Now) -> Facts {
    let at = super::unix();
    let step = super::FEED.lock().ok().and_then(|f| f.step).map(|(s, _)| s);
    desk(|desk| Facts::of(now, desk, step, at, offset())).unwrap_or_else(|| Facts::of(now, &EMPTY, step, at, offset()))
}

/// PTV NEWS, as `now` has it: the edition the tank calls for (TANK WATCH at 90% and over, the premiere when it's nearly flushed),
/// unless `edition` says which. It's aired: the next counts from here.
pub(crate) fn news_as(now: &Now, edition: Option<Edition>) -> Box<dyn Bump> {
    let facts = facts_now(now);
    if let Some(level) = facts.level {
        desk(|desk| desk.aired = Some((facts.at, level)));
    }
    let edition = edition.unwrap_or_else(|| facts.edition());
    let when = super::When::now();
    let (beats, end, over) = rundown_beats(&facts, edition, deal(&[facts.at / 3600]), extras_of(&facts, when.day, when.hour * 2 + i64::from(when.second >= 30 * 60)));
    // YOU ARE WATCHING along the top, from the first story, once the stinger and the opening cards have said what it is; but not
    // over the premiere's band, which has the top.
    let watching = beats.get(3).map(|b| b.at).filter(|_| edition != Edition::Premiere);
    let show = Show::new(beats, end, News { scenes: Scenes::of(now, facts.at), over, tank: super::tank_of(now), thc: None });
    Box::new(match watching {
        Some(from) => show.watching(from, crate::lang::ptv::SHOW_NEWS),
        None => show,
    })
}

pub(crate) fn news(now: &Now) -> Box<dyn Bump> {
    news_as(now, None)
}

/// A regular edition with the weather in it, for a picture of it on the feed: it, and how far into it the forecast is (ms).
#[cfg(test)]
pub(crate) fn weather_news(now: &Now) -> (Box<dyn Bump>, i64) {
    let facts = facts_now(now);
    let (beats, end, over) = rundown_beats(&facts, Edition::News, deal(&[facts.at / 3600]), Extras { segment: Some(Segment::Weather), meanwhile: false });
    let at = beats.iter().find(|b| matches!(b.what, What::Forecast)).map_or(0, |b| b.at);
    (Box::new(Show::new(beats, end, News { scenes: Scenes::of(now, facts.at), over, tank: super::tank_of(now), thc: None })), at)
}

/// The NEWS FLASH: a cut-in of six seconds, for when the tank's just gone up.
pub(crate) fn news_flash(now: &Now) -> Box<dyn Bump> {
    let facts = facts_now(now);
    let (beats, end) = flash_beats(&facts);
    Box::new(Show::new(beats, end, News { scenes: Scenes::of(now, facts.at), over: Over::Flash, tank: super::tank_of(now), thc: None }))
}

/// A regular edition's extras, the `turn`th news of `day` (two an hour): the segments dealt round, none again till all have been
/// (the score only once there's a score to tell, or it's the next), and one in two of them ending on the news from Earth.
fn extras_of(facts: &Facts, day: i64, turn: i64) -> Extras {
    let n = SEGMENTS.len();
    let mut segment = SEGMENTS[super::deal_of(n, day, turn, 20)];
    if segment == Segment::Score && facts.score.is_none() {
        segment = SEGMENTS[super::deal_of(n, day, turn + 1, 20)];
        if segment == Segment::Score {
            segment = Segment::Remote;
        }
    }
    Extras { segment: Some(segment), meanwhile: super::hash(&[day, turn, 21]).is_multiple_of(2) }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    pub(crate) fn reading(level: f32) -> super::super::Reading {
        super::super::Reading { urine: Some(level), urine_at: Some(1000), processor: Some(32), processor_at: Some(1000 - 5 * 3600), waste: Some(81.0), drinking: Some(67.0), signal: Some(true), orbit: None }
    }

    pub(crate) fn now_at(level: f32) -> Now {
        Now { online: true, reading: Some(reading(level)), checked: Some(1000), seq: 1, ..Now::default() }
    }

    /// Plays `b` to its end at `w` by `h`, 16 ms a frame: the pictures drawn, and how long it took.
    pub(crate) fn run(b: &mut dyn Bump, w: usize, h: usize) -> (usize, i64, Vec<Vec<u8>>) {
        let mut px = vec![0u8; w * h * 4];
        let (mut drawn, mut ms, mut kept) = (0, 0, Vec::new());
        while let Some(new) = b.frame(16, &mut Canvas { w, h, px: &mut px }) {
            if new {
                drawn += 1;
                kept.push(px.clone());
            }
            ms += 16;
            assert!(ms < 120_000, "it ends");
        }
        (drawn, ms, kept)
    }

    fn show(facts: &Facts, edition: Edition) -> Show<What, News> {
        show_with(facts, edition, Extras::default())
    }

    fn show_with(facts: &Facts, edition: Edition, extras: Extras) -> Show<What, News> {
        let (beats, end, over) = rundown_beats(facts, edition, 1, extras);
        let now = now_at(facts.level.unwrap_or(30.0));
        Show::new(beats, end, News { scenes: Scenes::of(&now, 1000), over, tank: facts.level.unwrap_or(30.0) / 100.0, thc: None })
    }

    #[test]
    fn a_segment_takes_the_place_of_stories_and_pays_for_its_motion() {
        let mut f = facts(36.0);
        f.went = Some((3, 11 * 3600));
        f.change = Some(4.0);
        f.score = Some((3, 5));
        let plain = run(&mut show(&f, Edition::News), 85, 48);
        for segment in SEGMENTS {
            for meanwhile in [false, true] {
                let extras = Extras { segment: Some(segment), meanwhile };
                let (beats, end, _) = rundown_beats(&f, Edition::News, 1, extras);
                let (drawn, ms, pictures) = run(&mut show_with(&f, Edition::News, extras), 85, 48);
                assert!((18_000..30_000).contains(&ms) && (ms - end).abs() < 40, "{segment:?}: {ms} ms");
                assert!(drawn < 70 && drawn <= plain.0 + 14, "{segment:?}: {drawn} pictures against {}", plain.0);
                println!("{segment:?}{}: {drawn} pictures in {ms} ms, against {} in {} ms", if meanwhile { " and the news from Earth" } else { "" }, plain.0, plain.1);
                // Three stories at least are still read.
                let stories = beats.iter().filter(|b| matches!(&b.what, What::Desk { card, .. } if card.lines[0] == t::WENT.with(&[("n", &3)]) || card.lines[0] == t::UP.with(&[("n", &4)]) || card.lines[0] == t::STOPPED_1.t())).count();
                assert!(stories >= 3, "{segment:?}: {stories}");
                assert!(pictures.iter().all(|p| p.len() == 85 * 48 * 4));
                let said = |s: &str| beats.iter().any(|b| matches!(&b.what, What::Desk { card, .. } if card.lines[0] == s));
                match segment {
                    Segment::Score => assert!(said(t::SCORE_1.t()) && beats.iter().any(|b| matches!(&b.what, What::Desk { card, .. } if card.lines[1] == t::SCORE_PROC_WINS.t()))),
                    Segment::Weather => assert!(beats.iter().any(|b| matches!(b.what, What::Forecast))),
                    Segment::Remote => assert!(beats.iter().any(|b| matches!(&b.what, What::Remote { lines, .. } if lines[1] == t::REMOTE_LEVEL.with(&[("level", &36)])))),
                }
                if meanwhile && segment == Segment::Score {
                    assert!(said(t::MEANWHILE_1.t()), "the news from Earth, where there's room");
                }
            }
        }
        // The forecast is channel 5's, past its boot: its navy panel.
        let mut news = News { scenes: Scenes::of(&now_at(36.0), 1000), over: Over::Nothing, tank: 0.36, thc: None };
        let forecast = news.paint(&What::Forecast, 1, 1, &Sc::new(64, 48));
        assert!(forecast.px.iter().filter(|c| **c == [8, 16, 96]).count() > 300);
        // Each edition of the day its segment, dealt round: none again till all three have been.
        let dealt: Vec<Segment> = (0..6).filter_map(|turn| extras_of(&f, 20_000, turn).segment).collect();
        for round in dealt.chunks(3) {
            assert!(SEGMENTS.iter().all(|s| round.contains(s)), "{dealt:?}");
        }
        // No score to tell: another segment.
        assert!((0..12).all(|turn| extras_of(&Facts { score: None, ..f.clone() }, 20_000, turn).segment != Some(Segment::Score)));
    }

    #[test]
    fn the_desk_knows_the_nights_last_rise_and_the_falls() {
        let mut desk = Desk::default();
        // 23:00 GMT a rise; 10:00 another, by day; and the processor's falls.
        for (at, level) in [(22 * 3600, 20.0), (23 * 3600, 24.0), (34 * 3600, 25.0), (35 * 3600, 27.0), (36 * 3600, 26.0), (37 * 3600, 25.0)] {
            desk.hear(at, level, Some(32));
        }
        assert_eq!(desk.night_rise(38 * 3600), Some((23 * 3600, 4.0)), "the night's, not the day's");
        assert_eq!(desk.night_rise(23 * 3600 - 1), None);
        assert_eq!(desk.falls.len(), 2);
        let f = Facts::of(&now_at(25.0), &desk, None, 38 * 3600, 0);
        assert_eq!(f.score, Some((2, 2)), "since 26:00, twelve hours back: two rises and two falls");
    }

    fn facts(level: f32) -> Facts {
        Facts::of(&now_at(level), &Desk::default(), None, 1000, 0)
    }

    /// `a` and `b` played side by side at `w` by `h`: how many pictures each sends, and whether they were ever different below the
    /// top `rows` of the picture.
    pub(crate) fn side_by_side(a: &mut dyn Bump, b: &mut dyn Bump, (w, h): (usize, usize), rows: usize) -> (usize, usize, bool) {
        let (mut pa, mut pb) = (vec![0u8; w * h * 4], vec![0u8; w * h * 4]);
        let (mut na, mut nb, mut below) = (0, 0, false);
        loop {
            let (da, db) = (a.frame(16, &mut Canvas { w, h, px: &mut pa }), b.frame(16, &mut Canvas { w, h, px: &mut pb }));
            match (da, db) {
                (Some(da), Some(db)) => {
                    na += usize::from(da);
                    nb += usize::from(db);
                    below |= pa[rows * w * 4..] != pb[rows * w * 4..];
                }
                _ => return (na, nb, below || da.is_some() != db.is_some()),
            }
        }
    }

    #[test]
    fn you_are_watching_comes_along_the_top_for_a_dozen_pictures() {
        for edition in [Edition::News, Edition::Watch] {
            let f = facts(if edition == Edition::Watch { 94.0 } else { 36.0 });
            for (w, h) in [(85, 48), (170, 96)] {
                let d = Sc::new(w, h).dot as usize;
                let (with, without, below) = side_by_side(&mut show(&f, edition).watching(6_800, crate::lang::ptv::SHOW_NEWS), &mut show(&f, edition), (w, h), 9 * d);
                assert!(!below, "{edition:?} {w}x{h}: along the top only");
                assert!(with > without && with <= without + 14, "{edition:?} {w}x{h}: {with} against {without}");
            }
        }
    }

    /// Every caption, filled in with the widest it can be, in every language.
    pub(crate) fn every_caption() -> Vec<(String, usize)> {
        let mut out = Vec::new();
        for lang in 0..crate::lang::LANGUAGES.len() {
            for id in t::all() {
                let big = ["STING_1", "STING_2", "WATCH_1", "WATCH_2", "METAL_2"].contains(&id.key().to_uppercase().as_str());
                // {time} is a time of day, a countdown, or how long: the widest of each.
                let time = match id.key().to_ascii_lowercase().as_str() {
                    "since" | "eta_2" => "23:59".to_string(),
                    "countdown" => "29:59".to_string(),
                    _ => crate::lang::fill(t::HOURS.of(lang), &[("n", &999)]),
                };
                out.push((crate::lang::fill(id.of(lang), &[("n", &99), ("level", &100), ("time", &time)]), if big { 8 } else { 16 }));
            }
        }
        out
    }

    #[test]
    fn every_caption_fits_and_has_its_letters() {
        for (text, most) in every_caption() {
            assert!(text.chars().count() <= most, "{text:?} is over {most}");
            for ch in text.chars().filter(|c| *c != ' ') {
                assert_ne!(glyph(ch), [0; 5], "{text:?}: {ch}");
            }
        }
        // And the widest spans of time, as said.
        assert!(span(99 * 3600).chars().count() <= 7, "{}", span(99 * 3600));
    }

    #[test]
    fn the_desk_counts_visits_not_the_drains_wobble() {
        let mut desk = Desk::default();
        for (i, level) in [20.0, 21.0, 21.0, 23.0, 24.0].into_iter().enumerate() {
            desk.hear(i as i64 * 600, level, Some(32));
        }
        assert_eq!(desk.rises.len(), 3, "three visits");
        // Draining: 46, 47, 46 is the processor; 34 to 65 is a transfer, and counts.
        for (i, level) in [46.0, 47.0, 46.0, 45.0, 65.0].into_iter().enumerate() {
            desk.hear(3000 + i as i64 * 300, level, Some(DISTILLING));
        }
        assert_eq!(desk.rises.len(), 5, "{:?}", desk.rises);
        // Not long enough to say since when; then since it began; then since the last news.
        assert_eq!(Desk { began: Some(0), ..Desk::default() }.since(600), None);
        assert_eq!(desk.since(4 * 3600), Some(0));
        desk.aired = Some((3600, 30.0));
        assert_eq!(desk.since(4 * 3600), Some(3600));
        assert_eq!(desk.since(3600 + 60), Some(0), "the last news only just now: further back");
        let now = Now { flushed: None, ..now_at(36.0) };
        let f = Facts::of(&now, &desk, None, 4 * 3600, 3600);
        assert_eq!(f.went, Some((1, 3600)), "one since the last news: the transfer");
        assert_eq!(f.change, Some(6.0));
    }

    #[test]
    fn the_stories_come_of_the_readings() {
        let mut f = facts(36.0);
        f.went = Some((3, 11 * 3600));
        f.change = Some(4.0);
        let cards = f.rundown(0);
        assert_eq!(cards[0].lines, [t::WENT.with(&[("n", &3)]), t::SINCE.with(&[("time", &"11:00")])]);
        assert_eq!(cards[1].lines, [t::UP.with(&[("n", &4)]), t::NOW_AT.with(&[("level", &36)])]);
        assert_eq!(cards[2].lines, [t::STOPPED_1.t().to_string(), t::STOPPED_2.with(&[("time", &t::HOURS.with(&[("n", &5)]))])], "on standby five hours");
        assert!((4..=5).contains(&cards.len()));
        assert!(cards.iter().any(|c| c.ots == Ots::Water || c.ots == Ots::Waste), "and the other water");
        // Full: the tank first, with the amber light; and it's TANK WATCH.
        let full = facts(94.0);
        assert_eq!((full.rundown(0)[0].ots, full.edition()), (Ots::Amber, Edition::Watch));
        // Draining, nearly empty: the premiere, and when.
        let draining = Facts { eta: Some(600.0), at: 16 * 3600, ..facts(8.0) };
        assert_eq!(draining.edition(), Edition::Premiere);
        assert!(draining.rundown(0).iter().any(|c| c.lines[1] == t::ETA_2.with(&[("time", &"16:10")])));
        // Lost: that's the news.
        let lost = Facts { lost: true, ..facts(50.0) };
        assert_eq!(lost.rundown(0)[0].lines[0], t::LOST_1.t());
        assert_eq!(lost.edition(), Edition::News);
        // Nothing known: no news, which is good news.
        let none = Facts::of(&Now { online: true, ..Now::default() }, &Desk::default(), None, 0, 0);
        assert_eq!(none.rundown(0)[0].lines[0], t::QUIET_1.t());
        assert_eq!(clock(0, 3600), "01:00");
    }

    #[test]
    fn each_edition_ends_and_holds_still_between_captions() {
        let mut premiere = facts(8.0);
        premiere.eta = Some(1000.0);
        for (f, edition) in [(facts(36.0), Edition::News), (facts(94.0), Edition::Watch), (premiere, Edition::Premiere)] {
            let mut s = show(&f, edition);
            let (drawn, ms, _) = run(&mut s, 85, 48);
            assert!((18_000..30_000).contains(&ms), "{edition:?}: {ms} ms");
            // The stinger's 18, and two a caption or so: far fewer than 15 a second.
            assert!(drawn < 70 && drawn > 25, "{edition:?}: {drawn} pictures in {ms} ms");
        }
        let (beats, end) = flash_beats(&Facts { rise: Some((2.0, 60)), ..facts(38.0) });
        let mut flash = Show::new(beats, end, News { scenes: Scenes::of(&now_at(38.0), 1000), over: Over::Flash, tank: 0.38, thc: None });
        let (drawn, ms, _) = run(&mut flash, 85, 48);
        assert!((5000..7000).contains(&ms) && drawn <= 12, "{drawn} in {ms}");
    }

    #[test]
    fn it_draws_at_every_size() {
        let mut premiere = facts(8.0);
        premiere.eta = Some(1000.0);
        for (w, h) in [(85, 48), (107, 60), (128, 72), (170, 96), (64, 48), (3, 2)] {
            for (f, edition) in [(facts(36.0), Edition::News), (facts(94.0), Edition::Watch), (premiere.clone(), Edition::Premiere)] {
                let mut s = show(&f, edition);
                let (_, _, pictures) = run(&mut s, w, h);
                assert!(pictures.iter().all(|p| p.len() == w * h * 4));
            }
        }
        // The desk: the PJ's hair is pee yellow, her blazer teal, and the box over her shoulder has the tank's meter in it, pee to
        // its level.
        let mut s = show(&facts(60.0), Edition::News);
        let (_, _, pictures) = run(&mut s, 170, 96);
        let desk = &pictures[20];
        let has = |c: Rgb| desk.chunks(4).any(|p| [p[2], p[1], p[0]] == c);
        assert!(has(PEE) && has(WHITE), "the meter, the words");
        assert!(desk.chunks(4).any(|p| p[2] < 60 && p[1] > 100 && p[0] > 100), "her blazer");
        assert!(desk.chunks(4).filter(|p| p[2] > 150 && p[1] > 110 && p[0] < 60).count() > 100, "her hair");
    }
}
