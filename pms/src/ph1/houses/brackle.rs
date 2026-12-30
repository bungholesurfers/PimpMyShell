//! Brackle Visual Aids: films for schools. Each of its idents shows one ordinary thing, under one calm sentence, and gets out of hand, which
//! the sentence never mentions.
//!
//! What it keeps to:
//! - umber, orange, ochre, cream, brick and boxwood, flat as enamel, with a cream line round everything. Nothing's black, nothing's shaded, and
//!   nothing's ever blue or green: a print of a film loses those first, so there never were any.
//! - Nothing moves unless what moved it can be seen. What's pushed goes at one speed and stops dead; what falls falls, and bounces once.
//! - The pointer comes in from the right, and nobody's holding it.

use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::rc::Rc;

use super::super::house::{Air, House, Lines, Mark, Span};
use super::super::look::{DROP, Kept, WIDE, cast_for, fitted, logo, wrapped};
use crate::feed::fonts::{Cast, Cut, NORMAL};
use crate::feed::motion::ease::{chance, frames, lerp, span};
use crate::feed::motion::ink::{Eye, Path, put};
use crate::feed::motion::letters::{Set, Word, word};
use crate::feed::motion::{How, Stage, faint};
use crate::feed::pic::{Rgb, mix};
use crate::feed::safe;
use crate::feed::shape::{Map, P};
use crate::lang::ph1 as t;

const UMBER: Rgb = [58, 36, 22];
const ORANGE: Rgb = [216, 98, 27];
const OCHRE: Rgb = [226, 160, 47];
const CREAM: Rgb = [243, 228, 195];
const BRICK: Rgb = [158, 58, 30];
const BOXWOOD: Rgb = [184, 138, 88];

/// Its sentences.
static SENTENCE: Cast = Cast { role: "Brackle's sentences", cuts: &[Cut::new("Georgia", 700, NORMAL), Cut::new("Cambria", 700, NORMAL), Cut::new("Times New Roman", 700, NORMAL)], track: 0.0 };
/// Its figures, and what things are labeled with.
static LABEL: Cast = Cast { role: "Brackle's labels", cuts: &[Cut::new("Georgia", 400, NORMAL).italic(), Cut::new("Cambria", 400, NORMAL).italic(), Cut::new("Times New Roman", 400, NORMAL).italic()], track: 0.0 };

/// Where words may be, in units: left, top, right and bottom.
const SAFE: [f32; 4] = {
    let r = safe::title(640, 480);
    [r.x as f32, r.y as f32, r.right() as f32, r.bottom() as f32]
};

/// Where the bench's top is, in the idents: as high as has its sentence where words may be, and it goes on from there to the foot of the picture. A
/// set's picture is seen whole, and it's lower there.
fn top_of_bench(small: bool) -> f32 {
    if small { 400.0 } else { 380.0 }
}

/// The line the bench's sentence stands on, with room under it for what hangs below one; and how wide it may be.
const BASELINE: f32 = SAFE[3] - 7.0;
const SENTENCE_WIDE: f32 = 448.0;

/// How fast whatever's pushed goes, in units a second; and how fast whatever falls gets faster.
const PUSH: f32 = 2000.0;
const FALL: f32 = 1500.0;

pub(in super::super) struct Brackle {
    mouse: Mouse,
    turns: Turns,
    iron: Option<Iron>,
    glass: Option<(u32, u32, Vec<Shard>)>,
    loaf: Option<Loaf>,
    grain: Vec<[Grain; GRAIN]>,
    seen: Seen,
}

pub(in super::super) fn new() -> Brackle {
    Brackle { mouse: Mouse::new(), turns: Turns::default(), iron: None, glass: None, loaf: None, grain: grain(), seen: Seen::default() }
}

// --- What everything's made of ----------------------------------------------------------------------------------------------------------------

/// `path`, and `by` more all round it.
fn stouter(path: &Path, by: f32) -> Path {
    path.clone().and(edge_of(path, by))
}

/// The line round `path`, `by` to each side of its edge.
fn edge_of(path: &Path, by: f32) -> Path {
    let area = |run: &[P]| (0..run.len()).map(|i| (run[i], run[(i + 1) % run.len()])).map(|(a, b)| a.0 * b.1 - b.0 * a.1).sum::<f32>();
    let way = if path.runs.iter().map(|r| area(r)).sum::<f32>() < 0.0 { -1.0 } else { 1.0 };
    let mut out = Path::default();
    for run in &path.runs {
        let run: Vec<P> = run.iter().enumerate().filter(|(i, p)| { let q = run[(i + 1) % run.len()]; (p.0 - q.0).hypot(p.1 - q.1) > 1e-4 }).map(|(_, p)| *p).collect();
        let n = run.len();
        if n < 3 {
            continue;
        }
        // To either side of each corner, as far out as keeps the line as wide where it turns.
        let side = |k: f32| -> Vec<P> {
            (0..n)
                .map(|i| {
                    let (a, b, c) = (run[(i + n - 1) % n], run[i], run[(i + 1) % n]);
                    let unit = |a: P, b: P| { let (x, y) = (b.0 - a.0, b.1 - a.1); let l = x.hypot(y).max(1e-6); (x / l, y / l) };
                    let (u, v) = (unit(a, b), unit(b, c));
                    let m = unit((0.0, 0.0), (u.0 + v.0, u.1 + v.1));
                    let k = k / (m.0 * u.0 + m.1 * u.1).max(0.55);
                    (b.0 + m.1 * k, b.1 - m.0 * k)
                })
                .collect()
        };
        let (one, mut two) = (side(by), side(-by));
        let turn = (area(&one) - area(&two)) * way;
        two.reverse();
        let (mut one, mut two) = (one, two);
        if turn < 0.0 {
            one.reverse();
            two.reverse();
        }
        out.runs.push(one);
        out.runs.push(two);
    }
    out
}

/// Something in enamel: `c`, with a cream line round it, `line` wide in the picture.
fn enamel(s: &mut Stage, path: &Path, m: &Map, c: Rgb, line: f32) {
    let path = path.moved(m);
    let line = if s.small() { line.max(0.8 / s.k) } else { line };
    s.fill(&stouter(&path, line), &Map::ID, CREAM);
    s.fill(&path, &Map::ID, c);
}

/// Where something is that goes from each place to the next at one speed, being at each at its time; and waits at the last.
fn led(t: f32, by: &[(f32, P)]) -> P {
    let Some(first) = by.first() else { return (0.0, 0.0) };
    if t <= first.0 {
        return first.1;
    }
    for two in by.windows(2) {
        if t < two[1].0 {
            let k = span(t, two[0].0, two[1].0 - two[0].0);
            return (lerp(two[0].1.0, two[1].1.0, k), lerp(two[0].1.1, two[1].1.1, k));
        }
    }
    by[by.len() - 1].1
}

/// How far on something is that's tapping: there at `at`, in a frame, and back in two.
fn tap(t: f32, at: f32) -> f32 {
    let k = t - at;
    if k < -frames(1.0) { 0.0 } else if k < 0.0 { 1.0 + k / frames(1.0) } else { (1.0 - k / frames(2.0)).max(0.0) }
}

/// The pointer, its rubber's end at `tip`: a boxwood stick that goes on past the picture's right, `turn` down from level as it goes.
fn pointer(s: &mut Stage, tip: P, turn: f32) {
    let m = put(tip.0, tip.1, 1.0, turn);
    let (thin, thick) = if s.small() { (10.0, 14.0) } else { (4.0, 8.0) };
    let stick = Path::of(vec![(12.0, -thin / 2.0), (760.0, -thick / 2.0), (760.0, thick / 2.0), (12.0, thin / 2.0)]);
    let rubber = if s.small() { Path::rect(0.0, -12.0, 30.0, 24.0) } else { Path::of(vec![(0.0, -4.0), (2.5, -6.5), (18.0, -7.5), (18.0, 7.5), (2.5, 6.5), (0.0, 4.0)]) };
    let both = stouter(&stick.moved(&m), 2.6).and(stouter(&rubber.moved(&m), 2.6));
    s.fill(&both, &Map::ID, CREAM);
    s.fill(&stick, &m, BOXWOOD);
    s.fill(&rubber, &m, BRICK);
}

/// The bench, moved by `by`: its sentence on it, and at its right what there is to be said in figures.
fn bench(s: &mut Stage, by: P, sentence: &str, note: &str) {
    const NOTE: f32 = 13.0;
    let m = Map::shift(by.0, by.1);
    let (wide, top) = (s.wide(), top_of_bench(s.small()));
    s.fill(&Path::rect(0.0, top, wide, 481.0 - top), &m, UMBER);
    s.fill(&Path::rect(0.0, top, wide, if s.small() { 10.0 } else { 3.0 }), &m, CREAM);
    if s.small() {
        // All a set can say is that there's a sentence.
        s.fill(&Path::rect(64.0, 432.0, 16.0 * sentence.chars().count() as f32, 14.0), &m, CREAM);
        return;
    }
    let mut room = SENTENCE_WIDE;
    if !note.is_empty() {
        let w = word(cast_for(note, &LABEL), note, 0.02);
        let x = SAFE[2] - w.wide * NOTE;
        room = room.min(x - 20.0 - SAFE[0]);
        s.fill(&w.path(), &put(x, BASELINE - NOTE, NOTE, 0.0).then(m), OCHRE);
    }
    if !sentence.is_empty() {
        let (w, cap) = fitted(&SENTENCE, sentence, 21.0, 12.0, room, 0.012);
        s.fill(&w.path(), &put(SAFE[0], BASELINE - cap, cap, 0.0).then(m), CREAM);
    }
}

/// How far along the bench is as it's pushed on from the right, begun at `t` 0; and as it's taken off again, the way it came.
fn on(s: &Stage, t: f32) -> f32 {
    (s.wide() - t * PUSH).max(0.0)
}

fn off(t: f32) -> f32 {
    (t * PUSH).max(0.0)
}

/// The pointer, come to put its rubber down on something at `at` and take it off: it's there as `t` gets to 0, and goes as that goes.
fn taken(s: &mut Stage, at: P, t: f32) {
    if t > -0.2 {
        pointer(s, (at.0 + if t < 0.0 { (-t - 0.04).max(0.0) * PUSH } else { off(t) }, at.1), -0.14);
    }
}

// --- The mouse --------------------------------------------------------------------------------------------------------------------------------

/// A mouse as a slide has one: from the side, facing right, in a box 1 across that it stands at the bottom of.
struct Mouse {
    /// As it is close to, further off, and one of thousands.
    all: [Path; 3],
    /// What's of the ground's color in it: its eye, the line round its ear, and the ear's inside.
    gaps: [Path; 2],
    /// One of thousands as 10 pixels by 10, how much of each it covers: facing right, and as it turns, to facing left.
    grains: Vec<[u8; 100]>,
}

/// How many ways a mouse of 10 pixels is kept facing.
const WAYS: usize = 9;

impl Mouse {
    fn new() -> Mouse {
        let at = Map::scale(0.01, 0.01);
        let way = |p: Path| Path { runs: p.runs.into_iter().map(clockwise).collect() };
        let body = Path::svg("M15 74C8 46 24 31 43 32C54 32 60 37 66 38C76 40 86 53 95 63C99 68 97 72 91 73C84 74 79 76 74 80H25C19 80 16 78 15 74Z");
        let tail = |thick: f32, thin: f32| {
            let of = |t: f32, [a, b, c, d]: [f32; 4]| { let u = 1.0 - t; u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d };
            let run: Vec<P> = (0..=16).map(|i| i as f32 / 16.0).map(|t| (of(t, [24.0, -2.0, 0.0, 12.0]), of(t, [76.0, 84.0, 58.0, 38.0]))).chain((1..=8).map(|i| i as f32 / 8.0).map(|t| (of(t, [12.0, 18.0, 20.0, 12.0]), of(t, [38.0, 28.0, 17.0, 14.0])))).collect();
            Path::ribbon(&run, move |k| lerp(thick, thin, k))
        };
        let feet = Path::ellipse((33.0, 81.0), 12.0, 3.4).and(Path::ellipse((73.0, 80.5), 8.0, 3.2));
        let ear = Path::circle((62.0, 28.0), 16.0);
        let other = Path::circle((77.0, 33.0), 10.5);
        let whole = way(body.and(tail(6.4, 1.8)).and(feet).and(ear).and(other)).moved(&at);
        // One of thousands is a wedge with an ear and a tail: which way it's going is all there's room to say.
        let tiny = way(Path::svg("M17 87C10 62 26 46 45 47C62 48 76 60 93 75C97 82 94 87 86 87Z").and(Path::ribbon(&[(20.0, 83.0), (6.0, 74.0), (5.0, 46.0), (13.0, 30.0)], |k| 8.5 - 2.5 * k))).and(Path::ring((60.0, 32.0), 14.5, 13.0, 0.0, TAU)).moved(&at);
        let coarse = |p: &Path, far: f32| Path { runs: p.runs.iter().map(|r| coarser(r, far)).collect() };
        // Round its near ear and inside it, the haunch it sits on, its eye, and what whiskers there's room for.
        let ring = Path::ring((62.0, 28.0), 17.2, 2.6, -1.0, 2.9);
        let haunch = Path::ring((34.0, 66.0), 15.0, 2.2, -2.2, 0.75);
        let whiskers = [(-0.30f32, 13.0f32), (0.10, 14.0), (0.5, 12.0)].into_iter().fold(Path::default(), |all, (a, l)| {
            let from = (84.0, 66.0);
            all.and(Path::ribbon(&[from, (from.0 - a.cos() * l, from.1 + a.sin() * l)], |k| 1.5 - 0.9 * k))
        });
        let gaps = way(ring.and(Path::circle((62.0, 28.0), 8.8)).and(Path::circle((82.0, 55.0), 3.4)).and(haunch).and(whiskers)).moved(&at);
        let few = way(Path::sided((62.0, 28.0), 9.0, 8, 0.0).and(Path::sided((82.0, 55.0), 4.0, 5, 0.0))).moved(&at);
        let grains = (0..WAYS)
            .map(|i| {
                let mut s = Stage::new(10, 10);
                let way = 1.0 - 2.0 * i as f32 / (WAYS - 1) as f32;
                s.fill(&crowd(&tiny, &[Square { x: 0.0, y: 0.0, size: 480.0, way }]), &Map::ID, [255, 255, 255]);
                std::array::from_fn(|i| s.pixels().get(i * 4).copied().unwrap_or(0))
            })
            .collect();
        Mouse { all: [whole.clone(), coarse(&whole, 0.05), coarse(&tiny, 0.06)], gaps: [gaps, few], grains }
    }

    /// Which of its grains it is, facing `way`.
    fn which(way: f32) -> usize {
        ((1.0 - way) / 2.0 * (WAYS - 1) as f32 + 0.5) as usize
    }

