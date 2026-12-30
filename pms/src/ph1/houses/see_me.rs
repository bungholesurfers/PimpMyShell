//! SEE ME: a page of an exercise book: his blue pen, her red marks.
//!
//! Their rules, which are what it looks like:
//! - Ink can't be taken back. Nothing fades and nothing's rubbed out: what's wrong is crossed out, and what's to go goes with its paper, which is
//!   turned, torn, or gone through.
//! - His blue's never still: everything of his is four drawings of the same thing, four thirtieths of a second each. Her red's put down once, in
//!   one go, and then it's dead still.
//! - His hatching leans the wrong way (`\`), as a left hand's does, and that hand drags his ink to the right.
//! - He can't draw hands, so everybody's are in their pockets.

use std::f32::consts::{PI, TAU};
use std::rc::Rc;

use super::super::house::{Air, House, Lines, Mark, Span, curved};
use super::super::look::{Kept, WIDE, cast_for, fitted, logo, wrapped};
use crate::feed::fonts::{Cast, Cut, NORMAL};
use crate::feed::motion::ease::{chance, frames, hop, lerp, off, out, smooth, span};
use crate::feed::motion::ink::{Eye, Path, put};
use crate::feed::motion::letters::{Word, word};
use crate::feed::motion::sheet::{Flat, Sheet, cloud};
use crate::feed::motion::{How, Look, Paint, Stage, faint};
use crate::feed::pic::{Rect, Rgb, mix};
use crate::feed::safe;
use crate::feed::shape::{self, Map, P};
use crate::lang::ph1 as t;

const PAPER: Rgb = [251, 248, 236];
const RULE: Rgb = [169, 198, 222];
const MARGIN: Rgb = [229, 138, 155];
/// His pen: once over, twice, and as often as it takes.
const BLUE: Rgb = [35, 56, 160];
const TWICE: Rgb = [26, 40, 120];
const RED: Rgb = [211, 20, 43];
/// What a photocopier leaves.
const PRINT: Rgb = [52, 50, 58];
/// No ink.
const WHITE: Rgb = [255, 255, 255];

/// How far apart the rules are, where the first is, and where the margin's line is: for what he draws in the margin to be in action safe.
const PITCH: f32 = 24.0;
const FIRST: f32 = 60.0;
const EDGE: f32 = 96.0;

/// Where that line is on a set, which is seen whole, too.
fn edge(small: bool) -> f32 {
    if small { 84.0 } else { EDGE }
}

/// The picture's safe areas.
const ACTION: Rect = safe::action(640, 480);
const TITLE: Rect = safe::title(640, 480);
/// Which way his hatching goes: down to the right.
const LEAN: f32 = 50.0 * PI / 180.0;

static HIS: Cast = Cast { role: "SEE ME's writing, his", cuts: &[Cut::new("Segoe Print", 400, NORMAL), Cut::new("Ink Free", 400, NORMAL), Cut::new("Comic Sans MS", 400, NORMAL), Cut::new("Arial", 400, NORMAL)], track: 0.0 };
static HERS: Cast = Cast { role: "SEE ME's writing, hers", cuts: &[Cut::new("Segoe Script", 700, NORMAL), Cut::new("Segoe Print", 700, NORMAL), Cut::new("Arial", 700, NORMAL)], track: 0.0 };
static PRINTED: Cast = Cast { role: "SEE ME's print", cuts: &[Cut::new("Times New Roman", 400, NORMAL), Cut::new("Georgia", 400, NORMAL), Cut::new("Arial", 400, NORMAL)], track: 0.0 };
static HEADING: Cast = Cast { role: "SEE ME's headings", cuts: &[Cut::new("Times New Roman", 700, NORMAL), Cut::new("Georgia", 700, NORMAL), Cut::new("Arial", 700, NORMAL)], track: 0.0 };

// --- A pen ------------------------------------------------------------------------------------------------------------------------------------

/// Which of his four drawings it is, `t` seconds along.
fn drawing(t: f32) -> u32 {
    (t * 7.5).floor().rem_euclid(4.0) as u32
}

/// Never far from 0, and smooth along `s`: -1 to 1, a turn or so for each 1 of it.
fn wander(who: u32, s: f32) -> f32 {
    let i = s.floor();
    let n = |i: f32| chance(who, i as i32 as u32) * 2.0 - 1.0;
    lerp(n(i), n(i + 1.0), smooth(s - i))
}

/// A line a pen makes: where it goes, and how heavily.
#[derive(Clone, Debug)]
struct Stroke {
    points: Vec<P>,
    wide: f32,
    long: f32,
    /// Its own number, for it to wander as no other does.
    who: u32,
}

impl Stroke {
    fn new(points: Vec<P>, wide: f32, who: u32) -> Stroke {
        let long = points.windows(2).map(|p| (p[1].0 - p[0].0).hypot(p[1].1 - p[0].1)).sum();
        Stroke { points, wide, long, who }
    }

    /// It as it's drawn the `n`th time, as far as `upto` along it, added to `out`: never quite where it was, or quite as thick, `far` units off
    /// at the most.
    fn drawn(&self, out: &mut Path, n: u32, upto: f32, far: f32) {
        let end = self.long.min(upto);
        if self.points.len() < 2 || end <= 0.0 {
            return;
        }
        let key = self.who.wrapping_mul(131) ^ (n + 1).wrapping_mul(0x51f1);
        let wide = |s: f32| {
            // Pressed as it lands, lighter as it leaves.
            let k = s / self.long.max(1.0);
            self.wide * (1.0 + 0.10 * wander(key ^ 3, s / 21.0)) * lerp(1.06, 0.80, k * k)
        };
        let put = |p: P, s: f32| (p.0 + far * wander(key ^ 1, s / 19.0), p.1 + far * wander(key ^ 2, s / 19.0));
        let mut run: Vec<P> = Vec::with_capacity(self.points.len() + 8);
        let mut widths: Vec<f32> = Vec::with_capacity(self.points.len() + 8);
        let first = put(self.points[0], 0.0);
        run.push(first);
        widths.push(wide(0.0));
        dot(out, first, widths[0] * 0.5);
        let mut s = 0.0;
        let mut before: Option<P> = None;
        for two in self.points.windows(2) {
            let (a, b) = (two[0], two[1]);
            let l = (b.0 - a.0).hypot(b.1 - a.1);
            if l < 1e-4 {
                continue;
            }
            let d = ((b.0 - a.0) / l, (b.1 - a.1) / l);
            // Where it turns back on itself, it's another run from there.
            if before.is_some_and(|w| w.0 * d.0 + w.1 * d.1 < 0.45) {
                let at = put(a, s);
                laid(out, &run, &widths);
                dot(out, at, wide(s) * 0.5);
                (run, widths) = (vec![at], vec![wide(s)]);
            }
            before = Some(d);
            let steps = (l / if self.long > 160.0 { 24.0 } else { 11.0 }).ceil().max(1.0) as usize;
            let mut done = false;
            for i in 1..=steps {
                let k = (i as f32 / steps as f32).min((end - s) / l);
                let along = s + l * k;
                run.push(put((a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k), along));
                widths.push(wide(along));
                if along >= end - 1e-3 {
                    done = true;
                    break;
                }
            }
            s += l;
            if done {
                break;
            }
        }
        laid(out, &run, &widths);
        if let (Some(p), Some(w)) = (run.last(), widths.last()) {
            dot(out, *p, w * 0.5);
        }
    }
}

/// A line through `points`, each as wide as it says.
fn laid(out: &mut Path, points: &[P], wide: &[f32]) {
    if points.len() > 1 {
        let most = (wide.len() - 1) as f32;
        out.runs.extend(Path::ribbon(points, |k| wide.get((k * most + 0.5) as usize).copied().unwrap_or(1.0)).runs);
    }
}

/// Where a pen's put down or turned: round, and the same way about as the lines are, so that they add up.
fn dot(out: &mut Path, (x, y): P, r: f32) {
    out.runs.push((0..8).rev().map(|i| i as f32 / 8.0 * TAU).map(|a| (x + a.cos() * r, y + a.sin() * r)).collect());
}

/// `strokes` one after the other as they're drawn the `n`th time, as far as `upto` along all of them.
fn drawn(strokes: &[Stroke], n: u32, mut upto: f32, far: f32) -> Path {
    let mut out = Path::default();
    for s in strokes {
        if upto <= 0.0 {
            break;
        }
        s.drawn(&mut out, n, upto, far);
        upto -= s.long;
    }
    out
}

fn length(strokes: &[Stroke]) -> f32 {
    strokes.iter().map(|s| s.long).sum()
}

/// What a hand draws of a shape's outline: a line for each of its sides, from corner to corner and `over` past both, and `wrong` off.
fn outline(path: &Path, wide: f32, over: f32, wrong: f32, who: u32) -> Vec<Stroke> {
    let mut out: Vec<Stroke> = Vec::new();
    let mut n = who;
    for run in &path.runs {
        let len = run.len();
        if len < 3 {
            continue;
        }
        let d = |i: usize| {
            let (a, b) = (run[i % len], run[(i + 1) % len]);
            let l = (b.0 - a.0).hypot(b.1 - a.1).max(1e-6);
            ((b.0 - a.0) / l, (b.1 - a.1) / l)
        };
        let corner = |i: usize| {
            let (a, b) = (d(i + len - 1), d(i));
            a.0 * b.0 + a.1 * b.1 < 0.86
        };
        let Some(start) = (0..len).find(|i| corner(*i)) else { continue };
        let mut side = vec![run[start]];
        for i in start + 1..=start + len {
            side.push(run[i % len]);
            if corner(i % len) {
                let (first, last) = (side[0], side[side.len() - 1]);
                let (a, b) = (toward(side[1], first, over), toward(side[side.len() - 2], last, over));
                (side[0], *side.last_mut().unwrap_or(&mut (0.0, 0.0))) = (a, b);
                let off = |k: u32| (chance(n, k) - 0.5) * 2.0 * wrong;
                let (a, b) = ((off(1), off(2)), (off(3), off(4)));
                let most = (side.len() - 1) as f32;
                let points = side.iter().enumerate().map(|(i, p)| (i as f32 / most, p)).map(|(k, p)| (p.0 + lerp(a.0, b.0, k), p.1 + lerp(a.1, b.1, k))).collect();
                out.push(Stroke::new(points, wide, n));
                n += 1;
                side = vec![run[i % len]];
            }
        }
    }
    out
}

/// From `a` through `b` and `far` past it.
fn toward(a: P, b: P, far: f32) -> P {
    let l = (b.0 - a.0).hypot(b.1 - a.1).max(1e-6);
    (b.0 + (b.0 - a.0) / l * far, b.1 + (b.1 - a.1) / l * far)
}

/// Lines `pitch` apart that lean `lean`, where they're inside `path`: each as far as its edge, or not quite, or a little over it.
fn hatched(path: &Path, lean: f32, pitch: f32, wide: f32, rough: f32, who: u32) -> Vec<Stroke> {
    let (back, there) = (Map::turn(-lean), Map::turn(lean));
    let path = path.moved(&back);
    let [_, top, _, low] = path.bounds();
    let mut out = Vec::new();
    if !(low - top).is_finite() || pitch <= 0.1 {
        return out;
    }
    for i in 0..(((low - top) / pitch) as usize).min(900) {
        let n = who + i as u32;
        let y = top + (i as f32 + 0.5 + (chance(n, 5) - 0.5) * 0.5) * pitch;
        let mut across: Vec<f32> = Vec::new();
        for run in &path.runs {
            for j in 0..run.len() {
                let (a, b) = (run[j], run[(j + 1) % run.len()]);
                if (a.1 <= y) != (b.1 <= y) {
                    across.push(a.0 + (b.0 - a.0) * (y - a.1) / (b.1 - a.1));
                }
            }
        }
        across.sort_by(f32::total_cmp);
        for (j, two) in across.as_chunks::<2>().0.iter().enumerate() {
            let k = n * 7 + j as u32;
            let (a, b) = (two[0] + (chance(k, 6) - 0.35) * rough, two[1] - (chance(k, 7) - 0.35) * rough);
            if b - a > 2.0 {
                let (a, b) = (there.at((a, y)), there.at((b, y + (chance(k, 8) - 0.5) * 1.5)));
                out.push(Stroke::new(if i % 2 == 0 { vec![a, b] } else { vec![b, a] }, wide, k));
            }
        }
    }
    out
}

/// Whether `p` is inside `path`.
fn inside(path: &Path, (x, y): P) -> bool {
    let mut on = false;
    for run in &path.runs {
        for i in 0..run.len() {
            let (a, b) = (run[i], run[(i + 1) % run.len()]);
            if (a.1 <= y) != (b.1 <= y) && x < a.0 + (b.0 - a.0) * (y - a.1) / (b.1 - a.1) {
                on = !on;
            }
        }
    }
    on
}

// --- Ink on paper -------------------------------------------------------------------------------------------------------------------------------

/// A clear sheet that ink goes on before it goes on the paper: what's under it shows through, and where two lines cross it's darker, as with ink.
struct Clear {
    stage: Stage,
    /// From where to where there's ink on it.
    rows: (usize, usize),
    columns: (usize, usize),
}

/// How much of a pen's ink each place on the paper takes, 256 by 256 and the same past its edges, for all four of a pixel's bytes: a ball skips,
/// the way it's going, and that's the way he hatches.
fn takes() -> &'static [[[u8; 4]; 256]] {
    static TILE: std::sync::OnceLock<Vec<[[u8; 4]; 256]>> = std::sync::OnceLock::new();
    TILE.get_or_init(|| {
        let mut gone = vec![0.0f32; 65536];
        for i in 0..3000u32 {
            let (x, y) = (chance(i, 41) * 256.0, chance(i, 42) * 256.0);
            let (long, much) = (4.0 + 26.0 * chance(i, 43).powi(2), 0.10 + 0.42 * chance(i, 44).powi(2));
            for j in 0..=long as usize {
                let k = j as f32 / long;
                let (x, y) = (x + LEAN.cos() * long * k, y + LEAN.sin() * long * k);
                let (fx, fy) = (x.fract(), y.fract());
                for (dx, dy, share) in [(0, 0, (1.0 - fx) * (1.0 - fy)), (1, 0, fx * (1.0 - fy)), (0, 1, (1.0 - fx) * fy), (1, 1, fx * fy)] {
                    gone[((y as usize + dy) & 255) * 256 + ((x as usize + dx) & 255)] += much * hop(k) * share;
                }
            }
        }
        let of = |x: usize, y: usize| {
            let speck = chance(x as u32 + 256 * y as u32, 45);
            let near = cloud(x as f32, y as f32, 64.0);
            (255.0 * (0.985 - 0.10 * speck * speck - 0.20 * (near - 0.45).max(0.0) - gone[y * 256 + x].min(0.52))).clamp(100.0, 255.0) as u8
        };
        (0..256).map(|y| std::array::from_fn(|x| [of(x, y); 4])).collect()
    })
}

impl Clear {
    fn new(w: usize, h: usize) -> Clear {
        let mut stage = Stage::new(w, h);
        stage.ground([255, 255, 255]);
        Clear { stage, rows: (h, 0), columns: (w, 0) }
    }

    fn wipe(&mut self) {
        let (w, (top, low)) = (self.stage.w * 4, self.rows);
        if top < low {
            self.stage.pixels_mut()[top * w..low * w].fill(255);
        }
        (self.rows, self.columns) = ((self.stage.h, 0), (self.stage.w, 0));
    }

    fn fill<'a>(&mut self, path: &Path, m: &Map, look: impl Into<Look<'a>>) {
        let [l, t, r, b] = path.bounds();
        if !(r - l).is_finite() || r < l {
            return;
        }
        let k = self.stage.k;
        let corners = [(l, t), (r, t), (r, b), (l, b)].map(|p| m.at(p));
        let within = |so_far: (usize, usize), of: [f32; 4], most: usize| {
            let (low, high) = of.into_iter().fold((f32::MAX, f32::MIN), |(l, h), v| (l.min(v * k), h.max(v * k)));
            let most = most as f32;
            (so_far.0.min((low - 1.0).clamp(0.0, most) as usize), so_far.1.max((high + 2.0).clamp(0.0, most) as usize))
        };
        self.rows = within(self.rows, corners.map(|p| p.1), self.stage.h);
        self.columns = within(self.columns, corners.map(|p| p.0), self.stage.w);
        self.stage.fill(path, m, look);
    }

    /// It, on what's on `s`; and dragged to the right by `drag` (0 to 1) of what his hand drags it. Her pen (no drag) wets all it goes over.
    fn soak(&self, s: &mut Stage, drag: f32) {
        if self.stage.h == s.h {
            let (w, k) = (s.w, s.k);
            self.soaked(s.pixels_mut(), w, k, drag);
        }
    }

    /// The same, on the pixels of a picture as tall, `w` of them wide and `k` of them a unit.
    fn soaked(&self, page: &mut [u8], w: usize, k: f32, drag: f32) {
        let (own, all, (top, low)) = (self.stage.w * 4, w * 4, self.rows);
        let step = ((4.0 * k).round() as usize).max(1) * 4;
        let (from, to) = (self.columns.0 * 4, (self.columns.1 * 4 + if drag > 0.0 { step * 3 } else { 0 }).min(own).min(all));
        if top >= low || from >= to || page.len() < low * all {
            return;
        }
        let [a, b, c] = [0.11, 0.07, 0.035].map(|v: f32| (v * drag * 256.0) as u16);
        // Three steps of nothing, for what's dragged to come from.
        let mut line = vec![0u8; to - from + step * 3];
        let less = if drag > 0.0 { 0 } else { 150u16 };
        let tile = takes();
        let inked = self.stage.pixels();
        for y in top..low {
            for (l, i) in line[step * 3..].iter_mut().zip(&inked[y * own + from..y * own + to]) {
                *l = 255 - *i;
            }
            let row = &mut page[y * all..][..to];
            let mut at = from;
            while at < to {
                let end = ((at | 1023) + 1).min(to);
                let part = &mut row[at..end];
                let (long, first) = (part.len(), at - from);
                let [three, two, one, here] = [0, 1, 2, 3].map(|n| &line[first + step * n..][..long]);
                let grain = &tile[y & 255].as_flattened()[at & 1023..][..long];
                for i in 0..long {
                    let grain = u16::from(grain[i]);
                    let takes = grain + (((255 - grain) * less) >> 8);
                    let ink = ((u16::from(here[i]) * takes) >> 8) + ((u16::from(one[i]) * a + u16::from(two[i]) * b + u16::from(three[i]) * c) >> 8);
                    part[i] = ((u16::from(part[i]) * (256 - ink.min(255))) >> 8) as u8;
                }
                at = end;
            }
            row[from..].as_chunks_mut::<4>().0.iter_mut().for_each(|p| p[3] = 255);
        }
    }
}

// --- The name -----------------------------------------------------------------------------------------------------------------------------------

/// How much further apart than the channel's own his letters are, in capitals, for their sides to have room.
const GAP: f32 = 0.055;
/// How wide the name is with that, in capitals.
const NAME: f32 = WIDE + 2.0 * GAP;

/// One of its letters: what he draws of it first and what he goes over twice (round it, down its sides, and then its front), and its front flat,
/// which is what a set's too small to show hatched.
struct Block {
    round: Vec<Stroke>,
    sides: Vec<Stroke>,
    front: Vec<Stroke>,
    shape: Path,
    /// All it covers, its sides too: nothing of what's behind it shows there.
    solid: Path,
}

/// The name as he draws it: block letters that stand off the page, gone round three times and hatched.
struct Name {
    blocks: [Block; 3],
    long: [f32; 3],
}

impl Block {
    fn new(own: &Path, all: &Path, cap: f32, pen: f32, who: u32, small: bool) -> Block {
        let deep = cap * 0.105;
        let mut round = outline(own, pen, 5.0, 0.6, who);
        round.extend(outline(own, pen * 0.8, 4.0, 1.9, who + 100));
        round.extend(outline(own, pen * 0.7, 7.0, 2.6, who + 200));
        // Its sides: each edge that faces down or right, pulled out that way; and only what no letter's in front of.
        let mut sides = Vec::new();
        let mut solid = own.clone();
        for (r, run) in own.runs.iter().enumerate() {
            // His drop's bare paper, and flat: it's the second of the p's.
            if r == 1 {
                continue;
            }
            solid.runs.push(run.iter().map(|p| (p.0 + deep, p.1 + deep)).collect());
            let turn = area(run).signum();
            for i in 0..run.len() {
                let (a, b) = (run[i], run[(i + 1) % run.len()]);
                let n = ((b.1 - a.1) * turn, (a.0 - b.0) * turn);
                let l = (b.0 - a.0).hypot(b.1 - a.1);
                if n.0 + n.1 < l * 0.02 || l < 0.01 {
                    continue;
                }
                let mut four = vec![a, b, (b.0 + deep, b.1 + deep), (a.0 + deep, a.1 + deep)];
                if area(&four) * turn < 0.0 {
                    four.reverse();
                }
                solid.runs.push(four);
                // Lines from the edge out to the back, close together.
                let many = (l / 3.1).ceil().max(1.0) as usize;
                for j in 0..many {
                    let k = (j as f32 + 0.5) / many as f32;
                    let from = (a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k);
                    let mut far = 0.0;
                    while far < deep {
                        let next = (far + 1.5).min(deep);
                        if inside(all, (from.0 + next, from.1 + next)) {
                            break;
                        }
                        far = next;
                    }
                    if far > 1.5 {
                        sides.push(Stroke::new(vec![from, (from.0 + far, from.1 + far)], pen * 1.05, who + 1000 + (r * 400 + i * 20 + j) as u32));
                    }
                }
            }
        }
        // Its back edges, where they show.
        let behind = Path { runs: own.runs.iter().enumerate().filter(|(r, _)| *r != 1).map(|(_, run)| run.clone()).collect() }.moved(&Map::shift(deep, deep));
        for s in outline(&behind, pen, 1.0, 0.7, who + 300) {
            let mut seen: Vec<P> = Vec::new();
            for two in s.points.windows(2) {
                let l = (two[1].0 - two[0].0).hypot(two[1].1 - two[0].1);
                let steps = (l / 3.0).ceil().max(1.0) as usize;
                for i in 0..=steps {
                    let k = i as f32 / steps as f32;
                    let p = (lerp(two[0].0, two[1].0, k), lerp(two[0].1, two[1].1, k));
                    if inside(all, p) {
                        if seen.len() > 1 {
                            sides.push(Stroke::new(std::mem::take(&mut seen), pen, s.who));
                        }
                        seen.clear();
                    } else {
                        seen.push(p);
                    }
                }
            }
            if seen.len() > 1 {
                sides.push(Stroke::new(seen, pen, s.who));
            }
        }
        let front = if small { Vec::new() } else { hatched(own, LEAN, (cap * 0.036).clamp(4.2, 6.5), pen * 0.92, 5.0, who + 5000) };
        Block { round, sides, front, shape: own.clone(), solid }
    }

    /// As much of it as he's done, as it's drawn the `n`th time, at `m`: so far along each of its three.
    fn draw(&self, c: &mut Clear, m: &Map, n: u32, [round, sides, front]: [f32; 3]) {
        if self.front.is_empty() {
            let shaken = Map::shift(wander(n, 0.5) * 5.0, wander(n + 9, 0.5) * 5.0);
            c.fill(&before(&self.shape, lerp(-20.0, 700.0, (front / 400.0).min(1.0))), &shaken.then(*m), faint(BLUE, 0.58));
        }
        c.fill(&drawn(&self.front, n, front, 0.9), m, faint(BLUE, 0.90));
        c.fill(&drawn(&self.sides, n, sides, 0.8), m, faint(TWICE, 0.93));
        c.fill(&drawn(&self.round, n, round, 1.1), m, faint(TWICE, 0.95));
    }

    /// The same where it's been turned: his hatching isn't, since he hatches it there.
    fn turned(&self, c: &mut Clear, m: &Map, n: u32, pen: f32) {
        c.fill(&self.solid, m, WHITE);
        if self.front.is_empty() {
            return self.draw(c, m, n, [f32::MAX; 3]);
        }
        c.fill(&drawn(&hatched(&self.shape.moved(m), LEAN, 5.4, pen, 5.0, 5000 + n), n, f32::MAX, 0.9), &Map::ID, faint(BLUE, 0.90));
        self.draw(c, m, n, [f32::MAX, f32::MAX, 0.0]);
    }

    /// All of it, in front of whatever's there already.
    fn over(&self, c: &mut Clear, m: &Map, n: u32) {
        c.fill(&self.solid, m, WHITE);
        self.draw(c, m, n, [f32::MAX; 3]);
    }
}

impl Name {
    /// With capitals `cap` tall, and their tops at 0.
    fn new(cap: f32, who: u32, small: bool) -> Name {
        let own: [Path; 3] = std::array::from_fn(|i| logo().letters[i].moved(&Map([cap, 0.0, i as f32 * GAP * cap, 0.0, cap, 0.0])));
        let all = own.iter().fold(Path::default(), |all, l| all.and(l.clone()));
        let pen = if small { 7.0 } else { (cap * 0.019).clamp(2.2, 3.6) };
        let blocks: [Block; 3] = std::array::from_fn(|i| Block::new(&own[i], &all, cap, pen, who + 10_000 * i as u32, small));
        let long = [0, 1, 2].map(|i| blocks.iter().map(|b| length([&b.round, &b.sides, &b.front][i])).sum());
        Name { blocks, long }
    }

    /// `k` of it, as it's drawn the `n`th time, at `m`: round all of it, then all its sides, then all its fronts.
    fn draw(&self, c: &mut Clear, m: &Map, n: u32, k: f32) {
        // He's slower going round than he is filling in.
        let mut left = [(0.0, 0.42, self.long[0]), (0.36, 0.60, self.long[1]), (0.55, 1.0, self.long[2].max(1200.0))].map(|(from, to, long)| span(k, from, to - from) * long);
        for b in &self.blocks {
            b.draw(c, m, n, left);
            let done = [length(&b.round), length(&b.sides), length(&b.front).max(if b.front.is_empty() { 400.0 } else { 0.0 })];
            (0..3).for_each(|i| left[i] = (left[i] - done[i]).max(0.0));
        }
    }
}

fn area(run: &[P]) -> f32 {
    (0..run.len()).map(|i| (run[i], run[(i + 1) % run.len()])).map(|(a, b)| a.0 * b.1 - b.0 * a.1).sum()
}

// --- Her pen ------------------------------------------------------------------------------------------------------------------------------------

/// Her tick: down, and up and away, wider all the way, as far as `k`. Her pen's a broad one with a flat end, and she's quick: where she's quickest
/// it's dry, and it breaks up into its hairs.
fn tick(at: P, low: P, to: P, wide: (f32, f32), k: f32, who: u32) -> Path {
    const HAIRS: usize = 17;
    let mut line: Vec<P> = Vec::new();
    for i in 0..=8 {
        let k = i as f32 / 8.0;
        let bend = (k * PI).sin() * 0.06;
        let (dx, dy) = (low.0 - at.0, low.1 - at.1);
        line.push((at.0 + dx * k + dy * bend, at.1 + dy * k - dx * bend));
    }
    let turn = line.len() - 1;
    for i in 1..=26 {
        let k = i as f32 / 26.0;
        let bend = (k * PI).sin() * 0.055;
        let (dx, dy) = (to.0 - low.0, to.1 - low.1);
        line.push((low.0 + dx * k + dy * bend, low.1 + dy * k - dx * bend));
    }
    let mut far = vec![0.0f32];
    for two in line.windows(2) {
        far.push(far[far.len() - 1] + (two[1].0 - two[0].0).hypot(two[1].1 - two[0].1));
    }
    let long = far[far.len() - 1].max(1.0);
    let end = long * k;
    let mut out = Path::default();
    for h in 0..HAIRS {
        let side = h as f32 / (HAIRS - 1) as f32 - 0.5;
        let own = chance(who, h as u32);
        // Where this hair's ink gives out, and where it's found again.
        let dry = |s: f32| {
            let k = s / long;
            let thin = wander(who * 31 + h as u32, s / 46.0) * 0.5 + 0.5;
            (1.0 - smooth((k - 0.44 - 0.25 * own) / 0.55) * (0.55 + 0.9 * thin)).clamp(0.0, 1.0)
        };
        for leg in [0..turn + 1, turn..line.len()] {
            let mut run: Vec<P> = Vec::new();
            let mut widths: Vec<f32> = Vec::new();
            for i in leg {
                if far[i] > end {
                    break;
                }
                let (a, b) = (line[i.saturating_sub(1)], line[(i + 1).min(line.len() - 1)]);
                let l = (b.0 - a.0).hypot(b.1 - a.1).max(1e-6);
                // A flat end's held at one slant: across the line, and a little along it.
                let n = (-(b.1 - a.1) / l, (b.0 - a.0) / l);
                let w = lerp(wide.0, wide.1, (far[i] / long).powf(0.8));
                let (x, y) = (line[i].0 + n.0 * side * w, line[i].1 + n.1 * side * w);
                run.push((x, y));
                widths.push((w / HAIRS as f32 * 1.5 * dry(far[i])).max(0.02));
            }
            laid(&mut out, &run, &widths);
        }
    }
    out
}

