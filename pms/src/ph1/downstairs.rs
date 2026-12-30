//! Downstairs: a dance floor of lit glass with people on it, seen from underneath, where mice have a night of their own. The glass is their
//! ceiling and all the light they've got. Every kick's a shoe coming down on it, as big as a car. Every snare's the neighbor's: in his nightcap,
//! up on six bottle caps, knocking on the ceiling with a pencil, furious, and exactly in time. His tail likes it.
//!
//! A mouse is as big here as it is everywhere on the channel, and everything else is as much bigger: a coin's a record, a shoe's four and a
//! half meters long, a ruler reaches from the floor to the glass. Whose shoes they are is never seen.
//!
//! The glass and the floor are behind everything there is, whichever side they're seen from, so they're painted (`Flat`): that's what lets
//! light through one of them be soft and a sole on it be sharp. What stands between them is built.

use std::f32::consts::{PI, TAU};
use std::rc::Rc;

use pms_draw::solid::{Cam, Face, Mesh, Rgb, Sheet, Spot, V3, add, color, cross, mul, sub, turn};
use pms_ears::BANDS;

use super::live::{self, Camera, Cuts, Dot, Shot, drum, lamp, looks, quad, rod, slab};
use super::look::{INK, LOUD};
use super::moves::{Dancer, Move};
use super::place::{Go, Place, dennis};
use crate::feed::motion::ease::{chance, lerp, smooth, span};
use crate::feed::motion::ink::{self, Path};
use crate::feed::motion::letters::{Set, Word};
use crate::feed::motion::{How, Look, Paint, Stage, faint, light, lit};
use crate::feed::pic::mix;
use crate::feed::shape::{Map, P};
use crate::mice::paws::{self, DOWNISH, FIST, OPEN, Paw, paw};
use crate::mice::{Detail, Mouse, Prop, Squeak, rest};

/// The glass: how high it is, how big a tile, how many of them across and away, and where the first one's corner is.
const HIGH: f32 = 4.1;
const TILE: f32 = 3.0;
const ACROSS: i32 = 9;
const AWAY: i32 = 7;
const SIDE: f32 = -13.5;
const FRONT: f32 = -10.5;
/// The one that's missing, over the decks.
const HOLE: (i32, i32) = (4, 5);
/// How long a shoe is.
const LONG: f32 = 5.0;
/// Where the neighbor stands, and how high the pile of bottle caps is that he's on.
const NEIGHBOR: V3 = [4.1, 0.92, -1.2];
/// The top of the decks, and who's behind them.
const DECKS: V3 = [0.0, 0.80, 5.6];
const DJ: V3 = [-0.44, 0.36, 6.27];
/// When each shot ends, in seconds: from upstairs, down through the glass, the room, the neighbor, what he's really up to, on our back, the
/// decks, and the song's name.
static ENDS: [f32; 8] = [2.2, 4.0, 8.0, 10.0, 12.0, 16.0, 19.5, 99.0];
const ABOVE: usize = 0;
const THROUGH: usize = 1;
const ROOM: usize = 2;
const FURIOUS: usize = 3;
const TAIL: usize = 4;
const ON_OUR_BACK: usize = 5;
const AT_THE_DECKS: usize = 6;
/// What's written: the flyer.
const SHEET: (usize, usize) = (512, 362);

/// What it's like down there tonight.
struct Night {
    /// The glass's colors, lit and not.
    glass: [Rgb; 4],
    cold: [Rgb; 4],
    /// The dark, the floor, the walls, and the dust in the light.
    dark: Rgb,
    floor: Rgb,
    wall: Rgb,
    dust: Rgb,
    /// What a shoe is from under it, what's in its shadow, the light that gets by it, and the light it squeezes out as it lands.
    black: Rgb,
    shade: Rgb,
    leak: Rgb,
    burst: [f32; 3],
    /// The light there is without the glass's: on everything, and on faces.
    around: f32,
    front: [f32; 3],
    /// How lit a tile is when it isn't.
    least: f32,
    /// What's on their feet up there, and what color the boots are and the trousers.
    shoes: [usize; 4],
    boots: [Rgb; 4],
    flares: [Rgb; 4],
    /// Whether a tray's been dropped; and whether there's somebody with a mop.
    wet: bool,
    mop: bool,
}

/// Saturday, midnight.
const SATURDAY: Night = Night {
    glass: [[236, 26, 40], [250, 98, 18], [255, 186, 24], [255, 60, 140]],
    cold: [[96, 6, 38], [104, 14, 36], [112, 30, 40], [84, 8, 72]],
    dark: [26, 10, 28],
    floor: [62, 34, 46],
    wall: [66, 26, 46],
    dust: [255, 214, 150],
    black: [16, 6, 12],
    shade: [92, 8, 48],
    leak: [255, 150, 40],
    burst: [1.5, 1.1, 0.6],
    around: 1.0,
    front: [0.50, 0.42, 0.37],
    least: 0.18,
    shoes: [STAR, HEEL, TRAINER, STAR],
    boots: [[222, 30, 44], [246, 238, 218], [252, 188, 32], [94, 48, 146]],
    flares: [[246, 238, 218], [94, 48, 146], [222, 30, 44], [26, 92, 178]],
    wet: false,
    mop: false,
};

/// Somebody's dropped a tray: it's all come through the joints, ice and umbrellas too.
const TRAY: Night = Night {
    glass: [[14, 176, 200], [26, 92, 200], [50, 222, 190], [226, 56, 146]],
    cold: [[6, 48, 72], [10, 26, 78], [10, 62, 66], [70, 14, 60]],
    dark: [6, 20, 32],
    floor: [20, 48, 62],
    wall: [14, 44, 62],
    dust: [200, 255, 244],
    black: [4, 10, 20],
    shade: [6, 40, 78],
    leak: [70, 232, 206],
    burst: [0.7, 1.35, 1.45],
    around: 1.0,
    front: [0.38, 0.44, 0.48],
    least: 0.18,
    shoes: [TRAINER, HEEL, STAR, HEEL],
    boots: [[226, 56, 146], [246, 238, 218], [20, 16, 28], [252, 188, 32]],
    flares: [[20, 30, 70], [226, 56, 146], [246, 238, 218], [14, 146, 160]],
    wet: true,
    mop: false,
};

/// Six in the morning: the lights are up, and there's somebody with a mop.
const MORNING: Night = Night {
    glass: [[250, 226, 160], [244, 214, 146], [255, 236, 184], [240, 204, 140]],
    cold: [[196, 166, 110], [188, 158, 106], [204, 176, 122], [184, 150, 98]],
    dark: [92, 74, 56],
    floor: [150, 128, 96],
    wall: [134, 110, 80],
    dust: [255, 250, 226],
    black: [64, 44, 32],
    shade: [74, 50, 34],
    leak: [226, 186, 112],
    burst: [0.58, 0.52, 0.36],
    around: 2.4,
    front: [0.44, 0.40, 0.33],
    least: 0.55,
    shoes: [RUBBER, RUBBER, RUBBER, RUBBER],
    boots: [[40, 96, 66], [40, 96, 66], [226, 176, 40], [40, 96, 66]],
    flares: [[58, 76, 112], [58, 76, 112], [84, 88, 92], [58, 76, 112]],
    wet: false,
    mop: true,
};

pub(super) struct Downstairs {
    small: bool,
    night: &'static Night,
    room: Mesh,
    boot: Vec<(Face, usize)>,
    soles: Vec<Sole>,
    /// What's cut in a tile.
    bevel: (Vec<Path>, Vec<Path>),
    crowd: Vec<Dancer>,
    dennis: Dancer,
    moves: [Move; 2],
    written: Option<Sheet>,
    named: Option<Named>,
    /// A quarter of the picture each way, for what's soft in it.
    soft: Stage,
    cuts: Cuts,
    /// The kicks there've been, and when the last fell; and the last snare, and how loud that is now.
    kicks: u32,
    kicked: f32,
    knocked: f32,
    snap: f32,
    /// Where the beat was as the song stopped.
    held: Option<(u32, f32)>,
    /// Where we last were, and what we looked at; and that as this shot began.
    eye: (V3, V3),
    from: (V3, V3),
}

pub(super) fn new(small: bool) -> Downstairs {
    Downstairs {
        small,
        night: &SATURDAY,
        room: room(),
        boot: boot(),
        soles: (0..4).map(Sole::new).collect(),
        bevel: bevel(),
        crowd: crowd(small),
        dennis: dennis([0.0; 3], 0.0),
        moves: [Move::Fists, Move::Step],
        written: None,
        named: None,
        soft: Stage::new(160, 120),
        cuts: Cuts::new(&ENDS),
        kicks: 0,
        kicked: -9.0,
        knocked: -9.0,
        snap: 0.0,
        held: None,
        eye: ([0.0, 5.0, -6.0], [0.0; 3]),
        from: ([0.0, 5.0, -6.0], [0.0; 3]),
    }
}

// --- What's painted -------------------------------------------------------------------------------------------------------------------------

/// A flat of the place as a camera sees it: what's drawn on it lands where it is in the picture.
#[derive(Clone, Copy)]
struct Flat {
    cam: Cam,
    k: f32,
    at: V3,
    u: V3,
    v: V3,
}

/// Nearer the camera than this isn't seen.
const NEAR: f32 = 0.12;

impl Flat {
    fn new(cam: &Cam, s: &Stage, at: V3, u: V3, v: V3) -> Flat {
        Flat { cam: cam.sized(s.w, s.h), k: s.k, at, u, v }
    }

    /// Level, and so high: across is across, and up its page is away.
    fn level(cam: &Cam, s: &Stage, high: f32) -> Flat {
        Flat::new(cam, s, [0.0, high, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0])
    }

    /// The same, for a thing with a middle of its own: that at `at`, turned, `scale`d, and mirrored if it's to be.
    fn with(self, at: P, turn: f32, scale: f32, mirrored: bool) -> Flat {
        let (s, c) = turn.sin_cos();
        let f = if mirrored { -scale } else { scale };
        let mix = |a: f32, b: f32| add(mul(self.u, a), mul(self.v, b));
        Flat { at: self.place(at), u: mix(c * scale, s * scale), v: mix(-s * f, c * f), ..self }
    }

    fn up(self, by: f32) -> Flat {
        Flat { at: add(self.at, [0.0, by, 0.0]), ..self }
    }

    fn place(&self, p: P) -> V3 {
        add(self.at, add(mul(self.u, p.0), mul(self.v, p.1)))
    }

    fn sees(&self, p: P) -> V3 {
        self.cam.to(self.place(p))
    }

    fn shown(&self, q: V3) -> P {
        let (w, h) = self.cam.size();
        let f = self.cam.big_f / q[2].max(NEAR);
        ((w / 2.0 + q[0] * f) / self.k, (h / 2.0 - q[1] * f) / self.k)
    }

    /// Where a place on it is in the picture, and how many units a meter is there.
    fn point(&self, p: P) -> Option<(P, f32)> {
        let q = self.sees(p);
        (q[2] > NEAR).then(|| (self.shown(q), self.cam.big_f / q[2] / self.k))
    }
}

impl ink::Place for Flat {
    fn at(&self, p: P) -> P {
        self.shown(self.sees(p))
    }

    fn run(&self, run: &[P], out: &mut Vec<P>) {
        let Some(last) = run.last() else { return };
        let mut a = self.sees(*last);
        for p in run {
            let b = self.sees(*p);
            if (a[2] > NEAR) != (b[2] > NEAR) {
                let k = (NEAR - a[2]) / (b[2] - a[2]);
                out.push(self.shown(std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k)));
            }
            if b[2] > NEAR {
                out.push(self.shown(b));
            }
            a = b;
        }
    }
}

/// What a smaller picture of the same is to one: all of it, light on it, or how much there is of a color.
#[derive(Clone, Copy, PartialEq, Eq)]
enum As {
    It,
    Light,
    Much(Rgb),
}

/// `k` 256ths of the way from one pixel to another: its four bytes two at a time.
#[inline(always)]
fn halfway(a: u32, b: u32, k: u32) -> u32 {
    const TWO: u32 = 0x00ff_00ff;
    let (l, a, b) = (256 - k, (a & TWO, (a >> 8) & TWO), (b & TWO, (b >> 8) & TWO));
    (((a.0 * l + b.0 * k) >> 8) & TWO) | ((a.1 * l + b.1 * k) & !TWO)
}

/// `soft`, a smaller picture, on `s`.
fn laid(s: &mut Stage, soft: &Stage, how: As) {
    let (w, h, mw, mh) = (s.w, s.h, soft.w, soft.h);
    if mw < 2 || mh < 2 {
        return;
    }
    let from: Vec<u32> = soft.pixels().as_chunks::<4>().0.iter().map(|p| if let As::Much(_) = how { u32::from(p[1]) * 0x0101_0101 } else { u32::from_le_bytes([p[0], p[1], p[2], if how == As::It { 255 } else { 0 }]) }).collect();
    // Where each pixel is among the smaller one's, in 256ths of one.
    let at = |i: usize, n: usize, m: usize| (((i as f32 + 0.5) * m as f32 / n as f32 - 0.5).clamp(0.0, m as f32 - 1.001) * 256.0) as usize;
    let across: Vec<(usize, u32)> = (0..w).map(|x| at(x, w, mw)).map(|u| ((u >> 8).min(mw - 2), (u & 255) as u32)).collect();
    // One of its rows, as wide as the picture; and whether there's anything on it.
    let widen = |j: usize, out: &mut [[u8; 4]]| -> bool {
        let row = &from[j.min(mh - 1) * mw..][..mw];
        if row.iter().all(|p| *p == 0) {
            out.fill([0; 4]);
            return false;
        }
        for (o, (i, k)) in out.iter_mut().zip(&across) {
            *o = halfway(row[*i], row[*i + 1], *k).to_le_bytes();
        }
        true
    };
    let (mut a, mut b) = (vec![[0u8; 4]; w], vec![[0u8; 4]; w]);
    let mut any = (widen(0, &mut a), widen(1, &mut b));
    let mut now = 0;
    // The color over and over, as long as a row: what's done to a row's done to many of its bytes at once.
    let color: Vec<u8> = if let As::Much(c) = how { [c[2], c[1], c[0], 255].repeat(w) } else { Vec::new() };
    for (y, row) in s.pixels_mut().chunks_exact_mut(w * 4).enumerate() {
        let v = at(y, h, mh);
        let (j, k) = (v >> 8, (v & 255) as u16);
        while now < j {
            now += 1;
            std::mem::swap(&mut a, &mut b);
            any = (any.1, widen(now + 1, &mut b));
        }
        if !any.0 && !any.1 && how != As::It {
            continue;
        }
        let l = 256 - k;
        let two = a.as_flattened().iter().zip(b.as_flattened()).map(|(a, b)| (u16::from(*a) * l + u16::from(*b) * k) >> 8);
        match how {
            As::It => row.iter_mut().zip(two).for_each(|(p, v)| *p = v as u8),
            As::Light => row.iter_mut().zip(two).for_each(|(p, v)| *p = p.saturating_add(v as u8)),
            As::Much(_) => row.iter_mut().zip(two).zip(&color).for_each(|((p, v), c)| *p = ((u16::from(*p) * (256 - v) + u16::from(*c) * v) >> 8) as u8),
        }
    }
}

// --- Shoes, from under them ------------------------------------------------------------------------------------------------------------------

/// A right shoe's sole, from its heel round its outer side to its toe and back: how far along, and how far out, in its own lengths. A boot
/// with a thick sole's; and a pump's.
const BOOT: [P; 24] = [(-0.50, 0.0), (-0.485, 0.07), (-0.44, 0.114), (-0.36, 0.130), (-0.24, 0.123), (-0.10, 0.121), (0.02, 0.145), (0.14, 0.183), (0.25, 0.197), (0.34, 0.180), (0.42, 0.133), (0.475, 0.07), (0.50, -0.01), (0.49, -0.08), (0.44, -0.145), (0.35, -0.183), (0.24, -0.186), (0.12, -0.157), (0.0, -0.114), (-0.12, -0.099), (-0.26, -0.110), (-0.38, -0.122), (-0.45, -0.104), (-0.488, -0.058)];
const PUMP: [P; 18] = [(-0.46, 0.0), (-0.45, 0.05), (-0.36, 0.068), (-0.20, 0.052), (0.0, 0.062), (0.14, 0.115), (0.26, 0.122), (0.38, 0.078), (0.47, 0.022), (0.50, 0.0), (0.47, -0.034), (0.38, -0.092), (0.26, -0.128), (0.14, -0.108), (0.0, -0.054), (-0.20, -0.048), (-0.36, -0.064), (-0.45, -0.046)];

/// What a sole's printed on the glass as: all of its outline, what of it touches, and what's to be seen on it.
struct Sole {
    all: Path,
    /// The same with fewer corners, for where it's soft.
    soft: Path,
    touches: Path,
    /// Where light gets by it.
    holes: Path,
    /// Its grooves and its stitches.
    marks: Vec<Path>,
    nails: Path,
    /// What it's trodden in.
    gum: Path,
}