    /// Which of them does for one `size` pixels across.
    fn near(&self, size: f32) -> usize {
        if size > 50.0 { 0 } else if size > 15.0 { 1 } else { 2 }
    }
}

fn clockwise(mut run: Vec<P>) -> Vec<P> {
    let area: f32 = (0..run.len()).map(|i| (run[i], run[(i + 1) % run.len()])).map(|(a, b)| a.0 * b.1 - b.0 * a.1).sum();
    if area < 0.0 {
        run.reverse();
    }
    run
}

/// `run`, with no two of its points nearer than `far`.
fn coarser(run: &[P], far: f32) -> Vec<P> {
    let mut out: Vec<P> = Vec::new();
    for p in run {
        if out.last().is_none_or(|q| (p.0 - q.0).hypot(p.1 - q.1) > far) {
            out.push(*p);
        }
    }
    if out.len() < 4 { run.to_vec() } else { out }
}

/// A square with a mouse in it: where its top left is, how big, and which way it faces, 1 right and -1 left, and between them as it's turned over.
#[derive(Clone, Copy)]
struct Square {
    x: f32,
    y: f32,
    size: f32,
    way: f32,
}

/// Squares, all of one lot: whatever's under them's covered.
fn squares(s: &mut Stage, mouse: &Mouse, all: &[Square], ground: Rgb, ink: Rgb) {
    let Some(size) = all.first().map(|q| q.size) else { return };
    let line = if size < 15.0 { 0.0 } else { (size * 0.034).clamp(0.55, 2.4) };
    let boxes = |by: f32| Path { runs: all.iter().map(|q| { let (a, b, c, d) = (q.x + by, q.y + by, q.x + q.size - by, q.y + q.size - by); vec![(a, b), (c, b), (c, d), (a, d)] }).collect() };
    if line > 0.0 && !s.small() {
        s.fill(&boxes(0.0), &Map::ID, CREAM);
        s.fill(&boxes(line), &Map::ID, ground);
    } else {
        s.fill(&boxes(0.0), &Map::ID, ground);
    }
    let near = mouse.near(size * s.k);
    s.fill(&crowd(&mouse.all[near], all), &Map::ID, ink);
    if near < 2 && !s.small() {
        s.fill(&crowd(&mouse.gaps[near], all), &Map::ID, ground);
    }
}

/// What turns round at every kick: how many there've been, and when the last was.
#[derive(Default)]
struct Turns {
    kicks: u32,
    at: f64,
}

/// Which way everybody's facing, as they turn: `now`, as far across as word of it has got, and the other way past that.
#[derive(Clone, Copy)]
struct Facing {
    now: f32,
    to: f32,
}

impl Turns {
    /// Which way they are now; `held` is for them to stay as they are.
    fn facing(&mut self, air: &Air, held: bool) -> Facing {
        if !held && air.cue.kicks != self.kicks || self.at > air.cue.t {
            (self.kicks, self.at) = (air.cue.kicks, air.cue.t);
        }
        Facing { now: if self.kicks % 2 == 0 { 1.0 } else { -1.0 }, to: ((air.cue.t - self.at) as f32 + 0.01) * 5200.0 }
    }
}

impl Facing {
    fn at(self, x: f32) -> f32 {
        if x < self.to { self.now } else { -self.now }
    }
}

// --- Here are two mice ------------------------------------------------------------------------------------------------------------------------

/// Where the name's top left is in the idents, and how tall its capitals are: as big as there's room for where words may be, line and all, or as a
/// set shows.
fn stands(small: bool) -> (P, f32) {
    if small { ((58.0, 40.0), 236.0) } else { ((71.4, SAFE[1] + 4.0), 224.0) }
}

/// The name where it stands in the idents.
fn named(small: bool) -> Map {
    let (at, cap) = stands(small);
    put(at.0, at.1, cap, 0.0)
}

/// Where its right side is.
fn end_of_name(small: bool) -> f32 {
    let (at, cap) = stands(small);
    at.0 + WIDE * cap
}

mod mice {
    //! When what happens, from its beginning.
    pub const CUT: f32 = 1.5;
    pub const GROW: f32 = 0.80;
    /// How long each time takes that there are twice as many.
    pub const TWICE: f32 = 4.0 / 30.0;
    pub const SPLIT: f32 = 1.55;
    pub const NAME: f32 = 1.96;
    pub const TAP: f32 = 2.62;
    pub const BACK: f32 = 3.02;
    pub const LESS: f32 = 2.0 / 30.0;
    pub const PUSHED: f32 = 3.55;
    pub const END: f32 = 3.88;
}

/// How many across and up each of the two's family is, after each time it's doubled.
const FAMILY: [(u32, u32); 6] = [(1, 1), (2, 1), (2, 2), (4, 2), (4, 4), (4, 5)];

/// Both families in squares 80 across, `stage` doublings on and `k` of the way to the next: those there were, and those coming out from behind
/// them. `from` is where the first two stand, and `bench` what they stand on.
fn families(stage: usize, k: f32, from: [f32; 2], bench: f32, way: Facing) -> [Vec<Square>; 2] {
    const SIZE: f32 = 80.0;
    let stage = stage.min(FAMILY.len() - 1);
    let (c, r) = FAMILY[stage];
    let (c2, r2) = FAMILY[(stage + 1).min(FAMILY.len() - 1)];
    let mut out = [Vec::new(), Vec::new()];
    for (side, first) in from.into_iter().enumerate() {
        let far = side as f32 * 320.0;
        // Its left edge: from where the first one stood, out to its half of the picture's.
        let left = |c: u32| far + first * match c { 1 => 1.0, 2 => 0.667, _ => 0.0 };
        let place = |c: u32, i: f32, j: f32| (left(c) + i * SIZE, bench - (j + 1.0) * SIZE);
        for n in 0..c * r {
            let (i, j) = (n % c, n / c);
            let was = place(c, i as f32, j as f32);
            let mut add = |lot: usize, to: P| out[lot].push(Square { x: lerp(was.0, to.0, k), y: lerp(was.1, to.1, k), size: SIZE, way: way.at(was.0) });
            if c2 == c * 2 {
                // The nearer the middle, the less it's moved by those that come out beside it.
                let (one, two) = if side == 0 { (i * 2 + 1, i * 2) } else { (i * 2, i * 2 + 1) };
                add(1, place(c2, one as f32, j as f32));
                add(0, place(c2, two as f32, j as f32));
            } else if r2 == r * 2 {
                add(1, place(c, i as f32, (j * 2 + 1) as f32));
                add(0, place(c, i as f32, (j * 2) as f32));
            } else {
                add(1, was);
                if r2 > r && j + 1 == r {
                    add(0, place(c, i as f32, r as f32));
                }
            }
        }
    }
    out
}

/// A row of squares with its top at `y`, `size` across, as they split in four `t` seconds since the first of them did, from the left: those that
/// haven't yet, those coming out from behind, and those they come out from behind of. Every row's the same.
fn split(size: f32, y: f32, t: f32, way: Facing) -> [Vec<Square>; 3] {
    let mut out = [Vec::new(), Vec::new(), Vec::new()];
    for n in 0..(320.0 / size) as u32 {
        let x = n as f32 * size * 2.0;
        let k = span(t, x / 9000.0, frames(2.0));
        if k <= 0.0 {
            out[0].push(Square { x, y, size: size * 2.0, way: way.at(x) });
            continue;
        }
        for (i, j) in [(1.0, 0.0), (0.0, 1.0), (1.0, 1.0), (0.0, 0.0)] {
            out[1 + usize::from(i + j == 0.0)].push(Square { x: x + i * size * k, y: y + size - j * size * k, size, way: way.at(x) });
        }
    }
    out
}

/// What's in the top `tall` units of the picture, over and over, down to the bench.
fn repeated(s: &mut Stage, tall: f32) {
    let (w, k, bench) = (s.w, s.k, top_of_bench(s.small()));
    let rows = ((tall * k) as usize).max(1);
    let (top, rest) = s.pixels_mut().split_at_mut(rows * w * 4);
    for (y, row) in rest.chunks_exact_mut(w * 4).take(((bench * k) as usize).saturating_sub(rows)).enumerate() {
        let from = ((y + rows) as f32 / k % tall * k) as usize * w * 4;
        if let Some(line) = top.get(from..from + w * 4) {
            row.copy_from_slice(line);
        }
    }
}

/// Where along its square of 10 every column of the picture's pixels is, and which way the mouse in that faces.
fn columns(s: &Stage, way: Facing) -> Vec<(usize, usize)> {
    (0..s.w).map(|x| (x as f32 + 0.5) / s.k / 10.0).map(|v| (((v.fract() * 10.0) as usize).min(9), Mouse::which(way.at(v.floor() * 10.0)))).collect()
}

/// The picture above the bench in squares 10 across, a mouse in each, in the colors `shade` has from the ground's to the ink's.
fn thousands_of(s: &mut Stage, mouse: &Mouse, way: Facing, shade: &[[u8; 4]; 256]) {
    let (w, k) = (s.w, s.k);
    let columns = columns(s, way);
    for (y, row) in s.pixels_mut().as_chunks_mut::<4>().0.chunks_exact_mut(w).take((10.0 * k).ceil() as usize).enumerate() {
        let at = ((y as f32 / k) as usize).min(9) * 10;
        for (p, (x, which)) in row.iter_mut().zip(&columns) {
            *p = shade[mouse.grains.get(*which).map_or(0, |g| usize::from(g[at + x]))];
        }
    }
    repeated(s, 10.0);
}

/// From one color to another, in 256 steps: as pixels.
fn shades(from: Rgb, to: Rgb) -> [[u8; 4]; 256] {
    std::array::from_fn(|i| { let [r, g, b] = mix(from, to, i as f32 / 255.0); [b, g, r, 255] })
}

impl Brackle {
    fn mice(&mut self, s: &mut Stage, at: f32, air: &Air) {
        let small = s.small();
        // They stand on the bench, so their top row's cut off by the top of the picture if it doesn't come out even: this is where that begins.
        let bench_top = top_of_bench(small);
        let first = bench_top - 400.0;
        let from = [40.0 + 40.0 * (air.chance(11) * 5.0).floor(), 40.0 + 40.0 * (air.chance(12) * 5.0).floor()];
        let way = self.turns.facing(air, at > mice::TAP - 0.25);
        let x = if at < mice::PUSHED { on(s, at) } else { off(at - mice::PUSHED) };
        // Forward to the most there are, and later back again, faster.
        let grown = if at < mice::BACK { (at - mice::GROW) / mice::TWICE } else { 5.0 - (at - mice::BACK - mice::LESS * 3.0) / mice::LESS }.clamp(0.0, 5.0);
        let stage = (grown as usize).min(4);
        // Three frames to get there, and one to stand.
        let k = ((grown - stage as f32) / if at < mice::BACK { 0.75 } else { 1.0 }).min(1.0);
        let fine = if small { 0 } else if at < mice::BACK { (0..3).filter(|i| at >= mice::SPLIT + *i as f32 * mice::TWICE).count() } else { 2usize.saturating_sub(((at - mice::BACK) / mice::LESS) as usize) };
        // One of them doesn't split when the rest do, and when it turns over it's the wrong way round: somewhere under the name, with nothing else
        // near it. Once it's told, it does both. One play in twelve, that doesn't last.
        let cell = if small { 80.0 } else { 20.0 };
        let odd = if small { (240.0 + 80.0 * (air.chance(13) * 4.0).floor(), 320.0) } else { (280.0 + 20.0 * (air.chance(13) * 9.0).floor(), 300.0 + 20.0 * (air.chance(14) * 3.0).floor()) };
        let named = (mice::NAME..mice::BACK).contains(&at);
        let forgets = air.chance(15) < 0.083;
        let told = span(at, mice::TAP, frames(3.0)) - if forgets { span(at, mice::TAP + 0.27, frames(3.0)) } else { 0.0 };
        let done = !forgets && at >= mice::TAP + frames(5.0);
        let odd_way = way.at(odd.0) * if named { lerp(-1.0, 1.0, told) } else { 1.0 };
        let n = if fine == 3 && !done { 2557 } else if fine > 0 { 40 << (fine * 2) } else if k > 0.0 && grown > 0.0 { [4, 8, 16, 32, 40][stage] } else { 2 << stage };
        let (ground, ink) = (OCHRE, UMBER);
        match fine {
            0 if stage == 4 && k >= 1.0 && x == 0.0 && !small => {
                for y in [first, first + 80.0] {
                    let row: Vec<Square> = (0..8).map(|i| i as f32 * 80.0).map(|x| Square { x, y, size: 80.0, way: way.at(x) }).collect();
                    squares(s, &self.mouse, &row, ground, ink);
                }
                repeated(s, 80.0);
            }
            0 => {
                let [behind, front] = families(stage, k, from, bench_top, way).map(|lot| lot.into_iter().map(|q| Square { x: q.x + x, ..q }).collect::<Vec<_>>());
                squares(s, &self.mouse, &behind, ground, ink);
                squares(s, &self.mouse, &front, ground, ink);
                if small && named {
                    squares(s, &self.mouse, &[Square { x: odd.0, y: odd.1, size: cell, way: odd_way }], ground, ink);
                }
            }
            3 if at >= mice::SPLIT + mice::TWICE * 2.0 + 0.16 => thousands_of(s, &self.mouse, way, &shades(ground, ink)),
            _ => {
                let since = if at < mice::BACK { at - mice::SPLIT - (fine - 1) as f32 * mice::TWICE } else { 1.0 };
                let size = 80.0 / (1 << fine) as f32;
                s.fill(&Path::rect(0.0, 0.0, s.wide(), size * 2.0), &Map::ID, ground);
                // As many rows as fill what's repeated, from the one the top of the picture cuts off.
                let rows = [first, first + size * 2.0, first + size * 4.0].into_iter().filter(|y| y + size * 2.0 > 0.0 && *y < size * 2.0);
                for lot in rows.flat_map(|y| split(size, y, since, way)) {
                    squares(s, &self.mouse, &lot, ground, ink);
                }
                repeated(s, size * 2.0);
            }
        }
        if named {
            self.turned_over(s, at - mice::NAME, way);
        }
        if fine == 3 && !done {
            // It turned over with the name's, a little after them.
            let over = at >= mice::NAME + 0.24 && told < 0.5;
            let (ground, ink) = if over { (ORANGE, CREAM) } else { (ground, ink) };
            if over {
                s.fill(&Path::rect(odd.0 - 2.4, odd.1 - 2.4, cell + 4.8, cell + 4.8), &Map::ID, CREAM);
            }
            squares(s, &self.mouse, &[Square { x: odd.0, y: odd.1, size: cell, way: odd_way }], ground, ink);
        }
        bench(s, (x, 0.0), t::BRACKLE_MICE.t(), &t::BRACKLE_COUNT.with(&[("n", &thousands(n))]));
        // It counts them, first: one, two. And later on it has a word with somebody.
        let [one, two] = [from[0] + 58.0, 320.0 + from[1] + 58.0].map(|x| (x, bench_top - 84.0));
        let out = |p: P| (p.0 + 700.0, p.1 - 130.0);
        let tip = if at < 1.2 {
            let p = led(at, &[(0.20, out(two)), (0.42, two), (0.54, two), (0.64, one), (0.76, one), (1.1, out(one))]);
            let k = tap(at, 0.46).max(tap(at, 0.70));
            (p.0 - 8.0 * k, p.1 + 14.0 * k)
        } else {
            let there = (odd.0 + cell + if small { -20.0 } else { 8.0 }, odd.1 + cell * 0.5);
            let p = led(at, &[(mice::TAP - 0.40, out(there)), (mice::TAP - 0.12, there), (mice::TAP + 0.14, there), (mice::TAP + 0.38, out(there))]);
            (p.0 - 8.0 * tap(at, mice::TAP), p.1)
        };
        pointer(s, tip, -0.185);
        taken(s, (430.0, 436.0), at - mice::PUSHED);
    }

