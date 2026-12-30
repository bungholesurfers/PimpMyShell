//! The Laboratory: the channel's own house, and the oldest. Everything of theirs is a laboratory's: dye, drops, test paper, glass, a lamp. They
//! have seven colors, which are the ones test paper goes from pH 1 to pH 7, and what they never do is show them out of that order.
//!
//! Six idents, in the four turns there are: every play of a song has the first two, and then either glass and split light or rays and paper.
//!
//! - stripes: the seven dyes come round a corner together, swell until they're all there is, and go on round it;
//! - titration: a drop falls, and the picture goes down the scale to pH 1, which is where it stays;
//! - glass: the name in candy, a lamp behind it, and the next video on the other side of its drop;
//! - rays: the name black on black, until the lamp behind it finds the drop, and the light comes through in every dye there is;
//! - paper: cut out and slapped down by somebody with twelve pictures a second to do it in;
//! - split light: two shadows on a wall, a dye each, who touch.
//!
//! In each, one thing's another way round every time, two are a little off, one never changes, and one time in twelve it goes wrong. Louder is
//! redder: in the mark's drop, in the stripes round a corner of every video, and in what a song's title soaks up.

use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::rc::Rc;

use super::super::house::{Air, House, Lines, Mark, Span, curved, dyed};
use super::super::look::{CREAM, DROP, DYES, FIGURE, INK, LABEL, LOUD, RED, WHITE, WIDE, dye, fitted, logo, pulled, wrapped};
use crate::feed::motion::ease::{chance, frames, hop, lerp, off, out, past, rung, smooth, span, sprung, thrown, wiggle};
use crate::feed::motion::ink::{Card, Eye, Path, Place, put, turned};
use crate::feed::motion::letters::{Set, Word, word};
use crate::feed::motion::relief::{Finish, Relief};
use crate::feed::motion::sheet::Sheet;
use crate::feed::motion::{How, Paint, Stage, along, faint, light, lit};
use crate::feed::pic::{Rgb, mix};
use crate::feed::safe;
use crate::feed::shape::{Map, P};
use crate::lang::ph1 as t;

/// How long before the cut every one of them begins, in seconds.
const BEFORE: f32 = 1.1;
/// How often one goes wrong.
const WRONG: f32 = 1.0 / 12.0;

/// Where words may be, in units: left, top, right and bottom.
const SAFE: [f32; 4] = [64.0, 48.0, 576.0, 432.0];
/// The name in the corner: how tall its capitals are, and where its top left is.
const BUG_CAP: f32 = 28.0;
/// How far its shadow falls, to the left and down: the foot of that is where the mark ends.
const BUG_FALLS: P = (2.6, 3.2);
const BUG: P = (SAFE[2] - WIDE * BUG_CAP, SAFE[3] - BUG_FALLS.1 - 1.36 * BUG_CAP);
/// How wide the scale is, down the right of the picture and on to its edge: as wide as has its figures where words may be.
const SCALE: f32 = 104.0;

/// What of the play's own decides what: never two by the same.
mod by {
    pub const PAIR: u32 = 40;
    pub const MOTTO: u32 = 41;
    pub const RAYS: u32 = 50;
    pub const STRIPES: u32 = 60;
    pub const TITRATION: u32 = 70;
    pub const GLASS: u32 = 80;
    pub const PAPER: u32 = 90;
    pub const SPLIT: u32 = 100;
    pub const CREDITS: u32 = 110;
    pub const FACT: u32 = 120;
    pub const TREAT: u32 = 130;
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Ident {
    Stripes,
    Titration,
    Glass,
    Paper,
    Rays,
    Split,
}

impl Ident {
    /// The `n`th of a play's four.
    fn of(seed: u32, n: usize) -> Ident {
        let new = chance(seed, by::PAIR) < 0.5;
        match (n % 4, new) {
            (0, _) => Ident::Stripes,
            (1, _) => Ident::Titration,
            (2, true) => Ident::Rays,
            (2, false) => Ident::Glass,
            (_, true) => Ident::Paper,
            (_, false) => Ident::Split,
        }
    }

    fn span(self) -> Span {
        let (after, covers) = match self {
            Ident::Stripes => (2.0, (-0.30, 0.80)),
            Ident::Titration => (2.0, (-0.56, 1.18)),
            Ident::Glass => (2.0, (-0.86, 1.52)),
            Ident::Paper => (2.0, (-0.56, 1.24)),
            Ident::Rays => (2.4, (-0.52, 1.86)),
            Ident::Split => (2.4, (-0.66, 1.70)),
        };
        Span { before: BEFORE, after, covers }
    }
}

/// What takes a while to make, and is kept from one time to the next; and which play it's on, for `ident` to go by, which isn't told.
#[derive(Default)]
pub(in super::super) struct Laboratory {
    seed: u32,
    candy: Option<Candy>,
    /// The wall two shadows are on.
    wall: Kept,
    shade: Shade,
    /// The stripes once they're all there is, and the dyes once they've met: of which play.
    still: Still,
    crab: Option<Sheet>,
    /// The last picture of the paper one that was all there was to see, and which that was: of which play, and how far in.
    held: (Kept, Option<(u32, u32)>),
    lamplit: Lamplit,
    /// The picture under an ident, for as much of it as that's leaving.
    under: Vec<u8>,
    titled: Option<Titled>,
    told: Option<Told>,
}

pub(in super::super) fn new() -> Laboratory {
    Laboratory::default()
}

/// The dye `k` of the way down the scale: red at 0, violet at 1.
fn down(k: f32) -> Rgb {
    dye(1.0 - k)
}

impl House for Laboratory {
    fn begin(&mut self, seed: u32) {
        self.seed = seed;
    }

    fn ident(&self, n: usize) -> Span {
        Ident::of(self.seed, n).span()
    }

    fn lay(&mut self, s: &mut Stage, n: usize, t: f32, air: &Air) {
        self.seed = air.seed;
        let ident = Ident::of(air.seed, n);
        let at = t + BEFORE;
        if !(0.0..BEFORE + ident.span().after).contains(&at) {
            return;
        }
        // The motto's on one of a play's four, whichever that is.
        let motto = !s.small() && (air.chance(by::MOTTO) * 4.0) as usize == n % 4;
        // A play has only the one of these two, and what each keeps is megabytes.
        match ident {
            Ident::Glass => self.lamplit = Lamplit::default(),
            Ident::Rays => self.candy = None,
            _ => {}
        }
        match ident {
            Ident::Stripes => stripes(s, &mut self.still, at, motto, air),
            Ident::Titration => titration(s, at, motto, air),
            Ident::Glass => glass(s, &mut self.candy, at, motto, air),
            Ident::Paper => {
                // Twelve pictures a second: each is made once, and stays until the next.
                let step = (at * 12.0 + 0.01).floor();
                let whole = ident.span().covered(step / 12.0 - BEFORE) && ident.span().covered(t);
                let which = Some((air.seed, step as u32));
                let (kept, of) = &mut self.held;
                if whole && *of == which && kept.shown(s) {
                    return;
                }
                paper(s, &mut self.crab, step / 12.0, motto, air);
                if whole {
                    kept.keep(s);
                    *of = which;
                }
            }
            Ident::Rays => rays(s, &mut self.lamplit, at, motto, air),
            Ident::Split => split(s, (&mut self.wall, &mut self.shade), &mut self.still, &mut self.under, at, motto, air),
        }
    }

    fn treat(&mut self, s: &mut Stage, air: &Air) {
        self.seed = air.seed;
        stripes_round(s, air);
    }

    fn credits(&mut self, s: &mut Stage, lines: &Lines, t: f32, left: f32, air: &Air) {
        credits(s, &mut self.titled, lines, t, left, air);
    }

    fn fact(&mut self, s: &mut Stage, text: &str, t: f32, left: f32, air: &Air) {
        fact(s, &mut self.told, text, t, left, air);
    }

    fn bug(&mut self, s: &mut Stage, much: f32, air: &Air) {
        bug(s, much, air);
    }

    fn paused(&mut self, s: &mut Stage, text: &str, _air: &Air) {
        paused(s, text);
    }

    fn mark(&self) -> Mark {
        Mark { ink: RED, paper: CREAM, cast: &LOUD }
    }
}

/// One of those, and which ident of which play it's in.
type Still = (Kept, Option<(Ident, u32)>);

/// A picture that's the same more than once: made for the first time, and put down for the rest.
#[derive(Default)]
struct Kept {
    size: (usize, usize),
    px: Vec<u8>,
}

impl Kept {
    fn put(&mut self, s: &mut Stage, paint: Paint) {
        if !self.shown(s) {
            s.ground(paint);
            self.keep(s);
        }
    }

    /// Puts it down, if there's one, of this size.
    fn shown(&self, s: &mut Stage) -> bool {
        let fits = self.size == (s.w, s.h) && self.px.len() == s.pixels().len();
        if fits {
            s.pixels_mut().copy_from_slice(&self.px);
        }
        fits
    }

    fn keep(&mut self, s: &Stage) {
        self.size = (s.w, s.h);
        self.px.clear();
        self.px.extend_from_slice(s.pixels());
    }
}

/// How much of a lamp's light there is on a wall, from right before it to the corners.
const FALLS: [(f32, f32); 3] = [(0.0, 1.0), (0.45, 0.96), (1.0, 0.76)];

/// A lamp's light on what's flat and all one color: how much of it each pixel gets.
#[derive(Default)]
struct Shade {
    size: (usize, usize),
    much: Vec<[u8; 4]>,
}

impl Shade {
    /// The next `rows` of it that are still to be made, for no picture to wait long for all of them.
    fn more(&mut self, s: &Stage, rows: usize) {
        if self.size != (s.w, s.h) {
            self.size = (s.w, s.h);
            self.much.clear();
        }
        let ((mx, my), k) = (s.middle(), s.k);
        let from = self.much.len() / s.w.max(1);
        for y in from..(from + rows).min(s.h) {
            self.much.extend((0..s.w).map(|x| {
                let far = (((x as f32 + 0.5) / k - mx).hypot((y as f32 + 0.5) / k - my) / 470.0).min(1.0);
                let two = if far < FALLS[1].0 { [FALLS[0], FALLS[1]] } else { [FALLS[1], FALLS[2]] };
                // Less than a step of it more or less by the pixel, for its steps not to show.
                let v = lerp(two[0].1, two[1].1, (far - two[0].0) / (two[1].0 - two[0].0)) * 255.0 + chance(x as u32, y as u32);
                let v = v as u8;
                [v, v, v, 255]
            }));
        }
    }