// --- Handwriting ------------------------------------------------------------------------------------------------------------------------------

/// How somebody writes: how tall their capitals are, how far off a line's edges are each time it's drawn, and how unlike each other their letters.
#[derive(Clone, Copy)]
struct Hand {
    cap: f32,
    far: f32,
    loose: f32,
    who: u32,
}

/// What of `path` is left of `x`.
fn before(path: &Path, x: f32) -> Path {
    let mut out = Path::default();
    for run in &path.runs {
        let mut kept = Vec::with_capacity(run.len() + 4);
        for i in 0..run.len() {
            let (a, b) = (run[i], run[(i + 1) % run.len()]);
            if a.0 <= x {
                kept.push(a);
            }
            if (a.0 <= x) != (b.0 <= x) {
                let k = (x - a.0) / (b.0 - a.0);
                kept.push((x, a.1 + (b.1 - a.1) * k));
            }
        }
        if kept.len() > 2 {
            out.runs.push(kept);
        }
    }
    out
}

impl Hand {
    /// `word` at `at` (its capitals' tops), added to `out`: the `n`th time it's drawn, and as many letters of it as `upto`, the last one so far as
    /// it's written.
    fn write(&self, out: &mut Path, word: &Word, at: P, n: u32, upto: f32) {
        for (i, l) in word.letters.iter().enumerate() {
            let own = self.who + i as u32 * 13;
            let there = upto - i as f32;
            if there <= 0.0 {
                break;
            }
            let off = |k: u32| chance(own, k) * 2.0 - 1.0;
            let size = self.cap * (1.0 + 0.06 * self.loose * off(1));
            let m = put(at.0 + l.x * self.cap, at.1 + (self.cap - size) + 0.05 * self.cap * self.loose * off(2), size, 0.035 * self.loose * off(3));
            let mut path = l.path.moved(&m);
            if there < 1.0 {
                let [left, _, right, _] = path.bounds();
                path = before(&path, lerp(left, right, there));
            }
            if self.far > 0.0 {
                let key = self.who ^ (n * 977 + 5);
                for p in path.runs.iter_mut().flatten() {
                    let (u, v) = (p.0 / 15.0, p.1 / 15.0);
                    *p = (p.0 + self.far * wander(key ^ 1, u + v * 1.7), p.1 + self.far * wander(key ^ 2, v - u * 1.3 + 40.0));
                }
            }
            out.runs.extend(path.runs);
        }
    }
}

/// A figure as somebody writes it, 1 tall: his (`1` with no foot), and hers.
fn figure(c: char) -> &'static str {
    match c {
        '1' => "M.02 .26C.12 .20 .20 .10 .25 0C.24 .30 .22 .70 .21 1",
        '2' => "M.02 .24C.06 .04 .26 -.05 .40 .06C.56 .22 .36 .52 .03 .97C.16 .90 .34 1.02 .60 .92",
        '3' => "M.05 .10C.20 -.05 .46 0 .44 .20C.43 .36 .28 .43 .18 .44C.36 .43 .54 .54 .50 .74C.45 1.0 .14 1.04 0 .86",
        '4' => "M.36 .02C.26 .24 .12 .44 .02 .62C.22 .60 .40 .60 .62 .58M.46 .30C.45 .56 .44 .80 .42 1.04",
        '/' => "M.44 -.10C.34 .30 .16 .80 .02 1.12",
        _ => "",
    }
}

/// How wide that is.
fn figure_wide(c: char) -> f32 {
    match c {
        '1' => 0.34,
        '/' => 0.50,
        _ => 0.72,
    }
}

/// Figures in strokes, `tall`, from `at` (their left, and their tops).
fn figures(text: &str, at: P, tall: f32, wide: f32, who: u32) -> Vec<Stroke> {
    let mut out = Vec::new();
    let mut x = at.0;
    for (i, c) in text.chars().enumerate() {
        out.extend(strokes(figure(c), &put(x, at.1, tall, 0.0), wide, who + i as u32 * 17));
        x += figure_wide(c) * tall;
    }
    out
}

/// What a pen draws of `d` (SVG's words), put by `m`.
fn strokes(d: &str, m: &Map, wide: f32, who: u32) -> Vec<Stroke> {
    let mut out = Vec::new();
    for (i, (mut run, shut)) in shape::path(d).into_iter().enumerate() {
        if shut && let Some(first) = run.first().copied() {
            run.push(first);
        }
        // A curve's laid finer than a pen needs.
        let mut points: Vec<P> = Vec::with_capacity(run.len());
        for p in run.iter().map(|p| m.at(*p)) {
            if points.last().is_none_or(|q| (q.0 - p.0).hypot(q.1 - p.1) > 1.6) {
                points.push(p);
            }
        }
        if points.len() > 1 {
            out.push(Stroke::new(points, wide, who + i as u32));
        }
    }
    out
}

// --- What he draws --------------------------------------------------------------------------------------------------------------------------------

/// A line through `points` with no corners.
fn through(points: &[P]) -> Vec<P> {
    let n = points.len();
    if n < 3 {
        return points.to_vec();
    }
    let mut out = Vec::with_capacity(n * 6);
    for i in 0..n - 1 {
        let (a, b, c, d) = (points[i.saturating_sub(1)], points[i], points[i + 1], points[(i + 2).min(n - 1)]);
        for j in 0..6 {
            let t = j as f32 / 6.0;
            let of = |a: f32, b: f32, c: f32, d: f32| b + 0.5 * t * (c - a + t * (2.0 * a - 5.0 * b + 4.0 * c - d + t * (3.0 * (b - c) + d - a)));
            out.push((of(a.0, b.0, c.0, d.0), of(a.1, b.1, c.1, d.1)));
        }
    }
    out.push(points[n - 1]);
    out
}

/// One of his rats, side on and looking right: in trousers, for there to be pockets.
#[derive(Clone, Copy)]
struct Rat {
    /// How far through a step it is, in turns; none standing.
    walk: Option<f32>,
    /// How far it leans the way it's looking.
    lean: f32,
    /// How much it's had to drink: it gets round with that, and it can be seen where that is.
    belly: f32,
    /// How far up its nose is.
    nose: f32,
    /// Shut, or as wide as it goes.
    eye: f32,
    /// How far up its tail's swung; or it's between its legs.
    tail: f32,
    tucked: bool,
}

const RAT: Rat = Rat { walk: None, lean: 0.0, belly: 0.0, nose: 0.0, eye: 1.0, tail: 0.0, tucked: false };

impl Rat {
    /// It, 1 tall with its feet at the origin, put by `m`; `pen` wide lines, the `n`th drawing: and what it covers, for what's behind it to be
    /// behind it.
    fn draw(&self, c: &mut Clear, m: &Map, pen: f32, n: u32) -> Path {
        let far = pen * 0.34;
        // On a set there's only room for its outline, its trousers in one blue and an eye.
        let finely = !c.stage.small();
        let mut solid = Path::default();
        let hip = |(x, y): P| (x + self.lean * (-0.26 - y).max(0.0), y);
        // Its nose goes up about its neck.
        let head = |(x, y): P| {
            let (s, k) = (-self.nose).sin_cos();
            let (dx, dy) = (x + 0.02, y + 0.70);
            hip((dx * k - dy * s - 0.02, dx * s + dy * k - 0.70))
        };
        let fat = self.belly;
        let shape = |run: &[P]| Path::of(run.to_vec());
        let line = |run: Vec<P>, wide: f32, who: u32| Stroke::new(run.into_iter().map(|p| m.at(p)).collect(), wide, who);
        let step = |side: f32| self.walk.map_or((0.07 * side, 0.0), |w| ((w * TAU).sin() * 0.17 * side, ((w * TAU).cos() * side).max(0.0) * 0.07));
        let mut ink: Vec<Stroke> = Vec::new();
        let mut dark: Vec<Stroke> = Vec::new();
        let sway = self.tail;
        let tail = if self.tucked { [(-0.18, -0.24), (-0.14, -0.08), (0.10, -0.03), (0.36, -0.05), (0.48, -0.17)] } else { [(-0.20 - 0.1 * fat, -0.24), (-0.36 - 0.1 * fat, -0.10), (-0.54, -0.12 - 0.04 * sway), (-0.66, -0.28 - 0.06 * sway), (-0.60 + 0.05 * sway, -0.42)] };
        ink.push(line(through(&tail), pen * 1.1, 1));
        // Its legs, the far one first.
        for (i, side) in [-1.0f32, 1.0].into_iter().enumerate() {
            let (x, up) = step(side);
            let (hx, w) = (0.035 * side - 0.01, 0.085);
            let leg = [(hx - w, -0.30), (x - 0.055, -0.055 - up), (x + 0.065, -0.055 - up), (hx + w, -0.30)];
            c.fill(&shape(&leg), m, WHITE);
            solid.runs.extend(shape(&leg).moved(m).runs);
            ink.push(line(leg.to_vec(), pen, 10 + i as u32));
            if finely {
                dark.extend(hatched(&shape(&leg).moved(m), LEAN, pen * 1.75, pen * 0.8, 1.0, 40 + i as u32 * 50));
            }
            let shoe = through(&[(x - 0.06, -0.05 - up), (x - 0.06, -up), (x + 0.10, -up), (x + 0.15, -0.025 - up), (x + 0.06, -0.06 - up)]);
            c.fill(&shape(&shoe), m, WHITE);
            solid.runs.extend(shape(&shoe).moved(m).runs);
            ink.push(line(shoe, pen * 1.1, 14 + i as u32));
        }
        // Thin, or as round as a ball.
        let ball = |a: f32| (0.03 + 0.37 * a.sin(), -0.42 - 0.35 * a.cos());
        let thin = [(-0.11, -0.68), (-0.20, -0.52), (-0.23, -0.34), (-0.19, -0.22), (0.0, -0.19), (0.17, -0.22), (0.20, -0.36), (0.14, -0.54), (0.07, -0.66)];
        let body: Vec<P> = through(&std::array::from_fn::<P, 9, _>(|i| {
            let round = ball(-0.42 - i as f32 / 8.0 * 5.44);
            (lerp(thin[i].0, round.0, fat), lerp(thin[i].1, round.1, fat))
        })).into_iter().map(hip).collect();
        c.fill(&shape(&body), m, WHITE);
        solid.runs.extend(shape(&body).moved(m).runs);
        let mut out = Path::default();
        dark.iter().for_each(|s| s.drawn(&mut out, n, f32::MAX, far));
        ink.iter().for_each(|s| s.drawn(&mut out, n, f32::MAX, far));
        // His trousers' top, and what's below it of him.
        let waist = lerp(-0.335, -0.29, fat);
        let belt = [(lerp(-0.23, -0.31, fat), waist), (lerp(0.205, 0.37, fat), waist)];
        let seat = Path::of([belt[0]].into_iter().chain(body.iter().copied().filter(|p| p.1 > waist)).chain([belt[1]]).collect());
        let mut over: Vec<Stroke> = if finely { hatched(&seat.moved(m), LEAN, pen * 1.75, pen * 0.8, 1.0, 150) } else { Vec::new() };
        if fat > 0.0 {
            let level = lerp(-0.28, -0.66, fat);
            let drunk = Path::of(body.iter().copied().filter(|p| p.1 > level).collect());
            over.extend(hatched(&drunk.moved(m), LEAN, pen * 1.25, pen * 1.2, 1.0, 1500));
        }
        over.push(line(body, pen * 1.15, 20));
        if finely {
            over.push(line(through(&[belt[0], (0.03 * fat, waist + 0.02 + 0.05 * fat), belt[1]]), pen, 21));
        }
        // His arm: down to his pocket, and no further.
        let arm = through(&[hip((-0.03, -0.60)), hip((-0.13 - 0.06 * fat, -0.46)), (0.03, -0.31 + 0.04 * fat)]);
        over.push(line(arm.clone(), pen * 1.3, 22));
        if finely {
            over.push(line(arm.into_iter().map(|p| (p.0 + 0.075, p.1 + 0.01)).collect(), pen, 23));
            over.push(line(through(&[(-0.04, -0.30 + 0.05 * fat), (0.05, -0.275 + 0.05 * fat), (0.14, -0.30 + 0.05 * fat)]), pen * 1.2, 24));
        }
        // Its ears, and its head in front of one of them.
        let round = |(x, y): P, r: f32| (0..=14).map(|i| i as f32 / 14.0 * TAU * 1.04 - 0.3).map(|a| head((x + a.cos() * r, y + a.sin() * r * 1.08))).collect::<Vec<P>>();
        let mut faces: Vec<Stroke> = Vec::new();
        let ear = round((0.15, -1.0), 0.10);
        c.fill(&shape(&ear), m, WHITE);
        solid.runs.extend(shape(&ear).moved(m).runs);
        faces.push(line(ear, pen, 30));
        let skull: Vec<P> = through(&[(-0.12, -0.67), (-0.13, -0.80), (-0.04, -0.93), (0.10, -0.94), (0.24, -0.82), (0.40, -0.72), (0.39, -0.67), (0.24, -0.62), (0.08, -0.62)]).into_iter().map(head).collect();
        c.fill(&shape(&skull), m, WHITE);
        solid.runs.extend(shape(&skull).moved(m).runs);
        faces.push(line(skull, pen * 1.15, 31));
        let ear = round((-0.07, -1.0), 0.135);
        c.fill(&shape(&ear), m, WHITE);
        solid.runs.extend(shape(&ear).moved(m).runs);
        faces.push(line(ear, pen * 1.1, 32));
        if finely {
            faces.push(line(round((-0.065, -0.99), 0.075), pen * 0.8, 33));
            for (i, to) in [(0.47, -0.60), (0.42, -0.55)].into_iter().enumerate() {
                faces.push(line(vec![head((0.30, -0.67)), head(to)], pen * 0.7, 34 + i as u32));
            }
        } else {
            c.fill(&seat, m, faint(BLUE, 0.62));
        }
        c.fill(&out, &Map::ID, faint(BLUE, 0.92));
        c.fill(&drawn(&over, n, f32::MAX, far), &Map::ID, faint(BLUE, 0.92));
        c.fill(&drawn(&faces, n, f32::MAX, far), &Map::ID, faint(TWICE, 0.94));
        let mut spots = Path::default();
        dot(&mut spots, m.at(head((0.395, -0.71))), 0.042 * size(m));
        if self.eye > 0.3 {
            dot(&mut spots, m.at(head((0.13, -0.80))), 0.034 * size(m) * self.eye.max(0.7));
        } else {
            Stroke::new(through(&[(0.07, -0.79), (0.12, -0.765), (0.18, -0.79)]).into_iter().map(|p| m.at(head(p))).collect(), pen, 37).drawn(&mut spots, n, f32::MAX, far);
        }
        c.fill(&spots, &Map::ID, faint(TWICE, 0.96));
        solid
    }
}

/// How much bigger a map makes things.
fn size(m: &Map) -> f32 {
    let (a, b) = (m.at((0.0, 0.0)), m.at((0.0, 1.0)));
    (b.0 - a.0).hypot(b.1 - a.1)
}

/// Upright at (`x`, `y`), `tall`, and looking left if `left`.
fn stood(x: f32, y: f32, tall: f32, left: bool) -> Map {
    Map([if left { -tall } else { tall }, 0.0, x, 0.0, tall, y])
}

/// What he draws in a margin, each 100 by 100: its lines, and what of it's hatched.
struct Doodle {
    lines: &'static str,
    dark: &'static str,
}

const EYE: Doodle = Doodle {
    lines: "M4 52C20 26 46 16 66 22C82 27 92 40 97 52C84 70 62 80 42 78C24 76 12 66 4 52ZM50 30C63 30 72 39 72 51C72 63 62 72 50 72C38 72 28 63 28 51C28 39 37 30 50 30ZM12 38L4 26M24 27L17 13M40 19L37 4M57 18L59 3M74 24L81 11M87 34L97 24M30 80C26 88 24 92 28 95C33 97 36 92 34 86L30 80",
    dark: "M50 30C63 30 72 39 72 51C72 63 62 72 50 72C38 72 28 63 28 51C28 39 37 30 50 30ZM50 42C45 42 41 46 41 51C41 56 45 60 50 60C55 60 59 56 59 51C59 46 55 42 50 42Z",
};
const SKULL: Doodle = Doodle {
    lines: "M22 46C20 22 36 8 52 8C70 8 84 22 82 46C82 56 78 62 72 66L71 82L34 82L33 66C26 62 22 56 22 46ZM32 43C32 35 46 35 46 44C46 53 33 53 32 43ZM58 44C58 35 72 35 72 43C71 53 58 53 58 44ZM52 54L47 63L57 63ZM34 73L71 73M42 67L42 82M50 67L50 82M58 67L58 82M65 67L65 82M16 42C12 8 36 0 52 0C70 0 92 8 88 42M9 40L22 40L22 64L9 64ZM82 40L95 40L95 64L82 64ZM15 64C12 84 28 88 20 100",
    dark: "M32 43C32 35 46 35 46 44C46 53 33 53 32 43ZM58 44C58 35 72 35 72 43C71 53 58 53 58 44ZM9 40L22 40L22 64L9 64ZM82 40L95 40L95 64L82 64Z",
};
const SNAIL: Doodle = Doodle {
    lines: "M76 66C64 76 46 68 46 54C46 42 60 38 67 45C73 52 66 60 60 56M34 74C26 60 26 44 34 34C44 20 66 18 78 30C92 44 88 60 76 66M4 80C10 70 14 58 14 48C14 40 24 38 26 46C28 56 28 66 34 74M4 80C3 88 10 89 20 89L88 89C98 89 98 84 90 80C84 77 80 72 76 66M15 42L8 24M23 41L26 23M8 76C10 79 13 79 16 76M6 22C6 18 11 18 11 22C11 26 6 26 6 22M24 21C24 17 29 17 29 21C29 25 24 25 24 21",
    dark: "M34 74C26 60 26 44 34 34C44 20 66 18 78 30C74 30 62 28 52 34C40 42 38 60 46 72C44 76 38 76 34 74Z",
};
const CUBES: Doodle = Doodle {
    lines: "M50 2L74 14L50 26L26 14ZM26 14V40L50 52V26M74 14V40L50 52M26 40L50 52L26 64L2 52ZM2 52V78L26 90V64M50 52V78L26 90M74 40L98 52L74 64L50 52ZM50 78L74 90V64M98 52V78L74 90",
    dark: "M26 14L50 26V52L26 40ZM2 52L26 64V90L2 78ZM50 52L74 64V90L50 78Z",
};
const CLOUD: Doodle = Doodle {
    lines: "M20 40C6 40 4 24 18 22C18 8 36 4 44 12C54 0 76 6 76 20C92 18 98 36 84 42C78 48 66 44 62 42C54 48 44 48 38 42C34 46 26 46 20 40ZM42 46C44 60 42 72 34 84M60 45C58 60 60 72 68 84M34 58C40 63 62 63 68 58M4 92C10 78 24 80 30 85C38 78 62 78 70 85C78 78 92 80 97 92M0 98L100 98M30 28C34 21 43 24 42 31M58 21C64 17 71 22 68 29",
    dark: "M42 46C44 60 42 72 34 84C44 80 58 80 68 84C60 72 58 60 60 45C54 48 48 48 42 46Z",
};
const PLANET: Doodle = Doodle {
    lines: "M76 50C76 64 64 76 50 76C36 76 24 64 24 50C24 36 36 24 50 24C64 24 76 36 76 50ZM25 41C6 52 -1 66 5 72C15 82 58 66 82 44C100 28 100 16 88 16C82 16 77 20 71 27M25 48C15 55 12 62 16 64C24 68 54 54 75 38M38 38C42 33 49 36 47 41C44 46 37 44 38 38ZM12 10L12 26M4 18L20 18M88 76L88 92M80 84L96 84",
    dark: "M75 56C70 68 62 76 50 76C36 76 26 68 24 56C40 66 62 60 75 56Z",
};
const TAPE: Doodle = Doodle {
    lines: "M4 20H96V80H4ZM12 28H88V60H12ZM30 36H70V54H30ZM40 45C40 51 30 51 30 45C30 39 40 39 40 45M70 45C70 51 60 51 60 45C60 39 70 39 70 45M24 80L29 67H71L76 80M36 74H38M62 74H64M18 33H62M8 24H10M90 24H92",
    dark: "M12 28H88V60H12ZM30 36V54H70V36Z",
};
const SPIDER: Doodle = Doodle {
    lines: "M50 -20V42M50 50C62 50 66 60 66 68C66 78 60 86 50 86C40 86 34 78 34 68C34 60 38 50 50 50ZM50 42C56 42 58 46 57 50M50 42C44 42 42 46 43 50M38 56C28 44 20 44 12 56M35 62C24 56 14 62 6 76M35 70C26 70 18 80 16 94M38 78C32 84 30 90 32 100M62 56C72 44 80 44 88 56M65 62C76 56 86 62 94 76M65 70C74 70 82 80 84 94M62 78C68 84 70 90 68 100",
    dark: "M50 50C62 50 66 60 66 68C66 78 60 86 50 86C40 86 34 78 34 68C34 60 38 50 50 50Z",
};
const GUITAR: Doodle = Doodle {
    lines: "M44 54C42 44 26 42 26 54C26 62 33 64 32 71C31 77 20 78 20 89C20 101 38 104 50 100C62 104 80 101 80 89C80 78 69 77 68 71C67 65 73 61 72 53C70 44 60 44 56 54M45 62V10M55 62V10M45 10L40 -6L49 -9L61 -2L55 10M45 20H55M45 29H55M45 37H55M45 44H55M45 50H55M41 66H59V73H41ZM42 88H58V92H42ZM49 -4V88M52 -4V88M39 -3L34 -4M41 3L36 3M66 84C70 82 72 87 68 88C65 88 64 86 66 84M80 92C92 92 86 104 98 102",
    dark: "M44 54C42 44 26 42 26 54C26 62 33 64 32 71C31 77 20 78 20 89C20 101 38 104 50 100C44 90 42 80 40 70Z",
};
const BOLT: Doodle = Doodle { lines: "M58 2L20 54H44L32 98L78 40H54L72 2ZM72 2L79 7L64 37M78 40L85 42L39 99L32 98M62 37H85V42", dark: "M58 2L20 54H44L32 98L78 40H54L72 2Z" };
const CACTUS: Doodle = Doodle {
    lines: "M40 82V20C40 6 60 6 60 20V82M40 56H26C18 56 15 50 15 44V36C15 28 26 28 26 36V44H40M60 48H72V30C72 22 83 22 83 30V50C83 56 78 60 72 60H60M28 82H72L67 100H33ZM46 22L49 26M54 32L51 36M46 44L49 48M54 56L51 60M46 68L49 72M19 38L22 41M76 34L79 37M50 9C42 4 46 -4 50 1C54 -4 58 4 50 9",
    dark: "M28 82H72L67 100H33Z",
};
const RADIATOR: Doodle = Doodle {
    lines: "M6 36C6 28 18 28 18 36V84C18 92 6 92 6 84ZM21 36C21 28 33 28 33 36V84C33 92 21 92 21 84ZM36 36C36 28 48 28 48 36V84C48 92 36 92 36 84ZM51 36C51 28 63 28 63 36V84C63 92 51 92 51 84ZM66 36C66 28 78 28 78 36V84C78 92 66 92 66 84ZM81 36C81 28 93 28 93 36V84C93 92 81 92 81 84ZM12 90V100M87 90V100M93 80H100V66M97 66H104V60H97ZM20 22C12 15 27 10 20 2M50 22C42 15 57 10 50 2M80 22C72 15 87 10 80 2",
    dark: "M12 30H18V90H12ZM27 30H33V90H27ZM42 30H48V90H42ZM57 30H63V90H57ZM72 30H78V90H72ZM87 30H93V90H87Z",
};
const BONES: Doodle = Doodle { lines: "M26 50H80M2 50C8 36 18 33 27 36C24 46 24 54 27 64C18 67 8 64 2 50ZM36 32C40 42 40 58 36 68M47 35C51 44 51 56 47 65M57 38C61 45 61 55 57 62M67 41C70 46 70 54 67 59M80 50L98 34C93 45 93 55 98 66ZM11 44L17 50M17 44L11 50M4 54L10 55", dark: "M80 50L98 34C93 45 93 55 98 66Z" };
const SAUCER: Doodle = Doodle {
    lines: "M4 34C14 22 86 22 96 34C86 47 14 47 4 34ZM30 26C30 4 70 4 70 26M22 36C24 39 28 39 29 36M46 38C48 41 53 41 54 38M71 36C73 39 77 39 78 36M28 44L10 98M72 44L90 98M50 64C43 64 41 70 42 76C43 83 57 83 58 76C59 70 57 64 50 64ZM44 64C38 58 43 53 47 59M56 64C62 58 57 53 53 59M57 80C66 82 62 91 72 91M46 71V72M54 71V72",
    dark: "M4 34C30 42 70 42 96 34C86 47 14 47 4 34Z",
};
const DOODLES: [&Doodle; 14] = [&RADIATOR, &CUBES, &SKULL, &SNAIL, &EYE, &GUITAR, &CACTUS, &CLOUD, &PLANET, &TAPE, &SPIDER, &BOLT, &BONES, &SAUCER];
/// And one that's never in a margin: it holds one up.
const HEN: Doodle = Doodle {
    lines: "M8 30C4 46 12 70 38 74C60 78 74 64 74 46C74 36 70 28 72 18C73 8 60 6 56 14C52 26 46 36 34 36C24 36 16 26 8 30ZM73 13L87 19L73 23M57 12C54 2 60 1 61 7C63 -1 70 0 68 8M74 24C78 29 74 34 71 29M26 48C34 63 50 63 56 48C48 53 36 53 26 48M36 74V94M28 98L36 94L45 98M50 73V94M43 98L50 94L60 98M65 14V16",
    dark: "M26 48C34 63 50 63 56 48C48 53 36 53 26 48Z",
};

impl Doodle {
    /// As he draws it, `big` across from (`x`, `y`), its lines first.
    fn strokes(&self, m: &Map, pen: f32, who: u32) -> Vec<Stroke> {
        let mut all = strokes(self.lines, m, pen, who);
        let dark = Path { runs: shape::path(self.dark).into_iter().map(|r| r.0).collect() };
        all.extend(hatched(&dark.moved(m), LEAN, (pen * 1.8).max(3.2), pen * 0.85, 2.0, who + 300));
        all
    }
}