    /// The name, its squares turned over a row at a time to the other side of them, `t` seconds since the first was.
    fn turned_over(&self, s: &mut Stage, t: f32, way: Facing) {
        let m = named(s.small());
        let name = &logo().all;
        if s.small() {
            if t > 0.12 {
                enamel(s, name, &m, ORANGE, 8.0);
            }
            return;
        }
        let top = (stands(false).0.1 / 10.0).floor() * 10.0;
        let turn = |row: f32| span(t, row * 0.0072, frames(3.0));
        let (mouse, columns, scale) = (&self.mouse, columns(s, way), s.k);
        let sides = [(OCHRE, UMBER), (ORANGE, CREAM)].map(|(ground, ink)| -> [Rgb; 256] { std::array::from_fn(|i| mix(ground, ink, i as f32 / 255.0)) });
        // How far over every row of pixels is, and where down its square.
        let rows: Vec<(f32, usize)> = (0..s.h).map(|y| (y as f32 + 0.5) / s.k).map(|y| (turn(((y - top) / 10.0).floor()), (((y / 10.0).fract() * 10.0) as usize).min(9) * 10)).collect();
        s.each(name, &m, How::Over, |x, y| {
            let (Some((k, down)), Some((along, which))) = (rows.get((y * scale) as usize), columns.get((x * scale) as usize)) else { return (OCHRE, 0.0) };
            let grain = |along: usize| mouse.grains.get(*which).map_or(0, |g| usize::from(g[(down + along).min(99)]));
            if *k >= 1.0 {
                return (sides[1][grain(*along)], 1.0);
            }
            if *k <= 0.0 {
                return (OCHRE, 0.0);
            }
            // Edge on halfway, and the other side of it from there.
            let wide = (1.0 - 2.0 * k).abs().max(0.04);
            let across = (x / 10.0).fract() - 0.5;
            if across.abs() > wide / 2.0 {
                return (UMBER, 1.0);
            }
            (sides[usize::from(*k >= 0.5)][grain((((across / wide + 0.5) * 10.0) as usize).min(9))], 1.0)
        });
        // The line round it comes down with them.
        let line = edge_of(&name.moved(&m), 2.6);
        let low = rows.iter().rposition(|r| r.0 >= 1.0).map_or(0.0, |y| (y + 1) as f32 / scale);
        s.fill(&between(&line, -10.0, low), &Map::ID, CREAM);
    }
}

// --- Iron is drawn to a magnet ----------------------------------------------------------------------------------------------------------------

mod iron {
    //! When what happens, from its beginning.
    pub const CUT: f32 = 1.45;
    pub const SHEET: f32 = 0.27;
    pub const PAIL: f32 = 0.56;
    pub const NAME: f32 = 1.28;
    /// When it's there: 2,000 units a second, all the way across.
    pub const THERE: f32 = NAME + 0.32;
    pub const LETTERS: f32 = 1.84;
    pub const PUSHED: f32 = 3.42;
    pub const END: f32 = 3.75;
}

/// An end of a magnet: where it is on the name, in capitals, and whether it's north.
#[derive(Clone, Copy)]
struct Pole {
    at: P,
    north: bool,
}

/// Where the name's poles are, three ways: every letter of it's a magnet, and the H is two.
const POLES: [[(f32, f32, bool); 8]; 3] = [
    [(0.15, 0.30, true), (0.15, 1.29, false), (1.01, 0.07, true), (1.01, 0.93, false), (1.50, 0.07, false), (1.50, 0.93, true), (2.07, 0.07, true), (2.07, 0.93, false)],
    [(0.15, 0.30, false), (0.15, 1.29, true), (1.01, 0.07, true), (1.01, 0.93, false), (1.50, 0.07, true), (1.50, 0.93, false), (2.07, 0.07, false), (2.07, 0.93, true)],
    [(0.15, 0.30, true), (0.15, 1.29, false), (1.01, 0.07, false), (1.01, 0.93, true), (1.50, 0.07, false), (1.50, 0.93, true), (2.07, 0.07, false), (2.07, 0.93, true)],
];

/// One of the filings: where it fell and how it lay, and where the magnet has it.
struct Filing {
    fell: P,
    lay: f32,
    drawn: P,
    turned: f32,
    /// How far it is from the nearest pole, in units.
    far: f32,
    /// Whether the name covers it once it's there.
    under: bool,
}

/// What's kept of a play of it, for the poles it has.
struct Iron {
    layout: usize,
    small: bool,
    poles: [Pole; 8],
    filings: Vec<Filing>,
    /// The name where it stands: itself, the line round it, and its poles' ends.
    name: Path,
    line: Path,
    ends: Path,
}

impl Iron {
    fn new(layout: usize, small: bool) -> Iron {
        let m = named(small);
        let poles = POLES[layout % POLES.len()].map(|(x, y, north)| Pole { at: m.at((x, y)), north });
        let across = 640.0;
        let n = if small { 420 } else { 2600 };
        // The name, a quarter of the size: what's in it all round is under it.
        let mut covered = Stage::new(160, 120);
        covered.fill(&logo().all, &m, [255, 255, 255]);
        let under = |p: P| (0..9).all(|i| { let (x, y) = ((p.0 + (i % 3 - 1) as f32 * 8.0) / 4.0, (p.1 + (i / 3 - 1) as f32 * 8.0) / 4.0); (0.0..160.0).contains(&x) && (0.0..120.0).contains(&y) && covered.pixels().get((y as usize * 160 + x as usize) * 4) == Some(&255) });
        let filings = (0..n)
            .map(|i| {
                // Evenly enough, and no two in a line: each a step of the golden ratio on from the last.
                let fell = ((i as f32 * 0.754_877_7 + 0.3).fract() * across, 3.0 + (i as f32 * 0.569_840_3 + 0.7).fract() * (top_of_bench(small) - 8.0));
                let lay = chance(i, 41) * PI;
                let (field, flow) = (pull(&poles, fell), flow(&poles, fell));
                let much = field.0.hypot(field.1).max(1e-6);
                let far = poles.iter().map(|p| (p.at.0 - fell.0).hypot(p.at.1 - fell.1)).fold(f32::MAX, f32::min);
                // Filings make lines, as each holds on to the next: so each goes to the nearest of the lines there'd be, which are as close
                // together everywhere as makes them lines.
                let apart = if small { 46.0 } else { 9.5 };
                let step = (much * apart).log2().round().exp2();
                let aside = ((flow / step).round() * step - flow) / much;
                let aside = aside.clamp(-apart, apart);
                let unit = (field.0 / much, field.1 / much);
                let at = (fell.0 - unit.1 * aside, fell.1 + unit.0 * aside);
                let field = pull(&poles, at);
                Filing { fell, lay, drawn: at, turned: field.1.atan2(field.0), far, under: !small && under(at) }
            })
            .collect();
        let name = logo().all.moved(&m);
        // As much of the name as is in a box round each pole.
        let (half, tall) = (0.155 * stands(small).1, 0.133 * stands(small).1);
        let ends = poles.iter().fold(Path::default(), |all, p| {
            let across = between(&name.moved(&SWAP), p.at.0 - half, p.at.0 + half).moved(&SWAP);
            all.and(between(&across, p.at.1 - tall, p.at.1 + tall))
        });
        Iron { layout, small, poles, filings, line: stouter(&name, if small { 9.0 } else { 3.0 }), name, ends: if small { Path::default() } else { ends } }
    }
}

/// The pull at `p`, which is how a filing there would lie.
fn pull(poles: &[Pole], p: P) -> P {
    poles.iter().fold((0.0, 0.0), |all, pole| {
        let (x, y) = (p.0 - pole.at.0, p.1 - pole.at.1);
        let q = if pole.north { 1.0 } else { -1.0 } / (x * x + y * y).max(16.0);
        (all.0 + x * q, all.1 + y * q)
    })
}

/// Which of the lines of it `p` is on, as a number that's the same all along one.
fn flow(poles: &[Pole], p: P) -> f32 {
    poles.iter().map(|pole| (p.1 - pole.at.1).atan2(p.0 - pole.at.0) * if pole.north { 1.0 } else { -1.0 }).sum()
}

/// A filing, in umber, on the sheet: `long` and `wide`, its middle at `p`, lying at `turn`.
///
/// There are thousands of them and each is a few pixels, so each pixel's asked how far it is from the middle of the one it's by, along it and across.
fn filing(s: &mut Stage, p: P, turn: f32, long: f32, wide: f32) {
    let (w, k, bench) = (s.w, s.k, top_of_bench(s.small()));
    let (sin, cos) = turn.sin_cos();
    let (x, y, long, wide) = (p.0 * k - 0.5, p.1 * k - 0.5, long * k / 2.0 + 0.5, wide * k / 2.0 + 0.5);
    let (across, down) = (cos.abs() * long + sin.abs() * wide, sin.abs() * long + cos.abs() * wide);
    let among = |from: f32, to: f32, most: usize| (from.ceil().max(0.0) as usize).min(most)..((to + 1.0).floor().max(0.0) as usize).min(most);
    let columns = among(x - across, x + across, w);
    // For each row, only from where it's by the line to where it isn't any more.
    let (over_sin, over_cos) = (1.0 / if sin.abs() < 1e-3 { 1e-3 } else { sin }, 1.0 / if cos.abs() < 1e-3 { 1e-3 } else { cos });
    for at in among(y - down, y + down, (bench * k) as usize) {
        let dy = at as f32 - y;
        let (one, two) = (dy * cos * over_sin, -dy * sin * over_cos);
        let (one_by, two_by) = (wide * over_sin.abs(), long * over_cos.abs());
        let here = among(x + (one - one_by).max(two - two_by), x + (one + one_by).min(two + two_by), w);
        let here = here.start.max(columns.start)..here.end.min(columns.end);
        let Some(row) = s.pixels_mut().as_chunks_mut::<4>().0.get_mut(at * w + here.start..at * w + here.end.max(here.start)) else { break };
        for (p, at) in row.iter_mut().zip(here) {
            let dx = at as f32 - x;
            let much = (long - (dx * cos + dy * sin).abs()).clamp(0.0, 1.0) * (wide - (dy * cos - dx * sin).abs()).clamp(0.0, 1.0);
            let much = (much * 256.0) as i32;
            for (p, c) in p.iter_mut().zip([UMBER[2], UMBER[1], UMBER[0]]) {
                *p = (i32::from(*p) + (((i32::from(c) - i32::from(*p)) * much) >> 8)) as u8;
            }
        }
    }
}

impl Brackle {
    fn iron(&mut self, s: &mut Stage, at: f32, air: &Air) {
        let small = s.small();
        let layout = (air.chance(21) * 3.0) as usize;
        if self.iron.as_ref().is_none_or(|i| i.layout != layout || i.small != small) {
            self.iron = Some(Iron::new(layout, small));
        }
        let Some(kept) = &self.iron else { return };
        let (wide, tall) = (s.wide(), top_of_bench(small));
        // The sheet, and all that's on it.
        let sheet = if at < iron::PUSHED { on(s, at - iron::SHEET) } else { off(at - iron::PUSHED) };
        if at >= iron::SHEET {
            let there = Map::shift(sheet, 0.0);
            s.fill(&Path::rect(0.0, 0.0, wide, tall), &there, CREAM);
            if !small && sheet != 0.0 {
                s.fill(&Path::rect(0.0, 0.0, 3.0, tall), &there, OCHRE);
            }
            // The pail goes over at one speed, and each falls as it's passed over.
            let left = air.chance(22) < 0.5;
            let over = |x: f32| iron::PAIL + if left { wide - x } else { x + 40.0 } / 1900.0;
            let name = on(s, at - iron::NAME);
            let (long, thick) = if small { (44.0, 11.0) } else { (9.6, 1.7) };
            let hop = air.cue.kick.powi(6) * 2.4;
            for (i, f) in kept.filings.iter().enumerate() {
                let i = i as u32;
                let falling = at - over(f.fell.0) - 0.02 * chance(i, 43);
                if falling <= 0.0 {
                    continue;
                }
                let down = 34.0 + 0.5 * FALL * falling * falling + 260.0 * falling;
                if down < f.fell.1 {
                    filing(s, (f.fell.0 + sheet, down), FRAC_PI_2 + (f.lay - FRAC_PI_2) * 0.2, long * (1.0 + falling * 1.4), thick);
                    continue;
                }
                let mut p = f.fell;
                let mut turn = f.lay;
                if at >= iron::NAME {
                    // As it goes by, it turns what's near it; and once it's there word goes out from it, and everything answers.
                    let k = span(at, iron::THERE + f.far / 900.0, frames(5.0));
                    if k < 1.0 {
                        let pull = pull(&kept.poles, (f.fell.0 - name, f.fell.1));
                        let near = (pull.0.hypot(pull.1) * 46.0 - 0.25).clamp(0.0, 1.0);
                        turn = swung(turn, pull.1.atan2(pull.0), near);
                    }
                    if k >= 1.0 && f.under {
                        continue;
                    }
                    turn = swung(turn, f.turned, k);
                    p = (lerp(p.0, f.drawn.0, k), lerp(p.1, f.drawn.1, k));
                }
                filing(s, (p.0 + sheet, p.1 - hop * chance(i, 44)), turn, long * (0.8 + 0.45 * chance(i, 45)), thick);
            }
            if at >= iron::NAME {
                magnet(s, kept, Map::shift(name + sheet, 0.0));
            }
            // The pointer has the sheet under its rubber, then the pail on its end, then the name before it; and at the last the sheet again.
            if at < iron::PAIL {
                pointer(s, (430.0 + sheet + (at - iron::PAIL + 0.06).max(0.0) * 4000.0, 150.0), -0.14);
            }
            let along = (at - iron::PAIL) * 1900.0;
            let x = if left { wide - along } else { along - 40.0 };
            if (-200.0..wide + 60.0).contains(&x) && at >= iron::PAIL {
                pail(s, (x, 20.0), if left { 1.0 } else { -1.0 });
            }
        }
        // What the sentence was made of goes the same way as the filings: all but its full stop.
        let x = if at < iron::PUSHED { on(s, at) } else { off(at - iron::PUSHED) };
        let sentence = t::BRACKLE_IRON.t();
        bench(s, (x, 0.0), if at < iron::LETTERS || small { sentence } else { "" }, "");
        if at >= iron::LETTERS && !small {
            self.drawn(s, sentence, at - iron::LETTERS, (x, sheet), air);
        }
        if (iron::NAME..iron::THERE + 0.24).contains(&at) {
            let tip = end_of_name(small) + if at < iron::THERE { on(s, at - iron::NAME) } else { (at - iron::THERE) * PUSH };
            pointer(s, (tip + 3.0, 200.0), -0.12);
        }
        taken(s, (470.0, 346.0), at - iron::PUSHED);
    }