    fn fall(&mut self, s: &mut Stage) {
        self.more(s, s.h);
        for (p, k) in s.pixels_mut().iter_mut().zip(self.much.as_flattened()) {
            *p = ((u16::from(*p) * u16::from(*k) + 255) >> 8) as u8;
        }
    }
}

/// All of the picture, and a little past it.
fn everything(s: &Stage) -> Path {
    Path::rect(-5.0, -5.0, s.wide() + 10.0, 490.0)
}

/// The motto, on a strip of its own, `k` of it there.
fn motto(s: &mut Stage, (x, y): P, k: f32, strip: Rgb, ink: Rgb) {
    if s.small() || k <= 0.0 {
        return;
    }
    let w = word(&LABEL, t::MOTTO.t(), 0.34);
    let cap = 15.0;
    let wide = w.wide * cap + 36.0;
    let left = x - wide / 2.0;
    s.fill(&Path::rect(left, y, wide * k, 32.0), &Map::ID, strip);
    let shown = w.letters.iter().filter(|l| (l.x * cap + 18.0) / wide < k * 1.04 - 0.02);
    for l in shown {
        s.fill(&l.path, &put(left + 18.0 + l.x * cap, y + 8.5, cap, 0.0), ink);
    }
}

/// Which way round a run of points goes: clockwise is more than 0.
fn area(run: &[P]) -> f32 {
    (0..run.len()).map(|i| (run[i], run[(i + 1) % run.len()])).map(|(a, b)| a.0 * b.1 - b.0 * a.1).sum()
}

/// Shapes that overlap, as the one they make together: all of them the same way round.
fn joined(parts: Vec<Path>) -> Path {
    Path {
        runs: parts
            .into_iter()
            .flat_map(|p| p.runs)
            .map(|mut run| {
                if area(&run) < 0.0 {
                    run.reverse();
                }
                run
            })
            .collect(),
    }
}

/// `path`, cut out of what it's joined to.
fn cut_from(outer: Path, path: Path) -> Path {
    let mut out = joined(vec![outer]);
    out.runs.extend(joined(vec![path]).runs.into_iter().map(|run| run.into_iter().rev().collect()));
    out
}

// --- Stripes ----------------------------------------------------------------------------------------------------------------------------

/// Where they come round: a corner, or the middle of an edge. How it's got from the one it's drawn for (the bottom left corner, or the bottom).
fn round_from(s: &Stage, which: usize) -> (Map, P, f32, bool) {
    let (w, (mx, my)) = (s.wide(), s.middle());
    let across = Map([-1.0, 0.0, w, 0.0, 1.0, 0.0]);
    let over = Map([1.0, 0.0, 0.0, 0.0, -1.0, 480.0]);
    if which < 4 {
        let m = if which & 1 == 1 { across } else { Map::ID };
        let m = if which & 2 == 2 { m.then(over) } else { m };
        return (m, (-30.0, 516.0), (w + 30.0).hypot(516.0), false);
    }
    let side = Map([0.0, -1.0, 480.0, 1.0, 0.0, my - mx]);
    let (m, far) = match which {
        4 => (Map::ID, mx.hypot(506.0)),
        5 => (over, mx.hypot(506.0)),
        6 => (side, (w + 26.0).hypot(my)),
        _ => (side.then(across), (w + 26.0).hypot(my)),
    };
    (m, (mx, 506.0), far, true)
}

fn stripes(s: &mut Stage, (still, of): &mut Still, at: f32, says: bool, air: &Air) {
    let (turned, from_at, far, edge) = round_from(s, (air.chance(by::STRIPES) * 8.0) as usize);
    // One of them's wider than the rest, up to three times; and one time in twelve, one's nine frames late, and there's no room left for it.
    let (broad, times) = ((air.chance(by::STRIPES + 1) * 7.0) as usize, 1.0 + 2.0 * air.chance(by::STRIPES + 2).powi(2));
    let late = (air.chance(by::STRIPES + 3) < WRONG).then_some(1 + (air.chance(by::STRIPES + 4) * 5.0) as usize);
    let bend = lerp(180.0, 300.0, air.chance(by::STRIPES + 5));
    let share = |i: usize| if i == broad { times } else { 1.0 };
    // Wide enough, all seven, to reach the far corner.
    let full = far / (5.94 + times);
    let (began, swept) = if edge { (-PI * 1.04, PI * 1.08) } else { (-PI * 0.56, PI * 0.60) };
    let ends = |i: usize| {
        let n = i as f32;
        // The inside ones have less far to go, and get there first.
        let (go, leave) = (at - n * frames(1.6) - if late == Some(i) { frames(9.0) } else { 0.0 }, at - 1.90 - (6.0 - n) * frames(1.8));
        (smooth(span(go, 0.0, if late == Some(i) { 0.5 } else { 0.62 })).powf(0.8), off(span(leave, 0.0, 0.52)))
    };
    // From when the last of them's all there until the first is off again, they're the same.
    let stay = at >= if late.is_some() { 1.6 } else { 0.90 } && at <= 1.90;
    let which = Some((Ident::Stripes, air.seed));
    let there = stay && *of == which && still.shown(s);
    if !there && Ident::Stripes.span().covered(at - BEFORE) {
        // For what shows where two of them meet to be one of theirs.
        s.ground(DYES[4]);
    }
    let (mut edges, mut shine) = (Path::default(), 1.0f32);
    for (i, dye) in DYES.into_iter().enumerate().filter(|_| !there) {
        let n = i as f32;
        let (head, tail) = ends(i);
        if head <= 0.0 || tail >= 1.0 {
            continue;
        }
        let leave = at - 1.90 - (6.0 - n) * frames(1.8);
        // Thin at first, with the video between them; then they swell till they touch.
        let swell = past(span(at, 0.30 + n * 0.018, 0.42), 1.1).max(0.0) * (1.0 - smooth(span(leave, 0.05, 0.4)) * 0.75);
        let wide = lerp(15.0, full * share(i) + 1.0, swell);
        let middle = (0..i).map(share).sum::<f32>() * full + share(i) * full / 2.0;
        let r = lerp(bend + n * 34.0, middle, smooth(span(at, 0.18, 0.5)));
        let (from, to) = (began + tail * swept, began + head * swept);
        // The late one shoves all that are further out along as it comes: there's as much more room between them behind its front as it's wide.
        let shoved = |a: f32| late.filter(|l| *l <= i && at < 1.6).map_or(0.0, |l| {
            let front = began + ends(l).0 * swept * 1.08;
            let there = past(span(front - a, 0.0, 0.42), 2.6);
            (1.0 - there) * full * share(l) * smooth(span(at, 0.18, 0.3)) * if l == i { 0.5 } else { 1.0 }
        });
        let thin = |a: f32| if late == Some(i) && at < 1.6 { shoved(a) } else { 0.0 };
        let steps = if s.small() { 24 } else { 56 };
        let line = |r: &dyn Fn(f32) -> f32| -> Vec<P> { (0..=steps).map(|k| lerp(from, to, k as f32 / steps as f32)).map(|a| (a, r(a).max(0.0))).map(|(a, r)| (from_at.0 + a.cos() * r, from_at.1 + a.sin() * r)).collect() };
        // The last reaches all the way out, however it's been shoved.
        let outer = |a: f32| if i == 6 && swell > 0.9 { (r + wide / 2.0).max(far + 8.0) } else { r + wide / 2.0 - shoved(a) + 0.4 - if late == Some(i) { thin(a) } else { 0.0 } };
        // The first has nothing inside it to leave room for.
        let shut = if i == 0 { 1.0 - smooth(span(at, 0.36, 0.18)) } else { 1.0 };
        let inner = |a: f32| ((r - wide / 2.0 - shoved(a) + if late == Some(i) { thin(a) } else { 0.0 }) * shut).min(outer(a));
        let mut run = line(&outer);
        run.extend(line(&inner).into_iter().rev());
        s.fill(&Path::of(run), &turned, dye);
        // Each has a lit edge, as tape has: all of them at once, when they're all down.
        if !s.small() && swell > 0.5 {
            let mut run = line(&|a| outer(a) - 1.0);
            run.extend(line(&|a| (outer(a) - 4.0).max(inner(a))).into_iter().rev());
            edges = edges.and(Path::of(run));
            shine = shine.min((swell - 0.5) * 2.0);
        }
    }
    if !edges.runs.is_empty() {
        s.fill(&edges, &turned, faint(WHITE, 0.20 * shine.min(1.0) * smooth(span(at, 0.72, 0.14))));
    }
    if stay && !there {
        still.keep(s);
        *of = which;
    }
    // The name, a letter at a time, each dropped onto the stripes and pulling them out behind it.
    let cap = if s.small() { 202.0 } else { 188.0 };
    let (mx, my) = (s.wide() / 2.0 + 8.0, 236.0);
    let left = mx - WIDE * cap / 2.0;
    let on = |i: usize, t: f32| t - 0.72 - i as f32 * frames(3.4);
    let leaving = |i: usize, t: f32| off(span(t - 1.86, i as f32 * frames(2.0), 0.42));
    // Which way things go from it: with its own way round, and none of where it is.
    let way = |x: f32, y: f32| (turned.0[0] * x + turned.0[1] * y, turned.0[3] * x + turned.0[4] * y);
    let flipped = turned.0[0] * turned.0[4] - turned.0[1] * turned.0[3] < 0.0;
    let place = |i: usize| {
        move |t: f32| {
            let on = on(i, t);
            let gone = leaving(i, t);
            let size = lerp(2.3, 1.0, thrown(span(on, 0.0, frames(6.0)))) * (1.0 + 0.05 * rung(on - frames(4.0), 3.0, 7.0));
            let c = (left + (0.40 + i as f32 * 0.80) * cap, my);
            let (go, about) = (way(gone * 620.0, gone * gone * 340.0), way(0.0, 260.0));
            Map([cap, 0.0, left, 0.0, cap, my - cap * 0.56]).then(Map::scale(size, size).about(c)).then(Map::shift(go.0, go.1)).then(Map::turn(gone * if flipped { -0.7 } else { 0.7 }).about((c.0 + about.0, c.1 + about.1)))
        }
    };
    let here: Vec<(usize, &Path)> = logo().letters.iter().enumerate().filter(|(i, _)| on(*i, at) >= 0.0 && leaving(*i, at) < 1.0).collect();
    // What they pull out of the stripes, all of them before any letter, the longest first: a shade down of what it's over, and ink.
    let (dx, dy) = if edge { way(-0.42, 1.12) } else { way(-1.0, 1.0) };
    let (mut long, mut ink, mut near) = (Path::default(), Path::default(), Path::default());
    for (i, letter) in &here {
        let far = 86.0 * past(span(on(*i, at), frames(4.0), 0.34), 2.2) * (1.0 - smooth(leaving(*i, at) * 6.0));
        if far > 0.5 {
            let still = letter.moved(&place(*i)(at));
            long = long.and(pulled(&still, far * 1.8 * dx, far * 1.8 * dy));
            ink = ink.and(pulled(&still, far * dx, far * dy));
            near = near.and(pulled(&still, far * 0.26 * dx, far * 0.26 * dy));
        }
    }
    s.fill(&long, &Map::ID, faint(INK, 0.24));
    s.fill(&ink, &Map::ID, INK);
    s.fill(&near, &Map::ID, lit(RED, 0.05));
    for (i, letter) in here {
        s.moving(letter, at, place(i), WHITE);
    }
    if says {
        let shown = smooth(span(at, 1.12, 0.26)) * (1.0 - smooth(span(at, 1.82, 0.16)));
        motto(s, (mx + 62.0, my + 0.44 * cap + 54.0), shown, WHITE, INK);
    }
}

// --- Titration --------------------------------------------------------------------------------------------------------------------------

/// A splash of dye: round, with `fingers` where it was thrown furthest, as wide as `r`. `who` says which one.
fn splash((x, y): P, r: f32, rough: f32, fingers: f32, who: u32) -> Path {
    const N: usize = 192;
    let of = |i: usize| {
        let a = i as f32 / N as f32 * TAU;
        let mut k = 1.0;
        for (n, share) in [(3.0f32, 0.30f32), (5.0, 0.26), (8.0, 0.22), (13.0, 0.20)] {
            k += rough * share * (a * n + chance(who, n as u32) * TAU).sin();
        }
        // Fingers: a few places much further out than the rest.
        let finger = ((a * fingers + chance(who, 90) * TAU).sin() * 0.5 + 0.5).powi(8) * (0.4 + 0.9 * chance(who, 100 + (i as f32 * fingers / N as f32) as u32));
        k += rough * finger * 1.3;
        (x + a.cos() * r * k, y + a.sin() * r * k)
    };
    Path::of((0..N).map(of).collect())
}

fn titration(s: &mut Stage, at: f32, says: bool, air: &Air) {
    let (mx, my) = s.middle();
    let (hit, kick) = (0.30, air.cue.kick);
    let small = s.small();
    // What it is to begin with, from pH 7 down to 2; and how big a drop does it, and how that splashes.
    let first = 1 + (air.chance(by::TITRATION) * 6.0) as usize;
    let (tall, fingers) = (lerp(150.0, 210.0, air.chance(by::TITRATION + 2)), 3.0 + (air.chance(by::TITRATION + 3) * 7.0).floor());
    let second = air.chance(by::TITRATION + 4) < WRONG;
    // What's left of the picture beside the scale has the name in the middle of it: of as much of that as any TV shows.
    let across = if small { 66.0 } else { SCALE };
    let mid = (s.wide() - across + if small { 0.0 } else { safe::action(640, 480).x as f32 }) / 2.0;
    let falls = |s: &mut Stage, x: f32, from: f32, to: f32, c: Rgb| {
        let place = |t: f32| {
            let k = span(t, from, to - from);
            let y = lerp(-70.0, my, k.powf(1.6));
            Map([tall * (1.0 - 0.25 * k), 0.0, x - DROP.0 * tall * (1.0 - 0.25 * k), 0.0, tall * (1.0 + 0.7 * k), y - DROP.1 * tall * (1.0 + 0.7 * k)])
        };
        s.moving(&logo().drop, at, place, c);
    };
    // Down it comes: longer the faster it goes. And one time in twelve there's another behind it, which stops, and waits for it to be done.
    let hangs = |s: &mut Stage| {
        let (x, drop) = (mid + 190.0, span(at, 1.36, 0.20));
        let y = lerp(-90.0, 58.0, past(span(at, 0.10, 0.22), 1.6)) + wiggle(77, at, 9.0) * 1.6 * (1.0 - drop);
        let m = |t: f32| {
            let k = span(t, 1.36, 0.20);
            Map([tall * 0.62, 0.0, x - DROP.0 * tall * 0.62, 0.0, tall * (0.62 + 0.5 * k), y + 420.0 * k * k - DROP.1 * tall * 0.62])
        };
        if drop < 1.0 {
            s.fill(&logo().drop, &m(at).then(Map::shift(6.0, 7.0)), faint(INK, 0.22));
            s.moving(&logo().drop, at, m, DYES[first]);
        }
    };
    if at < hit {
        falls(s, mid, 0.0, hit, DYES[first]);
        if second {
            hangs(s);
        }
        return;
    }
    // Each color's spread, quicker and quicker, over the one before: as many as it's got to go, the last of them red.
    let far = (s.wide() - mid + 20.0).hypot(my + 40.0);
    let begins = |i: usize| hit + [0.0, 0.17, 0.32, 0.45, 0.56, 0.65, 0.74][i] * lerp(1.7, 1.0, (first as f32 - 1.0) / 5.0);
    let leave = span(at, 2.32, 0.62);
    let mut on = 0;
    if leave <= 0.0 {
        for i in 0..=first {
            let since = at - begins(i);
            if since < 0.0 {
                break;
            }
            on = i;
            // What's all under the next one needn't be drawn.
            if i < first && at - begins(i + 1) > 0.62 {
                continue;
            }
            let k = thrown(span(since, 0.0, 0.66));
            let r = k * far * 1.12;
            let rough = lerp(0.42, 0.05, k);
            let c = DYES[first - i];
            if k >= 0.999 {
                s.ground(c);
                continue;
            }
            let who = i as u32 + air.seed % 97;
            if !small && k < 0.97 {
                // Its edge is where dye gathers, and it's darkest there; and drops of it are thrown clear.
                s.fill(&splash((mid, my), r, rough, fingers, who), &Map::ID, lit(c, -0.22));
                for d in 0..14u32 {
                    let a = (d as f32 + chance(i as u32, d)) / 14.0 * TAU;
                    let far = r * lerp(1.15, 1.95, chance(i as u32 + 9, d)) + 24.0;
                    let (size, x, y) = ((4.0 + 17.0 * chance(d, i as u32 + 40).powi(2)) * (1.0 - k * 0.6), mid + a.cos() * far, my + a.sin() * far);
                    s.fill(&Path::circle((0.0, 0.0), size), &Map([1.0 + 0.7 * (1.0 - k), 0.0, 0.0, 0.0, 1.0 - 0.3 * (1.0 - k), 0.0]).then(put(x, y, 1.0, a)), c);
                }
            }
            s.fill(&splash((mid, my), if small { r } else { (r - 7.0).max(1.0) }, rough, fingers, who), &Map::ID, c);
        }
        // It comes to the boil once there's nothing but dye, and goes off it before the drop opens.
        let boils = smooth(span(at, 0.54, 0.3)) * (1.0 - smooth(span(at, 2.06, 0.24)));
        fizz(s, at - hit, DYES[first - on], 1.0 - (first - on) as f32 / 6.0, boils, kick);
    }
    let last = at - begins(first);
    let mut shake = if last > 0.0 { rung(last, 9.0, 9.0) * 13.0 } else { 0.0 };
    if second && leave <= 0.0 {
        // The second one's too late to change anything: red takes it, and there's a ring to show for it.
        let since = at - 1.56;
        if since > 0.0 && since < 0.6 {
            let (c, k) = ((mid + 190.0, my + 214.0), out(since / 0.6));
            let was = splash(c, 92.0 * hop(span(since, 0.0, 0.34)), 0.4, fingers, 31);
            s.fill(&was, &Map::ID, DYES[first]);
            for n in 0..2 {
                let k = (k - n as f32 * 0.22).max(0.0);
                s.fill(&Path::ring(c, 20.0 + k * 190.0, 7.0 * (1.0 - k) + 0.1, 0.0, TAU), &Map::ID, faint(lit(RED, 0.4), 0.8 * (1.0 - k)));
            }
            shake += rung(since, 9.0, 9.0) * 6.0;
        }
    }
    let cap = if small { 200.0 } else { 186.0 } * (1.0 + 0.03 * kick + if last > 0.0 { 0.16 * rung(last, 1.6, 6.0) } else { 0.0 });
    let left = mid - WIDE * cap / 2.0;
    let top = my - cap * if says { 0.76 } else { 0.68 };
    if leave > 0.0 {
        // And out through the drop: it opens, and the next video's in it.
        let k = off(leave);
        let size = cap * (1.0 + 34.0 * k);
        let c = (left + DROP.0 * cap, top + DROP.1 * cap);
        let middle = (lerp(c.0, mx, smooth(leave)), lerp(c.1, my, smooth(leave)));
        let m = Map([size, 0.0, middle.0 - DROP.0 * size, 0.0, size, middle.1 - (DROP.1 + 0.04 * smooth(leave)) * size]);
        s.fill(&cut_from(everything(s), logo().drop.moved(&m)), &Map::ID, RED);
        // The name goes with it, past us.
        s.fill(&cut_from(logo().all.clone(), logo().drop.clone()), &m.then(Map::shift(7.0, 8.0)), faint(lit(RED, -0.55), 0.6 * (1.0 - smooth(leave * 3.0))));
        s.fill(&logo().all, &m, WHITE);
        return;
    }
    let come = past(span(at - hit, 0.02, 0.30), 1.1);
    if come > 0.02 {
        let (jx, jy) = (shake * 0.8, shake * -0.5);
        let m = put(left + jx, top + jy, cap, 0.0).then(Map::scale(come, come).about((mid, my)));
        let figure = first + 1 - on;
        let dark = lit(DYES[first - on], -0.55);
        for l in &logo().letters[..2] {
            s.fill(l, &m.then(Map::shift(7.0, 8.0)), faint(dark, 0.6));
            s.fill(l, &m, WHITE);
        }
        // The figure it's down to, each dropping in from above as the one before it goes on down.
        let since = at - begins(on);
        let drop = 1.0 - out(span(since, 0.0, frames(3.5)));
        if figure == 1 {
            let grow = lerp(1.9, 1.0, thrown(span(last, 0.0, frames(6.0))));
            let c = (left + 1.98 * cap, my);
            let m = m.then(Map::scale(grow, grow).about(c));
            s.fill(&logo().letters[2], &m.then(Map::shift(7.0, 8.0)), faint(dark, 0.6));
            s.fill(&logo().letters[2], &m, WHITE);
        } else {
            let f = word(&FIGURE, &figure.to_string(), 0.0);
            let m = m.then(Map::shift(0.0, -drop * 36.0));
            // As wide as there's room for: the name's own 1 is narrower than any of them.
            let own = Map([0.62 / f.wide.max(0.1), 0.0, 1.72, 0.0, 1.0, 0.0]);
            let f = f.path().moved(&own);
            s.fill(&f, &m.then(Map::shift(7.0, 8.0)), faint(dark, 0.6 * (1.0 - drop)));
            s.fill(&f, &m, WHITE);
        }
        // The scale down the side: it's all there but the one the picture is.
        let up = |i: usize| past(span(at - hit, 0.03 + (6 - i) as f32 * 0.022, 0.26), 1.2) * (1.0 - off(span(at, 2.06 + i as f32 * 0.014, 0.17)));
        let now = first - on;
        scale(s, across, now, |i| up(i) * if i == now { 1.0 - out(span(since, 0.0, 0.16)) } else if on > 0 && i == now + 1 { past(span(since, 0.07, 0.20), 1.4) } else { 1.0 }, past(span(since, 0.0, 0.2), 2.6) * up(now));
    }
    if second {
        hangs(s);
    }
    if says {
        let shown = smooth(span(at, 1.32, 0.24)) * (1.0 - smooth(span(at, 2.1, 0.18)));
        motto(s, (mid + 62.0, top + 1.20 * cap), shown, WHITE, RED);
    }
}

/// What acid does: bubbles, up through it from below, more of them the more `acid` it is (0 to 1) and all of them a little bigger on a kick.
/// `boils` is how big they are, of what they come to.
fn fizz(s: &mut Stage, at: f32, c: Rgb, acid: f32, boils: f32, kick: f32) {
    let small = s.small();
    if boils <= 0.01 {
        return;
    }
    let many = (lerp(6.0, 34.0, acid) * if small { 0.4 } else { 1.0 }) as u32;
    let wide = s.wide();
    let (skin, shine) = (lit(c, 0.24), lit(c, 0.55));
    for i in 0..many {
        let n = |k: u32| chance(i + 700, k);
        let full = 5.0 + 21.0 * n(1).powi(3);
        let size = full * boils * (1.0 + 0.22 * kick);
        // The big ones are the quick ones.
        let y = 520.0 - ((n(2) + at * (0.20 + 0.022 * full)).fract()) * 580.0;
        let x = n(3) * wide + 7.0 * (at * (3.0 + 3.0 * n(4)) + n(5) * TAU).sin();
        if small {
            s.fill(&Path::circle((x, y), size * 1.4), &Map::ID, faint(skin, 0.7));
            continue;
        }
        s.fill(&Path::circle((x, y), size), &Map::ID, faint(skin, 0.42));
        s.fill(&Path::ring((x, y), size - 1.2, 2.4, 0.0, TAU), &Map::ID, faint(skin, 0.8));
        if size > 7.0 {
            s.fill(&Path::ring((x, y), size * 0.62, size * 0.17, PI * 1.05, PI * 1.45), &Map::ID, shine);
        }
    }
}

/// The scale: the seven dyes down the right of the picture, violet at the top, as they are down the side of test paper's box, `across` wide. All
/// seven are where words may be, and the two at its ends go on from there to the picture's own edges, as its side does.
/// `there` is how much of each there is. The one that's `now` isn't on it, but for its figure: the picture's that color.
fn scale(s: &mut Stage, across: f32, now: usize, there: impl Fn(usize) -> f32, says: f32) {
    let wide = s.wide();
    let (from, each) = if s.small() { (0.0, 480.0 / 7.0) } else { (SAFE[1], (SAFE[3] - SAFE[1]) / 7.0) };
    let edge = |i: usize| wide - across * there(i);
    // Where one is from the top, and how tall.
    let row = |i: usize| {
        let y = from + (6 - i) as f32 * each;
        match i {
            6 => (0.0, y + each),
            0 => (y, 480.0 - y),
            _ => (y, each),
        }
    };
    // It's a card, laid on the picture: its shadow first, of all of it.
    for i in 0..7 {
        if there(i) > 0.01 {
            let (y, tall) = row(i);
            s.fill(&Path::rect(edge(i) - 6.0, y + 6.0, across, tall), &Map::ID, faint(INK, 0.26));
        }
    }
    for (i, dye) in DYES.into_iter().enumerate() {
        let (x, (y, tall)) = (edge(i), row(i));
        let k = there(i);
        if k > 0.01 {
            s.fill(&Path::rect(x, y - 0.3, wide - x + 5.0, tall + 0.6), &Map::ID, dye);
        }
        if s.small() {
            continue;
        }
        let f = word(&LOUD, &(i + 1).to_string(), 0.0);
        let (x, y) = (x + SAFE[2] - 16.0 - (wide - across), from + (6 - i) as f32 * each);
        if i == now {
            if says > 0.01 {
                let cap = 44.0 * says;
                s.say(&f, (SAFE[2] - 17.0, y + (each - cap) / 2.0), cap, Set::Middle, WHITE);
            }
        } else if k > 0.01 {
            s.say(&f, (x, y + (each - 25.0) / 2.0), 25.0, Set::Middle, if i == 2 { faint(INK, 0.75) } else { faint(CREAM, 0.80) });
        }
    }
}

// --- Glass ------------------------------------------------------------------------------------------------------------------------------

/// What the sides of something made of `c` candy are like, from what faces up to what faces down.
fn boiled(c: Rgb) -> Finish {
    let mut stops = [(0.0, lit(c, -0.88)), (0.3, lit(c, -0.46)), (0.48, lit(c, 0.52)), (0.52, lit(c, -0.62)), (0.8, lit(c, -0.14)), (1.0, lit(c, 0.42))];
    if c == RED {
        stops = [(0.0, [30, 0, 14]), (0.3, [128, 8, 30]), (0.48, [255, 150, 120]), (0.52, [90, 0, 22]), (0.8, [196, 20, 40]), (1.0, [255, 120, 80])];
    }
    Finish::new(move |x, y| along(&stops, (y * 0.5 + 0.5 + x * x * 0.05 * y.signum()).clamp(0.0, 1.0)))
}

/// The name in candy, of one of the seven flavors: what of it takes a while to make.
struct Candy {
    c: Rgb,
    front: Finish,
    side: Finish,
    path: Path,
    /// Its bevel, a stretch at a time: its two ends at the edge, then where they are at the flat, and which way out is.
    bevel: Vec<([P; 4], P)>,
    /// Each stretch of its edges, round the outside of its letters and round its drop: from where to where, and which way it faces at either
    /// end, bent round where there's no corner.
    edges: [Vec<[P; 4]>; 2],
    /// The lamp behind it, in the middle of more of the dark than there's picture, for as far as it goes either way; of what size a picture,
    /// and how much of it's made.
    lamp: (Kept, (usize, usize), usize),
}

/// How far the lamp may be from the middle of the picture, in units.
const STRAYS: P = (250.0, 100.0);
/// The dark it's in.
const DARK: Rgb = [13, 9, 38];

impl Candy {
    fn new(c: Rgb) -> Candy {
        const BEVEL: f32 = 0.075;
        let path = logo().all.moved(&Map([1.0, 0.0, -WIDE / 2.0, 0.0, 1.0, -0.58]));
        let way = if path.runs.iter().map(|r| area(r)).sum::<f32>() < 0.0 { -1.0 } else { 1.0 };
        let mut bevel = Vec::new();
        for run in &path.runs {
            let mut run = run.clone();
            run.dedup_by(|a, b| (a.0 - b.0).hypot(a.1 - b.1) < 1e-4);
            if run.len() > 1 && (run[0].0 - run[run.len() - 1].0).hypot(run[0].1 - run[run.len() - 1].1) < 1e-4 {
                run.pop();
            }
            let n = run.len();
            if n < 3 {
                continue;
            }
            let normals: Vec<P> = (0..n).map(|i| {
                let (a, b) = (run[i], run[(i + 1) % n]);
                let l = (b.0 - a.0).hypot(b.1 - a.1);
                ((b.1 - a.1) / l * way, (a.0 - b.0) / l * way)
            }).collect();
            // Its corners are mitered, but for one too sharp to be, as the drop's is.
            let inner: Vec<P> = (0..n).map(|i| {
                let (p, q) = (normals[(i + n - 1) % n], normals[i]);
                let k = (BEVEL / (1.0 + p.0 * q.0 + p.1 * q.1).max(0.1)).min(BEVEL * 1.25 / (p.0 + q.0).hypot(p.1 + q.1).max(1e-3));
                (run[i].0 - (p.0 + q.0) * k, run[i].1 - (p.1 + q.1) * k)
            }).collect();
            for i in 0..n {
                let j = (i + 1) % n;
                // One of a curve's goes round by a little at a time, for its lights to go round with it.
                let bent = |k: usize| {
                    let (p, q) = (normals[k % n], normals[i]);
                    if p.0 * q.0 + p.1 * q.1 > 0.80 { ((p.0 + q.0) / 2.0, (p.1 + q.1) / 2.0) } else { q }
                };
                let (from, to) = (bent(i + n - 1), bent(i + 1));
                let parts = ((from.0 - to.0).hypot(from.1 - to.1) / 0.07).ceil().clamp(1.0, 8.0) as usize;
                let on = |a: P, b: P, k: f32| (lerp(a.0, b.0, k / parts as f32), lerp(a.1, b.1, k / parts as f32));
                bevel.extend((0..parts).map(|k| k as f32).map(|k| {
                    let m = on(from, to, k + 0.5);
                    let l = m.0.hypot(m.1).max(1e-3);
                    ([on(run[i], run[j], k), on(run[i], run[j], k + 1.0), on(inner[i], inner[j], k + 1.0), on(inner[i], inner[j], k)], (m.0 / l, m.1 / l))
                }));
            }
        }
        Candy { c, front: Finish::candy(c), side: boiled(c), edges: edges(&path), path, bevel, lamp: Default::default() }
    }