/// Which each is.
const STAR: usize = 0;
const HEEL: usize = 1;
const TRAINER: usize = 2;
const RUBBER: usize = 3;

impl Sole {
    fn new(kind: usize) -> Sole {
        let run = round(if kind == HEEL { &PUMP } else { &BOOT }, 4);
        let (front, heel) = match kind {
            HEEL => (between(&run, -0.02, 1.0), Path::circle((-0.41, 0.0), 0.034).runs.remove(0)),
            TRAINER => (between(&run, -0.12, 1.0), between(&run, -1.0, -0.16)),
            _ => (between(&run, -0.06, 1.0), between(&run, -1.0, -0.23)),
        };
        let mut out = Sole { all: Path::of(run.clone()), soft: Path::of(if kind == HEEL { PUMP.to_vec() } else { BOOT.to_vec() }), touches: Path::of(front.clone()).and(Path::of(heel.clone())), holes: Path::default(), marks: Vec::new(), nails: Path::default(), gum: Path::default() };
        // Lines across it from one side to the other, but for its edge.
        let line = |u: f32, wide: f32, lean: f32| {
            let ((a, b), (c, d)) = (across(&run, u), across(&run, u + wide));
            vec![(u + lean, a + 0.036), (u + wide + lean, c + 0.036), (u + wide - lean, d - 0.036), (u - lean, b - 0.036)]
        };
        match kind {
            STAR => {
                out.holes = Path::star((0.21, 0.0), 0.135, 0.056, 5, 0.0);
                out.marks = stitched(&grown(&front, -0.020));
                out.marks.extend(stitched(&grown(&heel, -0.018)));
                out.marks.extend([0.005f32, 0.035, 0.380, 0.408, 0.436].map(|u| Path::of(line(u, 0.011, 0.0))));
                for i in 0..7 {
                    let a = PI * (0.5 + i as f32 / 6.0);
                    out.nails = out.nails.and(Path::sided((-0.36 + 0.085 * a.cos(), 0.062 * a.sin()), 0.009, 8, 0.0));
                }
                out.gum = Path::of(round(&[(0.045, 0.062), (0.082, 0.078), (0.110, 0.058), (0.098, 0.030), (0.120, 0.006), (0.078, 0.012), (0.056, -0.006), (0.050, 0.030)], 4));
            }
            HEEL => {
                out.marks = stitched(&grown(&front, -0.016));
                out.nails = Path::ellipse((0.20, -0.004), 0.075, 0.038);
            }
            TRAINER => {
                for (at, rings) in [((0.23, 0.0), 4), ((-0.37, 0.004), 3)] {
                    for r in 1..rings {
                        out.holes = out.holes.and(hoop(at, r as f32 * 0.036, 0.011));
                    }
                    out.holes = out.holes.and(Path::circle(at, 0.014));
                }
                out.holes.runs.extend([-0.085f32, -0.055, -0.025, 0.005, 0.035, 0.065, 0.395, 0.425].map(|u| line(u, 0.012, 0.014)));
            }
            _ => {
                for i in 0..13 {
                    // A tread for mud, and none of it's worn.
                    let u = -0.40 + i as f32 * 0.066;
                    if (-0.24..-0.05).contains(&u) {
                        continue;
                    }
                    let (a, b) = across(&run, u);
                    let (mid, tip) = ((a + b) / 2.0, 0.045);
                    out.holes.runs.push(vec![(u, a + 0.03), (u + tip, mid - 0.006), (u + tip + 0.020, mid - 0.006), (u + 0.020, a + 0.03)]);
                    out.holes.runs.push(vec![(u, b - 0.03), (u + 0.020, b - 0.03), (u + tip + 0.020, mid + 0.006), (u + tip, mid + 0.006)]);
                }
            }
        }
        out
    }
}

/// A ring round `at`, `wide` across its line, as round as it has to be close to.
fn hoop(at: P, r: f32, wide: f32) -> Path {
    let mut inside = Path::sided(at, (r - wide / 2.0).max(0.0), 40, 0.0);
    inside.runs.iter_mut().for_each(|r| r.reverse());
    Path::sided(at, r + wide / 2.0, 40, 0.0).and(inside)
}

/// A smooth line round through `points`, `each` to a piece.
fn round(points: &[P], each: usize) -> Vec<P> {
    let n = points.len();
    let mut out = Vec::with_capacity(n * each);
    for i in 0..n {
        let p = |j: usize| points[(i + n - 1 + j) % n];
        let (a, b, c, d) = (p(0), p(1), p(2), p(3));
        for e in 0..each {
            let t = e as f32 / each as f32;
            let f = |a: f32, b: f32, c: f32, d: f32| 0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * b - a - 3.0 * c + d) * t * t * t);
            out.push((f(a.0, b.0, c.0, d.0), f(a.1, b.1, c.1, d.1)));
        }
    }
    out
}

/// Whether `run` goes round the way a circle's points do (`Path::sided`).
fn winds(run: &[P]) -> bool {
    (0..run.len()).map(|i| (run[i], run[(i + 1) % run.len()])).map(|(a, b)| a.0 * b.1 - b.0 * a.1).sum::<f32>() > 0.0
}

/// `run`, every point of it `by` further out.
fn grown(run: &[P], by: f32) -> Vec<P> {
    let n = run.len();
    let by = if winds(run) { by } else { -by };
    (0..n).map(|i| {
        let (a, b) = (run[(i + n - 1) % n], run[(i + 1) % n]);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let l = dx.hypot(dy).max(1e-6);
        (run[i].0 + dy / l * by, run[i].1 - dx / l * by)
    }).collect()
}

/// What of `run` is between `lo` and `hi` along it.
fn between(run: &[P], lo: f32, hi: f32) -> Vec<P> {
    let cut = |run: &[P], at: f32, keep: f32| -> Vec<P> {
        let mut out = Vec::new();
        for i in 0..run.len() {
            let (a, b) = (run[i], run[(i + 1) % run.len()]);
            let (ia, ib) = ((a.0 - at) * keep >= 0.0, (b.0 - at) * keep >= 0.0);
            if ia {
                out.push(a);
            }
            if ia != ib {
                out.push((at, a.1 + (b.1 - a.1) * (at - a.0) / (b.0 - a.0)));
            }
        }
        out
    };
    cut(&cut(run, lo, 1.0), hi, -1.0)
}

/// How far out it goes each way, `u` along it.
fn across(run: &[P], u: f32) -> (f32, f32) {
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    for i in 0..run.len() {
        let (a, b) = (run[i], run[(i + 1) % run.len()]);
        if (a.0 - u) * (b.0 - u) <= 0.0 && a.0 != b.0 {
            let v = a.1 + (b.1 - a.1) * (u - a.0) / (b.0 - a.0);
            (lo, hi) = (lo.min(v), hi.max(v));
        }
    }
    if lo > hi { (0.0, 0.0) } else { (lo, hi) }
}

/// Stitches, all the way along `run`.
fn stitched(run: &[P]) -> Vec<Path> {
    const STITCH: f32 = 0.022;
    const EACH: f32 = 0.034;
    let mut out = Vec::new();
    let mut gone = 0.0f32;
    for i in 0..run.len() {
        let (a, b) = (run[i], run[(i + 1) % run.len()]);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let l = dx.hypot(dy);
        if l < 1e-5 {
            continue;
        }
        let n = (-dy / l * 0.0036, dx / l * 0.0036);
        let first = (gone / EACH) as i32;
        for k in first..=((gone + l) / EACH) as i32 {
            let (from, to) = ((k as f32 * EACH - gone).max(0.0), (k as f32 * EACH + STITCH - gone).min(l));
            if to > from {
                let (p, q) = ((a.0 + dx * from / l, a.1 + dy * from / l), (a.0 + dx * to / l, a.1 + dy * to / l));
                out.push(Path::of(vec![(p.0 - n.0, p.1 - n.1), (q.0 - n.0, q.1 - n.1), (q.0 + n.0, q.1 + n.1), (p.0 + n.0, p.1 + n.1)]));
            }
        }
        gone += l;
    }
    out
}

/// A shoe that's upstairs: where its middle is, which way its toe points, whether it's a left one, which kind, and how far off the glass.
#[derive(Clone, Copy, Debug)]
struct Shoe {
    at: P,
    turn: f32,
    left: bool,
    kind: usize,
    who: u32,
    lift: f32,
}

/// Somebody who's upstairs, as far as anybody down here will ever know: where, which way they face, and in what.
#[derive(Clone, Copy)]
struct Somebody {
    at: P,
    turn: f32,
    kind: usize,
    /// One foot that comes down on every beat, and one that stays; or one and then the other.
    stamps: bool,
}

const fn somebody(x: f32, z: f32, turn: f32, kind: usize) -> Somebody {
    Somebody { at: (x, z), turn, kind, stamps: false }
}

/// The same to the last figure for what's as good as the same, so that a pose is known again.
fn same(v: f32) -> f32 {
    (v * 256.0).round() / 256.0
}

/// The song, as it's felt down here.
#[derive(Clone, Copy)]
struct Beat {
    /// Which beat it is, how far into it, how long one is, and the two together. A song that's stopped has none new.
    n: u32,
    far: f32,
    long: f32,
    b: f32,
    /// How long ago a shoe came down, in seconds; the one before it; and how long since a snare.
    since: f32,
    before: f32,
    knock: f32,
    /// How hard: 0 with no beat to hear, and less when they come so fast that it'd flicker.
    hard: f32,
    /// How long ago the song stopped, if it did, and how still that's made them (1 altogether). And how slowly they're doing it up there, if
    /// there's a song and no beat to it.
    stopped: Option<f32>,
    still: f32,
    slow: f32,
}

impl Beat {
    /// How hard it's felt `away` meters from where it fell: a little later for every meter.
    fn felt(&self, away: f32) -> f32 {
        let since = self.since - away / 30.0;
        if since < 0.0 { 0.0 } else { self.hard * (-since * 7.5).exp() * (1.0 - away / 7.0).max(0.0) }
    }

    /// It as it was a moment ago, and the clock: at the last thirtieth of a second, `late` of one after everybody else's (0 to 1). What's posed
    /// by that is only built half as often as the pictures are drawn.
    fn by_halves(&self, go: &Go, late: f32) -> (Beat, f32) {
        let back = (go.clock() + late / 30.0).rem_euclid(1.0 / 30.0);
        (Beat { since: same(self.since - back), b: same(self.b - back / self.long), ..*self }, same(go.clock() - back))
    }

    /// It and the clock for somebody who's put their weight down by two thirds of the way to the next beat, and holds it there: whoever leans
    /// over you isn't dancing. What stands still needn't be built again either.
    fn settled(&self, clock: f32) -> (Beat, f32) {
        let b = self.b.floor() + smooth(span(self.b - self.b.floor(), 0.0, 0.64));
        (Beat { b: same(b), ..*self }, same(clock + (b - self.b) * self.long))
    }

    /// Whether it's one of a bar's that a hand's clapped on.
    fn back(&self) -> bool {
        !self.n.is_multiple_of(2)
    }
}

impl Somebody {
    fn shoes(&self, who: u32, beat: &Beat, out: &mut Vec<Shoe>) {
        for foot in 0..2u32 {
            let left = foot == 1;
            let u = beat.far;
            // Where it comes down on beat `n`: about where it was.
            let spot = |n: u32| -> (P, f32) {
                let c = |k: u32| chance(who * 97 + n.wrapping_mul(2) + foot, k) - 0.5;
                let (dx, dz, dt) = if self.stamps { (0.24 * c(1), 0.24 * c(2), 0.24 * c(3)) } else { (0.9 * c(1), 0.7 * c(2), 0.5 * c(3)) };
                let (sin, cos) = self.turn.sin_cos();
                let side = if left { -1.0 } else { 1.0 };
                ((self.at.0 - side * sin + dx, self.at.1 + side * cos + dz), self.turn + dt + 0.10 * side)
            };
            let between = |a: u32, b: u32, from: f32| {
                let ((a, ta), (b, tb)) = (spot(a), spot(b));
                let k = smooth(span(u, from, 0.4));
                ((lerp(a.0, b.0, k), lerp(a.1, b.1, k)), lerp(ta, tb, k))
            };
            let ((at, turn), lift) = if self.stamps && left {
                (spot(0), 0.0)
            } else if self.stamps {
                // Down on every one of them; and up again, on its way to where the next will be.
                (between(beat.n, beat.n + 1, 0.2), lifted(u, beat))
            } else if (beat.n + who) % 2 == foot {
                (spot(beat.n), hovering(u, beat))
            } else {
                (between(beat.n.wrapping_sub(1), beat.n + 1, 0.25), if u < 0.2 { 0.0 } else { lifted(u, beat) })
            };
            out.push(Shoe { at, turn, left, kind: self.kind, who, lift: lift * (1.0 - 0.75 * beat.slow) * (1.0 - beat.still) });
        }
    }
}

/// How far off the glass a foot is that's come down and goes up again: up by the beat, and all but down as the next one's due.
fn lifted(u: f32, beat: &Beat) -> f32 {
    if u < 0.2 { hovering(u, beat) } else { smooth(span(u, 0.2, 0.36)) * (1.0 - 0.93 * span(u, 0.62, 0.38).powi(2)) }
}

/// It's the kick that brings it all the way down, when that's heard.
fn hovering(u: f32, beat: &Beat) -> f32 {
    if beat.since < 0.3 * beat.long { 0.0 } else { 0.07 * (1.0 - smooth(span(u, 0.0, 0.2))) }
}

impl Shoe {
    /// Where on a plane of the place a place on its sole is.
    fn of(&self, (u, v): P) -> P {
        let (sin, cos) = self.turn.sin_cos();
        let v = if self.left { -v } else { v };
        (self.at.0 + (u * cos - v * sin) * LONG, self.at.1 + (u * sin + v * cos) * LONG)
    }
}

/// What a picture's to be of.
struct Take {
    cam: Cam,
    shoes: Vec<Shoe>,
    /// Which of them the picture's about: it's the one that light comes out from under.
    lands: usize,
    moving: Mesh,
    mice: Vec<Mouse>,
    dots: Vec<Dot>,
    /// What the lamps are near, and how many of them show in the dust, at the most.
    near: P,
    beams: usize,
    front: [f32; 3],
    /// And one that's only for who the picture's about.
    key: Option<Spot>,
    /// Where the camera was as this beat fell: somebody it's coming nearer to is built finer on one, when there's all else to look at.
    was: V3,
    /// How far the song's name has got, on the floor.
    said: Option<f32>,
    bare: f32,
}

impl Take {
    fn of(cam: Cam, night: &Night) -> Take {
        Take { cam, was: cam.basis().0, shoes: Vec::new(), lands: 0, moving: Mesh::new(), mice: Vec::new(), dots: Vec::new(), near: (0.0, 0.0), beams: 0, front: night.front, key: None, said: None, bare: 0.0 }
    }
}

// --- What's behind them ---------------------------------------------------------------------------------------------------------------------

/// A tile's color, lit and not, and how lit it is.
type Lit = (Rgb, Rgb, f32);

/// The walls: where each begins, which way it goes, and how many tiles there are along it.
const WALLS: [(V3, V3, i32); 4] = [
    ([SIDE - 1.0, 0.0, FRONT + AWAY as f32 * TILE + 1.0], [1.0, 0.0, 0.0], ACROSS),
    ([SIDE - 1.0, 0.0, FRONT - 1.0], [1.0, 0.0, 0.0], ACROSS),
    ([SIDE - 1.0, 0.0, FRONT - 1.0], [0.0, 0.0, 1.0], AWAY),
    ([SIDE + ACROSS as f32 * TILE + 1.0, 0.0, FRONT - 1.0], [0.0, 0.0, 1.0], AWAY),
];

/// A tile that's in the picture: its corner, how lit it is, how much of the dark there is between, whether it's the one that isn't there,
/// where its middle is on the picture if that's before us, how big it is there, and how far it is from one side to the other each way, as
/// it's seen from where we are.
#[derive(Clone, Copy)]
struct Pane {
    at: P,
    lit: Lit,
    fade: f32,
    hole: bool,
    middle: Option<P>,
    big: f32,
    sides: P,
}