    /// The letters of the bench's sentence, going to the letter of the name they like, `t` seconds since the first left: where the bench and the
    /// sheet have got to is `moved`.
    fn drawn(&self, s: &mut Stage, sentence: &str, t: f32, moved: (f32, f32), air: &Air) {
        let (w, cap) = fitted(&SENTENCE, sentence, 21.0, 12.0, SENTENCE_WIDE, 0.012);
        // Where on the name they end up, in capitals: all over the H, down the 1, or about the p.
        let to: [(P, P); 3] = match (air.chance(23) * 3.0) as u32 {
            0 => [((0.92, 0.22), (1.10, 0.82)), ((1.16, 0.44), (1.36, 0.56)), ((1.41, 0.22), (1.59, 0.82))],
            1 => [((1.99, 0.24), (2.15, 0.84)), ((1.99, 0.24), (2.15, 0.84)), ((1.82, 0.22), (2.15, 0.31))],
            _ => [((0.07, 0.46), (0.23, 1.14)), ((0.07, 0.46), (0.23, 1.14)), ((0.32, 0.86), (0.60, 0.94))],
        };
        let last = w.letters.len().saturating_sub(1);
        let mut order: Vec<usize> = (0..w.letters.len()).collect();
        let middle = named(false).at((to[1].0.0, 0.0)).0;
        let from = |i: usize| (SAFE[0] + (w.letters[i].x + w.letters[i].wide / 2.0) * cap, BASELINE - cap / 2.0);
        order.sort_by(|a, b| (from(*a).0 - middle).abs().total_cmp(&(from(*b).0 - middle).abs()));
        let ends = sentence.chars().last().is_some_and(|c| !c.is_alphanumeric());
        // Where each hits: of a few places it might, the one with the most room round it, for none of them to be lost under another.
        let mut hits: Vec<P> = Vec::with_capacity(order.len());
        for i in &order {
            let who = *i as u32;
            let might = (0..12u32).map(|n| {
                let (a, b) = to[(chance(who, 200 + n) * 3.0) as usize % 3];
                named(false).at((lerp(a.0, b.0, chance(who, 220 + n)), lerp(a.1, b.1, chance(who, 240 + n))))
            });
            let room = |p: &P| hits.iter().map(|q| (p.0 - q.0).hypot(p.1 - q.1)).fold(1000.0, f32::min);
            let hit = might.max_by(|a, b| room(a).total_cmp(&room(b))).unwrap_or(stands(false).0);
            hits.push(hit);
        }
        for (n, (i, to)) in order.into_iter().zip(hits).enumerate() {
            let who = i as u32;
            let letter = &w.letters[i];
            // One play in twelve even that goes, once everything else has.
            let k = if !ends || i != last { span(t, n as f32 * frames(1.0), 0.34) } else if air.chance(24) < 0.083 { span(t, 1.02, 0.40) } else { 0.0 };
            // Slowly at first, and then not.
            let k = k * k * k;
            let from = from(i);
            let (x, y) = (lerp(from.0 + moved.0, to.0 + moved.1, k), lerp(from.1, to.1, k));
            let m = put(-letter.wide / 2.0, -0.5, 1.0, 0.0).then(put(x, y, cap, k * (chance(who, 54) - 0.5) * 3.4));
            if k > 0.0 {
                s.fill(&stouter(&letter.path.moved(&m), 2.8), &Map::ID, UMBER);
            }
            s.fill(&letter.path, &m, CREAM);
        }
    }
}

/// The name in iron, moved by `m`: brick, with its poles in cream.
fn magnet(s: &mut Stage, kept: &Iron, m: Map) {
    s.fill(&kept.line, &m, if kept.small { CREAM } else { UMBER });
    s.fill(&kept.name, &m, BRICK);
    if kept.small {
        return;
    }
    s.fill(&kept.ends, &m, CREAM);
    for pole in &kept.poles {
        let (w, at) = (word(&SENTENCE, if pole.north { t::BRACKLE_NORTH.t() } else { t::BRACKLE_SOUTH.t() }, 0.0), m.at(pole.at));
        s.say(&w, (at.0, at.1 - 7.0), 14.0, Set::Middle, UMBER);
    }
}

/// `a` turned towards `b`, `k` of the way: the short way, which end's which being all one to a filing.
fn swung(a: f32, b: f32, k: f32) -> f32 {
    let by = (b - a + FRAC_PI_2).rem_euclid(PI) - FRAC_PI_2;
    a + by * k
}

/// A pail hung on the pointer's end by its handle, tipped the way it isn't going: `way` 1 for going left.
fn pail(s: &mut Stage, at: P, way: f32) {
    pointer(s, (at.0 - 5.0, at.1 - 10.0), -0.03);
    let m = Map([way * 1.7, 0.0, at.0, 0.0, 1.7, at.1]);
    let tipped = Map::turn(1.85).then(Map::shift(0.0, 34.0)).then(m);
    let line = if s.small() { 6.0 } else { 3.0 };
    s.fill(&Path::ribbon(&[(-20.0, 24.0), (-14.0, 2.0), (0.0, -6.0), (14.0, 4.0), (18.0, 34.0)], |_| 3.0), &m, UMBER);
    enamel(s, &Path::of(vec![(-24.0, -22.0), (24.0, -22.0), (17.0, 24.0), (-17.0, 24.0)]), &tipped, BRICK, line);
    if !s.small() {
        s.fill(&Path::rect(-24.5, -23.0, 49.0, 6.0), &tipped, OCHRE);
        s.fill(&Path::of(vec![(-20.4, 2.0), (20.4, 2.0), (19.5, 8.0), (-19.5, 8.0)]), &tipped, CREAM);
    }
}

// --- The ball will come to rest ---------------------------------------------------------------------------------------------------------------

mod ball {
    //! When what happens, from its beginning.
    pub const CUT: f32 = 1.4;
    pub const AWAY: f32 = 0.50;
    pub const BACK: f32 = 0.82;
    /// When it meets the glass; and seventeen frames of nothing after that, the glass gives.
    pub const HIT: f32 = 1.17;
    pub const CRACKS: f32 = HIT + 17.0 / 30.0;
    pub const FALLS: f32 = 2.02;
    pub const TAPS: f32 = 3.10;
    pub const PUSHED: f32 = 3.45;
    pub const END: f32 = 3.78;
}

/// A piece of the glass: its corners about its middle, where that is, how far it is from where the glass was struck, and which it is.
struct Shard {
    path: Path,
    at: P,
    far: f32,
    who: u32,
}

/// Where the glass is struck, by the play: low, under the name, for what comes of it to be seen.
fn struck(air: &Air) -> P {
    (lerp(210.0, 500.0, air.chance(31)), lerp(306.0, 348.0, air.chance(32)))
}

/// The glass in its pieces, struck at `at`: as many cracks out from there as `n`, and others across them.
fn shards(seed: u32, at: P, n: u32) -> Vec<Shard> {
    const RINGS: [f32; 7] = [0.0, 58.0, 128.0, 214.0, 322.0, 470.0, 780.0];
    let corner = |i: u32, ring: usize| {
        let i = i % n;
        let who = seed ^ (i * 31 + ring as u32 * 7);
        // A crack isn't straight, and none of them's quite where the next would have it.
        let turn = (i as f32 + 0.62 * (chance(seed ^ i, 61) - 0.5) + 0.34 * (chance(who, 62) - 0.5) * f32::from(u8::from(ring < 6))) / n as f32 * TAU;
        let r = RINGS[ring] * if ring < 6 { 0.78 + 0.46 * chance(who, 63) } else { 1.0 };
        ((at.0 + turn.cos() * r).clamp(-60.0, 700.0), (at.1 + turn.sin() * r).clamp(-60.0, 460.0))
    };
    let mut out = Vec::new();
    let mut add = |run: Vec<P>| {
        let middle = run.iter().fold((0.0, 0.0), |m, p| (m.0 + p.0 / run.len() as f32, m.1 + p.1 / run.len() as f32));
        let far = (middle.0 - at.0).hypot(middle.1 - at.1);
        let who = out.len() as u32;
        out.push(Shard { path: Path::of(run.iter().map(|p| (p.0 - middle.0, p.1 - middle.1)).collect()), at: middle, far, who });
    };
    for i in 0..n {
        add(vec![at, corner(i, 1), corner(i + 1, 1)]);
        for ring in 1..6 {
            let four = [corner(i, ring), corner(i, ring + 1), corner(i + 1, ring + 1), corner(i + 1, ring)];
            // Some of them break across.
            if chance(seed ^ (i * 5 + ring as u32), 64) < 0.45 {
                add(vec![four[0], four[1], four[2]]);
                add(vec![four[0], four[2], four[3]]);
            } else {
                add(four.to_vec());
            }
        }
    }
    out
}

/// What the ball's made of: its color, and whether it's plain, turned wood, or the world.
fn ball_of(air: &Air) -> (Rgb, u32) {
    match (air.chance(33) * 5.0) as u32 {
        3 => (BOXWOOD, 1),
        4 => (OCHRE, 2),
        _ => (ORANGE, 0),
    }
}

/// The ball, `r` across from its middle, on its string from above.
fn hung(s: &mut Stage, at: P, r: f32, top: P, (c, what): (Rgb, u32)) {
    let line = if s.small() { 8.0 } else { 3.0 };
    let wide = if s.small() { 9.0 } else { 2.6 };
    s.fill(&Path::ribbon(&[top, (at.0, at.1 - r)], |k| wide * lerp(1.0, (r / 22.0).clamp(0.7, 5.0), k * k)), &Map::ID, CREAM);
    if r < 380.0 {
        s.fill(&Path::circle(at, r + line * (r / 22.0).clamp(0.7, 2.4)), &Map::ID, CREAM);
    }
    s.fill(&Path::circle(at, r), &Map::ID, c);
    let m = put(at.0, at.1, r, 0.0);
    match what {
        1 => {
            for (x, wide) in [(-0.62f32, 0.05f32), (-0.30, 0.07), (0.05, 0.05), (0.36, 0.08), (0.68, 0.05)] {
                let half = (1.0 - x * x).sqrt() * 0.97;
                let bow = x * 0.55;
                let run: Vec<P> = (0..=12).map(|i| i as f32 / 6.0 - 1.0).map(|k| (x + bow * 0.5 * (1.0 - k * k), k * half)).collect();
                s.fill(&Path::ribbon(&run, |k| wide * (0.3 + (k * PI).sin())), &m, mix(BOXWOOD, UMBER, 0.34));
            }
        }
        2 => {
            // The land on it, which is nowhere in particular.
            for d in ["M-.72 -.42C-.5 -.7 -.2 -.72 -.06 -.6C.02 -.46 -.18 -.4 -.2 -.26C-.24 -.1 -.42 -.12 -.44 .04C-.62 .02 -.84 -.14 -.72 -.42Z", "M-.3 .16C-.14 .08 .06 .18 .04 .36C.02 .56 -.12 .84 -.2 .82C-.26 .6 -.44 .36 -.3 .16Z", "M.22 -.62C.42 -.72 .74 -.4 .84 -.16C.8 .02 .62 -.06 .56 .1C.5 .3 .36 .28 .32 .06C.16 -.06 .1 -.16 .2 -.3C.28 -.4 .1 -.5 .22 -.62Z", "M.52 .46C.64 .38 .74 .44 .7 .54C.62 .66 .46 .62 .52 .46Z"] {
                s.fill(&Path::svg(d), &m, BRICK);
            }
        }
        _ => {}
    }
    // What the lamp makes on it: enamel shows a window, and that's all it shows.
    s.fill(&Path::svg("M-.66 -.30C-.58 -.52 -.40 -.66 -.20 -.70C-.12 -.70 -.12 -.62 -.20 -.59C-.36 -.54 -.48 -.42 -.55 -.26C-.59 -.18 -.69 -.21 -.66 -.30Z"), &m, CREAM);
}

/// How far down something is that began to fall `t` seconds ago, `far` above what it lands on: it bounces, once, a third as high.
fn dropped(t: f32, far: f32) -> f32 {
    let t = t.max(0.0);
    let lands = (2.0 * far / FALL).sqrt();
    if t < lands {
        return 0.5 * FALL * t * t;
    }
    let (t, up) = (t - lands, FALL * lands * 0.35);
    far - (up * t - 0.5 * FALL * t * t).max(0.0)
}