    /// The next of the lamp that's still to be made, a quarter at a time, for no picture to wait long for it. Each is as big as a picture, and
    /// they overlap.
    fn more(&mut self, s: &Stage) {
        let (w, h, k) = (s.w, s.h, s.k);
        let (more, higher) = ((STRAYS.0 * k) as usize, (STRAYS.1 * k) as usize);
        let (wide, tall) = (w + 2 * more, h + 2 * higher);
        let (kept, of, made) = &mut self.lamp;
        if *of != (w, h) {
            (*of, *made) = ((w, h), 0);
            (kept.size, kept.px) = ((wide, tall), vec![0; wide * tall * 4]);
        }
        let Some((x, y)) = [(0, 0), (wide - w, 0), (0, tall - h), (wide - w, tall - h)].get(*made).copied() else { return };
        *made += 1;
        let halo = halo(self.c);
        let lamp = ((wide as f32 / 2.0 - x as f32) / k, (tall as f32 / 2.0 - y as f32) / k);
        let mut part = Stage::new(w, h);
        part.ground(Paint::Round(lamp, 560.0, &[(0.0, [88, 24, 96]), (0.30, [62, 20, 88]), (0.62, [30, 14, 62]), (1.0, DARK)]));
        for (r, c, k) in [(400.0, mix(halo, [235, 30, 120], 0.45), 0.62), (235.0, halo, 1.15), (92.0, [255, 236, 206], 3.6)] {
            part.glow.spot(lamp, r, light(c, k));
        }
        part.develop();
        for (to, from) in kept.px.chunks_exact_mut(wide * 4).skip(y).zip(part.pixels().chunks_exact(w * 4)) {
            to[x * 4..][..w * 4].copy_from_slice(from);
        }
    }

    /// The dark behind it with the lamp at `at`, `much` of it lit, but for a box that's left as it is.
    fn behind(&mut self, s: &mut Stage, at: P, much: f32, but: Option<[f32; 4]>) {
        for _ in 0..4 {
            self.more(s);
        }
        let (w, h, k) = (s.w, s.h, s.k);
        let (more, higher) = ((STRAYS.0 * k) as usize, (STRAYS.1 * k) as usize);
        let kept = &self.lamp.0;
        let ((mx, my), wide) = (s.middle(), kept.size.0);
        let off = |strays: f32, most: usize| ((most as f32 - strays * k).max(0.0) as usize).min(2 * most);
        let (x0, y0) = (off(at.0 - mx, more), off(at.1 - my, higher));
        let whole = |v: f32, most: usize| (v.max(0.0) as usize).min(most);
        let [l, t, r, b] = but.map_or([0; 4], |[l, t, r, b]| [whole(l * k + 1.0, w), whole(t * k + 1.0, h), whole(r * k, w), whole(b * k, h)]);
        let much = (much.clamp(0.0, 1.0) * 256.0) as u16;
        let dark = [DARK[2], DARK[1], DARK[0], 255];
        let less = dark.map(|v| u16::from(v) * (256 - much.min(256)));
        for (y, (to, from)) in s.pixels_mut().chunks_exact_mut(w * 4).zip(kept.px.chunks_exact(wide * 4).skip(y0)).enumerate() {
            let from = &from[x0 * 4..][..w * 4];
            let round = if y >= t && y < b && r > l { [0..l * 4, r * 4..w * 4] } else { [0..w * 4, 0..0] };
            for part in round {
                if much >= 256 {
                    to[part.clone()].copy_from_slice(&from[part]);
                } else if much == 0 {
                    to[part].as_chunks_mut::<4>().0.fill(dark);
                } else {
                    for (p, v) in to[part.clone()].as_chunks_mut::<4>().0.iter_mut().zip(from[part].as_chunks::<4>().0) {
                        for i in 0..4 {
                            p[i] = ((less[i] + u16::from(v[i]) * much) >> 8) as u8;
                        }
                    }
                }
            }
        }
    }

    /// Its front on a card, turned `turn`: each stretch of its bevel in the lights that way round, and in its flat, down to the sill of it, `much`
    /// of the room's window.
    fn shown(&self, s: &mut Stage, card: &Card, turn: f32, much: f32) {
        let (right, down) = card.sides();
        let ahead = card.faces();
        let ahead = if ahead[2] > 0.0 { ahead.map(|v| -v) } else { ahead };
        // What's seen in a flat front goes by how far down it is as well, as it does for an eye that's near.
        let seen = |(x, y): P, v: f32| {
            let z = (1.0 - x * x - y * y).max(0.0).sqrt();
            self.front.facing(right[0] * x + down[0] * y + ahead[0] * z, right[1] * x + down[1] * y + ahead[1] * z + v * 0.22)
        };
        let sill = |u: f32| card.at((u, -0.10 + 0.05 * (turn * 2.0).sin() + 0.045 * u));
        let (a, b, top) = (sill(-0.9), sill(0.9), card.at((0.0, -0.58)));
        let l = (b.0 - a.0).hypot(b.1 - a.1).max(1e-3);
        let (nx, ny) = (-(b.1 - a.1) / l, (b.0 - a.0) / l);
        let up = (top.0 - a.0) * nx + (top.1 - a.1) * ny;
        let window = if self.c == RED { [255, 196, 190] } else { mix(lit(self.c, 0.72), [255, 196, 190], 0.4) };
        let (high, low) = (seen((0.0, 0.0), -0.58), seen((0.0, 0.0), 0.0));
        let pane = [(0.0, mix(high, window, 0.46 * much)), (0.492, mix(low, window, 0.13 * much)), (0.5, low), (1.0, seen((0.0, 0.0), 0.7))];
        if much > 0.0 {
            s.fill(&self.path, card, Paint::Along((a.0 + nx * up, a.1 + ny * up), (a.0 - nx * up, a.1 - ny * up), &pane));
        } else {
            s.fill(&self.path, card, low);
        }
        if s.small() {
            // There's no room for a bevel there: it's the name that has to be seen.
            s.fill(&self.path, card, lit(self.c, 0.26));
            return;
        }
        let (px, wide, tall) = (1.0 / s.k, s.wide(), 480.0);
        let mut run = Vec::with_capacity(8);
        for (four, n) in &self.bevel {
            run.clear();
            card.run(four, &mut run);
            let [l, t, r, b] = run.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |[l, t, r, b], p| [l.min(p.0), t.min(p.1), r.max(p.0), b.max(p.1)]);
            if run.len() != 4 || r < 0.0 || b < 0.0 || l > wide || t > tall {
                continue;
            }
            let (a, z) = (run[0], run[1]);
            let (dx, dy) = (z.0 - a.0, z.1 - a.1);
            let long = dx.hypot(dy).max(1e-4);
            // How far in the flat is, straight in from the edge as it's seen.
            let deep = (-dy * (run[3].0 - a.0) + dx * (run[3].1 - a.1)) / long;
            let to = (a.0 - dy / long * deep, a.1 + dx / long * deep);
            let stops: [(f32, Rgb); 8] = std::array::from_fn(|i| {
                let k = [0.0, 0.07, 0.12, 0.26, 0.42, 0.60, 0.80, 1.0][i];
                let tilt = ((1.0 - k) * FRAC_PI_2 * 0.72).sin();
                let c = seen((n.0 * tilt, n.1 * tilt), 0.0);
                // A thin dark line at the very edge.
                (k, if i < 2 { mix(c, lit(self.c, -0.72), 0.8) } else { c })
            });
            // A hair longer than it is, for nothing to show between one and the next.
            let (ex, ey) = (dx / long * 0.35 * px, dy / long * 0.35 * px);
            for (i, sign) in [(0, -1.0), (1, 1.0), (2, 1.0), (3, -1.0)] {
                run[i] = (run[i].0 + ex * sign, run[i].1 + ey * sign);
            }
            s.fill(&Path::of(run.clone()), &Map::ID, Paint::Along(a, to, &stops));
        }
    }
}

/// As much of a shape as is on the near side of a line through `a`, which way `n` says.
fn within(path: &Path, a: P, n: P) -> Path {
    let runs = path.runs.iter().map(|run| {
        let far = |p: P| (p.0 - a.0) * n.0 + (p.1 - a.1) * n.1;
        let mut out = Vec::with_capacity(run.len() + 4);
        for (p, q) in run.iter().zip(run.iter().cycle().skip(1)) {
            let (dp, dq) = (far(*p), far(*q));
            if dp <= 0.0 {
                out.push(*p);
            }
            if (dp <= 0.0) != (dq <= 0.0) {
                let k = dp / (dp - dq);
                out.push((lerp(p.0, q.0, k), lerp(p.1, q.1, k)));
            }
        }
        out
    });
    Path { runs: runs.filter(|r| r.len() > 2).collect() }
}

/// The stretches of a shape's edges, for its sides: those of its outsides, and those of what's cut out of it.
fn edges(path: &Path) -> [Vec<[P; 4]>; 2] {
    let way = if path.runs.iter().map(|r| area(r)).sum::<f32>() < 0.0 { -1.0 } else { 1.0 };
    let mut out = [Vec::new(), Vec::new()];
    for run in &path.runs {
        let n = run.len();
        let out = &mut out[usize::from(area(run) * way < 0.0)];
        let normal = |i: usize| {
            let (a, b) = (run[i % n], run[(i + 1) % n]);
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let l = dx.hypot(dy);
            (l > 1e-5).then_some((dy / l * way, -dx / l * way))
        };
        for i in 0..n {
            let Some(own) = normal(i) else { continue };
            // Where it goes on round a bend, halfway between its own way and the next one's.
            let bent = |next: Option<P>| next.filter(|m| m.0 * own.0 + m.1 * own.1 > 0.80).map_or(own, |m| {
                let l = (m.0 + own.0).hypot(m.1 + own.1).max(1e-5);
                ((m.0 + own.0) / l, (m.1 + own.1) / l)
            });
            out.push([run[i], run[(i + 1) % n], bent(normal(i + n - 1)), bent(normal(i + 1))]);
        }
    }
    out
}