/// His own thumb, traced: from its tip, back to the right. It's the one thing here that's drawn properly.
fn thumb(c: &mut Clear, m: &Map, n: u32) {
    let pen = 2.6;
    let line = |d: &str, wide: f32, who: u32| strokes(d, m, wide, who);
    let whole = "M1.60 -.36C1.30 -.34 1.12 -.30 .96 -.33C.82 -.36 .70 -.38 .58 -.34C.42 -.28 .26 -.25 .12 -.18C.02 -.12 -.03 -.03 0 .07C.03 .17 .14 .24 .28 .27C.46 .31 .60 .29 .74 .31C.92 .34 1.10 .42 1.60 .46Z";
    let solid = Path { runs: shape::path(whole).into_iter().map(|r| r.0).collect() };
    c.fill(&solid, m, WHITE);
    let mut shade_in = hatched(&Path::svg("M.10 .19C.30 .30 .60 .26 .76 .31C.92 .34 1.10 .42 1.60 .46V.30C1.20 .27 .96 .18 .74 .17C.50 .17 .30 .18 .10 .10Z").moved(m), LEAN, 5.2, 1.9, 3.0, 700);
    shade_in.extend(hatched(&Path::svg("M.80 -.30C.90 -.33 1.2 -.32 1.60 -.36V-.26C1.3 -.24 1.0 -.22 .84 -.24Z").moved(m), LEAN, 5.2, 1.7, 2.0, 800));
    c.fill(&drawn(&shade_in, n, f32::MAX, 0.8), &Map::ID, faint(BLUE, 0.88));
    let mut ink = line(whole, pen, 710);
    ink.extend(line("M1.60 -.355C1.30 -.335 1.12 -.295 .96 -.325C.82 -.355 .70 -.375 .58 -.335C.42 -.275 .26 -.245 .12 -.175C.02 -.115 -.03 -.03 .005 .07", pen * 0.8, 712));
    // Its nail, the moon on that, and the creases where it bends.
    ink.extend(line("M.05 -.10C.12 -.17 .24 -.21 .36 -.22C.44 -.21 .47 -.13 .45 -.05C.43 .02 .36 .06 .26 .06C.16 .07 .08 .05 .03 .01", pen * 0.9, 720));
    ink.extend(line("M.385 -.205C.345 -.15 .34 -.04 .37 .035", pen * 0.65, 724));
    ink.extend(line("M.69 -.30C.665 -.20 .665 -.10 .69 -.02M.75 -.28C.725 -.16 .73 -.06 .76 .04M.82 -.24C.80 -.16 .805 -.10 .82 -.04", pen * 0.75, 726));
    ink.extend(line("M.14 .13C.24 .18 .34 .18 .44 .17M.12 .185C.22 .225 .30 .225 .38 .22", pen * 0.6, 730));
    ink.retain(|s| s.long > 1.0);
    c.fill(&drawn(&ink, n, f32::MAX, 0.8), &Map::ID, faint(TWICE, 0.94));
}

// --- Paper ------------------------------------------------------------------------------------------------------------------------------------

/// What's on his desk: the paper, two clear sheets, and somewhere to put a picture down.
/// How many pages are kept: two for what's going on, and the four drawings of something that isn't changing.
const PAGES_KEPT: usize = 6;

struct Desk {
    his: Clear,
    hers: Clear,
    /// What's on each of them, for it not to be written again until it's another.
    wrote: [u64; 2],
    /// Paper with nothing on it that was ever written: which, and its pixels.
    papers: Vec<(u64, Vec<u8>)>,
    /// What's under the paper; and the paper with all that's on it, for it to be moved about.
    under: Vec<u8>,
    over: Vec<u8>,
    names: Vec<(u64, Rc<Name>)>,
    /// The last two pages that were flicked through, and which they were.
    pages: [(i32, Vec<u8>); 2],
    /// A page as something to be moved about, and which it is.
    loose: Option<(u64, Rc<Vec<u8>>)>,
    /// The page he fills with ink, as far as it's made.
    filled: Option<Filled>,
    w: usize,
}

impl Desk {
    fn new(w: usize, h: usize) -> Desk {
        Desk { his: Clear::new(w, h), hers: Clear::new(w, h), wrote: [0; 2], papers: Vec::new(), under: Vec::new(), over: Vec::new(), names: Vec::new(), pages: [(-9, Vec::new()), (-9, Vec::new())], loose: None, filled: None, w }
    }

    /// Where the page `which` is, if it's one of those that are kept: the last of them now, since it's wanted.
    fn finds(&mut self, which: u64, s: &Stage) -> Option<usize> {
        let i = self.papers.iter().position(|p| p.0 == which && p.1.len() == s.pixels().len())?;
        let page = self.papers.remove(i);
        self.papers.push(page);
        Some(self.papers.len() - 1)
    }

    /// `s` as it is, kept as the page `which`: in place of the one that's been wanted least lately, but for the ruled one.
    fn keeps(&mut self, which: u64, s: &Stage) {
        let old = self.papers.iter().position(|p| p.0 != 0).filter(|_| self.papers.len() >= PAGES_KEPT);
        let mut page = old.map_or(Vec::new(), |i| self.papers.remove(i).1);
        page.clear();
        page.extend_from_slice(s.pixels());
        self.papers.push((which, page));
    }

    /// The page `which` on `s`, all of it: made by `make` if it isn't here.
    fn page(&mut self, s: &mut Stage, which: u64, make: impl FnOnce(&mut Desk, &mut Stage)) {
        if let Some(i) = self.finds(which, s) {
            s.pixels_mut().copy_from_slice(&self.papers[i].1);
            return;
        }
        make(self, s);
        self.keeps(which, s);
    }

    /// The same, of something that's stuck on the page, and moved by `m` since: only `face` of it's there, as it was when `make` made it.
    fn stuck(&mut self, s: &mut Stage, which: u64, (face, m): (&Path, &Map), make: impl FnOnce(&mut Desk, &mut Stage)) {
        let i = self.finds(which, s).unwrap_or_else(|| {
            self.under.clear();
            self.under.extend_from_slice(s.pixels());
            make(self, s);
            self.keeps(which, s);
            s.pixels_mut().copy_from_slice(&self.under);
            self.papers.len() - 1
        });
        if let Some((_, page)) = self.papers.get(i) {
            piece(s, page, face, m);
        }
    }

    /// What's on `s`, to be moved about: the page `which`, which is only picked up once.
    fn picked_up(&mut self, which: u64, s: &Stage) -> Rc<Vec<u8>> {
        if let Some((k, page)) = &self.loose
            && *k == which
            && page.len() == s.pixels().len()
        {
            return page.clone();
        }
        let page = Rc::new(s.pixels().to_vec());
        self.loose = Some((which, page.clone()));
        page
    }

    fn has_up(&self, which: u64) -> bool {
        self.loose.as_ref().is_some_and(|l| l.0 == which)
    }

    /// The name, its capitals `cap` tall, as he drew it the `who`th time he did.
    fn name(&mut self, cap: f32, who: u32, small: bool) -> Rc<Name> {
        let key = u64::from(cap.to_bits()) << 32 | u64::from(who);
        if let Some((_, n)) = self.names.iter().find(|n| n.0 == key) {
            return n.clone();
        }
        let name = Rc::new(Name::new(cap, who, small));
        if self.names.len() >= 6 {
            self.names.remove(0);
        }
        self.names.push((key, name.clone()));
        name
    }

    /// Something an ident's going to want, made while there's nothing much else to do: one thing a picture.
    fn warm(&mut self, s: &Stage, air: &Air) {
        let small = s.small();
        let names = if small { [(196.0f32, 7u32), (188.0, 3), (205.0, 11), (196.0, 23)] } else { [(138.0, 7), (150.0, 3), (188.0, 11), (174.0, 23)] };
        if let Some((cap, who)) = names.into_iter().find(|(cap, who)| !self.names.iter().any(|n| n.0 == u64::from(cap.to_bits()) << 32 | u64::from(*who))) {
            self.name(cap, who, small);
        } else if !self.papers.iter().any(|p| p.0 == 0) {
            let mut page = Stage::new(s.w, s.h);
            self.page(&mut page, 0, |_, s| ruled(s));
        } else if self.filled.as_ref().is_none_or(|f| !f.made(air)) {
            self.filled(s, air, 26);
        }
    }

    /// The page he fills with ink, `more` of its lines further on.
    fn filled(&mut self, s: &Stage, air: &Air, more: usize) -> &mut Filled {
        let (small, wide) = (s.small(), s.wide());
        if self.filled.as_ref().is_none_or(|f| f.seed != air.seed) {
            let (cap, place) = through_at(small, wide);
            let round = self.name(cap, 11, small).blocks.iter().fold(Path::default(), |all, b| all.and(b.shape.clone())).moved(&place);
            self.filled = Some(Filled::new(s, round, air));
        }
        let paper = self.papers.iter().find(|p| p.0 == 0).map(|p| p.1.as_slice());
        let f = self.filled.get_or_insert_with(|| Filled::new(s, Path::default(), air));
        f.further(paper, more);
        f
    }

    /// His clear sheet with what `draw` puts on it, unless `key` says it's there already.
    fn blue(&mut self, key: u64, draw: impl FnOnce(&mut Clear)) -> &Clear {
        if self.wrote[0] != key {
            self.his.wipe();
            draw(&mut self.his);
            self.wrote[0] = key;
        }
        &self.his
    }

    fn red(&mut self, key: u64, draw: impl FnOnce(&mut Clear)) -> &Clear {
        if self.wrote[1] != key {
            self.hers.wipe();
            draw(&mut self.hers);
            self.wrote[1] = key;
        }
        &self.hers
    }
}

/// A number for what's drawn and how far it's got, for `Desk::blue` and `Desk::red`.
fn keyed(what: u32, parts: &[f32]) -> u64 {
    parts.iter().fold(0xcbf2_9ce4_8422_2325 ^ u64::from(what), |n, p| (n ^ u64::from(p.to_bits())).wrapping_mul(0x0100_0000_01b3)) | 1
}

/// A piece of `page`, `path` of it, where `m` puts it: a page has nothing to be seen through and no edge that shows (what's torn has its white
/// under it), so it's laid down a row at a time, as it is.
fn piece(s: &mut Stage, page: &[u8], path: &Path, m: &impl Flat) {
    let (w, h, k) = (s.w, s.h, s.k);
    let page = page.as_chunks::<4>().0;
    if page.len() != w * h || w < 2 || h < 2 {
        return;
    }
    // Where its edges cross the middle of each row, and which way.
    let mut crossed: Vec<(u32, f32, i32)> = Vec::new();
    for run in &path.moved(m).runs {
        for (i, a) in run.iter().enumerate() {
            let b = run[(i + 1) % run.len()];
            let (way, a, b) = if a.1 < b.1 { (1, *a, b) } else { (-1, b, *a) };
            if a.1 == b.1 || !(a.0 + a.1 + b.0 + b.1).is_finite() {
                continue;
            }
            let (from, to) = ((a.1 * k - 0.5).ceil().clamp(0.0, h as f32) as u32, (b.1 * k - 0.5).ceil().clamp(0.0, h as f32) as u32);
            let slope = (b.0 - a.0) / (b.1 - a.1);
            crossed.extend((from..to).map(|y| (y, (a.0 + ((y as f32 + 0.5) / k - a.1) * slope) * k, way)));
        }
    }
    crossed.sort_unstable_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let back = m.back();
    let still = back.iter().zip([1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]).all(|(a, b)| (a - b).abs() < 1e-5);
    // Where a pixel is on the page, in 65536ths of its pixels.
    let at = |x: f32, y: f32| {
        let (x, y) = (x / k, y / k);
        let over = k / (back[6] * x + back[7] * y + back[8]);
        let p = [(back[0] * x + back[1] * y + back[2]) * over, (back[3] * x + back[4] * y + back[5]) * over - 0.5];
        p.map(|v| (v.clamp(-9000.0, 9000.0) * 65536.0) as i32)
    };
    let (most_u, most_v) = ((w as i32 - 1) << 16, ((h as i32 - 1) << 16) - 1);
    // Where nothing's nearer than anything else, eight pixels on is always as much further on.
    let eight = (back[6] == 0.0 && back[7] == 0.0).then(|| [back[0], back[3]].map(|v| (v / back[8] * 8.0 * 65536.0) as i32));
    let mut turns = 0;
    let all = s.pixels_mut().as_chunks_mut::<4>().0;
    for two in crossed.windows(2) {
        let ((y, x0, way), (next, x1, _)) = (two[0], two[1]);
        turns += way;
        if y != next {
            turns = 0;
            continue;
        }
        let (from, to) = ((x0 - 0.5).ceil().clamp(0.0, w as f32) as usize, (x1 - 0.5).ceil().clamp(0.0, w as f32) as usize);
        if turns == 0 || from >= to {
            continue;
        }
        let line = y as usize * w;
        if still {
            all[line + from..line + to].copy_from_slice(&page[line + from..line + to]);
            continue;
        }
        let mut here = at(from as f32 + 0.5, y as f32 + 0.5);
        for (i, part) in all[line + from..line + to].chunks_mut(8).enumerate() {
            let there = eight.map_or_else(|| at((from + (i + 1) * 8) as f32 + 0.5, y as f32 + 0.5), |e| [here[0].wrapping_add(e[0]), here[1].wrapping_add(e[1])]);
            let (du, dv) = (there[0].wrapping_sub(here[0]) >> 3, there[1].wrapping_sub(here[1]) >> 3);
            // As long as it's hardly turned, eight of them are next to each other on the page too, and can be taken all at once.
            let (first, high) = ((here[0].wrapping_add(4 * du) >> 16) - 4, here[1].wrapping_add(4 * dv));
            if (du - 65536).abs() < 2600
                && dv.abs() < 4200
                && first >= 0
                && first < w as i32 - 8
                && (0..most_v).contains(&high)
                && let Some(part) = part.as_flattened_mut().first_chunk_mut::<32>()
            {
                let from = (high >> 16) as usize * w + first as usize;
                let f = (high as u32 >> 8) as u16 & 255;
                if let (Some(a), Some(b)) = (page.get(from..from + 8).and_then(|a| a.as_flattened().first_chunk::<32>()), page.get(from + w..from + w + 8).and_then(|b| b.as_flattened().first_chunk::<32>())) {
                    for i in 0..32 {
                        part[i] = ((u16::from(a[i]) * (256 - f) + u16::from(b[i]) * f) >> 8) as u8;
                    }
                }
                here = there;
                continue;
            }
            let [mut u, mut v] = here;
            for p in part {
                // Between the two rows it's between: it's its rules that would show a step.
                let (cu, cv) = (u.clamp(0, most_u), v.clamp(0, most_v));
                let from = (cv >> 16) as usize * w + (cu >> 16) as usize;
                if let (Some(a), Some(b)) = (page.get(from), page.get(from + w)) {
                    let f = (cv as u32 >> 8) & 255;
                    let (a, b) = (u32::from_le_bytes(*a), u32::from_le_bytes(*b));
                    let even = (((a & 0x00ff_00ff) * (256 - f) + (b & 0x00ff_00ff) * f) >> 8) & 0x00ff_00ff;
                    let odd = (((a >> 8) & 0x00ff_00ff) * (256 - f) + ((b >> 8) & 0x00ff_00ff) * f) & 0xff00_ff00;
                    *p = (even | odd | 0xff00_0000).to_le_bytes();
                }
                (u, v) = (u.wrapping_add(du), v.wrapping_add(dv));
            }
            here = there;
        }
    }
}

/// `path`, only as far as the picture goes, and a little over, for it to be able to turn a little: at its foot by more, since it's turned about
/// its top.
fn within(path: &Path, wide: f32) -> Path {
    const OVER: f32 = 6.0;
    let cut = |p: &Path, x: f32, there: Map, back: Map| before(&p.moved(&there), x).moved(&back);
    let (flip, over) = (Map::scale(-1.0, 1.0), Map([0.0, 1.0, 0.0, 1.0, 0.0, 0.0]));
    let up = over.then(flip);
    let p = cut(path, wide + OVER, Map::ID, Map::ID);
    let p = cut(&p, OVER, flip, flip);
    let p = cut(&p, 480.0 + 3.5 * OVER, over, over);
    cut(&p, OVER, up, up.inverse())
}

/// The shade under something `up` off what it's over: soft, and further off the higher it is.
fn shade(s: &mut Stage, path: &Path, m: &Map, up: f32, much: f32) {
    let [l, t, r, b] = path.bounds();
    let big = (r - l).max(b - t).max(1.0);
    let m = m.then(Map::shift(up * 0.35, up * 0.75));
    if big > 300.0 {
        // What's big is a sheet or a label, and shows only its edges' shade: a side at a time, each a small piece of the picture.
        for i in 0..8 {
            let far = up * (0.1 + 0.135 * i as f32);
            let [out, inn] = [-far, far].map(|d| [(l + d, t + d), (r - d, t + d), (r - d, b - d), (l + d, b - d)]);
            for j in 0..4 {
                let next = (j + 1) % 4;
                s.fill(&Path::of(vec![out[j], out[next], inn[next], inn[j]]), &m, faint([24, 20, 40], much * 0.155));
            }
        }
        return;
    }
    let at = m.at(((l + r) / 2.0, (t + b) / 2.0));
    for i in 0..4 {
        let k = 1.0 + (i as f32 - 1.2) * up * 1.1 / big;
        s.fill(path, &m.then(Map::scale(k, k).about(at)), faint([24, 20, 40], much * 0.27));
    }
}

/// The shade of a sheet's own edge, `up` off what it's over: `edge` is that, without its roughness.
fn edge_shade(s: &mut Stage, edge: &[P], m: &Map, up: f32, much: f32) {
    // The further up, the more steps it takes for none to show.
    let steps = 5 + (up / 9.0).clamp(0.0, 7.0) as usize;
    for i in 0..steps {
        let wide = up * lerp(0.4, 2.2, i as f32 / (steps - 1) as f32);
        s.fill(&Path::ribbon(edge, |_| wide), &m.then(Map::shift(up * 0.22, up * 0.42)), faint([24, 20, 40], much * 1.1 / steps as f32));
    }
}

/// The shade beside an edge that's as good as straight, from `a` to `b`: as far as `far` from it, and softer all the way; and only a little of it
/// on the side `own` is on, which what casts it covers.
fn straight_shade(s: &mut Stage, a: P, b: P, own: P, far: f32) {
    let l = (b.0 - a.0).hypot(b.1 - a.1).max(1e-3);
    let n = (-(b.1 - a.1) / l, (b.0 - a.0) / l);
    let off = |p: P, by: f32| (p.0 + n.0 * by, p.1 + n.1 * by);
    let (one, other) = if (own.0 - a.0) * n.0 + (own.1 - a.1) * n.1 > 0.0 { (8.0, -far) } else { (far, -8.0) };
    s.each(&Path::of(vec![off(a, one), off(b, one), off(b, other), off(a, other)]), &Map::ID, How::Over, |x, y| {
        let d = ((x - a.0) * n.0 + (y - a.1) * n.1).abs() / far;
        ([24, 20, 40], 0.46 * (1.0 - d.min(1.0)).powi(2))
    });
}

/// What of a sheet's its torn edge: all of `out` that isn't in `face`.
fn rim(out: &Path, face: &Path) -> Path {
    let mut all = out.clone();
    all.runs.extend(face.runs.iter().map(|r| r.iter().rev().copied().collect::<Vec<P>>()));
    all
}

/// A clean page: ruled, with its margin.
fn ruled(s: &mut Stage) {
    lined(s, true);
}

/// A ruled page, and its margin's line if it's to have one.
fn lined(s: &mut Stage, margin: bool) {
    let wide = s.wide();
    s.ground(Paint::Along((0.0, 0.0), (wide * 0.8, 480.0), &[(0.0, [254, 252, 243]), (0.55, PAPER), (1.0, [240, 235, 218])]));
    let mut rules = Path::default();
    for i in 0..18 {
        rules = rules.and(Path::rect(-10.0, FIRST + i as f32 * PITCH, wide + 20.0, 1.0f32.max(0.6 / s.k)));
    }
    if s.small() {
        s.fill(&rules, &Map::ID, faint(RULE, 0.4));
    } else {
        s.fill(&rules, &Map::ID, RULE);
    }
    if margin {
        s.fill(&Path::rect(edge(s.small()) - 1.0, -10.0, 2.0f32.max(1.0 / s.k), 500.0), &Map::ID, MARGIN);
    }
    if !s.small() {
        s.fibres();
    }
}

/// A test, as the photocopier gave it: a heading, a question, and a row of dots to answer on. `about` is how it's lying.
fn test(s: &mut Stage, question: &str, about: &Map) {
    let wide = s.wide();
    s.ground(Paint::Along((0.0, 0.0), (wide * 0.8, 480.0), &[(0.0, [254, 253, 247]), (0.55, [250, 248, 240]), (1.0, [239, 235, 222])]));
    if s.small() {
        s.fill(&Path::rect(40.0, 330.0, wide - 80.0, 9.0), &Map::ID, faint(PRINT, 0.5));
        return;
    }
    let mid = wide / 2.0;
    let mut print = Path::default();
    let mut say = |w: &Word, x: f32, y: f32, cap: f32| print.runs.extend(w.path().moved(&put(x, y, cap, 0.0)).runs);
    let head = word(&HEADING, t::MOTTO.t(), 0.10);
    // What's to be read of it's in title safe, however crooked it lies.
    const FROM: f32 = 70.0;
    say(&head, mid - head.wide * 10.0, 54.0, 20.0);
    let lines = wrapped(&PRINTED, question, (wide - FROM * 2.0) / 15.0, 0.02);
    for (i, l) in lines.iter().take(2).enumerate() {
        say(l, FROM, 112.0 + i as f32 * 25.0, 15.0);
    }
    let mark = word(&PRINTED, t::SEE_ME_MARK.t(), 0.02);
    say(&mark, wide - FROM - mark.wide * 13.0, 150.0, 13.0);
    print = print.and(Path::rect(FROM, 86.0, wide - FROM * 2.0, 2.2)).and(Path::rect(FROM, 90.6, wide - FROM * 2.0, 0.9));
    for i in 0..((wide - FROM * 2.0) / 7.5) as usize {
        print.runs.push(Path::rect(FROM + i as f32 * 7.5, 319.0, 2.4, 2.4).runs.remove(0));
    }
    // What was on the copier's glass, and the light that got in under its lid.
    for i in 0..14u32 {
        print.runs.push(Path::rect(chance(i, 61) * wide, chance(i, 62) * 480.0, 1.0 + chance(i, 63), 1.0 + chance(i, 64)).runs.remove(0));
    }
    s.fill(&print, about, faint(PRINT, 0.94));
    for i in 0..5 {
        s.fill(&Path::of(vec![(wide + 40.0, -40.0), (wide + 40.0, 520.0), (wide - 3.0 - i as f32 * 3.0, 520.0), (wide + 6.0 - i as f32 * 3.0, -40.0)]), about, faint(PRINT, 0.10));
    }
    s.fibres();
}

/// A torn edge along `points`: rough at every size, each `who` its own way.
fn torn(points: &[P], rough: f32, who: u32) -> Vec<P> {
    let mut out = Vec::new();
    let mut s = 0.0;
    for two in points.windows(2) {
        let (dx, dy) = (two[1].0 - two[0].0, two[1].1 - two[0].1);
        let l = dx.hypot(dy).max(1e-3);
        let steps = (l / 5.0).ceil() as usize;
        for i in 0..steps.min(400) {
            let k = i as f32 / steps as f32;
            let at = s + l * k;
            let off = rough * (wander(who, at / 31.0) + 0.55 * wander(who ^ 9, at / 11.0) + 0.5 * wander(who ^ 17, at / 5.0));
            out.push((two[0].0 + dx * k - dy / l * off, two[0].1 + dy * k + dx / l * off));
        }
        s += l;
    }
    out.extend(points.last());
    out
}

// --- The house ----------------------------------------------------------------------------------------------------------------------------------

/// What it keeps from one picture to the next: what takes a while to make, and what's been written, which stays.
pub(in super::super) struct SeeMe {
    desk: Option<Desk>,
    /// The margin beside the video: a clear sheet no wider than that, and what's on it.
    margin: Option<(Clear, u64)>,
    /// The song, once there is one, when this video began, and how many there've been of its; and when the next one's to, once that's known.
    seed: Option<u32>,
    began: f64,
    number: u32,
    next: Option<f64>,
    /// Which ident was last.
    after: usize,
    worn: Option<Worn>,
    ringed: Option<(P, f32, f64)>,
    /// The doors that have been cut in the page, where they are and how big: none of them shuts quite as it did.
    doors: Vec<[f32; 4]>,
    fact: Option<Door>,
    game: Option<Game>,
    /// When the song went on again, with the game still lying there.
    played: Option<f64>,
}

/// What he's drawn on somebody in the video: where their head was when he last looked, how big it was, and when that was.
#[derive(Clone, Copy)]
struct Worn {
    at: P,
    big: f32,
    look: i64,
}

pub(in super::super) fn new() -> SeeMe {
    SeeMe { desk: None, margin: None, seed: None, began: 0.0, number: 0, next: None, after: 9, worn: None, ringed: None, doors: Vec::new(), fact: None, game: None, played: None }
}

impl SeeMe {
    fn desk(&mut self, s: &Stage) -> &mut Desk {
        if self.desk.as_ref().is_none_or(|d| d.w != s.w) {
            self.desk = None;
        }
        self.desk.get_or_insert_with(|| Desk::new(s.w, s.h))
    }
}

/// How far a pen's got that began at `from` and takes `long`: by fifteenths of a second, which is as often as he's looked at.
fn penned(at: f32, from: f32, long: f32) -> f32 {
    span((at * 15.0).floor() / 15.0 + 1.0 / 15.0, from, long)
}

// --- Question 7 ---------------------------------------------------------------------------------------------------------------------------------

/// A test drops on the video. He answers it, crosses that out, and answers it again. She ticks it; and it's torn along the tick.
const QUESTION: Span = Span { before: 1.1, after: 1.95, covers: (-0.85, 1.45) };

fn question(d: &mut Desk, s: &mut Stage, at: f32, air: &Air) {
    let small = s.small();
    let (wide, mid) = (s.wide(), s.middle());
    let which = (air.chance(701) * 3.0) as usize;
    let text = [&t::SEE_ME_ACID, &t::SEE_ME_CHANNEL, &t::SEE_ME_TAKE][which.min(2)].t();
    let crooked = Map::turn(lerp(0.012, 0.026, air.chance(702)) * if air.chance(703) < 0.5 { -1.0 } else { 1.0 }).about(mid);
    // Once in a while it's the wrong way up, and nobody minds.
    let about = if air.chance(704) < 1.0 / 12.0 { Map::turn(PI).about(mid).then(crooked) } else { crooked };
    if at < DOWN || at >= TEARS {
        d.under.clear();
        d.under.extend_from_slice(s.pixels());
    }
    let torn_up = keyed(21, &[air.seed as f32]);
    if at >= TEARS && d.has_up(torn_up) {
        let page = d.picked_up(torn_up, s);
        tear(s, &page, at - TEARS, &crooked, small);
        return;
    }
    d.page(s, u64::from(air.seed) << 8 | 1, |_, s| test(s, text, &about));
    // What's on it, all of it the way it's lying.
    let n = drawing(at);
    let (cap, x) = if small { (196.0, 26.0) } else { (138.0, 222.0) };
    let base = 320.0;
    let name = d.name(cap, 7, small);
    let (answer, crossed, drawn_in) = (penned(at, 0.35, 0.24), penned(at, 0.63, 0.20), penned(at, 0.80, 0.62));
    if answer > 0.0 {
        let key = keyed(1 + n, &[answer, crossed, drawn_in, air.seed as f32]);
        d.blue(key, |c| {
            if !small {
                wrong(c, which, &crooked, n, (answer, crossed), air);
            }
            name.draw(c, &Map::shift(x, base - cap).then(crooked), n, drawn_in);
        })
        .soak(s, 1.0);
    }
    let (ticked, marked, ringed) = (out(span(at, 1.50, frames(10.0))), smooth(span(at, 1.86, 0.20)), smooth(span(at, 2.08, 0.16)));
    if ticked > 0.0 {
        let key = keyed(90, &[ticked, marked, ringed]);
        d.red(key, |c| {
            c.fill(&her_tick(small, ticked), &crooked, faint(RED, 0.95));
            if !small && marked > 0.0 {
                let line = figures("1/1", (90.0, 363.0), 42.0, 4.2, 900);
                let ring = strokes("M.62 .02C.20 -.06 -.02 .24 0 .54C.03 .88 .40 1.04 .70 .94C1.0 .82 1.06 .44 .88 .22C.76 .06 .56 0 .38 .06", &Map([98.0, 0.0, 68.0, 0.0, 84.0, 342.0]), 4.2, 940);
                c.fill(&drawn(&line, 0, marked * length(&line), 0.0), &crooked, faint(RED, 0.95));
                c.fill(&drawn(&ring, 0, ringed * length(&ring), 0.0), &crooked, faint(RED, 0.95));
            }
        })
        .soak(s, 0.0);
    }
    if at < DOWN {
        // It comes down flat, from over our shoulder.
        let k = span(at, 0.0, DOWN).powi(2);
        let page = d.picked_up(keyed(20, &[air.seed as f32]), s);
        s.pixels_mut().copy_from_slice(&d.under);
        let eye = Eye::new([mid.0, mid.1, -640.0], [mid.0, mid.1, 0.0], 0.0, 640.0, mid);
        let m = eye.card([lerp(-40.0, 0.0, k), lerp(-330.0, 0.0, k), lerp(-250.0, 0.0, k)], [lerp(0.55, 0.0, k), 0.0, lerp(0.12, 0.0, k)], 1.0);
        piece(s, &page, &Path::rect(-2.0, -2.0, wide + 4.0, 484.0), &m);
    } else if at >= TEARS {
        // It's picked up when it's torn, whatever he's drawn on it last.
        let page = d.picked_up(torn_up, s);
        s.pixels_mut().copy_from_slice(&d.under);
        tear(s, &page, at - TEARS, &crooked, small);
    }
}