impl Pane {
    fn new(flat: &Flat, s: &Stage, at: P, lit: Lit, fade: f32, hole: bool) -> Option<Pane> {
        let to = |x: f32, z: f32| flat.sees((at.0 + x, at.1 + z));
        let four = [to(0.0, 0.0), to(TILE, 0.0), to(TILE, TILE), to(0.0, TILE)];
        // Out of sight: behind us, or all of it off one side.
        if four.iter().all(|q| q[2] <= NEAR) {
            return None;
        }
        if four.iter().all(|q| q[2] > NEAR) {
            let all = four.map(|q| flat.shown(q));
            if all.iter().all(|p| p.0 < 0.0) || all.iter().all(|p| p.0 > s.wide()) || all.iter().all(|p| p.1 < 0.0) || all.iter().all(|p| p.1 > 480.0) {
                return None;
            }
        }
        let middle = flat.point((at.0 + TILE / 2.0, at.1 + TILE / 2.0));
        let half = |x: f32, z: f32| flat.point((at.0 + x, at.1 + z)).map(|m| m.0);
        let long = |a: Option<P>, b: Option<P>| a.zip(b).map_or(9999.0, |(a, b)| (a.0 - b.0).hypot(a.1 - b.1));
        let sides = (long(half(0.0, TILE / 2.0), half(TILE, TILE / 2.0)), long(half(TILE / 2.0, 0.0), half(TILE / 2.0, TILE)));
        Some(Pane { at, lit, fade, hole, middle: middle.map(|m| m.0), big: middle.map_or(9999.0, |m| m.1 * TILE), sides })
    }

    /// Whether a small picture will do for it: it's as smooth as it's big.
    fn smooth(&self) -> bool {
        self.sides.0.min(self.sides.1) > 40.0
    }

    /// Whether that'll do for what's cut in it too.
    fn near(&self) -> bool {
        self.sides.0.min(self.sides.1) > 230.0
    }

    /// What it's bedded in, all round it: as wide as the small picture's edges are soft, and nothing to speak of when it's near.
    fn bed(&self) -> [Path; 4] {
        let wide = |side: f32| (4.5 / side * TILE).max(0.075);
        let ((x, z), (a, b)) = (self.at, (wide(self.sides.0), wide(self.sides.1)));
        [Path::rect(x, z, a, TILE), Path::rect(x + TILE - a, z, a, TILE), Path::rect(x, z, TILE, b), Path::rect(x, z + TILE - b, TILE, b)]
    }
}

/// Shapes that don't meet, laid one by one. A fill costs by all that's between its left and its right, and there's a deal of nothing between
/// one stitch and another.
fn scattered(s: &mut Stage, all: &[Path], m: &impl ink::Place, look: Look<'static>) {
    all.iter().for_each(|p| s.fill(p, m, look));
}

/// What's cut in a tile, about its first corner: a bevel; and dimples, a row of them to a path, so that nobody slips.
fn bevel() -> (Vec<Path>, Vec<Path>) {
    let mut all = Vec::new();
    for (a, b) in [(0.07f32, 0.16f32), (0.21, 0.235)] {
        let (wide, long) = (b - a, TILE - 2.0 * a);
        all.extend([Path::rect(a, a, long, wide), Path::rect(a, TILE - b, long, wide), Path::rect(a, b, wide, long - 2.0 * wide), Path::rect(TILE - b, b, wide, long - 2.0 * wide)]);
    }
    let row = |j: i32| {
        let v = 0.46 + j as f32 * 0.26;
        Path { runs: (0..9).map(|i| 0.46 + i as f32 * 0.26).map(|u| vec![(u, v - 0.048), (u + 0.048, v), (u, v + 0.048), (u - 0.048, v)]).collect() }
    };
    (all, (0..9).map(row).collect())
}

/// Where a tile's first corner is.
fn corner(i: i32, j: i32) -> P {
    (SIDE + i as f32 * TILE, FRONT + j as f32 * TILE)
}

impl Downstairs {
    fn tile(&self, beat: &Beat, go: &Go, i: i32, j: i32) -> Lit {
        let night = self.night;
        let which = (i * 3 + j * 2 + (i * j) % 3).rem_euclid(4) as usize;
        let (c, cold) = (night.glass[which], night.cold[which]);
        // Each row down the room's a band of the song: the louder, the further it's lit from the stage's end toward us.
        let band = go.cue.bands[(i.clamp(0, ACROSS - 1) as usize * 2).min(BANDS - 1)];
        let n = (i * 31 + j + 5000) as u32;
        let on = ((AWAY - 1 - j) as f32) < band * AWAY as f32 * 0.9 && chance(n, 3 + beat.n / 2) < 0.85 || chance(n, 1000 + beat.n / 2) < 0.30 + 0.35 * go.heat;
        let fades = if beat.long < 0.34 { 0.12 } else { 0.34 };
        let k = if on { 1.0 - fades * beat.far } else { night.least + 0.12 * band };
        let calm = night.least.max(0.30) + 0.22 * (go.clock() * 0.5 + chance(n, 9) * TAU).sin();
        let k = lerp(lerp(k, calm, beat.slow), if (i + j) % 2 == 0 { 0.82 } else { 0.42 }, beat.still);
        (c, cold, k)
    }

    /// Everything that's behind whoever's in the picture: the glass with everybody on it, and from under it the floor and the walls too.
    fn painted(&self, s: &mut Stage, soft: &mut Stage, beat: &Beat, go: &Go, take: &Take) {
        let (night, cam, eye) = (self.night, &take.cam, take.cam.basis().0);
        let over = eye[1] > HIGH;
        let more = if over { 7 } else { 0 };
        let panes: Vec<Pane> = (-more..AWAY + more).flat_map(|j| (-more..ACROSS + more).map(move |i| (i, j))).filter_map(|(i, j)| {
            let at = corner(i, j);
            let off = live::length(sub([at.0 + TILE / 2.0, HIGH, at.1 + TILE / 2.0], eye));
            let fade = if over { 0.85 * smooth(span(off, 7.0, 14.0)) } else { 0.55 * smooth(span(off, 9.0, 15.0)) };
            Pane::new(&Flat::level(cam, s, HIGH), s, at, self.tile(beat, go, i, j), fade, (i, j) == HOLE && !over)
        }).collect();
        // Those that are near are as smooth as they're big, so a small picture does for them; bars hide where they meet.
        soft.ground(night.dark);
        let flat = Flat::level(cam, soft, HIGH);
        for p in panes.iter().filter(|p| p.smooth()) {
            self.pane(soft, &flat, p);
            if p.near() {
                self.cut(soft, &flat, p, &self.bevel.1);
            }
        }
        if !over {
            self.floor(soft, beat, go, take);
        }
        laid(s, soft, As::It);
        let flat = Flat::level(cam, s, HIGH);
        panes.iter().filter(|p| !p.smooth()).for_each(|p| self.pane(s, &flat, p));
        for p in panes.iter().filter(|p| p.smooth()) {
            if p.big > 110.0 {
                self.cut(s, &flat, p, &self.bevel.0);
                if p.sides.0.min(p.sides.1) > 130.0 && !p.near() {
                    self.cut(s, &flat, p, &self.bevel.1);
                }
            }
            scattered(s, &p.bed(), &flat, night.black.into());
        }
        if over {
            // From up here what they lie on's only a line between them.
            for i in -more..=ACROSS + more {
                s.fill(&Path::rect(SIDE + i as f32 * TILE - 0.05, FRONT - more as f32 * TILE, 0.10, (AWAY + 2 * more) as f32 * TILE), &flat, night.black);
            }
            for j in -more..=AWAY + more {
                s.fill(&Path::rect(SIDE - more as f32 * TILE, FRONT + j as f32 * TILE - 0.05, (ACROSS + 2 * more) as f32 * TILE, 0.10), &flat, night.black);
            }
            self.upstairs(s, soft, cam, go);
            self.somebody_down_there(s, soft, cam, beat);
            if let Some(shoe) = take.shoes.get(take.lands) && shoe.lift < 0.05 {
                self.burst(s, soft, cam, beat, shoe);
            }
        } else {
            if let (Some(k), Some(named)) = (take.said, &self.named) {
                named.shows(s, cam, k);
            } else {
                self.bricks(s, cam);
            }
            self.above(s, soft, cam, &take.shoes);
            // The light comes before the soles do: none of it gets through one.
            let landed = take.shoes.get(take.lands).filter(|shoe| shoe.lift < 0.05).map_or(0.0, |shoe| self.burst(s, soft, cam, beat, shoe));
            for (i, shoe) in take.shoes.iter().enumerate() {
                self.sole(s, &flat, shoe, if i == take.lands { landed } else { 0.0 });
            }
            if night.wet {
                self.spilt(s, &flat);
            }
            if night.mop {
                self.mop(s, &flat, beat, take.near);
            }
            self.knocks(s, &flat, beat);
        }
    }

    /// What there is over a dance floor: the dark, and lamps a long way off that nobody's got in focus.
    fn upstairs(&self, s: &mut Stage, soft: &mut Stage, cam: &Cam, go: &Go) {
        // The glass lights the air just over it.
        let c = self.night.glass[1];
        let low = live::onto(cam, soft, [0.0, HIGH, 60.0]).map_or(-1000.0, |(p, _)| p.1);
        soft.ground(Paint::Along((0.0, low - 130.0), (0.0, low + 40.0), &[(0.0, [0, 0, 0]), (0.46, lit(c, -0.86)), (0.77, lit(c, -0.62)), (0.78, [0, 0, 0]), (1.0, [0, 0, 0])]));
        let far = |x: f32, y: f32| live::onto(cam, soft, [x, HIGH + y, 40.0]);
        let mut all = Vec::new();
        for i in 0..26u32 {
            let c = |k: u32| chance(i, 60 + k);
            if let Some((p, u)) = far((c(1) - 0.5) * 76.0, 1.0 + 22.0 * c(2)) {
                all.push((p, u * (0.7 + 1.1 * c(3)), light(self.night.glass[i as usize % 4], (0.10 + 0.22 * c(4)) * (0.6 + 0.4 * (go.clock() * (0.6 + c(5)) + c(6) * TAU).sin()))));
            }
        }
        for (p, r, c) in all {
            soft.glow.fill(&Path::circle(p, r), &Map::ID, c);
            soft.glow.fill(&Path::ring(p, r * 0.94, r * 0.10, 0.0, TAU), &Map::ID, c);
        }
        soft.develop();
        laid(s, soft, As::Light);
    }

    /// Through the glass, if you look: there's somebody down there, a good many of them, and they've got tails.
    fn somebody_down_there(&self, s: &mut Stage, soft: &mut Stage, cam: &Cam, beat: &Beat) {
        let flat = Flat::level(cam, soft, HIGH);
        soft.ground([0, 0, 0]);
        for n in 0..77u32 {
            let c = |k: u32| chance(n, 220 + k);
            // Not as many as there are, and further apart, or nobody would know what they were.
            let (i, j) = ((n % 11) as f32 - 5.0, (n / 11) as f32);
            let at = (2.05 * i + (n / 11 % 2) as f32 + 0.8 * (c(4) - 0.5), FRONT + 1.6 + 1.75 * j + 0.7 * (c(5) - 0.5));
            let Some((p, near)) = flat.point(at) else { continue };
            if near < 9.0 || p.0 < -near || p.0 > soft.wide() + near || p.1 > 480.0 + near {
                continue;
            }
            let up = ((beat.b + 0.12 * c(1)).rem_euclid(1.0) * PI).sin();
            let side = ((beat.b + n as f32) * PI).cos();
            let turn = (n % 3) as f32 * 2.1 + 0.9 * c(2) + 0.30 * side;
            // All of it's wound one way, so that it's one shadow: a body that comes to a snout, two ears, and a tail that swings.
            let m = flat.with(at, turn, 1.0 + 0.16 * up, false);
            let mut mouse = Path::ellipse((-0.14, 0.0), 0.36, 0.25);
            mouse.runs.push(vec![(0.02, -0.215), (0.30, -0.135), (0.56, -0.035), (0.60, 0.0), (0.56, 0.035), (0.30, 0.135), (0.02, 0.215)]);
            for ear in [-1.0f32, 1.0] {
                mouse = mouse.and(Path::sided((0.17, 0.225 * ear), 0.135, 10, 0.0));
            }
            let tail: Vec<P> = (0..9).map(|i| { let k = i as f32 / 8.0; (-0.42 - 0.72 * k, (0.24 * side * k + 0.07) * (k * 5.0).sin()) }).collect();
            mouse.runs.extend(Path::ribbon(&tail, |k| 0.105 * (1.0 - 0.7 * k)).runs.into_iter().map(|r| if winds(&r) { r } else { r.into_iter().rev().collect() }));
            // The nearer the glass it's hopped, the blacker.
            soft.fill(&mouse, &m, [(255.0 * (0.52 + 0.24 * up)) as u8; 3]);
        }
        laid(s, soft, As::Much(lit(self.night.cold[0], -0.5)));
    }

    /// The floor, what comes through the glass onto it, the light of the song's name if it's that, and the walls there are round it all: none
    /// of it with an edge to it, so it's drawn small.
    fn floor(&self, soft: &mut Stage, beat: &Beat, go: &Go, take: &Take) {
        let (night, cam) = (self.night, &take.cam);
        let dim = if take.said.is_none() { 1.0 } else if self.night.mop { 0.10 } else { 0.25 };
        let on = Flat::level(cam, soft, 0.0);
        // They've put the lights out for the name, or in the morning nobody could read it.
        let under = if take.said.is_some() && night.mop { mix(night.floor, night.black, 0.72) } else { night.floor };
        soft.fill(&Path::rect(SIDE - 1.0, FRONT - 1.0, 29.0, 23.0), &on, under);
        if take.said.is_none() {
            self.walls(soft, cam, beat, go);
        }
        for j in 0..AWAY {
            for i in 0..ACROSS {
                let ((x, z), (c, cold, k)) = (corner(i, j), self.tile(beat, go, i, j));
                let c = if (i, j) == HOLE { light([255, 240, 208], 1.2 * dim) } else { light(mix(cold, c, k), (0.16 + 0.50 * k) * dim) };
                soft.glow.fill(&Path::rect(x + 0.2, z + 0.2, TILE - 0.4, TILE - 0.4), &on, c);
            }
        }
        for shoe in &take.shoes {
            soft.glow.block(&self.soles[shoe.kind].soft, &on.with(shoe.at, shoe.turn, LONG, shoe.left), 0.25 + 0.6 * shoe.lift.min(1.0));
        }
        if let Some(l) = take.key.filter(|l| l.way[1] < -0.9) {
            // One that's straight over somebody makes a pool round them.
            let at = (l.at[0] - l.way[0] / l.way[1] * HIGH, l.at[2] - l.way[2] / l.way[1] * HIGH);
            soft.glow.fill(&Path::circle(at, 1.15), &on, l.rgb.map(|v| v * 0.20));
        }
        soft.glow.blur(12.0);
        if let (Some(k), Some(named)) = (take.said, &self.named) {
            named.glows(soft, cam, k);
        }
        soft.develop();
    }

    /// The walls, and as much of the glass's light as gets to them.
    fn walls(&self, s: &mut Stage, cam: &Cam, beat: &Beat, go: &Go) {
        let (night, eye) = (self.night, cam.basis().0);
        for (side, (at, along, tiles)) in WALLS.into_iter().enumerate() {
            let wall = Flat::new(cam, s, at, along, [0.0, 1.0, 0.0]);
            for i in -1..=tiles {
                let (a, wide) = (if i < 0 { 0.0 } else { 1.0 + i as f32 * TILE }, if i < 0 || i == tiles { 1.0 } else { TILE });
                let k = i.clamp(0, tiles - 1);
                let (c, cold, k) = match side {
                    0 => self.tile(beat, go, k, AWAY - 1),
                    1 => self.tile(beat, go, k, 0),
                    2 => self.tile(beat, go, 0, k),
                    _ => self.tile(beat, go, ACROSS - 1, k),
                };
                let Some(((_, foot), _)) = wall.point((a + wide / 2.0, 0.0)) else { continue };
                let Some(((x, head), _)) = wall.point((a + wide / 2.0, HIGH)) else { continue };
                let fade = smooth(span(live::length(sub(wall.place((a, 1.0)), eye)), 5.0, 16.0));
                let (top, low) = (mix(night.wall, mix(cold, c, k), 0.55), mix(night.wall, night.dark, 0.45));
                s.fill(&Path::rect(a - 0.02, 0.0, wide + 0.04, HIGH + 0.05), &wall, Paint::Along((x, head), (x, foot), &[(0.0, mix(top, night.dark, 0.25 * fade)), (0.45, mix(night.wall, night.dark, 0.35 * fade)), (1.0, low)]));
            }
        }
    }

    /// What they're built of: each brick's as long as three mice.
    fn bricks(&self, s: &mut Stage, cam: &Cam) {
        if s.small() {
            return;
        }
        for (at, along, tiles) in WALLS {
            let wall = Flat::new(cam, s, at, along, [0.0, 1.0, 0.0]);
            let mut mortar = Path::default();
            let long = 2.0 + tiles as f32 * TILE;
            for row in 0..4 {
                let y = row as f32 * 1.03;
                mortar = mortar.and(Path::rect(0.0, y + 0.95, long, 0.08));
                let mut x = 0.7 + 1.55 * (row % 2) as f32;
                while x < long {
                    mortar = mortar.and(Path::rect(x, y, 0.08, 0.95));
                    x += 3.1;
                }
            }
            s.fill(&mortar, &wall, faint(lit(self.night.dark, -0.2), 0.5));
            // And a board along their foot.
            s.fill(&Path::rect(0.0, 0.0, long, 0.10), &wall, faint(lit(self.night.dark, -0.5), 0.8));
        }
    }