/// The sides of something with a depth, from its front back to its back: those that face us, the furthest first, in `steps` along the way in, each
/// as much lighter or darker as `shade` says for how far in it is. They may go past us.
fn sides(s: &mut Stage, edges: &[[P; 4]], eye: &Eye, [front, back]: [&Card; 2], finish: &Finish, steps: usize, shade: impl Fn(f32) -> f32) {
    let (right, down) = front.sides();
    let mut all: Vec<(f32, usize, usize)> = Vec::with_capacity(edges.len() * steps);
    let place = |p: P, k: f32| {
        let (a, b) = (front.place(p), back.place(p));
        [0, 1, 2].map(|i| lerp(a[i], b[i], k))
    };
    let way = |n: P| [0, 1, 2].map(|i| right[i] * n.0 + down[i] * n.1);
    let (px, tall) = (1.0 / s.k, s.h as f32 / s.k);
    for (i, [a, b, na, nb]) in edges.iter().enumerate() {
        let n = way(((na.0 + nb.0) / 2.0, (na.1 + nb.1) / 2.0));
        for step in 0..steps {
            let seen = eye.sees(place(((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0), (step as f32 + 0.5) / steps as f32));
            if n[0] * seen[0] + n[1] * seen[1] + n[2] * seen[2] < 0.0 {
                all.push((seen[2], i, step));
            }
        }
    }
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut run = Vec::with_capacity(8);
    for (far, i, step) in all {
        let [a, b, na, nb] = edges[i];
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let l = dx.hypot(dy).max(1e-5);
        // A hair longer and deeper than it is, for nothing to show between one and the next.
        let hair = (0.6 * px * far.max(8.0) / 560.0 / 205.0 / l).min(0.5);
        let (a, b) = ((a.0 - dx * hair, a.1 - dy * hair), (b.0 + dx * hair, b.1 + dy * hair));
        let (from, to) = (step as f32 / steps as f32, ((step + 1) as f32 + if step + 1 < steps { 0.04 } else { 0.0 }) / steps as f32);
        run.clear();
        eye.run([place(a, from), place(b, from), place(b, to), place(a, to)].into_iter(), &mut run);
        let k = shade((step as f32 + 0.5) / steps as f32);
        let color = |n: P| {
            let w = way(n);
            lit(finish.facing(w[0] * 0.95, w[1] * 0.95).map(|v| (f32::from(v) * (1.0 - 0.28 * n.1.abs())) as u8), k)
        };
        let (ca, cb) = (color(na), color(nb));
        if run.iter().all(|p| p.1 < 0.0) || run.iter().all(|p| p.1 > tall) {
            continue;
        }
        let path = Path::of(run.clone());
        let ends = (eye.point(place(a, to)), eye.point(place(b, to)));
        match ends {
            (Some((a, _)), Some((b, _))) if ca != cb && !s.small() => s.fill(&path, &Map::ID, Paint::Along(a, b, &[(0.0, ca), (1.0, cb)])),
            _ => s.fill(&path, &Map::ID, mix(ca, cb, 0.5)),
        }
    }
}

/// What a lamp's light is like round something made of `c` candy.
fn halo(c: Rgb) -> Rgb {
    if c == RED { [255, 120, 90] } else { mix(lit(c, 0.24), [255, 130, 100], 0.12) }
}

fn glass(s: &mut Stage, keep: &mut Option<Candy>, at: f32, says: bool, air: &Air) {
    let ((mx, my), kick) = (s.middle(), air.cue.kick);
    let shut = thrown(span(at, 0.0, 0.30));
    let through = span(at, 2.34, 0.66);
    // Whatever flavor it is this time, red more than any.
    let c = if air.chance(by::GLASS) < 0.3 { RED } else { DYES[(air.chance(by::GLASS + 1) * 7.0) as usize % 7] };
    if keep.as_ref().is_none_or(|k| k.c != c) {
        *keep = Some(Candy::new(c));
    }
    let Some(candy) = keep else { return };
    if (0.05..0.26).contains(&at) {
        candy.more(s);
    }
    if shut < 1.0 {
        // Two halves of the dark, shut on the video, and what light there was squeezed between them.
        let half = my * (1.0 - shut);
        s.fill(&Path::rect(-5.0, -5.0, s.wide() + 10.0, my - half + 5.0), &Map::ID, [10, 8, 26]);
        s.fill(&Path::rect(-5.0, my + half, s.wide() + 10.0, my - half + 5.0), &Map::ID, [10, 8, 26]);
        s.glow.fill(&Path::rect(-5.0, my - half - 3.0, s.wide() + 10.0, half * 2.0 + 6.0), &Map::ID, [0.5 * shut, 0.5 * shut, 0.9 * shut]);
        s.glow.blur(8.0);
        s.develop();
        if shut < 0.985 {
            return;
        }
    }
    // In past us turning, from one side or the other, and round to face us, or nearly; and never quite still.
    let (hand, drift) = (if air.chance(by::GLASS + 2) < 0.5 { 1.0 } else { -1.0 }, (air.chance(by::GLASS + 3) - 0.5) * 0.244);
    let since = at - 0.26;
    let settled = 1.0 - smooth(through * 3.0);
    let turn = -1.5 * hand * (1.0 - past(span(since, 0.0, 0.62), 1.2)) + (0.13 * (since * 1.7).sin() * smooth(span(since, 0.5, 0.6)) + drift * smooth(span(since, 0.0, 0.6))) * settled;
    let nod = 0.10 * (since * 1.3 + 1.0).sin() * settled;
    // Then we go in by its drop, ever faster, and out of the back of it.
    const DEEP: f32 = 0.36;
    let scale = if s.small() { 224.0 } else { 205.0 } + 5.0 * kick * settled;
    let near = 1.0 - (1.0 - off(through)).powi(2);
    let away = lerp(640.0 - 40.0 * out(span(since, 0.0, 1.8)), -DEEP * scale - 10.0, near);
    let to = ((DROP.0 - WIDE / 2.0) * scale, (DROP.1 - 0.565) * scale);
    let k = smooth(span(through, 0.0, 0.55));
    let eye = Eye::new([to.0 * k, to.1 * k - 30.0 * (1.0 - k), -away], [to.0 * k, to.1 * k, (60.0 - away).max(0.0)], 0.0, 560.0, (mx, my));
    let turned_to = [nod, turn, 0.0];
    let card = eye.card([0.0; 3], turned_to, scale);
    let behind = turned([0.0, 0.0, DEEP * scale], turned_to);
    let back = eye.card(behind, turned_to, scale);
    // Its drop, as it is at the front of it.
    let drop = logo().drop.moved(&Map([1.0, 0.0, -WIDE / 2.0, 0.0, 1.0, -0.58]));
    let open = through >= OPENS;
    let halo = halo(c);
    let inside = away < 12.0;
    // The lamp's behind it, on its way past, and it ends up behind the drop.
    let swing = (air.chance(by::GLASS + 4) - 0.5) * 2.0 * PI / 3.0;
    let lamp = (mx + 210.0 * hand * (at * 1.1 - 1.9 + swing).sin(), my - 30.0 + 44.0 * swing.sin());
    let lamp = {
        let (k, d) = (smooth(span(at, 1.95, 0.60)), card.at((DROP.0 - WIDE / 2.0, DROP.1 - 0.58)));
        (lerp(lamp.0, d.0, k), lerp(lamp.1, d.1, k))
    };
    if !inside {
        // The dark, and the lamp in it. Once the drop's open there's the next video in that, and its own letter's all round it.
        let dims = 1.0 - smooth(span(through, OPENS, 0.30));
        let hole = open.then_some(drop.moved(&card).bounds());
        // On a set there's less of it, for the name to be the brightest thing there.
        candy.behind(s, lamp, if s.small() { dims * 0.42 } else { dims }, hole);
        if !s.small() {
            // Dust in its light, going by, out of focus; and a flare across the lens.
            let dust = if c == RED { [255, 190, 120] } else { mix(lit(c, 0.5), [255, 200, 140], 0.4) };
            for i in 0..34u32 {
                let z = (chance(i, 3) + at * 0.16).fract();
                let k = 0.35 + z * z * 3.2;
                let p = (mx + (chance(i, 1) - 0.5) * 420.0 * k, my + (chance(i, 2) - 0.5) * 330.0 * k);
                if hole.is_none_or(|[l, t, r, b]| p.0 < l || p.0 > r || p.1 < t || p.1 > b) {
                    s.fill(&Path::sided(p, 1.6 + 8.0 * z * z, 16, 0.0), &Map::ID, faint(if i % 3 == 0 { dust } else { [186, 130, 255] }, 0.26 * hop(z)));
                }
            }
            for (wide, tall, k) in [(420.0, 2.6, 0.5), (190.0, 4.5, 0.6)] {
                s.glow.fill(&Path::ellipse(lamp, wide, tall), &Map::ID, light(halo, k * dims));
            }
        }
        s.develop();
    }
    // Its sides; and as we go in, those of the drop, lit from the far end.
    let deeper = smooth(span(through, 0.35, 0.3));
    let steps = if s.small() { 1 } else { 1 + (3.0 * span(through, 0.45, 0.20)) as usize };
    sides(s, &candy.edges[1], &eye, [&card, &back], &candy.side, steps, |k| lerp(0.0, lerp(-0.42, 0.30, k), deeper));
    if inside {
        return;
    }
    sides(s, &candy.edges[0], &eye, [&card, &back], &candy.side, 1, |_| 0.0);
    let shows = 1.0 - smooth(span(through, 0.30, 0.25));
    candy.shown(s, &card, turn, shows);
    // It isn't only paint: where the lamp's behind it, it comes through.
    s.glow.spot(lamp, 130.0, light(mix(halo, [255, 232, 176], 0.4), 0.85 * settled * smooth(span(since, 0.35, 0.3))));
    if shows > 0.0 {
        let shine = span(at, 0.95, 0.75);
        if shine > 0.0 && shine < 1.0 {
            let x = |k: f32| (mx - 300.0 + 640.0 * shine + 62.0 * k, my + 28.0 * k);
            let band = [(0.0, [0; 3]), (0.42, [150; 3]), (0.5, [235; 3]), (0.58, [150; 3]), (1.0, [0; 3])];
            let lit_up = within(&within(&candy.path.moved(&card), x(0.5), (62.0, 28.0)), x(-0.5), (-62.0, -28.0));
            s.fill(&lit_up, &Map::ID, Paint::Along(x(-0.5), x(0.5), &band).how(How::Add).much(0.8));
        }
        // One time in twelve there's a bubble in the H, on its way up the inside of it, and it gets as far as the top.
        if air.chance(by::GLASS + 5) < WRONG {
            let (u, v) = (1.01 - WIDE / 2.0 + 0.018 * (at * 7.0).sin(), lerp(0.30, -0.42, smooth(span(at, 0.7, 1.3))));
            let bubble = |r: f32, (x, y): P| Path::ellipse((u + x * 0.088, v + y * 0.088), 0.088 * r, 0.095 * r);
            let at = card.at((u, v));
            // Dark round its edge, bright low inside it where the light's gathered, and one hard spot.
            s.fill(&bubble(1.0, (0.0, 0.0)), &card, faint(lit(c, -0.80), 0.62 * shows));
            s.fill(&bubble(0.80, (0.0, 0.06)), &card, Paint::Along((at.0, at.1 - 16.0), (at.0, at.1 + 16.0), &[(0.0, lit(c, -0.30)), (0.45, c), (1.0, [255, 232, 214])]).much(0.9 * shows));
            s.fill(&bubble(0.22, (-0.34, -0.42)), &card, faint(WHITE, shows));
        }
    }
    let there = smooth(span(since, 0.45, 0.2)) * (1.0 - smooth(through * 5.0));
    if there > 0.0 {
        for (i, (u, v)) in [(-0.23, -0.55), (0.79, -0.56), (-1.08, 0.74)].into_iter().enumerate() {
            let k = hop(span(at, 0.98 + i as f32 * 0.26, 0.5)) * there;
            let p = eye.point(card.place((u, v)));
            if let Some((p, _)) = p {
                s.glint(p, 78.0 * k, 4, 0.2, [1.0, 0.94, 0.88]);
            }
        }
    }
    if says {
        motto(s, (mx, 392.0), smooth(span(at, 1.2, 0.26)) * (1.0 - smooth(through * 8.0)), [255, 226, 190], [60, 8, 40]);
    }
    // The lamp's behind the drop as it opens: there's nothing but light in it, and then there's the video.
    let flare = if open { 1.0 - smooth(span(through, OPENS, 0.34)) } else { smooth(span(through, OPENS - 0.26, 0.25)) };
    if flare > 0.0 {
        s.fill(&drop, &card, faint([255, 253, 246], smooth(flare * 1.3)));
        s.glow.spot(lamp, 120.0, light(mix(halo, WHITE, 0.4), 1.2 * flare));
    }
    s.develop();
}

/// How far in through the drop we are when there's the next video to see in it.
const OPENS: f32 = 0.43;

// --- Paper ------------------------------------------------------------------------------------------------------------------------------

/// The papers there are, as they come: a ground, what's said on it, and a third that goes with the two.
const PAPERS: [[Rgb; 3]; 12] = [
    [CREAM, RED, INK],
    [RED, CREAM, DYES[2]],
    [DYES[2], INK, RED],
    [DYES[4], CREAM, DYES[1]],
    [DYES[5], CREAM, DYES[2]],
    [DYES[6], DYES[2], CREAM],
    [DYES[1], INK, CREAM],
    [CREAM, DYES[5], DYES[1]],
    [INK, RED, CREAM],
    [INK, DYES[3], CREAM],
    [DYES[3], INK, CREAM],
    [CREAM, DYES[4], RED],
];

/// What's cut out of what, this time.
struct Dealt {
    ground: Rgb,
    rays: [Rgb; 3],
    /// Each letter's card, and the letter.
    cards: [(Rgb, Rgb); 3],
}

impl Dealt {
    fn new(air: &Air) -> Dealt {
        // As it was the first time, as often as not.
        if air.chance(by::PAPER) < 0.25 {
            return Dealt { ground: CREAM, rays: [DYES[2], DYES[1], DYES[0]], cards: [(INK, WHITE), (RED, CREAM), (DYES[5], DYES[2])] };
        }
        let n = PAPERS.len();
        let a = (air.chance(by::PAPER + 1) * n as f32) as usize % n;
        // Never two with the one ground.
        let b = (1..n).map(|i| (a + i + (air.chance(by::PAPER + 2) * n as f32) as usize) % n).find(|b| PAPERS[*b][0] != PAPERS[a][0] && PAPERS[*b][0] != CREAM).unwrap_or(0);
        let ([ground, words, third], [card, on, other]) = (PAPERS[a], PAPERS[b]);
        let near = |c: Rgb, d: Rgb| (0..3).map(|i| (i32::from(c[i]) - i32::from(d[i])).abs()).sum::<i32>() < 90;
        // Its rays are its own three, but for what it's all on; and a card's never on its own color.
        let warm = if near(ground, DYES[1]) || near(third, DYES[1]) || near(words, DYES[1]) { DYES[2] } else { DYES[1] };
        let warm = if near(ground, warm) { DYES[5] } else { warm };
        let rays = [third, words, warm];
        let last = [other, words, third, INK].into_iter().find(|c| !near(*c, ground) && !near(*c, card)).unwrap_or(INK);
        let light = |c: Rgb| usize::from(c[0]) * 3 + usize::from(c[1]) * 6 + usize::from(c[2]) > 1500;
        let middle = if near(ground, INK) || near(card, INK) { WHITE } else { INK };
        let against = |c: Rgb| if light(c) { if near(c, DYES[2]) { INK } else { RED } } else { CREAM };
        Dealt { ground, rays, cards: [(middle, if light(middle) { INK } else { WHITE }), (card, on), (last, against(last))] }
    }
}

/// A piece cut out by hand: a box whose corners aren't quite.
fn cut_out(who: u32, w: f32, h: f32) -> Path {
    let j = |n: u32| (chance(who, n) - 0.5) * 16.0;
    Path::of(vec![(-w / 2.0 + j(1), -h / 2.0 + j(2)), (j(9), -h / 2.0 + j(3) * 0.5), (w / 2.0 + j(4), -h / 2.0 + j(5)), (w / 2.0 + j(6), h / 2.0 + j(7)), (-w / 2.0 + j(8), h / 2.0 + j(10))])
}

/// A sheet of paper, slapped down: its shadow, itself.
fn slap(s: &mut Stage, path: &Path, m: &Map, c: Rgb, lift: f32) {
    let far = 5.0 + lift * 60.0;
    s.fill(path, &m.then(Map::shift(far * 0.8, far)), faint([10, 6, 16], 0.34 - 0.2 * lift));
    s.fill(path, m, c);
    // The edge the scissors left, where the light catches it.
    if !s.small() {
        s.fill(&edge(path), m, lit(c, 0.28));
    }
}

/// A line just inside a piece's own edge.
fn edge(path: &Path) -> Path {
    let [l, t, r, b] = path.bounds();
    let (cx, cy, w, h) = ((l + r) / 2.0, (t + b) / 2.0, (r - l).max(1.0), (b - t).max(1.0));
    let mut out = path.clone();
    out.runs.extend(path.runs.iter().map(|run| run.iter().rev().map(|(x, y)| (cx + (x - cx) * (1.0 - 3.0 / w) + 0.6, cy + (y - cy) * (1.0 - 3.0 / h) + 0.8)).collect()));
    out
}

/// A hand, held out to the left of where it's put, its fingers' ends at the origin: an arm in a white coat's sleeve, and a mitten of a paw. 100 is
/// how long that is.
fn hand() -> [Path; 3] {
    let paw = joined(vec![
        Path::svg("M96 -21C76 -30 40 -36 16 -26C2 -20 -2 -8 0 0C2 10 14 14 30 14H96Z"),
        Path::svg("M66 6C52 26 34 34 26 28C20 22 30 10 44 0Z"),
    ]);
    [paw, Path::svg("M88 -34L128 -40V34L88 26Z"), Path::svg("M122 -46L460 -78V86L122 40Z")]
}

fn paper(s: &mut Stage, crab: &mut Option<Sheet>, at: f32, says: bool, air: &Air) {
    if crab.is_none() && !s.small() {
        // While there's next to nothing else to do.
        *crab = crate::tv::crab_mask(150).map(|(w, h, cover)| die_cut(w, h, &cover, RED));
    }
    let kick = air.cue.kick;
    let frame = (at * 12.0 + 0.5) as u32;
    let (mx, my) = s.middle();
    let wide = s.wide();
    let dealt = Dealt::new(air);
    let tilt = (air.chance(by::PAPER + 3) - 0.5) * 0.14;
    let gone = off(span(at, 2.34, 0.62));
    let pull = Map::turn(tilt).about((mx, my)).then(Map::turn(gone * -0.22).about((0.0, 480.0))).then(Map::shift(gone * -60.0, gone * 640.0));
    // Four sheets to six, one on another, before the one it's all on.
    let first = [
        (150.0, 130.0, 420.0, 340.0, DYES[5]),
        (520.0, 360.0, 420.0, 360.0, DYES[2]),
        (480.0, 100.0, 460.0, 300.0, DYES[1]),
        (130.0, 390.0, 430.0, 330.0, DYES[4]),
        (330.0, 250.0, 470.0, 320.0, DYES[0]),
        (300.0, 60.0, 520.0, 260.0, DYES[6]),
    ];
    let many = 4 + (air.chance(by::PAPER + 4) * 3.0) as usize;
    let each = 0.34 / many as f32;
    for (i, (x, y, w, h, c)) in first.into_iter().take(many).enumerate() {
        let from = i as f32 * each;
        if at < from - 0.01 || at > 0.75 {
            continue;
        }
        let k = span(at, from, 0.17);
        slap(s, &cut_out(i as u32, w, h), &put(x, y, lerp(1.35, 1.0, k), (chance(i as u32, 7) - 0.5) * 0.34 + (1.0 - k) * 0.2).then(pull), c, 1.0 - k);
    }
    if at < 0.41 {
        return;
    }
    let k = span(at, 0.42, 0.17);
    slap(s, &cut_out(4, wide + 130.0, 640.0), &put(mx, my, lerp(1.35, 1.0, k), (chance(4, 7) - 0.5) * 0.04 + (1.0 - k) * 0.2).then(pull), dealt.ground, 1.0 - k);
    if at < 0.58 {
        return;
    }
    let jog = |who: u32| ((chance(who, frame / 2) - 0.5) * 3.0, (chance(who + 50, frame / 2) - 0.5) * 3.0);
    // Rays of marker pen behind it all, turning a step at a time.
    let burst = past(span(at, 0.58, 0.3), 1.0);
    let turn = frame as f32 * 0.035;
    for i in 0..15 {
        let a = turn + i as f32 / 15.0 * TAU;
        // As far as the sheet they're drawn on goes.
        let (w, r) = (0.105, ((wide / 2.0 + 44.0) / a.cos().abs().max(1e-3)).min(292.0 / a.sin().abs().max(1e-3)) * burst);
        let wob = |n: u32| 1.0 + (chance(i as u32, n + frame / 3) - 0.5) * 0.05;
        s.fill(&Path::of(vec![(mx + a.cos() * 40.0, my + 30.0 + a.sin() * 40.0), (mx + (a - w).cos() * r * wob(1), my + 30.0 + (a - w).sin() * r), (mx + (a + w).cos() * r, my + 30.0 + (a + w).sin() * r * wob(2))]), &pull, faint(dealt.rays[i % 3], 0.92));
    }
    // Glass: a flask and a beaker, cut out of one sheet each, with what's in them cut out of another.
    if !s.small() {
        for (i, (x, from, c)) in [(78.0, 0.75, DYES[4]), (wide - 74.0, 0.83, DYES[6])].into_iter().enumerate() {
            let k = past(span(at, from, 0.25), 1.6);
            if at < from - 0.01 {
                continue;
            }
            let (jx, jy) = jog(20 + i as u32);
            let m = put(x + jx, 500.0 + (1.0 - k) * 240.0 + jy, 1.0, if i == 0 { -0.08 } else { 0.07 }).then(pull);
            // The glass, what's in it, a finger's width inside that all round, and how far up it the marks go.
            let (outer, inner, marks) = if i == 0 {
                (Path::svg("M-29 -240H29V-224H20V-152L82 -26C87.3 -8.7 81.3 0 64 0H-64C-81.3 0 -87.3 -8.7 -82 -26L-20 -152V-224H-29Z"), Path::svg("M-33 -100C-20 -110 -8 -108 2 -101C12 -95 22 -93 33 -100L67 -30C71.7 -18 68.3 -12 57 -12H-57C-68.3 -12 -71.7 -18 -67 -30Z"), [(-3.0, -78.0), (9.0, -55.0), (20.0, -32.0)])
            } else {
                (Path::svg("M-66 -186L-52 -170V-18C-52 -6 -46 0 -34 0H40C52 0 58 -6 58 -18V-186Z"), Path::svg("M-40 -124C-24 -134 -8 -132 6 -124C20 -117 32 -117 46 -124V-24C46 -16 42 -12 34 -12H-28C-36 -12 -40 -16 -40 -24Z"), [(20.0, -100.0), (20.0, -73.0), (20.0, -46.0)])
            };
            slap(s, &outer, &m, WHITE, 0.0);
            s.fill(&inner, &m, c);
            for (x, y) in marks {
                s.fill(&Path::rect(x, y, 26.0, 5.0), &m, WHITE);
            }
            for b in 0..4u32 {
                let up = (chance(b, 60) + frame as f32 * 0.09).fract();
                s.fill(&Path::circle(((chance(b, 61) - 0.72) * 46.0, -26.0 - up * 58.0), 3.5 + 4.5 * chance(b, 62)), &m, lit(c, 0.55));
            }
        }
        // And somebody behind the name, on a stick.
        if at > 0.91 && let Some(crab) = crab {
            let k = past(span(at, 0.92, 0.25), 2.0);
            let rock = if frame % 4 < 2 { 0.10 } else { -0.08 };
            let (w, h) = (crab.w as f32 * 0.98, crab.h as f32 * 0.98);
            let m = put(mx + 6.0, 196.0 + (1.0 - k) * 190.0, 1.0, rock).then(pull);
            s.sheet(crab, [-w / 2.0, -h, w, h], &m, How::Over, 1.0);
        }
    }
    // The name: each letter on a sheet of its own, no two alike.
    let cap = if s.small() { 184.0 } else { 150.0 } + 6.0 * kick;
    let left = mx - WIDE * cap / 2.0;
    // One time in twelve, the p or the 1 is upside down, till somebody sees to it. (An H would be an H.)
    let wrong = (air.chance(by::PAPER + 5) < WRONG).then(|| if air.chance(by::PAPER + 6) < 0.5 { 0 } else { 2 });
    let righted = [0.0, 0.0, 0.55, 1.35, 2.3, 3.0, PI][((at - 1.16) * 12.0).clamp(0.0, 6.0) as usize];
    let mut held = None;
    let cards = [(0.66, 0.415, 0.80, -0.055), (0.75, 1.255, 0.5, 0.045), (0.83, 1.98, 0.5, -0.03)];
    for (i, ((from, cx, cy, turn), letter)) in cards.into_iter().zip(&logo().letters).enumerate() {
        if at < from - 0.01 {
            continue;
        }
        let (card, ink) = dealt.cards[i];
        let k = span(at, from, 0.17);
        let (jx, jy) = jog(i as u32);
        let (w, h) = ([1.0, 1.02, 0.74][i] * cap, [1.42, 1.26, 1.26][i] * cap);
        let c = (left + cx * cap + (i as f32 - 1.0) * 14.0 + jx, my - 0.42 * cap + cy * cap + jy);
        let over = if wrong == Some(i) { PI - righted } else { 0.0 };
        let m = put(c.0, c.1, lerp(1.5, 1.0, k), turn + over + (1.0 - k) * 0.3).then(pull);
        slap(s, &cut_out(70 + i as u32, w, h), &m, card, 1.0 - k);
        let own = Map([cap * 0.94, 0.0, -cx * cap * 0.94, 0.0, cap * 0.94, -cy * cap * 0.94]);
        s.fill(&letter.moved(&own), &m, ink);
        if wrong == Some(i) {
            held = Some((c, h, over));
        }
    }
    if says && at > 0.99 {
        let k = span(at, 1.0, 0.17);
        let m = put(mx + 14.0, 404.0, lerp(1.4, 1.0, k), 0.03).then(pull);
        slap(s, &cut_out(88, 300.0, 46.0), &m, WHITE, 1.0 - k);
        let w = word(&LABEL, t::MOTTO.t(), 0.22);
        s.fill(&w.path().moved(&put(-w.wide * 9.0, -9.0, 18.0, 0.0)), &m, INK);
    }
    if let Some((c, h, over)) = held.filter(|_| !s.small()) {
        // It has the card by its corner, and goes round with it.
        let k = span(at, 0.98, 0.17) * (1.0 - span(at, 1.70, 0.2));
        if k > 0.0 {
            let grip = (over - 0.5).sin_cos();
            let (x, y) = (c.0 + 34.0 - grip.0 * 12.0, c.1 + h * 0.30 + (1.0 - grip.1) * 10.0);
            let m = Map::turn((over - PI) * 0.10 + 0.55).then(put(x + (1.0 - k) * 420.0, y + (1.0 - k) * 300.0, 1.0, 0.0)).then(pull);
            let [paw, cuff, sleeve] = hand();
            slap(s, &sleeve, &m, WHITE, 0.10);
            slap(s, &cuff, &m, DYES[4], 0.06);
            slap(s, &paw, &m, [246, 172, 164], 0.06);
        }
    }
    if !s.small() && gone <= 0.0 {
        s.fibres();
    }
}

/// A shape cut out of a picture by hand, with the white left on round it.
fn die_cut(w: usize, h: usize, cover: &[u8], c: Rgb) -> Sheet {
    const PAD: usize = 12;
    let (sw, sh) = (w + PAD * 2, h + PAD * 2);
    let at = |x: i32, y: i32| if x >= 0 && y >= 0 && x < w as i32 && y < h as i32 { f32::from(cover[y as usize * w + x as usize]) / 255.0 } else { 0.0 };
    // How much of it there is anywhere near: that's where the scissors went.
    let mut near = vec![0.0f32; sw * sh];
    let reach = 7i32;
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            if at(x, y) > 0.5 && (at(x - 1, y) <= 0.5 || at(x + 1, y) <= 0.5 || at(x, y - 1) <= 0.5 || at(x, y + 1) <= 0.5) {
                for dy in -reach..=reach {
                    for dx in -reach..=reach {
                        let d = ((dx * dx + dy * dy) as f32).sqrt();
                        let i = (y + dy + PAD as i32) as usize * sw + (x + dx + PAD as i32) as usize;
                        near[i] = near[i].max((reach as f32 + 0.5 - d).clamp(0.0, 1.0));
                    }
                }
            }
        }
    }
    Sheet::new(sw, sh, |x, y| {
        let a = at(x as i32 - PAD as i32, y as i32 - PAD as i32);
        (mix(WHITE, c, a), near[y * sw + x].max(a))
    })
}