impl Brackle {
    fn ball(&mut self, s: &mut Stage, at: f32, air: &Air) {
        let of = ball_of(air);
        let hit = struck(air);
        let x = if at < ball::PUSHED { on(s, at) } else { off(at - ball::PUSHED) };
        // The glass jumps as it's struck, and everything seen in it.
        let since = at - ball::HIT;
        let jolt = if (0.0..frames(1.0)).contains(&since) { 5.0 } else if (frames(1.0)..frames(2.0)).contains(&since) { -3.0 } else { 0.0 };
        if at < ball::CRACKS {
            // It swings on when what it hangs over stops; then it's pushed, away from us; and then it comes back.
            let swing = if at < 0.32 { 0.0 } else { -26.0 * ((at - 0.32) * 17.0).sin() * (1.0 - (at - 0.32) / 0.16).max(0.0) };
            let r = led(at, &[(ball::AWAY, (22.0, 0.0)), (ball::AWAY + 0.12, (15.0, 0.0)), (ball::BACK - 0.06, (12.0, 0.0)), (ball::BACK, (12.0, 0.0)), (0.95, (22.0, 0.0)), (1.03, (60.0, 0.0)), (1.10, (190.0, 0.0)), (ball::HIT - 0.01, (640.0, 0.0))]).0;
            // Highest when it's furthest from where it hangs, as anything is on a string.
            let near = span(r, 22.0, 200.0);
            let place = (lerp(320.0, hit.0, near) + swing + x, lerp(262.0, hit.1 + 20.0, near) - (22.0 - r).max(0.0) * 3.4 + jolt);
            hung(s, place, r, (320.0 + x, -12.0), of);
            if r > 600.0 {
                s.fill(&Path::rect(0.0, 0.0, s.wide(), 480.0), &Map::ID, of.0);
                if of.1 == 2 {
                    hung(s, (330.0, 210.0 + jolt), 430.0, (320.0, -900.0), of);
                } else {
                    s.fill(&Path::svg("M38 176C52 104 96 58 158 40C178 36 182 58 164 66C116 86 84 122 68 180C60 204 34 200 38 176Z"), &Map::shift(0.0, jolt), CREAM);
                }
            }
            let tip = led(at, &[(0.26, (760.0, 214.0)), (0.46, (352.0, 262.0)), (ball::AWAY, (338.0, 262.0)), (ball::AWAY + 0.12, (322.0, 238.0)), (ball::AWAY + 0.16, (322.0, 238.0)), (ball::AWAY + 0.40, (780.0, 180.0))]);
            if at < 1.0 {
                pointer(s, tip, -0.13);
            }
        } else {
            self.broken(s, at, of.0, hit, air);
            if at > ball::TAPS - 0.45 {
                // It comes in from where it went, along the way its string lets it, gives the 1 all it had, and hangs there.
                let long = 560.0;
                let r = if s.small() { 21.0 } else { 18.0 };
                let from = (end_of_name(s.small()) + r + 3.0, 168.0);
                let left = (ball::TAPS - at).max(0.0);
                let turn = 0.92 * (left * 3.5).sin();
                let place = (from.0 + turn.sin() * long + x, from.1 - (1.0 - turn.cos()) * long);
                hung(s, place, r, (from.0 + x, from.1 - long), of);
            }
        }
        bench(s, (x, jolt), t::BRACKLE_BALL.t(), &t::MOTTO.t().to_lowercase());
        taken(s, (430.0, 436.0), at - ball::PUSHED);
    }

    /// The glass, from when it gives: cracks, and round the name; and what isn't the name comes down.
    fn broken(&mut self, s: &mut Stage, at: f32, c: Rgb, hit: P, air: &Air) {
        let small = s.small();
        let n = if small { 9 } else { 9 + (air.chance(34) * 9.0) as u32 };
        if self.glass.as_ref().is_none_or(|g| (g.0, g.1) != (air.seed, n)) {
            self.glass = Some((air.seed, n, shards(air.seed, hit, n)));
        }
        let Some((_, _, shards)) = &self.glass else { return };
        let out = (at - ball::CRACKS) / frames(5.0) * 620.0;
        let line = if small { 7.0 } else { 1.3 };
        if at < ball::FALLS {
            s.fill(&Path::rect(0.0, 0.0, s.wide(), 480.0), &Map::ID, c);
            // Each piece has gone its own way a little, and has the light its own way; then the cracks between them, as far as they've run.
            for p in shards.iter().filter(|p| p.far < out) {
                s.fill(&p.path, &Map::shift(p.at.0, p.at.1), tint(c, p.who));
            }
            let mut cracks = Path::default();
            for p in shards {
                let whole = p.path.moved(&Map::shift(p.at.0, p.at.1));
                cracks = cracks.and(edge_of(&whole, line));
            }
            run_to(s, &cracks, hit, out);
        } else {
            for p in shards {
                // Those nearest where it was struck go first, and nothing holds the rest up for long.
                let t = at - ball::FALLS - p.far * 0.0006 - 0.07 * chance(p.who, 71);
                let t = t.max(0.0);
                let down = 0.5 * FALL * 1.4 * t * t;
                if p.at.1 + down > 700.0 {
                    continue;
                }
                let spin = (chance(p.who, 72) - 0.5) * 5.0 * t;
                let over = (t * lerp(2.0, 7.5, chance(p.who, 73))).cos();
                let away = 60.0 * (p.at.0 - hit.0).signum() * chance(p.who, 74) * t;
                let m = Map::scale(1.0, if over.abs() < 0.06 { 0.06 } else { over }).then(Map::turn(spin)).then(Map::shift(p.at.0 + away, p.at.1 + down));
                let piece = p.path.moved(&m);
                s.fill(&piece, &Map::ID, if over > 0.0 { tint(c, p.who) } else { mix(c, UMBER, 0.45) });
                s.fill(&edge_of(&piece, line), &Map::ID, CREAM);
            }
        }
        // The name's what's left, until it's tapped: and then what was given to the 1 comes out of the p, as it would from the last of a row.
        let since = at - ball::TAPS;
        for (i, letter) in logo().letters.iter().enumerate() {
            let m = named(small).then(match i {
                _ if since <= 0.0 => Map::ID,
                0 => Map::turn(-1.6 * since).about((130.0, 220.0)).then(Map::shift(-900.0 * since, 0.5 * FALL * 1.6 * since * since)),
                _ => Map::shift(0.0, 0.5 * FALL * 3.4 * (since - 0.05 * (3 - i) as f32).max(0.0).powi(2)),
            });
            let whole = letter.moved(&m);
            s.fill(&whole, &Map::ID, c);
            run_to(s, &edge_of(&whole, if small { 7.0 } else { 2.6 }), hit, out);
        }
    }
}

/// Cracks, as far as they've run: `out` from `hit`.
fn run_to(s: &mut Stage, cracks: &Path, hit: P, out: f32) {
    if out > 800.0 {
        s.fill(cracks, &Map::ID, CREAM);
    } else {
        s.each(cracks, &Map::ID, How::Over, |x, y| (CREAM, if (x - hit.0).hypot(y - hit.1) < out { 1.0 } else { 0.0 }));
    }
}

/// `c` as piece `who` of the glass has it.
fn tint(c: Rgb, who: u32) -> Rgb {
    mix(c, BRICK, 0.18 + 0.34 * chance(who, 75))
}

// --- Every slice is the same ------------------------------------------------------------------------------------------------------------------

mod loaf {
    //! When what happens, from its beginning.
    pub const CUT: f32 = 1.4;
    pub const FIRST: f32 = 0.52;
    pub const SLICES: usize = 21;
    pub const TAPS: f32 = 3.24;
    pub const PUSHED: f32 = 3.42;
    pub const END: f32 = 3.75;
}

/// When slice `n` comes off, from its beginning: a tap for each, and each sooner than the last.
fn cut_at(n: usize) -> f32 {
    let mut t = loaf::FIRST;
    let mut each = 0.152f32;
    for _ in 0..n {
        t += each.max(0.060);
        each *= 0.92;
    }
    t
}

/// What's across put down, and what's down across.
const SWAP: Map = Map([0.0, 1.0, 0.0, 1.0, 0.0, 0.0]);

/// What's between `top` and `low` of `path`.
fn between(path: &Path, top: f32, low: f32) -> Path {
    let cut = |run: &[P], keep: &dyn Fn(f32) -> f32| -> Vec<P> {
        let mut out = Vec::with_capacity(run.len() + 4);
        for i in 0..run.len() {
            let (a, b) = (run[i], run[(i + 1) % run.len()]);
            let (ka, kb) = (keep(a.1), keep(b.1));
            if ka >= 0.0 {
                out.push(a);
            }
            if (ka >= 0.0) != (kb >= 0.0) {
                let k = ka / (ka - kb);
                out.push((lerp(a.0, b.0, k), lerp(a.1, b.1, k)));
            }
        }
        out
    };
    Path { runs: path.runs.iter().map(|r| cut(&cut(r, &|y| y - top), &|y| low - y)).filter(|r| r.len() > 2).collect() }
}

/// Where the bench is on the plane the loaf's cut in.
const FOOT: f32 = 400.0;

/// The loaf's shapes, on the plane it's cut in: the bench is at its `FOOT` and it's in the middle of 640.
struct Loaf {
    /// The line round it and its crust, each in three: its left side, its top and its right side. Nothing's between the sides but crumb, which
    /// there's no need to go over again for them.
    line: [Path; 3],
    crust: [Path; 3],
    /// As much of both as shows behind a slice's face: its top.
    behind: [[Path; 3]; 2],
    /// From where to where there's crumb, in each row of the plane.
    crumb: Vec<(f32, f32)>,
    /// What it goes round and round with: for each place on the plane, how far round it is there, in 256ths of the way from one arm to the next.
    swirl: Vec<u8>,
    small: bool,
    /// The name as each slice has it, and what's round that.
    names: Vec<[Path; 2]>,
}

/// Which way (`x`, `y`) is, as near as a pixel shows: a quarter of a million of them are wanted at once.
fn round(x: f32, y: f32) -> f32 {
    let (a, b) = (x.abs(), y.abs());
    let k = a.min(b) / a.max(b).max(1e-6);
    let q = k * k;
    let turn = ((-0.046_496_47 * q + 0.159_314_22) * q - 0.327_622_76) * q * k + k;
    let turn = if b > a { FRAC_PI_2 - turn } else { turn };
    let turn = if x < 0.0 { PI - turn } else { turn };
    if y < 0.0 { -turn } else { turn }
}

/// How far apart the swirl's arms are, and where its middle is.
const ARMS: f32 = 66.0;
const ROUND: P = (320.0, 220.0);

impl Loaf {
    fn new(small: bool) -> Loaf {
        let names = (0..=loaf::SLICES).map(Loaf::name).map(|name| [stouter(&name, if small { 10.0 } else { 6.0 }), name]).collect();
        let whole = Path::svg("M40 402V158C6 146 2 66 58 40C140 4 500 4 582 40C638 66 634 146 600 158V402Z");
        let crumb = Path::svg("M56 402V146C22 132 24 78 70 56C150 22 490 22 570 56C616 78 618 132 584 146V402Z");
        let swirl = (0..640 * 404)
            .map(|i| ((i % 640) as f32 + 0.5 - ROUND.0, (i / 640) as f32 + 0.5 - ROUND.1))
            // Whole ways round are all one, which is what's left in a byte.
            .map(|(x, y)| (((x * x + y * y).sqrt() / ARMS - round(x, y) / PI + 8.0) * 256.0) as i32 as u8)
            .collect();
        // A little further than it goes, under the crust, for nothing to show between them.
        let under = stouter(&crumb, 4.0);
        let rows = (0..404)
            .map(|y| y as f32 + 0.5)
            .map(|y| {
                let edges = under.runs.iter().flat_map(|r| (0..r.len()).map(|i| (r[i], r[(i + 1) % r.len()])));
                edges.filter(|(a, b)| (a.1 <= y) != (b.1 <= y)).map(|(a, b)| lerp(a.0, b.0, (y - a.1) / (b.1 - a.1))).fold((f32::MAX, f32::MIN), |m, x| (m.0.min(x), m.1.max(x)))
            })
            .collect();
        // Only what shows of each: the line's a line, and the crust's what's round the crumb.
        let line = edge_of(&whole, 3.0);
        let crust = whole.and(Path { runs: crumb.runs.iter().map(|r| r.iter().rev().copied().collect()).collect() });
        let thirds = |p: &Path| [(-20.0, 91.0), (89.0, 551.0), (549.0, 660.0)].map(|(from, to)| between(&p.moved(&SWAP), from, to).moved(&SWAP));
        let top = |p: &Path| thirds(&between(p, -20.0, 170.0));
        Loaf { behind: [top(&line), top(&crust)], line: thirds(&line), crust: thirds(&crust), crumb: rows, swirl, small, names }
    }

    /// A slice's crumb, down to `low`: `back` is the way from the picture to its plane, and `colors` what each place round the swirl is.
    ///
    /// It tips over its foot, so all of any row of the picture is as far off: where that is on the slice is worked out once a row, and then it's one
    /// step along the swirl for each pixel. Its edges are the crust's to draw.
    fn crumbs(&self, s: &mut Stage, back: &[f32; 9], low: f32, way: f32, colors: &[[u8; 4]; 256]) {
        let (w, k) = (s.w, s.k);
        for (y, row) in s.pixels_mut().as_chunks_mut::<4>().0.chunks_exact_mut(w).take((low * k).max(0.0) as usize).enumerate() {
            let y = (y as f32 + 0.5) / k;
            let over = 1.0 / (back[7] * y + back[8]);
            let v = (back[4] * y + back[5]) * over + FOOT;
            let (step, from) = (back[0] * over, (back[1] * y + back[2]) * over);
            if !(0.0..403.0).contains(&v) || !(step > 1e-3 && from.is_finite()) {
                continue;
            }
            let (Some(swirl), Some((l, r))) = (self.swirl.get(v as usize * 640..(v as usize + 1) * 640), self.crumb.get(v as usize)) else { continue };
            let at = |u: f32| (((u - from) / step * k).round().max(0.0) as usize).min(w);
            let (first, last) = (at(*l), at(*r));
            // In 65536ths of a place on the plane, from the other side if it goes round the other way.
            let u = from + step * (first as f32 + 0.5) / k;
            let (u, step) = if way > 0.0 { (u, step) } else { (639.9 - u, -step) };
            let (mut u, step) = ((u * 65536.0) as i32, (step / k * 65536.0) as i32);
            for p in row.get_mut(first..last).unwrap_or_default() {
                *p = colors[swirl.get((u >> 16) as usize).map_or(0, |v| usize::from(*v))];
                u += step;
            }
        }
    }

    /// The name as slice `n` has it, on its own plane: what there is of it so far.
    fn name(n: usize) -> Path {
        let m = put(98.0, 86.0, 200.0, 0.0);
        let k = |from: f32, long: f32| span(n as f32, from, long);
        let logo = logo();
        let drop = |k: f32| logo.drop.moved(&Map::scale(k, k).about(DROP));
        // First a drop, by itself, and then the p closing round it: all of it that isn't its drop, let out from there.
        let round = k(6.0, 5.0);
        let mut out = Path::default();
        if round <= 0.0 {
            out = out.and(drop(k(0.0, 6.0)));
        } else {
            let mut p = logo.letters[0].clone();
            let grow = Map::scale(lerp(0.56, 1.0, round), lerp(0.86, 1.0, round)).about(DROP);
            if let Some(outline) = p.runs.first_mut() {
                // Its bowl, and then its leg.
                outline.iter_mut().for_each(|q| *q = grow.at((q.0, if q.1 > 1.01 { lerp(1.01, q.1, round) } else { q.1 })));
            }
            out = out.and(p);
        }
        // The H's tubes come up out of the bench, and then there's a pipe between them.
        let up = k(8.0, 5.0);
        if up > 0.0 {
            out = out.and(Path::rect(0.86, 1.0 - up, 0.30, up)).and(Path::rect(1.35, 1.0 - up, 0.30, up));
        }
        let pipe = k(13.0, 2.0);
        if pipe > 0.0 {
            out = out.and(Path::rect(1.15, 0.35, 0.21 * pipe, 0.28));
        }
        // And the 1 leans in.
        let one = k(12.0, 7.0);
        if one > 0.0 {
            out = out.and(logo.letters[2].moved(&Map::turn(1.35 * (1.0 - one)).about((2.22, 1.0)).then(Map::shift(0.75 * (1.0 - one), 0.0))));
        }
        out.moved(&m)
    }
}