    /// A tile, from under it or over it: brightest in its middle, where the light is.
    fn pane(&self, s: &mut Stage, flat: &Flat, pane: &Pane) {
        let Pane { at: (x, z), lit: (c, cold, k), fade, hole, middle, big, .. } = *pane;
        let path = Path::rect(x, z, TILE, TILE);
        let dim = |c: Rgb| mix(c, self.night.dark, fade);
        let edge = dim(mix(lit(cold, -0.25), lit(c, -0.12), k));
        let mid = dim(mix(lit(cold, 0.06), lit(c, 0.62), k));
        let Some(p) = middle else {
            s.fill(&path, flat, edge);
            return;
        };
        if !pane.smooth() {
            // It's too far off for anybody to say where it's brightest.
            s.fill(&path, flat, if hole { [255, 246, 222] } else { mix(edge, mid, 0.42) });
            return;
        }
        if hole {
            s.fill(&path, flat, Paint::Round(p, big * 0.8, &[(0.0, [255, 253, 240]), (0.6, [255, 240, 208]), (1.0, [250, 214, 160])]));
            return;
        }
        s.fill(&path, flat, Paint::Round(p, big * 0.80, &[(0.0, mid), (0.30, mix(edge, mid, 0.62)), (0.62, mix(edge, dim(mix(cold, c, k)), 0.8)), (1.0, edge)]));
    }

    /// What's cut in it, a little lighter than it is.
    fn cut(&self, s: &mut Stage, flat: &Flat, pane: &Pane, what: &[Path]) {
        let (c, cold, k) = pane.lit;
        if !pane.hole {
            scattered(s, what, &flat.with(pane.at, 0.0, 1.0, false), faint(lit(mix(cold, c, 0.5 + 0.5 * k), 0.7), (0.12 + 0.22 * k) * (1.0 - pane.fade)));
        }
    }

    /// What's over the glass and not on it: a sole's thickness, a leg in the bell of its trouser, a foot on its way down. The glass is frosted,
    /// so it's the softer the further off it is.
    fn above(&self, s: &mut Stage, soft: &mut Stage, cam: &Cam, shoes: &[Shoe]) {
        let flat = Flat::level(cam, soft, HIGH);
        soft.ground([0, 0, 0]);
        for shoe in shoes {
            let m = flat.with(shoe.at, shoe.turn, LONG, shoe.left).up(shoe.lift);
            for i in 0..6 {
                let k = i as f32 / 5.0;
                let r = lerp(0.29, 0.16, k);
                soft.glow.fill(&Path::sided((-0.18, 0.0), r, 14, 0.0), &m.up(0.6 + 3.2 * k), [0.32 - 0.16 * k; 3]);
            }
        }
        soft.glow.blur(18.0);
        for shoe in shoes {
            let m = flat.with(shoe.at, shoe.turn, LONG, shoe.left).up(shoe.lift);
            let k = 1.0 - 0.35 * shoe.lift;
            for y in [0.0f32, 0.15, 0.30, 0.45] {
                if shoe.lift > 0.03 || y > 0.0 {
                    soft.glow.fill(&self.soles[shoe.kind].soft, &m.up(y), [0.42 * k; 3]);
                }
            }
        }
        soft.glow.blur(7.0);
        soft.develop();
        laid(s, soft, As::Much(self.night.black));
    }

    /// A sole that's on the glass, or all but: `landed`, how lately, with the light that's squeezed out from under it (`burst`).
    fn sole(&self, s: &mut Stage, flat: &Flat, shoe: &Shoe, landed: f32) {
        let k = 1.0 - shoe.lift / 0.25;
        if k <= 0.0 {
            return;
        }
        let (night, m) = (self.night, flat.with(shoe.at, shoe.turn, LONG, shoe.left));
        let Some((_, near)) = flat.point(shoe.at) else { return };
        let sole = &self.soles[shoe.kind];
        s.fill(&sole.all, &m, faint(night.black, (0.55 + landed).min(1.0) * k));
        if landed < 0.45 {
            s.fill(&sole.touches, &m, faint(night.black, k));
        }
        s.fill(&sole.holes, &m, faint(mix(night.leak, [255, 252, 236], 0.8 * landed), 0.92 * k));
        if near * s.k > 22.0 {
            scattered(s, &sole.marks, &m, faint(mix(night.black, night.leak, 0.50), 0.95 * k));
            s.fill(&sole.nails, &m, faint([224, 178, 120], if shoe.kind == HEEL { 0.16 } else { 1.0 } * k));
            if shoe.left {
                s.fill(&sole.gum, &m, faint([255, 122, 172], k));
                s.fill(&sole.gum, &m.with((0.018, 0.012), 0.0, 0.62, false), faint([255, 176, 206], 0.8 * k));
            }
        }
    }

    /// The shadow of whoever's up there, over everybody there is.
    fn shadowed(&mut self, s: &mut Stage, take: &Take) {
        let soft = &mut self.soft;
        soft.ground([0, 0, 0]);
        let on = Flat::level(&take.cam, soft, 0.6);
        for shoe in &take.shoes {
            soft.glow.fill(&self.soles[shoe.kind].all, &on.with(shoe.at, shoe.turn, LONG * (1.0 + 0.16 * shoe.lift), shoe.left), [0.52 - 0.34 * shoe.lift.min(1.0); 3]);
            soft.glow.fill(&self.soles[shoe.kind].holes, &on.with(shoe.at, shoe.turn, LONG * (1.0 + 0.16 * shoe.lift), shoe.left), [-0.40 * (1.0 - shoe.lift.min(1.0)); 3]);
        }
        soft.glow.blur(2.5 + 20.0 * take.shoes.first().map_or(0.0, |s| s.lift.min(1.0)));
        soft.develop();
        laid(s, soft, As::Much(self.night.shade));
    }

    /// Where the neighbor's pencil's just hit the glass.
    fn knocks(&self, s: &mut Stage, flat: &Flat, beat: &Beat) {
        let k = span(beat.knock, 0.0, 0.42);
        if k < 1.0 {
            let out = 1.0 - (1.0 - k) * (1.0 - k);
            for (r, wide, much) in [(0.12 + 1.15 * out, 0.16, 0.95), (0.05 + 0.70 * out, 0.10, 0.7)] {
                s.fill(&hoop(pencil_at(), r, wide * (1.0 - 0.7 * k)), flat, Paint::Flat([255, 252, 240]).how(How::Add).much(much * (1.0 - k)));
            }
        }
    }

    /// Ice, and the feet of the glasses it was in.
    fn spilt(&self, s: &mut Stage, flat: &Flat) {
        for i in 0..14u32 {
            let c = |k: u32| chance(i, 140 + k);
            let at = ((c(1) - 0.5) * 17.0, (c(2) - 0.5) * 15.0);
            let Some((_, near)) = flat.point(at) else { continue };
            if near < 14.0 {
                continue;
            }
            let pale = |k: f32| Paint::Flat(self.night.dust).how(How::Add).much(k);
            if i % 4 == 3 {
                s.fill(&hoop(at, 1.05, 0.09), flat, pale(0.55));
                s.fill(&hoop(at, 0.72, 0.05), flat, pale(0.35));
                s.fill(&Path::sided(at, 0.24, 20, 0.0), flat, pale(0.35));
                continue;
            }
            let m = flat.with(at, c(3) * TAU, 1.0, false);
            let half = 0.42 + 0.16 * c(4);
            let square = |r: f32| Path::round(-r, -r, 2.0 * r, 2.0 * r, 0.3 * r);
            let mut hole = square(half * 0.80);
            hole.runs.iter_mut().for_each(|r| r.reverse());
            s.fill(&square(half * 1.25), &m, faint(lit(self.night.cold[0], -0.3), 0.30));
            s.fill(&square(half), &m, pale(0.22));
            s.fill(&square(half).and(hole), &m, pale(0.45));
        }
    }

    /// A mop, from under it: over and back with the beat, and it's cleaner where it's been.
    fn mop(&self, s: &mut Stage, flat: &Flat, beat: &Beat, near: P) {
        let b = beat.b * PI / 2.0;
        let (at, way) = ((near.0 - 0.6 + 2.6 * b.sin(), near.1 + 2.4), b.cos());
        s.fill(&Path::round(near.0 - 4.0, near.1 + 1.3, 6.8, 2.2, 1.0), flat, Paint::Flat([255, 252, 236]).how(How::Add).much(0.20));
        s.fill(&Path::sided(at, 0.80, 18, 0.0), flat, faint(self.night.black, 0.7));
        for i in 0..26u32 {
            let c = |k: u32| chance(i, 160 + k);
            let a = i as f32 / 26.0 * TAU + 0.2 * c(1);
            let long = 1.05 + 0.75 * c(2);
            // They trail behind it.
            let bend = -1.1 * way * (0.6 + 0.4 * c(3));
            let line: Vec<P> = (0..7).map(|k| {
                let u = k as f32 / 6.0;
                let r = long * u;
                (at.0 + r * a.cos() + bend * u * u, at.1 + 0.75 * r * a.sin() + 0.10 * (u * 9.0 + c(4) * TAU + b).sin())
            }).collect();
            s.fill(&Path::ribbon(&line, |u| 0.17 * (1.0 - 0.45 * u)), flat, faint(self.night.black, 0.62));
        }
    }

    /// The light that's squeezed out from under a shoe as it lands; and how much there is.
    fn burst(&self, s: &mut Stage, soft: &mut Stage, cam: &Cam, beat: &Beat, shoe: &Shoe) -> f32 {
        let over = cam.basis().0[1] > HIGH;
        let k = beat.felt(0.0) * if over { 0.6 } else { 1.0 };
        if k < 0.02 {
            return 0.0;
        }
        let m = Flat::level(cam, soft, HIGH).with(shoe.at, shoe.turn, LONG, shoe.left);
        let Some((p, _)) = m.point((0.0, 0.0)) else { return 0.0 };
        soft.ground([0, 0, 0]);
        let (sole, light) = (&self.soles[shoe.kind].all, self.night.burst);
        soft.glow.fill(&Path { runs: sole.runs.iter().map(|r| grown(r, 0.05)).collect() }, &m, light.map(|v| v * k));
        let mut all = Path::default();
        for i in 0..34u32 {
            let c = |w: u32| chance(i + self.kicks % 512 * 40, w);
            let a = (i as f32 + c(1)) / 34.0 * TAU;
            let (wide, far) = (0.02 + 0.05 * c(2), 0.45 + 0.75 * c(3) * c(3));
            all.runs.push(vec![(0.1 * a.cos(), 0.1 * a.sin()), (far * (a - wide).cos(), far * 0.8 * (a - wide).sin()), (far * (a + wide).cos(), far * 0.8 * (a + wide).sin())]);
        }
        soft.glow.fill(&all, &m, light.map(|v| v * 0.38 * k));
        soft.glow.blur(if over { 12.0 } else { 5.0 });
        soft.glow.rays(p, 0.30, 0.10, 0.9);
        soft.develop();
        laid(s, soft, As::Light);
        k.min(1.0)
    }
}

// --- What's built ---------------------------------------------------------------------------------------------------------------------------

const STEEL: Rgb = [120, 104, 116];
const GOLD: Rgb = [232, 184, 74];

/// What stays where it is: the bars the glass lies on, their legs, the neighbor's pile, the decks, the flyer, and a ruler to say how high it is.
fn room() -> Mesh {
    let mut out = Mesh::new();
    let steel = color(STEEL);
    let (wide, deep) = (ACROSS as f32 * TILE, AWAY as f32 * TILE);
    for i in 0..=ACROSS {
        let x = SIDE + i as f32 * TILE;
        out.extend(slab([x - 0.055, HIGH - 0.16, FRONT], [x + 0.055, HIGH - 0.005, FRONT + deep], steel));
    }
    for j in 0..=AWAY {
        let z = FRONT + j as f32 * TILE;
        out.extend(slab([SIDE, HIGH - 0.15, z - 0.055], [SIDE + wide, HIGH - 0.005, z + 0.055], steel));
        for i in 0..=ACROSS {
            let x = SIDE + i as f32 * TILE;
            out.extend(slab([x - 0.17, HIGH - 0.21, z - 0.17], [x + 0.17, HIGH - 0.155, z + 0.17], steel));
            // Its legs, but none where anybody dances.
            if x.abs() > 9.0 || z > 9.0 {
                out.extend(slab([x - 0.34, 0.0, z - 0.34], [x + 0.34, 0.06, z + 0.34], steel));
                out.extend(drum([x, 0.06, z], 0.085, HIGH - 0.27, 8, steel, steel));
                out.extend(drum([x, HIGH - 0.62, z], 0.16, 0.12, 6, steel, steel));
            }
        }
    }
    let caps = [[222, 30, 44], [246, 238, 218], [26, 92, 178], [252, 188, 32], [120, 180, 54]];
    for i in 0..11 {
        // A pile that somebody's made in a temper.
        let c = |k: u32| (chance(i, k) - 0.5) * 0.10;
        out.extend(cap([NEIGHBOR[0] + c(1), i as f32 * 0.0836, NEIGHBOR[2] + c(2)], caps[(i as usize * 3 + 2) % 5], 16));
    }
    for (side, x) in [(0, -0.30f32), (1, 0.30)] {
        for i in 0..8 {
            let c = |k: u32| (chance(i + side * 8, 5 + k) - 0.5) * 0.05;
            out.extend(cap([DECKS[0] + x + c(1), i as f32 * 0.0836, DECKS[2] + c(2)], if (i + side) % 2 == 0 { caps[0] } else { caps[1] }, 16));
        }
    }
    // The decks: somebody's powder compact, open.
    let gold = color(GOLD);
    let base = [DECKS[0], 0.67, DECKS[2]];
    out.extend(drum(base, 0.60, 0.10, 32, gold, color([236, 196, 168])));
    out.extend(drum(add(base, [0.0, 0.10, 0.0]), 0.545, 0.012, 32, color([250, 224, 150]), color([222, 160, 132])));
    for side in [-1.0f32, 1.0] {
        // A pin for each coin.
        let foot = [DECKS[0] + 0.47 * side, DECKS[1] + 0.10, DECKS[2] + 0.20];
        out.extend(rod([foot[0], DECKS[1] - 0.02, foot[2]], foot, 0.014, color([196, 200, 210])));
        out.extend(rod(foot, [DECKS[0] + 0.30 * side, DECKS[1] + 0.055, DECKS[2] - 0.03], 0.010, color([214, 218, 228])));
        out.extend(live::blob(foot, [0.042; 3], 8, if side < 0.0 { [222, 30, 44] } else { [26, 92, 178] }));
    }
    // The flyer that's fallen through, propped up behind.
    let (x0, x1, y1, z) = (-1.05f32, 3.05, 2.9, 8.8);
    out.push(quad([[x0, 0.0, z - 0.25], [x1, 0.0, z - 0.25], [x1, y1, z], [x0, y1, z]], [0.0, 0.0, -1.0], color([255, 255, 255]).shows(0, [0, 0, SHEET.0 as u16, SHEET.1 as u16], false)));
    // Thirty centimeters, floor to glass.
    let (x, z) = (6.4f32, 3.4f32);
    out.extend(slab([x - 0.22, 0.0, z - 0.02], [x + 0.22, HIGH - 0.16, z + 0.02], color([228, 180, 96])));
    for i in 1..30 {
        let (y, long) = (i as f32 * 0.1375 * 0.955, if i % 10 == 0 { 0.30 } else if i % 5 == 0 { 0.22 } else { 0.13 });
        out.push(quad([[x - 0.21, y - 0.012, z - 0.022], [x - 0.21 + long, y - 0.012, z - 0.022], [x - 0.21 + long, y + 0.012, z - 0.022], [x - 0.21, y + 0.012, z - 0.022]], [0.0, 0.0, -1.0], color(INK)));
    }
    out
}

/// A bottle's cap, crimped all round.
fn cap(at: V3, c: Rgb, n: usize) -> Mesh {
    let mut out = Mesh::with_capacity(n * 3);
    let ring = |r: f32, y: f32, wavy: f32| (0..n).map(|i| {
        let (s, c) = (i as f32 / n as f32 * TAU).sin_cos();
        let r = r + if i % 2 == 0 { wavy } else { -wavy };
        add(at, [r * s, y, r * c])
    }).collect::<Vec<V3>>();
    let (low, high) = (ring(0.222, 0.0, 0.014), ring(0.196, 0.082, 0.0));
    for i in 0..n {
        let j = (i + 1) % n;
        out.push(quad([low[i], low[j], high[j], high[i]], sub(add(low[i], low[j]), add(at, at)), color(if i % 2 == 0 { c } else { mix(c, [0, 0, 0], 0.22) })));
        out.push(quad([high[i], high[j], add(at, [0.0, 0.084, 0.0]), add(at, [0.0, 0.084, 0.0])], [0.0, 1.0, 0.0], color(c)));
    }
    out
}