// --- Rays -------------------------------------------------------------------------------------------------------------------------------

/// The name's shadow, in over the picture from an edge of it: pulled out as a low lamp behind it would, and the right way up from any of them.
struct Falls {
    /// Which edge: the bottom, the left, the top or the right.
    edge: usize,
    middle: P,
    long: f32,
    wide: f32,
    lean: f32,
}

impl Place for Falls {
    fn at(&self, (x, y): P) -> P {
        let (u, v) = (x / WIDE, y / 1.36);
        // How far it is from the edge, and how far to the side of its middle.
        let (h, side) = match self.edge {
            0 => (1.0 - v, u - 0.5),
            1 => (u, v - 0.5),
            2 => (v, u - 0.5),
            _ => (1.0 - u, v - 0.5),
        };
        let up = h * self.long - 6.0;
        let side = side * self.wide * (1.0 + up / 700.0) + self.lean * up;
        let (mx, my) = self.middle;
        match self.edge {
            0 => (mx + side, my * 2.0 - up),
            1 => (up, my + side),
            2 => (mx + side, up),
            _ => (mx * 2.0 - up, my + side),
        }
    }
}

/// The name in the lamp's light, which is worked out once: neither it nor the lamp moves, only the light. Three pictures, and where its faces are.
#[derive(Default)]
struct Lamplit {
    size: (usize, usize),
    relief: Option<Relief>,
    /// Before there's any light to speak of; its sides lit, and its faces still dark; and all of it lit.
    pictures: Vec<Vec<u8>>,
    /// How much of each pixel's one of its faces, and where along the picture the light's edge runs ahead or behind.
    faces: Vec<u8>,
}

/// Where the lamp is: in the drop, a little under its middle, where it's widest.
const LAMP: P = (DROP.0, 0.665);

impl Lamplit {
    fn ready(&self) -> bool {
        self.pictures.len() >= 3 && !self.faces.is_empty()
    }

    /// The next of it that's still to be made, a part at a time, for no picture to wait long for it.
    fn more(&mut self, w: usize, h: usize, lamp: P, cap: f32) {
        if self.size != (w, h) {
            *self = Lamplit { size: (w, h), ..Lamplit::default() };
        }
        if self.ready() {
            return;
        }
        let Some(relief) = &self.relief else {
            self.relief = Some(Relief::new(logo().all.moved(&Map::shift(-LAMP.0, -LAMP.1)), 0.055, 190.0));
            return;
        };
        let n = self.pictures.len();
        if n >= 3 {
            let mut s = Stage::new(w, h);
            s.fill(relief.path(), &put(lamp.0, lamp.1, cap, 0.0), [255, 255, 255]);
            self.faces = s.pixels().as_chunks::<4>().0.iter().map(|p| p[1]).collect();
            return;
        }
        let mut s = Stage::new(w, h);
        let ground: [(f32, Rgb); 4] = [(0.0, [58, 34, 80]), (0.25, [36, 23, 54]), (0.55, [19, 13, 31]), (1.0, [7, 6, 16])];
        s.ground(Paint::Round(lamp, 560.0, &ground));
        let away = 520.0;
        // The eye's straight before the lamp, so that what's seen of each letter's sides runs back to it.
        let eye = Eye::new([0.0, 0.0, -away], [0.0; 3], 0.0, away, lamp);
        walls(&mut s, relief.path(), lamp, cap, away / (away + 2.3 * cap), if n == 0 { 0.0 } else { 1.0 });
        let any = Finish::new(|_, _| INK);
        s.stand(relief, &eye, ([0.0; 3], [0.0; 3], cap), 0.0, &any, |p| {
            let far = p.u.hypot(p.v).max(1e-3);
            // How much it faces the lamp: only its edges do.
            let to = (p.n[0] * -p.u + p.n[1] * -p.v) / far;
            let round = round(p.u, p.v);
            if n < 2 {
                let sky = (0.42 - p.v * 0.5 + p.u * 0.10).clamp(0.0, 1.0);
                let black = mix([9, 7, 16], [40, 32, 58], sky * sky + (-p.n[1]).max(0.0) * 0.45);
                let edge = to.max(0.0) * (1.25 - far * 0.30).clamp(0.25, 1.0) * if n == 0 { 0.35 } else { 1.6 };
                return mix(black, if n == 0 { [190, 160, 210] } else { lit(round, 0.30) }, edge.min(1.0));
            }
            // Porcelain: white, its shoulders pale above and gray below, and the dyes caught in every edge that faces the lamp. What's
            // round it is in its glaze as well: the shafts, paler, running on across it.
            let a = p.u.atan2(-p.v) / TAU + 0.5;
            let shaft = |n: f32, who: u32| {
                let (i, k) = ((a * n).floor(), smooth((a * n).fract()));
                lerp(chance(who, i as u32), chance(who, (i as u32 + 1) % n as u32), k)
            };
            let streak = smooth((shaft(23.0, 811) * 0.6 + shaft(61.0, 812) * 0.4 - 0.36) * 3.2);
            let flat = mix(WHITE, mix([214, 208, 232], round, 0.30), (0.12 + 0.76 * streak) * smooth(far * 1.5 - 0.25));
            let shade = mix(flat, [104, 92, 140], (p.n[1] * 1.2 - p.n[0] * 0.25).clamp(0.0, 1.0));
            let shade = mix(shade, [255, 255, 255], (-p.n[1] * 1.6).clamp(0.0, 1.0));
            mix(shade, lit(round, 0.12), (to.max(0.0) * 1.5).min(0.96))
        });
        if n > 0 {
            // The light through what's open in it, between one letter and the next, streaking away from the lamp.
            for (i, dye) in DYES.into_iter().enumerate() {
                for side in [-1.0f32, 1.0] {
                    let at = |k: f32| ((i as f32 + k) / 7.0 * PI).sin_cos();
                    let at = |k: f32| (lamp.0 + side * at(k).0 * 700.0, lamp.1 - at(k).1 * 700.0);
                    s.glow.fill(&Path::of(vec![lamp, at(0.0), at(0.5), at(1.0)]), &Map::ID, beam(dye, 1.0));
                }
            }
            let m = put(lamp.0 - LAMP.0 * cap, lamp.1 - LAMP.1 * cap, cap, 0.0);
            let gaps = [[1.12, 0.0, 0.26, 0.38], [1.12, 0.60, 0.26, 0.40], [0.60, 0.26, 0.28, 0.74], [1.62, 0.0, 0.32, 1.0]].map(|[x, y, w, h]| Path::rect(x, y, w, h)).into_iter().fold(logo().drop.clone(), Path::and).moved(&m);
            let mut wall = Path::rect(-20.0, -20.0, s.wide() + 40.0, 520.0);
            wall.runs.extend(gaps.runs.into_iter().map(|r| r.into_iter().rev().collect()));
            s.glow.block(&wall, &Map::ID, 0.0);
            s.glow.block(&logo().all, &m, 0.0);
            s.glow.rays(lamp, 0.93, 0.22, if n == 1 { 2.4 } else { 1.8 });
            // It's behind the name, all but a little of it: that's what keeps the name black.
            s.glow.block(&logo().all, &m, 0.05);
            s.develop();
        }
        self.pictures.push(s.pixels().to_vec());
    }

    /// It on the picture, the lamp `open` that far, and its faces lit down as far as `line` (in units).
    fn shown(&self, s: &mut Stage, open: f32, line: f32) {
        let [dark, sides, all] = self.pictures.as_slice() else { return };
        let k = s.k;
        let (w, h) = (s.w, s.h);
        let px = s.pixels_mut();
        if px.len() != dark.len() || self.faces.len() != w * h {
            return;
        }
        if open <= 0.0 || open >= 1.0 {
            px.copy_from_slice(if open <= 0.0 { dark } else { sides });
        } else {
            let k = (open * 256.0) as i32;
            for ((p, a), b) in px.iter_mut().zip(dark).zip(sides) {
                *p = ((i32::from(*a) * (256 - k) + i32::from(*b) * k) >> 8) as u8;
            }
        }
        // The light's edge is the dyes, the violet first and the red last, and what it's been over is white.
        const BAND: f32 = 116.0;
        let (from, to) = (100.0, (line * k).clamp(0.0, h as f32) as usize);
        let table: Vec<([u8; 3], i32)> = (0..128).map(|i| i as f32 / 100.0).map(|k| { let [r, g, b] = lit(down(1.0 - k), 0.10); ([b, g, r], (smooth(k * 9.0) * smooth((1.27 - k) * 4.0) * 256.0) as i32) }).collect();
        for y in (from * k * 0.9) as usize..to {
            let deep = (line - (y as f32 + 0.5) / k) / BAND;
            let row = y * w..(y + 1) * w;
            let (px, faces, all) = (&mut px.as_chunks_mut::<4>().0[row.clone()], &self.faces[row.clone()], &all.as_chunks::<4>().0[row]);
            let color = table.get((deep * 100.0) as usize);
            for ((p, face), lit) in px.iter_mut().zip(faces).zip(all) {
                if *face == 0 {
                    continue;
                }
                let white = ((deep * 100.0 - 92.0) * 8.0).clamp(0.0, 256.0) as i32;
                for c in 0..3 {
                    let mut v = i32::from(p[c]);
                    v += ((i32::from(lit[c]) - v) * white) >> 8;
                    if let Some((c3, much)) = color {
                        v += (((i32::from(c3[c]) - v) * much) >> 8) * i32::from(*face) / 255;
                    }
                    p[c] = v as u8;
                }
            }
        }
    }
}

/// The dye for which way a place is from the lamp: red straight up, and down through them all to violet straight below.
fn round(u: f32, v: f32) -> Rgb {
    down(u.abs().atan2(-v) / PI)
}

/// A dye as light in the air: nearer its own color than `light` has it, for yellow not to be brown where there's less of it.
fn beam(c: Rgb, k: f32) -> [f32; 3] {
    c.map(|v| (f32::from(v) / 255.0).powf(1.65) * k)
}

fn rays(s: &mut Stage, keep: &mut Lamplit, at: f32, says: bool, air: &Air) {
    let small = s.small();
    let (mx, my) = s.middle();
    let (cap, kick) = (if small { 202.0 } else { 188.0 }, air.cue.kick);
    let left = mx + 8.0 - WIDE * cap / 2.0;
    let lamp = (left + LAMP.0 * cap, 236.0 + (LAMP.1 - 0.56) * cap);
    keep.more(s.w, s.h, lamp, cap);
    let all = everything(s);
    // Somebody's stood it up in front of a lamp: its shadow comes in over the picture till that's all there is.
    if at < 0.58 {
        let k = span(at, 0.0, 0.56);
        let edge = (air.chance(by::RAYS) * 4.0) as usize;
        let across = if edge % 2 == 0 { (440.0, 560.0) } else { (330.0, 700.0) };
        let long = lerp(20.0, across.1, smooth(k * 1.35)) + 1900.0 * (k - 0.5).max(0.0).powi(2);
        for i in 0..4 {
            let f = Falls { edge, middle: (mx, my), long: long * (1.0 + 0.016 * i as f32), wide: across.0 * (1.0 + k * k * 0.7 + 0.008 * i as f32), lean: (air.chance(by::RAYS + 1) - 0.5) * 0.5 };
            s.fill(&logo().all, &f, faint([10, 7, 20], 0.40));
        }
        s.fill(&all, &Map::ID, faint([19, 13, 31], smooth(span(at, 0.30, 0.26))));
        if at < 0.56 {
            return;
        }
    }
    let over = span(at, 2.70, 0.27);
    if over >= 1.0 {
        // White's all there is, and it's a drop's: it goes where the channel keeps one, in the corner.
        let k = span(at, 2.97, 0.45);
        let to = put(BUG.0, BUG.1, BUG_CAP, 0.0).at(DROP);
        let place = |t: f32| {
            let k = smooth(span(t, 2.97, 0.45)).powf(0.8);
            let size = 3900.0 * (BUG_CAP * 1.5 / 3900.0f32).powf(k);
            let c = (lerp(mx, to.0, k * k), lerp(my, to.1, k * k));
            Map([size, 0.0, c.0 - DROP.0 * size, 0.0, size, c.1 - (DROP.1 + 0.03 * (1.0 - k)) * size])
        };
        if k < 1.0 {
            s.glow.fill(&logo().drop, &place(at), [0.5 * k; 3]);
            s.glow.blur(10.0);
            s.develop();
        }
        s.moving(&logo().drop, at, place, WHITE);
        return;
    }
    for _ in 0..5 {
        keep.more(s.w, s.h, lamp, cap);
    }
    // One lamp in twelve takes two goes to come on.
    let open = if air.chance(by::RAYS + 2) < WRONG { (hop(span(at, 0.74, 0.16)) * 0.35).max(smooth(span(at, 1.12, 0.22))) } else { smooth(span(at, 0.96, 0.26)) };
    let run = span(at, 1.52, 0.46);
    keep.shown(s, open, lerp(96.0, 560.0, run));
    // And out of the drop itself, all round: shafts of it, no two as wide or as bright, turning a little.
    if open > 0.0 {
        // Once its faces have the light, there's less of it in the air.
        let gain = open * (1.0 + 0.30 * kick) * (1.0 - 0.30 * smooth(run));
        const SHAFTS: usize = 46;
        for i in 0..SHAFTS {
            let who = (i as u32 + 300).wrapping_add(air.seed.wrapping_mul(61));
            let a = (i as f32 + 0.8 * chance(who, 1)) / SHAFTS as f32 * TAU + (at * 0.10 + chance(who, 4)) * if i % 2 == 0 { 0.12 } else { -0.12 };
            let (wide, bright) = (0.012 + 0.055 * chance(who, 2).powi(2), (0.25 + 0.75 * chance(who, 3)) * (0.8 + 0.2 * (at * 5.0 + i as f32).sin()));
            let at = |a: f32, r: f32| (lamp.0 + a.sin() * r, lamp.1 - a.cos() * r);
            // Laid twice, the once a little wider, for it to be soft down its sides.
            let c = beam(round(a.sin(), -a.cos()), 2.8 * bright * gain);
            for wide in [wide * 0.78 - 0.002, wide * 1.22 + 0.007] {
                s.glow.fill(&Path::of(vec![at(a, 12.0), at(a - wide, 900.0), at(a + wide, 900.0)]), &Map::ID, c);
            }
        }
        // Less of them the further out.
        for i in 0..20 {
            let i = i as f32;
            s.glow.block(&all.clone().and(Path::of(Path::circle(lamp, 34.0 + i * (5.4 + 1.1 * i)).runs.into_iter().flatten().rev().collect())), &Map::ID, 0.915);
        }
        s.glow.block(&logo().all, &put(left, 236.0 - 0.56 * cap, cap, 0.0), lerp(0.02, 0.10, smooth(run)));
        let core = 1.0 - 0.55 * smooth(run);
        s.glow.spot(lamp, 0.34 * cap, [0.8 * gain * core; 3]);
        s.glow.spot(lamp, 0.15 * cap, [2.2 * gain * core; 3]);
        if over > 0.0 {
            // Till there's too much of it.
            s.glow.spot(lamp, 1300.0 * over * over + 60.0, [14.0 * over; 3]);
            s.glow.fill(&all, &Map::ID, [5.0 * over.powi(4); 3]);
        }
        s.develop();
    }
    let spark = smooth(span(at, 0.66, 0.2));
    s.glint(lamp, (54.0 + 60.0 * open - 50.0 * smooth(run)) * spark, 4, 0.2, [1.0, 0.96, 0.9]);
    s.develop();
    if says {
        motto(s, (mx + 70.0, 236.0 + 0.44 * cap + 30.0), smooth(span(at, 1.94, 0.24)) * (1.0 - smooth(span(at, 2.56, 0.14))), WHITE, INK);
    }
}

