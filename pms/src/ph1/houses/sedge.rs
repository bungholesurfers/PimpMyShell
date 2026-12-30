//! Sedge & Scraps: Wilmot Sedge's black paper, cut out. The three scraps left when pH1's been cut (the drop out of the p's eye, two blocks out of
//! the H) make a mouse, and the line that did the cutting is its tail.
//!
//! Black paper on chalk, and nothing else, but for the paper's lining, which is persimmon and only shows where some's folded, and for what's
//! lit. No curves, only cuts. A beat's twelve frames, split eight and four, or as near as the song's own come to that. A move takes four, is
//! quickest as it goes, and stops dead. Paper slides, turns and folds; it never stretches, fades, glows, blurs or bounces. Half of any picture
//! stands still. The mouse faces left, and leaves by the left.

use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::rc::Rc;

use super::super::house::{Air, House, Lines, Mark, Span};
use super::super::look;
use crate::feed::fonts::{Cast, Cut, NORMAL};
use crate::feed::motion::ease::{chance, lerp};
use crate::feed::motion::ink::{Path, Place, put};
use crate::feed::motion::letters::word;
use crate::feed::motion::sheet::clouds;
use crate::feed::motion::{Stage, faint};
use crate::feed::pic::Rgb;
use crate::feed::shape::{Map, P};
use crate::lang::ph1 as t;

const BLACK: Rgb = [23, 19, 15];
const CHALK: Rgb = [239, 232, 216];
const LINING: Rgb = [217, 72, 43];
/// The black's own edge, which the lamp's on.
const EDGE: Rgb = [84, 74, 62];
/// What's in the middle of it, where it's cut and there's a video behind.
const RIM: Rgb = [214, 206, 188];

/// His letters: what a sign's painted in, gone round with the knife.
static CUT: Cast = Cast { role: "Sedge & Scraps' letters", cuts: &[Cut::new("Trebuchet MS", 700, NORMAL), Cut::new("Segoe UI", 700, NORMAL), Cut::new("Arial", 700, NORMAL)], track: 0.0 };

/// The name, where it's cut: how tall its capitals are, and where they begin, across and down.
const CAP: f32 = 200.0;
const LEFT: f32 = 98.0;
const TOP: f32 = 104.0;
/// The floor, which there's no line for: what falls stops there.
const FLOOR: f32 = 440.0;

// --- What's cut ---------------------------------------------------------------------------------------------------------------------------

fn flat(points: &[P]) -> Path {
    Path::of(points.to_vec())
}

/// `path` with `hole` cut out of it.
fn less(path: &Path, hole: &Path) -> Path {
    let mut out = path.clone();
    out.runs.extend(hole.runs.iter().map(|r| r.iter().rev().copied().collect()));
    out
}

/// The name in facets, by hand: in the logo's own units, a capital 1 tall. And what's left over.
struct Cuts {
    /// The p before its eye's out, and with it.
    blind: Path,
    p: Path,
    /// The H: a block, then without its top notch, without the one below, and without both.
    h: [Path; 4],
    one: Path,
    drop: Path,
    /// The H's two notches, as what came out of them.
    notch: [Path; 2],
}

impl Cuts {
    fn new() -> Cuts {
        let blind = flat(&[(0.0, 0.24), (0.43, 0.236), (0.60, 0.285), (0.735, 0.405), (0.793, 0.57), (0.778, 0.735), (0.685, 0.885), (0.54, 0.98), (0.40, 1.002), (0.30, 1.0), (0.302, 1.36), (0.002, 1.356)]);
        let drop = flat(&[(0.46, 0.35), (0.53, 0.475), (0.59, 0.60), (0.595, 0.69), (0.555, 0.77), (0.475, 0.808), (0.39, 0.79), (0.332, 0.725), (0.325, 0.62), (0.385, 0.49)]);
        let (upper, lower) = ([(1.158, 0.001), (1.162, 0.35), (1.350, 0.352), (1.352, -0.001)], [(1.350, 1.0), (1.353, 0.63), (1.158, 0.632), (1.16, 0.999)]);
        let h = [(false, false), (true, false), (false, true), (true, true)].map(|(u, l)| {
            let run = [(0.86, 0.004)].into_iter().chain(upper.into_iter().filter(|_| u)).chain([(1.65, -0.003), (1.648, 1.001)]).chain(lower.into_iter().filter(|_| l)).chain([(0.858, 0.998)]);
            Path::of(run.collect())
        });
        let notch = [flat(&upper), flat(&lower)];
        let one = flat(&[(1.722, 0.372), (1.72, 0.248), (1.932, 0.0), (2.22, 0.002), (2.222, 1.0), (1.922, 0.998), (1.92, 0.37)]);
        Cuts { p: less(&blind, &drop), blind, h, one, drop, notch }
    }
}

/// `path`'s curves cut straight, none of it more than `near` from where it was.
fn faceted(path: &Path, near: f32) -> Path {
    fn thin(run: &[P], near: f32, out: &mut Vec<P>) {
        // The furthest from straight between its ends: a corner there, and the same again on both sides of it.
        let (Some(a), Some(b)) = (run.first(), run.last()) else { return };
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let l = dx.hypot(dy);
        let off = |p: &P| if l < 1e-6 { (p.0 - a.0).hypot(p.1 - a.1) } else { ((p.0 - a.0) * dy - (p.1 - a.1) * dx).abs() / l };
        let worst = run.iter().enumerate().map(|(i, p)| (i, off(p))).fold((0, 0.0f32), |w, n| if n.1 > w.1 { n } else { w });
        if worst.1 > near && worst.0 > 0 && worst.0 + 1 < run.len() {
            thin(&run[..=worst.0], near, out);
            thin(&run[worst.0..], near, out);
        } else {
            out.push(*a);
        }
    }
    let runs = path.runs.iter().map(|run| {
        let Some(first) = run.first() else { return Vec::new() };
        // It goes round, so it's done in two halves: from where it begins to what's furthest from that, and back.
        let far = run.iter().enumerate().map(|(i, p)| (i, (p.0 - first.0).hypot(p.1 - first.1))).fold((0, 0.0f32), |w, n| if n.1 > w.1 { n } else { w }).0;
        let mut out = Vec::new();
        thin(&run[..=far], near, &mut out);
        let back: Vec<P> = run[far..].iter().chain([first]).copied().collect();
        thin(&back, near, &mut out);
        out
    });
    Path { runs: runs.collect() }
}

/// As much of `path` as is on the near side of a line through `at`, square to `n`: where it's less than 0 along it.
fn halved(path: &Path, at: P, n: P) -> Path {
    let off = |p: P| (p.0 - at.0) * n.0 + (p.1 - at.1) * n.1;
    let runs = path.runs.iter().map(|run| {
        let mut out = Vec::with_capacity(run.len() + 4);
        for i in 0..run.len() {
            let (a, b) = (run[i], run[(i + 1) % run.len()]);
            let (da, db) = (off(a), off(b));
            if da <= 0.0 {
                out.push(a);
            }
            if (da < 0.0 && db > 0.0) || (da > 0.0 && db < 0.0) {
                let k = da / (da - db);
                out.push((lerp(a.0, b.0, k), lerp(a.1, b.1, k)));
            }
        }
        out
    });
    Path { runs: runs.filter(|r| r.len() > 2).collect() }
}

// --- Paper --------------------------------------------------------------------------------------------------------------------------------

/// Which paper: its face's color, or its back.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Stock {
    Black,
    Chalk,
    Lining,
}

impl Stock {
    fn color(self) -> Rgb {
        match self {
            Stock::Black => BLACK,
            Stock::Chalk => CHALK,
            Stock::Lining => LINING,
        }
    }
}

/// How much of his paper there is before it's the same again, in units: a whole number of the clouds' own size each way, which is 128 here, for
/// that not to show.
const SHEET: (usize, usize) = (384, 256);

/// A sheet of paper as it looks: the picture's own pixels, blue first, to be copied from.
struct Sheet {
    w: usize,
    h: usize,
    px: Vec<[u8; 4]>,
}

/// His paper as it is close to, fibres and all; and his table, which has a lamp over the top left of it.
struct Papers {
    black: Sheet,
    chalk: Sheet,
    lining: Sheet,
    table: Sheet,
}

impl Papers {
    fn new() -> Papers {
        let (w, h) = SHEET;
        let made = |stock: Stock| {
            let who = stock as u32;
            let mut fibre = vec![0.0f32; w * h];
            for n in 0..680u32 {
                let of = |k: u32| chance(n + 7919 * who, k);
                let (mut x, mut y, a, turn) = (of(1) * w as f32, of(2) * h as f32, of(3) * TAU, (of(7) - 0.5) * 0.12);
                let (long, light) = (6.0 + 26.0 * of(4) * of(4), if of(5) < 0.5 { -1.0 } else { 1.0 } * (0.25 + 0.75 * of(6)));
                for i in 0..long as usize {
                    let (sin, cos) = (a + turn * i as f32).sin_cos();
                    (x, y) = (x + cos, y + sin);
                    let at = (y.rem_euclid(h as f32) as usize).min(h - 1) * w + (x.rem_euclid(w as f32) as usize).min(w - 1);
                    fibre[at] += light;
                }
            }
            let c = stock.color().map(f32::from);
            let (rough, hair) = match stock {
                Stock::Black => (5.0, 5.5),
                Stock::Chalk => (6.0, 4.0),
                Stock::Lining => (11.0, 7.0),
            };
            let of = |(i, fibre): (usize, &f32)| {
                let (x, y) = (i % w, i / w);
                let grain = (chance(x as u32 + 811 * who, y as u32) - 0.5) * 0.9 + (clouds()[((y * 2) & 255) * 256 + ((x * 2) & 255)] - 0.5) * 1.1;
                let v = grain * rough + fibre.clamp(-1.4, 1.4) * hair;
                // Nothing's darker than the black, so only the lighter ones of its fibres show.
                let v = if stock == Stock::Black { v.max(-1.5) } else { v };
                let [r, g, b] = c.map(|c| (c + v).clamp(0.0, 255.0) as u8);
                [b, g, r, 255]
            };
            Sheet { w, h, px: fibre.iter().enumerate().map(of).collect() }
        };
        let chalk = made(Stock::Chalk);
        let lamp = |i: usize| {
            let (x, y) = (i % 640, i / 640);
            let (dx, dy) = ((x as f32 - 150.0) / 640.0, (y as f32 - 90.0) / 480.0);
            let k = 1.012 - 0.075 * (dx * dx + dy * dy);
            let [b, g, r, _] = chalk.px.get(y % h * w + x % w).copied().unwrap_or_default().map(|v| (f32::from(v) * k).min(255.0) as u8);
            [b, g, r, 255]
        };
        let table = Sheet { w: 640, h: 480, px: (0..640 * 480).map(lamp).collect() };
        Papers { black: made(Stock::Black), lining: made(Stock::Lining), chalk, table }
    }

    fn of(&self, stock: Stock) -> &Sheet {
        match stock {
            Stock::Black => &self.black,
            Stock::Chalk => &self.chalk,
            Stock::Lining => &self.lining,
        }
    }
}

/// How far down and to the right of it a piece's shadow is, lying still, and while it's moving.
const LIES: f32 = 3.0;
const FLIES: f32 = 9.0;

/// What a sheet of his looks like, over all of `path` there is but its very edge, which has its color already: the sheet's corner's at `from`.
/// The picture's pixels are units here, and it's so much of a picture that it's copied rather than drawn.
fn fibres(s: &mut Stage, sheet: &Sheet, path: &Path, from: P) {
    let (w, h) = (s.w, s.h);
    if sheet.w == 0 || sheet.h == 0 || (s.k - 1.0).abs() > 0.01 {
        return;
    }
    let edges: Vec<(P, P, i32)> = path.runs.iter().flat_map(|run| run.iter().zip(run.iter().cycle().skip(1))).map(|(a, b)| if a.1 <= b.1 { (*a, *b, 1) } else { (*b, *a, -1) }).collect();
    let [_, top, _, low] = path.bounds();
    let (from_x, from_y) = (from.0.round() as i64, from.1.round() as i64);
    let px = s.pixels_mut().as_chunks_mut::<4>().0;
    let mut crossed: Vec<(i64, i64, i32)> = Vec::with_capacity(16);
    for y in top.clamp(0.0, h as f32) as usize..low.ceil().clamp(0.0, h as f32) as usize {
        let (up, down) = (y as f32, y as f32 + 1.0);
        crossed.clear();
        for (a, b, way) in &edges {
            if b.1 <= up || a.1 >= down {
                continue;
            }
            let at = |y: f32| a.0 + (b.0 - a.0) * ((y - a.1) / (b.1 - a.1).max(1e-6)).clamp(0.0, 1.0);
            let (p, q) = (at(up), at(down));
            let mid = up + 0.5;
            crossed.push((p.min(q).floor() as i64, p.max(q).ceil() as i64, if a.1 <= mid && b.1 > mid { *way } else { 0 }));
        }
        crossed.sort_unstable();
        // Between one edge and the next it's all paper, or none of it is.
        let (mut round, mut end) = (0, 0i64);
        let row = &mut px[y * w..(y + 1) * w];
        let line = (y as i64 - from_y).rem_euclid(sheet.h as i64) as usize * sheet.w;
        for (l, r, way) in &crossed {
            if round != 0 {
                let (mut x, to) = (end.max(0), (*l).min(w as i64));
                while x < to {
                    let u = (x - from_x).rem_euclid(sheet.w as i64) as usize;
                    let n = ((to - x) as usize).min(sheet.w - u);
                    row[x as usize..x as usize + n].copy_from_slice(&sheet.px[line + u..line + u + n]);
                    x += n as i64;
                }
            }
            round += way;
            end = end.max(*r);
        }
    }
}

/// What of `path` is in the picture's own box.
fn within(path: &Path) -> Path {
    let path = halved(&halved(path, (0.0, 0.0), (-1.0, 0.0)), (640.0, 0.0), (1.0, 0.0));
    halved(&halved(&path, (0.0, 0.0), (0.0, -1.0)), (0.0, 480.0), (0.0, 1.0))
}