/// A coin at `at`, turned so far: a mill round its edge, a rim, and a one.
fn coin(at: V3, turn: f32, fine: bool) -> Mesh {
    const R: f32 = 0.245;
    let n = if fine { 36 } else { 16 };
    let (pale, deep) = ([240, 212, 150], [186, 146, 78]);
    let mut out = drum(at, R, 0.026, n, color(deep), color(deep));
    let p = |r: f32, a: f32, y: f32| add(at, [r * (a + turn).sin(), y, r * (a + turn).cos()]);
    for i in 0..n {
        let (a, b) = (i as f32 / n as f32 * TAU, (i + 1) as f32 / n as f32 * TAU);
        out.push(quad([p(R, a, 0.030), p(R, b, 0.030), p(R * 0.86, b, 0.030), p(R * 0.86, a, 0.030)], [0.0, 1.0, 0.0], color(if i % 2 == 0 { pale } else { mix(pale, deep, 0.4) })));
    }
    let mut mark = |pts: [(f32, f32); 4]| {
        let (s, c) = turn.sin_cos();
        let f = pts.map(|(x, y)| add(at, [(x * c + y * s) * R, 0.032, (y * c - x * s) * R]));
        out.push(quad(f, [0.0, 1.0, 0.0], color(pale)));
    };
    mark([(-0.09, -0.46), (0.09, -0.46), (0.09, 0.50), (-0.09, 0.50)]);
    mark([(-0.26, -0.56), (0.26, -0.56), (0.26, -0.42), (-0.26, -0.42)]);
    mark([(-0.09, 0.50), (-0.26, 0.30), (-0.20, 0.20), (-0.09, 0.30)]);
    if fine {
        for i in 0..5 {
            for side in [-1.0f32, 1.0] {
                let (s, c) = (side * (0.55 + i as f32 * 0.42)).sin_cos();
                let (x, y) = (0.62 * s, 0.62 * c);
                mark([(x - 0.05, y), (x, y - 0.05), (x + 0.05, y), (x, y + 0.05)]);
            }
        }
    }
    out
}

/// A cocktail's umbrella over somebody: where its tip is, how far it's turned, and its color.
fn umbrella(at: V3, turn: f32, c: Rgb) -> Mesh {
    let mut out = Mesh::with_capacity(24);
    let p = |i: usize| {
        let (s, k) = (turn + i as f32 / 8.0 * TAU).sin_cos();
        add(at, [0.62 * s, -0.30, 0.62 * k])
    };
    for i in 0..8 {
        let (a, b) = (p(i), p(i + 1));
        let c = color(if i % 2 == 0 { c } else { mix(c, [255, 255, 255], 0.6) });
        let mid = sub(add(a, b), add(at, at));
        out.push(quad([a, b, at, at], [mid[0], 0.6, mid[2]], c));
        out.push(quad([a, b, at, at], [-mid[0], -0.6, -mid[2]], c));
    }
    out.extend(rod(sub(at, [0.0, 0.9, 0.0]), at, 0.014, color([226, 190, 130])));
    out
}

/// A boot with a platform under it and a flare over it, as long as 1: its faces, and whether each is the sole's, the boot's or the trouser's.
fn boot() -> Vec<(Face, usize)> {
    let sole = round(&BOOT, 1);
    let n = sole.len();
    let mut out = Vec::new();
    let mut skirt = |low: &[V3], high: &[V3], part: usize| {
        let mid = low.iter().fold([0.0; 3], |a, p| add(a, mul(*p, 1.0 / n as f32)));
        for i in 0..n {
            let j = (i + 1) % n;
            out.push((quad([low[i], low[j], high[j], high[i]], sub(mul(add(low[i], low[j]), 0.5), mid), color(INK)), part));
        }
    };
    let ring = |grow: f32, y: f32| grown(&sole, grow).iter().map(|p| [p.0, y, p.1]).collect::<Vec<V3>>();
    for i in 0..4 {
        let (a, b) = (i as f32 * 0.034, (i + 1) as f32 * 0.034);
        skirt(&ring(if i % 2 == 0 { 0.004 } else { -0.004 }, a), &ring(if i % 2 == 0 { 0.004 } else { -0.004 }, b), i % 2);
    }
    // Up from there it draws in to an ankle, and the toe stays down.
    let up = |h: f32| -> Vec<V3> {
        sole.iter().map(|p| {
            let (dx, dy) = (p.0 + 0.24, p.1);
            let l = dx.hypot(dy).max(1e-4);
            let k = if dx < 0.0 { h.sqrt() } else { h * h };
            [lerp(p.0, -0.24 + dx / l * 0.14, k), 0.136 + 0.25 * h, lerp(p.1, dy / l * 0.12, k)]
        }).collect()
    };
    for i in 0..5 {
        skirt(&up(i as f32 / 5.0), &up((i + 1) as f32 / 5.0), 1);
    }
    let bell = |h: f32| -> Vec<V3> {
        (0..n).map(|i| {
            let (s, c) = (i as f32 / n as f32 * TAU).sin_cos();
            let r = lerp(0.300, 0.150, 1.0 - (1.0 - h).powi(3)) + 0.012 * (i as f32 * PI * 0.5).sin() * (1.0 - h);
            [-0.215 + r * c, 0.115 + 1.5 * h, r * 0.86 * s]
        }).collect()
    };
    for (i, w) in [0.0f32, 0.035, 0.08, 0.20, 0.45, 1.0].windows(2).enumerate() {
        skirt(&bell(w[0]), &bell(w[1]), if i == 0 { 1 } else { 2 });
    }
    out
}

/// Everybody who's come.
fn crowd(small: bool) -> Vec<Dancer> {
    let mut out = Vec::new();
    for n in 0..150u32 {
        let (i, j) = (n % 15, n / 15);
        let c = |k: u32| chance(n, k);
        let (x, z) = ((i as f32 - 7.0) * 1.12 + (c(1) - 0.5) * 0.5 + if j % 2 == 1 { 0.5 } else { 0.0 }, -5.8 + j as f32 * 1.12 + (c(2) - 0.5) * 0.5);
        // Room for the one in the middle, for the neighbor, and at the decks.
        if x.hypot(z - 0.6) < 1.9 || (x - NEIGHBOR[0]).hypot(z - NEIGHBOR[2]) < 1.1 || (x.abs() < 2.0 && z > 4.2) {
            continue;
        }
        let mut d = Dancer::new(n + 5000, [x, 0.0, z], PI);
        match (c(20) * 14.0) as u32 {
            0 => d.props.push(Prop::Glasses),
            1 => d.props.push(Prop::BowTie),
            2 => d.props.push(Prop::Fan),
            _ => {}
        }
        out.push(d);
    }
    if small {
        out.truncate(6);
    }
    out
}

// --- Who's there ----------------------------------------------------------------------------------------------------------------------------

/// Which part of a mouse it is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    Head,
    Body,
}

/// Where a place on a mouse at rest is on one that stands as `q` does.
fn on(q: &Squeak, part: Part, p: V3) -> V3 {
    let about = |p: V3, pivot: V3, rot: V3| add(pivot, turn(sub(p, pivot), rot));
    let p = if part == Part::Head { about(p, [0.0, 0.64, 0.0], [-q.nod, q.yaw, q.tilt]) } else { p };
    let p = about(p, [0.0, 0.30, 0.0], [-q.bend, q.twist, q.sway]);
    let (tall, wide) = (q.squash.max(0.3), 1.0 / q.squash.max(0.3).sqrt());
    let p = [p[0] * wide * q.scale, (p[1] + q.hop + 0.015) * tall * q.scale, p[2] * wide * q.scale];
    add(q.at, turn(turn(p, [q.tip, 0.0, q.list]), [0.0, q.facing, 0.0]))
}

/// The way to face at `from`, to face `to`.
fn facing(from: V3, to: V3) -> f32 {
    (to[0] - from[0]).atan2(to[2] - from[2]) + PI
}

/// Both hands over its head.
const COVER: Paw = paw([0.13, 0.98, -0.02], [1.0, 0.3, 0.0], OPEN);

/// Its arms, `k` of the way to where `to` has them.
fn reach(q: &mut Squeak, to: [Paw; 2], k: f32) {
    let was = q.arms;
    let mut there = *q;
    paws::arms_of(&mut there, to);
    if k > 0.5 {
        q.grips = there.grips;
    }
    for i in 0..2 {
        q.arms[i] = (pms_draw::solid::lerp(was[i].0, there.arms[i].0, k), pms_draw::solid::lerp(was[i].1, there.arms[i].1, k));
    }
}

/// Somebody who's just had a shoe come down over them: `k` of the way to the floor, ears flat and hands on its head.
fn flinch(q: &mut Squeak, k: f32) {
    let k = k.clamp(0.0, 1.0);
    if k < 0.02 {
        return;
    }
    q.squash *= 1.0 - 0.24 * k;
    q.hop *= 1.0 - k;
    q.ears = lerp(q.ears, -1.0, k);
    q.nod = lerp(q.nod, 0.25, k);
    reach(q, paws::both(COVER), smooth(k * 1.6));
}

/// Where the neighbor's pencil meets the glass.
fn pencil_at() -> P {
    (NEIGHBOR[0] + 0.36, NEIGHBOR[2] - 0.10)
}

/// How far his pencil is from the glass: up on two and four, and it's his arm that gets it there.
fn pencil(beat: &Beat) -> f32 {
    let u = beat.far;
    let hits = if beat.knock < 0.10 { 0.0 } else { 0.05 };
    let gap = if beat.back() { if u < 0.16 { hits } else { 0.05 + 0.40 * smooth(span(u, 0.16, 0.4)) } } else { 0.45 - 0.40 * smooth(span(u, 0.80, 0.20)) };
    lerp(gap, 0.75, beat.still)
}

impl Downstairs {
    /// Everybody within `far` of `near`, but nobody nearer the camera than `clear`, dancing; whoever's under a shoe that's landed knows it.
    fn dancers(&self, take: &mut Take, beat: &Beat, go: &Go, (near, far, clear): (P, f32, f32), look: impl Fn(&Dancer, usize) -> f32) {
        let eye = take.cam.basis().0;
        let feet: Vec<P> = take.shoes.iter().enumerate().filter(|(i, s)| *i == take.lands || s.lift < 0.02).map(|(_, s)| s.at).collect();
        let main = take.shoes.get(take.lands).map_or(near, |s| s.at);
        for (n, d) in self.crowd.iter().enumerate() {
            let away = (d.at[0] - eye[0]).hypot(d.at[2] - eye[2]);
            let seen = take.cam.to([d.at[0], 0.7, d.at[2]]);
            let side = 0.5 * take.cam.size().0.hypot(take.cam.size().1) / take.cam.big_f;
            if away < clear || (away > 9.5 && n.is_multiple_of(3)) || (d.at[0] - near.0).hypot(d.at[2] - near.1) > far || seen[2] < 0.1 || seen[0].abs() > side * seen[2] + 0.6 {
                continue;
            }
            let c = |k: u32| chance(n as u32, k);
            let mut d = d.clone();
            d.facing = look(&d, n) + (c(8) - 0.5) * 0.9;
            // Two dances, and they change every sixteen; some do the other one.
            let which = (beat.n / 16 + u32::from(c(9) > 0.72)) as usize % 2;
            let step = if beat.stopped.is_some_and(|s| s > 0.12 + 0.35 * c(10)) { Move::Stand } else { self.moves[which] };
            d.heart *= lerp(1.0, 0.35, beat.slow);
            if self.night.mop && c(32) < 0.4 {
                // It's six in the morning, and that's daylight.
                d.props = vec![Prop::Glasses];
            }
            let off = (d.at[0] - take.was[0]).hypot(d.at[2] - take.was[2]);
            let detail = if off < 1.6 { Detail::Face } else if off < 2.5 { Detail::Hero } else if off < 4.6 { Detail::Chorus } else if off < 9.5 { Detail::Front } else { Detail::Crowd };
            // Those further off, and the few who are dear to build, move thirty times a second.
            let (beat, clock) = &if (1.6..3.0).contains(&off) { (*beat, go.clock()) } else { beat.by_halves(go, c(12)) };
            let mut m = d.moved(step, beat.b, *clock, detail);
            let hears = |p: &P| (d.at[0] - p.0).hypot(d.at[2] - p.1);
            let felt = beat.felt(hears(&main)).max(0.6 * feet.iter().map(hears).map(|a| beat.felt(a)).fold(0.0, f32::max));
            flinch(&mut m.pose, felt);
            listens(&mut m.pose, beat, c(11));
            if self.night.wet && c(30) < 0.45 && away > 2.4 {
                let q = &mut m.pose;
                reach(q, [paw([0.20, 0.72, -0.20], DOWNISH, FIST), paws::REST], 1.0);
                let at = on(q, Part::Body, [0.16, 1.62, -0.10]);
                let c = [[252, 188, 32], [222, 30, 44], [246, 238, 218], [120, 180, 54]][(c(31) * 4.0) as usize % 4];
                take.moving.extend(umbrella(at, (beat.n as f32 + smooth(beat.far * 3.0)) * TAU / 8.0 * 0.5, c));
            }
            take.mice.push(m);
        }
    }

    /// The one with the sweatband: a beat behind everybody, as ever.
    fn dennis(&self, at: V3, facing: f32, beat: &Beat, clock: f32, detail: Detail) -> Mouse {
        let mut d = self.dennis.clone();
        (d.at, d.facing) = (at, facing);
        // He hasn't heard that it's stopped.
        d.moved(if beat.slow > 0.5 { Move::Bob } else { self.moves[0] }, beat.b, clock, detail)
    }

    /// The neighbor, up on his bottle caps. He faces `way`; `glares` is how much of him is for us.
    fn neighbor(&self, take: &mut Take, beat: &Beat, way: f32, glares: f32, detail: Detail) {
        let mut q = rest(NEIGHBOR, way);
        let gap = pencil(beat);
        let hit = (1.0 - gap / 0.45).clamp(0.0, 1.0);
        q.squash = 1.0 + 0.05 * hit;
        q.hop = 0.05 * hit;
        q.ears = -0.55;
        q.nod = lerp(-0.26, 0.02, glares) - 0.08 * hit;
        // He shouts it as he knocks, and mutters in between.
        q.jaw = (0.16 + 0.10 * (beat.b * TAU * 2.0).sin() + 0.75 * hit) * (1.0 - 0.8 * beat.slow) * (1.0 - beat.still);
        q.yaw = 0.0;
        q.tilt = 0.10 * glares;
        q.bend = 0.05;
        paws::arms_of(&mut q, [paw([0.30, 0.90 - 0.45 * gap, -0.06], [1.0, 0.0, 0.0], FIST), paws::HIPS]);
        // It's all of him that's furious but the one part.
        let swing = (beat.b * PI).cos();
        q.tail = 1.5 * swing.abs().powf(0.6) * swing.signum() * (1.0 - 0.6 * beat.slow);
        if beat.stopped.is_some() {
            q.ears = lerp(-0.55, 0.5, beat.still);
            q.nod = lerp(q.nod, 0.1, beat.still);
        }
        let props = if detail == Detail::Face { vec![Prop::Lids(34)] } else { Vec::new() };
        // His nightcap.
        let bend = [([0.0, 0.915, 0.015], 0.178f32), ([0.015, 1.03, 0.03], 0.135), ([0.075, 1.12, 0.04], 0.095), ([0.17, 1.135, 0.05], 0.060), ([0.25, 1.07, 0.05], 0.034), ([0.285, 0.975, 0.045], 0.020)].map(|(p, r)| (on(&q, Part::Head, p), r));
        let sides = if detail <= Detail::Hero { 18 } else { 7 };
        for (i, w) in bend.windows(2).enumerate() {
            take.moving.extend(tube(w[0].0, w[1].0, (w[0].1, w[1].1), sides, if i % 2 == 0 { [236, 230, 222] } else { [96, 136, 214] }));
        }
        // Its brim's turned up, and in again at the top.
        let brim = [([0.0, 0.872, 0.008], 0.186f32), ([0.0, 0.888, 0.010], 0.198), ([0.0, 0.922, 0.016], 0.198), ([0.0, 0.936, 0.018], 0.166)].map(|(p, r)| (on(&q, Part::Head, p), r));
        brim.windows(2).for_each(|w| take.moving.extend(tube(w[0].0, w[1].0, (w[0].1, w[1].1), sides, [250, 248, 240])));
        take.moving.extend(live::blob(bend[5].0, [0.048; 3], 8, [250, 248, 240]));
        if detail <= Detail::Hero {
            // His brows.
            for side in [-1.0f32, 1.0] {
                let (low, high) = (on(&q, Part::Head, [0.030 * side, 0.893 - 0.006 * hit, -0.190]), on(&q, Part::Head, [0.142 * side, 0.946, -0.150]));
                take.moving.extend(rod(low, high, 0.0135, color([46, 38, 40])));
            }
        }
        let hand = on(&q, Part::Body, [0.34, 0.95 - 0.45 * gap, -0.10]);
        let top = [pencil_at().0, HIGH - gap - 0.01, pencil_at().1];
        let along = live::unit(sub(top, hand));
        let back = |by: f32| sub(top, mul(along, by));
        let round = if self.small { 4 } else { 6 };
        let mut stick = |from: f32, to: f32, r: (f32, f32), c: Rgb| take.moving.extend(tube(back(from), back(to), r, round, c));
        stick(0.0, 0.12, (0.046, 0.050), [244, 132, 150]);
        stick(0.12, 0.24, (0.054, 0.054), [196, 198, 208]);
        stick(0.24, 2.62, (0.050, 0.050), [252, 190, 34]);
        stick(2.62, 2.78, (0.050, 0.016), [236, 200, 150]);
        stick(2.78, 2.84, (0.016, 0.0), INK);
        take.mice.push(Mouse { pose: q, fur: [116, 118, 130], detail, props });
    }