/// What somebody lost in it: a key, a button or a teaspoon, about its middle.
fn lost(which: u32) -> Path {
    let hole = |p: Path| Path { runs: p.runs.into_iter().map(|mut r| { r.reverse(); r }).collect() };
    match which {
        0 => Path::svg("M-8 -7H62V-7C62 -7 62 24 62 24H50V9H42V18H30V7H-8C-14 24 -34 32 -50 24C-68 14 -68 -14 -50 -24C-34 -32 -14 -24 -8 -7Z").and(hole(Path::circle((-40.0, 0.0), 12.0))),
        1 => [(-9.0, -9.0), (9.0, -9.0), (9.0, 9.0), (-9.0, 9.0)].into_iter().fold(Path::circle((0.0, 0.0), 36.0), |all, at| all.and(hole(Path::circle(at, 5.0)))),
        _ => Path::svg("M-74 -4C-60 -8 -40 -6 6 -4C16 -18 40 -26 58 -20C78 -14 78 14 58 20C40 26 16 18 6 4C-40 6 -60 8 -74 4C-78 2 -78 -2 -74 -4Z"),
    }
}

impl Brackle {
    fn loaf(&mut self, s: &mut Stage, at: f32, air: &Air) {
        let small = s.small();
        if self.loaf.as_ref().is_none_or(|l| l.small != small) {
            self.loaf = Some(Loaf::new(small));
        }
        let Some(kept) = &self.loaf else { return };
        let x = if at < loaf::PUSHED { on(s, at) } else { off(at - loaf::PUSHED) };
        let gone = dropped(at - loaf::TAPS, 900.0);
        // All of it's where any TV shows it, crust and all. A set has it as big as its picture.
        let (wide, bench_top, size) = (s.wide(), top_of_bench(small), if small { 1.0 } else { 0.9 });
        let above = |up: f32| bench_top - (FOOT - up) * size;
        s.fill(&Path::rect(0.0, 0.0, wide, bench_top), &Map::shift(x, gone), UMBER);
        if gone > 0.0 {
            s.fill(&Path::rect(0.0, 0.0, wide, 3.0), &Map::shift(x, gone), CREAM);
        }
        let taps = (0..loaf::SLICES).filter(|n| at >= cut_at(*n)).count();
        let (swirl, name) = [(OCHRE, BRICK), (OCHRE, ORANGE), (BOXWOOD, BRICK)][(air.chance(41) * 3.0) as usize % 3];
        let way = if air.chance(42) < 0.5 { 1.0 } else { -1.0 };
        let what = if air.chance(44) < 0.083 { self.mouse.all[0].moved(&Map([110.0, 0.0, -55.0, 0.0, 110.0, -58.0])) } else { lost((air.chance(43) * 3.0) as u32) };
        let eye = Eye::new([320.0, 150.0, -900.0], [320.0, 150.0, 0.0], 0.0, 900.0, (320.0, 150.0));
        // The loaf as it is, and before it every slice on its way down, knocked there by the pointer, the last that was cut first: each only down
        // to where the next hides it.
        let arms: [[u8; 4]; 1024] = std::array::from_fn(|i| { let [r, g, b] = mix(CREAM, swirl, ((i as f32 - 512.0).abs() - 256.0) * ARMS * s.k / 1024.0 + 0.5); [b, g, r, 255] });
        let place = |n: usize| {
            let since = (at - cut_at(n)).max(0.0);
            (PUSH * since + 0.5 * FALL * since * since, 0.5 * span(since, 0.0, 0.2))
        };
        for n in (0..=taps).rev() {
            let still = n == taps;
            let (down, lean) = if still { (gone, 0.0) } else { place(n) };
            if down > 420.0 && !still {
                continue;
            }
            // Its own plane's origin at its foot, on the bench: that's what it tips over.
            let card = eye.card([x + 320.0 * (1.0 - size), bench_top + down, 0.0], [lean, 0.0, 0.0], size);
            let low = if n == 0 { 480.0 } else { place(n - 1).0 + above(116.0) };
            let foot = Map::shift(0.0, -FOOT);
            let put_there = |path: &Path, m: Map| between(&path.moved(&m.then(foot)).moved(&card), -4.0, low);
            let lay = |s: &mut Stage, parts: &[Path; 3], m: Map, c: Rgb| parts.iter().for_each(|p| s.fill(&put_there(p, m), &Map::ID, c));
            if !still && !small {
                // How thick it's cut: its crust's top, behind its face.
                lay(s, &kept.behind[0], Map::shift(0.0, -11.0), CREAM);
                lay(s, &kept.behind[1], Map::shift(0.0, -11.0), mix(BRICK, UMBER, 0.35));
            }
            let turn = n as f32 * 0.075 * 256.0;
            let turned: [[u8; 4]; 256] = std::array::from_fn(|i| arms[((i as f32 - turn) * 4.0) as i32 as usize & 1023]);
            kept.crumbs(s, &card.back(), low, way, &turned);
            lay(s, &kept.crust, Map::ID, BRICK);
            lay(s, &kept.line, Map::ID, CREAM);
            if (7..=10).contains(&n) && !small {
                let m = Map::turn(-0.35 + 0.02 * n as f32).then(Map::shift(455.0, 150.0));
                s.fill(&put_there(&stouter(&what, 7.0), m), &Map::ID, CREAM);
                s.fill(&put_there(&what, m), &Map::ID, UMBER);
            }
            if let Some([round, letters]) = kept.names.get(n) {
                s.fill(&put_there(round, Map::ID), &Map::ID, CREAM);
                s.fill(&put_there(letters, Map::ID), &Map::ID, name);
            }
        }
        let tap = (0..loaf::SLICES).map(|n| tap(at, cut_at(n))).fold(tap(at, loaf::TAPS), f32::max);
        let last = cut_at(loaf::SLICES - 1);
        let (rest, away) = ((320.0 + 110.0 * size, above(10.0)), (800.0, above(24.0)));
        let tip = led(at, &[(0.22, away), (0.42, rest), (last + 0.05, rest), (last + 0.25, away), (loaf::TAPS - 0.24, away), (loaf::TAPS - 0.04, rest), (loaf::TAPS + 0.04, rest), (loaf::TAPS + 0.2, away)]);
        pointer(s, (tip.0 - 3.0 * tap, tip.1 + 9.0 * tap), 0.03 - 0.03 * tap);
        bench(s, (x, 0.0), t::BRACKLE_LOAF.t(), "");
        taken(s, (430.0, 436.0), at - loaf::PUSHED);
    }
}

// --- What it does to a video ------------------------------------------------------------------------------------------------------------------

/// What's been on, for what comes after it: when the last cut was, when there was last a fact up, and what the labels are on.
#[derive(Default)]
struct Seen {
    cut: Option<f64>,
    fact: f64,
    /// Where a fact's been put, for as long as it's up.
    place: P,
    paused: f64,
    since: f64,
    labels: Vec<P>,
    labeled: f64,
}

/// How many across the grain is, before it's the same again.
const GRAIN: usize = 256;

/// What the grain does to one pixel: how much lighter it's made, and how much darker.
#[derive(Clone, Copy)]
struct Grain {
    up: [u8; 4],
    down: [u8; 4],
}

fn grain() -> Vec<[Grain; GRAIN]> {
    let of = |i: usize| {
        let n = (chance(i as u32, 81) + chance(i as u32, 82) - 1.0) * 11.0;
        let all = |n: f32| { let n = n.max(0.0) as u8; [n, n, n, 0] };
        Grain { up: all(n), down: all(-n) }
    };
    (0..GRAIN).map(|y| std::array::from_fn(|x| of(y * GRAIN + x))).collect()
}

/// The corners of the gate the film's shown through, and as much of its edge as shows.
fn framed(s: &mut Stage) {
    const ROUND: f32 = 24.0;
    let wide = s.wide();
    let edge = if s.small() { 0.0 } else { 4.0 };
    // Each side and each corner by itself: nothing's in the middle, and it needn't be gone over to find that out.
    if edge > 0.0 {
        for side in [[0.0, 0.0, wide, edge], [0.0, 480.0 - edge, wide, edge], [0.0, 0.0, edge, 480.0], [wide - edge, 0.0, edge, 480.0]] {
            s.fill(&Path::rect(side[0], side[1], side[2], side[3]), &Map::ID, UMBER);
        }
    }
    for (x, y, across, down) in [(edge, edge, 1.0, 1.0), (wide - edge, edge, -1.0, 1.0), (wide - edge, 480.0 - edge, -1.0, -1.0), (edge, 480.0 - edge, 1.0, -1.0)] {
        let round = (0..=10).map(|i| i as f32 / 10.0 * FRAC_PI_2).map(|a| (ROUND * (1.0 - a.sin()), ROUND * (1.0 - a.cos())));
        let corner = [(-1.0, -1.0), (ROUND, -1.0)].into_iter().chain(round).chain([(-1.0, ROUND)]);
        s.fill(&Path::of(corner.map(|(u, v)| (x + u * across, y + v * down)).collect()), &Map::ID, UMBER);
    }
}

/// The faded print's red, green and blue: how much of each of the three it was there is in each, and what's added. The blue and most of the
/// green are gone, so black's umber, white's tea and a sky's dusty pink.
const FADED: [[f32; 4]; 3] = [[0.60, 0.31, 0.16, 0.125], [0.17, 0.51, 0.04, 0.080], [0.05, 0.34, 0.14, 0.045]];

/// A row of a picture, each pixel's red, green and blue shared out as `of` says, in 128ths, with its last put to whatever that comes to.
fn dyed(row: &mut [[u8; 4]], of: &[[u16; 4]; 4]) {
    use std::arch::x86_64::*;
    let (fours, rest) = row.as_chunks_mut::<4>();
    // Safety: SSE2 is every 64-bit PC's, and all that's loaded and stored is sixteen bytes that are there.
    unsafe {
        let twice = |k: &[u16; 4]| { let k = _mm_loadl_epi64(k.as_ptr().cast()); _mm_unpacklo_epi64(k, k) };
        let [r, g, b, up] = [twice(&of[0]), twice(&of[1]), twice(&of[2]), twice(&of[3])];
        let (zero, whole) = (_mm_setzero_si128(), _mm_set1_epi32(0xff00_0000u32 as i32));
        // Two pixels: each one's blue four times over, and its green, and its red, by what each of those goes to.
        let two = |p: __m128i| {
            let blue = _mm_mullo_epi16(_mm_shufflehi_epi16::<0b00_00_00_00>(_mm_shufflelo_epi16::<0b00_00_00_00>(p)), b);
            let green = _mm_mullo_epi16(_mm_shufflehi_epi16::<0b01_01_01_01>(_mm_shufflelo_epi16::<0b01_01_01_01>(p)), g);
            let red = _mm_mullo_epi16(_mm_shufflehi_epi16::<0b10_10_10_10>(_mm_shufflelo_epi16::<0b10_10_10_10>(p)), r);
            _mm_srli_epi16::<7>(_mm_add_epi16(_mm_add_epi16(blue, green), _mm_add_epi16(red, up)))
        };
        let four = |p: __m128i| _mm_or_si128(_mm_packus_epi16(two(_mm_unpacklo_epi8(p, zero)), two(_mm_unpackhi_epi8(p, zero))), whole);
        for p in fours {
            _mm_storeu_si128(p.as_mut_ptr().cast(), four(_mm_loadu_si128(p.as_ptr().cast())));
        }
        for p in rest {
            *p = _mm_cvtsi128_si32(four(_mm_cvtsi32_si128(i32::from_le_bytes(*p)))).to_le_bytes();
        }
    }
}

impl Brackle {
    /// The print's faded, as they do. It lets go as far as it's asked to.
    fn faded(&self, s: &mut Stage, air: &Air) {
        let keep = 1.0 - air.bare.clamp(0.0, 1.0);
        // Its lamp's a little brighter for a kick.
        let lamp = 1.0 + 0.07 * air.cue.kick;
        // How much of a pixel's red, its green and its blue goes to each of the three it'll be, and what there is of each anyway: blue first, in
        // 128ths.
        let of = |from: usize| -> [u16; 4] {
            let k = |to: usize| match from {
                3 => FADED[to][3] * 255.0 * keep + 0.5,
                _ => lerp(if from == to { 1.0 } else { 0.0 }, FADED[to][from] * lamp, keep),
            };
            [k(2), k(1), k(0), 0.0].map(|v| (v * 128.0 + 0.5) as u16)
        };
        let all = [of(0), of(1), of(2), of(3)];
        let (w, small) = (s.w, s.small());
        for (y, row) in s.pixels_mut().as_chunks_mut::<4>().0.chunks_exact_mut(w).enumerate() {
            dyed(row, &all);
            if !small {
                self.grainy(row, y, air.cue.t, 0);
            }
        }
        if !small && keep > 0.5 {
            self.dirt(s, air.cue.t);
            self.hair(s, air.cue.t);
        }
    }

    /// The grain over row `y` of a picture, halved `less` times: another every twenty-fourth of a second.
    #[inline]
    fn grainy(&self, row: &mut [[u8; 4]], y: usize, t: f64, less: u32) {
        let frame = (t * 24.0) as u32;
        let (gx, gy) = ((chance(frame, 83) * 97.0) as usize, (chance(frame, 84) * GRAIN as f32) as usize);
        let Some(grain) = self.grain.get((y + gy) % GRAIN).and_then(|g| g.get(gx..)) else { return };
        for part in row.chunks_mut(GRAIN - 97) {
            for (p, n) in part.iter_mut().zip(grain) {
                *p = std::array::from_fn(|i| p[i].saturating_add(n.up[i] >> less).saturating_sub(n.down[i] >> less));
            }
        }
    }

    /// The same over all of what's been laid: half of it, for what's under that to have its own.
    fn grained(&self, s: &mut Stage, t: f64) {
        if s.small() {
            return;
        }
        let w = s.w;
        for (y, row) in s.pixels_mut().as_chunks_mut::<4>().0.chunks_exact_mut(w).enumerate() {
            self.grainy(row, y, t, 1);
        }
    }

    /// A hair that's got into the gate, where it stays for as long as the film does: it's the gate's, so what's being shown goes by under it, and
    /// all that moves is its end.
    fn hair(&self, s: &mut Stage, t: f64) {
        let who = self.seen.cut.unwrap_or(0.0) as u32;
        if chance(who, 111) < 0.4 {
            return;
        }
        let (x, long, bend) = (110.0 + 420.0 * chance(who, 112), 24.0 + 16.0 * chance(who, 113), (chance(who, 114) - 0.5) * 60.0);
        let shakes = |i: u32| (chance((t * 24.0) as u32, 115 + i) - 0.5) * 3.0;
        let run: Vec<P> = (0..=10).map(|i| i as f32 / 10.0).map(|k| (x + bend * k * k + shakes(0) * k * k * k, 2.0 + long * (k * 2.2).sin() + shakes(1) * k * k)).collect();
        s.fill(&Path::ribbon(&run, |k| 2.0 - 0.9 * k), &Map::ID, UMBER);
    }