/// Where he works: the picture, the paper if it's near enough to see it's paper, and how near. `at` is the place that's in the middle of the
/// picture, and `near` how many units of the picture one of the table's is.
struct Desk<'a> {
    s: &'a mut Stage,
    papers: Option<&'a Papers>,
    near: f32,
    at: P,
    /// Whether his black's edges can be seen: they can't be in the dark.
    edged: bool,
}

impl Desk<'_> {
    /// Where on the picture a place on the table is.
    fn on(&self, at: At) -> At {
        let (mx, my) = (320.0, 240.0);
        At(mx + (at.0 - self.at.0) * self.near, my + (at.1 - self.at.1) * self.near, at.2)
    }

    /// A piece put down: `path` in the logo's units, its own origin at `at` on the table; `lift` is how far off what's under it it is.
    fn lay(&mut self, stock: Stock, path: &Path, at: At, lift: f32) {
        let path = path.moved(&Map::scale(CAP * self.near, CAP * self.near));
        let m = self.on(at).map();
        self.shade(&path, &m, lift * self.near);
        self.edge(&path, &m);
        self.face(stock, &path, &m);
    }

    /// The lamp on the edge of it, where it's cut: what tells one black piece from another under it.
    fn edge(&mut self, path: &Path, m: &impl Place) {
        if self.edged && self.papers.is_some() {
            self.s.fill(&path.moved(m), &Map::shift(-0.8, -0.9), EDGE);
        }
    }

    /// The same, in the picture's own units, and put there by `m`.
    fn lay_flat(&mut self, stock: Stock, path: &Path, m: &impl Place, lift: f32) {
        self.shade(path, m, lift);
        if stock == Stock::Black {
            self.edge(path, m);
        }
        self.face(stock, path, m);
    }

    /// As much of the table as `path` is, where it is; or, by `m`, gone somewhere else.
    fn cloth(&mut self, path: &Path, m: &impl Place) {
        let path = within(path).moved(m);
        self.s.fill(&path, &Map::ID, CHALK);
        if let Some(p) = self.papers {
            fibres(self.s, &p.table, &path, m.at((0.0, 0.0)));
        }
    }

    fn shade(&mut self, path: &Path, m: &impl Place, lift: f32) {
        if lift * self.s.k > 0.7 {
            self.s.fill(&path.moved(m), &Map::shift(lift, lift * 1.15), faint(BLACK, 0.3));
        }
    }

    /// `path`, in the picture's units and put there by `m`, in paper.
    fn face(&mut self, stock: Stock, path: &Path, m: &impl Place) {
        let path = path.moved(m);
        self.s.fill(&path, &Map::ID, stock.color());
        if let Some(papers) = self.papers {
            // Where on the sheet it was cut from: not all of them from its corner. It keeps to that wherever it goes.
            let n = path.runs.first().map_or(0, Vec::len) as f32;
            let (x, y) = m.at((0.0, 0.0));
            fibres(self.s, papers.of(stock), &path, (x - n * 47.0, y - n * 23.0));
        }
    }

    /// The whole picture chalk: his table.
    fn table(&mut self) {
        match self.papers {
            Some(p) if self.s.pixels().len() == p.table.px.len() * 4 => self.s.pixels_mut().copy_from_slice(p.table.px.as_flattened()),
            _ => self.s.ground(CHALK),
        }
    }
}

// --- Swing --------------------------------------------------------------------------------------------------------------------------------

/// How long a move takes, in frames.
const MOVE: f32 = 4.0;

/// How far along a move is, `f` frames after it began: quickest at first, and then it stops.
fn go(f: f32) -> f32 {
    let k = (f / MOVE).clamp(0.0, 1.0);
    k * (1.45 - 0.45 * k)
}

/// Where a piece is: its own origin, and how it's turned.
#[derive(Clone, Copy, Debug, PartialEq)]
struct At(f32, f32, f32);

impl At {
    fn to(self, next: At, k: f32) -> At {
        At(lerp(self.0, next.0, k), lerp(self.1, next.1, k), lerp(self.2, next.2, k))
    }

    fn map(self) -> Map {
        put(self.0, self.1, 1.0, self.2)
    }
}

/// Where it is at `f`, and how high: from `first`, by each of `then` in turn, each a frame and where it goes from that on.
fn moved(f: f32, first: At, then: &[(f32, At)]) -> (At, f32) {
    let mut at = first;
    for (from, next) in then {
        if f < *from {
            break;
        }
        if f < from + MOVE {
            return (at.to(*next, go(f - from)), FLIES);
        }
        at = *next;
    }
    (at, LIES)
}

/// How many frames a beat of his is for this song: twelve, or as near it as the song's own, doubled or halved, comes.
fn swing(air: &Air) -> f32 {
    let mut b = (air.beat * 30.0).clamp(4.0, 60.0);
    while b > 16.97 {
        b /= 2.0;
    }
    while b < 8.49 {
        b *= 2.0;
    }
    b.clamp(11.0, 13.0)
}

// --- The mouse ----------------------------------------------------------------------------------------------------------------------------

/// Where on the drop it lies when it's down, in the logo's units: its own origin.
const BELLY: P = (0.325, 0.62);
/// A block out of the H: how wide it is, how tall each was, and how far up it's folded. Not quite halfway: he doesn't measure.
const EAR: f32 = 0.192;
const TALL: [f32; 2] = [0.351, 0.369];
const CREASE: f32 = 0.53;
/// Where each stood in the H, by the middle of its foot.
const STOOD: [P; 2] = [(1.256, 0.351), (1.2555, 1.0)];
/// Where each stands on the mouse's back, from where it lies, on the level.
const BACK: [P; 2] = [(-0.015, -0.178), (0.105, -0.170)];

/// How the mouse holds itself.
#[derive(Clone, Copy, Debug)]
struct Pose {
    /// Its nose, down from level.
    nose: f32,
    /// Each ear: how it's turned, and how far it's folded, 0 stood up straight to 1 flat.
    ears: [(f32, f32); 2],
    /// How open its eye is.
    eye: f32,
    /// How long its tail is, and how far up it's bent, in the logo's units.
    tail: f32,
    bend: f32,
}

const SITS: Pose = Pose { nose: 0.10, ears: [(-0.24, 0.90), (0.20, 0.84)], eye: 1.0, tail: 0.6, bend: 0.2 };

impl Pose {
    /// Where its body is, lying at `at`, and each of its ears, on the table.
    fn body(&self, at: P) -> At {
        At(at.0, at.1, -self.nose - FRAC_PI_2)
    }

    fn ear(&self, at: P, i: usize) -> At {
        let (x, y) = put(at.0, at.1, CAP, -self.nose).at(BACK[i]);
        At(x, y, self.ears[i].0 - self.nose)
    }

    /// The end of its nose.
    fn mouth(&self, at: P) -> P {
        self.body(at).map().at(((0.46 - BELLY.0) * CAP, (0.35 - BELLY.1) * CAP))
    }
}

/// What the three of them are first, before they're a mouse: the drop by its middle and how it's turned, from where the mouse'll be, and each
/// block the same, in the logo's units.
const FIRST: [[At; 3]; 5] = [
    // A rabbit, which it needn't have been folded any more for.
    [At(-0.05, -0.14, -1.44), At(-0.15, -0.39, -0.22), At(0.06, -0.38, 0.34)],
    // A fish.
    [At(-0.10, -0.30, -1.57), At(0.21, -0.41, 0.80), At(0.21, -0.18, 2.36)],
    // A hen.
    [At(-0.08, -0.17, -1.22), At(0.17, -0.36, 0.62), At(0.23, -0.22, 1.10)],
    // A goose.
    [At(0.08, -0.14, 1.36), At(-0.13, -0.32, 0.0), At(-0.22, -0.53, 1.57)],
    // A moth.
    [At(0.0, -0.36, 0.0), At(-0.23, -0.40, -0.95), At(0.23, -0.40, 0.95)],
];

const GOOSE: usize = 3;

/// One of them, `n` of the three, on the table: the mouse is to be at `at`.
fn first(which: usize, n: usize, at: P) -> At {
    let At(x, y, turn) = FIRST[which % FIRST.len()][n];
    // From its middle to its own origin.
    let from = if n == 0 { (BELLY.0 - 0.46, 0.0) } else { (0.0, TALL[(n - 1) & 1] / 2.0) };
    let (x, y) = put(at.0 + x * CAP, at.1 + y * CAP, CAP, turn).at(from);
    At(x, y, turn)
}

impl Desk<'_> {
    /// The table with its bottom right corner taken to `corner` in the picture, folded over on itself, and what's lying on it: past the crease
    /// there's whatever's under it all.
    fn peel(&mut self, letters: &[&Path; 3], corner: P) {
        let [l, t, r, b] = CLOTH;
        let (dx, dy) = (r - corner.0, b - corner.1);
        let long = dx.hypot(dy).max(1.0);
        let n = (dx / long, dy / long);
        let mid = ((r + corner.0) / 2.0, (b + corner.1) / 2.0);
        let all = flat(&[(l, t), (r, t), (r, b), (l, b)]);
        let lies = halved(&all, mid, n);
        self.shade(&lies, &Map::ID, FLIES);
        self.cloth(&lies, &Map::ID);
        let k = CAP * self.near;
        let name = self.on(At(LEFT, TOP, 0.0));
        for path in letters {
            let path = halved(&path.moved(&put(name.0, name.1, k, 0.0)), mid, n);
            self.s.fill(&halved(&path.moved(&Map::shift(LIES * self.near, LIES * 1.15 * self.near)), mid, n), &Map::ID, faint(BLACK, 0.3));
            self.edge(&path, &Map::ID);
            self.face(Stock::Black, &path, &Map::ID);
        }
        // What's folded over: the rest of it, seen from behind, as far this side of the crease as it was that side.
        let off = mid.0 * n.0 + mid.1 * n.1;
        let back = Map([1.0 - 2.0 * n.0 * n.0, -2.0 * n.0 * n.1, 2.0 * off * n.0, -2.0 * n.0 * n.1, 1.0 - 2.0 * n.1 * n.1, 2.0 * off * n.1]);
        let flap = halved(&all, mid, (-n.0, -n.1));
        self.shade(&flap, &back, FLIES);
        self.face(Stock::Lining, &flap, &back);
    }

    /// All of the mouse, lying at `at`.
    fn mouse(&mut self, cuts: &Cuts, at: P, pose: &Pose, lift: f32) {
        self.tail(at, pose, 0.0, lift);
        for i in [1, 0] {
            if i == 0 {
                self.drop(cuts, pose.body(at), pose.eye, lift);
            }
            self.block(cuts, i, pose.ear(at, i), pose.ears[i].1, lift);
        }
    }

    /// The line, behind it: `off` how far there still is to its place.
    fn tail(&mut self, at: P, pose: &Pose, off: f32, lift: f32) {
        if pose.tail <= 0.0 {
            return;
        }
        let m = self.on(At(at.0, at.1, -pose.nose * 0.3)).map();
        let k = CAP * self.near;
        let (x, y) = (0.15 + off, -0.10);
        let line = [(x, y), (x + pose.tail * 0.55, y - 0.01), (x + pose.tail, y - pose.bend)].map(|p| (p.0 * k, p.1 * k));
        let path = Path::ribbon(&line, |_| (3.0 * self.near).max(1.5 / self.s.k));
        self.shade(&path, &m, lift * self.near * 0.7);
        self.s.fill(&path, &m, BLACK);
    }

    /// The drop, by its belly, with an eye in it as open as `eye`: a nick, which takes nothing out of it.
    fn drop(&mut self, cuts: &Cuts, at: At, eye: f32, lift: f32) {
        let k = CAP * self.near;
        let whole = cuts.drop.moved(&Map::shift(-BELLY.0, -BELLY.1).then(Map::scale(k, k)));
        let m = self.on(at).map();
        if eye <= 0.0 {
            self.lay_flat(Stock::Black, &whole, &m, lift * self.near);
            return;
        }
        // Its own shadow would dull the eye, so there's as much of a hole in that.
        let (whole, lift) = (whole.moved(&m), lift * self.near);
        let nick = flat(&[(0.450, 0.440), (0.492, 0.490), (0.480 - 0.026 * eye, 0.501 + 0.015 * eye)]).moved(&Map::shift(-BELLY.0, -BELLY.1).then(Map::scale(k, k))).moved(&m);
        self.shade(&less(&whole, &nick.moved(&Map::shift(-lift, -lift * 1.15))), &Map::ID, lift);
        let path = less(&whole, &nick);
        self.edge(&path, &Map::ID);
        self.face(Stock::Black, &path, &Map::ID);
    }

    /// One of the H's blocks stood at `at`, its top half folded down towards us by `fold`: 1 is flat.
    fn block(&mut self, cuts: &Cuts, which: usize, at: At, fold: f32, lift: f32) {
        if fold <= 0.0 {
            let (x, y) = STOOD[which];
            self.lay(Stock::Black, &cuts.notch[which].moved(&Map::shift(-x, -y)), at, lift);
            return;
        }
        let k = CAP * self.near;
        let (w, tall) = (EAR * k / 2.0, TALL[which] * k);
        let crease = tall * CREASE;
        let a = fold.min(1.0) * PI;
        // Nearer us as it comes over, and so bigger.
        let to = |x: f32, up: f32| {
            let k = 1.0 / (1.0 - up * a.sin() / (tall * 5.0));
            (x * k, -crease - up * a.cos() * k)
        };
        let (low, top) = (flat(&[(-w, 0.0), (w, 0.0), (w * 1.01, -crease), (-w, -crease)]), tall - crease);
        let flap = flat(&[to(-w, 0.0), to(-w, top), to(w, top), to(w, 0.0)]);
        let m = self.on(at).map();
        self.shade(&low, &m, lift * self.near);
        if a < FRAC_PI_2 {
            self.shade(&flap, &m, lift * self.near);
        }
        self.edge(&low, &m);
        self.face(Stock::Black, &low, &m);
        if a.cos().abs() > 0.02 {
            self.face(if a.cos() > 0.0 { Stock::Black } else { Stock::Lining }, &flap, &m);
            // It's turned from the lamp as it comes over, and has all of the light on it once it's down.
            let dim = 0.5 * a.sin().powi(2);
            if dim > 0.03 && self.papers.is_some() {
                self.s.fill(&flap, &m, faint(BLACK, dim));
            }
        }
    }
}