    /// The one at the decks, which aren't connected to anything.
    fn plays(&self, take: &mut Take, beat: &Beat, go: &Go, detail: Detail) {
        let mut d = Dancer::new(77, DJ, 0.0);
        (d.fur, d.late, d.heart, d.scale, d.facing) = ([58, 52, 58], 0.0, 0.8, 1.08, 0.0);
        d.props = vec![Prop::Headphones, Prop::Glasses];
        let mut m = d.moved(if beat.stopped.is_some() { Move::Stand } else { Move::Bob }, beat.b, go.clock(), detail);
        // One paw keeps a coin going, and now and then it goes back.
        let spin = go.clock() * 1.9 * (1.0 - beat.still);
        let scratch = if beat.n % 4 == 3 { (beat.far * TAU * 2.0).sin() * 0.55 } else { 0.0 };
        let q = &mut m.pose;
        reach(q, [paws::HEADPHONE, paw([-0.02 - 0.12 * scratch, 0.52, -0.40], DOWNISH, OPEN)], 1.0);
        q.bend = 0.30;
        q.nod = 0.10 + 0.16 * (1.0 - beat.far) * beat.hard;
        q.tilt = 0.12;
        if beat.stopped.is_some() {
            // When the music stops, both paws go up, open.
            reach(q, paws::both(paw([0.42, 0.72, -0.14], [0.6, -1.0, 0.2], OPEN)), beat.still);
            (q.nod, q.tilt) = (-0.25 * beat.still, 0.0);
        }
        // A sequin, on a chain.
        let chest = on(q, Part::Body, [0.0, 0.47, -0.255]);
        take.moving.extend(disc(chest, [0.0, 0.15, -1.0], 0.085, 12, GOLD));
        take.moving.extend(disc(add(chest, [0.0, 0.003, -0.012]), [0.0, 0.15, -1.0], 0.030, 8, mix(GOLD, [255, 255, 255], 0.6)));
        for side in [-1.0f32, 1.0] {
            take.moving.extend(rod(add(chest, [0.02 * side, 0.08, 0.0]), on(q, Part::Body, [0.13 * side, 0.63, -0.13]), 0.008, color(GOLD)));
        }
        take.mice.push(m);
        let fine = detail <= Detail::Hero;
        take.moving.extend(coin(add(DECKS, [-0.265, 0.0, -0.06]), -spin - scratch, fine));
        take.moving.extend(coin(add(DECKS, [0.265, 0.0, -0.06]), -spin * 0.93, fine));
    }

    /// Whoever's in the middle of the circle: somebody new every eight beats.
    fn soloist(&self, take: &mut Take, beat: &Beat, go: &Go, detail: Detail) {
        let n = beat.n / 8;
        let mut d = Dancer::new(n * 7 + 900, [0.0, 0.0, 0.6], 0.3 * (n as f32 * 1.7).sin());
        (d.late, d.heart) = (0.0, 1.1);
        let step = [Move::Spin, Move::Robot, Move::Twist, Move::Kick][n as usize % 4];
        let mut m = d.moved(if beat.stopped.is_some() { Move::Stand } else { step }, beat.b, go.clock(), detail);
        flinch(&mut m.pose, take.shoes.get(take.lands).map_or(0.0, |s| 0.7 * beat.felt(s.at.0.hypot(s.at.1 - 0.6))));
        listens(&mut m.pose, beat, 0.1);
        take.mice.push(m);
    }

    /// What a shoe shakes out of the joints as it lands, and what's in the air anyway.
    fn dust(&self, take: &mut Take, beat: &Beat, go: &Go) {
        let (night, t) = (self.night, go.clock());
        if let Some(shoe) = take.shoes.get(take.lands).copied() && beat.hard > 0.1 {
            for (since, which) in [(beat.since, self.kicks % 512), (beat.before, (self.kicks + 511) % 512)] {
                for i in 0..46u32 {
                    let c = |k: u32| chance(which * 50 + i, 40 + k);
                    let gone = since - 0.10 * c(1);
                    if !(0.0..1.5).contains(&gone) {
                        continue;
                    }
                    let p = BOOT[(c(2) * BOOT.len() as f32) as usize % BOOT.len()];
                    let out = 1.02 + 0.25 * c(3);
                    let (x, z) = shoe.of((p.0 * out, p.1 * out));
                    let y = HIGH - 0.17 - (0.5 + 0.5 * c(4)) * gone - 1.3 * gone * gone;
                    // It's smaller as it goes, never darker: it's seen against the glass, and dark it'd be dirt on that.
                    if y > 0.0 {
                        take.dots.push(Dot { at: [x + 0.12 * (gone * 3.0 + c(5) * TAU).sin(), y, z], r: (0.005 + 0.011 * c(6) * c(6)) * (1.0 - 0.6 * gone / 1.5), c: night.dust });
                    }
                }
            }
        }
        let eye = take.cam.basis().0;
        for i in 0..if night.wet { 70u32 } else { 0 } {
            // It's still coming through.
            let c = |k: u32| chance(i, 180 + k);
            let u = (t * (0.45 + 0.3 * c(1)) + c(2)).fract();
            let (x, z) = corner((c(3) * ACROSS as f32) as i32, (c(4) * AWAY as f32) as i32);
            let at = if i % 2 == 0 { (x, z + TILE * c(5)) } else { (x + TILE * c(5), z) };
            // It hangs there a while first.
            let y = HIGH - 0.17 - 4.9 * span(u, 0.42, 0.40).powi(2) * 0.82;
            for tail in 0..if u > 0.42 && u < 0.80 { 4 } else { 1 } {
                take.dots.push(Dot { at: [at.0, y + 0.05 * tail as f32, at.1], r: 0.022 - 0.004 * tail as f32, c: mix(night.dark, night.dust, 0.9 - 0.18 * tail as f32) });
            }
        }
        for i in 0..90u32 {
            let c = |k: u32| chance(i, 80 + k);
            let drift = |k: u32, by: f32| ((c(k) + t * by * (0.4 + c(k + 9))).fract() - 0.5) * 8.0;
            let at = [eye[0] + drift(0, 0.012), 0.3 + 3.5 * (c(3) - t * 0.010 * (0.5 + c(4))).rem_euclid(1.0), eye[2] + 3.4 + drift(5, 0.009)];
            // Each catches the light now and then.
            let lit = (t * (0.5 + c(6)) + c(7) * TAU).sin();
            if lit > 0.35 && live::length(sub(at, eye)) > 0.7 {
                take.dots.push(Dot { at, r: 0.007 * lit, c: mix(night.glass[2], night.dust, lit) });
            }
        }
    }

    /// Who's upstairs, besides the one the picture's about: more of them the louder it is.
    fn folk(&self, take: &mut Take, beat: &Beat, go: &Go, first: Somebody) {
        const THEM: [(f32, f32, f32); 8] = [(-5.4, -2.6, 0.7), (5.6, 3.4, 2.4), (-4.6, 5.8, 1.1), (6.2, -5.2, 0.2), (-9.2, 1.4, -0.4), (9.6, 7.2, 2.9), (1.4, 8.0, -1.2), (-0.8, -7.4, 1.9)];
        first.shoes(0, beat, &mut take.shoes);
        take.lands = if first.stamps { 0 } else { (beat.n % 2) as usize };
        let most = 1 + (go.heat.clamp(0.0, 1.0) * 6.5) as usize;
        let mut n = 0;
        for (i, (x, z, turn)) in THEM.iter().enumerate() {
            if (x - first.at.0).hypot(z - first.at.1) > 4.4 && n < most {
                somebody(*x, *z, *turn, self.night.shoes[(i + 1) % 4]).shoes(i as u32 + 1, beat, &mut take.shoes);
                n += 1;
            }
        }
    }
}

/// What everybody does when it stops: they look up.
fn listens(q: &mut Squeak, beat: &Beat, late: f32) {
    let Some(since) = beat.stopped else { return };
    let k = smooth(span(since, 0.10 + 0.35 * late, 0.25));
    q.nod = lerp(q.nod, -0.62, k);
    q.ears = lerp(q.ears, 1.0, k);
    q.yaw = lerp(q.yaw, 0.0, k);
    q.tilt = lerp(q.tilt, 0.16 * (late - 0.5), k);
}

/// A stick from `a` to `b`, as thick at each as `r` says, `n` round.
fn tube(a: V3, b: V3, r: (f32, f32), n: usize, c: Rgb) -> Mesh {
    let along = live::unit(sub(b, a));
    let side = live::unit(cross(along, if along[1].abs() > 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] }));
    let up = cross(side, along);
    let way = |i: usize| { let (s, k) = (i as f32 / n as f32 * TAU).sin_cos(); add(mul(side, s), mul(up, k)) };
    let mut out = Mesh::with_capacity(n + 1);
    for i in 0..n {
        let (u, v) = (way(i), way(i + 1));
        out.push(quad([add(a, mul(u, r.0)), add(a, mul(v, r.0)), add(b, mul(v, r.1)), add(b, mul(u, r.1))], add(u, v), color(if i % 2 == 0 { c } else { mix(c, [0, 0, 0], 0.14) })));
        out.push(quad([add(a, mul(u, r.0)), add(a, mul(v, r.0)), a, a], mul(along, -1.0), color(c)));
    }
    out
}

/// A flat round thing at `at` that faces `way`.
fn disc(at: V3, way: V3, r: f32, n: usize, c: Rgb) -> Mesh {
    let way = live::unit(way);
    let side = live::unit(cross(way, [0.0, 1.0, 0.0]));
    let up = cross(side, way);
    let p = |i: usize| { let (s, k) = (i as f32 / n as f32 * TAU).sin_cos(); add(at, add(mul(side, r * s), mul(up, r * k))) };
    (0..n).map(|i| quad([p(i), p(i + 1), at, at], way, color(c))).collect()
}

// --- What's written -------------------------------------------------------------------------------------------------------------------------

/// `text` in however many lines make it biggest in a room so wide and so tall, their capitals no taller than `most`; and how tall those are.
fn largest(text: &str, (wide, tall): P, most: f32) -> (Vec<Rc<Word>>, f32) {
    let mut best = (Vec::new(), 0.0);
    if text.trim().is_empty() {
        return best;
    }
    for w in [3.0f32, 4.5, 6.0, 8.0, 11.0, 15.0, 22.0] {
        let lines = super::look::wrapped(&LOUD, text, w, 0.03);
        let widest = lines.iter().map(|l| l.wide).fold(0.1, f32::max);
        let cap = (wide / widest).min(tall / (APART * lines.len() as f32 - APART + 1.0)).min(most);
        if cap > best.1 {
            best = (lines, cap);
        }
    }
    best
}

/// How far one line's top is from the next's, in capitals.
const APART: f32 = 1.24;

/// The song's name, as it's lit on the floor: its letters, one after another, and where there's room to stand while it is.
struct Named {
    /// Each letter, on a page with its middle in the middle, and the middle of it.
    letters: Vec<(Path, P)>,
    /// Where somebody stands to begin with, where after, and which letter it is that moves them.
    stands: Vec<(P, P, Option<usize>)>,
}

impl Named {
    /// How wide and tall there's room for, in meters.
    const ROOM: (f32, f32) = (8.6, 5.0);

    fn new(text: &str, seed: u32) -> Named {
        let (lines, cap) = largest(text, Named::ROOM, 2.3);
        let tall = (APART * lines.len() as f32 - APART + 1.0) * cap;
        let mut letters = Vec::new();
        if lines.is_empty() {
            // It hasn't one, so it's a star.
            letters.push((Path::star((0.0, 0.2), 2.3, 0.95, 5, -PI / 2.0), (0.0, 0.0)));
        }
        for (i, l) in lines.iter().enumerate() {
            for letter in &l.letters {
                let path = letter.path.moved(&Map([cap, 0.0, (letter.x - l.wide / 2.0) * cap, 0.0, cap, APART * cap * i as f32 - tall / 2.0]));
                let [x0, y0, x1, y1] = path.bounds();
                if x1 > x0 {
                    letters.push((path, ((x0 + x1) / 2.0, (y0 + y1) / 2.0)));
                }
            }
        }
        // Where the letters are, a pixel to every seven centimeters.
        const W: usize = 168;
        const H: usize = 128;
        const EACH: f32 = 0.07;
        let mut map = Stage::new(W, H);
        let one = 1.0 / EACH / map.k;
        let page = Map([one, 0.0, W as f32 / 2.0 / map.k, 0.0, one, H as f32 / 2.0 / map.k]);
        for (path, _) in &letters {
            map.glow.fill(path, &page, [0.9; 3]);
        }
        map.glow.blur(0.24 / EACH / map.k);
        map.ground([0, 0, 0]);
        map.develop();
        let taken = |p: P| -> bool {
            let (x, y) = ((p.0 / EACH + W as f32 / 2.0) as i32, (p.1 / EACH + H as f32 / 2.0) as i32);
            x >= 0 && y >= 0 && (x as usize) < W && (y as usize) < H && map.pixels()[(y as usize * W + x as usize) * 4] > 20
        };
        // From above, whoever's off to one side leans out over what's behind them: it's their head that has to be clear of it, too.
        let taken = |p: P| [1.0f32, 1.17, 1.34].iter().any(|k| taken((p.0 * k, p.1 * k)));
        let mut stands: Vec<(P, P, Option<usize>)> = Vec::new();
        for n in 0..187u32 {
            let c = |k: u32| chance(n + seed % 64 * 300, k);
            let (i, j) = (n % 17, n / 17);
            let p = ((i as f32 - 8.0) * 0.68 + (c(1) - 0.5) * 0.24 + if j % 2 == 1 { 0.34 } else { 0.0 }, (j as f32 - 5.0) * 0.70 + (c(2) - 0.5) * 0.24);
            if !taken(p) {
                stands.push((p, p, None));
                continue;
            }
            // In a letter: out of it the shortest way, if nobody's there.
            if c(3) < 0.55 {
                continue;
            }
            let found = (1..18).flat_map(|r| (0..12).map(move |a| (r as f32 * 0.09, a as f32 / 12.0 * TAU))).map(|(r, a)| (p.0 + r * a.cos(), p.1 + r * a.sin())).find(|q| !taken(*q) && stands.iter().all(|s| (s.1.0 - q.0).hypot(s.1.1 - q.1) > 0.50));
            let near = (0..letters.len()).min_by(|a, b| {
                let far = |i: &usize| (letters[*i].1.0 - p.0).hypot(letters[*i].1.1 - p.1);
                far(a).total_cmp(&far(b))
            });
            if let Some(q) = found {
                stands.push((p, q, near));
            }
        }
        Named { letters, stands }
    }

    /// The page, laid on the floor: its top's away from us.
    fn page(cam: &Cam, s: &Stage) -> Flat {
        Flat::new(cam, s, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, -1.0])
    }

    /// How lit letter `i` is, `k` letters in.
    fn lit(i: usize, k: f32) -> f32 {
        let since = k - i as f32;
        if since < 0.0 { 0.0 } else { 1.0 + 0.8 * (-since * 1.6).exp() }
    }

    fn glows(&self, soft: &mut Stage, cam: &Cam, k: f32) {
        let page = Named::page(cam, soft);
        for (i, (path, _)) in self.letters.iter().enumerate() {
            let lit = Named::lit(i, k);
            if lit > 0.0 {
                soft.glow.fill(path, &page, [0.55 * lit, 0.44 * lit, 0.28 * lit]);
            }
        }
        soft.glow.blur(9.0);
    }

    fn shows(&self, s: &mut Stage, cam: &Cam, k: f32) {
        let page = Named::page(cam, s);
        for (i, (path, _)) in self.letters.iter().enumerate() {
            let lit = Named::lit(i, k);
            if lit > 0.0 {
                s.fill(path, &page, faint(mix([255, 226, 150], [255, 255, 250], (lit - 0.6).clamp(0.0, 1.0)), 0.96));
            }
        }
    }
}