/// When it's down, and when it begins to tear.
const DOWN: f32 = 0.25;
const TEARS: f32 = 2.55;

/// Where her tick's put down, turns, and goes.
fn tick_at(small: bool) -> (P, P, P) {
    if small { ((452.0, 330.0), (520.0, 430.0), (690.0, -40.0)) } else { ((444.0, 362.0), (510.0, 440.0), (724.0, -82.0)) }
}

fn her_tick(small: bool, k: f32) -> Path {
    let (a, b, c) = tick_at(small);
    tick(a, b, c, if small { (22.0, 60.0) } else { (10.0, 44.0) }, k, 5)
}

/// What he answers first; and that crossed out.
fn wrong(c: &mut Clear, which: usize, m: &Map, n: u32, (answer, crossed): (f32, f32), air: &Air) {
    let pick = air.chance(705);
    let mut ink = Path::default();
    let mut box_ = [69.0, 226.0, 207.0, 322.0];
    let text = match (which, pick < 0.5) {
        (0, true) | (2, false) => Err("14"),
        (0, false) | (2, true) => Err("2"),
        (_, true) => Ok(t::SEE_ME_NO.t()),
        (_, false) => Ok(t::SEE_ME_RADIATOR.t()),
    };
    match text {
        Err(figure) => {
            let line = figures(figure, (81.0, 226.0), 92.0, 3.4, 60);
            let again = figures(figure, (83.0, 228.0), 90.0, 2.8, 160);
            let long = length(&line) + length(&again);
            let all: Vec<Stroke> = line.into_iter().chain(again).collect();
            ink = ink.and(drawn(&all, n, answer * long, 1.2));
            if figure.len() == 1 {
                box_[2] = 163.0;
            }
        }
        Ok(text) => {
            // Gone over three times, since he's sure of it.
            let lines = wrapped(&HIS, text, 150.0 / 34.0, 0.0);
            let cap = lines.iter().map(|l| 136.0 / l.wide.max(0.1)).fold(46.0, f32::min).max(16.0);
            let top = 318.0 - cap - (lines.len() - 1) as f32 * cap * 1.7;
            for (i, l) in lines.iter().take(3).enumerate() {
                let hand = |who: u32, far: f32| Hand { cap, far, loose: 1.0, who };
                let upto = answer * l.letters.len() as f32;
                for turn in 0..3 {
                    hand(70 + turn * 900, 0.7).write(&mut ink, l, (71.0 + chance(turn, 3) * 1.6, top + i as f32 * cap * 1.7 + chance(turn, 4) * 1.6), n + turn, upto);
                }
            }
            box_ = [65.0, top - 4.0, 77.0 + lines.iter().map(|l| l.wide).fold(0.0, f32::max) * cap, 322.0];
        }
    }
    c.fill(&ink, m, faint(BLUE, 0.94));
    if crossed > 0.0 {
        let [l, t, r, b] = box_;
        let (w, h) = (r - l, b - t);
        let mut out = match (air.chance(706) * 3.0) as u32 {
            // Five strokes, back and forth.
            0 => (0..5).map(|i| (l - 6.0 + w * 0.09 * i as f32, l + w * (0.62 + 0.11 * i as f32))).enumerate().map(|(i, (a, z))| Stroke::new(if i % 2 == 0 { vec![(a, t + 6.0), (z, b - 2.0)] } else { vec![(z + 4.0, b - 8.0), (a + 8.0, t - 2.0)] }, 3.4, 400 + i as u32)).collect(),
            // Round and round.
            1 => {
                let run = (0..=70).map(|i| i as f32 / 70.0).map(|k| (l + w * (0.04 + 0.92 * k) + (k * TAU * 6.5).cos() * w * 0.17, t + h * 0.52 + (k * TAU * 6.5).sin() * h * 0.42)).collect();
                vec![Stroke::new(run, 3.2, 410)]
            }
            // All of it, until there's nothing to read.
            _ => hatched(&Path::rect(l - 4.0, t + 2.0, w + 8.0, h - 4.0), LEAN, 7.5, 3.4, 14.0, 420),
        };
        for s in &mut out {
            s.wide *= 1.1;
        }
        c.fill(&drawn(&out, n, crossed * length(&out), 1.4), m, faint(TWICE, 0.94));
    }
}

/// The page, `t` seconds into being torn: from its left edge to where her tick turns, and up along that. What he did goes one way, and what she did
/// the other.
fn tear(s: &mut Stage, page: &[u8], t: f32, m: &Map, small: bool) {
    let (_, low, to) = tick_at(small);
    let wide = s.wide();
    let edge: Vec<P> = [(-30.0, 338.0), (150.0, 350.0), (206.0, 396.0), (310.0, 408.0), (low.0 - 24.0, low.1 + 2.0), (low.0 - 13.0, low.1 - 30.0), (lerp(low.0, to.0, 0.5) - 30.0, lerp(low.1, to.1, 0.5) - 6.0), (to.0 - 30.0, to.1)].into_iter().map(|p| m.at(p)).collect();
    let along = torn(&edge, 3.4, 77);
    let ripped = smooth(span(t, 0.0, 0.18));
    let gone = off(span(t, 0.12, 0.28));
    // It's still in one piece past where it's torn to.
    let front = along[((along.len() - 1) as f32 * ripped) as usize];
    let away = 0.075 * ripped;
    let his = Map::turn(away * 0.55).about(front).then(Map::shift(-gone * 760.0, -gone * 560.0)).then(Map::turn(gone * 0.10).about(front));
    let hers = Map::turn(-away * 0.45).about(front).then(Map::shift(gone * 560.0, gone * 640.0)).then(Map::turn(-gone * 0.10).about(front));
    let cut = |far: f32, who: u32| -> Vec<P> {
        along.iter().enumerate().map(|(i, p)| {
            let (a, b) = (along[i.saturating_sub(2)], along[(i + 2).min(along.len() - 1)]);
            let l = (b.0 - a.0).hypot(b.1 - a.1).max(1e-3);
            let far = far * (0.75 + 0.6 * wander(who, i as f32 / 2.3));
            (p.0 - (b.1 - a.1) / l * far, p.1 + (b.0 - a.0) / l * far)
        }).collect()
    };
    let upper = |edge: Vec<P>| Path::of([(-40.0, -100.0)].into_iter().chain(edge).collect());
    let lower = |edge: Vec<P>| Path::of([(-40.0, 560.0), (wide + 60.0, 560.0), (wide + 100.0, -100.0)].into_iter().chain(edge.into_iter().rev()).collect());
    let up = 10.0 + 50.0 * gone;
    // As much of the tear as is on the page, for its shade not to be longer than it.
    let torn: Vec<P> = along.iter().copied().filter(|p| p.0 > -6.0 && p.0 < wide + 6.0 && p.1 > -6.0).collect();
    // The white of the paper's own middle, along where it gave.
    for (rough, face, m) in [(lower(cut(-3.2, 5)), lower(along.clone()), hers), (upper(cut(2.0, 6)), upper(cut(-2.6, 8)), his)] {
        let (rough, face) = (within(&rough, wide), within(&face, wide));
        edge_shade(s, &torn, &m, up, 0.5);
        s.fill(&rim(&rough, &face), &m, [255, 255, 252]);
        piece(s, page, &face, &m);
    }
}

// --- Flick --------------------------------------------------------------------------------------------------------------------------------------

/// A thumb takes the video by its corner, and it's a page like any other. There are twenty-four behind it, twelve a second, and something happens
/// in the corner of them. She's ticked every one, by hand: it's the one time the red shivers.
const FLICK: Span = Span { before: 1.1, after: 1.65, covers: (-0.72, 1.24) };
/// When the first is all there, how many there are, and how many a second.
const PAGES_FROM: f32 = 0.36;
const PAGES: i32 = 24;
const A_SECOND: f32 = 12.0;

fn flick(d: &mut Desk, s: &mut Stage, at: f32, air: &Air) {
    let small = s.small();
    let along = (at - PAGES_FROM) * A_SECOND;
    // The page that's under the one that's turning, and how far that has got.
    let page = along.floor() as i32;
    let (page, turned) = if at < PAGES_FROM {
        let k = 0.17 * out(span(at, 0.02, 0.17)) + 0.83 * off(span(at, 0.14, PAGES_FROM - 0.14));
        (0, k)
    } else if page >= PAGES {
        let t = at - PAGES_FROM - PAGES as f32 / A_SECOND;
        (PAGES, 0.14 * out(span(t, 0.0, 0.12)) + 0.86 * off(span(t, 0.06, 0.26)))
    } else {
        (page, if page == 0 { 1.0 } else { span(along.fract(), 0.0, 0.86) })
    };
    let story = |i: i32| told(i, air);
    if page == 0 && at < PAGES_FROM {
        d.under.clear();
        d.under.extend_from_slice(s.pixels());
        leaf(d, s, 0, story(0), air);
        let under = std::mem::take(&mut d.under);
        turn(s, &under, turned, true);
        d.under = under;
    } else if page >= PAGES {
        d.under.clear();
        d.under.extend_from_slice(s.pixels());
        if turned < 1.0 {
            leaf(d, s, PAGES - 1, story(PAGES - 1), air);
            d.over.clear();
            d.over.extend_from_slice(s.pixels());
            s.pixels_mut().copy_from_slice(&d.under);
            let over = std::mem::take(&mut d.over);
            turn(s, &over, turned, true);
            d.over = over;
        }
    } else {
        if turned < 1.0 {
            leaf(d, s, page - 1, story(page - 1), air);
            d.over.clear();
            d.over.extend_from_slice(s.pixels());
        }
        leaf(d, s, page, story(page), air);
        if turned < 1.0 {
            let over = std::mem::take(&mut d.over);
            turn(s, &over, turned, false);
            d.over = over;
        }
    }
    // The thumb: in from the corner, a push for every page, and away with the last.
    let there = out(span(at, 0.0, 0.12)) * (1.0 - off(span(at, PAGES_FROM + PAGES as f32 / A_SECOND + 0.04, 0.16)));
    if there > 0.0 {
        let push = if along > 0.0 && page < PAGES { hop(along.fract()) * 5.0 } else { -14.0 * span(at, 0.05, 0.2) * (1.0 - span(at, 0.24, 0.1)) };
        let big = if small { 190.0 } else { 122.0 };
        let (x, y) = if small { (500.0, 372.0) } else { (538.0, 392.0) };
        let m = put(lerp(s.wide() + 60.0, x, there) + push, lerp(570.0, y, there) + push * 0.6, big, 0.56);
        s.fill(&Path { runs: shape::path("M1.60 -.36C1.12 -.30 .70 -.38 .58 -.34C.26 -.25 -.06 -.10 0 .07C.03 .27 .60 .29 .74 .31C.92 .34 1.10 .42 1.60 .46Z").into_iter().map(|r| r.0).collect() }, &m.then(Map::shift(7.0, 11.0)), faint([24, 20, 40], 0.22));
        s.fill(&Path::svg("M1.60 -.36C1.30 -.34 1.12 -.30 .96 -.33C.82 -.36 .70 -.38 .58 -.34C.42 -.28 .26 -.25 .12 -.18C.02 -.12 -.03 -.03 0 .07C.03 .17 .14 .24 .28 .27C.46 .31 .60 .29 .74 .31C.92 .34 1.10 .42 1.60 .46Z"), &m, PAPER);
        let n = drawing(at);
        d.blue(keyed(300 + n, &[m.0[2], m.0[5]]), |c| thumb(c, &m, n)).soak(s, 0.0);
    }
}

/// Which page of the story page `i` has on it: once in a while two stick, and he has to go at it again.
fn told(i: i32, air: &Air) -> i32 {
    if air.chance(724) < 1.0 / 12.0 {
        return match i {
            ..8 => i,
            8..11 => 7,
            11..16 => 7 + (i - 10) * 2,
            _ => 17,
        };
    }
    i
}

/// Page `i` of them, all of `s`, with the story's page `told` on it: kept, for as long as it's one of the last two.
fn leaf(d: &mut Desk, s: &mut Stage, i: i32, told: i32, air: &Air) {
    if let Some((_, px)) = d.pages.iter().find(|p| p.0 == i)
        && px.len() == s.pixels().len()
    {
        s.pixels_mut().copy_from_slice(px);
        return;
    }
    let small = s.small();
    d.page(s, 0, |_, s| ruled(s));
    let n = i as u32;
    let (cap, x) = if small { (188.0, 60.0) } else { (150.0, 140.0) };
    let base = FIRST + 11.0 * PITCH;
    let name = d.name(cap, 3, small);
    let which = ((air.chance(720) * 3.0) as usize).min(2);
    // One of them's upside down, and it isn't said which.
    let turned = i == 3 + (air.chance(721) * 18.0) as i32;
    let jog = Map::shift((chance(n, 81) - 0.5) * 2.4, (chance(n, 82) - 0.5) * 2.0);
    let m = if turned && !small { jog.then(Map::turn(PI).about((x + NAME * cap / 2.0, base - 30.0))) } else { jog };
    d.blue(keyed(400 + n, &[told as f32, air.seed as f32]), |c| match which {
        0 => brings_it(c, &name, (x, base, cap), told, &m, n, small),
        1 => drinks_it(c, &name, (x, base, cap), told, &m, n, small),
        _ => climbs_it(c, &name, (x, base, cap), told, &m, n, small),
    })
    .soak(s, 0.8);
    let (tx, ty) = (x + NAME * cap - 30.0 + (chance(n, 83) - 0.5) * 34.0, base + 26.0 + (chance(n, 84) - 0.5) * 18.0);
    let turn = Map::turn((chance(n, 85) - 0.5) * 0.3).about((tx, ty));
    let wide = if small { (12.0, 26.0) } else { (3.5, 9.0) };
    d.red(keyed(500 + n, &[tx]), |c| c.fill(&tick((tx, ty + 18.0), (tx + 16.0, ty + 42.0), (tx + 66.0, ty - 28.0), wide, 1.0, n), &turn, faint(RED, 0.95))).soak(s, 0.0);
    let old = usize::from(d.pages[0].0 > d.pages[1].0);
    let kept = &mut d.pages[old];
    kept.0 = i;
    kept.1.clear();
    kept.1.extend_from_slice(s.pixels());
}

/// How tall his rats are, for a name with capitals 150 tall.
const RAT_TALL: f32 = 88.0;

/// He brings the 1, puts it up, is proud of that, and is under it.
fn brings_it(c: &mut Clear, name: &Name, (x, base, cap): (f32, f32, f32), page: i32, m: &Map, n: u32, small: bool) {
    let top = Map::shift(x, base - cap);
    let jump = if page == 13 { Map::shift(0.0, -5.0) } else { Map::ID };
    for b in &name.blocks[..2] {
        b.over(c, &top.then(jump).then(*m), n);
    }
    let (home, tall) = (x + 2.12 * cap, RAT_TALL * cap / 150.0);
    let pen = if small { 8.0 } else { 2.3 };
    // The 1's middle, and how it's turned.
    let middle = (2.12 * cap, 0.5 * cap);
    let k = page as f32;
    let (at, turned) = match page {
        ..8 => ((lerp(690.0, home, k / 7.0) + 6.0, base - tall * 0.66 - 0.15 * cap - (k * PI).cos().abs() * 3.0), 1.42),
        8 => ((home + 4.0, base - tall - 0.22 * cap), 0.95),
        9 => ((home + 3.0, base - tall - 0.40 * cap), 0.38),
        10 | 11 => ((home, base - tall * 1.06 - 0.5 * cap), if page == 10 { -0.06 } else { 0.03 }),
        12 => ((home, base - 0.5 * cap - tall * 0.52), 0.04),
        _ => ((home, base - 0.5 * cap), 0.0),
    };
    let one = Map::turn(turned).about(middle).then(Map::shift(at.0 - middle.0, at.1 - middle.1));
    if page < 13 {
        let walk = (page < 8).then_some(k * 0.27);
        let rat = match page {
            ..8 => Rat { walk, lean: 0.16, tail: (k * 1.4).sin(), ..RAT },
            11 => Rat { nose: 0.42, eye: 0.0, lean: -0.10, ..RAT },
            12 => Rat { nose: 0.55, eye: 1.7, ..RAT },
            _ => Rat { nose: 0.2, lean: -0.05, ..RAT },
        };
        let squash = if page == 12 { 0.62 } else { 1.0 };
        let px = if page < 8 { at.0 - 6.0 } else { home };
        let him = Map([-tall * (2.0 - squash), 0.0, px, 0.0, tall * squash, base]).then(*m);
        // On his shoulder it's behind his head; over it, in front.
        if page >= 8 {
            rat.draw(c, &him, pen, n);
        }
        name.blocks[2].turned(c, &one.then(*m), n, pen * 1.1);
        if page < 8 {
            rat.draw(c, &him, pen, n);
        }
    } else {
        // What there is of him to be seen.
        let wag = (k * 1.3).sin() * 6.0;
        let right = x + NAME * cap;
        let tail = Stroke::new(through(&[(right - 24.0, base - 6.0), (right + 14.0, base - 2.0), (right + 34.0, base - 8.0 - wag * 0.4), (right + 52.0, base - 22.0 - wag), (right + 48.0, base - 34.0 - wag)]), pen * 1.15, 900);
        c.fill(&drawn(&[tail], n, f32::MAX, 0.9), m, faint(BLUE, 0.94));
        name.blocks[2].over(c, &one.then(*m), n);
        // He gives in: there's a flag on it.
        let up = span(k, 15.0, 2.0);
        if up > 0.0 && !small {
            let (foot, top) = ((right + 50.0, base - 28.0 - wag), (right + 60.0, base - 34.0 - wag - 66.0 * up));
            let wave = if page % 2 == 0 { 4.0 } else { -4.0 };
            let flag = [top, (top.0 + 15.0, top.1 + 4.0 + wave), (top.0 + 32.0, top.1 + 2.0 - wave), (top.0 + 31.0, top.1 + 24.0 - wave), (top.0 + 14.0, top.1 + 26.0 + wave), (top.0 - 2.0, top.1 + 23.0), top];
            c.fill(&Path::of(flag.to_vec()), m, WHITE);
            c.fill(&drawn(&[Stroke::new(vec![foot, top], pen * 1.3, 930), Stroke::new(flag.to_vec(), pen, 931)], n, f32::MAX, 0.9), m, faint(TWICE, 0.94));
        }
    }
    if page == 13 {
        // It lands.
        let right = x + NAME * cap + 12.0;
        let bang: Vec<Stroke> = [(-0.08f32, 1.0f32), (-0.42, 0.8), (-0.80, 0.62)].into_iter().enumerate().map(|(i, (a, l))| Stroke::new(vec![(right + a.cos() * 16.0, base + a.sin() * 20.0), (right + a.cos() * (16.0 + 46.0 * l), base + a.sin() * (20.0 + 46.0 * l))], pen * 1.3, 920 + i as u32)).collect();
        c.fill(&drawn(&bang, n, f32::MAX, 1.0), m, faint(TWICE, 0.94));
    }
}

/// He drinks what's in the drop, through a straw.
fn drinks_it(c: &mut Clear, name: &Name, (x, base, cap): (f32, f32, f32), page: i32, m: &Map, n: u32, small: bool) {
    let top = Map::shift(x, base - cap);
    for b in &name.blocks {
        b.over(c, &top.then(*m), n);
    }
    let (tall, pen) = (RAT_TALL * cap / 150.0, if small { 8.0 } else { 2.3 });
    let k = page as f32;
    let drunk = span(k, 5.0, 9.0);
    if drunk < 1.0 {
        // What's in it: down a page at a time, flat on top.
        let drop = logo().drop.moved(&Map([cap, 0.0, 0.0, 0.0, cap, 0.0]));
        let [_, t, _, b] = drop.bounds();
        let level = lerp(t + 3.0, b, drunk);
        let quarter = Map::turn(-PI / 2.0);
        let under = before(&drop.moved(&quarter.then(Map::scale(-1.0, 1.0))), -level).moved(&Map::scale(-1.0, 1.0).then(Map::turn(PI / 2.0)));
        c.fill(&drawn(&hatched(&under, LEAN, 3.0, 2.8, 0.6, 610), n, f32::MAX, 0.6), &top.then(*m), faint(TWICE, 0.95));
    }
    let stop = x - 46.0 * cap / 150.0;
    let rat = Rat { walk: (page < 4).then_some(k * 0.27), belly: smooth(drunk), eye: if page > 14 { 0.0 } else { 1.0 }, nose: if page > 14 { 0.24 } else { 0.0 }, lean: if page < 4 { 0.12 } else { 0.0 }, tail: if (5..15).contains(&page) { (k * 2.2).sin() } else { 0.0 }, ..RAT };
    let at = stood(lerp(-50.0, stop, (k / 4.0).min(1.0)), base, tall, false);
    if (4..15).contains(&page) {
        let (mouth, inn) = (at.at((0.40, -0.67)), top.at((0.47 * cap, 0.74 * cap)));
        let bend = (mouth.0 + 22.0, mouth.1 - 17.0);
        let straw = Path::ribbon(&[mouth, bend, inn], |_| pen * 2.9);
        c.fill(&straw, m, WHITE);
        let mut lines: Vec<Stroke> = [-1.0f32, 1.0].into_iter().enumerate().map(|(i, side)| Stroke::new(vec![(mouth.0, mouth.1 + side * pen * 1.3), (bend.0, bend.1 + side * pen * 1.3), (inn.0, inn.1 + side * pen * 1.3)], pen * 0.85, 640 + i as u32)).collect();
        lines.extend((0..3).map(|i| Stroke::new(vec![(bend.0 - 4.0 + i as f32 * 4.0, bend.1 - pen * 1.6), (bend.0 - 3.0 + i as f32 * 4.0, bend.1 + pen * 1.6)], pen * 0.7, 650 + i)));
        c.fill(&drawn(&lines, n, f32::MAX, 0.6), m, faint(BLUE, 0.94));
    }
    rat.draw(c, &at.then(*m), pen, n);
}

/// He goes along the top of it, and doesn't look where he's going.
fn climbs_it(c: &mut Clear, name: &Name, (x, base, cap): (f32, f32, f32), page: i32, m: &Map, n: u32, small: bool) {
    let top = Map::shift(x, base - cap);
    let (tall, pen) = (RAT_TALL * cap / 150.0, if small { 8.0 } else { 2.3 });
    let k = page as f32;
    let y = |v: f32| base - cap + v * cap;
    let gap = x + (1.255 + GAP) * cap;
    let (at, rat, behind) = match page {
        ..3 => ((x + 0.12 * cap, y(0.24) - (3 - page) as f32 * 62.0), Rat { eye: 1.6, tail: -1.4, ..RAT }, false),
        3..7 => ((x + lerp(0.12, 0.48, (k - 3.0) / 3.0) * cap, y(0.24)), Rat { walk: Some(k * 0.27), nose: 0.3, eye: 0.0, lean: 0.06, ..RAT }, false),
        7 => ((x + 0.78 * cap, y(-0.16)), Rat { walk: Some(0.2), nose: 0.2, lean: 0.3, ..RAT }, false),
        8 | 9 => ((x + lerp(1.0, 1.15, k - 8.0) * cap, y(0.0)), Rat { walk: Some(k * 0.27), nose: 0.3, eye: 0.0, lean: 0.06, ..RAT }, false),
        10 => ((gap, y(0.02)), Rat { nose: -0.5, eye: 1.7, ..RAT }, false),
        11 => ((gap, y(0.22)), Rat { nose: 0.5, eye: 1.8, tail: -1.6, ..RAT }, true),
        _ => ((gap, y(0.36)), Rat { nose: if page % 8 < 4 { 0.0 } else { 0.16 }, ..RAT }, true),
    };
    let left = page > 13 && (page / 3) % 2 == 1;
    let place = stood(at.0, at.1, tall, left).then(*m);
    if behind {
        rat.draw(c, &place, pen, n);
    }
    if page > 13 && !small {
        // And there's the other end of him, trying to walk.
        let mut legs: Vec<Stroke> = Vec::new();
        for (i, side) in [-1.0f32, 1.0].into_iter().enumerate() {
            let kick = if (page + i as i32) % 2 == 0 { 0.62 } else { -0.16 };
            let hip = (gap + 4.0 + side * 7.0, base + 4.0);
            let turn = Map::turn(-side * kick).then(Map::shift(hip.0, hip.1 + (30.0 * span(k, 13.0, 2.0) - 30.0)));
            let leg = [(-6.0, 0.0), (-5.0, 34.0), (5.0, 34.0), (6.0, 0.0)].map(|p| turn.at(p));
            let shoe = through(&[(-5.0, 34.0), (-6.0, 42.0), (13.0, 42.0), (15.0, 38.0), (5.0, 34.0)]).into_iter().map(|p| turn.at(p)).collect::<Vec<P>>();
            c.fill(&Path::of(leg.to_vec()).and(Path::of(shoe.clone())), m, WHITE);
            legs.extend(hatched(&Path::of(leg.to_vec()), LEAN, pen * 1.75, pen * 0.8, 1.0, 1700 + i as u32 * 40));
            legs.extend([Stroke::new(leg.to_vec(), pen, 1690 + i as u32), Stroke::new(shoe, pen * 1.1, 1694 + i as u32)]);
        }
        c.fill(&drawn(&legs, n, f32::MAX, 0.8), m, faint(BLUE, 0.94));
    }
    for b in &name.blocks {
        b.over(c, &top.then(*m), n);
    }
    if !behind {
        rat.draw(c, &place, pen, n);
    }
}