// --- The house ----------------------------------------------------------------------------------------------------------------------------

pub(in super::super) struct Sedge {
    cuts: Cuts,
    papers: Option<Papers>,
    crop: Crop,
    drawer: Drawer,
    fact: Option<Shelf>,
    /// The mark in the corner, as it was last asked for: a hole in the picture has it too.
    much: f32,
}

pub(in super::super) fn new() -> Sedge {
    Sedge { cuts: Cuts::new(), papers: None, crop: Crop::default(), drawer: Drawer::default(), fact: None, much: 0.0 }
}

/// How high up a fact is: where it was, where it's gone from there, and when it went (seconds since it began to come).
#[derive(Clone, Copy)]
struct Shelf {
    was: f32,
    now: f32,
    went: f32,
}

/// What crops the video: which eight bars it's in, and when the piece that's changed since began to (the cue's clock).
#[derive(Default)]
struct Crop {
    turn: Option<u32>,
    began: Option<f64>,
    seen: f64,
}

/// Where the sheet his table's covered with goes to, past the picture's edges, and so where its corner is.
const CLOTH: [f32; 4] = [-40.0, -40.0, 668.0, 500.0];

impl Sedge {
    /// Everything to work with, and the picture to work on.
    fn desk<'a>(&'a mut self, s: &'a mut Stage) -> (Desk<'a>, &'a Cuts) {
        // On a set there's no telling it's paper.
        let papers = if s.small() { None } else { Some(&*self.papers.get_or_insert_with(Papers::new)) };
        (Desk { s, papers, near: 1.0, at: (320.0, 240.0), edged: true }, &self.cuts)
    }

    // --- Scraps -----------------------------------------------------------------------------------------------------------------------------

    fn scraps(&mut self, s: &mut Stage, f: f32, air: &Air) {
        let small = s.small();
        let (mut d, cuts) = self.desk(s);
        let side = (air.chance(1) * 4.0) as usize;
        if f < -MOVE {
            // Over it comes, and it's not quite square.
            let k = go(f + 8.0);
            let sheet = over(side);
            let (dx, dy) = from_side(side);
            let m = Map::shift(dx * (1.0 - k) * 760.0, dy * (1.0 - k) * 600.0);
            d.shade(&sheet, &m, FLIES);
            d.face(Stock::Black, &sheet, &m);
            return;
        }
        let lumps = [&cuts.blind, &cuts.h[0], &cuts.one];
        if f < 8.0 {
            d.face(Stock::Black, &over(side), &Map::ID);
            for (i, lump) in lumps.into_iter().enumerate() {
                let k = go((f + 4.0 - 4.0 * i as f32) * MOVE / 3.7);
                if let Some(line) = lump.runs.first().and_then(|r| round(r, k)) {
                    let wide = if small { 8.0 } else { 2.6 } / CAP;
                    let line = Path::ribbon(&line, |_| wide);
                    d.s.fill(&line, &put(LEFT, TOP, CAP, 0.0), CHALK);
                }
            }
            return;
        }
        // One time in twelve it's a rabbit, and stays one.
        let rabbit = air.chance(4) < 1.0 / 12.0;
        let which = if rabbit { 0 } else { (air.chance(5) * FIRST.len() as f32) as usize };
        let x = 274.0 + 40.0 * air.chance(3);
        if (NEAR..BACK_OFF).contains(&f) {
            // As near as the camera goes: it's cut to, and cut back from.
            (d.near, d.at) = if small { (3.2, (x + 4.0, 368.0)) } else { (2.8, (x + 8.0, 367.0)) };
        }
        let falls: [f32; 3] = [[12.0, 20.0, 24.0], [12.0, 24.0, 20.0], [20.0, 12.0, 24.0], [24.0, 12.0, 20.0]][(air.chance(2) * 4.0) as usize & 3];
        let name = At(LEFT, TOP, 0.0);
        let p = if f < falls[0] { &cuts.blind } else { &cuts.p };
        let h = &cuts.h[usize::from(f >= falls[1]) + 2 * usize::from(f >= falls[2])];
        let letters = [p, h, &cuts.one];
        if f >= CORNER {
            leaves(&mut d, cuts, &letters, f, (x, FLOOR), rabbit);
            return;
        }
        d.table();
        for path in letters {
            d.lay(Stock::Black, path, name, LIES);
        }
        // Once it's all there it looks up at what it was cut out of, or it only sits.
        let nose = if air.chance(6) < 0.6 { 0.34 * (go(f - 72.0) - go(f - 78.0)) } else { 0.0 };
        let sits = Pose { nose: SITS.nose - nose, ..SITS };
        // The three of them: where each was, where it falls to, and where it goes from there.
        let at = (x, FLOOR);
        let was = |i: usize| {
            let (x, y) = if i == 0 { BELLY } else { STOOD[i - 1] };
            At(LEFT + x * CAP, TOP + y * CAP, 0.0)
        };
        let lower = usize::from(falls[2] < falls[1]);
        let fallen = |i: usize| match i {
            0 => At(was(0).0, FLOOR - (0.808 - BELLY.1) * CAP, 0.02),
            _ if i - 1 == lower => At(was(1).0 - TALL[i - 1] * CAP / 2.0, FLOOR - EAR * CAP * 0.5, FRAC_PI_2),
            _ => At(was(1).0 - TALL[i - 1] * CAP / 2.0 + 7.0, FLOOR - EAR * CAP * 1.5, FRAC_PI_2 * 0.98),
        };
        let folds = if rabbit { [999.0; 2] } else { [48.0, 52.0] };
        let (drop, up) = moved(f, was(0), &[(falls[0], fallen(0)), (NEAR, first(which, 0, at)), (folds[0], sits.body(at))]);
        let blocks = [0, 1].map(|i| moved(f, was(i + 1), &[(falls[i + 1], fallen(i + 1)), (NEAR, first(which, i + 1, at)), (folds[i], sits.ear(at, i))]));
        let fold = |i: usize| go(f - folds[i]) * SITS.ears[i].1;
        if f >= BACK_OFF {
            // It isn't the rabbit's, and goes back where it came from.
            let off = 1.0 - go(f - BACK_OFF) + if rabbit { go(f - 72.0) } else { 0.0 };
            d.tail(at, &SITS, off * 2.4, if off > 0.0 { FLIES } else { LIES });
        }
        if f >= falls[2] {
            d.block(cuts, 1, blocks[1].0, fold(1), blocks[1].1);
        }
        if f >= falls[0] {
            // It opens its eye when it's something, a goose's being in the wrong place; and shuts it to be folded into something else.
            let open = if f < folds[0] { f >= NEAR + MOVE && which != GOOSE } else { f >= 58.0 };
            d.drop(cuts, drop, if open { 1.0 } else { 0.0 }, up);
        }
        if f >= falls[1] {
            d.block(cuts, 0, blocks[0].0, fold(0), blocks[0].1);
        }
        if f < 12.0 {
            // What they were cut out of goes, with three holes in it.
            let k = go(f - 8.0);
            let (dx, dy) = from_side((side + 1) % 4);
            let m = Map::shift(dx * k * 760.0, dy * k * 600.0);
            let mut waste = over(side);
            for l in lumps {
                waste = less(&waste, &l.moved(&put(LEFT, TOP, CAP, 0.0)));
            }
            d.shade(&waste, &m, FLIES);
            d.face(Stock::Black, &waste, &m);
        }
    }
}

// --- Black Keys ---------------------------------------------------------------------------------------------------------------------------

/// The keyboard: seven white keys, each this wide with the line beside it, and the black ones, which are as wide as the name's own strokes.
const WHITE: f32 = 91.0;
const BLACK_KEY: f32 = 0.298 * CAP;
const LONG: f32 = 1.12 * CAP;
const SHORT: f32 = CAP;

/// What the key that's cut in eight comes to: the p's bowl in six, the H's pipe and the 1's flag. In the logo's units.
fn eighths() -> [Path; 8] {
    [
        flat(&[(0.30, 0.62), (0.30, 0.238), (0.43, 0.236), (0.46, 0.35), (0.385, 0.49), (0.325, 0.62)]),
        flat(&[(0.43, 0.236), (0.60, 0.285), (0.735, 0.405), (0.53, 0.475), (0.46, 0.35)]),
        flat(&[(0.735, 0.405), (0.793, 0.57), (0.59, 0.60), (0.53, 0.475)]),
        flat(&[(0.793, 0.57), (0.778, 0.735), (0.685, 0.885), (0.555, 0.77), (0.595, 0.69), (0.59, 0.60)]),
        flat(&[(0.685, 0.885), (0.54, 0.98), (0.40, 1.002), (0.475, 0.808), (0.555, 0.77)]),
        flat(&[(0.40, 1.002), (0.30, 1.0), (0.30, 0.62), (0.325, 0.62), (0.332, 0.725), (0.39, 0.79), (0.475, 0.808)]),
        flat(&[(1.16, 0.35), (1.350, 0.352), (1.353, 0.63), (1.158, 0.632)]),
        flat(&[(1.722, 0.372), (1.72, 0.248), (1.92, 0.012), (1.92, 0.37)]),
    ]
}

/// The middle of what's round `path`.
fn middle(path: &Path) -> P {
    let [l, t, r, b] = path.bounds();
    ((l + r) / 2.0, (t + b) / 2.0)
}

impl Sedge {
    fn keys(&mut self, s: &mut Stage, f: f32, air: &Air) {
        let small = s.small();
        let (mut d, _) = self.desk(s);
        // Which way it's played, and which of its two ends goes first.
        let (up, off_left) = (air.chance(11) < 0.5, air.chance(12) < 0.5);
        // The lines between the white ones close up once the name's there.
        let line = 3.0 * (1.0 - go(f - 56.0));
        let white = |i: usize| (i as f32 * WHITE + if i == 0 { -20.0 } else { 2.0 }, (i + 1) as f32 * WHITE + if i == 6 { 24.0 } else { 2.0 - line });
        let key = |i: usize| {
            let (l, r) = white(i);
            flat(&[(l, -40.0), (r, -40.0), (r, 540.0), (l, 540.0)])
        };
        // What's between it and the next: on a set, a whole column of the picture.
        let dark = |i: usize| {
            let r = white(i).1;
            if small { ((r / 10.0).floor() * 10.0, (r / 10.0).floor() * 10.0 + 10.0) } else { (r, r + line) }
        };
        if f < 0.0 {
            // Up they come, one after the other, as if a thumb went along them, and the dark that's beside each with it.
            let come = |i: usize| go(f + 8.0 - 0.55 * if up { i } else { 6 - i } as f32);
            let m = |i: usize| Map::shift(0.0, (1.0 - come(i)) * 560.0);
            for i in (0..7).filter(|i| come(*i) > 0.0) {
                d.shade(&within(&key(i)), &m(i), FLIES);
                d.cloth(&key(i), &m(i));
            }
            for i in (0..6).filter(|i| come(*i) > 0.0) {
                let (l, r) = dark(i);
                d.s.fill(&Path::rect(l, 0.0, r - l, 480.0), &m(i), BLACK);
            }
            return;
        }
        let whole = f >= 52.0;
        // The five black ones: twos and threes, or threes and twos.
        let gaps: [usize; 5] = if air.chance(13) < 0.5 { [1, 2, 4, 5, 6] } else { [1, 2, 3, 5, 6] };
        let run: [usize; 5] = [[0, 1, 2, 3, 4], [4, 3, 2, 1, 0], [2, 1, 3, 0, 4], [0, 4, 1, 3, 2], [1, 0, 3, 2, 4], [4, 0, 3, 1, 2]][(air.chance(14) * 6.0) as usize % 6];
        let falls = [0.0, 8.0, 12.0, 20.0, 24.0];
        // Two of them are long: one's to be the p's stem, and the other's cut in eight.
        let (stem, cut) = [(0, 4), (4, 0), (0, 2), (1, 3), (3, 1)][(air.chance(15) * 5.0) as usize % 5];
        let long = |i: usize| if i == stem || i == cut { LONG } else { SHORT };
        let mut to = [(0.0, 0.24), (0.86, 0.002), (1.351, -0.001), (1.921, 0.0)].into_iter();
        let mut home = [None; 5];
        home[stem] = to.next();
        for (i, h) in home.iter_mut().enumerate() {
            if i != stem && i != cut {
                *h = to.next();
            }
        }
        let place = |i: usize| (gaps[i] as f32 * WHITE + 0.5 - BLACK_KEY / 2.0, -6.0);
        if f < 84.0 {
            d.s.ground(if d.papers.is_some() { BLACK } else { CHALK });
            if f >= 60.0 {
                d.table();
            } else if d.papers.is_some() {
                (0..7).for_each(|i| d.cloth(&key(i), &Map::ID));
            } else {
                // They can't close up when they're one column wide, so they're pulled out from below.
                let gone = go(f - 56.0) * 490.0;
                for (l, r) in (0..6).map(dark) {
                    d.s.fill(&Path::rect(l, -5.0, r - l, 490.0), &Map::shift(0.0, gone), BLACK);
                }
            }
        }
        if whole {
            self.keys_off(s, f, air, off_left);
            return;
        }
        for (i, home) in home.into_iter().enumerate() {
            let Some(n) = run.iter().position(|r| *r == i) else { continue };
            let k = go(f - falls[n]);
            if k <= 0.0 {
                continue;
            }
            let (x, y) = place(i);
            let tall = long(i);
            let there = At(x, y - (1.0 - k) * (tall + 20.0), 0.0);
            let (at, lift) = match home {
                Some((hx, hy)) if f >= 36.0 => moved(f, there, &[(36.0, At(LEFT + hx * CAP, TOP + hy * CAP, 0.0))]),
                _ => (there, if k < 1.0 { FLIES } else { LIES }),
            };
            if i == cut && f >= 44.0 {
                continue;
            }
            let path = flat(&[(0.0, 0.0), (BLACK_KEY, 0.4), (BLACK_KEY - 0.4, tall), (0.3, tall - 0.6)]);
            d.lay_flat(Stock::Black, &path, &at.map(), lift);
        }
        // The other long one: one line down it, from side to side, is seven cuts.
        let (x, y) = place(cut);
        let zig: Vec<P> = (0..8).map(|j| (x + if j % 2 == 0 { -1.0 } else { BLACK_KEY + 1.0 }, y + LONG * (0.045 + 0.13 * j as f32))).collect();
        if (32.0..44.0).contains(&f)
            && let Some(line) = part(&zig, go(f - 32.0))
        {
            let wide = if d.papers.is_some() { 2.8 } else { 8.0 };
            d.s.fill(&Path::ribbon(&line, |_| wide), &Map::ID, CHALK);
        }
        if f >= 44.0 {
            let ends = eighths();
            for (j, end) in ends.iter().enumerate() {
                // One after another round the bowl, as cards are dealt; and then the pipe, and the flag.
                let from = [44.0, 44.8, 45.6, 46.4, 47.2, 48.0, 47.0, 48.0].get(j).copied().unwrap_or(48.0);
                let k = go(f - from);
                let end = end.moved(&put(LEFT, TOP, CAP, 0.0));
                // Which piece of it: what's between one cut and the next.
                let corner = |i: usize| zig.get(i).copied();
                let piece = match (j, corner(j), corner(j + 1)) {
                    (0, Some(a), Some(b)) => flat(&[(a.0, y), (b.0, y), b, a]),
                    (_, Some(b), Some(c)) => zig.get(j - 1).map_or_else(Path::default, |a| flat(&[*a, b, c])),
                    (_, Some(b), None) => flat(&[zig[6], b, (b.0, y + LONG), (zig[6].0, y + LONG)]),
                    _ => Path::default(),
                };
                let (a, b) = (middle(&piece), middle(&end));
                // Over and over once on its way, so that its back shows, and it's the other shape by the time it's been seen.
                let side = (k * TAU).cos();
                let (path, own) = if k < 0.5 { (&piece, a) } else { (&end, b) };
                let at = (lerp(a.0, b.0, k), lerp(a.1, b.1, k));
                let turn = (k * PI).sin() * (0.25 + 0.5 * chance(air.seed, 60 + j as u32)) * if j % 2 == 0 { 1.0 } else { -1.0 };
                // Up a little on the way, so that they aren't all in one place.
                let at = (at.0, at.1 - 34.0 * (k * PI).sin());
                let m = Map::shift(-own.0, -own.1).then(Map::scale(side.abs().max(0.03), 1.0)).then(put(at.0, at.1, 1.0, turn));
                let path = path.moved(&m);
                d.lay_flat(if side >= 0.0 { Stock::Black } else { Stock::Lining }, &path, &Map::ID, if k > 0.0 && k < 1.0 { FLIES } else { LIES });
            }
        }
    }