impl Downstairs {
    /// What came through a joint one night: a flyer, for something that's on up there.
    fn flyer(&self, go: &Go) -> Sheet {
        let mut s = Stage::new(SHEET.0, SHEET.1);
        let (paper, ink) = ([246, 238, 218], [20, 16, 28]);
        let wide = s.wide();
        s.ground(paper);
        let hot = if self.night.mop { [196, 62, 48] } else { self.night.glass[0] };
        s.fill(&Path::rect(0.0, 0.0, wide, 96.0), &Map::ID, hot);
        let cap = 40.0;
        let (w, cap) = super::look::fitted(&LOUD, crate::lang::ph1::TONIGHT_UPSTAIRS.t(), cap, 18.0, wide - 60.0, 0.06);
        s.say(&w, (wide / 2.0, 48.0 - cap / 2.0), cap, Set::Middle, paper);
        let (lines, cap) = largest(go.artist, (wide - 56.0, 320.0), 170.0);
        if lines.is_empty() {
            s.fill(&Path::star((wide / 2.0, 285.0), 150.0, 62.0, 5, -PI / 2.0), &Map::ID, ink);
        }
        // Each line as wide as there's room for, as a poster's are.
        let caps: Vec<f32> = lines.iter().map(|l| ((wide - 56.0) / l.wide.max(0.1)).min(1.5 * cap)).collect();
        let tall = caps.iter().sum::<f32>() * 1.18;
        let fits = (344.0 / tall.max(1.0)).min(1.0);
        let mut y = 288.0 - tall * fits / 2.0;
        for (l, cap) in lines.iter().zip(caps) {
            let cap = cap * fits;
            s.say(l, (wide / 2.0, y + 0.09 * cap), cap, Set::Middle, ink);
            y += 1.18 * cap;
        }
        // Somebody's stood on it.
        let boot = Map::scale(330.0, 330.0).then(Map::turn(0.4)).then(Map::shift(wide - 110.0, 372.0));
        s.fill(&self.soles[TRAINER].touches, &boot, faint([120, 92, 70], 0.30));
        s.fill(&self.soles[TRAINER].holes, &boot, faint(paper, 0.55));
        live::screen(&s)
    }
}

// --- The shots ------------------------------------------------------------------------------------------------------------------------------

impl Place for Downstairs {
    fn begin(&mut self, seed: u32) {
        self.night = match chance(seed, 501) {
            c if c < 0.44 => &SATURDAY,
            c if c < 0.74 => &TRAY,
            _ => &MORNING,
        };
        self.moves = [[Move::Fists, Move::Step], [Move::Clap, Move::Twist], [Move::Sway, Move::Pogo], [Move::Point, Move::Roll], [Move::Shuffle, Move::Fists], [Move::Bob, Move::Shuffle]][(chance(seed, 502) * 6.0) as usize % 6];
        (self.cuts, self.written, self.named, self.held) = (Cuts::new(&ENDS), None, None, None);
        (self.kicked, self.knocked, self.snap) = (-9.0, -9.0, 0.0);
    }

    fn draw(&mut self, s: &mut Stage, camera: &mut Camera, go: &Go) -> f32 {
        let beat = self.heard(go);
        if self.cuts.goes(go.cue.beat, go.at, 2) {
            self.from = self.eye;
        }
        if self.written.is_none() {
            self.written = Some(self.flyer(go));
        }
        let t = (go.at - self.cuts.began).max(0.0);
        let mut take = if self.small {
            self.on_a_set(&beat, go)
        } else {
            match self.cuts.shot {
                ABOVE => self.over(&beat, t),
                THROUGH => {
                    if let Some(c) = self.in_the_glass(t) {
                        // We're in the glass, and it's all there is; no brighter than the tile was, or it's a flash.
                        let c = mix(self.night.black, c, if self.night.mop { 0.46 } else { 0.86 });
                        s.ground(Paint::Round(s.middle(), 420.0, &[(0.0, lit(c, 0.35)), (0.6, lit(c, 0.1)), (1.0, c)]));
                        return 0.0;
                    }
                    self.through(&beat, go, t)
                }
                ROOM => self.wide(&beat, go, t),
                FURIOUS => self.furious(&beat, go, t),
                TAIL => self.tail(&beat, go, t),
                ON_OUR_BACK => self.on_our_back(&beat, go, t),
                AT_THE_DECKS => self.at_the_decks(&beat, go, t),
                _ => self.the_name(&beat, go, t),
            }
        };
        if !self.small && !camera.on_card() {
            // The processor draws what it can of them.
            let mut n = 0;
            take.mice.retain(|m| {
                n += 1;
                take.said.is_some() || n % 2 == 0 || m.detail < Detail::Front
            });
        }
        let bare = take.bare;
        let mut soft = std::mem::replace(&mut self.soft, Stage::new(4, 4));
        let size = ((s.w / 4).max(32), (s.h / 4).max(24));
        if (soft.w, soft.h) != size {
            soft = Stage::new(size.0, size.1);
        }
        self.painted(s, &mut soft, &beat, go, &take);
        self.soft = soft;
        let over = take.cam.basis().0[1] > HIGH;
        let (lamps, beams) = self.lamps(&beat, go, &take, over);
        let a = if take.said.is_some() { self.night.around.min(1.0) } else { self.night.around };
        let of = |c: [f32; 3]| c.map(|v| v * a);
        let around = if over {
            let c = live::glow(self.night.glass[1], 0.75);
            [[0.26, 0.20, 0.28], [0.20, 0.18, 0.30], [0.34, 0.28, 0.36], c, [0.20, 0.16, 0.22], [0.24, 0.20, 0.26]]
        } else {
            [of([0.20, 0.12, 0.16]), of([0.20, 0.12, 0.16]), of([0.30, 0.16, 0.18]), of([0.12, 0.07, 0.11]), of([0.16, 0.10, 0.14]), of([0.16, 0.10, 0.14])]
        };
        let shot = Shot {
            cam: take.cam,
            fixed: if over { &[] } else { &self.room },
            moving: std::mem::take(&mut take.moving),
            mice: std::mem::take(&mut take.mice),
            around,
            sun: None,
            front: take.front,
            floor: None,
            shadow: (!self.small && take.said.is_none()).then_some((lit(self.night.floor, if self.night.mop { -0.88 } else { -0.6 }), &|_: V3| 0.0)),
            lamps,
            beams: if camera.on_card() { beams } else { 0 },
            haze: 0.05,
            fog: None,
            screens: [self.written.as_ref(), None],
            dots: std::mem::take(&mut take.dots),
        };
        camera.film(s, &shot);
        if take.said.is_some() {
            self.shadowed(s, &take);
        }
        s.corners(0.35);
        bare
    }
}

impl Downstairs {
    /// What's been heard of the song, up to now.
    fn heard(&mut self, go: &Go) -> Beat {
        let (cue, at) = (go.cue, go.at);
        if at < self.kicked || at < self.knocked {
            (self.kicked, self.knocked) = (-9.0, -9.0);
        }
        let mut before = at - self.kicked + go.beat;
        if cue.kicks != self.kicks {
            if cue.kick > 0.2 {
                before = at - self.kicked;
                self.kicked = at;
            }
            self.kicks = cue.kicks;
        }
        if cue.snap > self.snap + 0.3 {
            self.knocked = at;
        }
        self.snap = cue.snap;
        let now = (cue.beat % 4096, cue.far.clamp(0.0, 1.0));
        self.held = go.stopped.and(self.held.or(Some(now)));
        let (n, far) = self.held.unwrap_or(now);
        let long = go.beat.clamp(0.25, 1.6);
        let slow = 1.0 - smooth(span(go.heat.max(cue.loud), 0.05, 0.12));
        Beat {
            n,
            far,
            long,
            b: go.beats(),
            since: at - self.kicked,
            before,
            knock: at - self.knocked,
            hard: if long < 0.34 && !n.is_multiple_of(2) { 0.3 } else { 1.0 } * (1.0 - slow),
            stopped: go.stopped,
            still: go.stopped.map_or(0.0, |s| smooth(s / 0.25)),
            slow,
        }
    }

    /// The light of the tiles nearest what the picture's of, for whoever's under them; or over them, from lamps up there.
    fn lamps(&self, beat: &Beat, go: &Go, take: &Take, over: bool) -> (Vec<Spot>, usize) {
        let mut out = Vec::new();
        if over {
            for (x, z, c) in [(-6.0f32, -10.0f32, 3), (7.0, -4.0, 2), (0.0, 9.0, 0)] {
                out.push(lamp([x, HIGH + 9.0, z], [0.0, HIGH, -1.0], self.night.glass[c], 2.2, 50.0, 30.0));
            }
            return (out, 0);
        }
        out.extend(take.key);
        let mut all: Vec<(f32, i32, i32, Lit)> = (0..AWAY).flat_map(|j| (0..ACROSS).map(move |i| (i, j))).filter(|t| *t != HOLE).map(|(i, j)| {
            let (x, z) = corner(i, j);
            ((x + TILE / 2.0 - take.near.0).hypot(z + TILE / 2.0 - take.near.1), i, j, self.tile(beat, go, i, j))
        }).collect();
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        all.truncate(20);
        if take.said.is_some() {
            // It's the letters that light whoever's by them.
            out.push(lamp([-1.6, HIGH + 1.0, 0.0], [-1.6, 0.0, 0.0], [255, 236, 196], 1.0, 44.0, 9.0));
            out.push(lamp([1.6, HIGH + 1.0, 0.0], [1.6, 0.0, 0.0], [255, 236, 196], 1.0, 44.0, 9.0));
        }
        let middle = |i: i32, j: i32| { let (x, z) = corner(i, j); (x + TILE / 2.0, z + TILE / 2.0) };
        if take.beams > 0 {
            // The one that never moves is where there's no tile.
            let (x, z) = middle(HOLE.0, HOLE.1);
            out.push(lamp([x, HIGH + 0.1, z], [x - 0.1, 0.0, z], [255, 240, 208], 1.5, 15.0, 4.5));
            // None that we're standing in: there'd be nothing else to see.
            let eye = take.cam.basis().0;
            let mut lit: Vec<_> = all.iter().filter(|t| { let (x, z) = middle(t.1, t.2); t.3.2 > 0.5 && (x - eye[0]).hypot(z - eye[2]) > 2.6 }).collect();
            lit.sort_by(|a, b| b.3.2.total_cmp(&a.3.2));
            for (_, i, j, (c, _, k)) in lit.into_iter().take(take.beams - 1) {
                let (x, z) = middle(*i, *j);
                out.push(lamp([x, HIGH, z], [x, 0.0, z], *c, 1.1 * k * (1.0 - 0.75 * beat.slow), 21.0, 4.3));
            }
        }
        let beams = if take.beams > 0 { out.len() } else { 0 };
        if beams > 0 {
            // And some of what comes in where there's no tile goes back up off the floor onto the flyer.
            let (x, z) = middle(HOLE.0, HOLE.1);
            out.push(lamp([x + 1.0, 0.2, z + 0.6], [x + 0.7, 1.6, 8.8], [255, 236, 200], 1.0, 60.0, 9.0));
        }
        for (_, i, j, (c, cold, k)) in all {
            let (x, z) = middle(i, j);
            let dark = take.shoes.iter().filter(|s| s.lift < 0.4 && (s.at.0 - x).hypot(s.at.1 - z) < 1.6).count() as f32;
            let bright = if take.said.is_none() { 1.0 } else if self.night.mop { 0.35 } else { 0.8 };
            out.push(lamp([x, HIGH, z], [x, 0.0, z], mix(cold, c, k), (1.0 + 2.7 * k) * (1.0 - 0.35 * dark.min(2.0)) * bright, 44.0, 7.0));
        }
        out.truncate(24);
        (out, beams)
    }

    /// Us at `eye`, looking at `to`.
    fn stand(&mut self, eye: V3, to: V3, fov: f32) -> Cam {
        self.eye = (eye, to);
        looks(eye, to, fov)
    }

    /// From upstairs: whoever they are, they're here for the night, and the floor's lit.
    fn over(&mut self, beat: &Beat, t: f32) -> Take {
        let p = smooth(t / 2.6);
        let cam = self.stand([lerp(-2.0, -0.9, p), HIGH + lerp(1.9, 2.4, p), lerp(-9.8, -8.6, p)], [0.4, HIGH + lerp(0.55, 0.05, p), -1.6], 58.0);
        let mut take = Take::of(cam, self.night);
        take.front = [0.0; 3];
        let them = [(1.6, -3.2, 1.9), (-3.4, -1.0, 1.2), (4.9, 0.6, 2.4), (-0.2, 2.6, 1.5), (-6.8, 4.0, 0.6), (6.8, 6.0, 2.9)];
        for (i, (x, z, turn)) in them.into_iter().enumerate() {
            let who = Somebody { stamps: i == 0, ..somebody(x, z, turn, self.night.shoes[i % 4]) };
            who.shoes(i as u32, beat, &mut take.shoes);
        }
        for shoe in &take.shoes {
            let i = shoe.who as usize % 4;
            let (sin, cos) = shoe.turn.sin_cos();
            let f = if shoe.left { -1.0 } else { 1.0 };
            let turned = |p: V3| [p[0] * cos - p[2] * f * sin, p[1], p[0] * sin + p[2] * f * cos];
            let paint = [color(mix(self.night.boots[i], INK, 0.55)), color(self.night.boots[i]), color(self.night.flares[i])];
            if !self.night.mop {
                // There's glitter in the platforms.
                for g in 0..90u32 {
                    let c = |k: u32| chance(g + shoe.who * 200 + u32::from(shoe.left) * 100, 200 + k);
                    let lit = (beat.b * PI * (0.5 + c(1)) + c(2) * TAU).sin().max(0.0).powi(6);
                    if lit < 0.05 {
                        continue;
                    }
                    let k = c(3) * BOOT.len() as f32;
                    let (a, b) = (BOOT[k as usize % BOOT.len()], BOOT[(k as usize + 1) % BOOT.len()]);
                    let p = shoe.of((lerp(a.0, b.0, k.fract()) * 1.012, lerp(a.1, b.1, k.fract()) * 1.03));
                    take.dots.push(Dot { at: [p.0, HIGH + shoe.lift + LONG * (0.008 + 0.12 * c(4)), p.1], r: 0.008 + 0.020 * lit, c: mix(self.night.boots[i], [255, 250, 226], 0.5 + 0.5 * lit) });
                }
            }
            take.moving.extend(self.boot.iter().map(|(face, part)| {
                let pts = face.pts.map(|p| add(mul(turned(p), LONG), [shoe.at.0, HIGH + 0.01 + shoe.lift, shoe.at.1]));
                Face { pts, n: turned(face.n), mat: paint[*part], obj: pts, id: 0 }
            }));
        }
        take
    }

    /// The color of the glass, for as long as that's all we see of anything.
    fn in_the_glass(&self, t: f32) -> Option<Rgb> {
        (0.20..0.29).contains(&t).then(|| self.night.glass[(4 * 3 + 2 * 2 + 2) % 4])
    }

    /// Down through a tile, and flat on our back under it.
    fn through(&mut self, beat: &Beat, go: &Go, t: f32) -> Take {
        if t < 0.25 {
            let k = (t / 0.20).min(1.0);
            let (eye, to) = self.from;
            let at = pms_draw::solid::lerp(eye, [0.0, HIGH + 0.2, -3.0], k * k);
            let to = pms_draw::solid::lerp(to, [0.0, HIGH - 3.0, -2.6], smooth(k * 1.6));
            let mut take = self.over(beat, 2.6);
            take.cam = looks(at, to, 56.0);
            return take;
        }
        let k = 1.0 - (1.0 - span(t, 0.27, 0.75)).powi(3);
        let after = (t - 1.0).max(0.0);
        let eye = [lerp(0.0, -0.55, k), lerp(HIGH - 0.6, 0.66, k), lerp(-3.0, -3.3, k)];
        let cam = self.stand(eye, [0.15, lerp(HIGH, 2.30, k), lerp(-2.6, -0.4, k) + 0.1 * after], 84.0).rolled(lerp(-0.5, 0.11, k) - 0.03 * after);
        let mut take = Take::of(cam, self.night);
        self.folk(&mut take, beat, go, Somebody { at: (0.55, -2.05), turn: 0.30, kind: self.night.shoes[0], stamps: true });
        take.near = (0.0, -1.0);
        self.dancers(&mut take, beat, go, ((0.0, 0.0), 6.2, 1.25), |d, _| facing(d.at, eye));
        // They've noticed.
        for m in take.mice.iter_mut().filter(|m| live::length(sub(m.pose.at, eye)) < 3.2) {
            let k = (1.0 - span(t, 1.1, 0.5)) * (1.0 - 0.8 * beat.felt(0.0));
            m.pose.nod = lerp(m.pose.nod, 0.10, k);
            m.pose.ears = lerp(m.pose.ears, 1.0, k);
            m.pose.yaw = lerp(m.pose.yaw, 0.0, k);
        }
        self.dust(&mut take, beat, go);
        take
    }