/// `old`, the page on top of what's on `s`, `k` of the way through being turned to the left: by its corner if `slow`, and by all of its edge if it's
/// only one of many.
fn turn(s: &mut Stage, old: &[u8], k: f32, slow: bool) {
    let (wide, w, h, u) = (s.wide(), s.w, s.h, s.k);
    if old.len() != s.pixels().len() {
        return;
    }
    // Where it's folded: at `x` half way down, and further left the lower it is.
    let slant = if slow { lerp(-1.05, -0.20, smooth(k * 1.6)) } else { -0.17 };
    let x = lerp(wide - 240.0 * slant + if slow { 0.0 } else { 6.0 }, -wide * 0.24, k);
    let bow = |y: f32| 26.0 * ((y - 240.0) / 240.0).powi(2) * smooth(k * 3.0);
    let fold = |y: f32| x + (y - 240.0) * slant + bow(y);
    // What's left of it lies as it did.
    let from = old.as_chunks::<4>().0;
    for (y, row) in s.pixels_mut().as_chunks_mut::<4>().0.chunks_exact_mut(w).enumerate() {
        let to = ((fold((y as f32 + 0.5) / u) * u + 0.5).max(0.0) as usize).min(w);
        row[..to].copy_from_slice(&from[y * w..y * w + to]);
    }
    // The rest stands up off it and over: as wide as it looks from above.
    let flat = if slow { lerp(0.72, 0.30, smooth(k * 1.3)) } else { 0.27 };
    let norm = (1.0 + slant * slant).sqrt();
    let n = (1.0 / norm, -slant / norm);
    let away = |(px, py): P| (px - fold(py)) / norm;
    let over = |p: P| {
        let d = away(p);
        (p.0 - n.0 * d * (1.0 + flat), p.1 - n.1 * d * (1.0 + flat))
    };
    let mut edge: Vec<P> = Vec::new();
    let mut back: Vec<P> = Vec::new();
    for i in 0..=24 {
        let y = i as f32 / 24.0 * 480.0;
        if fold(y) < wide {
            back.push((fold(y), y));
        }
    }
    let Some((first, last)) = back.first().copied().zip(back.last().copied()) else { return };
    // Round its other edges, from where the fold leaves it to where it comes back.
    if first.1 < 1.0 {
        edge.extend((0..=8).map(|i| lerp(first.0, wide, i as f32 / 8.0)).map(|x| over((x, 0.0))));
    }
    edge.extend((0..=16).map(|i| lerp(first.1, 480.0, i as f32 / 16.0)).map(|y| over((wide, y))));
    edge.extend((0..=8).map(|i| lerp(wide, last.0, i as f32 / 8.0)).map(|x| over((x, 480.0))));
    let deep = edge.iter().map(|p| -away(*p)).fold(1.0f32, f32::max);
    let flap = Path::of(back.iter().copied().chain(edge.iter().rev().copied()).collect());
    // Its shadow, on what's under it and on what it's still over.
    let far = 26.0 + deep * 0.35;
    let shadow = Path::of(back.iter().map(|p| (p.0 - 1.0, p.1)).chain(back.iter().rev().map(|p| (p.0 + far, p.1 + 8.0))).collect());
    s.each(&shadow, &Map::ID, How::Over, |x, y| ([24, 20, 40], 0.34 * (1.0 - ((x - fold(y)) / far).clamp(0.0, 1.0)).powi(2)));
    // And past its own edge: only a strip along that's to be seen, softer all the way out, and round its corner.
    let mut along = edge.clone();
    for _ in 0..3 {
        let was = along.clone();
        for (p, three) in along[1..].iter_mut().zip(was.windows(3)) {
            *p = ((three[0].0 + three[1].0 + three[2].0) / 3.0, (three[0].1 + three[1].1 + three[2].1) / 3.0);
        }
    }
    for _ in 0..2 {
        along = along.windows(2).flat_map(|p| [0.25, 0.75].map(|k| (lerp(p[0].0, p[1].0, k), lerp(p[0].1, p[1].1, k)))).collect();
    }
    for i in 0..7 {
        let far = (i + 1) as f32 * (3.0 + deep * 0.034);
        s.fill(&Path::ribbon(&along, |k| far * smooth(k * 7.0) * smooth((1.0 - k) * 7.0)), &Map::shift(-2.0 - deep * 0.02, 3.0 + deep * 0.02), faint([24, 20, 40], 0.075));
    }
    // The back of it: paper, bent, with what's printed on its front showing through.
    let shine = |d: f32| {
        let k = (d / deep).clamp(0.0, 1.0);
        0.86 + 0.17 * smooth(k * 6.0) - 0.08 * smooth((k - 0.16) * 1.6)
    };
    s.each(&flap, &Map::ID, How::Over, |x, y| {
        let d = -away((x, y));
        let at = d / flat + d;
        let (fx, fy) = ((x + n.0 * at) * u, (y + n.1 * at) * u);
        let ghost = from.get((fy.clamp(0.0, h as f32 - 1.0) as usize) * w + fx.clamp(0.0, w as f32 - 1.0) as usize).map_or(255, |p| (u32::from(p[2]) * 77 + u32::from(p[1]) * 150 + u32::from(p[0]) * 29) >> 8);
        let lit = shine(d) * (0.90 + 0.10 * ghost as f32 / 255.0);
        (PAPER.map(|v| (f32::from(v) * lit).min(255.0) as u8), 1.0)
    });
}

// --- Goes Through -------------------------------------------------------------------------------------------------------------------------------

/// He colors the television in, round the name, and then again; and goes on, in the drop, until the pen's through. Everything stops. Then it rips.
const THROUGH: Span = Span { before: 1.1, after: 2.35, covers: (-0.18, 0.78) };
/// When the first coat's done, and the second; when the pen goes through, how long nothing moves, and when it begins to rip.
const COAT: f32 = 0.62;
const COATS: f32 = 0.92;
const POKED: f32 = 1.88;
const STILL: f32 = 4.0 / 30.0;

/// How tall the name is on that page, and where.
fn through_at(small: bool, wide: f32) -> (f32, Map) {
    let (cap, top) = if small { (205.0, 96.0) } else { (188.0, 118.0) };
    (cap, Map::shift((wide - NAME * cap) / 2.0, top))
}

fn through_it(d: &mut Desk, s: &mut Stage, at: f32, air: &Air) {
    let small = s.small();
    let wide = s.wide();
    let (cap, place) = through_at(small, wide);
    let drop = place.at((0.46 * cap, 0.70 * cap));
    if !d.papers.iter().any(|p| p.0 == 0) {
        d.under.clear();
        d.under.extend_from_slice(s.pixels());
        d.page(s, 0, |_, s| ruled(s));
        s.pixels_mut().copy_from_slice(&d.under);
    }
    d.filled(s, air, usize::MAX);
    let Some(filled) = d.filled.take() else { return };
    // Twelve times a second, and no oftener.
    let step = (at * 12.0).floor();
    if at < COAT {
        let n = step.max(0.0) as u32 % 4;
        let (line, tip) = filled.reached(0, span((step + 1.0) / 12.0, 0.0, COAT));
        // His name's what he goes round: it's paper as soon as he's been past it.
        let paper = d.papers.iter().find(|p| p.0 == 0).map_or(&[][..], |p| &p.1);
        filled.name_shows(s, paper, line);
        filled.first_coat(s, line, n);
        if !small {
            biro(s, tip, 0.0, 0.0, n);
        }
        d.filled = Some(filled);
        return;
    }
    // From here it's a page: solid, and never still.
    let n = drawing(at.min(POKED));
    let rubbed = span((at * 15.0).floor() / 15.0, COATS, POKED - COATS);
    // Round and round in the drop.
    let turns = 15.0 * rubbed;
    let whirl = |k: f32| {
        let a = k * TAU;
        let r = 0.052 * cap * (0.72 + 0.4 * wander(3, k * 1.7)) * (1.0 - 0.35 * (k / 15.0));
        (drop.0 + a.cos() * r * 0.86, drop.1 + a.sin() * r)
    };
    // What he goes round, and what he does in the drop: on the page that's on `s`.
    let scribbled = |d: &mut Desk, s: &mut Stage, filled: &Filled, k: f32, turns: f32, n: u32| {
        d.blue(keyed(640 + n, &[k, turns, air.seed as f32]), |c| {
            c.fill(&drawn(&filled.edges, n, k * length(&filled.edges), 1.2), &Map::ID, faint(OVERWORKED, 0.95));
            if turns > 0.05 {
                let run: Vec<P> = (0..=(turns * 14.0) as usize).map(|i| whirl(i as f32 / 14.0)).collect();
                c.fill(&drawn(&[Stroke::new(run, if small { 14.0 } else { 3.6 }, 33)], n, f32::MAX, 0.9), &Map::ID, faint(OVERWORKED, 0.92));
            }
        })
        .soak(s, 0.5);
    };
    let done = keyed(603, &[air.seed as f32]);
    if at >= COATS && !d.has_up(done) {
        // It's picked up while there's nothing else to do, as it'll be when he's through with it.
        d.under.clear();
        d.under.extend_from_slice(s.pixels());
        filled.page(s, f32::MAX, 0);
        scribbled(d, s, &filled, 1.0, 15.0, 0);
        if !small {
            filled.shines(s, 1.0);
        }
        d.picked_up(done, s);
        s.pixels_mut().copy_from_slice(&d.under);
    }
    if at < POKED {
        let k = span((step + 1.0) / 12.0, COAT, COATS - COAT);
        let (line, tip) = filled.reached(1, k);
        filled.page(s, if k >= 1.0 { f32::MAX } else { line }, n);
        scribbled(d, s, &filled, k, turns, n);
        if !small {
            filled.shines(s, span(at, COATS - 0.1, POKED + 0.1 - COATS));
            biro(s, if at < COATS { tip } else { whirl(turns) }, 0.0, 0.0, n);
        }
        d.filled = Some(filled);
        return;
    }
    d.filled = Some(filled);
    // And through.
    let page = d.picked_up(done, s);
    d.under.clear();
    d.under.extend_from_slice(s.pixels());
    let t = at - POKED - STILL;
    if t < RUNS {
        s.pixels_mut().copy_from_slice(&page);
        if t >= 0.0 {
            cracks(s, &d.under, whirl(15.0), t, air);
        }
        poked(s, &d.under, whirl(15.0), if small { 26.0 } else { 6.5 + 3.0 * span(t, 0.0, RUNS) });
        if !small {
            biro(s, whirl(15.0), 0.35, 0.0, 0);
        }
    } else {
        ripped(d, s, &page, whirl(15.0), t, air, small);
    }
}

/// A page he fills with ink: line after line, side to side, round the name; then all of it again; and it shines brown where it's thickest. It's made
/// a little at a time, before it's wanted.
struct Filled {
    seed: u32,
    /// The letters, which he goes round, and the lines he goes round them with when he's filled the rest.
    round: Path,
    edges: Vec<Stroke>,
    /// The first coat's lines and the second's, in order; and how far across the page each of them is, with how far apart they are.
    coats: [Vec<Stroke>; 2],
    pitch: [f32; 2],
    /// Whether he begins at the top right.
    from_top: bool,
    /// How many of all of them are on `clear` already; and that.
    done: usize,
    clear: Clear,
    /// The first coat's ink by itself, each place's color and how much it leaves of what's under it; the page with that on it; and with both.
    one: Vec<u8>,
    pages: [Vec<u8>; 2],
    /// How much each place shines.
    shine: Vec<u8>,
}

/// How far across the way he hatches a place is.
fn across((x, y): P) -> f32 {
    y * LEAN.cos() - x * LEAN.sin()
}

impl Filled {
    fn new(s: &Stage, round: Path, air: &Air) -> Filled {
        let (small, wide) = (s.small(), s.wide());
        let from_top = air.chance(740) < 0.5;
        let coats = [0, 1].map(|which| coat(&round, wide, from_top, which, air.seed % 977, small));
        let edges = outline(&round, if small { 14.0 } else { 5.6 }, if small { 0.0 } else { 4.0 }, 0.8, 77);
        Filled { seed: air.seed, round, edges, coats, pitch: [0, 1].map(|which| filling(small, which).0), from_top, done: 0, clear: Clear::new(s.w, s.h), one: Vec::new(), pages: [Vec::new(), Vec::new()], shine: Vec::new() }
    }

    fn made(&self, air: &Air) -> bool {
        self.seed == air.seed && !self.shine.is_empty()
    }

    /// `more` more of its lines, on `paper`; and once they're all there, how it shines.
    fn further(&mut self, paper: Option<&[u8]>, more: usize) {
        let Some(paper) = paper.filter(|p| p.len() == self.clear.stage.pixels().len()) else { return };
        if !self.shine.is_empty() {
            return;
        }
        let first = self.coats[0].len();
        let all = first + self.coats[1].len();
        let mut left = more;
        while left > 0 && self.done < all {
            let which = usize::from(self.done >= first);
            let from = self.done - which * first;
            let to = (from.saturating_add(left)).min(self.coats[which].len());
            let some = &self.coats[which][from..to];
            if which == 0 {
                self.clear.fill(&drawn(some, 0, f32::MAX, 1.6), &Map::ID, faint(BLUE, 0.95));
            } else {
                // He leans on some of them more than on others.
                for (hard, much) in [0.52, 0.70, 0.88].into_iter().enumerate() {
                    let these: Vec<Stroke> = some.iter().filter(|l| (chance(l.who, 14) * 3.0) as usize == hard).cloned().collect();
                    self.clear.fill(&drawn(&these, 1, f32::MAX, 1.8), &Map::ID, faint(TWICE, much));
                }
            }
            left -= to - from;
            self.done += to - from;
            if self.done == first {
                self.one = self.by_itself();
                self.pages[0] = self.on(paper);
                if more != usize::MAX {
                    return;
                }
            }
        }
        if self.done >= all {
            if self.pages[1].is_empty() {
                self.pages[1] = self.on(paper);
                if more != usize::MAX {
                    return;
                }
            }
            self.shine = self.shining();
        }
    }

    /// What's on `clear`, on `paper`.
    fn on(&self, paper: &[u8]) -> Vec<u8> {
        let mut out = paper.to_vec();
        self.clear.soaked(&mut out, self.clear.stage.w, self.clear.stage.k, 0.5);
        out
    }

    /// The ink on `clear`, for something shiny, which it doesn't soak into: it hides what's under it.
    fn by_itself(&self) -> Vec<u8> {
        let (w, tile) = (self.clear.stage.w, takes());
        let mut out = self.clear.stage.pixels().to_vec();
        for (y, row) in out.chunks_exact_mut(w * 4).enumerate() {
            for (x, p) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                // How much there is, by how much red's gone; and what it's come to on white, with the white it was on taken away.
                let much = (((255 - u32::from(p[2])) * 297) >> 8).min(255);
                let keep = 255 - ((much * (140 + (u32::from(tile[y & 255][x & 255][0]) >> 1)).min(255)) >> 8);
                let own = |v: u8| u32::from(v).saturating_sub(255 - much).min(255 - keep) as u8;
                *p = [own(p[0]), own(p[1]), own(p[2]), keep as u8];
            }
        }
        out
    }

    /// Where it's thickest it shines: along some of his lines, and in some places more than others.
    fn shining(&mut self) -> Vec<u8> {
        let (w, h, k) = (self.clear.stage.w, self.clear.stage.h, self.clear.stage.k);
        self.clear.wipe();
        if self.clear.stage.small() {
            return vec![0; w * h];
        }
        let sheen: Vec<Stroke> = self.coats[1].iter().enumerate().filter(|(_, l)| l.long > 30.0).filter_map(|(i, l)| {
            let (a, b) = (l.points.first()?, l.points.last()?);
            let i = i as u32;
            let from = chance(i, 10) * 0.4;
            let to = (from + 0.35 + 0.6 * chance(i, 11)).min(1.0);
            Some(Stroke::new(vec![(lerp(a.0, b.0, from), lerp(a.1, b.1, from)), (lerp(a.0, b.0, to), lerp(a.1, b.1, to))], 2.4 + 3.4 * chance(i, 12), 7000 + i))
        }).collect();
        self.clear.fill(&drawn(&sheen, 0, f32::MAX, 1.4), &Map::ID, [0, 0, 0]);
        // How thick it is hereabouts, eight pixels at a time.
        let across = w.div_ceil(8);
        let thick: Vec<u32> = (0..across * h.div_ceil(8)).map(|i| ((i % across) as f32 * 8.0 / k, (i / across) as f32 * 8.0 / k)).map(|(x, y)| (256.0 * (0.30 + 0.70 * smooth((cloud(x * 0.8 + 40.0, y * 1.1 + 90.0, 620.0) - 0.30) * 2.4))) as u32).collect();
        let tile = takes();
        let mut out = Vec::with_capacity(w * h);
        for (y, row) in self.clear.stage.pixels().chunks_exact(w * 4).enumerate() {
            let (tile, thick) = (&tile[y & 255], &thick[y / 8 * across..]);
            out.extend(row.as_chunks::<4>().0.iter().enumerate().map(|(x, p)| {
                let much = ((255 - u32::from(p[2])) * thick[x / 8]) >> 8;
                ((much * u32::from(tile[x & 255][0]).saturating_sub(90) * 3) >> 9).min(255) as u8
            }));
        }
        self.clear.wipe();
        out
    }

    /// Which way `v` across the page is from where he begins: more the further he's got.
    fn way(&self, v: f32) -> f32 {
        if self.from_top { v } else { -v }
    }

    /// How far he's got with a coat, `k` of all its length: how far across the page, and where his pen is.
    fn reached(&self, which: usize, k: f32) -> (f32, P) {
        let lines = &self.coats[which.min(1)];
        let mut left = length(lines) * k;
        let (mut at, mut tip) = (-4000.0, (320.0, 240.0));
        for l in lines {
            if left <= 0.0 {
                break;
            }
            if let (Some(a), Some(b)) = (l.points.first(), l.points.last()) {
                let k = (left / l.long.max(1.0)).min(1.0);
                tip = (lerp(a.0, b.0, k), lerp(a.1, b.1, k));
                at = self.way(across(*a)) - self.pitch[which.min(1)] * 0.5;
            }
            left -= l.long;
        }
        (if k >= 1.0 { 4000.0 } else { at }, tip)
    }

    /// From which pixel to which of a row he's been over, once he's got as far across as `line`.
    fn been(&self, line: f32, y: usize) -> (usize, usize) {
        let (w, k) = (self.clear.stage.w, self.clear.stage.k);
        // Where on the row that is: up and to the right of it's less far across.
        let x = (((y as f32 + 0.5) / k * LEAN.cos() - self.way(line)) / LEAN.sin() * k).clamp(0.0, w as f32) as usize;
        if self.from_top { (x, w) } else { (0, x) }
    }

    /// The letters, in `paper`, as far as he's been past them.
    fn name_shows(&self, s: &mut Stage, paper: &[u8], line: f32) {
        let (w, k) = (s.w, s.k);
        if paper.len() != s.pixels().len() {
            return;
        }
        let paper = paper.as_chunks::<4>().0;
        s.each(&self.round, &Map::ID, How::Over, |x, y| {
            let (px, py) = ((x * k) as usize, (y * k) as usize);
            let (from, to) = self.been(line, py);
            let p = paper.get(py * w + px).copied().unwrap_or([255; 4]);
            ([p[2], p[1], p[0]], f32::from((from..to).contains(&px)))
        });
    }

    /// The first coat, over whatever's on `s`: what he's got to `line` with.
    fn first_coat(&self, s: &mut Stage, line: f32, n: u32) {
        let w = s.w;
        if self.one.len() != s.pixels().len() {
            return;
        }
        for (y, row) in s.pixels_mut().chunks_exact_mut(w * 4).enumerate() {
            let (from, to) = self.been(line, y);
            let by = shake(y, w, n);
            // As much of the ink's row as there is once it's shaken.
            let (from, to) = (from.max((-by).max(0) as usize), to.min((w as isize - by.max(0)).max(0) as usize));
            if from >= to {
                continue;
            }
            let ink = &self.one[y * w * 4..][((from as isize + by) * 4) as usize..][..(to - from) * 4];
            for (p, i) in row[from * 4..to * 4].as_chunks_mut::<4>().0.iter_mut().zip(ink.as_chunks::<4>().0) {
                let keep = u16::from(i[3]);
                *p = [((u16::from(p[0]) * keep) >> 8) as u8 + i[0], ((u16::from(p[1]) * keep) >> 8) as u8 + i[1], ((u16::from(p[2]) * keep) >> 8) as u8 + i[2], 255];
            }
        }
    }

    /// The page, with the second coat as far as `line`, as it's drawn the `n`th time.
    fn page(&self, s: &mut Stage, line: f32, n: u32) {
        let (w, len) = (s.w, s.pixels().len());
        if self.pages.iter().any(|p| p.len() != len) {
            return;
        }
        for (y, row) in s.pixels_mut().chunks_exact_mut(w * 4).enumerate() {
            shaken_row(&self.pages[0], row, w, y, n);
            let (from, to) = if line >= 4000.0 { (0, w) } else { self.been(line, y) };
            if from < to {
                let both = &self.pages[1][y * w * 4..][..w * 4];
                let by = shake(y, w, n);
                // The same row of the other, over what he's been past.
                for (x, p) in row.as_chunks_mut::<4>().0.iter_mut().enumerate().take(to).skip(from) {
                    let at = (x as isize + by).clamp(0, w as isize - 1) as usize * 4;
                    p.copy_from_slice(&both[at..at + 4]);
                }
            }
        }
    }

    /// The brown it shines, with the lamp `k` of the way across it.
    fn shines(&self, s: &mut Stage, k: f32) {
        let (w, u) = (s.w, s.k);
        if self.shine.len() * 4 != s.pixels().len() {
            return;
        }
        // How bright it is along a line across the light, eight pixels at a time.
        let lamp = lerp(-60.0, 760.0, smooth(k));
        let bright: Vec<(u16, [u16; 3])> = (0..(w + s.h) / 8 + 2).map(|i| i as f32 * 8.0 / u).map(|v| (-((v - lamp) / 150.0).powi(2)).exp()).map(|b| ((256.0 * (0.14 + 0.50 * b)) as u16, mix(SHEEN, [214, 142, 116], b).map(u16::from))).collect();
        for (y, (row, shine)) in s.pixels_mut().chunks_exact_mut(w * 4).zip(self.shine.chunks_exact(w)).enumerate() {
            for (i, (part, shine)) in row.chunks_mut(32).zip(shine.chunks(8)).enumerate() {
                let (much, [r, g, b]) = bright[(i + y / 16).min(bright.len() - 1)];
                for (p, m) in part.as_chunks_mut::<4>().0.iter_mut().zip(shine) {
                    let a = (u16::from(*m) * much) >> 8;
                    for (v, c) in p.iter_mut().zip([b, g, r, 255]) {
                        *v = ((u16::from(*v) * (256 - a) + c * a) >> 8) as u8;
                    }
                }
            }
        }
    }
}

/// How far to the side row `y` of a picture `w` wide is the `n`th time it's drawn, in pixels: what's too much to draw again shakes by its rows.
fn shake(y: usize, w: usize, n: u32) -> isize {
    if w < 200 {
        return 0;
    }
    (2.1 * wander(n * 7 + 90, y as f32 / 17.0)).round() as isize
}

/// Row `y` of `from`, shaken.
fn shaken_row(from: &[u8], row: &mut [u8], w: usize, y: usize, n: u32) {
    let from = &from[y * w * 4..][..w * 4];
    let by = shake(y, w, n);
    let far = by.unsigned_abs().min(w) * 4;
    if by >= 0 {
        row[..w * 4 - far].copy_from_slice(&from[far..]);
        row[w * 4 - far..].copy_from_slice(&from[w * 4 - far..]);
    } else {
        row[far..].copy_from_slice(&from[..w * 4 - far]);
        row[..far].copy_from_slice(&from[..far]);
    }
}

/// How far apart his lines are when he fills a page, and how wide.
fn filling(small: bool, which: usize) -> (f32, f32) {
    match (small, which) {
        (true, _) => (24.0, 25.0),
        (_, 0) => (9.6, 9.0),
        _ => (7.2, 8.8),
    }
}

/// The line he fills a page with, going round `round`: his first coat of it, or his second. Side to side, all the way across, and `\`.
fn coat(round: &Path, wide: f32, from_top: bool, which: usize, seed: u32, small: bool) -> Vec<Stroke> {
    let mut page = Path::rect(-14.0, -14.0, wide + 28.0, 508.0);
    page.runs.extend(round.runs.iter().cloned());
    let (pitch, pen) = filling(small, which);
    let mut lines = hatched(&page, LEAN, pitch, pen, if small { 0.0 } else { 5.0 }, 3000 + seed * 31 + which as u32 * 991);
    // He turns at a letter's edge, not past it: but once or twice he's gone over.
    let mut over = 0;
    for l in &mut lines {
        if let [a, b] = l.points[..] && !small && l.long > pen * 2.0 {
            let slips = which == 0 && over < 2 && l.long > 60.0 && inside(round, toward(a, b, 16.0)) && chance(l.who, 15) < 0.10;
            over += u32::from(slips);
            *l = Stroke::new(vec![toward(b, a, -pen * 0.35), toward(a, b, if slips { 16.0 + 22.0 * chance(l.who, 16) } else { -pen * 0.35 })], l.wide, l.who);
        }
    }
    if !from_top {
        lines.reverse();
    }
    lines
}

const OVERWORKED: Rgb = [16, 24, 90];
const SHEEN: Rgb = [156, 90, 72];

/// The hole a pen makes in the page that's on `s`, `r` across to each side: `under` shows in it, and its edge is the paper's own white, pushed in.
fn poked(s: &mut Stage, under: &[u8], at: P, r: f32) {
    let ragged = |r: f32, who: u32| Path::of((0..26).map(|i| i as f32 / 26.0 * TAU).map(|a| (a, r * (1.0 + 0.24 * wander(who, a * 3.4)))).map(|(a, r)| (at.0 + a.cos() * r, at.1 + a.sin() * r)).collect());
    let (hole, face) = (ragged(r, 5), ragged(r * 1.55, 6));
    s.fill(&face, &Map::ID, [255, 255, 252]);
    let (w, h, k) = (s.w, s.h, s.k);
    let from = under.as_chunks::<4>().0;
    s.each(&hole, &Map::ID, How::Over, |x, y| {
        let p = from.get((y * k).clamp(0.0, h as f32 - 1.0) as usize * w + (x * k).clamp(0.0, w as f32 - 1.0) as usize).copied().unwrap_or([0; 4]);
        // The page's own thickness keeps the light off the side of it that's nearer the lamp.
        let lit = lerp(0.45, 1.0, smooth(((x - at.0) + (y - at.1)) / r * 0.5 + 0.7));
        ([p[2], p[1], p[0]].map(|v| (f32::from(v) * lit) as u8), 1.0)
    });
}

/// How long it takes to rip all the way across.
const RUNS: f32 = 0.10;

/// The two lines it rips along, which are his own strokes: through the hole, and further across, up or down. `(their ends, and torn between them)`,
/// the one that's further up first; and which of them goes through the hole.
struct Rips {
    straight: [[P; 5]; 2],
    torn: [Vec<P>; 2],
    through: usize,
    /// How far across the second is from the first.
    side: f32,
}

/// `u` along the way he hatches from `from`, and `v` across it.
fn leant(from: P, u: f32, v: f32) -> P {
    (from.0 + LEAN.cos() * u - LEAN.sin() * v, from.1 + LEAN.sin() * u + LEAN.cos() * v)
}

fn rips(hole: P, air: &Air) -> Rips {
    let side = lerp(105.0, 150.0, air.chance(745)) * if air.chance(746) < 0.5 { 1.0 } else { -1.0 };
    let line = |v: f32| [(-900.0, 0.0), (-300.0, 6.0), (0.0, 0.0), (260.0, -7.0), (900.0, 0.0)].map(|(u, w)| leant(hole, u, v + w));
    let straight = [line(side.min(0.0)), line(side.max(0.0))];
    let torn = [torn(&straight[0], 5.0, 51 + air.seed % 89), torn(&straight[1], 5.0, 52 + air.seed % 97)];
    Rips { straight, torn, through: usize::from(side < 0.0), side }
}

/// It rips, `t` seconds in: from the hole both ways along his strokes, and then the other one, down from the edge.
fn cracks(s: &mut Stage, under: &[u8], hole: P, t: f32, air: &Air) {
    let rips = rips(hole, air);
    for (i, line) in rips.torn.iter().enumerate() {
        let through = i == rips.through;
        let k = if through { span(t, 0.0, RUNS * 0.8) } else { span(t, RUNS * 0.3, RUNS * 0.7) };
        if k <= 0.0 {
            continue;
        }
        // Where it's got to, along it from the hole or from as far up as there is; and how wide it's open there.
        let from = if through { 0.0 } else { -520.0 };
        let reach = 30.0 + 1000.0 * k * k;
        let half = |p: &P| {
            let u = (p.0 - hole.0) * LEAN.cos() + (p.1 - hole.1) * LEAN.sin();
            (1.0 - (u - from).abs() / reach).max(0.0).sqrt() * (2.0 + 3.0 * k)
        };
        let lens = |more: f32| {
            let some: Vec<(P, f32)> = line.iter().map(|p| (*p, half(p))).filter(|p| p.1 > 0.0).map(|(p, h)| (p, h + more * h.min(1.0))).collect();
            let one = some.iter().map(|((x, y), h)| (x - LEAN.sin() * h, y + LEAN.cos() * h));
            Path::of(one.chain(some.iter().rev().map(|((x, y), h)| (x + LEAN.sin() * h, y - LEAN.cos() * h))).collect())
        };
        s.fill(&lens(2.4), &Map::ID, [255, 255, 252]);
        let (w, u) = (s.w, s.k);
        let from = under.as_chunks::<4>().0;
        s.each(&lens(0.0), &Map::ID, How::Over, |x, y| (from.get((y * u) as usize * w + (x * u) as usize).map_or([0; 3], |p| [p[2], p[1], p[0]].map(|v| (u16::from(v) * 5 / 8) as u8)), 1.0));
    }
}