    /// The name, lying on the white keys, and then not: they go out from under it one at a time, each with its own part of it.
    fn keys_off(&mut self, s: &mut Stage, f: f32, air: &Air, off_left: bool) {
        // What the channel's for comes in under the H, level with the p's foot.
        let motto = self.drawer.set(t::MOTTO.t(), 23.0, 12.0, (272.0, 30.0), 1);
        let (mut d, cuts) = self.desk(s);
        let mut name: Vec<Path> = [&cuts.p, &cuts.h[3], &cuts.one].into_iter().map(|l| l.moved(&put(LEFT, TOP, CAP, 0.0))).collect();
        if d.papers.is_some() && f >= 60.0 {
            let x = LEFT + 0.86 * CAP + (1.0 - go(f - 60.0)) * 420.0;
            let down = TOP + 1.36 * CAP - motto.size;
            name.extend(motto.lines.iter().map(|l| l.moved(&put(x, down, motto.size, 0.0))));
        }
        // Letters as small as the motto's lie closer, or there'd be two of each of them.
        let lies = |i: usize| if i < 3 { LIES } else { LIES * 0.55 };
        let from = 84.0;
        // One time in twelve one of them sticks.
        let stuck = if air.chance(16) < 1.0 / 12.0 { 2 + (air.chance(17) * 3.0) as usize } else { 9 };
        if f < from {
            for (i, l) in name.iter().enumerate() {
                d.lay_flat(Stock::Black, l, &Map::ID, lies(i));
            }
            return;
        }
        let falls = |i: usize| go((f - from - 2.0 * if off_left { i } else { 6 - i } as f32 - if i == stuck { 5.0 } else { 0.0 }) * MOVE / 5.0);
        let ends = |i: usize| (i as f32 * WHITE + if i == 0 { -20.0 } else { 2.0 }, (i + 1) as f32 * WHITE + if i == 6 { 24.0 } else { 2.0 });
        let mut slice = |l: f32, r: f32, k: f32| {
            let m = Map::shift(0.0, k * 560.0);
            let strip = flat(&[(l, -40.0), (r, -40.0), (r, 540.0), (l, 540.0)]);
            let of = |p: &Path| halved(&halved(p, (r, 0.0), (1.0, 0.0)), (l, 0.0), (-1.0, 0.0));
            d.shade(&strip, &m, if k > 0.0 { FLIES } else { 0.0 });
            d.cloth(&strip, &m);
            for (i, l) in name.iter().enumerate() {
                let part = of(l);
                if !part.runs.is_empty() {
                    d.s.fill(&of(&l.moved(&Map::shift(lies(i), lies(i) * 1.15))), &m, faint(BLACK, 0.3));
                    d.face(Stock::Black, &part, &m);
                }
            }
        };
        // Those that are still there are all one, and those on their way are over them.
        let mut i = 0;
        while i < 7 {
            let first = i;
            while i < 7 && falls(i) <= 0.0 {
                i += 1;
            }
            if i > first {
                slice(ends(first).0, ends(i - 1).1, 0.0);
            }
            i += 1;
        }
        for i in (0..7).filter(|i| (0.001..0.999).contains(&falls(*i))) {
            slice(ends(i).0, ends(i).1, falls(i));
        }
    }
}

// --- ppp ----------------------------------------------------------------------------------------------------------------------------------

/// The stave: how far apart its lines are, and the first of them.
const STAVE: f32 = 96.0;
const STAVE_TOP: f32 = 48.0;
/// How far to the left of the name's own place three p's stand, for the last of them to be in title safe: but on a set, which is seen whole.
const ASIDE: f32 = 30.0;

impl Sedge {
    fn quiet(&mut self, s: &mut Stage, f: f32, air: &Air) {
        let (mut d, cuts) = self.desk(s);
        let side = (air.chance(21) * 4.0) as usize;
        if f < -MOVE {
            let k = go(f + 8.0);
            let (dx, dy) = from_side(side);
            d.lay_flat(Stock::Chalk, &over(side), &Map::shift(dx * (1.0 - k) * 760.0, dy * (1.0 - k) * 600.0), FLIES);
            return;
        }
        // The halves of it all, for when it parts.
        let apart = go((f - 96.0) * MOVE / 6.0) * 262.0;
        if apart > 0.0 {
            let name: Vec<Path> = [&cuts.p, &cuts.h[3], &cuts.one].into_iter().map(|l| l.moved(&put(LEFT, TOP, CAP, 0.0))).collect();
            for (way, top, n) in [(-1.0, -40.0, (0.0, 1.0)), (1.0, 240.0, (0.0, -1.0))] {
                let m = Map::shift(0.0, way * apart);
                let half = Path::rect(-40.0, top, 720.0, 280.0);
                d.shade(&half, &m, FLIES);
                d.cloth(&half, &m);
                for l in &name {
                    let of = |p: &Path| halved(p, (320.0, 240.0), n);
                    d.s.fill(&of(&l.moved(&Map::shift(LIES, LIES * 1.15))), &m, faint(BLACK, 0.3));
                    let l = of(l);
                    d.edge(&l, &m);
                    d.face(Stock::Black, &l, &m);
                }
            }
            return;
        }
        d.table();
        // One line, over and back and over, all five of the stave's; and pulled out again by the end it came in at.
        let k = if f < 40.0 { (f / 9.0).clamp(0.0, 1.0) } else { 1.0 - ((f - 48.0) / 6.0).clamp(0.0, 1.0) };
        let small = d.papers.is_none();
        let stave = (0..5).flat_map(|i| {
            let y = STAVE_TOP + STAVE * i as f32;
            // On a set each has a row of pixels to itself.
            let y = if small { (y / 10.0).floor() * 10.0 + 5.0 } else { y };
            if i % 2 == 0 { [(-14.0, y), (654.0, y)] } else { [(654.0, y), (-14.0, y)] }
        });
        let line: Vec<P> = stave.collect();
        if let Some(line) = part(&line, k) {
            let wide = if small { 10.0 } else { 3.0 };
            for w in line.windows(2) {
                let path = Path::ribbon(w, |_| wide);
                d.shade(&path, &Map::ID, 2.0);
                d.s.fill(&path, &Map::ID, BLACK);
            }
        }
        // Three notes, each a p the other way up: how high each is, in halves of the stave's spaces from its middle.
        let tune: [i32; 3] = [[3, 1, -1], [-1, 1, 3], [1, -1, 1], [2, 2, -1], [-1, 3, 1], [3, 0, 2], [0, 1, 2], [2, -1, 3]][(air.chance(22) * 8.0) as usize % 8];
        let falls = [8.0, 12.0, 20.0];
        let turns: [f32; 3] = [[32.0, 36.0, 44.0], [44.0, 36.0, 32.0], [36.0, 44.0, 32.0]][(air.chance(23) * 3.0) as usize % 3];
        // One time in twelve one of them comes down as it is, and it's a while before it turns.
        let late = if air.chance(24) < 1.0 / 12.0 { 1 } else { 9 };
        // What knocks the second and the third of them out.
        let knocks = if air.chance(25) < 0.5 { [68.0, 72.0] } else { [72.0, 68.0] };
        let middle = (0.396, 0.80);
        for i in 0..3 {
            let x = LEFT + 172.0 * i as f32 - if small { 0.0 } else { ASIDE };
            let home = At(x + middle.0 * CAP, TOP + middle.1 * CAP, 0.0);
            let y = 240.0 + tune[i] as f32 * STAVE / 2.0 - 36.0;
            let up = At(home.0 + 6.0, y, PI);
            let mut keys = vec![(falls[i], up), (turns[i], if i == late { At(home.0, home.1, PI) } else { home })];
            if i == late {
                keys.push((56.0, home));
            }
            // The one that stays goes to where the name has it as the first of the others is knocked out.
            if i == 0 && !small {
                keys.push((68.0, At(home.0 + ASIDE, home.1, 0.0)));
            }
            let (mut at, mut lift) = moved(f, At(up.0, -240.0, PI), &keys);
            // Pushed out by what's fallen on it, as fast as that fell.
            let since = if i > 0 { f - knocks[i - 1] } else { -1.0 };
            if since > 0.0 {
                let low = -8.0 + 312.0 * go(since) + (since - MOVE).max(0.0) * 62.0;
                let push = (low - 152.0).max(0.0);
                if push > 0.0 {
                    (at.1, lift) = (at.1 + push * 1.25, FLIES);
                    at.2 += push * 0.0006 * if i == 1 { -1.0 } else { 1.0 };
                }
            }
            if f >= falls[i] && at.1 < 760.0 {
                d.lay(Stock::Black, &cuts.p.moved(&Map::shift(-middle.0, -middle.1)), at, lift);
            }
            if since > 0.0 {
                let path = if i == 1 { &cuts.h[3] } else { &cuts.one };
                let k = go(since);
                d.lay(Stock::Black, path, At(LEFT, TOP - (1.0 - k) * 312.0, 0.0), if k < 1.0 { FLIES } else { LIES });
            }
        }
        d.on_tiptoe(cuts, f);
    }
}

impl Desk<'_> {
    /// It's so quiet that the mouse goes over the tops of all three, a step to each; and then something falls behind it. Its ears come unfolded,
    /// which has them as long as a rabbit's, and it's gone.
    fn on_tiptoe(&mut self, cuts: &Cuts, f: f32) {
        if !(48.0..76.0).contains(&f) {
            return;
        }
        let top = TOP + 0.24 * CAP;
        let aside = if self.papers.is_none() { 0.0 } else { ASIDE };
        let on = |p: f32| At(LEFT + 172.0 * p + 46.0 - aside, top, 0.0);
        let (at, up) = moved(f, At(720.0, top, 0.0), &[(48.0, on(2.0)), (56.0, on(1.0)), (60.0, on(0.0)), (68.0, At(LEFT + 52.0, top - 40.0, 0.0)), (72.0, At(-170.0, top - 24.0, 0.0))]);
        let since = [48.0, 56.0, 60.0].into_iter().map(|from| (f - from) / MOVE).find(|k| (0.0..1.0).contains(k)).unwrap_or(0.0);
        let pose = if f < 68.0 { Pose { nose: 0.10 - 0.16 * (since * PI).sin(), ..SITS } } else { Pose { nose: -0.12, ears: [(-0.16, 0.0), (0.26, 0.0)], eye: 1.8, bend: 0.36, ..SITS } };
        let big = if self.papers.is_some() { 0.72 } else { 1.0 };
        self.passer(cuts, (at.0, at.1 - 13.0 * (since * PI).sin()), big, &pose, if up > LIES { up } else { 0.0 });
    }
}

// --- The Street ---------------------------------------------------------------------------------------------------------------------------

/// What's on the street: a doorway, which is the notch under the H; a lamp, which is the p's eye; a line over an alley, which is the H's other
/// notch; and a roof, the 1's.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum View {
    Door,
    Lamp,
    Line,
    Roof,
}