/// The sides of the name that face the lamp: each runs back from the front to where the lamp is, in the dye for which way it is from there.
fn walls(s: &mut Stage, path: &Path, lamp: P, cap: f32, back: f32, open: f32) {
    let area: f32 = path.runs.iter().map(|run| (0..run.len()).map(|i| (run[i], run[(i + 1) % run.len()])).map(|(a, b)| a.0 * b.1 - b.0 * a.1).sum::<f32>()).sum();
    let way = if area < 0.0 { -1.0 } else { 1.0 };
    let mut all: Vec<(f32, P, P)> = Vec::new();
    for run in &path.runs {
        for i in 0..run.len() {
            let (a, b) = (run[i], run[(i + 1) % run.len()]);
            let mid = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            if (dy * mid.0 - dx * mid.1) * way < 0.0 {
                // A long one's done in parts, for the dye to change along it.
                let n = (dx.hypot(dy) / 0.06).ceil().clamp(1.0, 24.0) as usize;
                let on = |i: usize| (a.0 + dx * i as f32 / n as f32, a.1 + dy * i as f32 / n as f32);
                all.extend((0..n).map(|i| (on(i), on(i + 1))).map(|(a, b)| (((a.0 + b.0) / 2.0).hypot((a.1 + b.1) / 2.0) + if n > 1 { mid.0.hypot(mid.1) } else { 0.0 }, a, b)));
            }
        }
    }
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (_, a, b) in all {
        let mid = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
        let c = round(mid.0, mid.1);
        let r = mid.0.hypot(mid.1) * cap;
        let at = |p: P, k: f32| (lamp.0 + p.0 * cap * k, lamp.1 + p.1 * cap * k);
        let dark = [6, 5, 13];
        let stops = [(back, mix(dark, lit(c, 0.70), open)), (lerp(back, 1.0, 0.22), mix(dark, lit(c, 0.18), open)), (lerp(back, 1.0, 0.6), mix(dark, lit(c, -0.10), open)), (1.0, mix(dark, lit(c, -0.62), open))];
        let mut four = vec![at(a, 1.002), at(b, 1.002), at(b, back), at(a, back)];
        // A hair wider than it is, for no line of the dark to show between two of them.
        let l = (b.0 - a.0).hypot(b.1 - a.1).max(1e-5);
        let (ex, ey) = ((b.0 - a.0) / l * 0.5, (b.1 - a.1) / l * 0.5);
        for (i, sign) in [(0, -1.0), (1, 1.0), (2, 1.0), (3, -1.0)] {
            four[i] = (four[i].0 + ex * sign, four[i].1 + ey * sign);
        }
        s.fill(&Path::of(four), &Map::ID, Paint::Round(lamp, r, &stops));
    }
}

// --- Split light ------------------------------------------------------------------------------------------------------------------------

/// Somebody's shadow, from the side, looking to the right: a long nose with whiskers on it, ears like petals, a pear of a body, a tail.
/// They stand on 0, and are 1 tall to the tops of their ears. `step` is how far through a stride they are and how much of one it is, `reach` where they're holding a paw
/// out to and how much of the way, `perk` how high their ears are, and `lean` how far over to their front they are.
fn figure((step, much): (f32, f32), (hand, reach): (P, f32), perk: f32, tail: f32, lean: f32) -> Path {
    let (sin, bob) = ((step * TAU).sin() * much, (step * TAU * 2.0).cos() * 0.012 * much);
    // Everything above the feet leans, the more the higher it is.
    let up = |x: f32, y: f32| (x + lean * y * y, -y - bob);
    let bent = |p: Path| Path { runs: p.runs.into_iter().map(|r| r.into_iter().map(|(x, y)| up(x, -y)).collect()).collect() };
    // It may be as tall as the picture, so it's rounder than a thing that's less than 1 across would be.
    let round = |(x, y): P, rx: f32, ry: f32| Path::of((0..44).map(|i| i as f32 / 44.0 * TAU).map(|a| (x + a.cos() * rx, y + a.sin() * ry)).collect());
    let mut parts = vec![
        // The body: a pear, its shoulders up inside its head, and its belly before it.
        bent(Path::svg("M-.09 -.70C-.15 -.62 -.225 -.50 -.23 -.35C-.235 -.20 -.15 -.10 -.02 -.10C.12 -.10 .205 -.18 .205 -.32C.205 -.45 .15 -.52 .125 -.60C.115 -.64 .11 -.67 .10 -.70Z")),
        // The head, and its nose out of the front of it.
        round(up(0.0, 0.765), 0.142, 0.128),
        bent(Path::svg("M.03 -.885C.12 -.875 .17 -.81 .225 -.785C.262 -.768 .272 -.748 .268 -.73C.262 -.706 .235 -.70 .20 -.695C.14 -.685 .10 -.655 .03 -.655Z")),
        round(up(0.264, 0.752), 0.027, 0.025),
        // Its ears, one behind the other: petals, laid back, and up as it pricks them.
        bent(Path::svg("M.015 -.84C.00 -.93 -.07 -1.01 -.175 -1.03C-.235 -.96 -.215 -.83 -.115 -.76Z").moved(&Map::scale(1.0 - 0.10 * perk, 1.0 + 0.10 * perk).about((-0.05, -0.80)))),
        bent(Path::svg("M.115 -.85C.145 -.91 .13 -1.00 .065 -1.045C-.01 -1.01 -.035 -.92 -.015 -.84Z").moved(&Map::scale(1.0, 1.0 + 0.12 * perk).about((0.05, -0.83)))),
    ];
    for (y, out) in [(0.775, 0.800), (0.758, 0.752), (0.742, 0.700)] {
        parts.push(Path::ribbon(&[up(0.215, y - 0.018), up(0.300, (y + out) / 2.0 - 0.010), up(0.375, out - 0.012 * perk)], |k| lerp(0.0075, 0.0030, k)));
    }
    // Its feet, one forward as the other's back.
    for side in [-1.0f32, 1.0] {
        let (x, lift) = (0.01 + side * (0.055 + sin * 0.11), (side * (step * TAU).cos()).max(0.0) * 0.05 * much);
        parts.push(Path::ribbon(&[(side * 0.055 - 0.01, -0.20 - bob), (x, -0.05 - lift)], |k| lerp(0.15, 0.085, k)));
        parts.push(round((x + 0.035, -0.024 - lift), 0.082, 0.028));
    }
    // Its tail: out behind it, down to the floor and up again.
    let at = |k: f32| (-0.17 - 0.40 * k + 0.05 * k * (k * 4.0 + tail).cos(), -0.17 + 0.42 * k * (1.0 - k) - 0.30 * k * k * k - 0.045 * (k * 5.0 + tail).sin() * k);
    parts.push(Path::ribbon(&std::iter::once((-0.05, -0.22)).chain((0..=18).map(|i| at(i as f32 / 18.0))).collect::<Vec<_>>(), |k| lerp(0.050, 0.013, k)));
    // Its near arm swings as it walks, and then it's held out.
    let from = up(0.045, 0.545);
    let swung = (0.12 - sin * 0.10, -0.33);
    let to = (lerp(swung.0, hand.0, reach), lerp(swung.1, hand.1, reach));
    let elbow = ((from.0 + to.0) / 2.0 - 0.02, (from.1 + to.1) / 2.0 + 0.085 * (1.0 - reach * 0.35));
    let (dx, dy) = (to.0 - elbow.0, to.1 - elbow.1);
    let l = dx.hypot(dy).max(1e-4);
    let (dx, dy) = (dx / l, dy / l);
    let wrist = (to.0 - dx * 0.060, to.1 - dy * 0.060);
    let curve: Vec<P> = (0..=10).map(|i| i as f32 / 10.0).map(|k| ((1.0 - k) * (1.0 - k) * from.0 + 2.0 * k * (1.0 - k) * elbow.0 + k * k * wrist.0, (1.0 - k) * (1.0 - k) * from.1 + 2.0 * k * (1.0 - k) * elbow.1 + k * k * wrist.1)).collect();
    parts.push(Path::ribbon(&curve, |k| lerp(0.098, 0.050, k)));
    // Three fingers and a thumb, spread as it's held out.
    for (turn, long, wide) in [(-0.42f32, 0.058, 0.024), (-0.02, 0.066, 0.025), (0.38, 0.056, 0.024), (-1.25, 0.046, 0.024)] {
        let (sin, cos) = (turn * (0.35 + 0.65 * reach)).sin_cos();
        let d = (dx * cos - dy * sin, dx * sin + dy * cos);
        parts.push(Path::ribbon(&[(wrist.0 + d.0 * 0.012, wrist.1 + d.1 * 0.012), (wrist.0 + d.0 * long, wrist.1 + d.1 * long)], |_| wide));
        parts.push(Path::circle((wrist.0 + d.0 * long, wrist.1 + d.1 * long), wide / 2.0));
    }
    parts.push(Path::circle(wrist, 0.034));
    joined(parts)
}

/// A pool of dye that's still settling: round, as wide as `r`, and rocking by `rough`.
fn pool((x, y): P, r: f32, rough: f32, at: f32, who: u32) -> Path {
    const N: usize = 128;
    let of = |i: usize| {
        let a = i as f32 / N as f32 * TAU;
        let k = 1.0 + rough * [(3.0f32, 0.42f32, 5.0f32), (5.0, 0.30, -7.0), (8.0, 0.20, 9.0)].into_iter().map(|(n, share, quick)| share * (a * n + at * quick + chance(who, n as u32) * TAU).sin()).sum::<f32>();
        (x + a.cos() * r * k, y + a.sin() * r * k)
    };
    Path::of((0..N).map(of).collect())
}

/// Something that's got onto the glass, far bigger on the wall than it is: its head to the right.
fn fly(step: f32) -> (Path, Path) {
    let mut parts = vec![Path::ellipse((0.0, 0.0), 17.0, 13.0), Path::ellipse((-26.0, 0.0), 21.0, 14.0), Path::ellipse((21.0, 0.0), 9.0, 11.0), Path::circle((25.0, -8.0), 6.0), Path::circle((25.0, 8.0), 6.0)];
    for (i, (x, far)) in [(10.0f32, 24.0f32), (0.0, 4.0), (-9.0, -22.0)].into_iter().enumerate() {
        for side in [-1.0f32, 1.0] {
            let swing = (step * TAU + if (i % 2 == 0) == (side > 0.0) { 0.0 } else { PI }).sin() * 7.0;
            parts.push(Path::ribbon(&[(x, side * 6.0), (x + far * 0.6 + swing * 0.5, side * 25.0), (x + far + swing, side * 42.0)], |k| lerp(4.2, 2.0, k)));
        }
    }
    let wing = |side: f32| Path::svg("M6 4C-14 6 -58 14 -66 26C-70 36 -48 38 -30 30C-12 22 4 12 6 4Z").moved(&Map([1.0, 0.0, 0.0, 0.0, side, 0.0]));
    (joined(parts), joined(vec![wing(1.0), wing(-1.0)]))
}