/// `t` seconds after it began, once it's ripped across: it comes away in three, and one scrap of it hangs on, folded down, for her to write on.
fn ripped(d: &mut Desk, s: &mut Stage, page: &[u8], hole: P, t: f32, air: &Air, small: bool) {
    let wide = s.wide();
    let Rips { straight: [first, last], torn: [near, far], side, .. } = &rips(hole, air);
    let at = |u: f32, v: f32| leant(hole, u, v);
    let k = lerp(0.25, 1.0, smooth(span(t, RUNS, 0.16)));
    // Up and to the right of both; between them; and down and to the left.
    let upper = |e: &[P]| e.iter().copied().chain([at(900.0, -900.0), at(-900.0, -900.0)]).collect::<Vec<P>>();
    let lower = |e: &[P]| e.iter().copied().chain([at(900.0, 900.0), at(-900.0, 900.0)]).collect::<Vec<P>>();
    let middle: Vec<P> = near.iter().copied().chain(far.iter().rev().copied()).collect();
    let open = k * 13.0;
    let fall = |from: f32, long: f32| off(span(t, from + 0.04, long));
    let (a, b, c) = (fall(0.13, 0.34), fall(0.20, 0.36), fall(0.10, 0.30));
    let corner = (wide + 60.0, -40.0);
    let pieces = [
        (lower(far), &[*last][..], Map::turn(-0.05 * k - 0.5 * a).about((-60.0, 520.0)).then(Map::shift(-open * 0.7 - 260.0 * a, open * 0.5 + 620.0 * a))),
        (upper(near), &[*first][..], Map::turn(0.03 * k + 0.45 * c).about(corner).then(Map::shift(open * 0.8 + 640.0 * c, -open * 0.6 + 330.0 * c))),
        (middle, &[*first, *last][..], Map::turn(-0.012 * k - 0.35 * b).about(at(-320.0, side * 0.5)).then(Map::shift(60.0 * b, 760.0 * b))),
    ];
    for (run, edges, m) in pieces {
        let path = within(&Path::of(run), wide);
        let [left, top, _, _] = path.moved(&m).bounds();
        if !(top < 490.0 && left < wide + 10.0) {
            continue;
        }
        let [l, t, r, b] = path.bounds();
        for e in edges {
            straight_shade(s, m.at(e[0]), m.at(e[4]), m.at(((l + r) / 2.0, (t + b) / 2.0)), 12.0 + 40.0 * k);
        }
        let face = inset(&path, 3.4);
        s.fill(&rim(&path, &face), &m, [255, 255, 252]);
        piece(s, page, &face, &m);
    }
    // The pen goes too. He's only the one.
    let fell = t - RUNS;
    if !small && fell < 0.6 {
        biro(s, (hole.0 + 46.0 * fell, hole.1 + 60.0 * fell + 1900.0 * fell * fell), 0.35 * (1.0 - span(fell, 0.0, 0.08)), -0.9 * fell, 0);
    }
    let gone = if stays(air) { 0.0 } else { off(span(t, 1.18, 0.22)) };
    scrap(d, s, t, gone, small);
}

/// `path` made smaller all round by about `by`, unevenly: what's left of a sheet's face past its torn edge.
fn inset(path: &Path, by: f32) -> Path {
    let mut out = Path::default();
    for run in &path.runs {
        let (len, turn) = (run.len(), area(run).signum());
        out.runs.push((0..len).map(|i| {
            let (a, b) = (run[(i + len - 1) % len], run[(i + 1) % len]);
            let l = (b.0 - a.0).hypot(b.1 - a.1).max(1e-3);
            let by = by * (0.7 + 0.7 * wander(61, i as f32 / 2.1));
            (run[i].0 - (b.1 - a.1) / l * by * turn, run[i].1 + (b.0 - a.0) / l * by * turn)
        }).collect());
    }
    out
}

/// Once in a while it doesn't drop: it's there till the video after.
fn stays(air: &Air) -> bool {
    air.chance(747) < 1.0 / 12.0
}

/// The scrap that's left, hanging by its corner with its back to us; what she has to say about it; and it drops, `gone` of the way.
fn scrap(d: &mut Desk, s: &mut Stage, t: f32, gone: f32, small: bool) {
    let wide = s.wide();
    // It's folded over as what it was part of goes.
    let open = out(span(t, 0.17, 0.16));
    if gone >= 1.0 || open <= 0.0 {
        return;
    }
    let (x, w, h) = if small { (wide - 420.0, 340.0, 170.0) } else { (wide - 306.0, 236.0, 126.0) };
    // It swings, once, and hangs.
    let swing = 0.05 - 0.16 * (1.0 - span(t, 0.17, 0.4)).powi(2);
    let m = Map::scale(1.0, open).then(Map::turn(swing + 0.5 * gone).about((w * 0.5, 0.0))).then(Map::shift(x, -8.0 + 640.0 * gone));
    let mut run = vec![(0.0, -30.0), (w, -30.0)];
    run.extend(torn(&[(w, -30.0), (w - 6.0, h * 0.72), (w - 26.0, h), (w * 0.55, h - 9.0), (22.0, h + 7.0), (5.0, h * 0.6), (0.0, -30.0)], 3.4, 91));
    let path = Path::of(run);
    shade(s, &path, &m, 16.0 + 40.0 * gone, 0.6);
    let bottom = [m.at((w * 0.5, 0.0)), m.at((w * 0.5, h))];
    s.fill(&path, &m, Paint::Along(bottom[0], bottom[1], &[(0.0, [214, 208, 194]), (0.22, [246, 242, 228]), (0.6, PAPER), (1.0, [238, 233, 218])]));
    // Ink that's gone right through, here and there: his strokes, from behind.
    if !small {
        let mut spots = Path::default();
        for i in 0..46u32 {
            let (u, v) = (chance(i, 71) * (w - 24.0) + 10.0, chance(i, 72).powf(1.6) * (h - 18.0) + 4.0);
            let l = 5.0 + 20.0 * chance(i, 73);
            if u + l * 0.64 < w - 12.0 && v + l * 0.77 < h - 8.0 {
                laid(&mut spots, &[(w - u, v), (w - u - l * 0.64, v + l * 0.77)], &[1.6, 1.0]);
            }
        }
        s.fill(&spots, &m, faint(BLUE, 0.20));
        let said = word(&HERS, t::SEE_ME_SEE.t(), 0.0);
        let cap = 30.0f32.min(178.0 / said.wide.max(0.1));
        let k = smooth(span(t, 0.42, 0.26));
        if k > 0.0 {
            let place = put((w - said.wide * cap) / 2.0, h - 64.0, 1.0, -0.02).then(m);
            let mut ink = Path::default();
            Hand { cap, far: 0.0, loose: 0.4, who: 31 }.write(&mut ink, &said, (0.0, 0.0), 0, k * said.letters.len() as f32);
            let line = span(t, 0.70, 0.08);
            if line > 0.0 {
                let [_, _, right, _] = ink.bounds();
                laid(&mut ink, &[(-4.0, cap * 1.42), (lerp(-4.0, right + 6.0, line), cap * 1.34)], &[3.4, 2.4]);
            }
            d.red(keyed(700, &[k, line, m.0[2], m.0[5], swing]), |c| c.fill(&ink, &place, faint(RED, 0.95))).soak(s, 0.0);
        }
    }
}

/// His pen, its ball at `tip`: a clear one, six-sided, with what's left of the ink in it. `down` is how far through the page it's gone, in tenths of
/// it, and `spin` how far it's turned from how he holds it.
fn biro(s: &mut Stage, tip: P, down: f32, spin: f32, n: u32) {
    // It leans back over his left shoulder, and wags as he goes.
    let turn = -2.18 + 0.05 * wander(n * 7 + 1, 0.5);
    let m = Map::turn(turn + spin).then(Map::shift(tip.0, tip.1));
    let from = 26.0 * down;
    let at = |x: f32| (x - from).max(0.0);
    let shadow = Path::of(vec![(at(0.0), 0.0), (at(24.0), -4.0), (at(46.0), -11.0), (at(270.0), -11.0), (at(270.0), 11.0), (at(46.0), 11.0), (at(24.0), 4.0)]);
    for i in 0..9 {
        // Off the paper by more the further back it is, and softer.
        let i = i as f32;
        let far = Map([1.0, 0.0, 0.0, 0.10 + i * 0.013, 1.0, 0.0]).then(m).then(Map::shift(3.0 + i * 0.75, 5.0 + i * 0.75));
        s.fill(&shadow, &far, faint([14, 12, 40], 0.056));
    }
    let across = |a: f32| {
        let (p, q) = (m.at((60.0, -a)), m.at((60.0, a)));
        (p, q)
    };
    let mut part = |path: Path, a: f32, stops: &[(f32, Rgb)], much: f32| {
        let (p, q) = across(a);
        s.fill(&path, &m, Paint::Along(p, q, stops).much(much));
    };
    // The point, in brass; the collar it's in; the barrel; the tube of ink in that; and its other end.
    part(Path::of(vec![(at(0.0), -0.9), (at(9.0), -2.6), (at(20.0), -3.6), (at(20.0), 3.6), (at(9.0), 2.6), (at(0.0), 0.9)]), 3.6, &[(0.0, [120, 84, 30]), (0.3, [255, 236, 170]), (0.55, [206, 160, 70]), (1.0, [92, 60, 22])], 1.0);
    part(Path::of(vec![(at(20.0), -4.0), (at(48.0), -8.6), (at(48.0), 8.6), (at(20.0), 4.0)]), 8.6, &[(0.0, [150, 158, 176]), (0.28, [250, 252, 255]), (0.5, [196, 204, 220]), (0.78, [232, 236, 246]), (1.0, [112, 120, 142])], 0.92);
    part(Path::rect(at(46.0), -10.0, 230.0, 20.0), 10.0, &[(0.0, [138, 148, 170]), (0.14, [236, 242, 250]), (0.30, [206, 216, 230]), (0.32, [250, 252, 255]), (0.66, [214, 222, 236]), (0.68, [168, 178, 198]), (0.9, [208, 216, 230]), (1.0, [120, 130, 152])], 0.62);
    part(Path::rect(at(30.0), -3.0, 160.0, 6.0), 3.0, &[(0.0, [20, 30, 96]), (0.4, [58, 84, 200]), (1.0, [14, 20, 70])], 0.95);
    part(Path::rect(at(190.0), -3.0, 86.0, 6.0), 3.0, &[(0.0, [188, 196, 212]), (0.4, [240, 244, 250]), (1.0, [170, 178, 196])], 0.7);
    part(Path::rect(at(47.0), -7.4, 226.0, 2.2), 1.2, &[(0.0, [255, 255, 255]), (1.0, [255, 255, 255])], 0.85);
    part(Path::rect(at(250.0), -10.6, 30.0, 21.2), 10.6, &[(0.0, [16, 24, 84]), (0.24, [86, 112, 220]), (0.5, [35, 56, 160]), (1.0, [12, 18, 66])], 1.0);
}

// --- Keep to the Margin -------------------------------------------------------------------------------------------------------------------------

/// A margin's put its line down the left of the video, and there are rats with their backs to it. They push. It's all margin.
const KEEP: Span = Span { before: 1.1, after: 1.5, covers: (-0.30, 1.04) };
/// When the line begins to be pushed, how many shoves it takes and how long each is; and when it comes back, and how long that takes.
const SHOVES_FROM: f32 = 0.09;
const SHOVES: f32 = 10.0;
const SHOVE: f32 = 2.0 / 30.0;
const BACK: f32 = 2.14;
const BACK_FOR: f32 = 0.38;

/// How many of them there are, how tall they are, and where the first one's feet are and how far down the next one's.
fn ranks(small: bool) -> (usize, f32, f32, f32) {
    if small { (2, 212.0, 226.0, 232.0) } else { (6, 63.0, FIRST + PITCH, 3.0 * PITCH) }
}

/// The margin's line: it's only a line, so it gives. Where it is at a rat's back, each of them pushing when he's ready, and all the way down.
struct Rope {
    /// Where each of them has it, how hard he's pushing, and how many shoves he's given it.
    held: Vec<(f32, f32, f32)>,
    /// Where it'd be if they were all together.
    mean: f32,
    /// How far down the first is, and the next: his back, not his feet.
    from: f32,
    every: f32,
    /// How far the middle of it's behind its ends, on its way back.
    lags: f32,
    hard: f32,
}

impl Rope {
    fn new(at: f32, end: f32, small: bool, one: bool) -> Rope {
        let (many, tall, first, every) = ranks(small);
        let edge = edge(small);
        let enters = lerp(-40.0, edge, out(span(at, 0.0, SHOVES_FROM)));
        let pushed = |late: f32| {
            let shoved = ((at - SHOVES_FROM - late) / SHOVE).clamp(0.0, SHOVES);
            (enters + (end - edge) / SHOVES * (shoved.floor() + out(shoved.fract() * 1.5)), f32::from(shoved > 0.0 && shoved < SHOVES) * (1.0 - shoved.fract()).powi(2), shoved)
        };
        let (lags, hard) = (if at < BACK { 0.0 } else { 74.0 * hop(span(at, BACK, BACK_FOR * 0.95)) }, if small { 0.0 } else { 11.0 });
        let every_one = |held| Rope { held, mean: pushed(0.0).0, from: first - tall * 0.52, every, lags, hard };
        if at >= BACK {
            let line = lerp(end, -90.0, off(span(at, BACK, BACK_FOR)) * 0.55 + smooth(span(at, BACK, BACK_FOR)) * 0.45);
            return Rope { mean: line, ..every_one(vec![(line, 0.0, SHOVES); many]) };
        }
        every_one((0..many).map(|i| pushed(if one { 0.0 } else { 0.032 * chance(i as u32, 96) })).collect())
    }

    /// Where it is at `y`.
    fn at(&self, y: f32) -> f32 {
        let i = ((y - self.from) / self.every).clamp(0.0, (self.held.len().max(1) - 1) as f32);
        let get = |i: usize| self.held.get(i).copied().unwrap_or((self.mean, 0.0, 0.0));
        let (a, b) = (get(i as usize), get(i.ceil() as usize));
        // Pushed out furthest at their backs.
        let near = (-((i - i.round()) * self.every / 19.0).powi(2)).exp() * if i.fract() < 0.5 { a.1 } else { b.1 };
        lerp(a.0, b.0, smooth(i.fract())) + near * self.hard + self.lags * (y / 480.0 * PI).sin()
    }

    fn all_past(&self, x: f32) -> bool {
        self.held.iter().all(|h| h.0 >= x)
    }
}

fn keep(d: &mut Desk, s: &mut Stage, at: f32, air: &Air) {
    let small = s.small();
    let wide = s.wide();
    let end = wide + 46.0;
    let who = air.chance(752);
    let rope = Rope::new(at, end, small, who > SNAIL_FROM);
    if at >= BACK + BACK_FOR {
        return;
    }
    let n = drawing(at);
    let covered = rope.all_past(wide);
    if !covered {
        d.under.clear();
        d.under.extend_from_slice(s.pixels());
    }
    if at < BACK {
        kept_page(d, s, at, n, air);
    } else {
        // All there'll be of it's there: it only has to be moved.
        d.page(s, keyed(806 + n, &[air.seed as f32]), |d, s| kept_page(d, s, BACK, n, air));
    }
    if !covered {
        // The paper goes with its line, and all that's on it.
        d.over.clear();
        d.over.extend_from_slice(s.pixels());
        let off = ((end - rope.mean) * s.k).round().max(0.0) as usize;
        let (w, k) = (s.w, s.k);
        for (y, ((row, under), over)) in s.pixels_mut().as_chunks_mut::<4>().0.chunks_exact_mut(w).zip(d.under.as_chunks::<4>().0.chunks_exact(w)).zip(d.over.as_chunks::<4>().0.chunks_exact(w)).enumerate() {
            let to = ((rope.at((y as f32 + 0.5) / k) * k).round().max(0.0) as usize).min(w);
            row[to..].copy_from_slice(&under[to..]);
            let there = to.min(w.saturating_sub(off));
            row[..there].copy_from_slice(&over[off.min(w)..][..there]);
            // What's left of the page when it's been pushed on is more of the same: its rules.
            row[there..to].fill(over[w - 1]);
        }
        let run: Vec<P> = (0..=62).map(|i| i as f32 * 8.0 - 8.0).map(|y| (rope.at(y), y)).collect();
        // The paper's a little off what it's over.
        for i in 0..4 {
            let far = 4.0 + i as f32 * 5.0;
            s.fill(&Path::of(run.iter().copied().chain(run.iter().rev().map(|p| (p.0 + far, p.1))).collect()), &Map::ID, faint([24, 20, 40], 0.10));
        }
        s.fill(&Path::ribbon(&run, |_| if small { 13.0 } else { 2.8 }), &Map::ID, MARGIN);
    }
    pushers(d, s, at, &rope, n, air);
}

/// The page `at` seconds in: what he'd drawn on it already, then the name, and then what she has to say.
fn kept_page(d: &mut Desk, s: &mut Stage, at: f32, n: u32, air: &Air) {
    let (small, wide) = (s.small(), s.wide());
    d.page(s, keyed(800 + n, &[air.seed as f32]), |d, s| {
        d.page(s, 2, |_, s| lined(s, false));
        if !small {
            d.his.wipe();
            for (i, (x, y, big)) in SPOTS.into_iter().enumerate() {
                let m = put(x, y, big / 100.0, (chance(air.seed, 760 + i as u32) - 0.5) * 0.3);
                let strokes = picked(air, i).strokes(&m, 2.0, i as u32 * 1000);
                d.his.fill(&drawn(&strokes, n, f32::MAX, 0.8), &Map::ID, faint(BLUE, 0.92));
            }
            d.his.soak(s, 0.8);
            d.wrote[0] = 0;
        }
    });
    let (cap, x, y) = if small { (196.0, 86.0, 96.0) } else { (174.0, (wide - NAME * 174.0) / 2.0 - 4.0, 108.0) };
    let k = penned(at, 0.74, 0.64);
    if k > 0.0 {
        let name = d.name(cap, 23, small);
        let looks = air.chance(765);
        let out_of_it = penned(at, 1.46, 0.14);
        d.blue(keyed(810 + n, &[k, out_of_it, air.seed as f32]), |c| {
            name.draw(c, &Map::shift(x, y), n, k);
            if out_of_it > 0.0 && !small {
                looks_out(c, (x + 0.46 * cap, y + 0.68 * cap), cap * 0.13, (looks * 3.0) as u32, n, out_of_it);
            }
        })
        .soak(s, 1.0);
    }
    let (wrote, under) = (smooth(span(at, 1.42, 0.36)), smooth(span(at, 1.80, 0.12)));
    if wrote > 0.0 && !small {
        let said = word(&HERS, t::SEE_ME_KEEP.t(), 0.0);
        let cap = 27.0f32.min(410.0 / said.wide.max(0.1));
        d.red(keyed(820, &[wrote, under]), |c| {
            let mut ink = Path::default();
            Hand { cap, far: 0.0, loose: 0.4, who: 57 }.write(&mut ink, &said, (112.0, NOTE), 0, wrote * said.letters.len() as f32);
            if under > 0.0 {
                let right = 112.0 + said.wide * cap;
                laid(&mut ink, &[(108.0, NOTE + cap * 1.55), (lerp(108.0, right, under * 0.5), NOTE + cap * 1.47), (lerp(108.0, right + 8.0, under), NOTE + cap * 1.40)], &[2.4, 4.4, 3.2]);
            }
            c.fill(&ink, &Map::ID, faint(RED, 0.95));
        })
        .soak(s, 0.0);
    }
}

/// How far down the page what she has to say is, for the line under it to be in title safe.
const NOTE: f32 = 386.0;
/// Where his drawings are on the page, and how big: round the name, clear of the line, and in action safe.
const SPOTS: [(f32, f32, f32); 6] = [(38.0, 30.0, 76.0), (156.0, 30.0, 70.0), (498.0, 30.0, 76.0), (36.0, 180.0, 70.0), (534.0, 262.0, 70.0), (36.0, 344.0, 72.0)];

/// The `i`th of his drawings this time: no two the same.
fn picked(air: &Air, i: usize) -> &'static Doodle {
    let (from, step) = ((air.chance(750) * 14.0) as usize, [1, 3, 5, 9, 11, 13][((air.chance(751) * 6.0) as usize).min(5)]);
    DOODLES[(from + i * step) % DOODLES.len()]
}

/// What looks out of the drop, when it's all quiet: an eye, or two in the dark, or a nose.
fn looks_out(c: &mut Clear, at: P, r: f32, which: u32, n: u32, k: f32) {
    let m = put(at.0, at.1, r, 0.0);
    let lines = match which {
        0 => strokes("M-.80 .02C-.44 -.44 .44 -.44 .80 .02C.44 .44 -.44 .44 -.80 .02ZM.10 -.30C.40 -.28 .42 .26 .10 .28C-.20 .28 -.22 -.28 .10 -.30Z", &m, 2.0, 1),
        1 => hatched(&logo().drop.moved(&Map([1.0 / 0.13, 0.0, -0.46 / 0.13, 0.0, 1.0 / 0.13, -0.68 / 0.13])).moved(&m), LEAN, 3.0, 2.8, 0.0, 9),
        _ => strokes("M-.70 .60C-.60 -.10 -.24 -.30 0 -.30C.24 -.30 .60 -.10 .70 .60M-.10 .28L-1.1 .10M-.10 .36L-1.1 .44M.10 .28L1.1 .10M.10 .36L1.1 .44", &m, 2.0, 1),
    };
    c.fill(&drawn(&lines, n, length(&lines) * k, 0.6), &Map::ID, faint(TWICE, 0.94));
    let mut spots = Path::default();
    match which {
        0 => dot(&mut spots, m.at((0.14, 0.0)), r * 0.17),
        1 => {
            let mut eyes = Path::default();
            for x in [-0.34f32, 0.34] {
                dot(&mut eyes, m.at((x, 0.0)), r * 0.24);
                dot(&mut spots, m.at((x + 0.05, 0.03)), r * 0.11);
            }
            c.fill(&eyes, &Map::ID, WHITE);
        }
        _ => {
            dot(&mut spots, m.at((0.0, 0.20)), r * 0.17);
            dot(&mut spots, m.at((-0.28, -0.04)), r * 0.09);
            dot(&mut spots, m.at((0.28, -0.04)), r * 0.09);
        }
    }
    c.fill(&spots, &Map::ID, faint(TWICE, 0.96));
}

/// Who's pushing goes by chance: rats up to the first of these, hens up to the second, and past that one snail.
const HENS_FROM: f32 = 0.55;
const SNAIL_FROM: f32 = 0.80;

/// Whoever's pushing, with their backs to the line: rats, hens, or one snail. One of them trips, and has to run after it.
fn pushers(d: &mut Desk, s: &mut Stage, at: f32, rope: &Rope, n: u32, air: &Air) {
    let small = s.small();
    let back = at >= BACK;
    if !back && at > 1.32 {
        return;
    }
    let who = air.chance(752);
    let (many, tall, first, every) = ranks(small);
    let pen = if small { 5.5 } else { 2.0 };
    // Never the first; nor the last, if there's another.
    let one_of = |k: u32| 1 + (air.chance(k) * (many as f32 - 2.0)) as usize;
    let trips = one_of(753);
    let odd = (air.chance(754) < 1.0 / 12.0).then(|| one_of(755));
    let step = |shoved: f32| (shoved * 2.0).floor();
    // What they cover's wanted every time, so they're drawn every time: on her sheet, which she's no use for while they're about.
    d.wrote[1] = 0;
    let mut solid = Path::default();
    d.red(keyed(830 + n, &[at]), |c| {
        if who > SNAIL_FROM {
            // One, and it's enough.
            let big = if small { 420.0 } else { 380.0 };
            let (line, shoved) = (rope.mean, rope.held.first().map_or(0.0, |h| h.2));
            let creep = 5.0 * (shoved.fract() * PI).sin();
            // It takes a while to be gone, and it's on before the line is.
            let out_of_sight = big * 1.1 * if back { 1.0 - out(span(at, BACK, 0.14)) } else { smooth(span(at, SHOVES_FROM + SHOVES * SHOVE, 0.42)) };
            let m = Map([big / 100.0, 0.0, line + out_of_sight - if back { big * 0.98 } else { big * 0.90 + creep }, 0.0, big / 100.0, 478.0 - big * 0.89]);
            let shell = Path::svg("M4 80C3 88 10 89 20 89L88 89C98 89 98 84 90 80C84 77 80 72 76 66C88 60 92 44 78 30C66 18 44 20 34 34C26 44 27 56 28 62C26 56 27 50 26 46C24 38 14 40 14 48C14 58 10 70 4 80Z");
            solid = solid.clone().and(shell.moved(&m));
            let all = SNAIL.strokes(&m, if small { pen * 1.9 } else { 3.2 }, 60);
            c.fill(&drawn(&all, n, f32::MAX, 1.4), &Map::ID, faint(TWICE, 0.93));
            return;
        }
        for (i, (line, hard, shoved)) in rope.held.iter().copied().enumerate() {
            let hen = (who > HENS_FROM) != (Some(i) == odd);
            let y = first + i as f32 * every;
            let own = chance(i as u32, 91);
            if !back && i == trips && shoved > 5.0 {
                // Down; and then up, and after it.
                let fell = edge(small) + (s.wide() + 46.0 - edge(small)) * 0.5 - 14.0;
                let runs = span(at, 0.86, 0.40);
                if runs <= 0.0 {
                    let m = Map::turn(-1.45).then(stood(0.0, 0.0, tall, true)).then(Map::shift(fell, y - tall * 0.16));
                    solid = solid.clone().and(whole(c, hen, &m, Rat { eye: 1.8, ..RAT }, pen, n));
                } else {
                    let m = stood(lerp(fell, 720.0, runs * runs), y, tall, false);
                    solid = solid.clone().and(whole(c, hen, &m, Rat { walk: Some((at * 15.0).floor() * 0.31), lean: 0.36, eye: 1.5, ..RAT }, pen, n));
                }
                continue;
            }
            if !back && line > s.wide() + 40.0 {
                continue;
            }
            if back {
                // They run, and it's right behind them.
                let ahead = 26.0 + 100.0 * own * span(at, BACK, 0.2);
                let m = stood(rope.at(y - tall * 0.5) - ahead, y - (at * 30.0 + own * 9.0).sin().abs() * 6.0, tall, true);
                solid = solid.clone().and(whole(c, hen, &m, Rat { walk: Some((at * 30.0).floor() * 0.23 + own), lean: 0.34, eye: 1.6, tail: 1.0, ..RAT }, pen, n));
            } else {
                // Backs to it, heels dug in, and all their weight on it.
                let push = 0.10 + 0.13 * hard;
                let m = Map::turn(push).then(Map::shift(rope.at(y - tall * 0.52) - tall * (0.36 + 0.5 * push) + 2.0, y));
                let m = stood(0.0, 0.0, tall, true).then(m);
                solid = solid.clone().and(whole(c, hen, &m, Rat { walk: Some(step(shoved) * 0.25 + own), lean: -0.22 - 0.12 * hard, nose: 0.18, eye: if shoved > 0.0 { 0.0 } else { 1.0 }, tucked: true, ..RAT }, pen, n));
            }
        }
    });
    // They're in front of whatever else he's drawn.
    s.fill(&solid, &Map::ID, [249, 246, 234]);
    d.hers.soak(s, 0.4);
}