/// The three of them there are time for, and from which frame each is up. Then it's seen what street it was.
const SEEN: [[View; 3]; 6] = [
    [View::Door, View::Lamp, View::Line],
    [View::Line, View::Roof, View::Door],
    [View::Door, View::Roof, View::Lamp],
    [View::Line, View::Lamp, View::Door],
    [View::Door, View::Line, View::Roof],
    [View::Line, View::Door, View::Lamp],
];
const CUTS_AT: [f32; 4] = [-8.0, 12.0, 36.0, 60.0];
/// How big somebody on it is, beside the mouse the scraps make; how tall one stands in a doorway; and where the ground is.
const SOMEBODY: f32 = 0.31;
const STANDS: f32 = 47.0;
const GROUND: f32 = TOP + CAP;

/// Who's in the doorway.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Who {
    Mouse,
    /// In a hat, and with a double bass.
    Hat,
    Bass,
    Two,
    /// Only the tail of somebody.
    Tail,
    Rabbit,
}

/// Somebody all in black, up on their hind legs, as they're seen against a light: their feet at 0, 0, `tall` units to the tips of their ears.
fn somebody(cuts: &Cuts, who: Who, tall: f32) -> Path {
    // The drop on its side for a head, and the blocks as they are; the rest of them he's cut in one.
    let head = cuts.drop.moved(&Map::shift(-0.46, -0.58).then(Map::scale(0.86, 1.10)).then(put(-0.085, -0.690, 1.0, -FRAC_PI_2 - 0.06)));
    let coat = [(-0.04, -0.70), (0.08, -0.70), (0.145, -0.52), (0.185, -0.27), (0.15, -0.05), (0.11, 0.0), (-0.17, 0.0), (-0.15, -0.05), (-0.07, -0.075), (-0.135, -0.23), (-0.125, -0.36), (-0.225, -0.375), (-0.23, -0.415), (-0.11, -0.445), (-0.075, -0.58)];
    let piece = |(x, y): P, turn: f32, run: &[P]| flat(run).moved(&put(x, y, 1.0, turn));
    let ear = |x: f32, turn: f32| piece((x, -0.755), turn, &[(-0.094, 0.02), (0.094, 0.02), (0.096, -0.205), (-0.096, -0.200)]);
    let mut all = head.and(flat(&coat));
    all = match who {
        Who::Rabbit => all.and(piece((-0.01, -0.74), -0.16, &[(-0.075, 0.02), (0.075, 0.02), (0.085, -0.42), (-0.085, -0.42)])).and(piece((0.09, -0.72), 0.36, &[(-0.075, 0.02), (0.075, 0.02), (0.085, -0.40), (-0.085, -0.40)])),
        // The other ear's under the hat.
        Who::Hat => all.and(ear(0.150, 0.60)),
        _ => all.and(ear(0.015, -0.20)).and(ear(0.155, 0.42)),
    };
    if who != Who::Rabbit {
        all = all.and(Path::ribbon(&[(0.10, -0.07), (0.34, -0.03), (0.58, -0.16), (0.80, -0.13)], |k| 0.044 - 0.012 * k));
    }
    match who {
        Who::Hat => {
            all = all.and(piece((0.005, -0.80), -0.06, &[(-0.235, -0.034), (0.215, -0.034), (0.215, 0.012), (-0.235, 0.012)]));
            all = all.and(piece((0.005, -0.80), -0.06, &[(-0.125, 0.0), (-0.110, -0.20), (0.0, -0.165), (0.105, -0.21), (0.130, 0.0)]));
        }
        Who::Bass => {
            // It stands in front of them, as tall as they are, with a hand to its neck.
            let outline = [(-0.022, -1.06), (0.022, -1.06), (0.030, -0.63), (0.105, -0.60), (0.125, -0.50), (0.070, -0.395), (0.080, -0.335), (0.158, -0.24), (0.165, -0.11), (0.10, -0.04), (0.012, -0.03), (0.010, 0.0), (-0.010, 0.0), (-0.012, -0.03), (-0.10, -0.04), (-0.165, -0.12), (-0.155, -0.24), (-0.080, -0.335), (-0.070, -0.395), (-0.125, -0.50), (-0.105, -0.60), (-0.030, -0.63)];
            all = all.and(piece((-0.40, 0.0), 0.07, &outline)).and(piece((-0.40, 0.0), 0.07, &[(-0.045, -1.15), (0.050, -1.14), (0.045, -1.05), (-0.045, -1.05)]));
            all = all.and(Path::ribbon(&[(-0.02, -0.46), (-0.16, -0.40), (-0.33, -0.80)], |_| 0.05));
        }
        _ => {}
    }
    right_way(all.moved(&Map::scale(tall, tall)))
}

/// All of `path`'s runs going round the same way, so that where two of them lie over each other it's still filled.
fn right_way(mut path: Path) -> Path {
    for run in &mut path.runs {
        let area: f32 = (0..run.len()).map(|i| (run[i], run[(i + 1) % run.len()])).map(|(a, b)| a.0 * b.1 - b.0 * a.1).sum();
        if area < 0.0 {
            run.reverse();
        }
    }
    path
}

/// What of `path` is inside `edge`, which bends only outwards and goes round clockwise.
fn inside(path: &Path, edge: &[P]) -> Path {
    let mut out = path.clone();
    for i in 0..edge.len() {
        let (a, b) = (edge[i], edge[(i + 1) % edge.len()]);
        out = halved(&out, a, (b.1 - a.1, a.0 - b.0));
    }
    out
}

impl Sedge {
    fn street(&mut self, s: &mut Stage, f: f32, air: &Air) {
        let (mut d, cuts) = self.desk(s);
        let seen = SEEN[(air.chance(31) * 6.0) as usize % 6];
        let who = if air.chance(32) < 1.0 / 12.0 { Who::Rabbit } else { [Who::Mouse, Who::Hat, Who::Bass, Who::Two, Who::Tail][(air.chance(33) * 5.0) as usize % 5] };
        let right = air.chance(34) < 0.5;
        let n = CUTS_AT.iter().rposition(|c| f >= *c).unwrap_or(0);
        let v = f - CUTS_AT[n.min(3)];
        let wide = n >= 3;
        let view = if wide { None } else { Some(seen[n]) };
        let mid = |x: f32| LEFT + x * CAP;
        (d.near, d.at) = match view {
            Some(View::Door) => (4.1, (mid(1.2555), GROUND - 18.0)),
            Some(View::Lamp) => (4.0, (mid(0.60), TOP + 0.62 * CAP)),
            Some(View::Line) => (4.8, (mid(1.2555), TOP - 1.0)),
            Some(View::Roof) => (4.6, (mid(1.97), TOP - 1.0)),
            None => (1.0, (320.0, 240.0)),
        };
        // It all closes in on what was there: chalk up from below, and the walls from both sides.
        let come = if n == 0 { go(f + 8.0) } else { 1.0 };
        let shut = if n == 0 { go(f + 7.0) } else { 1.0 };
        let gone = |from: f32| if f < from { 0.0 } else { go((f - from) * MOVE / 6.0) };
        let sky = gone(86.0);
        let m = Map::shift(0.0, (1.0 - come) * 520.0 - sky * 540.0);
        if come < 1.0 || sky > 0.0 {
            if sky < 1.0 {
                let all = Path::rect(0.0, 0.0, 640.0, 480.0);
                d.shade(&all, &m, FLIES);
                d.cloth(&all, &m);
            }
        } else {
            d.table();
        }
        let lamp_out = go(f - 78.0);
        let here = |v: View| view == Some(v) || wide && seen.contains(&v);
        // Seen or not, the lamp's lit by the time there's a street, for it to go out.
        let lamp = wide || view == Some(View::Lamp);
        let mut lit: Vec<(Path, f32)> = Vec::new();
        // The light in the door and over the road, and in the lamp: behind the walls, they've only to be big enough.
        let (l, r) = (mid(1.158), mid(1.353));
        let lean = if right { 16.0 } else { -16.0 };
        let spill = [(l, GROUND - 2.0), (r, GROUND - 2.0), (r + 20.0 + lean, GROUND + 51.0), (l - 20.0 + lean, GROUND + 47.0)];
        let fall = 280.0;
        if here(View::Door) {
            lit.push((Path::rect(l - 3.0, GROUND - 0.37 * CAP - 3.0, r - l + 6.0, 0.37 * CAP + 2.0), gone(90.0) * fall));
            if gone(86.0) <= 0.0 {
                lit.push((flat(&spill), 0.0));
            }
        }
        if lamp && lamp_out < 1.0 {
            lit.push((cuts.drop.moved(&Map::scale(1.06, 1.06).about((0.46, 0.62)).then(put(LEFT, TOP, CAP, 0.0))), gone(88.0) * fall));
        }
        let onto = |d: &Desk, p: &Path, dy: f32| {
            let o = d.on(At(0.0, dy, 0.0));
            p.moved(&put(o.0, o.1, d.near, 0.0))
        };
        let from_below = Map::shift(0.0, (1.0 - come) * 520.0);
        for (path, dy) in &lit {
            let path = onto(&d, path, *dy);
            d.face(Stock::Lining, &path, &from_below);
        }
        // Whoever's in the door: in from the right, behind the wall, and their shadow with them.
        if here(View::Door) {
            let come_in = if wide { 1.0 } else if who == Who::Tail { go(v - 8.0) * 0.55 + go(v - 12.0) * 0.45 } else { go(v - 8.0) };
            let stop = match who {
                Who::Tail => -25.0,
                Who::Bass => 8.0,
                Who::Two => -4.0,
                _ => 0.0,
            };
            let x = mid(1.2555) + stop + (1.0 - come_in) * 52.0;
            let mut them = match who {
                Who::Two => somebody(cuts, Who::Mouse, STANDS * 0.92).and(somebody(cuts, Who::Hat, STANDS * 0.52).moved(&Map::shift(15.0, 0.0))),
                Who::Tail => somebody(cuts, Who::Mouse, STANDS),
                _ => somebody(cuts, who, STANDS),
            };
            if who == Who::Two {
                them = right_way(them);
            }
            let them = them.moved(&Map::shift(x, GROUND + 0.3));
            let door = [(l - 2.0, GROUND - 90.0), (r + 2.0, GROUND - 90.0), (r + 2.0, GROUND + 0.5), (l - 2.0, GROUND + 0.5)];
            let shown = onto(&d, &inside(&them, &door), gone(90.0) * fall);
            d.s.fill(&shown, &from_below, BLACK);
            if gone(86.0) <= 0.0 {
                let mut cast = them.clone();
                for run in &mut cast.runs {
                    for p in run.iter_mut() {
                        let up = GROUND - p.1;
                        let k = 1.0 + up * 0.013;
                        *p = (mid(1.2555) + (p.0 - mid(1.2555)) * k + lean * up / 49.0, GROUND + up * 0.89);
                    }
                    run.reverse();
                }
                let cast = onto(&d, &inside(&cast, &spill), 0.0);
                d.s.fill(&cast, &from_below, BLACK);
            }
        }
        // The walls: the name's letters, near enough to be a street.
        let name = At(LEFT, TOP, 0.0);
        let p = if lamp_out >= 1.0 { &cuts.blind } else { &cuts.p };
        for (path, from) in [(p, 88.0), (&cuts.h[3], 90.0), (&cuts.one, 92.0)] {
            let k = CAP * d.near;
            let o = d.on(name);
            let path = path.moved(&put(o.0, o.1 + gone(from) * 420.0, k, 0.0));
            let path = if wide { path } else { inside(&path, &[(-24.0, -24.0), (664.0, -24.0), (664.0, 504.0), (-24.0, 504.0)]) };
            if path.runs.is_empty() {
                continue;
            }
            if shut < 1.0 {
                let far = (1.0 - shut) * 420.0;
                for (n, dx) in [((1.0, 0.0), -far), ((-1.0, 0.0), far)] {
                    d.lay_flat(Stock::Black, &halved(&path, (320.0, 0.0), n), &Map::shift(dx, 0.0), FLIES);
                }
            } else if gone(from) < 1.0 {
                d.lay_flat(Stock::Black, &path, &Map::ID, if gone(from) > 0.0 { FLIES } else { LIES * d.near.sqrt() });
            }
        }
        // The lamp goes out: the drop's put back.
        if wide && lamp_out > 0.0 && gone(88.0) < 1.0 {
            let y = (1.0 - lamp_out) * -260.0 + gone(88.0) * 420.0;
            let path = cuts.drop.moved(&Map::scale(1.01, 1.01).about((0.46, 0.62)).then(put(LEFT, TOP + y, CAP, 0.0)));
            d.lay_flat(Stock::Black, &path, &Map::ID, if lamp_out < 1.0 { FLIES } else { 0.0 });
        }
        if here(View::Lamp) && gone(88.0) <= 0.0 && lamp_out < 0.5 {
            d.moth(v, air.seed);
        }
        if here(View::Line) && gone(90.0) <= 0.0 {
            // From roof to roof, and somebody on it: it's down under them when they're over the road.
            let (l, r) = (mid(0.98), mid(1.53));
            let x = lerp(mid(1.62), mid(1.2555), if wide { 1.0 } else { go(v) * 0.45 + go(v - 8.0) * 0.55 }) + if wide { 0.0 } else { (go(v - 12.0) + go(v - 20.0)) * -26.0 };
            let (a, b) = (mid(1.162), mid(1.35));
            let over = ((x - a) / (b - a)).clamp(0.0, 1.0);
            let sag = (1.0 - (2.0 * over - 1.0).abs()).min(0.5) * 11.0;
            // (On a set it's one row of the picture, all of it, and not half of two.)
            let y = TOP - if d.papers.is_none() { 0.0 } else { 1.0 };
            let line = onto(&d, &Path::ribbon(&[(l, y), (a, y), (x.clamp(a + 0.5, b - 0.5), y + sag), (b, y), (r, y)], |_| if d.papers.is_none() { 2.1 } else if wide { 1.6 } else { 1.1 }), 0.0);
            if shut >= 1.0 {
                d.s.fill(&line, &Map::ID, BLACK);
                d.passer(cuts, (x, y + sag * 0.96 + 0.4), SOMEBODY * 0.85, &Pose { bend: 0.0, ..SITS }, 0.0);
            }
        }
        if here(View::Roof) && gone(92.0) <= 0.0 {
            let at = (mid(2.05), TOP + 1.0);
            d.on_a_roof(cuts, at, if wide { 99.0 } else { v });
        }
    }
}