    /// What's got onto the print: a speck now and then, there for one of its pictures; and a scratch that stays a while.
    fn dirt(&self, s: &mut Stage, t: f64) {
        let frame = (t * 24.0) as u32;
        if chance(frame, 91) < 0.10 {
            let (x, y) = (chance(frame, 92) * 600.0 + 20.0, chance(frame, 93) * 440.0 + 20.0);
            let c = if chance(frame, 94) < 0.6 { UMBER } else { CREAM };
            if chance(frame, 95) < 0.4 {
                let turn = chance(frame, 96) * TAU;
                let run: Vec<P> = (0..=8).map(|i| i as f32 / 8.0).map(|k| (x + (turn + k * 2.2).cos() * 22.0 * k, y + (turn + k * 1.4).sin() * 22.0 * k)).collect();
                s.fill(&Path::ribbon(&run, |_| 1.1), &Map::ID, faint(c, 0.8));
            } else {
                s.fill(&Path::ellipse((x, y), 1.4 + 1.8 * chance(frame, 97), 1.2), &Map::ID, faint(c, 0.85));
            }
        }
        let long = (t / 5.0) as u32;
        if chance(long, 98) < 0.34 && (t / 5.0).fract() < 0.36 {
            let x = 40.0 + 560.0 * chance(long, 99) + 2.0 * (chance(frame, 90) - 0.5);
            s.fill(&Path::rect(x, 0.0, 0.9, 480.0), &Map::ID, faint(CREAM, 0.42));
        }
    }

    /// Now and then, when there's nothing else to be said of a video, what's in it is pointed out: three of them, A, B and C, and what each is.
    fn labeled(&mut self, s: &mut Stage, air: &Air) {
        let Some(cut) = self.seen.cut else { return };
        let (now, seen) = (air.cue.t, &mut self.seen);
        let age = (now - cut) as f32;
        const FROM: f32 = 12.4;
        const LONG: f32 = 8.0;
        let turn = (cut * 0.31) as u32;
        if s.small() || (air.heads.is_empty() && seen.labels.is_empty()) || air.bare > 0.0 || chance(air.seed ^ turn, 101) > 0.55 || !(FROM..FROM + LONG).contains(&age) || seen.fact > cut {
            seen.labels.clear();
            return;
        }
        let (t, left) = (age - FROM, FROM + LONG - age);
        // Each keeps to the one it was on: to whichever's nearest to where that was, or where that was if there's nobody left.
        let mut there: Vec<P> = air.heads.iter().map(|h| (h.0.0, h.0.1 - h.1 * 0.32)).collect();
        if seen.labels.is_empty() || (!there.is_empty() && (now < seen.labeled || now - seen.labeled > 0.5)) {
            there.truncate(3);
            there.sort_by(|a, b| a.0.total_cmp(&b.0));
            seen.labels = there;
        } else {
            for at in &mut seen.labels {
                let near = there.iter().enumerate().min_by(|a, b| { let far = |p: &P| (p.0 - at.0).hypot(p.1 - at.1); far(a.1).total_cmp(&far(b.1)) }).map(|(i, p)| (i, *p));
                if let Some((i, p)) = near {
                    // As fast as anything that's pushed, at the most.
                    let far = (p.0 - at.0).hypot(p.1 - at.1);
                    let k = ((now - seen.labeled) as f32 * PUSH * 0.5 / far.max(1e-3)).min(1.0);
                    *at = (lerp(at.0, p.0, k), lerp(at.1, p.1, k));
                    there.swap_remove(i);
                }
            }
        }
        seen.labeled = now;
        for (i, at) in seen.labels.iter().enumerate() {
            let since = t - 0.35 - i as f32 * 0.5;
            // Back up their lines, before what says what they are goes.
            let going = left - 0.5;
            if since <= 0.0 || going <= 0.0 {
                continue;
            }
            // The letter stays where it is; the line's what has to keep up.
            let plate = (150.0 + i as f32 * 170.0, 58.0);
            let far = (at.0 - plate.0).hypot(at.1 - plate.1).max(1.0);
            let k = (since.min(going) * PUSH * 0.6 / far).min(1.0);
            let end = (lerp(plate.0, at.0, k), lerp(plate.1, at.1, k));
            s.fill(&Path::ribbon(&[plate, end], |_| 4.6).and(Path::circle(end, 5.2)), &Map::ID, UMBER);
            s.fill(&Path::ribbon(&[plate, end], |_| 2.2).and(Path::circle(end, 3.8)), &Map::ID, CREAM);
            enamel(s, &Path::circle(plate, 17.0), &Map::ID, UMBER, 3.0);
            let w = word(&LABEL, LETTERS[i.min(2)], 0.0);
            s.say(&w, (plate.0, plate.1 - 7.5), 15.0, Set::Middle, CREAM);
        }
        // And what they are, on the bench's shorter brother.
        let key: String = LETTERS.iter().take(seen.labels.len()).map(|l| t::BRACKLE_KEY.with(&[("letter", l)])).collect::<Vec<_>>().join("     ");
        let w = word(cast_for(&key, &LABEL), &key, 0.02);
        let wide = w.wide * 13.0 + 44.0;
        // Pushed off again to the left, and then the pointer goes back the way it came.
        let x = SAFE[0] - 22.0 + on(s, t) - (0.54 - left).max(0.0) * PUSH;
        stand(s, x, 403.0, wide, 34.0);
        s.say(&w, (x + 22.0, 413.5), 13.0, Set::Left, CREAM);
        let edge = x + wide + 3.0;
        let tip = if edge < 0.0 { -edge } else { edge + (t - 0.31).min(left - 0.54).max(0.0) * PUSH };
        if tip < 700.0 {
            pointer(s, (tip, 419.0), -0.10);
        }
    }
}

const LETTERS: [&str; 3] = ["A", "B", "C"];

/// A short bench on its two legs, its top left at (`x`, `y`).
fn stand(s: &mut Stage, x: f32, y: f32, wide: f32, tall: f32) {
    let legs = Path::rect(x + 22.0, y + tall - 2.0, 13.0, 90.0).and(Path::rect(x + wide - 35.0, y + tall - 2.0, 13.0, 90.0));
    let top = Path::rect(x, y, wide, tall);
    s.fill(&stouter(&legs, 2.6).and(stouter(&top, 2.6)), &Map::ID, CREAM);
    s.fill(&legs.and(top), &Map::ID, UMBER);
}

// --- The song's lines -------------------------------------------------------------------------------------------------------------------------

/// `text` in one line `cap` tall if there's room for it, or nearly as tall if there almost is; or else in two; and in one that's cut short where
/// two won't do.
fn headed(cast: &'static Cast, text: &str, cap: f32, wide: f32) -> (Vec<Rc<Word>>, f32) {
    thread_local! {
        static HEADS: Kept<(Vec<Rc<Word>>, f32)> = const { Kept::new() };
    }
    HEADS.with(|k| k.of(text, [cap, wide, 0.0], || head_for(cast, text, cap, wide)))
}

fn head_for(cast: &'static Cast, text: &str, cap: f32, wide: f32) -> (Vec<Rc<Word>>, f32) {
    const TRACK: f32 = 0.01;
    if word(cast_for(text, cast), text, TRACK).wide * cap * 0.7 <= wide {
        let (w, size) = fitted(cast, text, cap, cap * 0.7, wide, TRACK);
        return (vec![w], size);
    }
    for size in [0.7, 0.62, 0.54, 0.46].map(|k| k * cap) {
        let lines = wrapped(cast, text, wide / size, TRACK);
        if (1..=2).contains(&lines.len()) && lines.iter().all(|l| l.wide * size <= wide) {
            return (lines, size);
        }
    }
    let (w, size) = fitted(cast, text, cap, 8.5, wide, TRACK);
    (vec![w], size)
}

impl Brackle {
    /// As it begins: a short bench, pushed on, with the lines on it, a row of test tubes that are the song, and the pointer to go through them.
    fn short_bench(&self, s: &mut Stage, lines: &Lines, t: f32, left: f32, air: &Air) {
        const X: f32 = SAFE[0] - 23.0;
        const WIDE: f32 = 422.0;
        const TOP: f32 = 336.0;
        let leaves = 0.52 - left;
        let x = X + (640.0 - X - t * PUSH).max(0.0) - (leaves * PUSH).max(0.0);
        // Eight tubes, a band of the song in each.
        for (i, band) in air.cue.bands.iter().take(8).enumerate() {
            let m = Map::shift(x + WIDE - 150.0 + i as f32 * 17.0, TOP - 40.0);
            let glass = Path::svg("M0 0H10V33C10 42 0 42 0 33Z");
            s.fill(&stouter(&glass, 2.2), &m, CREAM);
            s.fill(&glass, &m, UMBER);
            let level = lerp(35.0, 4.0, band.clamp(0.0, 1.0));
            s.fill(&between(&glass, level, 44.0), &m, [ORANGE, OCHRE][i % 2]);
        }
        stand(s, x, TOP, WIDE, 98.0);
        let n = (60.0 / air.beat.max(0.05)).round();
        let fig = t::BRACKLE_FIG.with(&[("n", &n)]);
        let w = word(cast_for(&fig, &LABEL), &fig, 0.02);
        let plate = Path::rect(0.0, 0.0, w.wide * 11.5 + 22.0, 25.0);
        enamel(s, &plate, &Map::shift(x + 24.0, TOP - 28.0), OCHRE, 2.6);
        s.say(&w, (x + 35.0, TOP - 21.5), 11.5, Set::Left, UMBER);
        // Whatever lines there are, in the middle of it: each how tall, and how much of the bench it takes.
        let mut rows: Vec<(Rc<Word>, f32, f32, Rgb)> = Vec::new();
        for (i, (text, cast, cap, tall, c)) in [(lines.title, &SENTENCE, 20.0, 32.0, CREAM), (lines.artist, &SENTENCE, 13.5, 25.0, OCHRE), (lines.source, &LABEL, 10.5, 19.0, CREAM)].into_iter().enumerate() {
            if text.trim().is_empty() {
                continue;
            }
            if i == 0 {
                let (words, size) = headed(cast, text, cap, WIDE - 48.0);
                let last = words.len().saturating_sub(1);
                rows.extend(words.into_iter().enumerate().map(|(i, w)| (w, size, if last == 0 { tall } else if i < last { size + 6.0 } else { size + 12.0 }, c)));
            } else {
                let (w, size) = fitted(cast, text, cap, 8.0, WIDE - 48.0, 0.01);
                rows.push((w, size, tall, c));
            }
        }
        let mut y = TOP + (98.0 - rows.iter().map(|r| r.2).sum::<f32>()) / 2.0 + 3.0;
        // Where each ends, its middle and its foot.
        let mut ends: Vec<(P, f32)> = Vec::new();
        for (w, size, tall, c) in &rows {
            // Each in the middle of the room it has, a little high, for what hangs under its line.
            let top = y + (tall - size) * 0.36;
            s.fill(&w.path(), &put(x + 24.0, top, *size, 0.0), *c);
            ends.push(((X + 24.0 + w.wide * size, top + size / 2.0), top + size * 1.3));
            y += tall;
        }
        // The pointer pushes the bench on, gives each line a second, keeps time on the last tube, and pushes the bench on again; turned as
        // steep as leaves the lines above readable.
        let edge = |x: f32| (x + WIDE + 4.0, TOP + 50.0);
        let tube = (X + WIDE - 14.0, TOP - 22.0);
        const STEEP: f32 = 0.12;
        let arrived = (640.0 - X) / PUSH;
        let mut way = vec![(0.0, edge(640.0)), (arrived, edge(X)), (arrived + 0.10, (X + WIDE + 60.0, TOP + 40.0))];
        let mut turns = vec![(0.0, (STEEP, 0.0))];
        for (i, (end, _)) in ends.iter().enumerate() {
            let at = 0.62 + i as f32 * 1.05;
            let tip = ((end.0 + 7.0).min(X + WIDE - 30.0), end.1);
            let steep = ends[..i].iter().filter(|(above, _)| above.0 > tip.0).map(|(above, foot)| (tip.1 - 4.0 - foot) / (above.0 - tip.0)).fold(STEEP, f32::min).max(-0.10);
            way.extend([(at, tip), (at + 0.85, tip)]);
            turns.extend([(at, (steep, 0.0)), (at + 0.85, (steep, 0.0))]);
        }
        let read = 0.62 + ends.len() as f32 * 1.05 + 0.1;
        way.push((read, tube));
        turns.push((read, (STEEP, 0.0)));
        let mut tip = led(t, &way);
        if leaves > -0.14 {
            tip = if leaves < 0.0 { let k = 1.0 + leaves / 0.14; let to = edge(X); (lerp(tube.0, to.0, k), lerp(tube.1, to.1, k)) } else if x > -WIDE { edge(x) } else { (-3.0 + (leaves - (WIDE + X) / PUSH) * PUSH * 1.6, TOP + 50.0) };
        } else if t > read {
            tip.0 += 11.0 * (1.0 - air.cue.kick.max(air.cue.snap)).clamp(0.0, 1.0);
        }
        if tip.0 < 700.0 {
            pointer(s, tip, -led(t, &turns).0);
        }
    }