/// A rat, or a hen; and what it covers.
fn whole(c: &mut Clear, hen: bool, m: &Map, rat: Rat, pen: f32, n: u32) -> Path {
    if !hen {
        return rat.draw(c, m, pen, n);
    }
    let m = Map([0.0104, 0.0, -0.42, 0.0, 0.0104, -1.02]).then(Map::turn(rat.lean * 0.9)).then(*m);
    let body = Path::svg("M8 30C4 46 12 70 38 74C60 78 74 64 74 46C74 36 70 28 72 18C73 8 60 6 56 14C52 26 46 36 34 36C24 36 16 26 8 30Z").moved(&m);
    c.fill(&body, &Map::ID, WHITE);
    let all = HEN.strokes(&m, pen, 80);
    c.fill(&drawn(&all, n, f32::MAX, pen * 0.34), &Map::ID, faint(TWICE, 0.93));
    body
}

// --- The video while it's theirs --------------------------------------------------------------------------------------------------------------------

/// Where the video's printed on the page: from here to its right.
const PRINTED_FROM: f32 = EDGE + 7.0;
/// How many drawings a margin holds, from the foot up; how long before the first's begun, how long from one to the next, and how long one takes.
const HOLDS: usize = 6;
const FIRST_AT: f32 = 2.6;
const EVERY: f32 = 3.3;
const TAKES: f32 = 2.3;

/// A picture in a textbook: its blacks aren't, and its whites are the paper's.
fn printed(s: &mut Stage, much: f32) {
    curved(s, |c, v| {
        let (low, high) = [(0.085, 0.985), (0.07, 0.968), (0.105, 0.925)][c.min(2)];
        lerp(v, low + (high - low) * v.powf(0.94), much)
    });
}

impl SeeMe {
    /// The margin down the left: his, as far as he's got with it.
    fn margin(&mut self, s: &mut Stage, since: f32, air: &Air) {
        let small = s.small();
        let gone = smooth(air.bare);
        let edge = edge(small);
        // Where the video's printed from.
        let from = edge + PRINTED_FROM - EDGE;
        let slid = -(from + 6.0) * gone;
        s.fill(&Path::rect(slid - 4.0, -4.0, from + 4.0, 488.0), &Map::ID, Paint::Along((slid, 0.0), (slid + from, 0.0), &[(0.0, [243, 238, 222]), (0.35, PAPER), (1.0, [252, 250, 241])]));
        let mut rules = Path::default();
        for i in 0..18 {
            rules = rules.and(Path::rect(slid - 4.0, FIRST + i as f32 * PITCH, from + 4.0, 1.0f32.max(0.5 / s.k)));
        }
        s.fill(&rules, &Map::ID, faint(RULE, if small { 0.4 } else { 1.0 }));
        s.fill(&Path::rect(slid + edge - 1.0, -4.0, 2.0f32.max(1.0 / s.k), 488.0), &Map::ID, MARGIN);
        if small || gone > 0.0 {
            return;
        }
        let n = drawing(since);
        let at = (since - FIRST_AT) / EVERY;
        let done = (at.floor().max(-1.0) as i32 + i32::from(at > 0.0 && at.fract() * EVERY > TAKES)).clamp(0, HOLDS as i32) as usize;
        let own = air.seed.wrapping_add(self.number * 77);
        let place = |i: usize| {
            let jog = |k: u32| chance(own + i as u32, k) - 0.5;
            // Between where a TV's sure to show it and the line; and from the foot of that up.
            let big = 54.0 + 8.0 * jog(1);
            put((ACTION.x as f32 + EDGE - 1.0 - big) / 2.0 + 4.0 * jog(2), ACTION.bottom() as f32 - 72.0 * (i as f32 + 1.0) + 9.0 + 5.0 * jog(3), big / 100.0, 0.24 * jog(4))
        };
        let which = |i: usize| picked(air, i + self.number as usize * HOLDS);
        let (h, w) = (s.h, ((EDGE + 16.0) * s.k) as usize);
        let (clear, wrote) = self.margin.get_or_insert_with(|| (Clear::new(w, h), 0));
        // The newest of them jumps.
        let newest = done.checked_sub(1).filter(|i| at < *i as f32 + 1.0 || done == HOLDS);
        let key = keyed(900 + n, &[done as f32, newest.map_or(-1.0, |i| i as f32), own as f32]);
        if *wrote != key {
            clear.wipe();
            for i in (0..done).filter(|i| Some(*i) != newest) {
                clear.fill(&drawn(&which(i).strokes(&place(i), 1.9, i as u32 * 1000), n, f32::MAX, 0.8), &Map::ID, faint(BLUE, 0.92));
            }
            *wrote = key;
        }
        clear.soak(s, 0.8);
        let d = self.desk.get_or_insert_with(|| Desk::new(s.w, s.h));
        let (i, k) = match newest {
            Some(i) => (i, 1.0),
            None if at >= 0.0 && done < HOLDS => (done, penned(at.fract() * EVERY, 0.0, TAKES)),
            None => return,
        };
        let pen = 1.9 + 1.9 * (air.cue.kick * 5.0).round() / 5.0 * f32::from(k >= 1.0);
        d.blue(keyed(910 + n, &[i as f32, k, pen, own as f32]), |c| {
            let lines = which(i).strokes(&place(i), pen, i as u32 * 1000);
            c.fill(&drawn(&lines, n, length(&lines) * k, 0.8), &Map::ID, faint(BLUE, 0.94));
        })
        .soak(s, 0.8);
    }

    /// What the picture is: which of the song's it's been.
    fn figure(&self, s: &mut Stage, gone: f32) {
        let text = t::SEE_ME_FIG.with(&[("n", &(self.number + 1))]);
        let w = word(&PRINTED, &text, 0.03);
        // On a tab that comes up from the foot of the picture, as far as it takes for what's on it to be read.
        let (cap, y) = (11.0, 412.0 + 80.0 * gone);
        let wide = w.wide * cap + 20.0;
        s.fill(&Path::rect(PRINTED_FROM - 1.0, y, wide, 80.0), &Map::ID, [252, 250, 241]);
        s.fill(&w.path(), &put(PRINTED_FROM + 6.0, y + 7.0, cap, 0.0), PRINT);
    }

    /// Somebody in the video, improved: he's quick, but he's always a little late. And once, she likes it.
    fn improve(&mut self, s: &mut Stage, since: f32, air: &Air) {
        const DRAWN_AT: f32 = 5.2;
        let now = air.cue.t;
        if since < DRAWN_AT {
            (self.worn, self.ringed) = (None, None);
            return;
        }
        let look = (now * 7.5).floor() as i64;
        if self.worn.is_none_or(|w| w.look != look) {
            let last = self.worn.filter(|w| (0..4).contains(&(look - w.look)));
            let near = |w: Worn| air.heads.iter().copied().map(|h| (h, (h.0.0 - w.at.0).hypot(h.0.1 - w.at.1))).filter(|(h, d)| *d < h.1 * 1.3).min_by(|a, b| a.1.total_cmp(&b.1)).map(|h| h.0);
            let found = last.and_then(near).or(air.heads.first().copied()).filter(|h| h.1 > 34.0 && h.0.0 > PRINTED_FROM);
            self.worn = match found {
                Some((at, big)) => Some(Worn { at, big, look }),
                None => last,
            };
        }
        let n = drawing(since);
        if let Some(w) = self.worn {
            let k = penned(since, DRAWN_AT, 1.3);
            let pen = (w.big * 0.034).clamp(1.8, 3.6);
            let m = put(w.at.0, w.at.1, w.big, 0.0);
            let which = ((chance(air.seed, 770 + self.number) * 4.0) as usize).min(3);
            let (lines, dark) = WORN[which];
            let mut all = strokes(lines, &m, pen, 10);
            let shape = Path { runs: shape::path(dark).into_iter().map(|r| r.0).collect() };
            all.extend(hatched(&shape.moved(&m), LEAN, pen * 1.7, pen * 0.95, 1.5, 90));
            on_gloss(s, &all, n, length(&all) * k, (BLUE, TWICE));
            if self.ringed.is_none() && since > 16.0 && air.cue.kick > 0.86 && w.big > 44.0 {
                self.ringed = Some((w.at, w.big, now));
            }
        }
        // It's where he was when she said so: red doesn't move.
        if let Some((at, big, when)) = self.ringed {
            let t = (now - when) as f32;
            let m = Map([big * 1.62, 0.0, at.0 - big * 0.84, 0.0, big * 1.70, at.1 - big * 0.94]);
            let ring = strokes(RING, &m, 4.4, 70);
            on_gloss(s, &ring, 0, length(&ring) * smooth(span(t, 0.0, 0.26)), (RED, RED));
            let said = word(&HERS, t::SEE_ME_GOOD.t(), 0.0);
            let cap = 23.0;
            let wide = said.wide * cap;
            let right = at.0 + big * 0.86 + wide < TITLE.right() as f32;
            let x = if right { at.0 + big * 0.86 } else { (at.0 - big * 0.92 - wide).max(TITLE.x as f32) };
            let y = (at.1 - big * 0.84).max(TITLE.y as f32);
            let mut ink = Path::default();
            Hand { cap, far: 0.0, loose: 0.4, who: 5 }.write(&mut ink, &said, (x, y), 0, smooth(span(t, 0.30, 0.30)) * said.letters.len() as f32);
            s.fill(&ink, &Map::shift(0.8, 1.2), faint(PAPER, 0.7));
            s.fill(&ink, &Map::shift(-0.8, -0.8), faint(PAPER, 0.5));
            s.fill(&ink, &Map::ID, RED);
        }
    }
}

/// Her ring, 1 by 1.
const RING: &str = "M.62 .02C.20 -.06 -.02 .24 0 .54C.03 .88 .40 1.04 .70 .94C1.0 .82 1.06 .44 .88 .22C.76 .06 .56 0 .38 .06";

/// What he puts on people, by the middle of a head 1 across: its lines, and what of it's hatched. Glasses; a mustache; antlers; a crown.
const WORN: [(&str, &str); 4] = [
    ("M-.50 -.12C-.50 -.30 -.10 -.30 -.09 -.12C-.09 .06 -.50 .08 -.50 -.12ZM.09 -.12C.10 -.30 .50 -.30 .50 -.12C.50 .08 .09 .06 .09 -.12ZM-.09 -.14C-.04 -.19 .04 -.19 .09 -.14M-.50 -.14L-.70 -.20M.50 -.14L.70 -.20", "M-.50 -.12C-.50 -.30 -.10 -.30 -.09 -.12C-.09 .06 -.50 .08 -.50 -.12ZM.09 -.12C.10 -.30 .50 -.30 .50 -.12C.50 .08 .09 .06 .09 -.12Z"),
    ("M0 .20C-.10 .10 -.26 .12 -.34 .22C-.42 .30 -.56 .28 -.60 .14C-.64 .36 -.44 .48 -.26 .42C-.12 .38 -.04 .32 0 .28C.04 .32 .12 .38 .26 .42C.44 .48 .64 .36 .60 .14C.56 .28 .42 .30 .34 .22C.26 .12 .10 .10 0 .20Z", "M0 .20C-.10 .10 -.26 .12 -.34 .22C-.42 .30 -.56 .28 -.60 .14C-.64 .36 -.44 .48 -.26 .42C-.12 .38 -.04 .32 0 .28C.04 .32 .12 .38 .26 .42C.44 .48 .64 .36 .60 .14C.56 .28 .42 .30 .34 .22C.26 .12 .10 .10 0 .20Z"),
    ("M-.14 -.44C-.20 -.60 -.34 -.66 -.40 -.80C-.46 -.94 -.44 -1.06 -.50 -1.14C-.36 -1.10 -.34 -.96 -.30 -.86C-.28 -.98 -.22 -1.06 -.26 -1.20C-.14 -1.08 -.18 -.90 -.20 -.78C-.12 -.70 -.04 -.60 -.04 -.44M-.38 -.76C-.52 -.72 -.60 -.80 -.70 -.80C-.62 -.66 -.44 -.62 -.32 -.66M.14 -.44C.20 -.60 .34 -.66 .40 -.80C.46 -.94 .44 -1.06 .50 -1.14C.36 -1.10 .34 -.96 .30 -.86C.28 -.98 .22 -1.06 .26 -1.20C.14 -1.08 .18 -.90 .20 -.78C.12 -.70 .04 -.60 .04 -.44M.38 -.76C.52 -.72 .60 -.80 .70 -.80C.62 -.66 .44 -.62 .32 -.66", "M-.14 -.44C-.20 -.60 -.34 -.66 -.40 -.80C-.34 -.90 -.28 -.86 -.20 -.78C-.12 -.70 -.04 -.60 -.04 -.44ZM.14 -.44C.20 -.60 .34 -.66 .40 -.80C.34 -.90 .28 -.86 .20 -.78C.12 -.70 .04 -.60 .04 -.44Z"),
    ("M-.44 -.46L-.54 -.98L-.27 -.70L0 -1.10L.27 -.70L.54 -.98L.44 -.46C.16 -.38 -.16 -.38 -.44 -.46ZM-.46 -.58C-.16 -.50 .16 -.50 .46 -.58M-.60 -1.02C-.60 -1.10 -.48 -1.10 -.48 -1.02C-.48 -.94 -.60 -.94 -.60 -1.02M-.06 -1.15C-.06 -1.23 .06 -1.23 .06 -1.15C.06 -1.07 -.06 -1.07 -.06 -1.15M.48 -1.02C.48 -1.10 .60 -1.10 .60 -1.02C.60 -.94 .48 -.94 .48 -1.02", "M-.46 -.58C-.16 -.50 .16 -.50 .46 -.58L.54 -.98L.27 -.70L0 -1.10L-.27 -.70L-.54 -.98Z"),
];

/// Ink on a printed picture, which doesn't take it in: it lies on the shine, and has a light edge where the ball's gone through that.
fn on_gloss(s: &mut Stage, all: &[Stroke], n: u32, upto: f32, (ink, dark): (Rgb, Rgb)) {
    let lines = drawn(all, n, upto, if ink == RED { 0.0 } else { 1.0 });
    s.fill(&lines, &Map::shift(1.1, 1.4), faint(PAPER, 0.62));
    s.fill(&lines, &Map::shift(-0.9, -1.1), faint(PAPER, 0.40));
    s.fill(&lines, &Map::ID, faint(mix(ink, dark, 0.5), 0.96));
}

// --- The corner ---------------------------------------------------------------------------------------------------------------------------------

/// The page's corner, turned up `big` of it: the next page under it, and on the back of it the name, filled in as far as it's loud.
fn dog_ear(s: &mut Stage, big: f32, loud: f32, n: u32, named: bool) {
    let (r, b) = (s.wide(), 480.0);
    if big < 2.0 {
        return;
    }
    // Folded along a line that isn't quite straight, from the foot of the page to its side.
    let bend = big * 0.045;
    let fold: Vec<P> = (0..=10).map(|i| i as f32 / 10.0).map(|k| (lerp(r - big, r, k) - (k * PI).sin() * bend, lerp(b, b - big, k) - (k * PI).sin() * bend)).collect();
    let under = Path::of(fold.iter().copied().chain([(r + 4.0, b - big), (r + 4.0, b + 4.0), (r - big, b + 4.0)]).collect());
    s.fill(&under, &Map::ID, Paint::Along((r - big / 2.0, b - big / 2.0), (r, b), &[(0.0, [176, 172, 164]), (0.4, [226, 222, 208]), (1.0, [246, 242, 228])]));
    if !s.small() {
        let mut rules = Path::default();
        for i in 0..18 {
            let y = FIRST + i as f32 * PITCH;
            if y > b - big + 4.0 {
                let x = r - (y - (b - big));
                rules = rules.and(Path::rect(x + 2.0, y, r - x, 1.0));
            }
        }
        s.fill(&rules, &Map::ID, faint(RULE, 0.9));
    }
    // The corner itself, over the page: past square, since it's not lying flat.
    let tip = (r - big * 0.97, b - big * 0.93);
    let flap = Path::of(fold.iter().copied().chain([tip]).collect());
    for i in 0..4 {
        let k = 1.0 + i as f32;
        s.fill(&flap, &Map::shift(-1.6 * k, -k), faint([24, 20, 40], 0.13));
    }
    let m = ((r - big / 2.0) - bend * 0.7, (b - big / 2.0) - bend * 0.7);
    s.fill(&flap, &Map::ID, Paint::Along(m, tip, &[(0.0, [214, 209, 196]), (0.10, [255, 254, 248]), (0.34, [247, 243, 230]), (1.0, [240, 235, 220])]));
    if !named {
        return;
    }
    // Near enough to its tip to be in title safe.
    let cap = 0.158 * big;
    let place = Map([cap, 0.0, tip.0 + big * 0.044, 0.0, cap, tip.1 + big * 0.052]).then(Map::turn(0.02).about(tip));
    // A little further apart than the channel's own, or they'd run together.
    let all = logo().letters.iter().enumerate().fold(Path::default(), |all, (i, l)| all.and(l.moved(&Map::shift(i as f32 * 0.085, 0.0)))).moved(&place);
    let shaken = |far: f32| Path { runs: all.runs.iter().enumerate().map(|(r, run)| run.iter().enumerate().map(|(i, p)| (p.0 + far * wander(n * 9 + r as u32, i as f32 / 3.0), p.1 + far * wander(n * 9 + 40 + r as u32, i as f32 / 3.0))).collect()).collect() };
    let shaken = shaken(0.5);
    let [_, top, _, low] = shaken.bounds();
    let level = lerp(low, top, loud.clamp(0.0, 1.0));
    let up = Map([0.0, -1.0, 0.0, -1.0, 0.0, 0.0]);
    s.fill(&shaken, &Map::ID, faint(BLUE, 0.20));
    s.fill(&before(&shaken.moved(&up), -level).moved(&up), &Map::ID, faint(BLUE, 0.92));
    let mut round = Path::default();
    for (i, run) in shaken.runs.iter().enumerate() {
        let mut run = run.clone();
        run.extend(run.first().copied());
        Stroke::new(run, 1.25, i as u32).drawn(&mut round, n, f32::MAX, 0.2);
    }
    s.fill(&round, &Map::ID, faint(TWICE, 0.95));
}

// --- The song's label ---------------------------------------------------------------------------------------------------------------------------

/// The label off an exercise book: how wide it is.
const LABEL: f32 = 416.0;

/// `text` in lines no wider than `wide` of its capitals: between its words, and where there's no space (there isn't in every writing) wherever it
/// comes to the edge.
fn folded(text: &str, wide: f32) -> Vec<Rc<Word>> {
    let lines = wrapped(&HIS, text, wide, 0.0);
    if lines.iter().all(|l| l.wide <= wide) {
        return lines;
    }
    let cast = cast_for(text, &HIS);
    let mut all: Vec<String> = Vec::new();
    let (mut line, mut far) = (String::new(), 0.0);
    let own = |c: char| word(cast, c.encode_utf8(&mut [0; 4]), 0.0).wide;
    for c in text.chars().map(|c| if c.is_whitespace() { ' ' } else { c }) {
        if far + own(c) > wide && !line.is_empty() {
            let rest = line.rfind(' ').filter(|i| *i > 0 && c != ' ').map_or(String::new(), |i| line.split_off(i));
            all.push(std::mem::replace(&mut line, rest.trim_start().to_string()));
            far = line.chars().map(own).sum();
        }
        if c != ' ' || !line.is_empty() {
            line.push(c);
            far += own(c);
        }
    }
    all.push(line);
    all.iter().map(|l| l.trim()).filter(|l| !l.is_empty()).map(|l| word(cast, l, 0.0)).collect()
}

/// `text` on a line `wide` long, `cap` tall: smaller towards the end, as he sees it coming; and on more lines, up to `most`, where that won't do.
/// Each line of it, how tall, and how much smaller its end is.
fn squeezed(text: &str, wide: f32, cap: f32, most: usize) -> Vec<(Rc<Word>, f32, f32)> {
    thread_local! {
        static LINES: Kept<Vec<(Rc<Word>, f32, f32)>> = const { Kept::new() };
    }
    LINES.with(|k| k.of(text, [wide, cap, most as f32], || squeeze(text, wide, cap, most)))
}

fn squeeze(text: &str, wide: f32, cap: f32, most: usize) -> Vec<(Rc<Word>, f32, f32)> {
    let cast = cast_for(text, &HIS);
    let w = word(cast, text, 0.0);
    let full = w.wide * cap;
    if full <= wide {
        return vec![(w, cap, 1.0)];
    }
    // Full size for the first of it, and then down to this at the end.
    let end = 2.0 * (wide / full - 0.40) / 0.60 - 1.0;
    if end >= 0.52 {
        return vec![(w, cap, end)];
    }
    for i in 0..5 {
        let cap = (cap * (0.64 - 0.06 * i as f32)).max(8.0);
        let lines = folded(text, wide / cap);
        if (2..=most).contains(&lines.len()) && lines.iter().all(|l| l.wide * cap <= wide * 1.04) {
            return lines.into_iter().map(|l| (l, cap, 1.0)).collect();
        }
    }
    let (w, cap) = fitted(&HIS, text, cap * 0.64, cap * 0.45, wide, 0.0);
    vec![(w, cap, 1.0)]
}

/// One of those lines, its capitals standing on `y`, `over` times gone over, as many letters of it as `upto`; and how far along it got.
fn write_squeezed(out: &mut Path, (w, cap, end): &(Rc<Word>, f32, f32), (x, y): P, over: u32, n: u32, upto: f32) -> f32 {
    let mut far = 0.0;
    for turn in 0..over {
        let mut pen = x;
        for (i, l) in w.letters.iter().enumerate() {
            let k = l.x / w.wide.max(0.01);
            let scale = lerp(1.0, *end, ((k - 0.40) / 0.60).max(0.0));
            let there = upto - i as f32;
            if there <= 0.0 {
                break;
            }
            let next = w.letters.get(i + 1).map_or(l.x + l.wide, |m| m.x);
            let one = Word { letters: vec![crate::feed::motion::letters::Letter { path: l.path.clone(), x: 0.0, wide: l.wide }], wide: l.wide };
            let hand = Hand { cap: cap * scale, far: 0.55, loose: 0.8, who: 200 + i as u32 * 13 };
            let jog = |k: u32| (chance(turn * 7 + 1, k) - 0.5) * f32::from(turn > 0) * 1.1;
            hand.write(out, &one, (pen + jog(1), y - cap * scale + jog(2)), n + turn, there.min(1.0));
            pen += (next - l.x) * cap * scale;
            far = f32::max(far, pen - x);
        }
    }
    far
}

fn label(d: &mut Desk, s: &mut Stage, lines: &Lines, t: f32, left: f32, clock: f32) {
    let rows: Vec<(&str, &str, f32, u32, usize)> = [(t::SEE_ME_NAME.t(), lines.artist, 17.5, 1, 2), (t::SEE_ME_SUBJECT.t(), lines.title, 23.0, 2, 3), (t::SEE_ME_BOOK.t(), lines.source, 14.5, 1, 1)].into_iter().filter(|r| !r.1.trim().is_empty()).collect();
    let signed = if lines.closing { lines.by.trim() } else { "" };
    if rows.is_empty() {
        return;
    }
    let wide = LABEL;
    let across = rows.iter().map(|r| word(&PRINTED, r.0, 0.03).wide * 11.0).fold(0.0, f32::max).min(88.0) + 25.0;
    // At the end there's a tick beside each.
    let room = wide - across - if lines.closing { 62.0 } else { 26.0 };
    let words: Vec<_> = rows.iter().map(|r| squeezed(r.1, room, r.2, r.4)).collect();
    // Where each of them stands: what takes more than a line gets the room.
    let takes = |w: &Vec<(Rc<Word>, f32, f32)>| w.iter().skip(1).map(|l| l.1 * 1.34).sum::<f32>() - if w.len() > 1 { 6.0 } else { 0.0 };
    // And if that's more than there is above the foot of the page, they're nearer together.
    let apart = ((if signed.is_empty() { 126.0 } else { 114.0 } - words.iter().map(takes).sum::<f32>()) / rows.len() as f32).clamp(26.0, 38.0);
    let mut foot = 1.0;
    let feet: Vec<f32> = words.iter().map(|w| {
        foot += apart + takes(w);
        foot
    }).collect();
    let tall = 12.0 + foot + if signed.is_empty() { 0.0 } else { 27.0 };
    // Slapped on, a little crooked; and pulled off, to the left, by its corner.
    let on = span(t, 0.0, frames(4.0));
    let away = off(span(frames(7.0) - left, 0.0, frames(6.0)));
    if away >= 1.0 {
        return;
    }
    let middle = (52.0 + wide / 2.0, 434.0 - tall / 2.0);
    let turn = if lines.closing { 0.016 } else { -0.022 };
    let m = Map::shift(-wide / 2.0, -tall / 2.0).then(Map::scale(lerp(1.5, 1.0, on * on), lerp(1.5, 1.0, on * on))).then(Map::turn(turn - 0.10 * (1.0 - on) - 0.35 * away)).then(Map::shift(middle.0 - away * 460.0, middle.1 - 30.0 * (1.0 - on) - 40.0 * away));
    let paper = Path::round(0.0, 0.0, wide, tall, 9.0);
    shade(s, &paper, &m, 5.0 + 40.0 * (1.0 - on) + 30.0 * away, 0.5);
    let n = drawing(clock);
    let leaving = frames(7.0) + rows.len() as f32 * frames(5.0) + 0.05;
    let outs: Vec<f32> = (0..rows.len()).map(|i| if lines.closing { 0.0 } else { penned(leaving - left, i as f32 * frames(5.0), frames(5.0)) }).collect();
    // The song's done, and she's marked it: a tick a line.
    let ticked: Vec<f32> = (0..rows.len()).map(|i| if lines.closing && left < 6.0 { out(span(t, 2.3 + i as f32 * 0.22, 0.16)) } else { 0.0 }).collect();
    let step = ((t * 15.0).floor() / 15.0).min(3.0);
    let state: Vec<f32> = [m.0[0], m.0[1], m.0[2], m.0[5], step, tall].into_iter().chain(outs.iter().copied()).chain(ticked.iter().copied()).collect();
    let own = Written { rows: &rows, words: &words, feet: &feet, across, signed, outs: &outs, ticked: &ticked, step, paper: &paper, wide, tall };
    let key = keyed(1000 + n, &state);
    if on < 1.0 || away > 0.0 {
        return own.on(d, s, &m, n, key);
    }
    // While it lies there there's no more to it than its four drawings.
    let there = paper.moved(&m);
    s.fill(&there, &Map::ID, [252, 249, 239]);
    d.stuck(s, key ^ 1, (&inset(&there, 1.5), &Map::ID), |d, s| own.on(d, s, &m, n, key));
}

/// All there is on a label.
struct Written<'a> {
    /// What each line's called, what's on it, how tall, how many times it's gone over, and in how many lines at the most.
    rows: &'a [(&'a str, &'a str, f32, u32, usize)],
    words: &'a [Vec<(Rc<Word>, f32, f32)>],
    /// Where each of them stands, and how far along they begin.
    feet: &'a [f32],
    across: f32,
    signed: &'a str,
    /// How far each is crossed out, and ticked.
    outs: &'a [f32],
    ticked: &'a [f32],
    /// How long he's been at it.
    step: f32,
    paper: &'a Path,
    wide: f32,
    tall: f32,
}