impl Desk<'_> {
    /// Two blocks for wings: a moth round the lamp, `v` frames since it was first seen. It's black, so it's only there in front of the light.
    fn moth(&mut self, v: f32, seed: u32) {
        let (cx, cy) = (LEFT + 0.46 * CAP, TOP + 0.63 * CAP);
        // Round it a move at a time, its wings shut and open again with each.
        let at = |n: u32| {
            let a = n as f32 * 2.2 + chance(seed, 35) * TAU;
            At(cx + a.cos() * 15.0, cy + a.sin() * 13.0, 0.5 * (a * 1.7).sin())
        };
        let (mut n, mut k) = (0, 1.0);
        for i in 0..8u32 {
            let from = (i / 2) as f32 * 12.0 + (i % 2) as f32 * 8.0;
            if v >= from {
                (n, k) = (i, go(v - from));
            }
        }
        let m = self.on(at(n).to(at(n + 1), k)).map();
        let open = 1.0 - 0.72 * (k * PI).sin();
        let one = CAP * 0.125 * self.near;
        for side in [-1.0f32, 1.0] {
            let to = |x: f32, y: f32| (side * x * open * one, y * one);
            let fore = right_way(flat(&[to(0.04, 0.10), to(0.10, -0.12), to(0.98, -0.72), to(1.12, 0.16)]));
            let hind = right_way(flat(&[to(0.05, 0.06), to(0.86, 0.20), to(0.70, 0.86), to(0.08, 0.40)]));
            let feel = right_way(Path::ribbon(&[to(0.05, -0.20), to(0.34, -0.72)], |_| 0.045 * one));
            self.shade(&fore, &m, FLIES);
            self.s.fill(&hind.and(feel), &m, BLACK);
            self.face(Stock::Black, &fore, &m);
        }
        let body = flat(&[(-0.10, -0.26), (0.0, -0.38), (0.10, -0.26), (0.08, 0.42), (0.0, 0.62), (-0.08, 0.42)]);
        self.s.fill(&body, &Map::scale(one, one).then(m), BLACK);
    }

    /// The mouse, `big` of its size, lying at `at` on something of the name's.
    fn passer(&mut self, cuts: &Cuts, at: P, big: f32, pose: &Pose, lift: f32) {
        let o = self.on(At(at.0, at.1, 0.0));
        let was = (self.near, self.at);
        self.near *= big;
        self.at = (0.0, 0.0);
        self.mouse(cuts, ((o.0 - 320.0) / self.near, (o.1 - 240.0) / self.near), pose, lift);
        (self.near, self.at) = was;
    }

    /// Somebody on the 1's roof, their tail down the side of it.
    fn on_a_roof(&mut self, cuts: &Cuts, at: P, v: f32) {
        let o = self.on(At(at.0, at.1, 0.0));
        let k = CAP * SOMEBODY * self.near;
        let edge = (LEFT + 2.221 * CAP - at.0) * self.near;
        // It looks up, and its tail goes over to one side, and to the other.
        let swing = go(v - 12.0) * 0.5 - go(v - 20.0) * 0.8;
        let hang = [(0.13 * k, -0.11 * k), (edge + 2.0, -0.02 * k), (edge + 3.0 + swing * 0.30 * k, 0.34 * k), (edge + 3.0 + swing * 0.62 * k, 0.62 * k)];
        let wide = (0.03 * k).max(1.4 / self.s.k.min(1.0));
        self.s.fill(&Path::ribbon(&hang, |_| wide), &Map::shift(o.0, o.1), BLACK);
        self.passer(cuts, at, SOMEBODY, &Pose { nose: 0.13 - 0.42 * go(v - 8.0), tail: 0.0, ..SITS }, 0.0);
    }
}

/// When the camera's cut to the scraps, and back from them, when the table's corner comes over to be bitten, and when the mouse begins to leave with it.
const NEAR: f32 = 36.0;
const BACK_OFF: f32 = 64.0;
const CORNER: f32 = 82.0;
const OFF: f32 = 84.0;

/// The mouse takes the corner of the table in its teeth and leaves by the left, and everything on the table goes with it: `f` as Scraps has
/// it. It's lying at `at`.
fn leaves(d: &mut Desk, cuts: &Cuts, letters: &[&Path; 3], f: f32, at: P, rabbit: bool) {
    let (x, up) = moved(f, At(at.0, at.1, 0.0), &[(OFF, At(at.0 - 120.0, at.1, 0.0)), (92.0, At(-80.0, at.1, 0.0)), (96.0, At(-880.0, at.1, 0.0))]);
    let pulls = up > LIES;
    let still = if rabbit { Pose { nose: 0.0, ears: [(-0.2, 0.0), (0.32, 0.0)], tail: 0.0, ..SITS } } else { SITS };
    // It leans into it, its ears blown back and open, which leaves the black of them, and its tail straight.
    let pose = if f < OFF { still } else if pulls { Pose { nose: still.nose + 0.06, ears: still.ears.map(|(a, _)| (a + 0.22, 0.5)), bend: 0.02, ..still } } else { Pose { ears: still.ears.map(|(a, _)| (a, 0.44)), bend: 0.08, ..still } };
    let hop = if rabbit && pulls { 34.0 * (PI * ((x.0 - at.0) / 120.0).fract().abs()).sin() } else { 0.0 };
    let at = (x.0, at.1 - hop);
    let mouth = pose.mouth(at);
    let bitten = d.on(At(mouth.0 - 13.0, mouth.1 + 9.0, 0.0));
    let k = go(f - CORNER);
    d.peel(letters, (lerp(CLOTH[2], bitten.0, k), lerp(CLOTH[3], bitten.1, k)));
    if rabbit {
        d.block(cuts, 1, first_as(0, 2, at, 0.12), 0.0, up);
        d.drop(cuts, first_as(0, 0, at, 0.0), 1.0, up);
        d.block(cuts, 0, first_as(0, 1, at, 0.12), 0.0, up);
    } else {
        d.mouse(cuts, at, &pose, up);
    }
}

/// The same as `first`, `lean` further round.
fn first_as(which: usize, n: usize, at: P, lean: f32) -> At {
    let a = first(which, n, at);
    At(a.0, a.1, a.2 + lean)
}

/// A sheet over all of the picture, its leading edge four degrees out of true: `side` is where it comes from (`from_side`).
fn over(side: usize) -> Path {
    let [l, t, r, b] = [-60.0, -48.0, 700.0, 520.0];
    let lean = 34.0;
    match side {
        0 => flat(&[(l, t), (r - 12.0, t), (r - 12.0 - lean, b), (l, b)]),
        1 => flat(&[(l + 12.0, t), (r, t), (r, b), (l + 12.0 + lean, b)]),
        2 => flat(&[(l, t), (r, t), (r, b - 40.0 + lean), (l, b - 6.0 + lean * 0.2)]),
        _ => flat(&[(l, t + 6.0), (r, t + 6.0 + lean), (r, b), (l, b)]),
    }
}

/// Which way something that comes from a side is, before it's come: from the left, the right, the top or below.
fn from_side(side: usize) -> P {
    [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)][side & 3]
}

/// `k` of the way round `run`, from its first corner back to it.
fn round(run: &[P], k: f32) -> Option<Vec<P>> {
    let back: Vec<P> = run.iter().chain(run.first()).copied().collect();
    part(&back, k)
}

/// The first `k` of `run`.
fn part(run: &[P], k: f32) -> Option<Vec<P>> {
    let long = |w: &[P]| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1);
    let mut left = run.windows(2).map(long).sum::<f32>() * k.min(1.0);
    let mut out = vec![*run.first()?];
    if left <= 0.0 {
        return None;
    }
    for w in run.windows(2) {
        let k = (left / long(w).max(1e-6)).min(1.0);
        out.push((lerp(w[0].0, w[1].0, k), lerp(w[0].1, w[1].1, k)));
        left -= long(w);
        if left <= 0.0 {
            break;
        }
    }
    Some(out)
}

// --- While there's a video on --------------------------------------------------------------------------------------------------------------

/// What's left of a sheet the name's been cut out of, along one of a video's edges: which of its corners is turned back, how far, and which way
/// it goes when it's taken away. There's a window cut in each, whose shutter's a square of lining folded back from it: over the top of it, or
/// else to its left. On anything but a set, which is seen whole, it lies `further` in, for its window to be in action safe.
struct Scrap {
    run: &'static [P],
    turned: (usize, f32),
    way: P,
    further: P,
    window: [f32; 4],
    up: bool,
}

/// Two of them crop a video, one of each three: the first go along its top or its left, and the others along its bottom or its right.
const CROPS: [[Scrap; 3]; 2] = [
    [
        Scrap { run: &[(-60.0, -80.0), (574.0, -80.0), (570.0, 26.0), (-60.0, 46.0)], turned: (2, 34.0), way: (0.0, -90.0), further: (0.0, 18.0), window: [470.0, 7.0, 34.0, 24.0], up: false },
        Scrap { run: &[(-80.0, -60.0), (64.0, -60.0), (49.0, 432.0), (-80.0, 438.0)], turned: (2, 38.0), way: (-110.0, 0.0), further: (20.0, 0.0), window: [13.0, 148.0, 28.0, 32.0], up: true },
        Scrap { run: &[(-80.0, -80.0), (268.0, -80.0), (252.0, 6.0), (196.0, 44.0), (96.0, 66.0), (52.0, 112.0), (34.0, 236.0), (-80.0, 246.0)], turned: (6, 30.0), way: (-300.0, -250.0), further: (20.0, 14.0), window: [92.0, 11.0, 38.0, 38.0], up: false },
    ],
    [
        Scrap { run: &[(40.0, 445.0), (700.0, 428.0), (700.0, 560.0), (44.0, 560.0)], turned: (0, 34.0), way: (0.0, 90.0), further: (0.0, -18.0), window: [212.0, 449.0, 34.0, 24.0], up: false },
        Scrap { run: &[(596.0, 44.0), (720.0, 38.0), (720.0, 540.0), (582.0, 540.0)], turned: (0, 38.0), way: (110.0, 0.0), further: (-21.0, 0.0), window: [600.0, 176.0, 28.0, 32.0], up: true },
        Scrap { run: &[(720.0, 560.0), (300.0, 560.0), (318.0, 474.0), (430.0, 452.0), (546.0, 434.0), (598.0, 392.0), (612.0, 266.0), (720.0, 256.0)], turned: (6, 30.0), way: (340.0, 250.0), further: (-27.0, -8.0), window: [613.0, 345.0, 21.0, 25.0], up: true },
    ],
];

impl Scrap {
    /// It with that corner gone, and the corner, turned back on it.
    fn cut(&self) -> (Path, Path) {
        let (at, far) = self.turned;
        let n = self.run.len();
        let (Some(c), Some(a), Some(b)) = (self.run.get(at), self.run.get((at + n - 1) % n), self.run.get((at + 1) % n)) else { return (self.with_window(&flat(self.run)), Path::default()) };
        let on = |to: &P, far: f32| {
            let long = (to.0 - c.0).hypot(to.1 - c.1).max(1.0);
            (c.0 + (to.0 - c.0) / long * far, c.1 + (to.1 - c.1) / long * far)
        };
        // Not the same each way: it's how it was put down, not how it was measured.
        let (p, q) = (on(a, far), on(b, far * 0.8));
        let mut run = self.run.to_vec();
        run.splice(at..=at, [p, q]);
        let (dx, dy) = (q.0 - p.0, q.1 - p.1);
        let k = ((c.0 - p.0) * dx + (c.1 - p.1) * dy) / (dx * dx + dy * dy).max(1e-3);
        let foot = (p.0 + dx * k, p.1 + dy * k);
        (self.with_window(&Path::of(run)), flat(&[p, q, (2.0 * foot.0 - c.0, 2.0 * foot.1 - c.1)]))
    }

    fn with_window(&self, path: &Path) -> Path {
        let [x, y, w, h] = self.window;
        less(&right_way(path.clone()), &flat(&[(x, y + 0.8), (x + w, y), (x + w - 0.6, y + h), (x + 0.4, y + h - 0.8)]))
    }

    /// Its shutter, `a` round from shut (radians): where that has it, and whether it's the lining of it that's seen.
    fn shutter(&self, a: f32) -> (Path, bool) {
        let [x, y, w, h] = self.window;
        let long = if self.up { h } else { w };
        // Nearer us as it comes over, and so bigger.
        let (out, big) = (long * a.cos(), 1.0 + 0.16 * a.sin());
        let path = if self.up { [(x, y), (x + w, y), (x + w * 0.5 * (1.0 + big), y + out), (x + w * 0.5 * (1.0 - big), y + out)] } else { [(x, y), (x + out, y + h * 0.5 * (1.0 - big)), (x + out, y + h * 0.5 * (1.0 + big)), (x, y + h)] };
        (flat(&path), a > FRAC_PI_2)
    }
}

/// Where the mark's scrap of chalk is.
const TAG: P = (487.0, 351.0);