    /// All of it.
    fn wide(&mut self, beat: &Beat, go: &Go, t: f32) -> Take {
        // In between them, at about the height of their elbows, to the edge of the circle.
        let p = smooth(t / 4.2);
        let way = |p: f32| [lerp(-2.3, -1.15, p), lerp(0.98, 0.60, p), lerp(-5.9, -2.1, p)];
        let eye = way(p);
        let cam = self.stand(eye, [lerp(-0.70, -1.35, p), lerp(1.95, 1.60, p), 1.2], 70.0).rolled(lerp(-0.05, 0.03, p));
        let mut take = Take::of(cam, self.night);
        take.was = way(smooth((t - beat.far * beat.long) / 4.2));
        self.folk(&mut take, beat, go, Somebody { at: (-0.6, 0.9), turn: 0.9, kind: self.night.shoes[0], stamps: true });
        (take.near, take.beams) = ((0.0, 0.0), 9);
        take.key = Some(lamp([0.0, HIGH, -0.6], [0.0, 0.3, 0.6], [255, 240, 214], 2.6, 20.0, 6.0));
        take.front = take.front.map(|v| v * 0.7);
        self.dancers(&mut take, beat, go, ((0.5, 1.0), 12.0, 0.8), |d, n| {
            let circle = d.at[0].hypot(d.at[2] - 0.6) < 4.2 && !(n as u32).is_multiple_of(3);
            facing(d.at, if circle { [0.0, 0.0, 0.6] } else { DJ })
        });
        // They let us by.
        take.mice.retain(|m| (0..8).all(|i| { let e = way(i as f32 / 7.0); (m.pose.at[0] - e[0]).hypot(m.pose.at[2] - e[2]) > 0.85 }) && (m.pose.at[0] - 0.0).hypot(m.pose.at[2] - 0.6) > 1.5);
        self.soloist(&mut take, beat, go, Detail::Hero);
        self.neighbor(&mut take, beat, 0.30, 0.0, Detail::Hero);
        self.plays(&mut take, beat, go, Detail::Chorus);
        if self.night.wet {
            // There was an olive in one of them, and it's not to touch the floor.
            let spot = |n: u32| [-2.2 + 5.0 * chance(n, 71), 1.15, -4.4 + 3.6 * chance(n, 72)];
            let u = beat.far;
            let at = add(pms_draw::solid::lerp(spot(beat.n), spot(beat.n + 1), u), [0.0, 5.0 * u * (1.0 - u) * (1.0 - beat.still), 0.0]);
            let spin = beat.b * 2.3;
            take.moving.extend(live::blob(at, [0.30, 0.27, 0.27], 10, [146, 166, 44]));
            take.moving.extend(live::blob(add(at, [0.24 * spin.sin(), 0.24 * spin.cos() * 0.6, -0.16]), [0.10; 3], 8, [214, 48, 34]));
        }
        self.dust(&mut take, beat, go);
        take
    }

    /// The neighbor. He's got work in the morning.
    fn furious(&mut self, beat: &Beat, go: &Go, t: f32) -> Take {
        let p = smooth(t / 2.2);
        let at = NEIGHBOR;
        // From low enough to see what he's knocking with, and on what.
        let cam = self.stand([at[0] - lerp(0.50, 0.42, p), at[1] + 0.40, at[2] - lerp(0.80, 0.72, p)], [at[0] + 0.17, at[1] + lerp(1.08, 1.10, p), at[2] + 0.02], 66.0).rolled(-0.05);
        let mut take = Take::of(cam, self.night);
        self.folk(&mut take, beat, go, Somebody { at: (4.4, 2.2), turn: 0.4, kind: self.night.shoes[1], stamps: false });
        take.near = (at[0], at[2]);
        take.key = Some(lamp([at[0] - 1.1, at[1] + 0.5, at[2] - 1.9], [at[0] + 0.1, at[1] + 1.2, at[2]], [242, 244, 255], if self.night.mop { 0.5 } else { 1.35 }, 50.0, 6.0));
        take.front = take.front.map(|v| v * if self.night.mop { 0.9 } else { 1.3 });
        // On two and four it's the ceiling he's after, and in between it's you.
        let u = beat.far;
        let glares = if beat.back() { smooth(span(u, 0.35, 0.3)) } else { 1.0 - smooth(span(u, 0.72, 0.28)) };
        self.neighbor(&mut take, beat, 0.0, glares, Detail::Face);
        self.dust(&mut take, beat, go);
        take
    }

    /// And what the rest of him thinks.
    fn tail(&mut self, beat: &Beat, go: &Go, t: f32) -> Take {
        // Up where he knocks; and from there down his back, to what isn't angry at all.
        let p = smooth(span(t, 0.62, 0.50));
        let at = NEIGHBOR;
        let cam = self.stand([at[0] + lerp(0.62, 0.30, p), at[1] + lerp(0.62, 0.24, p), at[2] + lerp(1.60, 1.02, p)], [at[0] + lerp(0.24, 0.02, p), at[1] + lerp(2.1, 0.34, p), at[2]], 62.0).rolled(0.05);
        let mut take = Take::of(cam, self.night);
        self.folk(&mut take, beat, go, Somebody { at: (2.2, -5.2), turn: 0.6, kind: self.night.shoes[0], stamps: false });
        take.near = (at[0], at[2] - 1.0);
        self.neighbor(&mut take, beat, 0.12, 0.0, Detail::Face);
        take.key = Some(lamp([at[0] + 1.0, at[1] + 0.9, at[2] + 2.1], [at[0], at[1] + 0.4, at[2]], [255, 236, 212], if self.night.mop { 0.35 } else { 1.1 }, 50.0, 6.0));
        let eye = cam.basis().0;
        self.dancers(&mut take, beat, go, ((2.5, -4.5), 6.0, 1.8), |d, _| facing(d.at, eye));
        self.dust(&mut take, beat, go);
        take
    }

    /// A shoe the size of a car, from below.
    fn on_our_back(&mut self, beat: &Beat, go: &Go, t: f32) -> Take {
        let eye = [0.0, 0.16, 0.6];
        let cam = self.stand(eye, [0.05, HIGH, 0.75], 74.0).rolled(-0.22 + 0.09 * t);
        let mut take = Take::of(cam, self.night);
        self.folk(&mut take, beat, go, Somebody { at: (0.0, 0.05), turn: 0.42, kind: self.night.shoes[0], stamps: true });
        take.near = (0.0, 0.6);
        take.front = take.front.map(|v| v * (1.4 + 1.3 * beat.felt(0.0)));
        // They lean in to see who it is; and then they've something else to look at.
        for i in 0..4u32 {
            let c = |k: u32| chance(i + 300, k);
            // Round the edge of the picture, where they leave room for what's over them.
            let (a, near) = [(1.62f32, 0.84f32), (4.60, 0.82), (0.66, 0.80), (5.52, 0.88)][i as usize];
            let comes = smooth(span(t, 0.10 * i as f32, 0.45));
            let far = lerp(1.9, near, comes);
            let at = [eye[0] + far * a.sin(), 0.0, eye[2] + far * a.cos()];
            let (beat, clock) = beat.by_halves(go, i as f32 * 0.4 % 1.0);
            let (beat, clock) = &beat.settled(clock);
            // The one with the sweatband's half a beat behind.
            let felt = if i == 2 { Beat { since: if beat.since < 0.5 * beat.long { beat.before + beat.since } else { beat.since } - 0.5 * beat.long, ..*beat }.felt(0.4) } else { beat.felt(0.4) };
            let felt = if felt < 0.04 { 0.0 } else { felt };
            let mut m = if i == 2 { self.dennis(at, facing(at, eye), beat, *clock, Detail::Face) } else {
                let mut d = Dancer::new(i * 3 + 400, at, facing(at, eye));
                d.facing = facing(at, eye) + 0.3 * (c(3) - 0.5);
                d.moved(Move::Stand, beat.b, *clock, Detail::Face)
            };
            let q = &mut m.pose;
            q.bend = lerp(0.46, 0.20, felt) * comes;
            q.nod = lerp(0.40, -0.70, felt);
            q.ears = lerp(0.8, -0.9, felt);
            q.squash = 1.0 - 0.10 * felt;
            q.sway = 0.08 * (beat.b * PI + c(4) * TAU).sin();
            q.tilt = 0.25 * (c(5) - 0.5);
            reach(q, paws::both(paw([0.24, 0.40, -0.10], DOWNISH, OPEN)), 1.0 - felt);
            reach(q, paws::both(COVER), felt);
            if beat.stopped.is_some_and(|s| s > 0.9 + 0.3 * c(6)) {
                // A while after it stops, they look down at the camera.
                let k = smooth(span(beat.stopped.unwrap_or(0.0), 0.9 + 0.3 * c(6), 0.4));
                (q.bend, q.nod, q.ears) = (lerp(q.bend, 0.50, k), lerp(-0.62, 0.38, k), 1.0);
            } else {
                listens(q, beat, c(6));
            }
            take.mice.push(m);
        }
        self.dust(&mut take, beat, go);
        take.bare = smooth(span(t, 0.9, 0.3)) * (1.0 - smooth(span(t, 3.0, 0.4)));
        take
    }

    /// Two coins and somebody's powder compact.
    fn at_the_decks(&mut self, beat: &Beat, go: &Go, t: f32) -> Take {
        // Close on whoever it is; and then far enough round for all of what's behind to be read.
        let p = smooth(span(t, 0.45, 1.35));
        let on = 0.04 * smooth(t / 3.8);
        let cam = self.stand([lerp(-0.62, 0.70, p) + on, lerp(1.02, 1.22, p), lerp(4.86, 4.10, p) + on], [lerp(-0.30, 0.38, p), lerp(1.05, 1.24, p), lerp(6.2, 8.8, p)], lerp(46.0, 54.0, p)).rolled(lerp(0.09, 0.0, p));
        let mut take = Take::of(cam, self.night);
        self.folk(&mut take, beat, go, Somebody { at: (2.6, 7.4), turn: 1.2, kind: self.night.shoes[2], stamps: false });
        (take.near, take.beams) = ((0.0, 6.0), 1);
        take.key = Some(lamp([-1.3, 1.9, 4.3], [DJ[0], 1.45, DJ[2]], [240, 240, 255], 0.62, 32.0, 5.0));
        self.plays(&mut take, beat, go, Detail::Face);
        for (x, z, n) in [(-2.3f32, 7.4f32, 61u32), (3.7, 7.9, 64), (3.5, 6.6, 67)] {
            let d = Dancer::new(n, [x, 0.0, z], 0.2);
            take.mice.push(d.moved(if beat.stopped.is_some() { Move::Stand } else { self.moves[1] }, beat.b, go.clock(), Detail::Chorus));
        }
        self.dust(&mut take, beat, go);
        take
    }

    /// The song's name, in light, on the floor: wherever it falls they get out of its way.
    fn the_name(&mut self, beat: &Beat, go: &Go, t: f32) -> Take {
        if self.named.is_none() {
            self.named = Some(Named::new(go.title, go.seed));
        }
        let cam = self.stand([0.0, lerp(3.80, 3.94, smooth(t / 4.0)), 0.0], [0.0, 0.0, 0.004], 86.0).rolled(lerp(0.05, -0.03, smooth(t / 4.5)));
        let mut take = Take::of(cam, self.night);
        let Some(named) = &self.named else { return take };
        // All of it's lit in three beats, or as many as there's time for.
        let n = named.letters.len().max(1) as f32;
        let each = ((3.0 * beat.long).min(1.8) / n).min(0.5 * beat.long);
        let k = (t - 0.25) / each;
        take.said = Some(k);
        take.front = take.front.map(|v| v * if self.night.mop { 0.62 } else { 1.1 });
        // There's always one that's still standing on it when it's all lit.
        let freezes = named.stands.iter().position(|(from, _, by)| by.is_some_and(|l| l + 1 >= named.letters.len() / 2) && from.0.abs() < 2.6 && from.1.abs() < 1.9);
        // Somebody's still dancing up there, and it's their shadow that comes down on everybody.
        let at = [(-2.3f32, -0.6f32), (1.9, 0.5), (0.2, -0.9), (-1.2, 0.9)][(beat.n / 2 % 4) as usize];
        Somebody { stamps: true, ..somebody(at.0, at.1, 0.5 + beat.n as f32 / 2.0 % 3.0, self.night.shoes[0]) }.shoes(3, beat, &mut take.shoes);
        take.shoes.truncate(1);
        for (i, (from, to, by)) in named.stands.iter().enumerate() {
            if to.0.abs() > 4.7 || to.1.abs() > 3.4 {
                continue;
            }
            let c = |k: u32| chance(i as u32, 90 + k);
            let mut went = by.map_or(1.0, |l| span(t, 0.25 + l as f32 * each - 0.06 + 0.10 * c(1), 0.34));
            let caught = freezes == Some(i);
            if caught {
                went = span(t, 0.25 + n * each + 0.9, 1.3);
            }
            // On the tips of its toes, a step at a time.
            let k = if caught { ((went * 5.0).floor() + smooth(((went * 5.0).fract() * 2.0).min(1.0))) / 5.0 } else { smooth(went) };
            let p = (lerp(from.0, to.0, k), lerp(from.1, to.1, k));
            let at = [p.0, 0.0, -p.1];
            let way = if went < 1.0 { facing([from.0, 0.0, -from.1], [to.0, 0.0, -to.1]) } else { facing(at, [0.0; 3]) };
            let d = Dancer::new(i as u32 + 1200, at, way);
            let step = if beat.stopped.is_some() { Move::Stand } else { self.moves[usize::from(c(2) > 0.7)] };
            let mut m = d.moved(if caught && went < 1.0 { Move::Stand } else { step }, beat.b, go.clock(), if caught { Detail::Chorus } else { Detail::Front });
            let q = &mut m.pose;
            // They look up at where it comes from.
            q.nod = lerp(-0.75, 0.1, (went * PI).sin());
            q.ears = 0.6;
            if caught && went < 1.0 {
                (q.nod, q.squash, q.ears) = (-0.9, 1.10, 1.0);
            } else if went < 1.0 {
                q.hop += 0.45 * (went * PI).sin();
            }
            take.mice.push(m);
        }
        take
    }

    /// On a set there's one picture of it, all the time: a sole that's half of it, the light round that, and a row of ears.
    fn on_a_set(&mut self, beat: &Beat, go: &Go) -> Take {
        // One foot and then the other, a bar of each.
        let other = beat.n / 4 % 2 == 1;
        let way = if other { -1.0 } else { 1.0 };
        let eye = [0.0, 1.90, -0.9];
        let cam = self.stand(eye, [0.0, HIGH, 1.25], 74.0).rolled(0.05 * way);
        let mut take = Take::of(cam, self.night);
        let turn = if other { PI - 0.42 } else { 0.42 };
        // Where it has to stand for its right foot, the one that comes down, to be in the middle.
        let (sin, cos) = turn.sin_cos();
        let who = Somebody { at: (sin + 0.22 * way, 0.92 - cos), turn, kind: self.night.shoes[0], stamps: true };
        who.shoes(u32::from(other), beat, &mut take.shoes);
        take.shoes.truncate(1);
        for shoe in &mut take.shoes {
            // It never goes far.
            shoe.lift *= 0.15;
        }
        take.near = (0.0, 1.0);
        take.front = [1.0, 0.95, 0.95];
        for i in 0..4u32 {
            let at = [(i as f32 - 1.5) * 1.12, 1.36, 1.35 + 0.22 * (i % 2) as f32];
            let mut d = Dancer::new(i + 60, at, facing(at, eye));
            (d.fur, d.scale, d.facing) = ([[196, 186, 184], [128, 112, 102], [150, 138, 128], [236, 232, 228]][i as usize], 1.34, facing(at, eye));
            let mut m = d.moved(if beat.stopped.is_some() { Move::Stand } else { Move::Bob }, beat.b + 0.5 * (i % 2) as f32, go.clock(), Detail::Front);
            flinch(&mut m.pose, 0.8 * beat.felt(0.3));
            m.pose.ears = m.pose.ears.max(0.2);
            listens(&mut m.pose, beat, 0.3 * i as f32);
            take.mice.push(m);
        }
        take
    }
}