fn split(s: &mut Stage, (wall, shade): (&mut Kept, &mut Shade), (still, of): &mut Still, under: &mut Vec<u8>, at: f32, says: bool, air: &Air) {
    let ((mx, my), small, kick) = (s.middle(), s.small(), air.cue.kick);
    let lit_up = smooth(span(at, 0.0, 0.42));
    let drains = off(span(at, 2.80, 0.68)).powf(0.72);
    if drains > 0.0 {
        under.clear();
        under.extend_from_slice(s.pixels());
    }
    // The lamp's lit, and there's a dish on it with nothing in it yet: a round of plain light, up to the size of the wall.
    const WALL: Rgb = [255, 247, 226];
    let lamp = Paint::Round((mx, my), 470.0, &FALLS.map(|(k, much)| (k, lit(WALL, much - 1.0))));
    if at < 0.44 {
        let r = 12.0 + 520.0 * lit_up;
        s.fill(&Path::circle((mx, my), r), &Map::ID, lamp);
        s.fill(&Path::ring((mx, my), r, 7.0, 0.0, TAU), &Map::ID, faint(INK, 0.55));
        s.fill(&Path::ring((mx, my), r - 11.0, 2.4, 0.0, TAU), &Map::ID, faint(INK, 0.35));
    } else if at <= BEFORE {
        wall.put(s, lamp);
        // While there's nothing else to do.
        shade.more(s, 80);
    }
    // The two of them. They may be anybody, of any size, from two the same to a giant and somebody who comes up to its knee; and they meet
    // where the two together are in the middle, as high as the one can reach up and the other down.
    let big = if air.chance(by::SPLIT) < 0.5 { 0 } else { 1 };
    let apart = air.chance(by::SPLIT + 1);
    let were = [0, 1].map(|i| if i == big { lerp(300.0, 440.0, apart) } else { lerp(262.0, 122.0, apart) });
    let touch = at - BEFORE;
    // How big a shadow is, is how far from the wall they are. As soon as they've touched, the one's come nearer it and the other's gone further
    // off, till there's nothing between them: at pH 4, which is the middle.
    let even = past(span(touch, 0.12, 0.46), 1.5);
    let same = if small { 236.0 } else { 222.0 };
    let tall = were.map(|t| lerp(t, same, even));
    let met = (mx + 0.24 * (were[0] - were[1]) + (air.chance(by::SPLIT + 3) - 0.5) * 30.0, 480.0 - 0.22 * (were[0] + were[1]) - 0.06 * (were[0] - were[1]).abs());
    let meet = (lerp(met.0, mx, even), lerp(met.1, 480.0 - 0.60 * same, even));
    let far = lerp(0.52, 0.43, even);
    // Which of the scale's ends each one is.
    let turned = air.chance(by::SPLIT + 6) < 0.5;
    let sides = if turned { [[4usize, 5, 6], [2, 1, 0]] } else { [[2, 1, 0], [4, 5, 6]] };
    // Four steps in, each, and then they stand, and one holds out a paw, and so does the other. And once they've hold of one another, they dance:
    // over to one side on a beat and to the other on the next, and up on the kick.
    let dances = smooth(span(touch, 0.40, 0.30));
    let sway = if air.cue.beat % 2 == 0 { 1.0 } else { -1.0 } * hop(air.cue.far) * dances;
    let lifts = 18.0 * kick * dances;
    let shadow = |i: usize| {
        let side = if i == 0 { -1.0 } else { 1.0 };
        let come = span(at, 0.10 + i as f32 * 0.05, 0.72);
        let x = meet.0 + (far * tall[i] + 4.0 * (1.0 - even)) * side + (1.0 - lerp(come, out(come), 0.5)) * 330.0 * side;
        let reach = past(span(at, 0.80 + i as f32 * 0.05, 0.26), 1.4);
        let knock = if touch > 0.0 { rung(touch, 3.0, 5.0) } else { 0.0 };
        let up = -9.0 * knock.max(0.0) - lifts;
        let own = (((meet.0 + side) + sway * 16.0 - x).abs() / tall[i], (meet.1 - 480.0 - up * 0.4 - 12.0 * sway.abs()) / tall[i]);
        let perk = smooth(span(touch, 0.0, 0.1)) * (1.0 + 0.8 * knock);
        let path = figure((come * 2.0, 1.0 - smooth(span(come, 0.80, 0.20))), (own, reach), perk, at * 3.0 + i as f32, -0.17 * sway * side + 0.03 * dances);
        path.moved(&Map([-tall[i] * side, 0.0, x, 0.0, tall[i], 482.0 + up]))
    };
    let two = [shadow(0), shadow(1)];
    // Once they've met, they're there to stay.
    const MET: f32 = 1.0;
    let which = Some((Ident::Split, air.seed));
    if touch > 0.0 && !(touch > MET && *of == which && still.shown(s)) {
        // The dyes run: green from where they touched, and what's either side of it out of each of them, in rings, till they meet it.
        let spread = |from: f32, long: f32| past(span(touch, from, long), 1.3).max(0.0);
        let rough = (0.16 * (-touch * 3.4).exp() + 0.03 * kick) * (1.0 - smooth(span(touch, 0.5, MET - 0.5)));
        let then = at.min(BEFORE + MET);
        s.ground(if touch < 0.44 { WALL } else { DYES[3] });
        if touch < 0.44 {
            s.fill(&pool(met, 780.0 * out(span(touch, 0.0, 0.42)) + 6.0, rough * 1.6, then, 1), &Map::ID, DYES[3]);
        }
        for (i, dyes) in sides.into_iter().enumerate() {
            // From behind each one's back: the last of the rings is as wide as leaves a neck of green where they touched.
            let far = 332.0;
            let c = (mx + (far + 30.0) * if i == 0 { -1.0 } else { 1.0 }, 306.0);
            for (n, dye) in dyes.into_iter().enumerate() {
                let r = far * [1.0, 0.72, 0.46][n] * spread(0.05 + n as f32 * 0.09, 0.50);
                if r > 1.0 {
                    let who = (i * 3 + n) as u32 + 5;
                    let p = pool(c, r, rough, then, who);
                    // Dye gathers at its edge as it dries.
                    if !small {
                        s.fill(&p, &Map::ID, lit(DYES[dye], -0.22));
                    }
                    let p = if small { p } else { pool(c, (r - 3.5).max(0.5), rough, then, who) };
                    s.fill(&p, &Map::ID, DYES[dye]);
                }
            }
        }
        shade.fall(s);
        if touch > MET {
            still.keep(s);
            *of = which;
        }
    }
    // What each has of its own goes into the wall, and then it's a shadow like anybody's.
    let gives = smooth(span(touch, 0.02, 0.26));
    for (i, path) in two.iter().enumerate() {
        let (own, next) = (DYES[sides[i][2]], DYES[sides[i][1]]);
        if gives < 1.0 {
            // The glass splits its edge into the next dye.
            s.fill(path, &Map::shift(if i == 0 { -7.0 } else { 7.0 }, -5.0), faint(next, 0.85 * (1.0 - gives)));
        }
        s.fill(path, &Map::ID, mix(own, INK, gives));
    }
    // The name, out of there too, a letter at a time, over their heads.
    let cap = if small { 200.0 } else { 128.0 };
    let (left, top) = (mx - WIDE * cap / 2.0, if small { 14.0 } else { SAFE[1] });
    let floats = |i: usize| {
        let come = past(span(touch, 0.24 + i as f32 * frames(2.5), 0.34), 1.25);
        let m = Map([cap, 0.0, left, 0.0, cap, top]);
        let c = (left + (0.40 + i as f32 * 0.80) * cap, top + 0.62 * cap);
        let m = m.then(Map::scale(come, come).about(c)).then(Map::shift((meet.0 - c.0) * (1.0 - come), (meet.1 - c.1) * (1.0 - come)));
        (m, c, come)
    };
    // The dish is tipped, and it all runs out: its top's a line that rocks, and the name's afloat on it.
    let tips = if air.chance(by::SPLIT + 4) < 0.5 { 1.0 } else { -1.0 };
    let level = move |x: f32| -40.0 + 640.0 * drains + tips * (x - mx) * 0.34 * hop(drains) + 9.0 * (x * 0.021 + at * 11.0).sin() * hop(drains.min(0.9)) + 5.0 * (x * 0.047 - at * 15.0).sin() * hop(drains.min(0.9));
    if drains > 0.0 && under.len() == s.pixels().len() {
        let (w, k) = (s.w, s.k);
        let lines: Vec<f32> = (0..w).map(|x| level((x as f32 + 0.5) / k) * k).collect();
        let (high, low) = lines.iter().fold((f32::MAX, f32::MIN), |(a, b), y| (a.min(*y), b.max(*y)));
        for (y, (row, was)) in s.pixels_mut().chunks_exact_mut(w * 4).zip(under.chunks_exact(w * 4)).enumerate() {
            let y = y as f32;
            if y >= low {
                break;
            }
            if y + 1.0 <= high {
                row.copy_from_slice(was);
                continue;
            }
            for ((p, was), line) in row.as_chunks_mut::<4>().0.iter_mut().zip(was.as_chunks::<4>().0).zip(&lines) {
                let above = line - y;
                if above >= 1.0 {
                    *p = *was;
                } else if above > 0.0 {
                    *p = std::array::from_fn(|c| (f32::from(p[c]) + (f32::from(was[c]) - f32::from(p[c])) * above) as u8);
                }
            }
        }
        // Where the light catches its edge.
        let wide = s.wide();
        let run: Vec<P> = (0..=40).map(|i| i as f32 / 40.0 * wide).map(|x| (x, level(x) + 2.5)).collect();
        s.fill(&Path::ribbon(&run, |_| 5.0), &Map::ID, faint(WHITE, 0.85));
    }
    for (i, letter) in logo().letters.iter().enumerate() {
        let (mut m, c, come) = floats(i);
        if come <= 0.02 {
            continue;
        }
        if drains > 0.0 {
            // As low as what it's floating on, once that's got down to it, and as crooked.
            let y = (level(c.0) + 0.10 * cap - c.1).max(0.0);
            let lean = ((level(c.0 + 40.0) - level(c.0 - 40.0)) / 80.0).atan() * smooth(y / 30.0) + 0.16 * (at * 7.0 + i as f32 * 2.0).sin() * smooth(y / 60.0);
            m = m.then(Map::turn(lean).about(c)).then(Map::shift(0.0, y));
        }
        s.fill(letter, &m.then(Map::shift(6.0, 7.0)), faint(INK, 0.5));
        s.fill(letter, &m, WHITE);
    }
    if says && drains <= 0.0 {
        motto(s, (mx + 70.0, top + cap + 13.0), smooth(span(touch, 0.70, 0.26)) * (1.0 - smooth(span(at, 2.64, 0.14))), WHITE, INK);
    }
    // One time in twelve, there's a fly on the glass.
    if air.chance(by::SPLIT + 5) < WRONG && !small && drains <= 0.0 {
        // It goes a little way, and stops, and goes on: up the side, clear of the two of them and of the name.
        let k = span(touch, 0.55, 1.15) * 5.0;
        let gone = (k.floor() + smooth(k.fract() * 1.8)) / 5.0;
        let (x, y) = (s.wide() - 70.0 + 16.0 * (gone * 5.0).sin(), lerp(570.0, -110.0, gone));
        let (body, wings) = fly(gone * 14.0);
        let m = Map::scale(1.35, 1.35).then(Map::turn(0.22 * (gone * 5.0).cos() - FRAC_PI_2)).then(Map::shift(x, y));
        s.fill(&wings, &m, faint([30, 22, 44], 0.42));
        s.fill(&body, &m, faint([16, 12, 26], 0.94));
    }
}

// --- A video ----------------------------------------------------------------------------------------------------------------------------

/// How loud the `i`th seventh of all that's heard is, the lowest first; less of it when there's not been much going on.
fn heard(air: &Air, i: usize) -> f32 {
    let bands = &air.cue.bands;
    let (from, to) = (i * bands.len() / 7, ((i + 1) * bands.len() / 7).min(bands.len()));
    let sum: f32 = bands[from.min(to)..to].iter().sum();
    (sum / (to - from.min(to)).max(1) as f32).clamp(0.0, 1.2) * (0.5 + 0.5 * air.heat.clamp(0.0, 1.0))
}

/// The seven of them go round a corner of the picture, as they do between two: red in the corner itself and violet furthest out, each as wide as
/// its share of the song's loud, so that they swell and shrink with it; and every kick goes out through them like a ring in a pond. What's
/// printed of the picture is printed on their paper, in their ink: never quite black, and never quite white.
fn stripes_round(s: &mut Stage, air: &Air) {
    let much = 1.0 - air.bare.clamp(0.0, 1.0);
    if much <= 0.01 {
        return;
    }
    curved(s, |c, v| lerp(v, f32::from(INK[c]) / 255.0 * 1.25 + v * (f32::from(CREAM[c]) - f32::from(INK[c]) * 1.25) / 255.0 - 0.05 * (v * TAU).sin(), much * 0.7));
    let cue = air.cue;
    let kick = cue.kick.clamp(0.0, 1.0);
    let right = air.chance(by::TREAT) < 0.5;
    let (corner, from) = if right { ((s.wide(), 0.0), FRAC_PI_2) } else { ((0.0, 0.0), 0.0) };
    let wave = (1.0 - kick) * 10.0;
    // How far out each goes to: from the inside, the last of them a little past what's under it.
    let mut r = 0.0;
    let out: [f32; 7] = std::array::from_fn(|i| {
        // As the ring gets to it, it's wider for a moment.
        let ring = (-((i as f32 - wave) / 1.1).powi(2)).exp() * kick.sqrt();
        r += (if i == 0 { 20.0 } else { 6.0 } + 17.0 * heard(air, i) + 6.0 * ring) * much;
        r
    });
    // Off the picture by the thickness of their paper; then from the outside in, each on the one before.
    let round = |r: f32| Path::ring(corner, r / 2.0, r, from - 0.05, from + FRAC_PI_2 + 0.05);
    if !s.small() {
        s.fill(&round(out[6]), &Map::shift(if right { -4.0 } else { 4.0 }, 6.0), faint(INK, 0.34));
    }
    for (r, dye) in out.into_iter().zip(DYES).rev() {
        s.fill(&round(r), &Map::ID, dye);
        if !s.small() {
            s.fill(&Path::ring(corner, r - 1.6, 1.8, from - 0.05, from + FRAC_PI_2 + 0.05), &Map::ID, faint(lit(dye, 0.4), 0.6));
        }
    }
}

/// How much further than the rest of it dye's gone, on one of a paper's fibres: 0 to 1.
fn wick(who: u32, k: u32) -> f32 {
    chance(who, k) * 0.6 + chance(who, k / 3 + 90) * 0.4
}

// --- Credits ----------------------------------------------------------------------------------------------------------------------------

/// The box a strip `wide` by `tall` has wet as far along as `front`, from its left end: its front goes along its fibres.
fn wet([x, y, wide, tall]: [f32; 4], front: f32, who: u32, rough: f32) -> Path {
    let mut run = vec![(x, y), (x, y + tall)];
    run.extend((0..=12).rev().map(|k| (front.min(x + wide) + (wick(who, k) - 0.5) * 13.0 * rough, y + tall * k as f32 / 12.0)));
    run.iter_mut().for_each(|p| p.0 = p.0.clamp(x, x + wide));
    Path::of(run)
}

/// A song's name, set: what it says, how tall it wanted to be, and its lines and how tall they are.
struct Titled {
    text: String,
    cap: f32,
    lines: Vec<Rc<Word>>,
    fits: f32,
}

impl Titled {
    /// On one line if it's still a title there, and on two if not; and one that's too long for that is cut short.
    fn new(text: &str, cap: f32, wide: f32) -> Titled {
        let (one, fits) = fitted(&LOUD, text, cap, 10.0, wide, 0.03);
        let two = [20.0, 18.0, 16.0, 14.0, 12.0].into_iter().filter(|c| fits < 18.0 && *c > fits + 1.0).find_map(|c| {
            let lines = wrapped(&LOUD, text, wide / c, 0.03);
            (lines.len() == 2 && lines.iter().all(|l| l.wide * c <= wide + 1.0)).then_some((lines, c))
        });
        let (lines, fits) = two.unwrap_or_else(|| (vec![one], fits));
        Titled { text: text.to_string(), cap, lines, fits }
    }
}

/// The song's lines, on strips of test paper. At its start its name takes up acid: the yellow goes along it first, then the orange, and the red
/// over all of it but the end. At its close it's red already, and a drop of something falls on it, and it goes back up the scale from there:
/// it's as far as violet by the time the song's over.
fn credits(s: &mut Stage, keep: &mut Option<Titled>, lines: &Lines, t: f32, left: f32, air: &Air) {
    let [x0, _, x1, y1] = SAFE;
    // They're put down by hand: never quite as far along, as fast, or as soon after one another.
    let nudge = |n: u32| air.chance(by::CREDITS + n);
    let (x0, quick, apart) = (x0 + 14.0 * nudge(0), frames(7.0 + 4.0 * nudge(1)), frames(2.0 + 3.0 * nudge(2)));
    // One title in twelve lands crooked, until somebody straightens it.
    let crooked = if !lines.closing && nudge(3) < WRONG { -3.0f32.to_radians() * (1.0 - past(span(t, frames(40.0), frames(8.0)), 1.4)) } else { 0.0 };
    let closing = usize::from(lines.closing);
    // Each is a hair taller than its row, for no video to show between two of them.
    let mut low = y1 - 0.5;
    let rows: [(&str, f32, f32, usize); 4] = [(if lines.closing { lines.by } else { "" }, 11.0, 26.0, 3), (lines.source, 11.0, 26.0, 2), (lines.artist, 15.0, 34.0, 1), (lines.title, [25.0, 28.0][closing], [50.0, 58.0][closing], 0)];
    let mut title = None;
    let most = x1 - x0 - 150.0;
    for (text, cap, tall, n) in rows.into_iter().filter(|l| !l.0.trim().is_empty()) {
        if n == 0 && keep.as_ref().is_none_or(|k| k.text != text || k.cap != cap) {
            *keep = Some(Titled::new(text, cap, most));
        }
        let (set, cap) = match keep {
            Some(k) if n == 0 => (k.lines.clone(), k.fits),
            _ => {
                let (w, cap) = fitted(&LABEL, text, cap, 10.0, most, 0.05);
                (vec![w], cap)
            }
        };
        let pad = tall * 0.36;
        let pitch = cap * 1.36;
        let tall = if set.len() > 1 { tall.max(cap + pitch * (set.len() - 1) as f32 + 22.0) } else { tall };
        let y = low - tall;
        low = y;
        let since = t - n as f32 * apart;
        let gone = off(span(frames(11.0) - (left - 3usize.saturating_sub(n) as f32 * frames(1.6)), 0.0, frames(9.0)));
        if since <= 0.0 || gone >= 1.0 {
            continue;
        }
        let wide = (set.iter().map(|w| w.wide).fold(0.0, f32::max) * cap + pad * 2.0).max(if n == 0 && lines.closing { 320.0 } else { 0.0 });
        let x = x0 + [0.0, 14.0, 14.0, 14.0][n];
        // In from beyond the edge, a little too far, and back the way it came.
        let tip = Map::turn(if n == 0 { crooked } else { 0.0 }).about((x + 20.0, y + tall));
        let come = move |t: f32| Map::shift((past(span(t, 0.0, quick), 1.1) - 1.0) * (x + wide + 30.0) - gone * (x + wide + 40.0), 0.0).then(tip);
        let m = come(since);
        let strip = Path::rect(x, y, wide, tall + 0.5);
        s.fill(&strip, &m.then(Map::shift(4.0, 5.0)), faint(INK, 0.35));
        let first = y + (tall - cap - pitch * (set.len() - 1) as f32) / 2.0;
        let said = set.iter().enumerate().map(|(i, w)| (w.path(), put(x + pad, first + pitch * i as f32, cap, 0.0).then(m)));
        let who = air.seed.wrapping_add(500);
        let paper = [x, y, wide, tall + 0.5];
        match n {
            0 if lines.closing => {
                s.moving(&strip, since, come, RED);
                let far = span(t, 0.78, (t + left - 1.5).max(1.0));
                let front = |i: usize| x + 26.0 + (wide - 26.0) * ((far * 1.85 - (i as f32 - 1.0) * 0.16).max(0.0)).powf(0.75);
                for (i, dye) in DYES.into_iter().enumerate().skip(1) {
                    if t > 0.78 + i as f32 * 0.05 {
                        s.fill(&wet(paper, front(i), who.wrapping_add(i as u32), 1.0), &m, dye);
                    }
                }
                // White on all of them but the yellow.
                let (from, to, shift) = (front(3), front(2), m.0[2]);
                for (path, at) in said {
                    s.each(&path, &at, How::Over, |x, _| (if far > 0.0 && (from..to).contains(&(x - shift)) { INK } else { WHITE }, 1.0));
                }
                title = Some((x + 26.0, y));
            }
            0 => {
                s.moving(&strip, since, come, CREAM);
                let soaks = out(span(since, frames(9.0), 0.75));
                let front = |far: f32| x - 14.0 + (wide * far + 14.0) * soaks;
                let rough = (1.0 - (soaks - 0.6).max(0.0) * 2.0).max(0.25);
                for (i, (c, far)) in [(DYES[2], 1.0), (DYES[1], 0.985 - 16.0 / wide), (RED, 0.985 - 34.0 / wide)].into_iter().enumerate() {
                    if soaks > 0.0 {
                        s.fill(&wet(paper, front(far), who.wrapping_add(i as u32), rough), &m, c);
                    }
                }
                let red = front(0.985 - 34.0 / wide) + m.0[2];
                for (path, at) in said {
                    s.each(&path, &at, How::Over, |x, _| (if x < red { WHITE } else { INK }, 1.0));
                }
                if !lines.closing && nudge(3) < WRONG {
                    title = Some((x + wide, y));
                }
            }
            1 => {
                s.moving(&strip, since, come, INK);
                said.for_each(|(path, at)| s.fill(&path, &at, WHITE));
            }
            2 => {
                s.moving(&strip, since, come, CREAM);
                said.for_each(|(path, at)| s.fill(&path, &at, INK));
            }
            _ => {
                s.moving(&strip, since, come, WHITE);
                said.for_each(|(path, at)| s.fill(&path, &at, RED));
            }
        }
    }
    let Some((x, y)) = title else { return };
    if lines.closing {
        // The drop, and what's thrown up where it lands.
        if (0.46..0.78).contains(&t) {
            let place = |t: f32| {
                let k = span(t, 0.46, 0.32);
                Map([64.0, 0.0, x - DROP.0 * 64.0, 0.0, 64.0 * (1.0 + 0.6 * k), y + 20.0 - 200.0 * (1.0 - k * k) - DROP.1 * 64.0 * (1.0 + 0.6 * k)])
            };
            s.fill(&logo().drop, &place(t).then(Map::shift(3.0, 4.0)), faint(INK, 0.3 * span(t, 0.46, 0.1)));
            s.moving(&logo().drop, t, place, faint(DYES[6], span(t, 0.46, 0.06)));
        }
        let k = span(t, 0.78, 0.5);
        if k > 0.0 && k < 1.0 {
            for i in 0..7u32 {
                let (dx, up) = ((i as f32 - 3.0) * 13.0 + 6.0 * chance(i, 8), 46.0 + 40.0 * chance(i, 9));
                s.fill(&Path::circle((x + dx * k, y + 6.0 - up * 4.0 * k * (0.62 - k)), 4.6 * (1.0 - k * 0.7)), &Map::ID, DYES[6]);
            }
        }
    } else {
        // Up from below, a finger to the end of it, and away.
        let k = smooth(span(t, frames(32.0), frames(8.0))) * (1.0 - smooth(span(t, frames(56.0), frames(9.0))));
        if k > 0.0 {
            let push = 1.0 - past(span(t, frames(40.0), frames(8.0)), 1.4);
            let m = Map::turn(1.05).then(put(x - 34.0 + (1.0 - k) * 190.0, y + 50.0 + 4.0 - (x - 84.0) * 0.052 * push + (1.0 - k) * 210.0, 0.62, 0.0));
            let [paw, cuff, sleeve] = hand();
            for (path, c) in [(sleeve, WHITE), (cuff, DYES[4]), (paw, [246, 172, 164])] {
                s.fill(&path, &m.then(Map::shift(4.0, 5.0)), faint(INK, 0.35));
                s.fill(&path, &m, c);
            }
        }
    }
}