impl Sedge {
    /// Which of the two pieces is changing, which each of them is and was, and how many frames since it began to.
    fn crops(&mut self, air: &Air) -> (usize, [usize; 2], usize, f32) {
        let c = air.cue;
        let turn = c.beat / 32;
        // Always another than it was: one on, or two, whichever this play has.
        let kind = |side: u32, turn: u32| ((air.chance(200 + side) * 3.0) as usize + (turn + side) as usize / 2 * (1 + (air.chance(210 + side) * 2.0) as usize)) % 3;
        let crop = &mut self.crop;
        let jumped = !(0.0..1.0).contains(&(c.t - crop.seen));
        crop.seen = c.t;
        if jumped || crop.turn.is_none() {
            (crop.turn, crop.began) = (Some(turn), None);
        }
        let was = crop.turn.unwrap_or(turn);
        if was != turn && crop.began.is_none() && (c.kick > 0.55 || c.beat % 32 >= 4) {
            crop.began = Some(c.t);
        }
        let since = crop.began.map_or(0.0, |b| (c.t - b) as f32 * 30.0 * 12.0 / swing(air));
        // One of the two at a time, and it's the other's turn next.
        let which = (turn % 2) as usize;
        if since > 16.0 {
            (crop.turn, crop.began) = (Some(turn), None);
            return (which, [kind(0, turn), kind(1, turn)], 0, 99.0);
        }
        let mut now = [kind(0, was), kind(1, was)];
        let before = now[which];
        if crop.began.is_some() {
            now[which] = kind(which as u32, turn);
        }
        (which, now, before, if crop.began.is_some() { since } else { 99.0 })
    }

    fn cropped(&mut self, s: &mut Stage, air: &Air) {
        let (which, now, before, since) = self.crops(air);
        let (mut d, _) = self.desk(s);
        let bare = air.bare.clamp(0.0, 1.0);
        let small = d.papers.is_none();
        // One's shutter goes with the kick, and the other's with the snare: it swings in a little, and it's let go.
        let struck = [air.cue.kick, air.cue.snap].map(|v| v.clamp(0.0, 1.0));
        for (side, now) in now.into_iter().enumerate() {
            let mut put_down = |kind: usize, off: f32| {
                let Some(scrap) = CROPS.get(side).and_then(|c| c.get(kind)) else { return };
                let off = off.max(bare);
                if off >= 1.0 {
                    return;
                }
                let (path, back) = scrap.cut();
                let (dx, dy) = if small { (0.0, 0.0) } else { scrap.further };
                let m = Map::shift(scrap.way.0 * off + dx, scrap.way.1 * off + dy);
                d.shade(&path, &m, if off > 0.0 { FLIES } else { LIES * 1.5 });
                d.rim(&path, &m);
                d.face(Stock::Black, &path, &m);
                d.lay_flat(Stock::Lining, &back, &m, LIES);
                let a = PI * (0.90 - 0.30 * struck.get(side).copied().unwrap_or(0.0));
                let (shutter, lining) = scrap.shutter(a);
                d.shade(&shutter, &m, LIES * (1.0 + a.sin()));
                d.face(if lining { Stock::Lining } else { Stock::Black }, &shutter, &m);
                d.s.fill(&shutter, &m, faint(BLACK, 0.5 * a.sin().powi(2)));
            };
            if side == which && since < 12.0 {
                put_down(before, go(since));
                put_down(now, 1.0 - go(since - 8.0));
            } else {
                put_down(now, 0.0);
            }
        }
    }

    /// The channel's name in the corner, on a scrap of chalk: and the mouse on the H, its tail down the 1. It's asleep when the song's quiet.
    fn corner(&mut self, s: &mut Stage, much: f32, air: &Air) {
        if much <= 0.0 {
            return;
        }
        let (mut d, cuts) = self.desk(s);
        let c = air.cue;
        // It rests with its corner in the corner of title safe.
        let off = (1.0 - go(much * MOVE)) * 165.0;
        let m = Map::shift(TAG.0 + off, TAG.1);
        let tag = flat(&[(3.0, 0.0), (72.0, 2.0), (87.0, 14.0), (85.0, 77.0), (0.0, 79.0)]);
        d.lay_flat(Stock::Chalk, &tag, &m, if off > 0.0 { FLIES } else { LIES });
        let cap = 27.0;
        for l in [&cuts.p, &cuts.h[3], &cuts.one] {
            let m = put(12.0, 34.0, cap, 0.0).then(m);
            d.s.fill(l, &m.then(Map::shift(0.8, 0.9)), faint(BLACK, 0.3));
            d.s.fill(l, &m, BLACK);
        }
        // How loud it is is how far up it holds its nose; and a kick has its ears up.
        let loud = c.loud.clamp(0.0, 1.0);
        let (at, k) = ((12.0 + 1.28 * cap + m.0[2], 34.4 + m.0[5] - 2.5 * c.kick.clamp(0.0, 1.0)), cap * 1.5);
        let up = ((loud - 0.15) * 1.6).clamp(0.0, 1.0);
        // Further apart than they'd be if there were more of it to see.
        let ears = [-0.34, 0.40].map(|a| (a + 0.10 * up, 0.92 - 0.26 * c.kick.clamp(0.0, 1.0) * up));
        let pose = Pose { nose: 0.26 - 0.62 * up, ears, eye: if loud > 0.12 { 1.6 } else { 0.0 }, tail: 0.0, bend: 0.0 };
        let hang = [(at.0 + 0.13 * k, at.1 - 0.10 * k), (12.0 + 2.27 * cap + m.0[2], at.1 + 1.0), (12.0 + 2.29 * cap + m.0[2], at.1 + 15.0), (12.0 + 2.40 * cap + m.0[2], at.1 + 21.0)];
        d.s.fill(&Path::ribbon(&hang, |_| 1.5), &Map::ID, BLACK);
        d.near = k / CAP;
        d.at = (0.0, 0.0);
        let to = ((at.0 - 320.0) / d.near, (at.1 - 240.0) / d.near);
        d.mouse(cuts, to, &pose, 0.0);
    }
}

impl Desk<'_> {
    /// The chalk in the middle of black paper, which shows along where it's cut: what tells it from a video that's as dark as it is.
    fn rim(&mut self, path: &Path, m: &impl Place) {
        if self.papers.is_some() {
            let path = path.moved(m);
            let all = [(-1.1, -0.6), (1.1, -0.6), (0.0, -1.2), (0.0, 1.2)].into_iter().fold(Path::default(), |all, (x, y)| all.and(path.moved(&Map::shift(x, y))));
            self.s.fill(&all, &Map::ID, RIM);
        }
    }

    /// Words down from `y`.
    fn say(&mut self, said: &Said, (x, y): P, stock: Stock, m: &impl Place) {
        for (i, line) in said.lines.iter().enumerate() {
            let path = line.moved(&put(x, y + i as f32 * said.size * PITCH, said.size, 0.0)).moved(m);
            if said.size > 15.0 && stock == Stock::Black {
                self.s.fill(&path, &Map::shift(1.0, 1.2), faint(BLACK, 0.3));
            }
            self.s.fill(&path, &Map::ID, stock.color());
        }
    }
}

/// Words set and cut out: how tall their capitals are, and each line of them, in capitals.
struct Said {
    size: f32,
    lines: Vec<Path>,
    /// How wide the widest of them is, in the picture's units.
    wide: f32,
}

impl Said {
    fn high(&self) -> f32 {
        (self.lines.len() as f32 * PITCH - PITCH + 1.0).max(0.0) * self.size
    }
}

/// How far it is from one line to the next, in capitals.
const PITCH: f32 = 1.45;

/// What he's cut out lately, by what it says and what it had to fit: it's a while's work, and it's up for a while.
#[derive(Default)]
struct Drawer(Vec<(String, [i32; 4], Rc<Said>)>);

impl Drawer {
    /// `text` in up to `most` lines in a box this wide and this high: as big as that lets it be, from `cap` down to `least`; and cut short past that.
    fn set(&mut self, text: &str, cap: f32, least: f32, (wide, high): P, most: usize) -> Rc<Said> {
        let fit = [(cap * 8.0) as i32, (least * 8.0) as i32, wide as i32, most as i32];
        if let Some((.., said)) = self.0.iter().find(|(t, f, _)| *f == fit && t == text) {
            return said.clone();
        }
        // A size at which it couldn't be got in even with every line full isn't tried: that's a lot of lines to have broken.
        let all = word(look::cast_for(text, &CUT), text, 0.02).wide;
        let rows = |size: f32| (((high / size - 1.0) / PITCH + 1.0).floor()).clamp(1.0, most as f32);
        let mut size = cap;
        while size > least && (all - 0.5 * (rows(size) - 1.0)) * size > rows(size) * wide {
            size = (size * 0.93).max(least);
        }
        let (size, set) = loop {
            let set = look::wrapped(&CUT, text, wide / size, 0.02);
            if set.len() <= most && (set.len() as f32 * PITCH - PITCH + 1.0) * size <= high && set.iter().all(|w| w.wide * size <= wide + 0.5) {
                break (size, set);
            }
            if size <= least {
                break (least, vec![look::fitted(&CUT, text, least, least, wide, 0.02).0]);
            }
            size = (size * 0.93).max(least);
        };
        // Nothing's cut finer than a knife can turn.
        let said = Rc::new(Said { size, wide: set.iter().map(|w| w.wide * size).fold(0.0, f32::max), lines: set.iter().map(|w| faceted(&w.path(), (0.55 + 0.022 * size) / size.max(1.0))).collect() });
        if self.0.len() >= 24 {
            self.0.clear();
        }
        self.0.push((text.to_string(), fit, said.clone()));
        said
    }
}

// --- Credits ------------------------------------------------------------------------------------------------------------------------------

/// The door he cuts in the video: its hinge, its top, how wide it is and how tall. The one at a song's end is bigger, and the dark in it is.
/// Open, what's on its back is in title safe, and so is what's in the hole; and the bigger one's clear of the mark.
const DOOR: [f32; 4] = [327.0, 314.0, 272.0, 126.0];
const LAST_DOOR: [f32; 4] = [327.0, 64.0, 272.0, 280.0];
/// How far round it's opened: not all the way, so its far edge stands off the picture.
const AJAR: f32 = 0.955;

/// How far off the picture somebody's looking at it from, for what opens out of it.
const EYE: f32 = 1100.0;

/// A door in the picture, open by `a` (radians), hung on its left side.
#[derive(Clone, Copy)]
struct Hung {
    door: [f32; 4],
    a: f32,
}

impl Place for Hung {
    /// From how far along the door it is from its hinge, and how far down it, to where that's seen.
    fn at(&self, (u, v): P) -> P {
        let [x, y, _, tall] = self.door;
        let k = 1.0 / (1.0 - u * self.a.sin() / EYE);
        let mid = tall / 2.0;
        (x + u * self.a.cos() * k, y + mid + (v - mid) * k)
    }
}

impl Hung {
    /// And back: how far along it what's seen in a column of the picture is, and how much of its height one of the picture's units is there.
    fn back(&self, px: f32) -> (f32, f32) {
        let (sin, cos) = self.a.sin_cos();
        let far = px - self.door[0];
        let u = far / (cos + far * sin / EYE).max(1e-3);
        (u, 1.0 - u * sin / EYE)
    }
}