impl Written<'_> {
    /// It, on `s` at `m`, the `n`th time it's drawn; `key` says what of his there is.
    fn on(&self, d: &mut Desk, s: &mut Stage, m: &Map, n: u32, key: u64) {
        let Written { rows, words, feet, across, signed, outs, ticked, step, paper, wide, tall } = *self;
        s.fill(paper, m, Paint::Along(m.at((0.0, 0.0)), m.at((wide, tall)), &[(0.0, [255, 254, 248]), (0.6, [252, 249, 239]), (1.0, [240, 235, 220])]));
        // What's printed on it: a double rule round it, what goes where, and dots to write on.
        let ring = |inn: f32, w: f32, r: f32| rim(&Path::round(inn, inn, wide - 2.0 * inn, tall - 2.0 * inn, r), &Path::round(inn + w, inn + w, wide - 2.0 * (inn + w), tall - 2.0 * (inn + w), r - w));
        s.fill(&ring(5.0, 1.8, 6.0).and(ring(8.6, 0.8, 4.0)), m, [112, 152, 190]);
        let mut print = Path::default();
        for ((what, ..), y) in rows.iter().zip(feet) {
            let w = word(&PRINTED, what, 0.03);
            let cap = 11.0f32.min(88.0 / w.wide.max(0.1));
            print.runs.extend(w.path().moved(&put(17.0, y - cap, cap, 0.0)).runs);
            for j in 0..((wide - 16.0 - across) / 4.6) as usize {
                print.runs.extend(Path::rect(across + j as f32 * 4.6, y + 1.0, 1.5, 1.5).runs);
            }
        }
        s.fill(&print, m, faint(PRINT, 0.86));
        // What he's put: a line after the other; and at the end each of them crossed out, since it's over.
        d.blue(key, |c| {
            let mut ink = Path::default();
            let mut cross = Path::default();
            let mut from = 0.22;
            for (i, (((lines, row), y), out)) in words.iter().zip(rows).zip(feet).zip(outs).enumerate() {
                let many: f32 = lines.iter().map(|l| l.0.letters.len() as f32).sum();
                let takes = (0.018 * many).clamp(0.22, 0.62);
                let mut upto = penned(step, from, takes) * many;
                from += takes + 0.05;
                let mut far = 0.0f32;
                for (j, l) in lines.iter().enumerate() {
                    let up = (lines.len() - 1 - j) as f32 * l.1 * 1.34 - if lines.len() > 1 { 2.0 } else { 0.0 };
                    if upto > 0.0 {
                        far = far.max(write_squeezed(&mut ink, l, (across + 4.0, y - up), row.3, n, upto));
                    }
                    upto -= l.0.letters.len() as f32;
                }
                if *out > 0.0 {
                    let mid = y - row.2 * 0.42;
                    let run = [(across - 4.0, mid + 2.0), (across + far + 8.0, mid - 3.0), (across + 6.0, mid + 5.0), (across + far + 4.0, mid + 1.0)];
                    let line = Stroke::new(run.to_vec(), 3.2, 60 + i as u32);
                    line.drawn(&mut cross, n, out * line.long, 1.2);
                }
            }
            if !signed.is_empty()
                && let Some(l) = squeezed(signed, wide - across - 28.0, 13.0, 1).first()
            {
                write_squeezed(&mut ink, l, (across + 4.0, tall - 15.0), 1, n, penned(step, from, 0.4) * l.0.letters.len() as f32);
            }
            c.fill(&ink, m, faint(BLUE, 0.95));
            c.fill(&cross, m, faint(TWICE, 0.95));
        })
        .soak(s, 0.6);
        if ticked.iter().any(|k| *k > 0.0) {
            d.red(key, |c| {
                for (i, (k, y)) in ticked.iter().zip(feet).enumerate() {
                    let (x, y) = (wide - 54.0 + (chance(i as u32, 95) - 0.5) * 7.0, y - 13.0);
                    c.fill(&tick((x, y), (x + 10.0, y + 14.0), (x + 42.0, y - 25.0), (3.0, 7.5), *k, i as u32), m, faint(RED, 0.95));
                }
            })
            .soak(s, 0.0);
        }
    }
}

// --- Something true -----------------------------------------------------------------------------------------------------------------------------

/// A door in the page: where it is, how big, and what's behind it.
struct Door {
    text: String,
    /// What tells one text from another.
    who: u64,
    at: [f32; 4],
    lines: Vec<Rc<Word>>,
    cap: f32,
    seen: f64,
}

/// How long he takes to cut it out, and when it begins to open.
const CUTS: f32 = 0.44;
const OPENS: f32 = 0.47;

/// How low a door hangs once it's been opened, and how far to the left.
const HANGS: (f32, f32) = (-2.0, 3.0);

/// The doors there have been, as they're hanging.
fn hung(s: &mut Stage, [x, y, w, h]: [f32; 4]) {
    let (sw, k) = (s.w, s.k);
    let px = |v: f32| (v * k).round().max(0.0) as usize;
    let (x0, x1, y0, y1) = (px(x), px(x + w).min(sw), px(y), px(y + h).min(s.h));
    let (dx, dy) = ((-HANGS.0 * k).round() as usize, (HANGS.1 * k).round() as usize);
    if x1 <= x0 || y1 <= y0 || x0 < dx {
        return;
    }
    let all = s.pixels_mut().as_chunks_mut::<4>().0;
    for row in (y0..y1).rev() {
        let to = row + dy;
        if to * sw + x1 <= all.len() {
            all.copy_within(row * sw + x0..row * sw + x1, to * sw + x0 - dx);
        }
    }
    // The dark behind it, and the paper's edge where it was cut.
    s.fill(&Path::rect(x + HANGS.0, y, w, HANGS.1).and(Path::rect(x + w + HANGS.0, y, -HANGS.0, h)), &Map::ID, [46, 40, 52]);
    s.fill(&Path::rect(x + HANGS.0, y + HANGS.1, 1.2, h).and(Path::rect(x + HANGS.0, y + h + HANGS.1 - 1.4, w, 1.4)), &Map::ID, faint(PAPER, 0.75));
    s.fill(&Path::rect(x + HANGS.0, y + h + HANGS.1, w, 2.0), &Map::ID, faint([24, 20, 40], 0.4));
}

impl Door {
    fn new(text: &str, seen: f64, s: &Stage, air: &Air) -> Door {
        let wide = 330.0;
        let mut cap = 16.5;
        let mut lines = folded(text, (wide - 34.0) / cap);
        while lines.len() > 4 && cap > 9.0 {
            cap -= 0.75;
            lines = folded(text, (wide - 34.0) / cap);
        }
        let tall = lines.len() as f32 * PITCH + 20.0;
        // It's in action safe when it stands open, which is wider than it is shut; and it's never over the page's corner.
        let right = s.wide() - 84.0 - wide;
        let left = PRINTED_FROM + 22.0;
        // Where nobody's face is, nor above it, where it stands open; or as little of one as there can be.
        let above = tall * 0.42;
        let over = |x: f32, y: f32| -> f32 {
            air.heads.iter().map(|((hx, hy), big)| {
                let r = big * 0.62;
                let (dx, dy) = ((hx + r).min(x + wide) - (hx - r).max(x), (hy + r).min(y + tall) - (hy - r).max(y - above));
                dx.max(0.0) * dy.max(0.0)
            }).sum()
        };
        let rows = [82.0, 174.0, 270.0f32.min(356.0 - tall)];
        let (mut best, mut least) = ((right, rows[0]), f32::MAX);
        for y in rows {
            for x in [right, left] {
                let o = over(x, y) + if y > 200.0 { 1.0 } else { 0.0 };
                if o < least {
                    (best, least) = ((x, y), o);
                }
            }
        }
        let who = text.bytes().fold(7u64, |h, b| h.wrapping_mul(0x100_0000_01b3) ^ u64::from(b)) << 1;
        Door { text: text.to_string(), who, at: [best.0, best.1, wide, tall], lines, cap, seen }
    }

    fn draw(&self, d: &mut Desk, s: &mut Stage, t: f32, left: f32, clock: f32) {
        let [x, y, w, h] = self.at;
        let n = drawing(clock);
        let cut = penned(t, 0.0, CUTS);
        let shut = span(0.34 - left, 0.0, 0.30);
        let open = out(span(t, OPENS, 0.34)) * (1.0 - smooth(shut));
        // Cut on three sides, by eye, along a line of his.
        if t < OPENS + 0.04 {
            let run = [(x, y), (x, y + h), (x + w, y + h), (x + w, y)];
            let long = 2.0 * h + w;
            let mut dashes = Vec::new();
            let mut s0 = 0.0;
            for two in run.windows(2) {
                let l = (two[1].0 - two[0].0).hypot(two[1].1 - two[0].1);
                for i in 0..(l / 12.0) as usize {
                    let k = |v: f32| (i as f32 * 12.0 + v) / l;
                    if s0 + i as f32 * 12.0 < long * cut {
                        let p = |k: f32| (lerp(two[0].0, two[1].0, k), lerp(two[0].1, two[1].1, k));
                        dashes.push(Stroke::new(vec![p(k(0.0)), p(k(7.5))], 2.6, i as u32 + 40 * dashes.len() as u32));
                    }
                }
                s0 += l;
            }
            on_gloss(s, &dashes, n, f32::MAX, (BLUE, TWICE));
            if t < OPENS {
                // His scissors, at the end of it.
                let mut far = long * cut;
                for two in run.windows(2) {
                    let l = (two[1].0 - two[0].0).hypot(two[1].1 - two[0].1);
                    if far <= l || two[1] == run[3] {
                        let k = (far / l).min(1.0);
                        let m = Map::turn((two[1].1 - two[0].1).atan2(two[1].0 - two[0].0)).then(Map::shift(lerp(two[0].0, two[1].0, k), lerp(two[0].1, two[1].1, k)));
                        let wide = 0.10 + 0.34 * (t * 15.0 * PI).sin().abs();
                        let snips: Vec<Stroke> = [-1.0f32, 1.0].into_iter().enumerate().flat_map(|(i, side)| {
                            let (tip, back) = ((42.0 * wide.cos(), 42.0 * wide.sin() * side), (wide + 0.30, 24.0));
                            let ring = (-(back.1 + 9.0) * back.0.cos(), -(back.1 + 9.0) * back.0.sin() * side);
                            let round = (0..=14).map(|j| j as f32 / 14.0 * TAU).map(|a| m.at((ring.0 + a.cos() * 11.0, ring.1 + a.sin() * 9.5))).collect();
                            [Stroke::new(vec![m.at((-back.1 * back.0.cos(), -back.1 * back.0.sin() * side)), m.at((0.0, 0.0)), m.at(tip)], 5.4, 60 + i as u32), Stroke::new(round, 4.0, 70 + i as u32)]
                        }).collect();
                        on_gloss(s, &snips, n, f32::MAX, (TWICE, TWICE));
                        break;
                    }
                    far -= l;
                }
                return;
            }
        }
        // The door itself, before what's behind it is drawn where it was.
        let (sw, k) = (s.w, s.k);
        let (x0, y0) = ((x * k) as usize, (y * k) as usize);
        let (pw, ph) = ((w * k) as usize, (h * k) as usize);
        let from = s.pixels().as_chunks::<4>().0;
        let leaf = (open > 0.0 && open < 0.75).then(|| Sheet::new(pw, ph, |u, v| from.get((y0 + v) * sw + x0 + u).map_or((PAPER, 1.0), |p| ([p[2], p[1], p[0]], 1.0))));
        if open <= 0.0 {
            hung(s, self.at);
            return;
        }
        let page = Path::rect(x, y, w, h);
        let ticked = out(span(t, 2.0, frames(7.0)));
        let inside = |d: &mut Desk, s: &mut Stage| {
            s.fill(&page, &Map::ID, Paint::Along((x, y), (x, y + h), &[(0.0, [206, 200, 186]), (0.10, [238, 233, 218]), (0.3, [249, 246, 233]), (1.0, [246, 242, 228])]));
            let mut rules = Path::default();
            for i in 0..self.lines.len() {
                rules = rules.and(Path::rect(x, y + 30.0 + i as f32 * PITCH, w, 1.0));
            }
            s.fill(&rules, &Map::ID, RULE);
            s.fill(&Path::rect(x, y, 5.0, h), &Map::ID, faint([60, 52, 70], 0.18));
            s.fill(&Path::rect(x, y, 2.0, h), &Map::ID, faint([40, 34, 50], 0.35));
            d.blue(keyed(1100 + n, &[x, y, h]) ^ self.who, |c| {
                let mut ink = Path::default();
                for (i, l) in self.lines.iter().enumerate() {
                    Hand { cap: self.cap, far: 0.5, loose: 0.8, who: 300 + i as u32 * 41 }.write(&mut ink, l, (x + 16.0, y + 28.0 + i as f32 * PITCH - self.cap), n, f32::MAX);
                }
                c.fill(&ink, &Map::ID, faint(BLUE, 0.95));
            })
            .soak(s, 0.7);
            if ticked > 0.0 {
                // After what it's for, where there's room.
                let last = self.lines.last().map_or(0.0, |l| l.wide * self.cap);
                let (tx, ty) = (x + (28.0 + last).min(w - 66.0), y + h - 32.0);
                d.red(keyed(1110, &[ticked, tx, ty]), |c| c.fill(&tick((tx, ty), (tx + 12.0, ty + 16.0), (tx + 50.0, ty - 25.0), (3.4, 9.0), ticked, 3), &Map::ID, faint(RED, 0.95))).soak(s, 0.0);
            }
        };
        d.stuck(s, keyed(1120 + n, &[x, y, h, ticked]) ^ self.who, (&page, &Map::ID), inside);
        // It's hinged along its top, and stands up off the page: its face, and past upright its back.
        let mid = s.middle();
        let eye = Eye::new([mid.0, mid.1, -640.0], [mid.0, mid.1, 0.0], 0.0, 640.0, mid);
        let turn = -1.98 * open;
        let card = eye.card([x + HANGS.0 * shut, y + HANGS.1 * shut, 0.0], [turn, 0.0, 0.0], 1.0);
        let own = Path::rect(0.0, 0.0, w, h);
        let up = turn.sin().abs();
        for i in 0..3 {
            s.fill(&Path::rect(x + 6.0 + i as f32 * 3.0, y, w, (h * (0.10 + 0.25 * up) * (1.0 - open * 0.55)) * (0.6 + 0.3 * i as f32)), &Map::ID, faint([24, 20, 40], 0.13));
        }
        match leaf {
            Some(leaf) if turn > -PI / 2.0 => s.cut(&own, &leaf, [0.0, 0.0, w, h], &card, How::Over, 1.0),
            _ => {
                let (a, b) = (eye.point(card.place((0.0, 0.0))).map_or((x, y), |p| p.0), eye.point(card.place((0.0, h))).map_or((x, y - h), |p| p.0));
                s.fill(&own, &card, Paint::Along(a, b, &[(0.0, [196, 190, 178]), (0.2, [236, 231, 216]), (1.0, [252, 249, 238])]));
            }
        }
    }
}

// --- Paused -------------------------------------------------------------------------------------------------------------------------------------

/// Dots and boxes, on a sheet out of the back of the book: eight dots by five. He's blue. She takes every box she's offered.
struct Game {
    /// The word over it.
    word: String,
    began: f64,
    /// Every line there'll be, in order, and whether it's hers.
    moves: Vec<(usize, bool)>,
    /// Whether it's been asked for since the last picture, and whether it's on this one already.
    asked: bool,
    drawn: bool,
}

const BOXES: (usize, usize) = (7, 4);
/// How many of the lines there are already when we look.
const ALREADY: usize = 13;

/// The two dots a line's between.
fn dots(line: usize) -> ((usize, usize), (usize, usize)) {
    let level = BOXES.0 * (BOXES.1 + 1);
    if line < level {
        let (x, y) = (line % BOXES.0, line / BOXES.0);
        ((x, y), (x + 1, y))
    } else {
        let (x, y) = ((line - level) % (BOXES.0 + 1), (line - level) / (BOXES.0 + 1));
        ((x, y), (x, y + 1))
    }
}

/// The four lines round a box.
fn round_box(x: usize, y: usize) -> [usize; 4] {
    let level = BOXES.0 * (BOXES.1 + 1);
    [y * BOXES.0 + x, (y + 1) * BOXES.0 + x, level + y * (BOXES.0 + 1) + x, level + y * (BOXES.0 + 1) + x + 1]
}

impl Game {
    /// All of one, played out: for real, but it's her he's playing.
    fn new(word: &str, seed: u32, began: f64) -> Game {
        let many = BOXES.0 * (BOXES.1 + 1) + (BOXES.0 + 1) * BOXES.1;
        let mut on = vec![false; many];
        let mut moves = Vec::with_capacity(many);
        let boxes: Vec<[usize; 4]> = (0..BOXES.1).flat_map(|y| (0..BOXES.0).map(move |x| round_box(x, y))).collect();
        let sides = |on: &[bool], b: &[usize; 4]| b.iter().filter(|l| on[**l]).count();
        let mut hers = false;
        for turn in 0..many as u32 {
            let free: Vec<usize> = (0..many).filter(|l| !on[*l]).collect();
            let any = |from: &[usize]| from.get((chance(seed ^ 0x77, turn) * from.len() as f32) as usize).copied();
            let line = if hers {
                let gift = free.iter().copied().find(|l| boxes.iter().any(|b| b.contains(l) && sides(&on, b) == 3));
                let safe: Vec<usize> = free.iter().copied().filter(|l| boxes.iter().filter(|b| b.contains(l)).all(|b| sides(&on, b) < 2)).collect();
                gift.or_else(|| any(&safe)).or_else(|| any(&free))
            } else {
                any(&free)
            };
            let Some(line) = line else { break };
            on[line] = true;
            moves.push((line, hers));
            // Whoever shuts a box goes again.
            if !boxes.iter().any(|b| b.contains(&line) && sides(&on, b) == 4) {
                hers = !hers;
            }
        }
        Game { word: word.to_string(), began, moves, asked: false, drawn: false }
    }

    /// The sheet they play on, moved by `away` from where it lay.
    fn draw(&self, d: &mut Desk, s: &mut Stage, away: &Map, now: f64) {
        let small = s.small();
        let (wide, tall) = if small { (470.0, 330.0) } else { (500.0, 392.0) };
        let (mx, my) = s.middle();
        let m = Map::shift(-wide / 2.0, -tall / 2.0).then(if small { put(mx + 20.0, my, 1.0, -0.05) } else { put(mx + 30.0, my - 4.0, 1.0, -0.034) });
        let mut edge = torn(&[(0.0, 7.0), (wide * 0.3, 4.0), (wide * 0.62, 9.0), (wide, 5.0)], 2.6, 17);
        edge.extend([(wide, tall), (0.0, tall)]);
        let paper = Path::of(edge).moved(&m);
        shade(s, &Path::rect(0.0, 4.0, wide, tall - 4.0), &m.then(*away), 15.0, 0.62);
        s.fill(&paper, away, PAPER);
        let t = (now - self.began).max(0.0) as f32;
        let n = drawing(t);
        let count = (ALREADY + t as usize).min(self.moves.len());
        let fresh = span(t.fract(), 0.0, 0.22);
        let which = keyed(1200 + n, &[count as f32, (fresh * 4.0).ceil(), self.began as f32]);
        d.stuck(s, which, (&inset(&paper, 1.5), away), |d, s| self.sheet(d, s, (&paper, m), (wide, tall), (count, fresh), n));
    }

    /// All there is on it, on `paper`, with `count` of the lines there and the last of them `fresh` of the way.
    fn sheet(&self, d: &mut Desk, s: &mut Stage, (paper, m): (&Path, Map), (wide, tall): (f32, f32), (count, fresh): (usize, f32), n: u32) {
        s.fill(paper, &Map::ID, Paint::Along(m.at((0.0, 0.0)), m.at((wide, tall)), &[(0.0, [254, 252, 243]), (0.55, PAPER), (1.0, [238, 233, 216])]));
        d.wrote = [0; 2];
        if s.small() {
            // Two bars: it's all there's room for.
            d.blue(1, |c| {
                for x in [130.0, 256.0] {
                    let bar = Path::rect(x, 70.0, 84.0, 200.0);
                    let round = outline(&bar, 14.0, 8.0, 3.0, x as u32);
                    c.fill(&bar, &m, faint(BLUE, 0.62));
                    c.fill(&drawn(&round, n, f32::MAX, 4.0), &m, faint(TWICE, 0.95));
                }
            })
            .soak(s, 0.6);
            return;
        }
        let mut rules = Path::default();
        for i in 0..14 {
            rules = rules.and(Path::rect(0.0, 40.0 + i as f32 * PITCH, wide, 1.0));
        }
        s.fill(&rules, &m, RULE);
        s.fill(&Path::rect(30.0, 6.0, 1.8, tall - 6.0), &m, MARGIN);
        let at = |(x, y): (usize, usize)| (66.0 + x as f32 * 56.0, 122.0 + y as f32 * 56.0);
        let part = |i: usize| if i + 1 == count && count > ALREADY && count < self.moves.len() + 1 { fresh } else { 1.0 };
        let when = |b: &[usize; 4]| {
            let last = b.iter().map(|l| self.moves.iter().position(|v| v.0 == *l).unwrap_or(usize::MAX)).max().unwrap_or(usize::MAX);
            (last < count && (last + 1 < count || part(last) >= 1.0)).then(|| self.moves.get(last).is_some_and(|v| v.1)).map(|hers| (hers, last))
        };
        let boxes: Vec<((usize, usize), (bool, usize))> = (0..BOXES.1).flat_map(|y| (0..BOXES.0).map(move |x| (x, y))).filter_map(|(x, y)| when(&round_box(x, y)).map(|w| ((x, y), w))).collect();
        let (said, cap) = fitted(&HIS, &self.word, 31.0, 14.0, 400.0, 0.04);
        d.blue(1, |c| {
            // The word, gone over three times: it's that sort of a word.
            let mut ink = Path::default();
            for turn in 0..3 {
                let jog = |k: u32| (chance(turn, k) - 0.5) * 2.2;
                Hand { cap, far: 0.8, loose: 1.0, who: 400 }.write(&mut ink, &said, (62.0 + jog(1), 38.0 + jog(2)), n + turn, f32::MAX);
            }
            c.fill(&ink, &m, faint(TWICE, 0.95));
            let mut ink = Path::default();
            for y in 0..=BOXES.1 {
                for x in 0..=BOXES.0 {
                    dot(&mut ink, at((x, y)), 3.0);
                }
            }
            for (i, (line, _)) in self.moves.iter().take(count).enumerate().filter(|(_, v)| !v.1) {
                let (a, b) = dots(*line);
                let one = Stroke::new(vec![at(a), at(b)], 3.0, 500 + *line as u32);
                one.drawn(&mut ink, n, one.long * part(i), 1.1);
            }
            for ((x, y), (hers, _)) in &boxes {
                if !hers {
                    let (px, py) = at((*x, *y));
                    ink = ink.and(drawn(&hatched(&Path::rect(px + 7.0, py + 7.0, 42.0, 42.0), LEAN, 5.6, 2.4, 3.0, 800 + (x + y * 9) as u32 * 40), n, f32::MAX, 0.9));
                }
            }
            c.fill(&ink, &m, faint(BLUE, 0.94));
        })
        .soak(s, 0.8);
        d.red(1, |c| {
            let mut ink = Path::default();
            for (i, (line, _)) in self.moves.iter().take(count).enumerate().filter(|(_, v)| v.1) {
                let (a, b) = dots(*line);
                let (a, b) = (at(a), at(b));
                let k = smooth(part(i));
                laid(&mut ink, &[a, (lerp(a.0, b.0, k), lerp(a.1, b.1, k))], &[4.0, 3.4]);
            }
            for ((x, y), (hers, last)) in &boxes {
                if *hers {
                    let (px, py) = at((*x, *y));
                    ink = ink.and(tick((px + 14.0, py + 28.0), (px + 23.0, py + 41.0), (px + 45.0, py + 9.0), (2.6, 6.6), 1.0, *last as u32));
                }
            }
            c.fill(&ink, &m, faint(RED, 0.95));
        })
        .soak(s, 0.0);
    }
}

impl House for SeeMe {
    fn ident(&self, n: usize) -> Span {
        match n {
            0 => QUESTION,
            1 => FLICK,
            2 => THROUGH,
            _ => KEEP,
        }
    }

    fn lay(&mut self, s: &mut Stage, n: usize, t: f32, air: &Air) {
        let at = t + self.ident(n).before;
        self.next = Some(air.cue.t - f64::from(t));
        self.after = n;
        let d = self.desk(s);
        match n {
            0 => question(d, s, at, air),
            1 => flick(d, s, at, air),
            2 => through_it(d, s, at, air),
            _ => keep(d, s, at, air),
        }
    }

    fn treat(&mut self, s: &mut Stage, air: &Air) {
        let now = air.cue.t;
        if self.seed != Some(air.seed) || now < self.began - 3.0 {
            // Another song: a new book.
            *self = SeeMe { desk: self.desk.take(), margin: self.margin.take(), seed: Some(air.seed), began: now, next: self.next, after: self.after, ..new() };
        }
        if let Some(next) = self.next.filter(|n| *n <= now) {
            if (next - self.began).abs() > 1.0 {
                (self.number, self.worn, self.ringed) = (self.number + 1, None, None);
            }
            (self.began, self.next) = (next, None);
        }
        let since = (now - self.began) as f32;
        let small = s.small();
        let there = 1.0 - smooth(air.bare);
        printed(s, there);
        if !small && there > 0.0 {
            let mut rules = Path::default();
            for i in 0..18 {
                rules = rules.and(Path::rect(PRINTED_FROM, FIRST + i as f32 * PITCH, s.wide(), 1.0));
            }
            s.fill(&rules, &Map::ID, faint(RULE, 0.13 * there));
            if air.bare <= 0.0 {
                self.improve(s, since, air);
            }
        }
        if !small && there >= 1.0 {
            // What's been opened stays a little open.
            if let Some(d) = self.fact.take_if(|d| (now - d.seen).abs() > 0.1) {
                if self.doors.len() >= 4 {
                    self.doors.remove(0);
                }
                self.doors.push(d.at);
            }
            let open = self.fact.as_ref().map(|d| d.at);
            for at in self.doors.iter().copied().filter(|at| Some(*at) != open) {
                hung(s, at);
            }
        }
        self.margin(s, since, air);
        if !small && there > 0.0 {
            self.figure(s, 1.0 - there);
        }
        if small {
            dog_ear(s, 118.0 * there + 16.0 * air.cue.kick, air.cue.loud, 0, false);
        }
        // And what's left of the last one, if it didn't drop.
        if self.after == 2 && !small && self.number > 0 && stays(air) && since > THROUGH.after {
            scrap(self.desk(s), s, 60.0, off(air.bare), small);
        }
        self.desk(s).warm(s, air);
        // Paused, it's laid on the page here, since only the next picture tells whether the song's gone on: and then it's flicked away.
        if let Some(mut game) = self.game.take() {
            if std::mem::take(&mut game.asked) {
                self.played = None;
                game.draw(self.desk(s), s, &Map::ID, now);
                game.drawn = true;
                self.game = Some(game);
                return;
            }
            let from = *self.played.get_or_insert(now);
            let t = (now - from) as f32;
            if (0.0..0.27).contains(&t) {
                let k = off(span(t, 0.0, 0.27));
                let m = Map::turn(-0.9 * k).about((60.0, 420.0)).then(Map::shift(-720.0 * k, -260.0 * k));
                game.drawn = false;
                game.draw(self.desk(s), s, &m, from);
                self.game = Some(game);
            } else {
                self.played = None;
            }
        }
    }

    fn credits(&mut self, s: &mut Stage, lines: &Lines, t: f32, left: f32, air: &Air) {
        label(self.desk(s), s, lines, t, left, air.cue.t.rem_euclid(64.0) as f32);
    }

    fn fact(&mut self, s: &mut Stage, text: &str, t: f32, left: f32, air: &Air) {
        let door = match self.fact.take() {
            Some(d) if d.text == text => Door { seen: air.cue.t, ..d },
            _ => Door::new(text, air.cue.t, s, air),
        };
        door.draw(self.desk(s), s, t, left, air.cue.t.rem_euclid(64.0) as f32);
        self.fact = Some(door);
    }

    fn bug(&mut self, s: &mut Stage, much: f32, air: &Air) {
        let big = (120.0 + 5.0 * air.cue.kick) * out(much);
        dog_ear(s, big, air.cue.loud, drawing(air.cue.t.rem_euclid(64.0) as f32), much > 0.6);
    }

    fn paused(&mut self, s: &mut Stage, text: &str, air: &Air) {
        let now = air.cue.t;
        self.played = None;
        // A game's over a minute; and then there's another.
        let mut game = self.game.take().filter(|g| g.word == text && (g.began..g.began + 62.0).contains(&now)).unwrap_or_else(|| Game::new(text, air.seed ^ (now.max(0.0) as u32 / 7), now));
        if !std::mem::take(&mut game.drawn) {
            game.draw(self.desk(s), s, &Map::ID, now);
        }
        game.asked = true;
        self.game = Some(game);
    }

    fn mark(&self) -> Mark {
        Mark { ink: BLUE, paper: PAPER, cast: &HIS }
    }
}