// --- Something true ---------------------------------------------------------------------------------------------------------------------

/// What's up: what it says, set, and where.
struct Told {
    text: String,
    lines: Vec<Rc<Word>>,
    /// The middle of its round, and which way the rest of it goes from there.
    at: P,
    way: f32,
}

/// How wide its lines may be, in units, and how tall their capitals are.
const TOLD_WIDE: f32 = 305.0;
const TOLD_CAP: f32 = 13.0;
/// How big its round is.
const ROUND: f32 = 37.0;

/// The box a label is, `within` it by so much: a quarter of a round bitten out of each corner.
fn label([x, y, w, h]: [f32; 4], within: f32) -> Path {
    let bite = (13.0 - within * 0.25).min(w / 2.0).min(h / 2.0).max(0.0);
    let [l, t, r, b] = [x + within, y + within, (x + w - within).max(x + within), (y + h - within).max(y + within)];
    let mut run = Vec::with_capacity(36);
    for (i, (cx, cy)) in [(l, t), (r, t), (r, b), (l, b)].into_iter().enumerate() {
        // Round the corner's own point, the way that leaves it out.
        run.extend((0..=8).map(|k| (1.0 + i as f32 - k as f32 / 8.0) * FRAC_PI_2).map(|a| (cx + a.cos() * bite, cy + a.sin() * bite)));
    }
    Path::of(run)
}

/// Something true, popping up: a round with something of the laboratory's at work in it, a ring thrown out from that, and what's true coming
/// out of it.
fn fact(s: &mut Stage, keep: &mut Option<Told>, text: &str, t: f32, left: f32, air: &Air) {
    if text.trim().is_empty() {
        return;
    }
    if keep.as_ref().is_none_or(|k| k.text != text || t < 0.05) {
        let lines = wrapped(&LABEL, text, TOLD_WIDE / TOLD_CAP, 0.02);
        let [x0, y0, x1, y1] = SAFE;
        let wide = lines.iter().map(|w| w.wide).fold(0.0, f32::max) * TOLD_CAP + ROUND * 2.0 + 44.0;
        let tall = (lines.len() as f32 * TOLD_CAP * 1.62 + 30.0).max(ROUND * 2.0 + 12.0);
        // The four places it may be, the first of them another each time: where there's the least of anybody's face.
        let places = [(x0 + ROUND + 4.0, y1 - ROUND - 66.0, 1.0), (x0 + 92.0, y0 + ROUND + 26.0, 1.0), (x1 - ROUND - 4.0, y0 + ROUND + 26.0, -1.0), (x1 - ROUND - 4.0, 268.0, -1.0)];
        let hides = |(x, y, way): (f32, f32, f32)| {
            let (l, r) = if way > 0.0 { (x - ROUND, x - ROUND + wide) } else { (x + ROUND - wide, x + ROUND) };
            air.heads.iter().map(|((hx, hy), size)| {
                let half = size * 0.62 + 8.0;
                ((hx + half).min(r) - (hx - half).max(l)).max(0.0) * ((hy + half).min(y + tall / 2.0) - (hy - half).max(y - tall / 2.0)).max(0.0)
            }).sum::<f32>()
        };
        let from = (air.chance(by::FACT) * 4.0) as usize;
        let (x, y, way) = (0..4).map(|i| places[(from + i) % 4]).fold(None, |best: Option<(f32, (f32, f32, f32))>, p| {
            let h = hides(p);
            if best.is_none_or(|(b, _)| h < b - 1.0) { Some((h, p)) } else { best }
        }).map_or(places[0], |(_, p)| p);
        *keep = Some(Told { text: text.to_string(), lines, at: (x, y), way });
    }
    let Some(Told { lines, at: (cx, cy), way, .. }) = keep else { return };
    let (cx, cy, way, r) = (*cx, *cy, *way, ROUND);
    let c = DYES[[0, 5, 1, 4, 6][(air.chance(by::FACT + 1) * 5.0) as usize % 5]];
    let leave = off(span(0.34 - left, 0.0, 0.24));
    let grown = sprung(t, 2.6, 8.5) * (1.0 - off(span(0.12 - left, 0.0, 0.12)));
    if grown <= 0.02 {
        return;
    }
    let pitch = TOLD_CAP * 1.62;
    let said = lines.iter().map(|w| w.wide).fold(0.0, f32::max) * TOLD_CAP;
    let wide = said + r + 40.0;
    let tall = lines.len() as f32 * pitch + 30.0;
    let run = past(span(t, frames(7.0), frames(7.0)), 1.5) * (1.0 - leave);
    if run > 0.0 {
        // A bottle's label: a bite out of each of its corners, and two lines round it.
        let (w, top) = (wide * run, cy - tall / 2.0);
        let x = if way > 0.0 { cx } else { cx - w };
        s.fill(&label([x, top, w, tall], 0.0), &Map::shift(4.0, 5.0), faint(INK, 0.45));
        s.fill(&label([x, top, w, tall], 0.0), &Map::ID, CREAM);
        s.fill(&cut_from(label([x, top, w, tall], 4.0), label([x, top, w, tall], 6.6)), &Map::ID, lit(c, -0.12));
        s.fill(&cut_from(label([x, top, w, tall], 8.6), label([x, top, w, tall], 9.6)), &Map::ID, lit(c, -0.12));
        if run > 0.9 {
            let x = if way > 0.0 { cx + r + 14.0 } else { cx - r - 14.0 - said };
            for (i, line) in lines.iter().enumerate() {
                s.say(line, (x, top + 15.0 + (pitch - TOLD_CAP) / 2.0 + i as f32 * pitch), TOLD_CAP, Set::Left, INK);
            }
        }
    }
    // The ring: out from the round, thinner as it goes.
    let ring = span(t, frames(3.0), frames(11.0));
    if ring > 0.0 && ring < 1.0 {
        s.fill(&Path::ring((cx, cy), lerp(r, r * 2.1, out(ring)), 9.0 * (1.0 - ring), 0.0, TAU), &Map::ID, faint(WHITE, 0.9));
    }
    let m = put(cx, cy, grown, (1.0 - out(span(t, 0.0, 0.4))) * -1.2 * way);
    s.fill(&Path::circle((0.0, 0.0), r + 4.0), &m.then(Map::shift(4.0, 5.0)), faint(INK, 0.45));
    s.fill(&Path::circle((0.0, 0.0), r + 4.0), &m, CREAM);
    s.fill(&Path::circle((0.0, 0.0), r), &m, c);
    s.fill(&Path::ring((0.0, 0.0), r - 4.0, 2.0, 0.0, TAU), &m, lit(c, 0.55));
    at_work(s, (air.chance(by::FACT + 2) * 6.0) as usize, &m, c, air);
}

/// What's in the round: something off the bench, going by the song.
fn at_work(s: &mut Stage, which: usize, m: &Map, c: Rgb, air: &Air) {
    let cue = air.cue;
    let turn = (cue.beat % 840) as f32;
    match which {
        0 => {
            // A tuning fork, struck by the kick: it's in two places at once until it's stopped ringing.
            let m = Map::turn(0.30).then(*m);
            let fork = |bend: f32| {
                let arm = |side: f32| -> Vec<P> { (0..=8).map(|i| i as f32 / 8.0).map(|k| (side * (8.0 + bend * (1.0 - k).powi(2) * side), -25.0 + 25.0 * k)).collect() };
                let round: Vec<P> = (1..=9).map(|i| i as f32 / 10.0 * PI).map(|a| (-8.0 * a.cos(), 8.0 * a.sin())).collect();
                let mut all = arm(-1.0);
                all.extend(round);
                all.extend(arm(1.0).into_iter().rev());
                joined(vec![Path::ribbon(&all, |_| 5.4), Path::rect(-2.6, 7.0, 5.2, 19.0), Path::circle((0.0, 26.0), 4.2)])
            };
            let rings = 3.4 * cue.kick;
            s.fill(&fork(0.0), &m.then(Map::shift(2.0, 2.5)), faint(INK, 0.45));
            for side in [-1.0f32, 1.0] {
                s.fill(&fork(side * rings), &m, faint(WHITE, 0.55));
            }
            s.fill(&fork(rings * 0.4 * ((cue.t % std::f64::consts::TAU) as f32 * 90.0).sin()), &m, WHITE);
            for (side, from) in [(1.0f32, -FRAC_PI_2 * 0.5), (-1.0, PI - FRAC_PI_2 * 0.5)] {
                for n in 0..2 {
                    s.fill(&Path::ring((side * 6.0, -18.0), 12.0 + n as f32 * 6.0 + 4.0 * (1.0 - cue.kick), 2.0, from, from + FRAC_PI_2), &m, faint(WHITE, 0.9 * cue.kick));
                }
            }
        }
        1 => {
            // A centrifuge from above, a seventh of the way round every beat: seven tubes, a dye in each.
            let m = Map::turn((turn + out(cue.far * 1.6)) / 7.0 * TAU).then(*m);
            s.fill(&Path::circle((0.0, 0.0), 29.0), &m, INK);
            s.fill(&Path::ring((0.0, 0.0), 26.5, 1.4, 0.0, TAU), &m, [84, 76, 104]);
            for (i, dye) in DYES.into_iter().enumerate() {
                let m = Map::turn(i as f32 / 7.0 * TAU).then(m);
                s.fill(&Path::round(-3.8, -25.0, 7.6, 17.0, 3.8), &m, WHITE);
                s.fill(&Path::round(-2.5, -23.8, 5.0, 11.0, 2.5), &m, dye);
            }
            s.fill(&Path::circle((0.0, 0.0), 6.5), &m, CREAM);
            s.fill(&Path::circle((0.0, -0.0), 2.2), &m, INK);
        }
        2 => {
            // A flask, as full as the song's loud, and coming to the boil on the kick.
            let m = Map::turn(0.07 * cue.kick * if cue.kicks % 2 == 0 { 1.0 } else { -1.0 }).about((0.0, 24.0)).then(*m);
            let glass = Path::svg("M-6 -27H6V-24H4.5V-10L21 19C22.3 23.7 20.7 26 16 26H-16C-20.7 26 -22.3 23.7 -21 19L-4.5 -10V-24H-6Z");
            let top = lerp(19.0, -4.0, air.heat.clamp(0.0, 1.0));
            // As wide as the flask is there.
            let half = |y: f32| 4.5 + (y + 10.0).max(0.0) * 0.57 - 2.4;
            s.fill(&glass, &m.then(Map::shift(2.0, 2.5)), faint(INK, 0.45));
            s.fill(&glass, &m, WHITE);
            let dye = if c == RED { DYES[2] } else { RED };
            let slop = 2.2 * cue.kick * if cue.kicks % 2 == 0 { 1.0 } else { -1.0 };
            s.fill(&Path::of(vec![(-half(top), top + slop), (half(top), top - slop), (half(19.0), 19.0), (15.0, 23.5), (-15.0, 23.5), (-half(19.0), 19.0)]), &m, dye);
            for i in 0..5u32 {
                let k = ((cue.t * f64::from(0.7 + 0.5 * chance(i, 21))).fract() as f32 + chance(i, 22)).fract();
                s.fill(&Path::circle(((chance(i, 23) - 0.5) * 18.0 * (1.0 - k * 0.6), lerp(21.0, top - 9.0, k)), (1.4 + 1.8 * chance(i, 24)) * hop(k).max(0.1)), &m, lit(dye, 0.55));
            }
        }
        3 => {
            // A burner: its flame's as high as the song's loud.
            let high = 13.0 + 15.0 * cue.loud.clamp(0.0, 1.0) + 6.0 * cue.kick;
            let sway = 2.6 * wiggle(41, (cue.t % 3600.0) as f32, 7.0);
            let flame = |k: f32| Path::svg("M0 -1C.34 -.62 .44 -.40 .40 -.18C.36 0 .2 .06 0 .06C-.2 .06 -.36 0 -.40 -.18C-.44 -.40 -.34 -.62 0 -1Z").moved(&Map([high * 0.72 * k, -sway * k, 0.0, 0.0, high * k, 1.0]));
            s.fill(&joined(vec![Path::rect(-4.6, 0.0, 9.2, 20.0), Path::rect(-14.0, 20.0, 28.0, 6.0), Path::rect(-6.4, 9.0, 12.8, 5.0)]), &m.then(Map::shift(2.0, 2.5)), faint(INK, 0.45));
            s.fill(&flame(1.0), m, if c == DYES[1] { DYES[2] } else { DYES[1] });
            s.fill(&flame(0.72), m, DYES[2]);
            s.fill(&flame(0.42), m, WHITE);
            s.fill(&joined(vec![Path::rect(-4.6, 0.0, 9.2, 20.0), Path::rect(-14.0, 20.0, 28.0, 6.0)]), m, WHITE);
            s.fill(&Path::rect(-6.4, 9.0, 12.8, 5.0), m, INK);
        }
        4 => {
            // A meter, its needle over at the red for what's loud.
            s.fill(&Path::circle((0.0, 0.0), 28.0), m, INK);
            s.fill(&Path::circle((0.0, 0.0), 25.0), m, WHITE);
            let at = |k: f32| PI * (0.86 + 1.28 * k);
            for (i, dye) in DYES.into_iter().enumerate() {
                let k = (6 - i) as f32 / 7.0;
                s.fill(&Path::ring((0.0, 0.0), 18.5, 7.0, at(k), at(k + 1.0 / 7.0) - 0.05), m, dye);
            }
            let (sin, cos) = at((cue.loud * 0.86 + 0.10 * cue.kick).clamp(0.02, 0.98)).sin_cos();
            s.fill(&Path::of(vec![(cos * 21.0, sin * 21.0), (-sin * 2.4 - cos * 5.0, cos * 2.4 - sin * 5.0), (sin * 2.4 - cos * 5.0, -cos * 2.4 - sin * 5.0)]), m, INK);
            s.fill(&Path::circle((0.0, 0.0), 4.2), m, INK);
            s.fill(&Path::rect(-9.0, 12.0, 18.0, 4.0), m, INK);
        }
        _ => {
            // A dropper: a drop on every beat, and where it lands.
            let k = cue.far.clamp(0.0, 1.0);
            let squeeze = 1.0 - 0.28 * hop((k * 3.0).min(1.0));
            let glass = joined(vec![Path::rect(-3.6, -14.0, 7.2, 14.0), Path::of(vec![(-3.6, -0.5), (3.6, -0.5), (1.4, 8.0), (-1.4, 8.0)])]);
            let bulb = Path::ellipse((0.0, -21.0), 7.6 * squeeze, 7.6).and(Path::rect(-5.2, -16.0, 10.4, 3.4));
            let m = Map::shift(0.0, -2.0).then(*m);
            s.fill(&glass, &m.then(Map::shift(2.0, 2.5)), faint(INK, 0.45));
            s.fill(&glass, &m, WHITE);
            let dye = if c == RED { DYES[2] } else { RED };
            s.fill(&Path::rect(-2.0, -11.0 + 3.0 * k, 4.0, 13.0 - 3.0 * k), &m, dye);
            s.fill(&joined(vec![bulb]), &m, INK);
            let y = 8.0 + 16.0 * k * k;
            s.fill(&logo().drop, &Map([26.0, 0.0, -DROP.0 * 26.0, 0.0, 26.0, y - DROP.1 * 26.0]).then(m), WHITE);
            s.fill(&Path::ellipse((0.0, 26.5), 6.0 + 15.0 * out(k), 1.6 + 2.4 * out(k)), &m, faint(WHITE, 0.85 * (1.0 - k)));
        }
    }
}

// --- The corner, and a song that's paused -----------------------------------------------------------------------------------------------------

/// The channel's name in the corner, standing off the picture as it does off the stripes; in its drop how acid it is, which is how loud; and the
/// drop jumps on a kick.
fn bug(s: &mut Stage, much: f32, air: &Air) {
    if much <= 0.0 {
        return;
    }
    let m = put(BUG.0, BUG.1, BUG_CAP, 0.0);
    let (kick, loud) = (air.cue.kick.clamp(0.0, 1.0), air.cue.loud.clamp(0.0, 1.0));
    s.fill(&pulled(&logo().all.moved(&m), -BUG_FALLS.0, BUG_FALLS.1), &Map::ID, faint(INK, 0.80 * much));
    s.fill(&logo().all, &m, faint(WHITE, much));
    // What it's in is dark, for its color to be seen by; and it fills with it.
    s.fill(&logo().drop, &m, faint(INK, much));
    let k = lerp(0.62, 0.92, loud) + 0.34 * kick;
    s.fill(&logo().drop, &Map::scale(k, k).about((DROP.0, 0.70)).then(m), faint(lit(dye(loud), 0.06), much));
}

/// The song's stopped, so nothing's acid any more: the picture's gone to pH 7, and that's what's missing from the scale. Two bars, and the word for
/// it.
fn paused(s: &mut Stage, text: &str) {
    let neutral: [(f32, Rgb); 5] = [(0.0, [22, 12, 40]), (0.30, lit(DYES[6], -0.18)), (0.58, mix(DYES[6], DYES[5], 0.45)), (0.80, [176, 170, 214]), (1.0, CREAM)];
    dyed(s, 0.86, |k| along(&neutral, k));
    scale(s, if s.small() { 66.0 } else { SCALE }, 6, |i| if i == 6 { 0.0 } else { 1.0 }, 0.85);
    if s.small() {
        return;
    }
    let [x0, _, _, y1] = SAFE;
    let (tall, y) = (50.0, y1 - 50.0);
    let (w, cap) = fitted(&LABEL, text, 21.0, 10.0, 300.0, 0.12);
    let wide = w.wide * cap + 90.0;
    s.fill(&Path::rect(x0 + 4.0, y + 5.0, wide, tall), &Map::ID, faint(INK, 0.35));
    s.fill(&Path::rect(x0, y, wide, tall), &Map::ID, CREAM);
    s.fill(&Path::rect(x0, y, 54.0, tall), &Map::ID, RED);
    s.fill(&Path::rect(x0 + 17.0, y + 13.0, 7.0, 24.0).and(Path::rect(x0 + 30.0, y + 13.0, 7.0, 24.0)), &Map::ID, WHITE);
    s.say(&w, (x0 + 71.0, y + (tall - cap) / 2.0), cap, Set::Left, INK);
}