impl Sedge {
    fn door(&mut self, s: &mut Stage, lines: &Lines, t: f32, left: f32, air: &Air) {
        let per = 30.0 * 12.0 / swing(air);
        let (f, last) = (t * per, left * per);
        let door = if lines.closing { LAST_DOOR } else { DOOR };
        let [x, y, wide, tall] = door;
        // It's cut round on three sides, and then it opens; and it's shut again at the end.
        let open = go(f - 8.0) * (1.0 - go(8.0 - last));
        // Cut by eye: none of its sides is quite level, or quite upright.
        let lean = 3.0 + tall * 0.022;
        let corners = [(0.0, lean), (wide - 4.0, 0.0), (wide, tall - lean * 0.8), (0.0, tall)];
        let leaf = flat(&corners);
        if open <= 0.0 {
            if f < 8.0
                && let Some(cut) = part(&corners.map(|c| (x + c.0, y + c.1)), go(f * MOVE / 6.0))
            {
                s.fill(&Path::ribbon(&cut, |_| 4.0), &Map::ID, RIM);
                s.fill(&Path::ribbon(&cut, |_| 2.6), &Map::ID, BLACK);
            }
            return;
        }
        // A kick's felt in it, a little.
        let hung = Hung { door, a: open * PI * (AJAR - 0.010 * air.cue.kick.clamp(0.0, 1.0)) };
        let facing = hung.a.cos() > 0.0;
        // What of the video's on it, before there's a hole there.
        let (w, h) = (s.w, s.h);
        let (l, top) = (x as usize, y as usize);
        let (cw, ch) = ((wide as usize).min(w.saturating_sub(l)), (tall as usize).min(h.saturating_sub(top)));
        let on_it: Vec<[u8; 4]> = if facing && cw > 0 && ch > 0 && (s.k - 1.0).abs() < 0.01 { s.pixels().as_chunks::<4>().0.chunks_exact(w).skip(top).take(ch).flat_map(|row| row[l..l + cw].iter().copied()).collect() } else { Vec::new() };
        let much = self.much;
        let pad = 18.0;
        let room = wide - pad * 2.0;
        // What's on the door's back, down from its top; and what's in the hole, in chalk.
        let (title, artist, small) = if lines.closing {
            (self.drawer.set(lines.title, 60.0, 13.0, (room, 138.0), 4), self.drawer.set(lines.artist, 17.0, 10.0, (room, 40.0), 2), self.drawer.set(lines.source, 11.5, 8.5, (room, 30.0), 2))
        } else {
            (self.drawer.set(lines.title, 36.0, 11.5, (room, 61.0), 3), self.drawer.set(lines.artist, 14.0, 9.0, (room, 23.0), 2), self.drawer.set(lines.source, 12.5, 9.0, (TAG.0 - 10.0 - x - pad, 74.0), 4))
        };
        let by = self.drawer.set(lines.by, 13.0, 9.0, (room, 30.0), 2);
        {
            let (mut d, cuts) = self.desk(s);
            let hole = leaf.moved(&Map::shift(x, y));
            // The lamp's on the two sides of the cut that face it.
            for (dx, dy) in [(1.7, 1.9), (0.0, -0.7)] {
                d.s.fill(&hole, &Map::shift(dx, dy), RIM);
            }
            d.face(Stock::Black, &hole, &Map::ID);
            let at = (x + pad, y + pad + 2.0);
            if lines.closing {
                d.in_the_dark(cuts, (x + 168.0, y + tall - 34.0), air);
                d.say(&by, at, Stock::Chalk, &Map::ID);
            } else {
                d.say(&small, at, Stock::Chalk, &Map::ID);
            }
        }
        if !lines.closing {
            self.corner(s, much, air);
        }
        let (mut d, _) = self.desk(s);
        // Its shadow's the further from it the further out it stands.
        let shadow = corners.map(|c| {
            let ((sx, sy), out) = (hung.at(c), 3.0 + c.0 * hung.a.sin() * 0.20);
            (sx + out.min(20.0), sy + out.min(20.0) * 1.15)
        });
        d.s.fill(&flat(&shadow), &Map::ID, faint(BLACK, 0.3));
        if facing {
            // The chalk in the middle of it shows along where it's cut; and inside that there's the video, darker as it's turned from the lamp.
            d.s.fill(&leaf, &hung, RIM);
            if on_it.len() == cw * ch && !on_it.is_empty() {
                // It's one place along the door all the way down a column of the picture, so that's worked out once for each: how far down the
                // picture the door's there, and what of the video's on it.
                let far = hung.at((wide, 0.0)).0;
                let columns: Vec<(usize, f32, f32, f32)> = (l..w.min(far.max(0.0) as usize))
                    .map(|px| hung.back(px as f32 + 0.5))
                    .map(|(u, k)| {
                        let k = k.max(0.05);
                        let along = (u / wide).clamp(0.0, 1.0);
                        let down = |from: f32, to: f32| y + tall / 2.0 + (lerp(from, to, along) - tall / 2.0) / k;
                        ((u.max(0.0) as usize).min(cw - 1), k, down(corners[0].1, corners[1].1) + 0.6, down(corners[3].1, corners[2].1) - 0.6)
                    })
                    .collect();
                let lit = ((1.0 - 0.35 * hung.a.sin()) * 256.0) as u32;
                let dimmed = |v: u8| ((u32::from(v) * lit) >> 8) as u8;
                for (py, row) in d.s.pixels_mut().as_chunks_mut::<4>().0.chunks_exact_mut(w).enumerate() {
                    let at = py as f32 + 0.5;
                    for (p, (u, k, from, to)) in row.iter_mut().skip(l).zip(&columns) {
                        if at > *from && at < *to {
                            let v = (tall / 2.0 + (at - y - tall / 2.0) * k).max(0.0) as usize;
                            if let Some([b, g, r, _]) = on_it.get(v.min(ch - 1) * cw + u) {
                                *p = [dimmed(*b), dimmed(*g), dimmed(*r), 255];
                            }
                        }
                    }
                }
            }
            return;
        }
        if hung.a.cos() < -0.02 {
            d.face(Stock::Lining, &leaf, &hung);
            let page = Page(hung);
            let mut down = pad + 2.0;
            let rows = [&title, &artist, &small];
            for said in rows.into_iter().take(2).filter(|said| said.wide > 0.0) {
                d.say(said, (pad, down), Stock::Black, &page);
                down += said.high() + if lines.closing { 20.0 } else { 14.0 };
            }
            if lines.closing {
                d.say(&small, (pad, tall - pad - lean - small.high()), Stock::Black, &page);
            }
            let dim = 0.45 * hung.a.sin();
            if dim > 0.02 {
                d.s.fill(&leaf, &hung, faint(BLACK, dim));
            }
        }
    }
}

/// The back of a door, to be written on: across it from its far side.
struct Page(Hung);

impl Place for Page {
    fn at(&self, (x, y): P) -> P {
        self.0.at((self.0.door[2] - x, y))
    }
}

impl Desk<'_> {
    /// The mouse in the dark: its ears, and its eye.
    fn in_the_dark(&mut self, cuts: &Cuts, at: P, air: &Air) {
        let c = air.cue;
        self.near = 2.15;
        self.edged = false;
        self.at = (0.0, 0.0);
        let to = ((at.0 - 320.0) / self.near, (at.1 - 240.0) / self.near);
        // It shuts its eye now and then, for as long as anybody does.
        let blink = (c.t * 0.31 + f64::from(air.chance(41))).fract() < 0.04;
        let ears = SITS.ears.map(|(a, k)| (a, k - 0.20 * c.snap.clamp(0.0, 1.0)));
        let pose = Pose { ears, eye: if blink { 0.0 } else { 1.5 }, tail: 0.0, ..SITS };
        let o = self.on(pose.body(to)).map();
        let k = CAP * self.near;
        if !blink {
            let behind = flat(&[(0.44, 0.44), (0.51, 0.44), (0.51, 0.52), (0.44, 0.52)]).moved(&Map::shift(-BELLY.0, -BELLY.1).then(Map::scale(k, k)));
            self.s.fill(&behind, &o, CHALK);
        }
        self.mouse(cuts, to, &pose, 0.0);
    }
}

// --- A fact -------------------------------------------------------------------------------------------------------------------------------

/// How wide the slab one's on is, at the most: with the mouse that shoves it, short of the mark.
const SLAB: f32 = 344.0;

impl Sedge {
    fn slab(&mut self, s: &mut Stage, text: &str, t: f32, left: f32, air: &Air) {
        let per = 30.0 * 12.0 / swing(air);
        let (f, last) = (t * per, left * per);
        let said = self.drawer.set(text, 14.0, 9.0, (SLAB - 44.0, 90.0), 4);
        let wide = (said.wide + 46.0).max(200.0);
        let high = said.high();
        let tall = (high + 44.0).max(84.0);
        let to_x = 46.0;
        // Over nobody's face: how much of one there'd be under it, with its top at `y`.
        let on = |y: f32| -> f32 {
            let over = |((hx, hy), across): &(P, f32)| {
                let r = across / 2.0;
                let w = (to_x + wide + 100.0).min(hx + r) - (to_x - 6.0).max(hx - r);
                w.max(0.0) * ((y + tall + 6.0).min(hy + r) - (y - 34.0).max(hy - r)).max(0.0)
            };
            air.heads.iter().map(over).sum()
        };
        // The first place it can go that's clear, or the clearest there is.
        let best = [60.0, 400.0 - tall, 180.0].into_iter().min_by(|a, b| on(*a).total_cmp(&on(*b))).unwrap_or(60.0);
        let shelf = match self.fact {
            Some(shelf) if t >= 0.1 && t >= shelf.went => shelf,
            _ => Shelf { was: best, now: best, went: 0.0 },
        };
        // If somebody's come to be behind it since, it's shoved along to where there's nobody; and then it's let be for a while.
        let blocked = on(shelf.now) > 600.0 && on(best) < on(shelf.now) * 0.4;
        let shelf = if blocked && t > 1.2 && t - shelf.went > 2.5 && last > 32.0 { Shelf { was: shelf.now, now: best, went: t } } else { shelf };
        self.fact = Some(shelf);
        let shift = (t - shelf.went) * per;
        let y = lerp(shelf.was, shelf.now, go(shift));
        let (mut d, cuts) = self.desk(s);
        // Shoved in, five times; and out again by the same side it was going to.
        let shoves = [0.0, 8.0, 12.0, 20.0, 24.0];
        let come: f32 = shoves.iter().map(|at| go(f - at)).sum::<f32>() / 5.0;
        let gone: f32 = [28.0, 20.0, 16.0, 8.0].iter().map(|at| go(at - last)).sum::<f32>() / 4.0;
        let x = to_x + (1.0 - come) * (650.0 - to_x) - gone * (to_x + wide + 260.0);
        let moving = shoves.iter().any(|at| (0.0..MOVE).contains(&(f - at))) || [28.0, 20.0, 16.0, 8.0].iter().any(|at| (0.0..MOVE).contains(&(at - last))) || shelf.was != shelf.now && shift < MOVE;
        let m = Map::shift(x, y);
        // There's a bite out of it, and it's where a mouth would be.
        let mouth = tall - 27.0;
        let slab = flat(&[(2.0, 3.0), (wide - 3.0, 0.0), (wide, mouth - 20.0), (wide - 15.0, mouth - 13.0), (wide - 21.0, mouth + 1.0), (wide - 13.0, mouth + 15.0), (wide + 1.0, tall - 6.0), (wide, tall), (0.0, tall - 2.0)]);
        d.shade(&slab, &m, if moving { FLIES } else { LIES * 1.5 });
        d.rim(&slab, &m);
        d.face(Stock::Black, &slab, &m);
        d.say(&said, (20.0, (tall - high) / 2.0), Stock::Chalk, &m);
        let pose = if moving {
            Pose { nose: 0.20, ears: SITS.ears.map(|(a, k)| (a + 0.25, k)), bend: 0.02, ..SITS }
        } else {
            // It's still while it's being read, but for an ear.
            let flick = go((f - 80.0) % 60.0) * (1.0 - go((f - 80.0) % 60.0 - 8.0));
            Pose { ears: [SITS.ears[0], (SITS.ears[1].0 + 0.22 * flick * f32::from(u8::from(f > 80.0)), SITS.ears[1].1)], ..SITS }
        };
        let at = (x + wide + 40.0, y + tall - 1.0);
        d.outlined(cuts, at, &pose);
        d.mouse(cuts, at, &pose, if moving { FLIES } else { LIES });
    }

    /// The song's stopped: the H's lost its pipe, and what's left of it says so. The mouse is asleep against the pipe.
    fn stopped(&mut self, s: &mut Stage, text: &str, air: &Air) {
        let small = s.small();
        let said = self.drawer.set(text, 29.0, 12.0, (226.0, 40.0), 1);
        let (mut d, cuts) = self.desk(s);
        let sheet = if small { flat(&[(128.0, -40.0), (520.0, -40.0), (500.0, 540.0), (146.0, 540.0)]) } else { flat(&[(152.0, -40.0), (508.0, -40.0), (490.0, 540.0), (166.0, 540.0)]) };
        d.shade(&sheet, &Map::ID, FLIES);
        d.cloth(&sheet, &Map::ID);
        let (cap, left, top) = if small { (330.0, 196.0, 74.0) } else { (214.0, 232.0, 70.0) };
        for bar in [flat(&[(0.0, 0.004), (0.298, 0.001), (0.300, 0.999), (-0.002, 0.998)]), flat(&[(0.492, 0.0), (0.79, -0.003), (0.788, 1.001), (0.490, 1.0)])] {
            d.lay_flat(Stock::Black, &bar.moved(&put(0.0, 0.0, cap, 0.0)), &Map::shift(left, top), LIES);
        }
        if small {
            return;
        }
        d.say(&said, (left, top + cap + 21.0), Stock::Black, &Map::ID);
        // The pipe stands where it was put, and the mouse has its nose on its feet.
        let floor = 440.0;
        let pipe = flat(&[(0.0, 0.0), (0.19, 0.001), (0.193, 0.28), (-0.002, 0.281)]).moved(&put(0.0, 0.0, cap, 0.0));
        d.lay_flat(Stock::Black, &pipe, &Map::shift(left - 3.0, floor - 0.28 * cap), LIES);
        let breath = go(((air.cue.t * 30.0) % 96.0) as f32) - go(((air.cue.t * 30.0) % 96.0) as f32 - 48.0);
        let pose = Pose { nose: 0.30, ears: [(-0.42 + 0.03 * breath, 0.97), (-0.10 + 0.03 * breath, 0.95)], eye: 0.0, tail: 0.5, bend: -0.09 };
        d.mouse(cuts, (left + 0.193 * cap + 62.0, floor), &pose, LIES);
    }
}

impl Desk<'_> {
    /// A rim of chalk behind the mouse, over a video.
    fn outlined(&mut self, cuts: &Cuts, at: P, pose: &Pose) {
        let k = CAP * self.near;
        let mut all = cuts.drop.moved(&Map::shift(-BELLY.0, -BELLY.1).then(Map::scale(k, k))).moved(&self.on(pose.body(at)).map());
        for (i, tall) in TALL.map(|t| t * k * CREASE).into_iter().enumerate() {
            let w = EAR * k / 2.0;
            all = all.and(flat(&[(-w, -tall), (w, -tall), (w, 0.0), (-w, 0.0)]).moved(&self.on(pose.ear(at, i)).map()));
        }
        self.rim(&right_way(all), &Map::ID);
    }
}

impl House for Sedge {
    fn ident(&self, n: usize) -> Span {
        // By the slowest and the quickest a song has it: when they begin and end, and when they cover it whichever it is.
        let covers = match n {
            0 => (-1.21, 1.40),
            1 => (-1.09, 1.45),
            2 => (-1.21, 1.82),
            _ => (-1.21, 1.51),
        };
        Span { before: 1.59, after: 2.39, covers }
    }

    fn lay(&mut self, s: &mut Stage, n: usize, t: f32, air: &Air) {
        let f = t * 30.0 * 12.0 / swing(air) + 36.0;
        // Whatever it's gone by, that's when it's all gone.
        if !(-8.0..102.0).contains(&f) {
            return;
        }
        match n {
            0 => self.scraps(s, f, air),
            1 => self.keys(s, f, air),
            2 => self.quiet(s, f, air),
            _ => self.street(s, f, air),
        }
    }

    fn treat(&mut self, s: &mut Stage, air: &Air) {
        self.cropped(s, air);
    }

    fn credits(&mut self, s: &mut Stage, lines: &Lines, t: f32, left: f32, air: &Air) {
        self.door(s, lines, t, left, air);
    }

    fn fact(&mut self, s: &mut Stage, text: &str, t: f32, left: f32, air: &Air) {
        self.slab(s, text, t, left, air);
    }

    fn bug(&mut self, s: &mut Stage, much: f32, air: &Air) {
        self.much = much;
        self.corner(s, much, air);
    }

    fn paused(&mut self, s: &mut Stage, text: &str, air: &Air) {
        self.stopped(s, text, air);
    }

    fn mark(&self) -> Mark {
        Mark { ink: BLACK, paper: CHALK, cast: &CUT }
    }
}