    /// As it ends: the lines on slats, let down on strings from above the picture; and let go of.
    fn hung_out(&self, s: &mut Stage, lines: &Lines, t: f32, left: f32) {
        const MIDDLE: f32 = SAFE[0] + 200.0;
        let rows = [(lines.title, &SENTENCE, 21.0, 52.0, UMBER, CREAM), (lines.artist, &SENTENCE, 14.0, 38.0, OCHRE, UMBER), (lines.source, &LABEL, 11.0, 31.0, CREAM, UMBER), (lines.by, &LABEL, 12.5, 34.0, BRICK, CREAM)];
        let gone = 0.62 - left;
        let mut foot = 58.0;
        let mut above = -20.0;
        let mut slats = Vec::new();
        for (i, (text, cast, cap, tall, ground, ink)) in rows.into_iter().filter(|r| !r.0.trim().is_empty()).enumerate() {
            let (words, size) = if i == 0 { headed(cast, text, cap, 400.0) } else { let (w, size) = fitted(cast, text, cap, 9.0, 400.0, 0.01); (vec![w], size) };
            let wide = words.iter().map(|w| w.wide).fold(0.0, f32::max) * size + 48.0;
            let tall = tall + (words.len() - 1) as f32 * (size + 9.0) - if words.len() > 1 { 8.0 } else { 0.0 };
            // They're let go of together, and each stops where its strings say. At the last the strings are cut, lowest first.
            let y = if gone > 0.0 { foot + 0.5 * FALL * 1.6 * (gone - 0.03 * (3 - i.min(3)) as f32).max(0.0).powi(2) } else { dropped(t - 0.05, foot + tall + 10.0) - tall - 10.0 };
            slats.push((y, above, words, size, wide, tall, ground, ink));
            above = y + tall;
            foot += tall + 15.0;
        }
        for (i, (y, above, _, _, wide, ..)) in slats.iter().enumerate() {
            let before = if i == 0 { *wide } else { slats[i - 1].4 };
            let side = (wide.min(before) / 2.0 - 16.0).max(10.0);
            let from = if gone > 0.0 && i == 0 { *y - 40.0 } else { *above };
            for x in [MIDDLE - side, MIDDLE + side] {
                let string = Path::rect(x - 1.2, from.min(*y), 2.4, (*y - from).abs());
                s.fill(&stouter(&string, 1.3), &Map::ID, UMBER);
                s.fill(&string, &Map::ID, CREAM);
            }
        }
        for (y, _, words, size, wide, tall, ground, ink) in &slats {
            enamel(s, &Path::rect(MIDDLE - wide / 2.0, *y, *wide, *tall), &Map::ID, *ground, 3.0);
            let line = size + 9.0;
            for (i, w) in words.iter().enumerate() {
                s.say(w, (MIDDLE, y + (tall - size - line * (words.len() - 1) as f32) / 2.0 + i as f32 * line), *size, Set::Middle, *ink);
            }
        }
        // The pointer has a look at each on the way down, and stays with whoever's video it was; until it's time, when it takes the strings away.
        let last = slats.last().map_or((MIDDLE, 200.0), |l| (MIDDLE + l.4 / 2.0 + 6.0, l.0 + l.5 / 2.0));
        let snip = (MIDDLE + 60.0, 34.0);
        if gone > -0.45 {
            let k = span(gone, -0.45, 0.36);
            let from = (last.0.min(620.0), 250.0);
            let away = (gone - 0.05).max(0.0) * PUSH;
            pointer(s, (lerp(from.0, snip.0, k) + away, lerp(from.1, snip.1, k)), 0.10);
        } else if t > 1.0 {
            pointer(s, (last.0 + (1.30 - t).max(0.0) * PUSH * 0.8, last.1), -0.10);
        }
        // The dots in the corner that tell whoever's in the box to have the next reel ready.
        if (0.30..0.30 + frames(4.0)).contains(&t) || (1.0 - frames(4.0)..1.0).contains(&left) {
            s.fill(&Path::circle((590.0, 44.0), 10.0), &Map::ID, OCHRE);
        }
    }
}

// --- What's true ------------------------------------------------------------------------------------------------------------------------------

/// The first number that's said in `text`: not a time's.
fn number_in(text: &str) -> Option<u32> {
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if !chars[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        let mut said = String::new();
        let from = i;
        while let Some(c) = chars.get(i) {
            let on = chars.get(i + 1).is_some_and(char::is_ascii_digit);
            match c {
                '0'..='9' => said.push(*c),
                ',' if on => {}
                _ => break,
            }
            i += 1;
        }
        let beside = [from.checked_sub(1).and_then(|i| chars.get(i)), chars.get(i)];
        let part = beside.iter().flatten().any(|c| **c == ':') || (chars.get(i) == Some(&'.') && chars.get(i + 1).is_some_and(char::is_ascii_digit));
        if !part && said.len() < 9 {
            return said.parse().ok();
        }
        i += 1;
    }
    None
}

impl Brackle {
    /// A card pushed up on two rods, or let down on two strings: what's true on it, and under that the same in mice.
    fn card(&mut self, s: &mut Stage, text: &str, t: f32, left: f32, air: &Air) {
        const WIDE: f32 = 396.0;
        const CAP: f32 = 13.4;
        const LINE: f32 = 23.0;
        const MICE: f32 = 33.0;
        /// The most of them there's room for.
        const MOST: u32 = 7;
        let lines = wrapped(&SENTENCE, text, (WIDE - 40.0) / CAP, 0.012);
        let said = lines.len().clamp(1, 4) as f32;
        let tall = said * LINE + MICE + 33.0;
        // As low as it goes, on whichever side has the fewest faces under it: once, as it comes.
        if t < 0.05 || self.seen.fact + 0.5 < air.cue.t || self.seen.fact > air.cue.t {
            let places = [(64.0, 432.0 - tall), (44.0, 432.0 - tall), (84.0, 432.0 - tall), (200.0, 368.0 - tall), (200.0, 34.0), (44.0, 34.0)];
            let hidden = |p: &P| -> f32 {
                air.heads.iter().map(|(at, r)| { let r = r / 2.0; let over = |a: f32, b: f32, c: f32| (b.min(a + r) - c.max(a - r)).max(0.0); over(at.0, p.0 + WIDE, p.0) * over(at.1, p.1 + tall, p.1) }).sum()
            };
            self.seen.place = places.into_iter().min_by(|a, b| hidden(a).total_cmp(&hidden(b))).unwrap_or((64.0, 300.0));
        }
        self.seen.fact = air.cue.t;
        let (x, rest) = self.seen.place;
        // Up on two rods, which keep clear of what's in the corner; or down on two strings, if it's to be over everybody's heads.
        let out = 1500.0 * t.min(left);
        let y = if rest > 200.0 { (484.0 - out).max(rest) } else { (out - tall - 4.0).min(rest) };
        for at in [x + 54.0, x + WIDE - 54.0] {
            if rest > 200.0 {
                enamel(s, &Path::rect(at.min(474.0) - 5.0, y + tall - 3.0, 10.0, 480.0), &Map::ID, BOXWOOD, 2.6);
            } else {
                let string = Path::rect(at - 1.2, -4.0, 2.4, (y + 4.0).max(0.0));
                s.fill(&stouter(&string, 1.3), &Map::ID, UMBER);
                s.fill(&string, &Map::ID, CREAM);
            }
        }
        let card = Path::rect(x, y, WIDE, tall);
        s.fill(&stouter(&card, 3.0), &Map::ID, UMBER);
        s.fill(&card, &Map::ID, CREAM);
        for (i, line) in lines.iter().take(4).enumerate() {
            s.say(line, (x + 20.0, y + 14.0 + i as f32 * LINE), CAP, Set::Left, UMBER);
        }
        // So many to a mouse as leaves no more of them than can be counted.
        let n = number_in(text);
        let each = [1u32, 2, 5].iter().cycle().zip([1u32, 10, 100, 1000, 10_000, 100_000, 1_000_000].iter().flat_map(|k| [k; 3])).map(|(a, b)| a * b).find(|e| n.unwrap_or(1) <= e * MOST).unwrap_or(1_000_000);
        let many = n.map_or(1.0, |n| n as f32 / each as f32).min(MOST as f32);
        let row = y + said * LINE + 17.0;
        s.fill(&Path::rect(x + 20.0, row - 5.0, WIDE - 40.0, 1.4), &Map::ID, OCHRE);
        for i in 0..many.ceil() as u32 {
            // Each comes out from behind the one before it.
            let since = t - 0.55 - i as f32 * frames(2.5);
            if since <= 0.0 {
                break;
            }
            let at = i as f32 - if i == 0 { 0.0 } else { 1.0 - (since / frames(2.0)).min(1.0) };
            let share = (many - i as f32).min(1.0);
            let m = Map([MICE, 0.0, x + 19.0 + at * (MICE - 0.5), 0.0, MICE, row + 1.0]);
            for (path, c) in [(&self.mouse.all[0], UMBER), (&self.mouse.gaps[0], CREAM)] {
                s.fill(&if share < 1.0 { sliced(path, share) } else { path.clone() }, &m, c);
            }
        }
        let key = if n.is_some() { t::BRACKLE_MOUSE.with(&[("n", &thousands(each))]) } else { t::BRACKLE_MOUSE_FACT.t().to_string() };
        let (w, cap) = fitted(&LABEL, &key, 10.0, 7.0, 124.0, 0.02);
        s.say(&w, (x + WIDE - 20.0 - w.wide * cap, row + MICE * 0.86 - cap), cap, Set::Left, BRICK);
    }
}

/// The left of `path`, `share` of 1 across, cut straight.
fn sliced(path: &Path, share: f32) -> Path {
    between(&path.moved(&SWAP), -1.0, share).moved(&SWAP)
}

// --- The corner, and what's up while it's paused ----------------------------------------------------------------------------------------------

impl Brackle {
    /// The name as three glasses with one liquid in them, as high in each as the song's loud.
    fn vessels(&self, s: &mut Stage, much: f32, air: &Air) {
        const CAP: f32 = 38.0;
        // The line round it, that is.
        const ROUND: f32 = 2.4;
        let x = SAFE[2] - ROUND - WIDE * CAP + (1.0 - much.clamp(0.0, 1.0)) * 156.0;
        let m = put(x, SAFE[3] - ROUND - 1.36 * CAP, CAP, 0.0);
        let name = &logo().all;
        s.fill(&stouter(&name.moved(&m), ROUND), &Map::ID, CREAM);
        s.fill(name, &m, UMBER);
        let level = lerp(1.22, 0.06, (air.cue.loud * 0.75 + air.heat * 0.25).clamp(0.0, 1.0));
        // A kick sets it going, from one glass to the next and back.
        let slop = 0.085 * air.cue.kick * ((air.cue.t % 5.0) as f32 * 1.2 * TAU).sin();
        for (i, letter) in logo().letters.iter().enumerate() {
            s.fill(&between(letter, (level + slop * (i as f32 - 1.0)).max(0.0), 1.4), &m, ORANGE);
        }
        // A snare throws a drop of it out of the 1, high enough not to be a dot on it, and it falls back in.
        let up = (1.0 - air.cue.snap).clamp(0.0, 1.0) / 0.8;
        if up < 1.0 && air.cue.snap > 0.0 && air.cue.loud > 0.3 {
            let p = m.at((2.06 + 0.10 * up, 0.14 - 5.4 * up * (1.0 - up)));
            s.fill(&Path::circle(p, 4.6), &Map::ID, CREAM);
            s.fill(&Path::circle(p, 2.9), &Map::ID, ORANGE);
        }
    }

    /// An afterimage: look at the dot while the name's there, and then while it isn't.
    fn look_at_the_dot(&mut self, s: &mut Stage, text: &str, air: &Air) {
        const LOOK: f32 = 20.0;
        const THEN: f32 = 10.0;
        let small = s.small();
        let seen = &mut self.seen;
        if air.cue.t < seen.paused || air.cue.t - seen.paused > 1.5 {
            seen.since = air.cue.t;
        }
        seen.paused = air.cue.t;
        let t = ((air.cue.t - seen.since) as f32).max(0.0) % (LOOK + THEN);
        let sheet = if small { Path::rect(40.0, 24.0, 560.0, 372.0) } else { Path::rect(52.0, 28.0, 536.0, 332.0) };
        if !small {
            for x in [92.0, 548.0] {
                s.fill(&stouter(&Path::rect(x - 1.2, -4.0, 2.4, 40.0), 1.3), &Map::ID, UMBER);
                s.fill(&Path::rect(x - 1.2, -4.0, 2.4, 40.0), &Map::ID, CREAM);
            }
        }
        s.fill(&stouter(&sheet, 3.0), &Map::ID, UMBER);
        s.fill(&sheet, &Map::ID, CREAM);
        let (cap, top) = if small { (208.0, 62.0) } else { (200.0, 58.0) };
        let m = put(320.0 - WIDE * cap / 2.0, top, cap, 0.0);
        if t < LOOK || small {
            s.fill(&logo().all, &m, ORANGE);
        }
        // On the H's pipe, in the middle of everything.
        s.fill(&Path::circle(m.at((1.255, 0.49)), if small { 14.0 } else { 6.5 }), &Map::ID, UMBER);
        bench(s, (0.0, 0.0), if t < LOOK { t::BRACKLE_DOT.t() } else { t::BRACKLE_BLUE.t() }, text);
    }
}

/// `mouse` over and over, as one shape.
fn crowd(mouse: &Path, all: &[Square]) -> Path {
    let mut out = Path { runs: Vec::with_capacity(all.len() * mouse.runs.len()) };
    for q in all {
        let m = Map([q.size * q.way * 0.94, 0.0, q.x + q.size * (0.5 - 0.47 * q.way), 0.0, q.size * 0.94, q.y + q.size * 0.05]);
        out.runs.extend(mouse.runs.iter().map(|r| r.iter().map(|p| m.at(*p)).collect::<Vec<P>>()));
    }
    out
}

/// A number with its thousands apart.
fn thousands(n: u32) -> String {
    if n < 1000 { n.to_string() } else { format!("{},{:03}", thousands(n / 1000), n % 1000) }
}

impl House for Brackle {
    fn ident(&self, n: usize) -> Span {
        let (before, end, covers) = match n {
            0 => (mice::CUT, mice::END, (mice::CUT - 0.03, mice::BACK + mice::LESS * 3.0)),
            1 => (iron::CUT, iron::END, (iron::SHEET + 0.33, iron::PUSHED)),
            2 => (ball::CUT, ball::END, (ball::HIT, ball::FALLS)),
            _ => (loaf::CUT, loaf::END, (0.33, loaf::TAPS)),
        };
        Span { before, after: end - before, covers: (covers.0 - before, covers.1 - before) }
    }

    fn lay(&mut self, s: &mut Stage, n: usize, t: f32, air: &Air) {
        let span = self.ident(n);
        if !(-span.before..span.after).contains(&t) {
            return;
        }
        self.seen.cut = Some(air.cue.t - f64::from(t));
        let at = t + span.before;
        match n {
            0 => self.mice(s, at, air),
            1 => self.iron(s, at, air),
            2 => self.ball(s, at, air),
            _ => self.loaf(s, at, air),
        }
        self.grained(s, air.cue.t);
        framed(s);
    }

    fn treat(&mut self, s: &mut Stage, air: &Air) {
        self.faded(s, air);
        self.labeled(s, air);
        framed(s);
    }

    fn credits(&mut self, s: &mut Stage, lines: &Lines, t: f32, left: f32, air: &Air) {
        if lines.closing { self.hung_out(s, lines, t, left) } else { self.short_bench(s, lines, t, left, air) }
        framed(s);
    }

    fn fact(&mut self, s: &mut Stage, text: &str, t: f32, left: f32, air: &Air) {
        self.card(s, text, t, left, air);
        framed(s);
    }

    fn bug(&mut self, s: &mut Stage, much: f32, air: &Air) {
        self.vessels(s, much, air);
    }

    fn paused(&mut self, s: &mut Stage, text: &str, air: &Air) {
        self.look_at_the_dot(s, text, air);
        framed(s);
    }

    fn mark(&self) -> Mark {
        Mark { ink: UMBER, paper: OCHRE, cast: &SENTENCE }
    }
}
