//! The metal show, and what it's played in front of: a wall of amplifiers, twenty across and eleven up. It's dark, and it's loud, and at the
//! first big kick two of the holes in the wall turn out to have eyes in them.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use pms_draw::solid::{Cam, Mat, Mesh, Rgb, Sheet, Spot, V3, add, color, cross, dot, mul, norm, sub, turn};

use super::live::{self, Camera, Cuts, Dot, Shot, blob, lamp, looks, quad, rod, slab};
use super::look::{CREAM, INK, LOUD, SCRIPT, WHITE, cast_for, logo};
use super::moves::{Dancer, Move};
use super::place::{Go, Place, dennis, dot as drummer, walt};
use crate::feed::motion::ease::{chance, lerp, smooth, span};
use crate::feed::motion::ink::{Path, put};
use crate::feed::motion::letters::{Set, word};
use crate::feed::motion::{Paint, Stage, light, lit};
use crate::feed::pic::mix;
use crate::feed::sans::fold;
use crate::feed::shape::{Map, P};
use crate::lang::ph1 as t;
use crate::mice::paws::{self, DOWNISH, FIST, paw};
use crate::mice::{Detail, FUR, Grip, Leg, Mouse, Prop, Squeak};

const HALL: Rgb = [10, 8, 14];
const TOLEX: Rgb = [32, 28, 38];
const CLOTH: Rgb = [46, 40, 54];
const PIPING: Rgb = [201, 191, 168];
const CONE: Rgb = [22, 19, 27];
const PINK: Rgb = [236, 140, 156];
const STEEL: Rgb = [142, 138, 150];
const BONE: Rgb = [246, 238, 218];
const THROAT: Rgb = [222, 30, 44];
const TONGUE: Rgb = [232, 100, 124];
const LEATHER: Rgb = [70, 22, 28];
const STUD: Rgb = [200, 204, 216];
const FLOOR: Rgb = [66, 60, 70];
const SAWDUST: Rgb = [176, 142, 92];
const GOLD: Rgb = [216, 180, 90];
/// What its eyes are: the light they give, from the middle out.
const LEMON: Rgb = [255, 242, 122];
const AMBER: Rgb = [252, 188, 32];
const EMBER: Rgb = [242, 98, 24];
const BLOOD: Rgb = [222, 30, 44];

/// The stage's top; how far to each side it goes; and where the wall's front is, before it comes forward to be a face.
const DECK: f32 = 3.4;
const WINGS: f32 = 11.5;
const WALL: f32 = 14.0;
/// An eye's middle, how big it is, and where the wall is there.
const EYE: P = (4.5, DECK + 7.5);
const ROUND: f32 = 2.12;
const SOCKET: f32 = WALL - 0.8;
/// The mouth: how far to each side, and how high.
const JAW: f32 = 5.0;
const GAPE: f32 = 3.0;
/// The pit's middle and how far round they run; and the rail before the stage.
const PIT: P = (0.0, 0.4);
const RING: f32 = 2.85;
const RAIL: f32 = 4.4;
/// Where somebody who dives off the stage comes down.
const LANDING: P = (1.2, -6.2);
/// And how far each way they step back from there.
const OVAL: P = (1.75, 1.30);
/// The collar round the stage's front: how far to each side, from how high to how high, and how far apart its studs are.
const COLLAR: f32 = 8.6;
const STRAP: (f32, f32) = (2.05, 3.32);
const EACH: f32 = 0.115;
const ACROSS: usize = 146;
/// When each shot ends, in seconds; and which is which.
static ENDS: [f32; 6] = [4.0, 8.0, 12.0, 16.0, 20.0, 99.0];
const WAKING: usize = 0;
const RAILSIDE: usize = 1;
const INTO_PIT: usize = 2;
const DOWN_THROAT: usize = 3;
const BLINK: usize = 4;
const LAST: usize = 5;
/// What a set has for those that'd be nothing to see on it: all of it, from out front.
const WIDE: usize = 6;
/// How far into the blink we turn round, to see who it's for.
const TURN: f32 = 2.72;
/// How far each lane of the pit is from the middle of the way between them, where somebody can go the other way.
const LANE: f32 = 0.60;

/// What's painted and written: its iris, the tag, the drum's skin, the maker's plate, the stencil, and a name in letters no stud has.
const SHEET: (usize, usize) = (1024, 768);
const ON_IRIS: [[u16; 4]; 2] = [[0, 0, 448, 448], [448, 0, 448, 448]];
const ON_TAG: [u16; 4] = [0, 448, 256, 256];
const ON_SKIN: [u16; 4] = [256, 448, 256, 256];
const ON_PLATE: [u16; 4] = [512, 448, 256, 64];
const ON_SIGN: [u16; 4] = [512, 512, 512, 64];
const ON_CASES: [[u16; 4]; 4] = [[512, 576, 256, 64], [768, 576, 256, 64], [512, 640, 256, 64], [768, 640, 256, 64]];
const ON_STRAP: [u16; 4] = [0, 704, 1024, 64];

// --- Where things are put ------------------------------------------------------------------------------------------------------------------

/// Where a point goes: turned by `m` (its rows), then moved by `t`. As the mice's own joints are, so that what one wears goes where it does.
#[derive(Clone, Copy)]
struct Joint {
    m: [V3; 3],
    t: V3,
}

impl Joint {
    const ID: Joint = Joint { m: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], t: [0.0; 3] };

    fn moved(t: V3) -> Joint {
        Joint { t, ..Joint::ID }
    }

    fn scaled(s: V3) -> Joint {
        Joint { m: [[s[0], 0.0, 0.0], [0.0, s[1], 0.0], [0.0, 0.0, s[2]]], t: [0.0; 3] }
    }

    /// Turned about x, then y, then z, about `pivot`.
    fn about(pivot: V3, rot: V3) -> Joint {
        let c = [turn([1.0, 0.0, 0.0], rot), turn([0.0, 1.0, 0.0], rot), turn([0.0, 0.0, 1.0], rot)];
        let x = Joint { m: [[c[0][0], c[1][0], c[2][0]], [c[0][1], c[1][1], c[2][1]], [c[0][2], c[1][2], c[2][2]]], t: [0.0; 3] };
        Joint { t: sub(pivot, x.v(pivot)), ..x }
    }

    fn v(&self, v: V3) -> V3 {
        [dot(self.m[0], v), dot(self.m[1], v), dot(self.m[2], v)]
    }

    fn p(&self, p: V3) -> V3 {
        add(self.v(p), self.t)
    }

    /// This, then `after`.
    fn then(self, after: Joint) -> Joint {
        let col = |j: usize| after.v([self.m[0][j], self.m[1][j], self.m[2][j]]);
        let (a, b, c) = (col(0), col(1), col(2));
        Joint { m: [[a[0], b[0], c[0]], [a[1], b[1], c[1]], [a[2], b[2], c[2]]], t: after.p(self.t) }
    }

    /// `faces` put there, onto `out`, all of them `id` for the line that goes round things.
    fn lay(&self, faces: &[pms_draw::solid::Face], id: u16, out: &mut Mesh) {
        out.extend(faces.iter().map(|f| {
            let pts = f.pts.map(|p| self.p(p));
            pms_draw::solid::Face { pts, n: norm(self.v(f.n)), mat: f.mat, obj: pts, id }
        }));
    }
}

/// A flat round of `n` sides about `at`, `u` and `v` its two half-widths, facing `toward`.
fn round(out: &mut Mesh, at: V3, u: V3, v: V3, n: usize, toward: V3, mat: Mat) {
    let p = |i: usize| { let (s, c) = (i as f32 / n as f32 * TAU).sin_cos(); add(at, add(mul(u, s), mul(v, c))) };
    let mut i = 1;
    while i + 1 < n {
        out.push(quad([p(0), p(i), p(i + 1), p((i + 2).min(n - 1))], toward, mat));
        i += 2;
    }
}

/// A box's front, facing us: from (`x0`, `y0`) to (`x1`, `y1`) at `z`.
fn front(x0: f32, y0: f32, x1: f32, y1: f32, z: f32, mat: Mat) -> pms_draw::solid::Face {
    quad([[x0, y0, z], [x1, y0, z], [x1, y1, z], [x0, y1, z]], [0.0, 0.0, -1.0], mat)
}

/// A cone of `n` sides, from a ring `r` round `at` to its point `up` from there.
fn spike(out: &mut Mesh, at: V3, up: V3, r: f32, n: usize, c: Rgb) {
    let d = norm(up);
    let u = norm(cross(d, if d[1].abs() > 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] }));
    let v = cross(d, u);
    let tip = add(at, up);
    let p = |i: usize| { let (s, c) = (i as f32 / n as f32 * TAU).sin_cos(); add(at, add(mul(u, r * s), mul(v, r * c))) };
    for i in 0..n {
        let mid = sub(add(p(i), p(i + 1)), add(at, at));
        out.push(quad([p(i), p(i + 1), tip, tip], add(mid, mul(d, r)), color(c).bent([2.0 * (PI / n as f32).tan(), 0.0])));
    }
}

// --- The wall ------------------------------------------------------------------------------------------------------------------------------

/// What a cabinet's part of.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Part {
    Wall,
    Door,
    Nose,
    /// An ear, and which: 0 our left, 1 our right; and whether it's the inside of it.
    Ear(usize, bool),
}

/// A cabinet: its low left corner, how wide and high, where its front is, and what it's part of.
#[derive(Clone, Copy, Debug)]
struct Cab {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    z: f32,
    part: Part,
}

/// How far the wall comes forward at a cabinet whose middle's at (`x`, row `j`): it's a face, in steps.
fn forward(x: f32, j: usize) -> f32 {
    let (a, y) = (x.abs(), j as f32);
    let dome = 1.5 - 1.9 * (a / 10.0).powi(2) - 0.6 * ((y - 5.0) / 6.0).powi(2);
    let out = match j {
        0..=2 if a < JAW => 1.3,
        3 | 4 if a < 4.0 => 2.4,
        3 | 4 if a < JAW => 1.9,
        5 if a < 2.0 => 2.1,
        6..=9 if a < 2.0 => 1.5,
        10 if a < 7.0 => 1.4,
        _ => dome,
    };
    (out.max(0.0) * 4.0).round() / 4.0
}

/// All the cabinets there are, but where its eyes are.
fn cabinets() -> Vec<Cab> {
    const HALF: [i32; 11] = [8, 9, 10, 10, 10, 10, 10, 10, 10, 9, 8];
    let mut out = Vec::new();
    for (j, half) in HALF.into_iter().enumerate() {
        for i in -half..half {
            let (x, y) = (i as f32, DECK + j as f32);
            let mid = x + 0.5;
            if (5..10).contains(&j) && (2.0..7.0).contains(&mid.abs()) {
                continue;
            }
            // Its nose is one double-wide, and pink.
            if j == 5 && mid.abs() < 1.0 {
                if i == -1 {
                    out.push(Cab { x: -1.0, y, w: 2.0, h: 1.0, z: WALL - 2.75, part: Part::Nose });
                }
                continue;
            }
            let part = if j < 3 && mid.abs() < JAW { Part::Door } else { Part::Wall };
            out.push(Cab { x, y, w: 1.0, h: 1.0, z: WALL - forward(mid, j), part });
        }
    }
    // Its ears are stacks on top, one fewer in each row, standing on the outside.
    for side in [0usize, 1] {
        for (row, n) in [(0usize, 5usize), (1, 4), (2, 3), (3, 2), (4, 1)] {
            for i in 0..n {
                let x = 8.0 - row as f32 * 0.28 - (i + 1) as f32;
                let y = DECK + 11.0 + row as f32;
                let inner = row < 3 && i > 0 && i + 1 < n;
                let x = if side == 1 { x } else { -x - 1.0 };
                out.push(Cab { x, y, w: 1.0, h: 1.0, z: WALL - if inner { 0.35 } else { 0.7 }, part: Part::Ear(side, inner) });
            }
        }
    }
    out
}

/// A cabinet as it's built: its box, its cloth, its piping, four cones behind that, and the maker's plate; `fine` or as a set has it.
fn cabinet(out: &mut Mesh, c: &Cab, fine: bool) {
    const DEEP: f32 = 1.1;
    let (x0, y0, x1, y1, z) = (c.x + 0.012, c.y + 0.012, c.x + c.w - 0.012, c.y + c.h - 0.012, c.z);
    let (tolex, cloth) = match c.part {
        Part::Nose => ([120, 62, 74], PINK),
        Part::Ear(_, true) => ([58, 30, 42], [150, 74, 94]),
        _ => (TOLEX, CLOTH),
    };
    out.push(front(x0, y0, x1, y1, z, color(tolex)));
    let side = color(tolex);
    out.push(quad([[x0, y0, z], [x0, y0, z + DEEP], [x0, y1, z + DEEP], [x0, y1, z]], [-1.0, 0.0, 0.0], side));
    out.push(quad([[x1, y0, z], [x1, y0, z + DEEP], [x1, y1, z + DEEP], [x1, y1, z]], [1.0, 0.0, 0.0], side));
    out.push(quad([[x0, y1, z], [x1, y1, z], [x1, y1, z + DEEP], [x0, y1, z + DEEP]], [0.0, 1.0, 0.0], side));
    out.push(quad([[x0, y0, z], [x1, y0, z], [x1, y0, z + DEEP], [x0, y0, z + DEEP]], [0.0, -1.0, 0.0], side));
    let (a, b, l, h) = (x0 + 0.06, y0 + 0.06, x1 - 0.06, y1 - 0.06);
    out.push(front(a, b, l, h, z - 0.02, color(cloth)));
    if !fine {
        return;
    }
    let pipe = 0.028;
    let line = color(if c.part == Part::Nose { [255, 214, 220] } else { PIPING });
    for (x0, y0, x1, y1) in [(a, b, l, b + pipe), (a, h - pipe, l, h), (a, b, a + pipe, h), (l - pipe, b, l, h)] {
        out.push(front(x0, y0, x1, y1, z - 0.04, line));
    }
    let n = if c.w > 1.5 { 4 } else { 2 };
    for i in 0..n {
        for j in 0..2 {
            let at = [lerp(a + 0.05, l - 0.05, (i as f32 + 0.5) / n as f32), lerp(b + 0.05, h - 0.05, (j as f32 + 0.5) / 2.0), z];
            let ring = |out: &mut Mesh, r: f32, off: f32, c: Rgb| round(out, add(at, [0.0, 0.0, -off]), [r, 0.0, 0.0], [0.0, r, 0.0], 8, [0.0, 0.0, -1.0], color(c));
            ring(out, 0.185, 0.035, mix(cloth, [255, 255, 255], 0.10));
            ring(out, 0.160, 0.050, if c.part == Part::Nose { [206, 104, 124] } else { mix(cloth, CONE, 0.8) });
            ring(out, 0.062, 0.065, mix(cloth, [255, 255, 255], 0.14));
        }
    }
    // The maker's plate, across its middle.
    let m = (a + l) / 2.0;
    out.push(front(m - 0.17, (b + h) / 2.0 - 0.042, m + 0.17, (b + h) / 2.0 + 0.042, z - 0.075, color([255, 255, 255]).shows(0, ON_PLATE, false)));
}

/// Where a cabinet's little lamp is.
fn jewel(c: &Cab) -> V3 {
    [c.x + c.w - 0.17, c.y + 0.14, c.z - 0.10]
}

/// The piping there'd be on the wall round an eye: lines from (`x0`, `y0`) to (`x1`, `y1`) about its middle, as thin boxes' fronts.
fn lines() -> Vec<[f32; 4]> {
    let mut out = Vec::new();
    for i in 0..5 {
        for j in 0..5 {
            let (x0, y0, x1, y1) = (i as f32 - 2.5 + 0.072, j as f32 - 2.5 + 0.072, i as f32 - 1.5 - 0.072, j as f32 - 1.5 - 0.072);
            let k = 0.028;
            out.extend([[x0, y0, x1, y0 + k], [x0, y1 - k, x1, y1], [x0, y0, x0 + k, y1], [x1 - k, y0, x1, y1]]);
        }
    }
    out
}

/// The cones there'd be there, each round one of these; and what one's made of: how big, how far out, and its color.
fn cones() -> impl Iterator<Item = P> {
    (0..100).map(|i| ((i % 10) as f32 * 0.5 - 2.25 + if i % 2 == 0 { 0.04 } else { -0.04 }, (i / 10) as f32 * 0.5 - 2.25 + if i / 10 % 2 == 0 { 0.04 } else { -0.04 }))
}

const RINGS: [(f32, f32, Rgb); 3] = [(0.185, 0.015, [67, 61, 74]), (0.160, 0.025, [27, 23, 32]), (0.062, 0.035, [75, 70, 82])];

/// The wall round an eye: five cabinets by five with one round hole in the lot.
fn socket(out: &mut Mesh, side: f32, fine: bool) {
    let at = [side * EYE.0, EYE.1, SOCKET];
    let n = 40;
    let put = |x: f32, y: f32, z: f32| add(at, [x, y, z]);
    for i in 0..n {
        let edge = |i: usize| { let (s, c) = (i as f32 / n as f32 * TAU).sin_cos(); let k = 2.5 / s.abs().max(c.abs()); ((s * ROUND, c * ROUND), (s * k, c * k)) };
        let ((a, b), (c, d)) = (edge(i), edge(i + 1));
        out.push(quad([put(a.0, a.1, 0.0), put(c.0, c.1, 0.0), put(d.0, d.1, 0.0), put(b.0, b.1, 0.0)], [0.0, 0.0, -1.0], color(CLOTH)));
        // The thickness of it, all round the hole, and a rubber lip.
        out.push(quad([put(a.0, a.1, 0.0), put(c.0, c.1, 0.0), put(c.0, c.1, 0.5), put(a.0, a.1, 0.5)], [-a.0, -a.1, 0.0], color([20, 16, 22])));
        if fine {
            let k = 1.045;
            out.push(quad([put(a.0, a.1, -0.05), put(c.0, c.1, -0.05), put(c.0 * k, c.1 * k, -0.05), put(a.0 * k, a.1 * k, -0.05)], [0.0, 0.0, -1.0], color(TOLEX)));
        }
    }
    if !fine {
        return;
    }
    for (x, y) in cones() {
        if x.hypot(y) > ROUND + 0.24 {
            for (r, off, c) in RINGS {
                round(out, put(x, y, -off), [r, 0.0, 0.0], [0.0, r, 0.0], 8, [0.0, 0.0, -1.0], color(c));
            }
        }
    }
    for [x0, y0, x1, y1] in lines() {
        // Only what's outside the hole, in short pieces.
        let long = (x1 - x0).max(y1 - y0);
        let n = (long / 0.12).ceil() as usize;
        let mut from: Option<usize> = None;
        for i in 0..=n {
            let at = |i: usize| if x1 - x0 > y1 - y0 { (lerp(x0, x1, i as f32 / n as f32), y0) } else { (x0, lerp(y0, y1, i as f32 / n as f32)) };
            let out_there = i < n && { let (a, b) = (at(i), at(i + 1)); a.0.hypot(a.1).min(b.0.hypot(b.1)) > ROUND * 1.045 };
            match (out_there, from) {
                (true, None) => from = Some(i),
                (false, Some(f)) => {
                    let (a, b) = (at(f), at(i));
                    let (x, y) = if x1 - x0 > y1 - y0 { (b.0, y1) } else { (x1, b.1) };
                    let (p, q) = (put(a.0, a.1, -0.03), put(x, y, -0.03));
                    out.push(front(p[0], p[1], q[0], q[1], p[2], color(PIPING)));
                    from = None;
                }
                _ => {}
            }
        }
    }
}

// --- How it is at a moment -----------------------------------------------------------------------------------------------------------------

/// The one behind the band: how it is now.
#[derive(Clone, Copy, Debug)]
struct Beast {
    /// How far its lids are open (its left, its right: ours), how wide its slits are, and where it's looking.
    lids: [f32; 2],
    slit: f32,
    gaze: P,
    /// How far its mouth's open, how far its whiskers are down, and its tongue's out.
    mouth: f32,
    whisk: f32,
    tongue: f32,
    /// How far each ear's turned, each whisker's shaken, and each paw's toes are out.
    ears: [f32; 2],
    twitch: f32,
    toes: f32,
    /// How cross it looks, 0 to 1.
    cross: f32,
}

/// Where its lids meet when they're shut, `x` from an eye's middle toward its nose's side.
fn seam(x: f32) -> f32 {
    let u = (x / ROUND).clamp(-1.0, 1.0);
    (1.0 - u * u) * (-0.46 + 0.26 * u)
}

/// How far to each side of an eye's middle its lids go, and how far up and down they are when they're all the way open.
const LIDS: f32 = ROUND * 1.035;

fn hole(x: f32) -> f32 {
    (1.0 - (x / LIDS).powi(2)).max(0.0).sqrt() * ROUND * 1.02
}

/// Where the edge of a lid is, `x` from an eye's middle toward its nose's side: the upper one's (`way` 1), or the lower's (-1).
fn lid(x: f32, way: f32, open: f32, cross: f32) -> f32 {
    if way > 0.0 {
        seam(x) + (open * (1.0 - cross * (0.30 + 0.16 * x / ROUND)) * (hole(x) - seam(x))).max(0.0)
    } else {
        seam(x) - (open.min(1.0) * (1.0 - 0.16 * cross) * (hole(x) + seam(x))).max(0.0)
    }
}

/// An eye: `side` -1 on our left. What shows of it, and its lids.
fn eye(out: &mut Mesh, side: f32, b: &Beast, [core, mid, _, rim, dark]: [Rgb; 5], fine: bool) {
    let open = b.lids[usize::from(side > 0.0)];
    let at = [side * EYE.0, EYE.1, SOCKET];
    let put = |x: f32, y: f32, z: f32| add(at, [x * -side, y, z]);
    let us = [0.0, 0.0, -1.0];
    if open > 0.004 {
        let r = ROUND * 1.02;
        out.push(front(at[0] - r, at[1] - r, at[0] + r, at[1] + r, at[2] + 0.42, color([255, 255, 255]).unlit().shows(0, ON_IRIS[usize::from(side > 0.0)], false)));
        // The slit, as wide as it's quiet: a line at its narrowest, and nearly round.
        let (gx, gy) = (b.gaze.0 * 0.52 * -side, b.gaze.1 * 0.40);
        let (w, h) = (b.slit.max(if fine { 0.0 } else { 0.17 }) * ROUND * 0.86, ROUND * lerp(0.93, 0.88, b.slit));
        let rows = if fine { 28 } else { 12 };
        let half = |k: f32, more: f32| { let u = 1.0 - k * k; more + w * lerp(u, u.max(0.0).sqrt(), smooth(b.slit * 1.6)) };
        // Round it it's palest, and the more so the nearer the middle: three steps of that, and then the black.
        let bands: &[(f32, f32, f32, f32)] = if fine { &[(0.21, 1.05, 0.412, 0.16), (0.13, 1.035, 0.404, 0.08), (0.06, 1.02, 0.395, 0.0), (0.0, 1.0, 0.38, 9.0)] } else { &[(0.20, 1.05, 0.41, 0.12), (0.0, 1.0, 0.38, 9.0)] };
        for &(more, tall, z, warm) in bands {
            for i in 0..rows {
                let k = ((i as f32 + 0.5) / rows as f32 * 2.0 - 1.0).abs();
                let c = if warm > 1.0 { INK } else { mix(mix(core, [255, 255, 255], 0.45 * (1.0 - warm)), mid, (warm + 0.55 * k * k).min(1.0)) };
                // (Closer together toward its ends, where it's roundest.)
                let row = |i: usize| -(i as f32 / rows as f32 * PI).cos();
                let (a, c0) = (row(i), row(i + 1));
                let (p, q) = (half(a, more * (1.0 - a * a)), half(c0, more * (1.0 - c0 * c0)));
                let y = |k: f32| gy + k * h * tall;
                out.push(quad([put(gx - p, y(a), z), put(gx + p, y(a), z), put(gx + q, y(c0), z), put(gx - q, y(c0), z)], us, color(c).unlit()));
            }
        }
        if fine {
            // The show, in it: two of the rig's lamps.
            for (x, y, r) in [(-0.66f32, 0.46f32, 0.25f32), (0.50, -0.56, 0.11)] {
                round(out, [at[0] + x + gx * -side * 0.4, at[1] + y + gy * 0.4, at[2] + 0.36], [r, r * 0.22, 0.0], [-r * 0.20, r * 1.15, 0.0], 24, us, color([255, 253, 236]).unlit());
            }
        }
    }
    // The lids: the wall's own fronts, that come down and up behind the hole and meet.
    let cols = if fine { 32 } else { 14 };
    let wide = LIDS;
    // (Closer together toward the corners, where they turn fastest.)
    let xs = |i: usize| if fine { -wide * (i as f32 / cols as f32 * PI).cos() } else { lerp(-wide, wide, i as f32 / cols as f32) };
    // How far up a point of the upper one's gone, and how far down one of the lower.
    let up = |x: f32| lid(x, 1.0, open, b.cross) - seam(x);
    let down = |x: f32| seam(x) - lid(x, -1.0, open, b.cross);
    let warm = |c: Rgb| mix(c, mid, 0.10 * open);
    for i in 0..cols {
        let (x0, x1) = (xs(i), xs(i + 1));
        for (way, z) in [(1.0f32, 0.06f32), (-1.0, 0.09)] {
            let (a, c) = (lid(x0, way, open, b.cross), lid(x1, way, open, b.cross));
            let far = way * (ROUND + 0.25);
            out.push(quad([put(x0, a, z), put(x1, c, z), put(x1, far, z), put(x0, far, z)], us, color(CLOTH)));
            // Its edge, that the eye lights.
            let k = 0.07 * way;
            out.push(quad([put(x0, a, z - 0.02), put(x1, c, z - 0.02), put(x1, c + k, z - 0.02), put(x0, a + k, z - 0.02)], us, color(warm([58, 50, 62]))));
            if open > 0.02 {
                // How thick it is, and less so the nearer it is to the hole's own edge, that it goes in behind.
                let deep = |x: f32, y: f32| z - 0.02 + (0.44 - z) * span(ROUND - x.hypot(y), 0.0, 0.42);
                out.push(quad([put(x0, a, z - 0.02), put(x1, c, z - 0.02), put(x1, c, deep(x1, c)), put(x0, a, deep(x0, a))], [0.0, -way, 0.0], color(mix(dark, rim, 0.55)).unlit()));
            }
        }
    }
    if !fine {
        return;
    }
    for [x0, y0, x1, y1] in lines() {
        // On whichever lid it's on; a line that's on both is cut where they meet.
        let along = x1 - x0 > y1 - y0;
        let n = 6;
        for i in 0..n {
            let (k0, k1) = (i as f32 / n as f32, (i + 1) as f32 / n as f32);
            let (a0, a1, b0, b1) = if along { (lerp(x0, x1, k0), lerp(x0, x1, k1), y0, y1) } else { (x0, x1, lerp(y0, y1, k0), lerp(y0, y1, k1)) };
            let (mx, my) = ((a0 + a1) / 2.0, (b0 + b1) / 2.0);
            if mx.hypot(my) > ROUND * 1.12 || mx.abs() > wide {
                continue;
            }
            let upper = my > seam(mx);
            let go = |x: f32, y: f32| if upper { y.max(seam(x)) + up(x) } else { y.min(seam(x)) - down(x) };
            let z = if upper { 0.06 } else { 0.09 } - 0.03;
            out.push(quad([put(a0, go(a0, b0), z), put(a1, go(a1, b0), z), put(a1, go(a1, b1), z), put(a0, go(a0, b1), z)], us, color(PIPING)));
        }
    }
    for (x, y) in cones() {
        if x.hypot(y) > ROUND + 0.05 || (y - seam(x)).abs() < 0.22 {
            continue;
        }
        let (y, z) = if y > seam(x) { (y + up(x), 0.06) } else { (y - down(x), 0.09) };
        for (r, off, c) in RINGS {
            round(out, put(x, y, z - off), [r, 0.0, 0.0], [0.0, r, 0.0], 8, us, color(c));
        }
    }
}

/// Its mouth: what's behind the door is always there; the door, and what hangs from it, go up as it opens.
fn mouth(out: &mut Mesh, door: &[Cab], b: &Beast, fine: bool) {
    let up = b.mouth * (GAPE - 0.12);
    if b.mouth < 0.995 || fine {
        for c in door {
            let mut c = *c;
            c.y += up;
            // What's gone up behind its lip isn't seen.
            if c.y < DECK + GAPE - 0.02 {
                cabinet(out, &c, fine);
            }
        }
    }
    if b.mouth < 0.02 {
        return;
    }
    let z = WALL - 0.74;
    let foot = DECK + up + 0.12;
    for (x, long, r) in [(-4.05f32, 1.75f32, 0.44f32), (-2.85, 0.95, 0.40), (-1.75, 0.80, 0.38), (-0.60, 0.72, 0.36), (0.60, 0.72, 0.36), (1.75, 0.80, 0.38), (2.85, 0.95, 0.40), (4.05, 1.75, 0.44)] {
        spike(out, [x, foot, z], [0.0, -long, 0.0], r, if fine { 8 } else { 4 }, BONE);
    }
    // And up from below, two more.
    for x in [-3.35f32, 3.35] {
        spike(out, [x, DECK - 1.2 + 1.2 * b.mouth, z - 0.1], [0.0, 1.05, 0.0], 0.38, if fine { 8 } else { 4 }, BONE);
    }
    // Its tongue: out along the stage to the front of it, and up a little at the tip.
    let long = b.tongue;
    if long > 0.02 {
        let n = if fine { 16 } else { 6 };
        let edge = lip(0.0) + 0.10;
        let from = 16.0;
        let at = |k: f32| -> V3 {
            let z = lerp(from, lerp(from, edge, long), k);
            [0.0, DECK + 0.10 + 0.24 * (k * PI).sin() * (1.0 - k) + 0.30 * smooth(span(z, 13.0, 3.0)) + 0.20 * span(k, 0.92, 0.08).powi(2), z]
        };
        let half = |k: f32| 1.62 * (1.0 - (span(k, 0.80, 0.20)).powi(2) * 0.62);
        for i in 0..n {
            let (k0, k1) = (i as f32 / n as f32, (i + 1) as f32 / n as f32);
            let (a, c) = (at(k0), at(k1));
            let row = |p: V3, w: f32, y: f32| [add(p, [-w, -0.10, 0.0]), add(p, [-w * 0.55, y, 0.0]), add(p, [0.0, y - 0.09, 0.0]), add(p, [w * 0.55, y, 0.0]), add(p, [w, -0.10, 0.0])];
            let (p, q) = (row(a, half(k0), 0.04), row(c, half(k1), 0.04));
            for j in 0..4 {
                let shade = [-0.06f32, 0.03, -0.05, -0.02][j];
                out.push(quad([p[j], p[j + 1], q[j + 1], q[j]], [0.0, 1.0, -0.3], color(lit(TONGUE, shade))));
            }
            for (j, way) in [(0usize, -1.0f32), (4, 1.0)] {
                out.push(quad([p[j], q[j], add(q[j], [0.0, -0.3, 0.0]), add(p[j], [0.0, -0.3, 0.0])], [way, 0.0, 0.0], color(lit(TONGUE, -0.3))));
            }
        }
        let tip = at(1.0);
        out.push(quad([add(tip, [-half(1.0), -0.4, 0.0]), add(tip, [half(1.0), -0.4, 0.0]), add(tip, [half(1.0), -0.1, 0.0]), add(tip, [-half(1.0), -0.1, 0.0])], [0.0, 0.0, -1.0], color(lit(TONGUE, -0.18))));
    }
}

/// Where the front of the stage is, `x` across: it's curved, as a collar is.
fn lip(x: f32) -> f32 {
    5.6 + 1.5 * (x / COLLAR).powi(2)
}

/// A truss from `a` to `b`: four tubes, and what holds them apart.
fn truss(out: &mut Mesh, a: V3, b: V3, fine: bool) {
    let along = norm(sub(b, a));
    let deep = norm(cross(along, [0.0, 1.0, 0.0]));
    let up = cross(deep, along);
    let r = 0.23;
    let corner = |p: V3, i: usize| add(p, add(mul(deep, if i & 1 == 0 { -r } else { r }), mul(up, if i & 2 == 0 { -r } else { r })));
    let c = color(STEEL);
    if !fine {
        out.extend(rod(a, b, 0.20, c));
        return;
    }
    for i in 0..4 {
        out.extend(rod(corner(a, i), corner(b, i), 0.042, c));
    }
    let bays = 13;
    for k in 0..bays {
        let at = |k: usize| add(a, mul(sub(b, a), k as f32 / bays as f32));
        let (p, q) = (at(k), at(k + 1));
        for (i, j) in [(0usize, 2usize), (1, 3), (2, 3)] {
            let (i, j) = if k % 2 == 0 { (i, j) } else { (j, i) };
            let (from, to) = (corner(p, i), corner(q, j));
            let way = norm(sub(to, from));
            let side = if j == 3 && i == 2 || i == 3 && j == 2 { mul(deep, 0.026) } else { mul(cross(way, deep), 0.026) };
            for f in [deep, up] {
                for s in [1.0f32, -1.0] {
                    if dot(cross(way, side), f).abs() > 0.01 {
                        out.push(quad([add(from, side), add(to, side), sub(to, side), sub(from, side)], mul(f, s), color(lit(STEEL, -0.15))));
                    }
                }
            }
        }
    }
}

/// A whisker's two ends, `n` from the top down, 0 to 2: level, over the stage; or out of its cheek.
fn whisker(side: f32, n: usize, b: &Beast) -> (V3, V3) {
    let level = ([side * 3.2, 17.4 - 1.5 * n as f32, 9.6 + 0.8 * n as f32], [side * 12.6, 17.4 - 1.5 * n as f32, 9.6 + 0.8 * n as f32]);
    let root = [side * 4.7, DECK + 4.75 - 0.72 * n as f32, WALL - 2.3];
    let a = [0.20f32, -0.03, -0.27][n] + b.twitch * [0.9f32, 0.6, 1.0][n] * 0.07;
    let end = add(root, [side * 9.6 * a.cos(), 9.6 * a.sin(), -2.6]);
    let k = b.whisk;
    (add(level.0, mul(sub(root, level.0), k)), add(level.1, mul(sub(end, level.1), k)))
}

/// A paw: subwoofers at the stage's corner, the four in front round, that push out on the kick.
fn paw_of(out: &mut Mesh, side: f32, toes: f32, fine: bool) {
    let x = side * 9.6;
    let us = [0.0, 0.0, -1.0];
    for (i, high) in [0.78f32, 1.02, 1.02, 0.78].into_iter().enumerate() {
        let c = [x + (i as f32 - 1.5) * 1.12, high, 1.7 - 0.22 * toes - if i == 1 || i == 2 { 0.35 } else { 0.0 }];
        let n = if fine { 14 } else { 8 };
        let r = 0.60;
        for k in 0..n {
            let p = |k: usize, z: f32| { let (s, q) = (k as f32 / n as f32 * TAU).sin_cos(); add(c, [r * s, r * q, z]) };
            let mid = sub(add(p(k, 0.0), p(k + 1, 0.0)), add(c, c));
            out.push(quad([p(k, 0.0), p(k + 1, 0.0), p(k + 1, 2.0), p(k, 2.0)], mid, color(TOLEX).bent([TAU / n as f32, 0.0])));
        }
        for (r, off, col) in [(r, 0.0, TOLEX), (0.545, 0.03, PIPING), (0.50, 0.05, mix(CLOTH, [255, 255, 255], 0.06)), (0.41, 0.07, CONE), (0.17, 0.09, mix(CLOTH, [255, 255, 255], 0.16))] {
            round(out, add(c, [0.0, 0.0, -off]), [r, 0.0, 0.0], [0.0, r, 0.0], n, us, color(col));
        }
    }
}

/// A flame, `age` seconds after its pot was lit: up in three pictures, off the pot at eight, and gone at twenty. It's three tongues, a tall
/// one and one to each side of it, `fine`; on a set, the tall one.
fn flame(out: &mut Vec<Dot>, at: V3, age: f32, who: u32, high: f32, fine: bool) {
    let f = age * 30.0;
    if !(0.0..20.0).contains(&f) {
        return;
    }
    let thin = 1.0 - span(f, 9.0, 10.0).powf(1.5);
    // Off its pot it's a point at its foot too.
    let foot_of = lerp(5.0, 1.5, span(f, 8.0, 4.0));
    let each = if fine { 34 } else { 20 };
    for (n, (side, share, wide)) in [(0.0f32, 1.0f32, 1.0f32), (-0.44, 0.50, 0.50), (0.40, 0.66, 0.54)].into_iter().take(if fine { 3 } else { 1 }).enumerate() {
        let who = (who * 3 + n as u32) as f32;
        let late = n as f32 * 1.2;
        let tall = high * share * (1.0 - (1.0 - span(f - late, 0.0, 3.0)).powi(2)) * (1.0 + 0.16 * span(f, 3.0, 15.0));
        let foot = tall * 0.86 * smooth(span(f, 8.0 - late, 12.0));
        for (k, (big, c, to)) in [(1.34f32, [150, 34, 10], 1.0f32), (1.0, EMBER, 0.90), (0.72, AMBER, 0.74), (0.42, [255, 242, 176], 0.52)].into_iter().enumerate() {
            for i in 0..each {
                // (The nearer its point the closer together, that it's a point and not beads.)
                let u = to * (1.0 - (1.0 - i as f32 / (each - 1) as f32).powf(1.5));
                // Fat low down, and to a point; and it licks from side to side the more the higher up it is.
                let fat = 0.62 * wide * (u * foot_of + 0.25).min(1.0) * (1.0 - u).powf(0.9) * big * thin;
                let lick = ((u * 7.0 - age * 26.0 + who * 1.7).sin() * 0.26 + (u * 2.6 - age * 15.0 + who).sin() * 0.20 + side * 0.9) * u + side;
                if fat > 0.02 {
                    out.push(Dot { at: [at[0] + lick, at[1] + lerp(foot, tall, u), at[2] - 0.004 * k as f32], r: fat, c });
                }
            }
        }
    }
}

/// What a fire throws up, `age` seconds after it: sparks out of every pot, that go up fast, slow, and wander as they go out.
fn sparks(out: &mut Vec<Dot>, age: f32, many: u32) {
    if !(0.0..2.6).contains(&age) {
        return;
    }
    for i in 0..many {
        let die = |k: u32| chance(i, 510 + k);
        let (a, life) = (age - 0.30 * die(0), 0.8 + 1.4 * die(1));
        if !(0.0..life).contains(&a) {
            continue;
        }
        let side = if i.is_multiple_of(2) { 1.0 } else { -1.0 };
        let x = side * POTS[(i / 2) as usize % POTS.len()];
        let up = (5.0 + 9.0 * die(2)) * (1.0 - (-a * 1.7).exp()) / 1.7;
        let wander = |k: u32| (die(k) - 0.5) * 1.6 * a + 0.20 * (a * (5.0 + 5.0 * die(k + 1)) + 6.0 * die(k + 2)).sin() * a.min(1.0);
        let k = a / life;
        out.push(Dot { at: [x + (die(3) - 0.5) * 0.9 + wander(4), DECK + 0.5 + up, lip(x) + 0.25 + wander(7)], r: 0.038 * (1.0 - k * k), c: mix(LEMON, EMBER, k) });
    }
}

/// Where the pots are, along the lip: how far to each side.
const POTS: [f32; 4] = [2.3, 3.7, 5.1, 6.5];

// --- Who's there ---------------------------------------------------------------------------------------------------------------------------

/// A mouse's joints, for its pose: its body's and its head's; and where each hand is, with the way its forearm goes.
struct Rig {
    body: Joint,
    head: Joint,
    hands: [(V3, V3); 2],
}

fn rig(q: &Squeak) -> Rig {
    let ankle = |l: &Leg| 0.20 - 0.09 * l.splay.cos() * l.swing.cos() - 0.08 * l.splay.cos() * (l.swing - l.knee).cos();
    let lift = 0.045 - ankle(&q.legs[0]).min(ankle(&q.legs[1])) + q.hop;
    let (tall, s) = (q.squash.max(0.3), q.scale.max(0.05));
    let wide = 1.0 / tall.sqrt();
    let root = Joint::moved([0.0, lift, 0.0])
        .then(Joint::scaled([wide * s, tall * s, wide * s]))
        .then(Joint::about([0.0; 3], [q.tip, 0.0, q.list]))
        .then(Joint::about([0.0; 3], [0.0, q.facing, 0.0]))
        .then(Joint::moved(q.at));
    let body = Joint::about([0.0, 0.30, 0.0], [-q.bend, q.twist, q.sway]).then(root);
    let head = Joint::about([0.0, 0.64, 0.0], [-q.nod, q.yaw, q.tilt]).then(body);
    let hands = std::array::from_fn(|i| {
        let (hand, pole) = q.arms[i];
        let shoulder = [if i == 0 { 0.22 } else { -0.22 }, 0.60, 0.0];
        let far = live::length(hand);
        let way = if far > 1e-4 { mul(hand, 1.0 / far) } else { [0.0, -1.0, 0.0] };
        let d = far.clamp(0.02, 0.385);
        let a = (0.20f32 * 0.20 - 0.19 * 0.19 + d * d) / (2.0 * d);
        let h = (0.20f32 * 0.20 - a * a).max(0.0).sqrt();
        let side = norm(add(sub(pole, mul(way, dot(pole, way))), [0.0, 0.0, 1e-5]));
        let (elbow, wrist) = (body.p(add(shoulder, add(mul(way, a), mul(side, h)))), body.p(add(shoulder, mul(way, d))));
        let fore = norm(sub(wrist, elbow));
        (add(wrist, mul(fore, 0.04 * s)), fore)
    });
    Rig { body, head, hands }
}

/// A guitar in the shape of `run`, its body's outline round its middle, `x` along its neck; hung on a body, its neck out to its left.
fn guitar(run: &[P], c: Rgb) -> Mesh {
    let (neck, out) = (norm([0.93, 0.36, 0.0]), norm([0.0, 0.20, -0.98]));
    let across = cross(out, neck);
    let put = |x: f32, y: f32, z: f32| add([0.10, 0.44, -0.375], add(add(mul(neck, x), mul(across, y)), mul(out, z)));
    let mut m = Mesh::new();
    let n = run.len();
    for i in 0..n {
        let (a, b) = (run[i], run[(i + 1) % n]);
        m.push(quad([put(0.0, 0.0, 0.03), put(a.0, a.1, 0.03), put(b.0, b.1, 0.03), put(b.0, b.1, 0.03)], out, color(c)));
        m.push(quad([put(0.0, 0.0, -0.03), put(a.0, a.1, -0.03), put(b.0, b.1, -0.03), put(b.0, b.1, -0.03)], mul(out, -1.0), color(lit(c, -0.4))));
        let mid = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
        m.push(quad([put(a.0, a.1, -0.03), put(b.0, b.1, -0.03), put(b.0, b.1, 0.03), put(a.0, a.1, 0.03)], sub(put(mid.0, mid.1, 0.0), put(0.0, 0.0, 0.0)), color(lit(c, -0.25))));
    }
    let bar = |m: &mut Mesh, x0: f32, x1: f32, half: f32, z0: f32, z1: f32, c: Rgb| {
        m.push(quad([put(x0, -half, z1), put(x1, -half, z1), put(x1, half, z1), put(x0, half, z1)], out, color(c)));
        for s in [-1.0f32, 1.0] {
            m.push(quad([put(x0, half * s, z0), put(x1, half * s, z0), put(x1, half * s, z1), put(x0, half * s, z1)], mul(across, s), color(lit(c, -0.3))));
        }
    };
    bar(&mut m, 0.10, 0.70, 0.024, 0.0, 0.055, [58, 40, 30]);
    // Its head's a point, and its pickups.
    m.push(quad([put(0.70, -0.03, 0.05), put(0.70, 0.03, 0.05), put(0.88, 0.075, 0.05), put(0.84, -0.03, 0.05)], out, color(c)));
    m.push(quad([put(0.70, -0.03, 0.04), put(0.70, 0.03, 0.04), put(0.88, 0.075, 0.04), put(0.84, -0.03, 0.04)], mul(out, -1.0), color(lit(c, -0.4))));
    bar(&mut m, -0.03, 0.0, 0.05, 0.03, 0.042, [26, 24, 28]);
    bar(&mut m, 0.05, 0.08, 0.05, 0.03, 0.042, [26, 24, 28]);
    for i in 0..3 {
        let y = (i as f32 - 1.0) * 0.012;
        m.push(quad([put(-0.12, y - 0.002, 0.06), put(0.72, y - 0.002, 0.06), put(0.72, y + 0.002, 0.06), put(-0.12, y + 0.002, 0.06)], out, color(STUD)));
    }
    m
}

/// A star, and a bat with its wings out.
fn star() -> Vec<P> {
    (0..10).map(|i| { let (s, c) = (i as f32 / 10.0 * TAU + 0.31).sin_cos(); let r = if i % 2 == 0 { 0.36 } else { 0.15 }; (c * r, s * r) }).collect()
}

const BAT: [P; 17] = [(0.12, 0.05), (0.20, 0.16), (0.30, 0.40), (0.06, 0.32), (0.0, 0.24), (-0.06, 0.30), (-0.13, 0.20), (-0.20, 0.24), (-0.16, 0.06), (-0.24, 0.0), (-0.16, -0.06), (-0.20, -0.24), (-0.13, -0.20), (-0.06, -0.30), (0.0, -0.24), (0.06, -0.32), (0.30, -0.40)];

/// How many big ones stand under the stage's edge, and how wide each is.
const SUBS: usize = 8;
const SUB: f32 = 2.0;

/// One of them, the `i`th from our left, round with the stage: its box, its piping and its cone's edge. What of it moves is `cone`'s.
fn bass_bin(out: &mut Mesh, i: usize) {
    let x = (i as f32 - SUBS as f32 / 2.0) * SUB;
    let p = |u: f32, y: f32, off: f32| { let at = x + u * SUB; [at, y, lip(at) - off] };
    let mut face = |u0: f32, y0: f32, u1: f32, y1: f32, off: f32, c: Rgb| out.push(quad([p(u0, y0, off), p(u1, y0, off), p(u1, y1, off), p(u0, y1, off)], [0.0, 0.0, -1.0], color(c)));
    face(0.02, 0.04, 0.98, 1.98, 0.05, TOLEX);
    face(0.06, 0.12, 0.94, 1.90, 0.07, CLOTH);
    for (u0, y0, u1, y1) in [(0.06f32, 0.12f32, 0.94f32, 0.16f32), (0.06, 1.86, 0.94, 1.90), (0.06, 0.12, 0.08, 1.90), (0.92, 0.12, 0.94, 1.90)] {
        face(u0, y0, u1, y1, 0.085, PIPING);
    }
    for (r, off, c) in [(0.80f32, 0.10f32, STEEL), (0.75, 0.11, [58, 50, 68])] {
        let (at, u) = cone(i, off);
        round(out, at, mul(u, r), [0.0, r, 0.0], 24, [0.0, 0.0, -1.0], color(c));
    }
}

/// The middle of the `i`th one's cone, `off` before it; and which way's across it.
fn cone(i: usize, off: f32) -> (V3, V3) {
    let x = (i as f32 + 0.5 - SUBS as f32 / 2.0) * SUB;
    ([x, 1.01, lip(x) - off], norm([1.0, 0.0, lip(x + 0.5) - lip(x - 0.5)]))
}

/// What a drum kit's made of, but for its cymbals, which move: nine drums, and what they stand on.
fn drums(out: &mut Mesh, fine: bool) {
    let red = [150, 20, 34];
    let n = if fine { 14 } else { 7 };
    out.extend(slab([-2.5, DECK, KIT - 0.75], [2.5, DECK + 0.30, KIT + 2.6], color([44, 36, 48])));
    out.extend(slab([-2.5, DECK + 0.24, KIT - 0.80], [2.5, DECK + 0.30, KIT - 0.75], color(STUD)));
    let top = DECK + 0.30;
    // Two big ones on their sides, whose skins say who the channel's dressed by.
    for x in [-0.62f32, 0.62] {
        let c = [x, top + 0.52, KIT];
        for k in 0..n {
            let p = |k: usize, z: f32| { let (s, q) = (k as f32 / n as f32 * TAU).sin_cos(); add(c, [0.52 * s, 0.52 * q, z]) };
            out.push(quad([p(k, 0.0), p(k + 1, 0.0), p(k + 1, 0.55), p(k, 0.55)], sub(add(p(k, 0.0), p(k + 1, 0.0)), add(c, c)), color(red)));
        }
        round(out, add(c, [0.0, 0.0, -0.01]), [0.52, 0.0, 0.0], [0.0, 0.52, 0.0], n, [0.0, 0.0, -1.0], color(STUD));
        // The skin, in its rim: its picture's corners would be past that, so it's what's in the middle of it.
        out.push(front(x - 0.335, c[1] - 0.335, x + 0.335, c[1] + 0.335, KIT - 0.03, color([255, 255, 255]).shows(0, ON_SKIN, false)));
        for k in 0..8 {
            let (s, q) = ((k as f32 + 0.5) / 8.0 * TAU).sin_cos();
            out.extend(slab([x + 0.50 * s - 0.03, c[1] + 0.50 * q - 0.03, KIT - 0.05], [x + 0.50 * s + 0.03, c[1] + 0.50 * q + 0.03, KIT], color(GOLD)));
        }
    }
    for (x, y, z, r, h) in [(-0.95f32, 1.02f32, 0.18f32, 0.24f32, 0.30f32), (-0.36, 1.10, 0.10, 0.22, 0.26), (0.24, 1.10, 0.10, 0.23, 0.28), (0.86, 1.02, 0.18, 0.26, 0.32), (1.50, 0.30, 0.55, 0.34, 0.50), (-1.52, 0.35, 0.55, 0.32, 0.45), (0.0, 0.62, 0.75, 0.24, 0.16)] {
        out.extend(live::drum([x, top + y, KIT + z], r, h, n, color(red), color(BONE)));
    }
    // What she stands on to see over it: one more amplifier, its open back to us, its cones' backs and its valves in there.
    let z = KIT + 1.65;
    out.extend(slab([-0.46, top, KIT + 0.95], [0.46, top + CRATE, z], color(TOLEX)));
    if !fine {
        return;
    }
    let back = |x0: f32, y0: f32, x1: f32, y1: f32, off: f32, m: Mat| quad([[x0, top + y0, z + off], [x1, top + y0, z + off], [x1, top + y1, z + off], [x0, top + y1, z + off]], [0.0, 0.0, 1.0], m);
    for (x0, y0, x1, y1) in [(-0.46f32, 0.0f32, 0.46f32, 0.035f32), (-0.46, CRATE - 0.035, 0.46, CRATE), (-0.46, 0.0, -0.425, CRATE), (0.425, 0.0, 0.46, CRATE)] {
        out.push(back(x0, y0, x1, y1, 0.008, color(PIPING)));
    }
    out.push(back(-0.38, 0.08, 0.38, 0.62, 0.010, color([22, 16, 24])));
    out.push(back(-0.38, 0.70, 0.38, 0.92, 0.010, color([64, 20, 16]).unlit()));
    for x in [-0.19f32, 0.19] {
        for (r, off, c) in [(0.165f32, 0.016f32, STUD), (0.140, 0.022, [58, 44, 52]), (0.070, 0.028, STUD), (0.046, 0.034, [150, 24, 34])] {
            round(out, [x, top + 0.35, z + off], [r, 0.0, 0.0], [0.0, r, 0.0], 16, [0.0, 0.0, 1.0], color(c));
        }
    }
    for i in 0..6 {
        let x = lerp(-0.31, 0.31, i as f32 / 5.0);
        out.push(back(x - 0.036, 0.72, x + 0.036, 0.86, 0.020, color(EMBER).unlit()));
        round(out, [x, top + 0.86, z + 0.020], [0.036, 0.0, 0.0], [0.0, 0.036, 0.0], 8, [0.0, 0.0, 1.0], color(EMBER).unlit());
        out.push(back(x - 0.017, 0.74, x + 0.017, 0.86, 0.026, color([255, 226, 140]).unlit()));
    }
}

/// Where the drums are, and how high the amplifier behind them is.
const KIT: f32 = 15.6;
const CRATE: f32 = 1.0;

/// The hall that's there whatever happens: the floor, the stage and its collar, the stands and who's in them.
fn hall(small: bool) -> Mesh {
    let mut out = Mesh::new();
    let fine = !small;
    let flat = |out: &mut Mesh, lo: P, hi: P, y: f32, c: Rgb| out.push(quad([[lo.0, y, lo.1], [hi.0, y, lo.1], [hi.0, y, hi.1], [lo.0, y, hi.1]], [0.0, 1.0, 0.0], color(c)));
    // The floor, in slabs.
    let each = if small { 7.0 } else { 3.5 };
    let (nx, nz) = ((42.0 / each) as usize, (42.0 / each) as usize);
    for j in 0..nz {
        for i in 0..nx {
            flat(&mut out, (-21.0 + i as f32 * each, -28.0 + j as f32 * each), (-21.0 + (i + 1) as f32 * each, -28.0 + (j + 1) as f32 * each), 0.0, lit(FLOOR, (chance((j * nx + i) as u32, 81) - 0.5) * 0.10));
        }
    }
    // The pit's: sawdust, thrown about by everybody's feet, from the middle out.
    let n = if small { 12 } else { 40 };
    let rim = |i: usize| { let i = i % n; let (sn, c) = (i as f32 / n as f32 * TAU).sin_cos(); let r = RING + LANE + 0.30 + 0.22 * (chance(i as u32, 82) - 0.5); [PIT.0 + r * sn, 0.008, PIT.1 + r * c] };
    for i in (0..n).step_by(2) {
        out.push(quad([[PIT.0, 0.008, PIT.1], rim(i), rim(i + 1), rim(i + 2)], [0.0, 1.0, 0.0], color(SAWDUST)));
    }
    for i in 0..if small { 0 } else { 90u32 } {
        let die = |k: u32| chance(i, 83 + k);
        let (sn, c) = ((i as f32 + die(0)) / 90.0 * TAU).sin_cos();
        let (from, to, half) = (0.6 + 1.2 * die(1), 2.0 + 1.6 * die(2), 0.014 + 0.026 * die(3));
        let p = |r: f32, w: f32| [PIT.0 + r * sn + w * c, 0.015, PIT.1 + r * c - w * sn];
        out.push(quad([p(from, 0.0), p((from + to) / 2.0, half), p(to, 0.0), p((from + to) / 2.0, -half)], [0.0, 1.0, 0.0], color(lit(SAWDUST, if die(4) < 0.5 { 0.24 } else { -0.32 }))));
    }
    // The stage's top, in boards.
    let n = if small { 5 } else { 14 };
    for i in 0..n {
        let (x0, x1) = (lerp(-WINGS, WINGS, i as f32 / n as f32), lerp(-WINGS, WINGS, (i + 1) as f32 / n as f32));
        let c = color(lit([62, 50, 58], if i % 2 == 0 { 0.03 } else { -0.05 }));
        out.push(quad([[x0, DECK, lip(x0)], [x1, DECK, lip(x1)], [x1, DECK, WALL + 1.0], [x0, DECK, WALL + 1.0]], [0.0, 1.0, 0.0], c));
        // Down to the floor in front, black, and the collar round it.
        let (m0, m1) = (lip(x0), lip(x1));
        out.push(quad([[x0, 0.0, m0], [x1, 0.0, m1], [x1, DECK, m1], [x0, DECK, m0]], [0.0, 0.0, -1.0], color([26, 22, 30])));
    }
    for s in [-1.0f32, 1.0] {
        out.push(quad([[s * WINGS, 0.0, lip(WINGS)], [s * WINGS, 0.0, WALL], [s * WINGS, DECK, WALL], [s * WINGS, DECK, lip(WINGS)]], [s, 0.0, 0.0], color([30, 26, 34])));
    }
    let n = if small { 6 } else { 24 };
    for i in 0..n {
        let (x0, x1) = (lerp(-COLLAR - 0.5, COLLAR + 0.5, i as f32 / n as f32), lerp(-COLLAR - 0.5, COLLAR + 0.5, (i + 1) as f32 / n as f32));
        let (a, b) = (lip(x0) - 0.18, lip(x1) - 0.18);
        let c = color(LEATHER);
        out.push(quad([[x0, STRAP.0, a], [x1, STRAP.0, b], [x1, STRAP.1, b], [x0, STRAP.1, a]], [0.0, 0.0, -1.0], c));
        out.push(quad([[x0, STRAP.1, a], [x1, STRAP.1, b], [x1, STRAP.1, b + 0.2], [x0, STRAP.1, a + 0.2]], [0.0, 1.0, 0.0], color(lit(LEATHER, 0.12))));
        out.push(quad([[x0, STRAP.0, a], [x1, STRAP.0, b], [x1, STRAP.0, b + 0.2], [x0, STRAP.0, a + 0.2]], [0.0, -1.0, 0.0], color(lit(LEATHER, -0.3))));
        if fine {
            // Two rows of spikes, above and below what it says.
            for x in [x0, (x0 + x1) / 2.0] {
                for y in [STRAP.0 + 0.13, STRAP.1 - 0.13] {
                    spike(&mut out, [x, y, lip(x) - 0.18], [0.0, 0.0, -0.26], 0.085, 6, STUD);
                }
            }
        }
    }
    if fine {
        for i in 0..ACROSS {
            for j in 0..7 {
                stud(&mut out, i, j, color([96, 40, 44]), 0.7);
            }
        }
        (0..SUBS).for_each(|i| bass_bin(&mut out, i));
        // The rail, that keeps the front row off it.
        for y in [0.42f32, 0.82] {
            for i in 0..12 {
                let (x0, x1) = (-12.0 + i as f32 * 2.0, -10.0 + i as f32 * 2.0);
                out.extend(rod([x0, y, RAIL], [x1, y, RAIL], 0.035, color(STEEL)));
            }
        }
        for i in 0..13 {
            let x = -12.0 + i as f32 * 2.0;
            out.extend(rod([x, 0.0, RAIL], [x, 0.82, RAIL], 0.035, color(STEEL)));
        }
        // A tag on a ring, from the collar's middle.
        let z = lip(0.0) - 0.30;
        for i in 0..10 {
            let p = |i: usize| { let (s, c) = (i as f32 / 10.0 * TAU).sin_cos(); [0.20 * s, STRAP.0 - 0.02 + 0.20 * c, z - 0.03] };
            out.extend(rod(p(i), p(i + 1), 0.03, color(STUD)));
        }
        let c = [0.0, STRAP.0 - 0.98, z];
        for i in 0..20 {
            let p = |i: usize, z: f32| { let (s, q) = (i as f32 / 20.0 * TAU).sin_cos(); add(c, [0.86 * s, 0.86 * q, z]) };
            out.push(quad([p(i, 0.0), p(i + 1, 0.0), p(i + 1, 0.10), p(i, 0.10)], sub(p(i, 0.0), c), color(lit(STUD, -0.2))));
        }
        for (r, off, k) in [(0.86, 0.0, 0.0), (0.815, 0.006, -0.55), (0.795, 0.012, 0.0)] {
            round(&mut out, add(c, [0.0, 0.0, -off]), [r, 0.0, 0.0], [0.0, r, 0.0], 20, [0.0, 0.0, -1.0], color(lit(STUD, k)));
        }
        out.push(front(-0.60, c[1] - 0.60, 0.60, c[1] + 0.60, z - 0.02, color([255, 255, 255]).shows(0, ON_TAG, false)));
    }
    // The throat: smaller and darker the further in.
    let rings = [(WALL - 0.9, JAW, 0.0f32, GAPE + 0.3), (WALL + 1.6, 4.5, 0.0, 2.95), (WALL + 3.4, 3.7, 0.0, 2.7), (WALL + 5.0, 2.7, 0.15, 2.35), (WALL + 6.4, 1.7, 0.35, 1.9), (WALL + 7.4, 0.8, 0.7, 1.5)];
    for (i, two) in rings.windows(2).enumerate() {
        let c = |k: f32| mix(THROAT, [42, 2, 6], (i as f32 / 4.0).powf(0.8) + k);
        let ((z0, x0, a0, b0), (z1, x1, a1, b1)) = (two[0], two[1]);
        // On a set there are too few lamps for one to be in there.
        let color = |c: Rgb| if small { color(mix(c, [120, 0, 12], 0.4)).unlit() } else { color(c) };
        for s in [-1.0f32, 1.0] {
            out.push(quad([[s * x0, DECK + a0, z0], [s * x1, DECK + a1, z1], [s * x1, DECK + b1, z1], [s * x0, DECK + b0, z0]], [-s, 0.0, 0.0], color(c(0.05))));
        }
        out.push(quad([[-x0, DECK + b0, z0], [x0, DECK + b0, z0], [x1, DECK + b1, z1], [-x1, DECK + b1, z1]], [0.0, -1.0, 0.0], color(c(0.04))));
        // The roof of it is ridged, each ridge bent back in the middle.
        for r in 0..if small || i > 2 { 0 } else { 4 } {
            let at = |k: f32, u: f32| { let k = k + 0.10 * (1.0 - u * u); [u * lerp(x0, x1, k) * 0.94, DECK + lerp(b0, b1, k) - 0.02, lerp(z0, z1, k)] };
            let k = (r as f32 + 0.25) / 4.0;
            for s in 0..8 {
                let (u, v) = (s as f32 / 4.0 - 1.0, (s + 1) as f32 / 4.0 - 1.0);
                let low = |p: V3| add(p, [0.0, -0.07, 0.0]);
                let (a, b, c0, d) = (at(k, u), at(k, v), at(k + 0.10, v), at(k + 0.10, u));
                out.push(quad([low(a), low(b), low(c0), low(d)], [0.0, -1.0, 0.0], color(lit(c(0.0), 0.16))));
                out.push(quad([low(d), low(c0), c0, d], [0.0, 0.0, 1.0], color(lit(c(0.0), -0.3))));
            }
        }
        out.push(quad([[-x0, DECK + a0 + 0.01, z0], [x0, DECK + a0 + 0.01, z0], [x1, DECK + a1 + 0.01, z1], [-x1, DECK + a1 + 0.01, z1]], [0.0, 1.0, 0.0], color(c(0.1))));
    }
    out.push(front(-0.8, DECK + 0.7, 0.8, DECK + 1.5, WALL + 7.4, color([30, 0, 6])));
    drums(&mut out, fine);
    // The stands: to each side, and all along the back.
    let rows = if small { 0 } else { 6 };
    for r in 0..rows {
        let (d, y) = (r as f32 * 1.5, 1.6 + r as f32 * 1.05);
        let dark = lit([44, 36, 54], -0.06 * r as f32);
        for s in [-1.0f32, 1.0] {
            let x = 15.4 + d;
            out.push(quad([[s * x, y - 1.6, -20.0], [s * x, y - 1.6, 13.0], [s * x, y, 13.0], [s * x, y, -20.0]], [-s, 0.0, 0.0], color(dark)));
            out.push(quad([[s * x, y, -20.0], [s * x, y, 13.0], [s * (x + 1.5), y, 13.0], [s * (x + 1.5), y, -20.0]], [0.0, 1.0, 0.0], color(lit(dark, 0.06))));
        }
        let z = -20.0 - d;
        out.push(quad([[-23.0, y - 1.6, z], [23.0, y - 1.6, z], [23.0, y, z], [-23.0, y, z]], [0.0, 0.0, 1.0], color(dark)));
        out.push(quad([[-23.0, y, z], [23.0, y, z], [23.0, y, z - 1.5], [-23.0, y, z - 1.5]], [0.0, 1.0, 0.0], color(lit(dark, 0.06))));
    }
    out
}

/// One stud of the collar's: column `i` from our left, row `j` from the bottom; `k` of its size.
fn stud(out: &mut Mesh, i: usize, j: usize, mat: Mat, k: f32) {
    let x = (i as f32 - (ACROSS as f32 - 1.0) / 2.0) * EACH;
    let y = (STRAP.0 + STRAP.1) / 2.0 + (j as f32 - 3.0) * EACH;
    let z = lip(x) - 0.18;
    let r = EACH * 0.5 * k;
    let tip = [x, y, z - 0.05];
    let c = [[x - r, y - r, z - 0.005], [x + r, y - r, z - 0.005], [x + r, y + r, z - 0.005], [x - r, y + r, z - 0.005]];
    if mat.lit {
        for n in 0..4 {
            let (a, b) = (c[n], c[(n + 1) % 4]);
            out.push(quad([a, b, tip, tip], add(sub(add(a, b), [2.0 * x, 2.0 * y, 2.0 * z]), [0.0, 0.0, -0.06]), mat));
        }
    } else {
        out.push(front(c[0][0], c[0][1], c[2][0], c[2][1], z - 0.055, mat));
    }
}

/// Who's in the stands, as cards: where each is, which way it faces, and its fur.
fn seats() -> Vec<(V3, f32, Rgb)> {
    let mut out = Vec::new();
    for r in 0..6u32 {
        let (d, y) = (r as f32 * 1.5 + 0.7, 1.6 + r as f32 * 1.05);
        for s in [-1.0f32, 1.0] {
            for i in 0..22u32 {
                let n = r * 100 + i + if s > 0.0 { 50 } else { 0 };
                out.push(([s * (15.4 + d), y, -19.0 + i as f32 * 1.45 + 0.6 * chance(n, 21)], s * FRAC_PI_2, mix([70, 60, 80], [120, 108, 116], chance(n, 22))));
            }
        }
        for i in 0..28u32 {
            let n = r * 100 + i + 1000;
            out.push(([-20.5 + i as f32 * 1.5 + 0.6 * chance(n, 21), y, -20.0 - d], PI, mix([70, 60, 80], [120, 108, 116], chance(n, 22))));
        }
    }
    out
}

/// One of those: a card, ears and arms up.
fn card(out: &mut Mesh, at: V3, facing: f32, c: Rgb, up: f32) {
    let j = Joint::about([0.0; 3], [0.0, facing, 0.0]).then(Joint::moved(add(at, [0.0, up, 0.0])));
    let way = j.v([0.0, 0.0, -1.0]);
    let p = |x: f32, y: f32| j.p([x, y, 0.0]);
    let m = color(c);
    out.push(quad([p(-0.27, 0.0), p(0.27, 0.0), p(0.20, 0.62), p(-0.20, 0.62)], way, m));
    out.push(quad([p(-0.19, 0.66), p(0.19, 0.66), p(0.13, 0.96), p(-0.13, 0.96)], way, m));
    out.push(quad([p(-0.13, 0.62), p(0.13, 0.62), p(0.20, 0.80), p(-0.20, 0.80)], way, m));
    for s in [-1.0f32, 1.0] {
        out.push(quad([p(0.04 * s, 0.94), p(0.13 * s, 1.13), p(0.27 * s, 1.08), p(0.22 * s, 0.90)], way, m));
        out.push(quad([p(0.18 * s, 0.46), p(0.24 * s, 0.56), p(0.40 * s, 1.10), p(0.33 * s, 1.12)], way, m));
    }
}

// --- What comes out of the dark ------------------------------------------------------------------------------------------------------------

/// The paw that comes down in the pit: four round toes and what's behind them, each a loudspeaker lying on its back, and the arm they're on;
/// `y` off the floor, its claws out as far as `claws`.
fn pounce(out: &mut Mesh, at: P, y: f32, tilt: f32, claws: f32, fine: bool) {
    let n = if fine { 18 } else { 8 };
    let up = |z: f32| y + tilt * (z - at.1).max(-1.4);
    let drum = |out: &mut Mesh, x: f32, z: f32, r: f32, tall: f32| {
        let foot = [at.0 + x, up(at.1 + z), at.1 + z];
        out.extend(live::drum(foot, r, tall, n, color(TOLEX), color(TOLEX)));
        for (k, off, c) in [(0.93, 0.02, PIPING), (0.85, 0.04, mix(CLOTH, [255, 255, 255], 0.10)), (0.70, 0.06, CONE), (0.30, 0.08, mix(CLOTH, [255, 255, 255], 0.22))] {
            round(out, add(foot, [0.0, tall + off, 0.0]), [r * k, 0.0, 0.0], [0.0, 0.0, r * k], n, [0.0, 1.0, 0.0], color(c));
        }
    };
    for (x, z, r) in [(-1.18f32, -0.52f32, 0.47f32), (-0.42, -0.98, 0.51), (0.42, -0.98, 0.51), (1.18, -0.52, 0.47)] {
        drum(out, x, z, r, 0.86);
        if claws > 0.05 {
            let at = [at.0 + x, up(at.1 + z) + 0.24, at.1 + z - r + 0.05];
            spike(out, at, [0.0, -0.16 * claws, -0.46 * claws], 0.13, 6, BONE);
        }
    }
    drum(out, 0.0, 0.52, 1.02, 0.98);
    // Its arm: cabinets, end to end, back up onto the stage.
    for i in 0..5 {
        let (z0, z1) = (at.1 + 1.35 + i as f32 * 1.06, at.1 + 1.35 + (i + 1) as f32 * 1.06 - 0.04);
        let lift = up(z0) + 0.16 + 0.55 * i as f32;
        out.extend(slab([at.0 - 0.78, lift, z0], [at.0 + 0.78, lift + 0.86, z1], color(TOLEX)));
        out.push(quad([[at.0 - 0.70, lift + 0.88, z0 + 0.07], [at.0 + 0.70, lift + 0.88, z0 + 0.07], [at.0 + 0.70, lift + 0.88, z1 - 0.07], [at.0 - 0.70, lift + 0.88, z1 - 0.07]], [0.0, 1.0, 0.0], color(CLOTH)));
        for (x, z) in [(-0.36f32, 0.28f32), (0.36, 0.28), (-0.36, 0.76), (0.36, 0.76)] {
            if fine {
                round(out, [at.0 + x, lift + 0.90, z0 + z], [0.20, 0.0, 0.0], [0.0, 0.0, 0.20], 8, [0.0, 1.0, 0.0], color(CONE));
            }
        }
    }
}

/// Its tail: a cable as thick as anybody there, up from behind the back row, with a gold plug on the end of it that flicks.
fn tail(out: &mut Mesh, sway: f32, flick: f32) {
    const N: usize = 22;
    let mut at = [-4.5f32, 0.0, -18.5];
    let (mut a, long) = (0.10f32, 0.50f32);
    let mut run = vec![at];
    for i in 0..N {
        let u = i as f32 / N as f32;
        a += 0.05 - 0.21 * smooth(span(u, 0.15, 0.4)) + 0.42 * smooth(span(u, 0.62, 0.3)) + sway * 0.05 + flick * 0.22 * span(u, 0.55, 0.45);
        at = add(at, [long * a.sin(), long * a.cos(), 0.0]);
        run.push(at);
    }
    let rings: Vec<[V3; 6]> = run.iter().enumerate().map(|(i, p)| {
        let way = norm(sub(run[(i + 1).min(N)], run[i.saturating_sub(1)]));
        let side = norm(cross(way, [0.0, 0.0, 1.0]));
        let r = 0.42 - 0.14 * i as f32 / N as f32;
        std::array::from_fn(|k| { let (s, c) = (k as f32 / 6.0 * TAU).sin_cos(); add(*p, add(mul(side, r * s), [0.0, 0.0, r * c])) })
    }).collect();
    for (i, two) in rings.windows(2).enumerate() {
        for k in 0..6 {
            let l = (k + 1) % 6;
            let mid = sub(add(two[0][k], two[0][l]), add(run[i], run[i]));
            out.push(quad([two[0][k], two[0][l], two[1][l], two[1][k]], mid, color([70, 62, 82]).bent([TAU / 6.0, 0.0])));
        }
    }
    // Its plug: a sleeve, a black ring, and a point.
    let way = norm(sub(run[N], run[N - 1]));
    let p = |k: f32| add(run[N], mul(way, k));
    out.extend(rod(p(-0.1), p(0.55), 0.30, color([30, 28, 34])));
    out.extend(rod(p(0.55), p(1.25), 0.17, color(GOLD)));
    out.extend(rod(p(1.25), p(1.35), 0.175, color(INK)));
    spike(out, p(1.35), mul(way, 0.45), 0.20, 6, GOLD);
}

// --- The show ------------------------------------------------------------------------------------------------------------------------------

/// Letters in studs, five across and seven high, a row a number from the top down.
fn letter(c: char) -> Option<[u8; 7]> {
    Some(match c {
        'A' => [14, 17, 17, 31, 17, 17, 17],
        'B' => [30, 17, 17, 30, 17, 17, 30],
        'C' => [14, 17, 16, 16, 16, 17, 14],
        'D' => [30, 17, 17, 17, 17, 17, 30],
        'E' => [31, 16, 16, 30, 16, 16, 31],
        'F' => [31, 16, 16, 30, 16, 16, 16],
        'G' => [14, 17, 16, 23, 17, 17, 15],
        'H' => [17, 17, 17, 31, 17, 17, 17],
        'I' => [14, 4, 4, 4, 4, 4, 14],
        'J' => [7, 2, 2, 2, 2, 18, 12],
        'K' => [17, 18, 20, 24, 20, 18, 17],
        'L' => [16, 16, 16, 16, 16, 16, 31],
        'M' => [17, 27, 21, 21, 17, 17, 17],
        'N' => [17, 25, 21, 19, 17, 17, 17],
        'O' => [14, 17, 17, 17, 17, 17, 14],
        'P' => [30, 17, 17, 30, 16, 16, 16],
        'Q' => [14, 17, 17, 17, 21, 18, 13],
        'R' => [30, 17, 17, 30, 20, 18, 17],
        'S' => [15, 16, 16, 14, 1, 1, 30],
        'T' => [31, 4, 4, 4, 4, 4, 4],
        'U' => [17, 17, 17, 17, 17, 17, 14],
        'V' => [17, 17, 17, 17, 17, 10, 4],
        'W' => [17, 17, 17, 21, 21, 27, 17],
        'X' => [17, 17, 10, 4, 10, 17, 17],
        'Y' => [17, 17, 10, 4, 4, 4, 4],
        'Z' => [31, 1, 2, 4, 8, 16, 31],
        '0' => [14, 17, 19, 21, 25, 17, 14],
        '1' => [4, 12, 4, 4, 4, 4, 14],
        '2' => [14, 17, 1, 6, 8, 16, 31],
        '3' => [14, 17, 1, 6, 1, 17, 14],
        '4' => [2, 6, 10, 18, 31, 2, 2],
        '5' => [31, 16, 30, 1, 1, 17, 14],
        '6' => [6, 8, 16, 30, 17, 17, 14],
        '7' => [31, 1, 2, 4, 4, 4, 4],
        '8' => [14, 17, 17, 14, 17, 17, 14],
        '9' => [14, 17, 17, 15, 1, 2, 12],
        '\'' => [4, 4, 8, 0, 0, 0, 0],
        '"' => [10, 10, 10, 0, 0, 0, 0],
        '.' => [0, 0, 0, 0, 0, 12, 12],
        ',' => [0, 0, 0, 0, 12, 4, 8],
        '-' => [0, 0, 0, 31, 0, 0, 0],
        '!' => [4, 4, 4, 4, 4, 0, 4],
        '?' => [14, 17, 1, 2, 4, 0, 4],
        '&' => [12, 18, 20, 8, 21, 18, 13],
        '(' => [2, 4, 8, 8, 8, 4, 2],
        ')' => [8, 4, 2, 2, 2, 4, 8],
        '/' => [1, 1, 2, 4, 8, 16, 16],
        ':' => [0, 12, 12, 0, 12, 12, 0],
        '+' => [0, 4, 4, 31, 4, 4, 0],
        '#' => [10, 10, 31, 10, 31, 10, 10],
        '*' => [0, 21, 14, 31, 14, 21, 0],
        '%' => [24, 25, 2, 4, 8, 19, 3],
        '$' => [4, 15, 20, 14, 5, 30, 4],
        '=' => [0, 0, 31, 0, 31, 0, 0],
        '[' => [14, 8, 8, 8, 8, 8, 14],
        ']' => [14, 2, 2, 2, 2, 2, 14],
        '<' => [2, 4, 8, 16, 8, 4, 2],
        '>' => [8, 4, 2, 1, 2, 4, 8],
        '_' => [0, 0, 0, 0, 0, 0, 31],
        ';' => [0, 12, 12, 0, 12, 4, 8],
        '@' => [14, 17, 1, 13, 21, 21, 14],
        '•' => [0, 0, 14, 14, 14, 0, 0],
        '~' => [0, 0, 8, 21, 2, 0, 0],
        '|' => [4; 7],
        '¿' => [4, 0, 4, 8, 16, 17, 14],
        '¡' => [4, 0, 4, 4, 4, 4, 4],
        // Those with something over or under them that there isn't room for.
        'ā' | 'ă' | 'ą' | 'Ā' | 'Ă' | 'Ą' => return letter('A'),
        'ć' | 'č' | 'ċ' | 'Ć' | 'Č' | 'Ċ' => return letter('C'),
        'ď' | 'đ' | 'Ď' | 'Đ' => return letter('D'),
        'ē' | 'ė' | 'ę' | 'ě' | 'Ē' | 'Ė' | 'Ę' | 'Ě' => return letter('E'),
        'ğ' | 'ģ' | 'ġ' | 'Ğ' | 'Ģ' | 'Ġ' => return letter('G'),
        'ī' | 'į' | 'ı' | 'Ī' | 'Į' | 'İ' => return letter('I'),
        'ķ' | 'Ķ' => return letter('K'),
        'ł' | 'ļ' | 'ľ' | 'ĺ' | 'Ł' | 'Ļ' | 'Ľ' | 'Ĺ' => return letter('L'),
        'ń' | 'ň' | 'ņ' | 'Ń' | 'Ň' | 'Ņ' => return letter('N'),
        'ō' | 'ő' | 'Ō' | 'Ő' => return letter('O'),
        'ŕ' | 'ř' | 'Ŕ' | 'Ř' => return letter('R'),
        'ś' | 'š' | 'ş' | 'ș' | 'Ś' | 'Š' | 'Ş' | 'Ș' => return letter('S'),
        'ť' | 'ţ' | 'ț' | 'Ť' | 'Ţ' | 'Ț' => return letter('T'),
        'ū' | 'ů' | 'ű' | 'ų' | 'Ū' | 'Ů' | 'Ű' | 'Ų' => return letter('U'),
        'ź' | 'ž' | 'ż' | 'Ź' | 'Ž' | 'Ż' => return letter('Z'),
        ' ' => [0; 7],
        _ => return None,
    })
}

/// What it's got on, this time: its eyes' colors from the middle out (each: they needn't match), what the wall's lit with in the middle and
/// at the sides, and what's on its whiskers.
#[derive(Clone, Copy, Debug)]
struct Dress {
    eyes: [[Rgb; 5]; 2],
    wall: [Rgb; 2],
    rig: [Rgb; 2],
}

const YELLOW: [Rgb; 5] = [LEMON, AMBER, [246, 138, 28], EMBER, [84, 24, 8]];
const GREEN: [Rgb; 5] = [[236, 255, 150], [150, 226, 60], [70, 180, 58], [22, 128, 70], [4, 48, 34]];
const ICE: [Rgb; 5] = [[226, 252, 255], [120, 214, 255], [56, 150, 240], [30, 92, 200], [10, 26, 78]];
const DRESSES: [Dress; 3] = [
    Dress { eyes: [YELLOW, YELLOW], wall: [EMBER, BLOOD], rig: [EMBER, BLOOD] },
    Dress { eyes: [GREEN, GREEN], wall: [[196, 40, 170], [92, 44, 214]], rig: [[214, 60, 200], [96, 226, 120]] },
    Dress { eyes: [ICE, YELLOW], wall: [[230, 60, 40], [30, 96, 200]], rig: [[90, 190, 255], EMBER] },
];

/// What's been heard lately, and when, in the video's own seconds.
#[derive(Clone, Copy, Debug)]
struct Heard {
    last: f32,
    kicks: Option<u32>,
    kick: f32,
    snap: f32,
    snare: f32,
    fire: f32,
    /// When it woke; when its paw came down, and whether only softly.
    woke: Option<f32>,
    slam: Option<f32>,
    soft: bool,
    /// How loud it's been for the last half second, and for the last few; and how wide its slits are, and where it's looking.
    loud: f32,
    lately: f32,
    slit: f32,
    gaze: P,
    /// How far round they've run, in beats; and Dennis, who doesn't stop.
    run: f32,
    alone: f32,
    /// Whether the song had stopped; and how long the camera's waited behind the drummer for it to go on.
    stopped: bool,
    held: f32,
}

const NEVER: f32 = -99.0;
/// How far round the pit a beat takes them.
const STRIDE: f32 = 0.55;

impl Default for Heard {
    fn default() -> Heard {
        Heard { last: 0.0, kicks: None, kick: NEVER, snap: 0.0, snare: NEVER, fire: NEVER, woke: None, slam: None, soft: false, loud: 0.5, lately: 0.5, slit: 0.12, gaze: (0.0, -0.3), run: 0.0, alone: 0.0, stopped: false, held: 0.0 }
    }
}

/// How everybody there is, at a moment: how gentle the song is and how dead it's stopped, each 0 to 1.
#[derive(Clone, Copy, Debug, Default)]
struct Mood {
    calm: f32,
    still: f32,
}

pub(super) struct Backline {
    small: bool,
    fixed: Mesh,
    /// Its door, its ears, and all the little lamps on it.
    door: Vec<Cab>,
    ears: [Mesh; 2],
    jewels: Vec<(V3, usize, usize)>,
    guitars: [Mesh; 2],
    crowd: Vec<Dancer>,
    seats: Vec<(V3, f32, Rgb)>,
    /// Which of the collar's studs are lit, a column a number and a row a bit; none, if it's in letters no stud has.
    name: Option<Vec<u8>>,
    sheet: Option<Sheet>,
    dress: Dress,
    cuts: Cuts,
    heard: Heard,
    /// Where Dennis was round the pit as the camera got to him.
    from: f32,
}

pub(super) fn new(small: bool) -> Backline {
    Backline::new(small)
}

impl Place for Backline {
    fn begin(&mut self, seed: u32) {
        (self.cuts, self.heard, self.sheet) = (Cuts::new(&ENDS), Heard::default(), None);
        self.dress = DRESSES[[0, 0, 0, 1, 2][(chance(seed, 61) * 5.0) as usize % 5]];
    }

    fn draw(&mut self, s: &mut Stage, camera: &mut Camera, go: &Go) -> f32 {
        let (cue, at, small) = (go.cue, go.at, s.small());
        if at < self.heard.last - 0.5 {
            self.begin(go.seed);
        }
        if self.sheet.is_none() {
            self.write(go);
        }
        if self.cuts.goes(cue.beat, at, 4) {
            self.from = FRAC_PI_2 - 0.72 - self.heard.alone * STRIDE;
            (self.heard.slam, self.heard.held) = (None, 0.0);
        }
        self.listen(go);
        let since = at - self.cuts.began;
        let mood = Mood { calm: 1.0 - smooth(span(self.heard.lately, 0.14, 0.16)), still: go.stopped.map_or(0.0, |s| smooth(span(s, 0.0, 0.25))) };
        let beast = self.beast(go, mood);
        let cam = self.camera(go, small);
        s.ground(HALL);
        let mut moving = Mesh::new();
        let fine = !small;
        // Only what the camera can see of it: from the throat it's all behind us.
        let (behind, dark) = (self.view() == DOWN_THROAT || self.turned(at), self.cuts.shot == BLINK && at - self.heard.fire > 0.9);
        // Nor from straight above, nor from in her face.
        let away = self.view() == INTO_PIT && (since > 1.75 || small) || self.view() == LAST && (since < 1.15 || go.over);
        if fine && !behind && self.cuts.shot != BLINK && !(self.view() == LAST && since < 1.5) {
            // Every kick comes out of these: the cone jumps, and what's in the middle of it further.
            for i in 0..SUBS {
                for (r, off, c) in [(0.64f32, 0.10f32, [34, 29, 42]), (0.26, 0.20, [84, 76, 98])] {
                    let (at, u) = cone(i, 0.03 + off + (0.06 + 0.5 * off) * beast.toes);
                    let r = r * (1.0 + 0.10 * beast.toes);
                    round(&mut moving, at, mul(u, r), [0.0, r, 0.0], 18, [0.0, 0.0, -1.0], color(c));
                }
            }
        }
        if !behind && !away {
            for side in [-1.0f32, 1.0] {
                eye(&mut moving, side, &beast, self.dress.eyes[usize::from(side > 0.0)], fine);
                if self.cuts.shot == BLINK {
                    continue;
                }
                paw_of(&mut moving, side, beast.toes, fine);
                for n in 0..3 {
                    let (p, q) = whisker(side, n, &beast);
                    truss(&mut moving, p, q, fine && camera.on_card());
                }
                let i = usize::from(side > 0.0);
                // An ear turns on its own foot.
                let foot = [side * 5.5, DECK + 11.0, WALL];
                Joint::about(foot, [0.0, side * 0.42 * beast.ears[i], side * -0.12 * beast.ears[i]]).lay(&self.ears[i], 0, &mut moving);
            }
        }
        if self.cuts.shot != BLINK && !(away && self.view() == INTO_PIT) {
            mouth(&mut moving, &self.door, &beast, fine);
        }
        let mut dots = if away { Vec::new() } else { self.lights(go, &beast) };
        let mut mice = Vec::new();
        let lamps = self.lamps(go, &beast, mood, camera.on_card());
        if !dark {
            if !(away && self.view() == INTO_PIT) {
                self.studs(&mut moving, go);
                self.band(&mut mice, &mut moving, &mut dots, go, mood);
            }
            self.pit(&mut mice, &mut moving, &mut dots, go, cam.basis().0, mood);
            self.crowd(&mut mice, &mut moving, &mut dots, go, &cam, &lamps, mood);
        }
        if self.turned(at) {
            self.eyes(&mut dots, at);
        }
        if behind {
            let b = go.beats();
            // Off the beat, as they do.
            let flick = (-(b + 0.5).rem_euclid(2.0) * 2.4).exp() * ((b + 0.5).rem_euclid(2.0) * 9.0).sin();
            tail(&mut moving, (b * 0.35).sin(), flick * (1.0 - mood.still));
        }
        if self.view() == DOWN_THROAT {
            self.signs(&mut moving, go);
        }
        for (i, x) in POTS.into_iter().flat_map(|x| [-x, x]).enumerate() {
            flame(&mut dots, [x, DECK + 0.1, lip(x) + 0.25], at - self.heard.fire, i as u32, 3.8, fine);
        }
        if fine {
            sparks(&mut dots, at - self.heard.fire, 260);
        }
        let shot = Shot {
            cam,
            fixed: &self.fixed,
            moving,
            mice,
            around: [[0.07, 0.06, 0.11], [0.07, 0.06, 0.11], [0.10, 0.09, 0.16], [0.05, 0.04, 0.07], [0.07, 0.06, 0.12], [0.09, 0.08, 0.14]],
            sun: None,
            front: match self.view() {
                BLINK => [0.0; 3],
                INTO_PIT => { let k = 1.0 - 0.60 * smooth(span(since, 0.8, 0.9)); [0.44 * k, 0.36 * k, 0.34 * k] }
                DOWN_THROAT => [0.34, 0.24, 0.26],
                LAST => { let k = self.hall_lit(go); [lerp(0.07, 0.16, k), lerp(0.06, 0.15, k), lerp(0.09, 0.20, k)] }
                RAILSIDE => [0.17, 0.13, 0.24],
                _ => [0.16, 0.15, 0.20],
            },
            floor: None,
            shadow: fine.then_some(([14, 11, 18], &|p: V3| if p[1] > DECK + 0.3 { DECK + 0.02 } else { 0.0 })),
            // (From the throat, what's to show is what's shining in our eyes.)
            beams: match (self.view() == DOWN_THROAT, camera.on_card()) {
                (true, true) => 7,
                (true, false) => 1,
                // (Only its own glow: the fire's would be a fog over all of them.)
                _ if self.cuts.shot == BLINK => 2,
                _ => 12,
            },
            lamps,
            haze: 0.020 * self.hall_lit(go),
            fog: None,
            screens: [self.sheet.as_ref(), None],
            dots,
        };
        camera.film(s, &shot);
        self.shine(s, &shot, go, &beast);
        s.develop();
        if go.over && self.cuts.shot == LAST {
            over(s, since);
        }
        s.corners(0.25);
        // The blink's the picture there's to be nothing over.
        if self.cuts.shot == BLINK { smooth(span(since, 0.2, 0.5)) * (1.0 - smooth(span(since, 3.5, 0.4))) } else { 0.0 }
    }
}

impl Backline {
    fn new(small: bool) -> Backline {
        let (cabs, seats) = (cabinets(), seats());
        let mut fixed = hall(small);
        let mut ears = [Mesh::new(), Mesh::new()];
        let mut door = Vec::new();
        for c in &cabs {
            match c.part {
                Part::Ear(i, _) => cabinet(&mut ears[i], c, !small),
                Part::Door => door.push(*c),
                _ => cabinet(&mut fixed, c, !small),
            }
        }
        for side in [-1.0f32, 1.0] {
            socket(&mut fixed, side, !small);
        }
        if !small {
            for (at, facing, c) in &seats {
                card(&mut fixed, *at, *facing, *c, 0.0);
            }
        }
        let jewels = cabs.iter().filter(|c| c.part == Part::Wall).map(|c| (jewel(c), ((c.x + 10.0) as usize).min(19), (c.y - DECK) as usize)).collect();
        let mut crowd = Vec::new();
        let (across, away) = if small { (14, 3) } else { (26, 21) };
        for j in 0..away {
            for i in 0..across {
                let n = (j * across + i) as u32 + 5000;
                let x = (i as f32 - (across as f32 - 1.0) / 2.0) * 0.98 + (chance(n, 11) - 0.5) * 0.36 + if j % 2 == 1 { 0.49 } else { 0.0 };
                let z = RAIL - 0.55 - j as f32 * 0.88 - 0.30 * chance(n, 12);
                if (x - PIT.0).hypot(z - PIT.1) < RING + LANE + 0.55 {
                    continue;
                }
                let mut d = Dancer::new(n, [x, 0.0, z], PI);
                // What the kick starts gets to them as it would: the front first, and the back most of a beat late.
                d.late = (RAIL - z) * 0.045 + 0.05 * chance(n, 13);
                crowd.push(d);
            }
        }
        Backline { small, fixed, door, ears, jewels, guitars: [guitar(&star(), BLOOD), guitar(&BAT, [238, 232, 224])], crowd, seats, name: None, sheet: None, dress: DRESSES[0], cuts: Cuts::new(&ENDS), heard: Heard::default(), from: 0.0 }
    }

    /// What's heard at this moment, kept.
    fn listen(&mut self, go: &Go) {
        let (cue, at, shot) = (go.cue, go.at, self.cuts.shot);
        let look = self.looking(go);
        let into = at - self.cuts.began;
        let h = &mut self.heard;
        let dt = (at - h.last).clamp(0.0, 0.2);
        // Somebody's just turned it on, and it's been awake for a while.
        if h.woke.is_none() && at > 4.5 {
            h.woke = Some(at - 3.0);
        }
        if h.kicks.is_some_and(|k| k != cue.kicks) {
            h.kick = at;
            if at >= 1.95 && h.woke.is_none() {
                h.woke = Some(at);
                h.fire = at;
            }
            // On the first of the bar: the kick can be a hair before the line the song draws, or after it. And when it's back from the dead.
            let first = if cue.far < 0.6 { cue.beat.is_multiple_of(4) } else { cue.beat % 4 == 3 && cue.far > 0.85 };
            let dark = shot == BLINK && into < 3.55 || shot == LAST || shot == INTO_PIT && into < 1.0;
            if h.woke.is_some() && !dark && (first && at - h.fire > 1.0 || h.stopped) {
                h.fire = at;
            }
            if shot == INTO_PIT && into > 2.4 && h.slam.is_none() {
                h.slam = Some(at);
            }
        }
        // It doesn't wait for ever; and if it's that quiet, not for a kick at all, since it takes its time opening them.
        if h.woke.is_none() && at >= if h.lately < 0.2 { 1.95 } else { 3.4 } {
            h.woke = Some(at);
        }
        if go.stopped.is_some() && shot == DOWN_THROAT && into - h.held < 1.85 {
            h.held += dt;
        }
        if shot == INTO_PIT && into > 3.1 && h.slam.is_none() && go.stopped.is_none() {
            (h.slam, h.soft) = (Some(at), h.lately < 0.22);
        }
        if shot == BLINK && into > 3.75 && at - h.fire > 3.0 && h.loud > 0.2 {
            h.fire = at;
        }
        if cue.snap > h.snap + 0.25 && at - h.snare > 0.40 {
            h.snare = at;
        }
        h.loud += (cue.loud - h.loud) * (1.0 - (-dt / 0.35).exp());
        // A stop isn't a quiet song: what everybody's in the mood for waits.
        if go.stopped.is_none() {
            h.lately += (cue.loud - h.lately) * (1.0 - (-dt / 1.6).exp());
        }
        // Loud, a line; quiet, as wide as they go; and when it's stopped dead, wide at once.
        let want = if go.stopped.is_some() { 0.86 } else { lerp(0.92, 0.10, smooth(span(h.loud, 0.12, 0.42))) };
        h.slit += (want - h.slit) * (1.0 - (-dt / if go.stopped.is_some() { 0.07 } else { 0.18 }).exp());
        let k = 1.0 - (-dt / 0.07).exp();
        h.gaze = (lerp(h.gaze.0, look.0, k), lerp(h.gaze.1, look.1, k));
        let pace = lerp(0.45, 1.0, smooth(span(h.lately, 0.14, 0.16)));
        let beats = dt / go.beat.clamp(0.25, 1.6);
        h.alone += beats;
        h.run += if go.stopped.is_some() { 0.0 } else { beats * pace };
        (h.last, h.kicks, h.snap, h.stopped) = (at, Some(cue.kicks), cue.snap, go.stopped.is_some());
    }

    /// Where the red dot is, that somebody up in the stands has, on the pit's floor.
    fn red(&self, at: f32) -> P {
        // From place to place, and still a moment at each.
        let u = (at - self.cuts.began) * 3.1;
        let place = |i: f32| (chance(i as u32, 401) * 2.6 - 1.3, chance(i as u32, 402) * 2.2 - 1.1);
        let (a, b, k) = (place(u.floor()), place(u.floor() + 1.0), smooth(span(u.fract(), 0.0, 0.45)));
        let wild = 1.0 - smooth(span(at - self.cuts.began, 2.2, 0.15));
        (PIT.0 + lerp(a.0, b.0, k) * wild + 0.04 * (at * 31.0).sin(), PIT.1 + lerp(a.1, b.1, k) * wild + 0.04 * (at * 27.0).cos())
    }

    /// Where it's looking: at whoever's going round in front; at the dot, when there's one; and at us.
    fn looking(&self, go: &Go) -> P {
        match self.cuts.shot {
            BLINK | LAST => (0.0, 0.0),
            INTO_PIT => { let r = self.red(go.at); (r.0 * 0.34, -0.55 + 0.2 * r.1) }
            _ => { let a = self.heard.run * STRIDE; (0.62 * a.sin(), -0.45 - 0.22 * a.cos()) }
        }
    }

    fn beast(&self, go: &Go, mood: Mood) -> Beast {
        let (at, h) = (go.at, &self.heard);
        let since = h.woke.map_or(NEVER, |w| at - w);
        let into = at - self.cuts.began;
        let k = |from: f32, long: f32| smooth(span(since, from, long));
        let bounce = |t: f32| if t <= 0.0 { 0.0 } else { 1.0 - (-t * 6.5).exp() * (t * 15.0).cos() };
        let snare = at - h.snare;
        let kick = (-(at - h.kick).max(0.0) * 9.0).exp();
        let twitch = if snare < 1.0 { (-snare * 12.0).exp() * (snare * 46.0).sin() } else { 0.0 };
        let quiet = smooth(span(h.slit, 0.35, 0.35));
        // The slow one, as they do to whoever they're fond of: down over a second, shut a third of one, and up again.
        let last = self.cuts.shot == LAST && !go.over;
        let blink = match self.cuts.shot {
            BLINK => 1.0 - smooth(span(into, 0.45, 1.0)) + smooth(span(into, 1.80, 0.85)),
            _ if last => 1.0 - smooth(span(into, 2.35, 0.75)),
            _ => 1.0,
        };
        // Its mouth shuts after us, and it's a wall again.
        let shut = if last { smooth(span(into, 1.52, 0.34)) } else { 0.0 };
        // Purring: it's all of it that trembles.
        let purr = mood.calm * 0.10 * (at * 70.0).sin();
        // An ear goes round after each snare, one and then the other.
        let turn = |i: u32| if snare < 1.2 && (go.cue.beat / 2) % 2 == i { span(snare, 0.0, 0.06) * (1.0 - smooth(span(snare, 0.16, 0.30))) } else { 0.0 };
        let gulp = if since > 0.6 { 0.10 * kick * (1.0 - quiet) } else { 0.0 };
        Beast {
            lids: [k(0.0, lerp(0.27, 1.2, mood.calm)) * blink * lerp(1.0, 0.80, mood.calm); 2],
            slit: h.slit,
            gaze: h.gaze,
            mouth: (k(0.10, 0.36) * (1.0 - shut) - gulp).max(0.0),
            whisk: bounce(since - 0.03) * (1.0 - smooth(span(into, 2.7, 0.7)) * if last { 1.0 } else { 0.0 }),
            tongue: k(0.30, 0.40) * (1.0 - if last { smooth(span(into, 1.45, 0.25)) } else { 0.0 }),
            ears: [turn(0) + purr, turn(1) - purr],
            twitch: twitch + purr,
            toes: kick,
            cross: (1.0 - quiet) * 0.9,
        }
    }

    /// What we're looking at: this shot, or what a set has instead.
    fn view(&self) -> usize {
        if self.small && matches!(self.cuts.shot, RAILSIDE | DOWN_THROAT | LAST) { WIDE } else { self.cuts.shot }
    }

    /// Whether we've turned round.
    fn turned(&self, at: f32) -> bool {
        self.cuts.shot == BLINK && at - self.cuts.began > TURN
    }

    /// Where Dennis is round the pit.
    fn dennis(&self) -> f32 {
        self.heard.alone * STRIDE + self.from
    }

    fn camera(&self, go: &Go, small: bool) -> Cam {
        let at = go.at;
        let (k, into) = (self.cuts.along(at), at - self.cuts.began);
        let wide = |back: f32| looks([0.0, 9.0, -25.0 + back], [0.0, 7.6, 14.0], 41.0);
        let kick = (-(at - self.heard.kick).max(0.0) * 9.0).exp() * 0.05;
        match self.view() {
            WAKING | WIDE if small => looks([0.0, 9.0, -14.0], [0.0, 9.6, 14.0], 40.0),
            WAKING => wide(3.0 * k),
            RAILSIDE => {
                // Along what it says, and out into the pit to look up at them all.
                let (a, b) = (smooth(span(k, 0.0, 0.62)), smooth(span(k, 0.55, 0.45)));
                let mid = |p: V3, q: V3, r: V3| add(mul(p, (1.0 - a) * (1.0 - b)), add(mul(q, a * (1.0 - b)), mul(r, b)));
                looks(mid([-6.9, 1.02, 1.5], [-2.7, 1.62, 1.0], [0.7, 1.90 + kick, -3.5]), mid([-4.7, 2.82, 7.4], [0.5, 2.90, 6.2], [0.0, 4.65, 7.0]), lerp(50.0, 62.0, b)).rolled(-0.05 * (1.0 - b))
            }
            INTO_PIT => {
                // Backing away in front of the one who's going the wrong way, and then up to where it sees them from.
                let a = self.dennis();
                let put = |a: f32, y: f32| [PIT.0 + RING * a.sin(), y, PIT.1 + RING * a.cos()];
                let u = if small { 1.0 } else { smooth(span(into, 0.80, 0.90)) };
                let turn = 0.30 - 0.16 * into;
                let shake = self.heard.slam.filter(|_| !self.heard.soft).map_or(0.0, |w| (-(at - w).max(0.0) * 7.0).exp() * 0.14 * ((at - w) * 60.0).sin());
                let above = [PIT.0 + shake, 12.4, PIT.1 + shake];
                let him = put(a, 1.12);
                let low = [him[0] + 0.34, 0.40, him[2] - 1.66];
                let (flat, high) = (u * u, u);
                let eye = [lerp(low[0], above[0], flat), lerp(low[1], above[1], high), lerp(low[2], above[2], flat)];
                let to = [lerp(him[0], PIT.0 + shake, u), lerp(him[1], 0.0, u), lerp(him[2], PIT.1 + shake, u)];
                // The stage is up, from there.
                Cam::up(eye, to, norm([u * turn.sin(), 1.0 - u, u * turn.cos()]), lerp(62.0, 38.0, u), 640, 480)
            }
            DOWN_THROAT => {
                // From behind her for a bar; then past her shoulder, between the teeth, and out over everybody.
                let into = into - self.heard.held;
                let u = smooth(span(into, 1.55, 1.75));
                let z = lerp(19.35 - 0.22 * into, 3.0, u);
                let x = 0.70 * smooth(span(19.0 - z, 0.0, 1.5)) * (1.0 - smooth(span(16.2 - z, 0.0, 2.8)));
                let y = lerp(lerp(5.42, 5.24, smooth(span(19.0 - z, 0.0, 3.0))), 7.0, smooth(span(12.6 - z, 0.0, 9.0)));
                let out = smooth(span(u, 0.35, 0.65));
                looks([x, y, z], [0.8 * out, lerp(4.95 + kick, 1.7, out), lerp(8.0, -8.2, out)], lerp(62.0, 41.0, out))
            }
            BLINK if self.turned(at) => looks([0.0, 9.6, 9.0], [0.0, 1.2, -9.0], 58.0),
            BLINK => looks([EYE.0 - 0.25, EYE.1 - 0.35, SOCKET - 7.4 + 0.25 * into], [EYE.0 - 0.25, EYE.1 - 0.12, SOCKET], 40.0),
            LAST => {
                // In her face; and then backward out of there, before it shuts, as far as we were to begin with.
                let u = if go.over { 0.0 } else { smooth(span(into, 1.05, 2.0)) };
                let eye = [lerp(0.10, 0.0, u), lerp(5.42, 9.0, smooth(span(u, 0.12, 0.88))), lerp(15.62 - 0.05 * into.min(4.0), -25.0, u)];
                let to = [0.0, lerp(5.38, 7.6, smooth(span(u, 0.05, 0.6))), lerp(16.9, 14.0, u)];
                looks(eye, to, lerp(35.0, 41.0, smooth(span(u, 0.0, 0.30))))
            }
            _ => wide(0.0),
        }
    }

    /// The studs that are lit: from the first letter to the last, as we go by.
    fn studs(&self, out: &mut Mesh, go: &Go) {
        if self.cuts.shot == WAKING {
            return;
        }
        let at = go.at;
        if self.small {
            // On a set it's a line, that jumps with the kick.
            let (n, c) = (6, mix(LEATHER, AMBER, 0.35 + 0.65 * go.cue.kick));
            for i in 0..n {
                let (x0, x1) = (lerp(-COLLAR, COLLAR, i as f32 / n as f32), lerp(-COLLAR, COLLAR, (i + 1) as f32 / n as f32));
                out.push(quad([[x0, 2.5, lip(x0) - 0.3], [x1, 2.5, lip(x1) - 0.3], [x1, 3.2, lip(x1) - 0.3], [x0, 3.2, lip(x0) - 0.3]], [0.0, 0.0, -1.0], color(c).unlit()));
            }
            return;
        }
        let front = if self.cuts.shot == RAILSIDE { (at - self.cuts.began - 0.15) / 2.3 } else { 9.0 };
        let Some(name) = &self.name else {
            // Cut out of the leather, and lit from behind.
            for i in 0..16usize {
                let (x0, x1) = (lerp(-7.8, 7.8, i as f32 / 16.0), lerp(-7.8, 7.8, (i + 1) as f32 / 16.0));
                if i as f32 / 16.0 < front {
                    let r = [ON_STRAP[0] + i as u16 * 64, ON_STRAP[1], 64, ON_STRAP[3]];
                    let mid = (STRAP.0 + STRAP.1) / 2.0;
                    let mut f = quad([[x0, mid - 0.40, lip(x0) - 0.26], [x1, mid - 0.40, lip(x1) - 0.26], [x1, mid + 0.40, lip(x1) - 0.26], [x0, mid + 0.40, lip(x0) - 0.26]], [0.0, 0.0, -1.0], color([255, 255, 255]).unlit().shows(0, r, false));
                    f.id = 0;
                    out.push(f);
                }
            }
            return;
        };
        let n = name.len();
        // Too long for it, it goes round.
        let from = if n > ACROSS { ((at.max(0.0) * 14.0) as usize) % (n + 24) } else { 0 };
        let pad = ACROSS.saturating_sub(n) / 2;
        for i in 0..ACROSS {
            let col = if n > ACROSS { (i + from) % (n + 24) } else if i >= pad { i - pad } else { continue };
            let Some(bits) = name.get(col) else { continue };
            // White as it comes on, for as long as a flashbulb.
            let age = front - i as f32 / ACROSS as f32;
            if age < 0.0 {
                continue;
            }
            let c = mix([255, 252, 226], AMBER, span(age, 0.0, 0.10));
            for j in 0..7 {
                if bits & (1 << j) != 0 {
                    stud(out, i, j, color(c).unlit(), 0.92);
                }
            }
        }
    }

    /// What's written in there: over the teeth, for whoever's going out; or on the cases it all came in.
    fn signs(&self, out: &mut Mesh, go: &Go) {
        let away = [0.0, 0.0, 1.0];
        let sheet = |r: [u16; 4]| color([255, 255, 255]).shows(0, r, false);
        if go.chance(62) < 0.6 {
            out.push(quad([[1.5, 6.08, 13.9], [-1.5, 6.08, 13.9], [-1.5, 6.08 + 0.375, 13.9], [1.5, 6.08 + 0.375, 13.9]], away, sheet(ON_SIGN).unlit()));
            return;
        }
        // (Two high, on one with nothing on it that's behind her drums, and between the cymbals' stands.)
        for x in [-2.42f32, 2.42] {
            out.extend(slab([x - 0.66, DECK + 0.02, 14.0], [x + 0.66, DECK + 0.60, 14.6], color([40, 38, 46])));
        }
        for (i, (x, y)) in [(2.42f32, 0.62f32), (2.42, 1.24), (-2.42, 0.62), (-2.42, 1.24)].into_iter().enumerate() {
            let (y, z) = (DECK + 0.02 + y, 14.6);
            out.extend(slab([x - 0.66, y, z - 0.6], [x + 0.66, y + 0.58, z], color([40, 38, 46])));
            for e in [-0.66f32, 0.60] {
                out.extend(slab([x + e, y, z - 0.02], [x + e + 0.06, y + 0.58, z + 0.03], color(STUD)));
            }
            out.push(quad([[x + 0.52, y + 0.16, z + 0.02], [x - 0.52, y + 0.16, z + 0.02], [x - 0.52, y + 0.42, z + 0.02], [x + 0.52, y + 0.42, z + 0.02]], away, sheet(ON_CASES[i]).unlit()));
        }
    }

    fn band(&self, mice: &mut Vec<Mouse>, out: &mut Mesh, dots: &mut Vec<Dot>, go: &Go, mood: Mood) {
        let (cue, b, t) = (go.cue, go.beats(), go.clock());
        const BIG: f32 = 1.3;
        let near = matches!(self.view(), RAILSIDE | LAST | DOWN_THROAT);
        // Each with its ears for hair: half as big again as anybody's, and a moment behind its head.
        let mut on = |mut m: Mouse, late: &Squeak, big: f32| {
            m.pose.scale *= big;
            let lag = (m.pose.nod - late.nod + (m.pose.bend - late.bend) * 0.8) * if m.detail == Detail::Face { 1.0 } else { 2.2 };
            m.pose.ears = 0.0;
            let r = rig(&m.pose);
            ears(out, &r.head, lag, m.fur, 1000 + mice.len() as u16, if m.detail == Detail::Face { 36 } else if near { 16 } else { 10 });
            if near && m.props.contains(&Prop::Waistcoat) {
                for s in [-1.0f32, 1.0] {
                    for (x, y, z) in [(0.17f32, 0.60f32, -0.135f32), (0.21, 0.54, -0.150), (0.24, 0.47, -0.165), (0.10, 0.63, 0.13), (0.17, 0.60, 0.13), (0.10, 0.42, 0.24), (0.04, 0.50, 0.235)] {
                        dots.push(Dot { at: r.body.p([x * s, y, z]), r: 0.016 * m.pose.scale, c: [226, 230, 240] });
                    }
                }
            }
            if near {
                // A cuff on each wrist, black, with a round of studs.
                let (k, fine) = (m.pose.scale, m.detail == Detail::Face);
                for (hand, fore) in r.hands {
                    let (a, b) = (add(hand, mul(fore, -0.115 * k)), add(hand, mul(fore, -0.030 * k)));
                    let u = norm(cross(fore, [0.12, 0.98, 0.16]));
                    let v = cross(u, fore);
                    let n = if fine { 18 } else { 8 };
                    let p = |i: usize, at: V3, r: f32| { let (s, c) = (i as f32 / n as f32 * TAU).sin_cos(); add(at, add(mul(u, s * r * k), mul(v, c * r * k))) };
                    for i in 0..n {
                        let out_ = sub(add(p(i, a, 0.1), p(i + 1, a, 0.1)), add(a, a));
                        out.push(quad([p(i, a, 0.060), p(i + 1, a, 0.060), p(i + 1, b, 0.050), p(i, b, 0.050)], out_, color([44, 38, 50])));
                    }
                    let mid = mul(add(a, b), 0.5);
                    for i in 0..8 {
                        dots.push(Dot { at: p(i * n / 8, mid, 0.060), r: 0.013 * k, c: [226, 230, 240] });
                    }
                }
            }
            let q = m.pose;
            mice.push(m);
            (mice.len() - 1, q, r)
        };
        let alive = 1.0 - mood.still;
        // Who sings, at the tongue's tip: down with a kick, and back for the long ones.
        let nan = Dancer { at: [0.0, DECK + 0.10, lip(0.0) + 1.15], facing: 0.0, fur: FUR, scale: 1.0, late: 0.0, heart: lerp(1.0, 0.4, mood.calm) * alive, blink: 3.0, props: vec![Prop::Mic, Prop::Waistcoat] };
        let pose = |b: f32| {
            let mut m = nan.moved(Move::Bob, b, t, Detail::Hero);
            let back = smooth(span(b.rem_euclid(8.0), 5.8, 0.5)) * (1.0 - smooth(span(b.rem_euclid(8.0), 7.5, 0.4))) * alive;
            (m.pose.bend, m.pose.nod) = (m.pose.bend * 0.5 + 0.20 * (1.0 - back) - 0.38 * back, m.pose.nod + 0.40 * back);
            m.pose.legs = [Leg { swing: 0.42, splay: 0.20, knee: 0.5, tap: 0.0 }, Leg { swing: -0.30, splay: 0.24, knee: 0.15, tap: 0.0 }];
            let up = paw([0.42, 0.86 + 0.08 * back, -0.12], [1.0, -0.2, 0.2], Grip::Call);
            paws::arms_of(&mut m.pose, [up.toward(paws::REST, mood.still), paws::MIC.up([0.0, 0.02 * back, 0.0])]);
            m
        };
        let mut m = pose(b);
        m.pose.jaw = (cue.bands.iter().skip(5).take(6).sum::<f32>() / 6.0 * 2.4).clamp(0.0, 1.0) * alive;
        on(m, &pose(b - 0.13).pose, BIG);
        // The two with guitars: a star's and a bat's. They bang their heads together, and put their necks up for the last beat of each eight.
        let mut hung = Vec::new();
        for (i, (x, z, fur, facing)) in [(-4.3f32, 8.2f32, [142, 98, 66], 0.24f32), (4.3, 8.2, [160, 152, 148], -0.24)].into_iter().enumerate() {
            let d = Dancer { at: [x, DECK, z], facing, fur, scale: 1.0, late: 0.0, heart: lerp(1.15, 0.35, mood.calm) * alive, blink: 1.0 + i as f32, props: vec![Prop::Waistcoat] };
            let pose = |b: f32| {
                let mut m = d.moved(Move::Stand, b, t, Detail::Hero);
                let far = b.rem_euclid(1.0);
                let strum = if (far * 2.0).fract() < 0.5 { smooth(span((far * 2.0).fract(), 0.0, 0.4)) } else { 1.0 - smooth(span((far * 2.0).fract(), 0.5, 0.45)) } * alive;
                let fret = 0.07 * ((b * 2.0).floor() * 2.4).sin() * alive;
                paws::arms_of(&mut m.pose, [paw([0.50 - fret, 0.60 - fret * 0.36, -0.29], DOWNISH, FIST), paw([-0.02, lerp(0.54, 0.36, strum), -0.41], [1.0, -0.4, 0.3], FIST)]);
                m.pose.legs = [Leg { swing: 0.30, splay: 0.34, knee: 0.42, tap: 0.0 }, Leg { swing: -0.05, splay: 0.36, knee: 0.18, tap: 0.0 }];
                // On the beat, both of them, from the waist and then the neck: not so far down that what they play's on the floor.
                let down = fall(b) * d.heart;
                (m.pose.bend, m.pose.nod, m.pose.squash) = (0.10 + 0.40 * down, 0.70 * down - 0.08, 1.0 - 0.07 * down);
                m
            };
            let (n, _, r) = on(pose(b), &pose(b - 0.13).pose, BIG);
            hung.push((i, n, r.body));
        }
        let pose = |b: f32| {
            let mut m = walt([7.9, DECK, 9.8], -0.20).moved(Move::Stand, b, t, Detail::Hero);
            m.props = vec![Prop::Bass, Prop::Waistcoat];
            paws::arms_of(&mut m.pose, [paws::NECK, paws::PLUCK_A.toward(paws::PLUCK_B, (b.rem_euclid(1.0) * 2.0).fract() * alive)]);
            m
        };
        on(pose(b), &pose(b).pose, 1.15);
        // And who's on the drums.
        let close = self.view() == LAST;
        let pose = |b: f32| {
            let mut m = drummer([0.0, DECK + 0.30 + CRATE, KIT + 1.3], 0.0).moved(Move::Stand, b, t, if close { Detail::Face } else { Detail::Hero });
            if close {
                // Her face is most of the picture, so it stays in it: down a little with each beat, and less in a fast song.
                let k = (go.beat / 0.42).clamp(0.35, 1.0) * alive;
                let down = fall(b);
                (m.pose.nod, m.pose.bend, m.pose.squash) = (0.13 * down * k - 0.02, 0.09 * down * k, 1.0 - 0.06 * down * k);
                m.pose.tilt = 0.08 * (b * PI / 2.0).sin() * k;
            } else {
                let down = fall(b) * alive * lerp(1.0, 0.4, mood.calm);
                (m.pose.nod, m.pose.bend, m.pose.squash) = (0.55 * down - 0.05, 0.05 + 0.20 * down, 1.0 - 0.08 * down);
            }
            m.pose.twist = 0.12 * (b * PI).sin() * alive;
            m
        };
        let mut m = pose(b);
        let (arms, lifts) = hands(go, close);
        paws::arms_of(&mut m.pose, arms);
        if close {
            // Hard at it: her eyes are half shut, and she's smiling for one reason only.
            if go.over {
                let k = smooth(span(go.at - self.cuts.began, 1.0, 0.5));
                m.props.extend((k > 0.1).then_some(Prop::Smile));
                m.props.push(Prop::Cheeks((k * 80.0) as u8));
                m.props.push(Prop::Lids(lerp(22.0, 40.0, k) as u8));
                (m.pose.nod, m.pose.tilt) = (lerp(m.pose.nod, 0.08, k), lerp(m.pose.tilt, 0.10, k));
            } else {
                m.props.push(Prop::Lids((24.0 + 14.0 * cue.snap) as u8));
            }
        }
        let (.., r) = on(m, &pose(b - 0.13).pose, 1.15);
        for (i, n, body) in hung {
            body.lay(&self.guitars[i], 3000 + n as u16, out);
        }
        for ((side, lift), (hand, _)) in [1.0f32, -1.0].into_iter().zip(lifts).zip(r.hands) {
            // Down, a stick's flat over its drum; up, it leans back and out, clear of her ears.
            let way = norm([lerp(-0.10, 0.62, lift) * side, lerp(-0.16, 0.86, lift), lerp(-1.0, 0.10, lift)]);
            out.extend(rod(sub(hand, mul(way, 0.06)), add(hand, mul(way, 0.34)), 0.011, color([230, 196, 136])));
            out.extend(blob(add(hand, mul(way, 0.355)), [0.017, 0.017, 0.017], 8, [246, 222, 170]));
        }
        // Her cymbals, that swing when they're hit.
        let since = b.rem_euclid(4.0) * go.beat;
        for (i, (x, y, z, r)) in [(-1.18f32, 1.86f32, 0.35f32, 0.40f32), (1.14, 1.92, 0.35, 0.42), (-1.72, 1.40, 0.90, 0.34), (1.74, 1.52, 0.95, 0.38)].into_iter().enumerate() {
            let c = [x, DECK + 0.30 + y, KIT + z];
            let a = 0.40 * (-since * 2.6).exp() * (since * 19.0 + i as f32).sin() * alive;
            let (s, k) = (a + 0.16 * x.signum()).sin_cos();
            let n = if self.small { 8 } else { 14 };
            round(out, c, [r * k, r * s, 0.0], [0.0, r * 0.28, r * 0.96], n, [0.0, 1.0, -0.4], color([232, 190, 84]));
            round(out, add(c, [0.0, -0.012, 0.0]), [r * k, r * s, 0.0], [0.0, r * 0.28, r * 0.96], n, [0.0, -1.0, 0.4], color([150, 112, 48]));
            out.extend(rod([x, DECK + 0.30, KIT + z + 0.05], c, 0.014, color(STUD)));
        }
    }

    /// Where somebody in the pit is, and which way they're facing: `n` of the ones who go round as everybody does.
    fn runner(&self, n: u32) -> (V3, f32) {
        let lane = if n.is_multiple_of(2) { -LANE } else { LANE };
        let a = (n / 2) as f32 / 18.0 * TAU + (n % 2) as f32 * 0.17 + 0.07 * chance(n, 41) - self.heard.run * STRIDE;
        let r = RING + lane + 0.12 * (chance(n, 42) - 0.5);
        ([PIT.0 + r * a.sin(), 0.0, PIT.1 + r * a.cos()], a + FRAC_PI_2)
    }

    /// `p`, out of the way of a camera at `eye` that's in there with Dennis: to the outside of the line from it to him, or the inside.
    fn aside(&self, p: V3, eye: V3, outside: bool) -> V3 {
        const ROOM: f32 = 0.86;
        let low = self.low(eye);
        if low <= 0.0 {
            return p;
        }
        let a = self.dennis();
        let him = [PIT.0 + RING * a.sin(), 0.0, PIT.1 + RING * a.cos()];
        let line = sub(him, [eye[0], 0.0, eye[2]]);
        let long = live::length(line).max(0.1);
        let way = mul(line, 1.0 / long);
        // Outward's the side of it that the pit's middle isn't on.
        let mut out = [way[2], 0.0, -way[0]];
        if dot(out, sub(him, [PIT.0, 0.0, PIT.1])) < 0.0 {
            out = mul(out, -1.0);
        }
        let out = if outside { out } else { mul(out, -1.0) };
        let from = sub(p, [eye[0], 0.0, eye[2]]);
        let (along, off) = (dot(from, way), dot(from, out));
        // (Whoever's well over on the other side is in nobody's way.)
        let near = smooth(span(along, -1.6, 0.9)) * (1.0 - smooth(span(along, long - 0.75, 0.55))) * smooth(span(off, -1.3, 0.5));
        add(p, mul(out, (ROOM - off).max(0.0) * near * low))
    }

    /// How far down among them a camera at `eye` is: 1 on the floor of the pit, 0 once it's over their heads, or in any other shot.
    fn low(&self, eye: V3) -> f32 {
        if self.cuts.shot == INTO_PIT { 1.0 - smooth(span(eye[1], 1.5, 0.9)) } else { 0.0 }
    }

    /// Those who stand round the pit, further back where the camera is: `p`, one of them.
    fn back(&self, p: V3, eye: V3) -> V3 {
        let (x, z) = (p[0] - PIT.0, p[2] - PIT.1);
        let (ex, ez) = (eye[0] - PIT.0, eye[2] - PIT.1);
        let turn = (x.atan2(z) - ex.atan2(ez) + PI).rem_euclid(TAU) - PI;
        let k = (ex.hypot(ez) + 0.95 - RING - LANE - 0.55).max(0.0) * (1.0 - smooth(span(turn.abs(), 0.40, 0.45))) * self.low(eye);
        let r = x.hypot(z).max(0.1);
        add(p, [x / r * k, 0.0, z / r * k])
    }

    /// How high somebody's thrown by the paw coming down, `far` from it, 0 to 1.
    fn leap(&self, at: f32, far: f32) -> f32 {
        let Some(w) = self.heard.slam.filter(|_| !self.heard.soft) else { return 0.0 };
        let u = (at - w - 0.05 - far * 0.045) / 0.62;
        if (0.0..1.0).contains(&u) { 4.0 * u * (1.0 - u) } else { 0.0 }
    }

    /// The pit: everybody round one way, and Dennis the other. And what comes down in the middle of it.
    fn pit(&self, mice: &mut Vec<Mouse>, out: &mut Mesh, dots: &mut Vec<Dot>, go: &Go, eye: V3, mood: Mood) {
        let (at, t) = (go.at, go.clock());
        let mine = self.dennis();
        // (From in its mouth the stage is in the way of them; and from the back of the hall they're some of the crowd.)
        let some = !(self.view() == DOWN_THROAT && eye[2] > 12.2 || self.afar(eye));
        for n in 0..if some { 36u32 } else { 0 } {
            let (p, facing) = self.runner(n);
            // They make room for the camera, that's in there with them.
            let p = self.aside(p, eye, !n.is_multiple_of(2));
            let d = Dancer::new(7000 + n, p, 0.0);
            // Some of them go by the lens.
            let near = matches!(self.cuts.shot, INTO_PIT | RAILSIDE) && live::length(sub(p, eye)) < 4.2 && eye[1] < 4.0;
            let mut m = running(&d, self.heard.run * 2.0 + chance(n, 43), t, if near { Detail::Hero } else if self.cuts.shot == RAILSIDE { Detail::Chorus } else { Detail::Front }, mood);
            m.pose.facing = facing;
            // A hand out for him as he goes by.
            let a = (p[0] - PIT.0).atan2(p[2] - PIT.1);
            let gap = (a - mine + PI).rem_euclid(TAU) - PI;
            let reach = 1.0 - smooth(span(gap.abs(), 0.10, 0.22));
            if reach > 0.0 && mood.still < 0.5 {
                let side = usize::from(n.is_multiple_of(2));
                let (h, pole) = m.pose.arms[side];
                let k = if side == 0 { 1.0 } else { -1.0 };
                m.pose.arms[side] = (add(mul(h, 1.0 - reach), mul([0.34 * k, 0.16, -0.08], reach)), pole);
                m.pose.grips[side] = Grip::Open;
            }
            if mood.still > 0.0 {
                // It's stopped: they all look at the stage.
                let turn = (PI - facing + PI).rem_euclid(TAU) - PI;
                m.pose.facing += turn * mood.still;
                m.pose.nod = 0.34 * mood.still;
            }
            let up = self.leap(at, 2.6);
            if up > 0.0 {
                m.pose.hop += 1.0 * up;
                (m.pose.squash, m.pose.ears) = (1.0 + 0.16 * up, -1.0 + up);
                paws::arms_of(&mut m.pose, paws::both(paws::UP_OPEN));
            }
            mice.push(m);
        }
        if self.view() == DOWN_THROAT {
            // He's got up there, somehow, and he's coming back.
            if let Some(u) = self.dive(go, mood) {
                let (k, at) = (u.min(1.0), diver(u));
                let mut m = dennis(at, 0.0).moved(Move::Stand, self.heard.alone, t, Detail::Hero);
                (m.pose.tip, m.pose.ears, m.pose.jaw) = (-FRAC_PI_2 * smooth(span(k, 0.0, 0.55)), 0.6, 1.0);
                m.pose.squash = 1.0 + 0.08 * span(k, 0.0, 0.3) * (1.0 - span(u, 1.0, 0.04));
                m.pose.legs = [Leg { swing: -0.25, splay: 0.62, knee: 0.1, tap: 0.6 }, Leg { swing: -0.25, splay: 0.62, knee: 0.1, tap: 0.6 }];
                paws::arms_of(&mut m.pose, paws::both(paw([0.54, 0.84, 0.02], [0.3, -1.0, 0.4], Grip::Open)));
                mice.push(m);
            }
        }
        let d = dennis([PIT.0 + RING * mine.sin(), 0.0, PIT.1 + RING * mine.cos()], 0.0);
        let mut m = running(&d, self.heard.alone * 2.0, t, Detail::Hero, Mood::default());
        m.pose.facing = mine - FRAC_PI_2;
        m.pose.jaw = 0.5;
        // Both his out, and back off each one he slaps: they come by three to a beat.
        let slap = ((self.heard.alone + self.heard.run) * STRIDE / TAU * 18.0 * TAU).sin();
        let hand = |k: f32| paw([0.56, 0.74 + 0.03 * k, -0.14 + 0.10 * k], [0.0, -1.0, 0.4], Grip::Palm([0.0, 0.0, -1.0]));
        paws::arms_of(&mut m.pose, [hand(slap), hand(-slap)]);
        m.pose.hop += 1.1 * self.leap(at, 2.6);
        if self.view() != DOWN_THROAT {
            mice.push(m);
        }
        // The slit in the light on the floor: what's lit by an eye looks like one.
        let (w, long) = (lerp(0.20, 1.45, self.heard.slit), 2.45f32);
        let r = if self.cuts.shot == INTO_PIT { self.red(at) } else { (self.heard.gaze.0 * 1.6, PIT.1) };
        let x = PIT.0 + (r.0 - PIT.0) * 0.55;
        for i in 0..12 {
            let row = |i: usize| { let k = i as f32 / 6.0 - 1.0; (k * long + PIT.1, w * (1.0 - k * k)) };
            let ((z0, w0), (z1, w1)) = (row(i), row(i + 1));
            out.push(quad([[x - w0, 0.022, z0], [x + w0, 0.022, z0], [x + w1, 0.022, z1], [x - w1, 0.022, z1]], [0.0, 1.0, 0.0], color([24, 14, 10])));
        }
        if self.cuts.shot != INTO_PIT {
            return;
        }
        let into = at - self.cuts.began;
        let since = self.heard.slam.map_or(NEVER, |w| at - w);
        // The dot, on the floor; and in a while on the back of what's on top of it.
        let top = 1.10;
        if into > 1.3 && !(0.03..0.72).contains(&since) {
            let y = if since > 0.0 { top } else { 0.05 };
            dots.push(Dot { at: [r.0, y, r.1], r: 0.13, c: [255, 26, 30] });
            dots.push(Dot { at: [r.0, y + 0.01, r.1], r: 0.06, c: [255, 180, 170] });
        }
        if into > 1.75 {
            // It gets ready up there, out of the way, and it's down in three pictures.
            let ready = smooth(span(into, 1.75, 0.35));
            let wait = (r.0 * 0.6 + 0.16 * (at * 21.0).sin(), PIT.1 + lerp(7.5, 3.95, ready));
            // (Or if it's that kind of a song, it's put there.)
            let k = if self.heard.soft { smooth(span(since, 0.0, 0.6)) } else { span(since, 0.0, 0.085) };
            let aim = (r.0, r.1 + 0.62);
            let peek = smooth(span(since, 0.95, 0.30));
            let y = lerp(3.4, 0.0, k * k) + 0.10 * (since * 30.0).sin() * (-since.max(0.0) * 9.0).exp() * if since > 0.085 { 1.0 } else { 0.0 };
            pounce(out, (lerp(wait.0, aim.0, k), lerp(wait.1, aim.1, k)), y.max(0.0) + 0.03, -0.34 * peek, if since > 0.0 { 1.0 - smooth(span(since, 0.35, 0.3)) } else { 0.0 }, true);
        }
        // And what it knocks up off the floor.
        if (0.03..0.75).contains(&since) && !self.heard.soft {
            let u = (since - 0.03) / 0.72;
            for i in 0..26u32 {
                let a = (i as f32 + chance(i, 71)) / 26.0 * TAU;
                let far = 1.5 + (1.0 - (1.0 - u).powi(2)) * (1.0 + 0.7 * chance(i, 72));
                let size = 0.34 * (0.6 + 0.6 * chance(i, 73)) * (u * 6.0).min(1.0) * (1.0 - u);
                if size > 0.02 {
                    out.extend(blob([r.0 + far * a.sin(), 0.18 + 0.5 * u * chance(i, 74), r.1 + 0.4 + far * a.cos()], [size; 3], 6, [214, 176, 118]));
                }
            }
        }
    }

    /// Everybody else: from above, all there; and otherwise as flat as they are at that size, each in the light there is where it stands.
    #[allow(clippy::too_many_arguments)]
    fn crowd(&self, mice: &mut Vec<Mouse>, out: &mut Mesh, dots: &mut Vec<Dot>, go: &Go, cam: &Cam, lamps: &[Spot], mood: Mood) {
        let (at, b, t) = (go.at, go.beats(), go.clock());
        let shot = self.view();
        let (eye, ..) = cam.basis();
        if shot == INTO_PIT {
            for (n, d) in self.crowd.iter().enumerate() {
                let far = (d.at[0] - PIT.0).hypot(d.at[2] - PIT.1);
                if far > 6.4 {
                    continue;
                }
                let move_ = [Move::Fists, Move::Bang, Move::Pogo, Move::Fists][(chance(n as u32, 23 + b as u32 / 16) * 4.0) as usize % 4];
                // While we're down there with them, some of them are by the lens.
                let fine = if eye[1] < 4.0 && live::length(sub(d.at, eye)) < 7.0 { Detail::Chorus } else { Detail::Crowd };
                let mut m = d.moved(if mood.still > 0.5 { Move::Stand } else if mood.calm > 0.5 { Move::Sway } else { move_ }, b, t, fine);
                m.pose.at = self.back(m.pose.at, eye);
                m.pose.hop += 0.9 * self.leap(at, far);
                mice.push(m);
            }
            return;
        }
        let mut all = pms_draw::solid::Lamps::default();
        lamps.iter().take(pms_draw::solid::SPOTS).for_each(|l| all.add(*l));
        if shot == RAILSIDE {
            // The front rows, between us and what's written: their ears and their fists along the foot of the picture.
            for (n, d) in self.crowd.iter().enumerate() {
                let off = live::length(sub(d.at, [eye[0], 0.0, eye[2]]));
                if d.at[2] < eye[2] + 0.9 || off > 8.0 {
                    continue;
                }
                let kind = [Move::Fists, Move::Fists, Move::Pogo, Move::Bang][(chance(n as u32, 24) * 4.0) as usize % 4];
                let mut m = d.moved(if mood.still > 0.5 { Move::Stand } else if mood.calm > 0.5 { Move::Sway } else { kind }, b, t, if off < 3.4 { Detail::Hero } else { Detail::Chorus });
                if kind != Move::Pogo && mood.calm < 0.5 && mood.still < 0.5 && chance(n as u32, 25) < 0.5 {
                    m.pose.grips = [Grip::Call; 2];
                }
                mice.push(m);
            }
            return;
        }
        let whole = (1u32 << all.n.min(31)) - 1;
        let faced = shot == DOWN_THROAT || self.turned(at);
        let us = if faced { [0.0, 0.5, 0.86] } else { [0.0, 0.5, -0.86] };
        let far = -5.4;
        // What there is of light anywhere, that's blue.
        let least = if shot == WAKING || shot == LAST { [0.045, 0.055, 0.15] } else { [0.045, 0.042, 0.06] };
        let (wide, _) = cam.size();
        // They all step back, for somebody coming down on them: in a neat oval, and at the last moment.
        let clear = self.dive(go, mood).map_or(0.0, |u| smooth(span(u, 0.62, 0.30)));
        let round: Vec<Dancer> = if self.afar(eye) { (0..36).map(|n| Dancer::new(7000 + n, self.runner(n).0, 0.0)).collect() } else { Vec::new() };
        for (n, d) in self.crowd.iter().chain(&round).enumerate() {
            let (dx, dz) = ((d.at[0] - LANDING.0) / OVAL.0, (d.at[2] - LANDING.1) / OVAL.1);
            let r = dx.hypot(dz);
            let stepped;
            let d = if clear > 0.0 && r < 2.0 {
                let k = lerp(1.0, (1.0 + 0.5 * r) / r.max(0.05), clear);
                stepped = Dancer { at: [LANDING.0 + dx * OVAL.0 * k, 0.0, LANDING.1 + dz * OVAL.1 * k], ..d.clone() };
                &stepped
            } else {
                d
            };
            // (From in there the stage is in the way of whoever's near it.)
            if !faced && d.at[2] < far || eye[2] > 12.2 && d.at[2] > -5.0 && faced {
                continue;
            }
            let head = add(d.at, [0.0, 1.0, 0.0]);
            let [x, y, _] = cam.screen(head);
            let off = cam.to(head)[2];
            if off < 0.4 || (x - wide / 2.0).abs() > wide / 2.0 + 700.0 / off || y < -500.0 / off || y > 480.0 + 700.0 / off {
                continue;
            }
            // Those he comes down among are all there: a few rows round where the light is.
            if shot == DOWN_THROAT && mood.calm < 0.5 && d.at[2] > LANDING.1 - 2.7 && d.at[2] < LANDING.1 + 3.0 && (d.at[0] - LANDING.0).abs() < 4.1 {
                let kind = if clear > 0.0 && r < 2.0 { Move::Fists } else { [Move::Fists, Move::Bang, Move::Pogo, Move::Fists][(chance(n as u32, 23 + b as u32 / 16) * 4.0) as usize % 4] };
                mice.push(d.moved(if mood.still > 0.5 { Move::Stand } else if mood.calm > 0.5 { Move::Sway } else { kind }, b, t, Detail::Crowd));
                continue;
            }
            let of = |way: V3, more: f32, c: Rgb| { let l = all.light(head, way, whole); std::array::from_fn(|i| (f32::from(c[i]) * ((l[i] * more).min(1.25) + least[i])).min(255.0) as u8) };
            let tone = of(us, 1.0, d.fur);
            // (From the back of the hall a line of light round each of them all would be gravel: there it's on the front rows, and hardly on the rest.)
            let line = if shot == DOWN_THROAT { 1.0 } else if faced { 2.6 } else { lerp(0.75, 2.6, span(d.at[2], -11.0, 12.0)) };
            let edge = of([0.0, 0.45, 0.9 * -us[2].signum()], line, mix(d.fur, [255, 255, 255], 0.35 + 0.1 * line));
            if let Some(at) = fan(out, d, n as u32, b, tone, edge, faced, off < 19.0, 4000 + n as u16, mood) {
                let lick = 0.02 * (t * 23.0 + n as f32).sin();
                for (up, r, c) in [(0.050, 0.032, AMBER), (0.074, 0.026, AMBER), (0.096, 0.019, AMBER), (0.114, 0.012, AMBER), (0.050, 0.019, [255, 248, 206])] {
                    dots.push(Dot { at: [at[0] + lick * up * 6.0, at[1] + up, at[2]], r, c });
                }
            }
        }
    }

    /// Whether we're as far off as the back of the hall, where who's in the pit is a thumb high.
    fn afar(&self, eye: V3) -> bool {
        !self.small && matches!(self.view(), WAKING | LAST) && eye[2] < -14.0
    }

    /// Where whoever's diving off the stage comes down; and how far through it is, 0 at the lip and 1 on the floor, if there's one.
    fn dive(&self, go: &Go, mood: Mood) -> Option<f32> {
        if self.view() != DOWN_THROAT || mood.calm > 0.5 || self.heard.held > 0.0 {
            return None;
        }
        // Down on a beat.
        let (beat, into) = (go.beat.clamp(0.25, 1.6), go.at - self.cuts.began);
        let u = (into - (3.15 / beat).round() * beat) / 0.95 + 1.0;
        (u > 0.0).then_some(u)
    }

    /// What it sees when it's dark: everybody's eyes, and theirs shut too, and open again. One's a moment behind.
    fn eyes(&self, out: &mut Vec<Dot>, at: f32) {
        let i = at - self.cuts.began - TURN;
        // There's light, and they're only eyes.
        if at - self.heard.fire < 0.9 {
            return;
        }
        let c = [255, 244, 214];
        let mut pair = |p: V3, facing: f32, k: f32, late: f32| {
            let open = 1.0 - smooth(span(i, 0.26 + late, 0.12)) + smooth(span(i, 0.74 + late, 0.12));
            let j = Joint::about([0.0; 3], [0.0, facing, 0.0]).then(Joint::moved(p));
            if open > 0.05 {
                for s in [-1.0f32, 1.0] {
                    out.push(Dot { at: j.p([0.088 * s * k, 0.86 * k, -0.24]), r: 0.055 * k * open, c });
                }
            }
        };
        for (n, d) in self.crowd.iter().enumerate() {
            pair(d.at, d.facing, d.scale, 0.12 * chance(n as u32, 91));
        }
        for (n, (p, facing, _)) in self.seats.iter().enumerate() {
            pair(*p, *facing, 1.15, 0.12 * chance(n as u32, 92));
        }
        for n in 0..36 {
            pair(self.runner(n).0, PI, 1.0, 0.12 * chance(n, 93));
        }
        let a = self.dennis();
        pair([PIT.0 + RING * a.sin(), 0.12, PIT.1 + RING * a.cos()], PI, 1.25, 0.42);
    }

    /// The points of light: every amplifier's, by the song's bands from the bottom up; and the lamps on its whiskers.
    fn lights(&self, go: &Go, b: &Beast) -> Vec<Dot> {
        let mut out = Vec::new();
        if self.view() == DOWN_THROAT {
            // The lamps out there that are on them.
            for (x, r) in [(-9.6f32, 0.42f32), (9.6, 0.42), (0.0, 0.42), (-17.0, 0.34), (17.0, 0.34)] {
                out.push(Dot { at: [x, 15.5, -19.0], r, c: [255, 250, 238] });
            }
        }
        if matches!(self.view(), BLINK | DOWN_THROAT) {
            return out;
        }
        for (at, i, j) in &self.jewels {
            let k = go.cue.bands.get(*i).copied().unwrap_or(0.0);
            let on = span(k * 11.0, *j as f32, 1.0) * if b.lids[0] > 0.0 { 1.0 } else { 0.8 };
            out.push(Dot { at: *at, r: 0.055 + 0.03 * on, c: mix([74, 12, 20], [255, 72, 66], on) });
        }
        let on = b.whisk.clamp(0.0, 1.0);
        let swap = (go.cue.beat / 4) as usize;
        for side in [-1.0f32, 1.0] {
            for n in 0..3 {
                let (p, q) = whisker(side, n, b);
                for i in 0..8usize {
                    let k = (i as f32 + 0.6) / 8.0;
                    // A run of light goes out along each on the beat.
                    let run = (1.0 - (go.cue.far * 1.5 - k).abs() * 4.0).clamp(0.0, 1.0);
                    let c = self.dress.rig[(i + n + swap) % 2];
                    out.push(Dot { at: add(add(p, mul(sub(q, p), k)), [0.0, 0.0, -0.30]), r: 0.085 + 0.035 * run, c: mix([46, 40, 52], mix(c, [255, 255, 255], 0.55 * run), on) });
                }
            }
        }
        out
    }

    /// How far the light's gone over from her own lamps, in her face, to the hall's: all the way but for the last shot's start.
    fn hall_lit(&self, go: &Go) -> f32 {
        match (self.view() == LAST, go.over) {
            (true, true) => 0.0,
            (true, false) => smooth(span(go.at - self.cuts.began, 1.0, 0.65)),
            _ => 1.0,
        }
    }

    fn lamps(&self, go: &Go, b: &Beast, mood: Mood, card: bool) -> Vec<Spot> {
        let (cue, at) = (go.cue, go.at);
        // What throbs with the kick is most of the picture, so in a fast song it's every other one.
        let fast = go.beat < 0.36;
        let beat = if fast && !cue.beat.is_multiple_of(2) { 0.0 } else { cue.kick };
        // And what comes between them is less.
        let (bass, snap) = if fast { (0.25 + 0.25 * cue.bands[1], 1.6) } else { (cue.bands[1], 5.0) };
        let into = at - self.cuts.began;
        let mut out = Vec::new();
        let awake = b.lids[0].max(b.lids[1]).min(1.0);
        let burn = { let f = (at - self.heard.fire) * 30.0; if (0.0..22.0).contains(&f) { span(f, 0.0, 2.0) * (1.0 - span(f, 6.0, 16.0)) } else { 0.0 } };
        let [left, right] = self.dress.eyes.map(|e| e[1]);
        if self.cuts.shot == BLINK {
            // All there is is what it gives itself.
            for (side, c) in [(1.0f32, right), (-1.0, left)] {
                out.push(lamp([side * (EYE.0 - 0.2), EYE.1 - 0.1, SOCKET - 1.5], [side * EYE.0, EYE.1, SOCKET], c, 1.5 * awake, 86.0, 5.2));
            }
            // And then what it breathes: brightest on whoever's nearest, with the hall's dark still behind them.
            if burn > 0.0 {
                for x in [-5.0f32, 5.0] {
                    let l = lamp([x, DECK + 1.8, 5.6], [x * 0.5, 0.0, -6.0], [255, 178, 104], 5.0 * burn, 84.0, 30.0);
                    out.push(Spot { fall: 0.05, ..l });
                }
                out.push(lamp([0.0, 13.0, -22.0], [0.0, 0.0, 0.0], [110, 70, 230], 2.4 * burn, 50.0, 40.0));
            }
            return out;
        }
        // (With four lamps to light it by there's no going over by degrees: hers, and then the hall's.)
        let hall = if card { self.hall_lit(go) } else { self.hall_lit(go).floor() };
        let mut hers = Vec::new();
        if hall < 1.0 {
            // On her face from the fire's side, and red round the edge of her from down there. It hardly throbs: she's most of the picture.
            let k = 1.0 - hall;
            hers.push(lamp([1.0, 6.5, 14.7], [0.0, 5.4, 16.7], [255, 240, 226], (0.86 + 0.12 * beat) * k, 40.0, 7.0));
            hers.push(lamp([-1.6, 5.9, 18.2], [0.0, 5.5, 16.9], [255, 36, 44], 2.0 * k, 44.0, 7.0));
            hers.push(lamp([1.5, 6.6, 19.0], [0.0, 5.5, 16.9], right, 0.8 * k, 40.0, 7.0));
            hers.push(lamp([0.0, DECK + 1.8, WALL - 2.4], [0.0, DECK + 1.2, WALL + 6.0], BLOOD, (1.5 + 2.6 * bass) * k, 70.0, 14.0));
            if hall <= 0.0 {
                return hers;
            }
        }
        if self.view() == DOWN_THROAT {
            let inside = [
                lamp([0.0, 5.0, 18.6], [0.0, 6.0, WALL - 1.0], [255, 132, 96], 1.5 + 0.7 * beat, 60.0, 9.0),
                lamp([0.0, DECK + 1.8, WALL - 2.4], [0.0, DECK + 1.2, WALL + 6.0], BLOOD, 0.9 + 1.8 * bass, 70.0, 14.0),
            ];
            if !card {
                // The four the processor has: the lamp in the middle, the two in there, and the fire or what's on everybody.
                out.push(lamp([0.0, 15.5, -19.0], [0.0, DECK + 0.7, 6.8], [255, 236, 214], 6.0, 3.6, 60.0));
                out.extend(inside);
                out.push(if burn > 0.05 { lamp([0.0, DECK + 5.0, 6.0], [0.0, 0.0, -6.0], [255, 168, 80], 7.0 * burn, 78.0, 40.0) } else { lamp([0.0, 11.0, 5.0], [0.0, 3.0, -14.0], self.dress.wall[1], 6.0 + 3.0 * beat, 70.0, 46.0) });
            }
            // What's coming at them from out there; what's on their faces, down there; and what's on the backs of the teeth.
            for (i, x) in [-9.6f32, 9.6, 0.0, -17.0, 17.0].into_iter().enumerate() {
                let a = go.beats() * PI / 8.0 + i as f32 * 2.1;
                let to = [[x * 0.42, DECK + 0.8, 8.0], [x * 0.42, DECK + 0.8, 8.0], [0.0, DECK + 0.7, 6.8], [4.0 * a.sin(), DECK, 9.0], [-4.0 * a.sin(), DECK, 9.0]][i];
                let c = if i < 3 { [255, 236, 214] } else { self.dress.rig[(i + (cue.beat / 4) as usize) % 2] };
                // The one in the middle goes with whoever's in the air.
                let (to, k, wide) = match self.dive(go, mood) {
                    Some(u) if i == 2 => (sub(diver(u), [0.0, 0.0, 0.6 * u.min(1.0)]), 19.0, 5.4),
                    _ => (to, if i < 3 { 6.0 } else { 5.0 }, 3.6),
                };
                out.push(lamp([x, 15.5, -19.0], to, c, k, wide, 60.0));
            }
            for (side, c) in [(-1.0f32, left), (1.0, right)] {
                out.push(lamp([side * EYE.0, EYE.1, SOCKET - 0.2], [PIT.0 + b.gaze.0 * 3.0 + side * 0.7, 0.0, PIT.1], c, 7.5 * awake, 7.5, 34.0));
            }
            out.push(lamp([0.0, 9.5, 7.0], [0.0, 1.0, -9.0], mix([255, 150, 84], self.dress.wall[0], 0.4), 3.8 + 2.4 * beat, 64.0, 27.0));
            out.push(lamp([0.0, 12.0, 0.0], [0.0, 6.0, -26.0], self.dress.wall[1], 5.0 + 4.0 * beat, 60.0, 50.0));
            out.push(lamp([0.0, DECK + 5.0, 6.0], [0.0, 0.0, -6.0], [255, 168, 80], 7.0 * burn, 78.0, 40.0));
            out.extend(inside);
            for x in [-9.0f32, 9.0] {
                out.push(lamp([x, 13.0, -22.0], [x * 0.6, 0.0, 0.0], [130, 84, 220], 2.2 + 1.4 * beat, 40.0, 44.0));
            }
            return out;
        }
        let since = self.heard.woke.map_or(NEVER, |w| at - w);
        let hot = smooth(span(since, 0.0, 0.3)) * if self.cuts.shot == LAST { 1.0 - smooth(span(into, 2.35, 0.75)) } else { 1.0 };
        let to = if self.cuts.shot == INTO_PIT { [PIT.0, 0.0, PIT.1] } else { [PIT.0 + b.gaze.0 * 3.0, 0.0, PIT.1 + 0.4 - 2.0 * (b.gaze.1 + 0.45)] };
        for (side, c) in [(-1.0f32, left), (1.0, right)] {
            out.push(lamp([side * EYE.0, EYE.1, SOCKET - 0.2], add(to, [side * 0.7, 0.0, 0.0]), c, 7.5 * awake, 7.5, 34.0));
        }
        if self.cuts.shot == INTO_PIT {
            out.push(lamp([PIT.0, 13.0, PIT.1 + 5.0], [PIT.0, 0.0, PIT.1], mix(left, right, 0.5), 3.2 * awake, 13.5, 30.0));
        }
        if !card {
            // The processor lights the place with the first four: one up the whole of the wall, and the fire, or what's on the ears.
            let blue = [64, 84, 190];
            let k = 3.0 * (1.0 - 0.45 * mood.calm) * (0.75 + 0.6 * beat);
            out.push(lamp([0.0, DECK - 0.4, 2.5], [0.0, DECK + 6.0, WALL], mix(blue, self.dress.wall[1], hot), lerp(2.4, k, hot), 66.0, 25.0));
            let within = self.view() == LAST && into < 3.0;
            out.push(if within { lamp([0.0, DECK + 1.8, WALL - 2.4], [0.0, DECK + 1.2, WALL + 6.0], BLOOD, b.mouth * (2.2 + 2.6 * bass), 70.0, 14.0) } else if burn > 0.05 { lamp([0.0, DECK + 3.0, 3.6], [0.0, DECK + 4.0, WALL], [255, 176, 84], 5.0 * burn, 84.0, 30.0) } else { lamp([0.0, 27.0, 2.0], [0.0, DECK + 12.0, WALL], mix(blue, [132, 84, 240], hot), lerp(1.0, 2.6, hot), 50.0, 30.0) });
        }
        // From the stage's front edge, up the wall: blue and hardly there, and then fire's own colors; and its ears in what's left of the night.
        let blue = [64, 84, 190];
        let calm = 1.0 - 0.45 * mood.calm;
        for (x, y, c, k) in [(0.0f32, 3.6f32, self.dress.wall[0], 2.5f32), (-8.0, 4.2, self.dress.wall[1], 3.3), (8.0, 4.2, self.dress.wall[1], 3.3)] {
            out.push(lamp([x * 0.9, DECK + 0.2, 9.4], [x * 0.95, DECK + y, WALL], mix(blue, c, hot), lerp(5.2, k * calm * (0.75 + 0.6 * beat), hot), 54.0, 17.0));
        }
        for side in [-1.0f32, 1.0] {
            out.push(lamp([side * 15.0, 21.0, 2.0], [side * 6.0, DECK + 10.5, WALL - 1.0], mix(blue, [132, 84, 240], hot), lerp(0.8, 2.3, hot), 40.0, 28.0));
        }
        let swap = (cue.beat / 4) as usize;
        for side in [-1.0f32, 1.0] {
            for i in 0..3usize {
                let (p, q) = whisker(side, i, b);
                let p = add(p, mul(sub(q, p), 0.94));
                let a = go.beats() * PI / 8.0 + i as f32 * 1.3;
                let to = [side * (3.0 + 5.0 * i as f32 + 4.0 * a.sin()), 0.0, -9.0 + 5.0 * a.cos()];
                out.push(lamp(p, to, self.dress.rig[(i + swap) % 2], 3.4 * calm * b.whisk.clamp(0.0, 1.0), 4.5, 40.0));
            }
        }
        out.push(lamp([0.0, DECK + 1.8, WALL - 2.4], [0.0, DECK + 1.2, WALL + 6.0], BLOOD, b.mouth * (2.0 + 2.6 * bass), 70.0, 14.0));
        let snare = at - self.heard.snare;
        let flash = if since > 0.0 { (-snare.max(0.0) * 11.0).exp() * hot } else { 0.0 };
        for x in [-6.0f32, 6.0] {
            out.push(lamp([x, DECK + 14.0, WALL + 2.4], [x * 0.7, 2.0, -12.0], [236, 240, 255], snap * flash, 34.0, 46.0));
            // On the band, from out front, and warm.
            if self.cuts.shot != INTO_PIT {
                out.push(lamp([x * 1.6, 17.0, -12.0], [x * 0.62, DECK + 0.8, 8.0], [255, 226, 196], lerp(1.8, 6.5, hot), 10.0, 46.0));
            }
        }
        if self.cuts.shot != INTO_PIT {
            // On whoever sings; and, along the rail, on what's hung under there too.
            let (to, wide) = if self.cuts.shot == RAILSIDE { (2.8, 7.0) } else { (DECK + 0.7, 5.0) };
            out.push(lamp([0.0, 15.0, -14.0], [0.0, to, 6.6], [255, 236, 214], lerp(3.0, 6.5, hot), wide, 46.0));
            if self.cuts.shot == RAILSIDE {
                // And low along the front, on what the kick comes out of.
                let l = lamp([-1.0, 2.6, -7.0], [-1.0, 0.8, 5.6], mix([110, 74, 220], self.dress.wall[1], 0.35), 3.0 + 2.2 * beat, 62.0, 24.0);
                out.push(Spot { fall: 0.02, ..l });
            }
        } else if into < 1.75 {
            // One for the band, and one that's on nobody but Dennis, from over the camera.
            out.push(lamp([0.0, 17.0, -12.0], [0.0, DECK + 0.8, 8.0], [255, 226, 196], 6.5 * hot, 16.0, 46.0));
            let a = self.dennis();
            let him = [PIT.0 + RING * a.sin(), 0.6, PIT.1 + RING * a.cos()];
            out.push(lamp(add(him, [1.3, 2.4, -3.0]), him, [255, 232, 200], 1.5 * (1.0 - smooth(span(into, 1.0, 0.7))), 11.0, 9.0));
        }
        for x in [-5.0f32, 5.0] {
            out.push(lamp([x, DECK + 2.6, 6.6], [x * 0.5, DECK + 4.0, WALL], [255, 176, 84], 4.0 * burn, 82.0, 24.0));
        }
        out.push(lamp([0.0, DECK + 5.0, 6.0], [0.0, 0.0, -4.0], [255, 168, 80], 5.5 * burn, 78.0, 30.0));
        // (Behind us, while we're still in her face.)
        // (Along the front there's one more than there's room for by now, so these are one.)
        let backs: &[(f32, f32)] = if !hers.is_empty() { &[] } else if self.cuts.shot == RAILSIDE { &[(0.0, 1.5)] } else { &[(-7.0, 1.0), (7.0, 1.0)] };
        for &(x, k) in backs {
            out.push(lamp([x, 13.0, -22.0], [x * 0.75, 0.0, 0.0], [130, 84, 220], k * lerp(3.0, 1.8 + 1.8 * beat, hot), 42.0, 44.0));
        }
        for l in &mut out {
            l.rgb = l.rgb.map(|v| v * hall);
        }
        // Hers first while they're most of it: there's one that only sees the first few.
        if hall < 0.5 { out.splice(0..0, hers); } else { out.extend(hers); }
        // Those that are out needn't take a lit one's place: there's room for so many, and the first dozen are those whose beams show.
        let mut n = 0;
        out.retain(|l| {
            n += 1;
            n <= 12 || l.rgb.iter().any(|v| *v > 0.004)
        });
        out
    }

    /// What blooms.
    fn shine(&self, s: &mut Stage, shot: &Shot, go: &Go, b: &Beast) {
        let into = go.at - self.cuts.began;
        let close = self.cuts.shot == BLINK;
        if !self.turned(go.at) && self.view() != DOWN_THROAT && self.cuts.shot != INTO_PIT || self.cuts.shot == INTO_PIT && into < 1.0 {
            for (i, side) in [-1.0f32, 1.0].into_iter().enumerate() {
                let open = b.lids[i].min(1.0);
                let c = self.dress.eyes[i][1];
                if let Some((p, m)) = live::onto(&shot.cam, s, [side * EYE.0, EYE.1, SOCKET]) {
                    if close {
                        // Its upper lid's shadow on it: two of it, one deeper than the other, and dark enough that what's black under it stays black.
                        let shade = mix(self.dress.eyes[i][3], INK, 0.66);
                        for deep in [0.17f32, 0.38] {
                            let at = |x: f32, y: f32| live::onto(&shot.cam, s, [side * EYE.0 - side * x, EYE.1 + y, SOCKET + 0.34]).map(|(p, _)| p);
                            let edges = |n: usize| { let x = lerp(-0.93, 0.93, n as f32 / 24.0) * ROUND; let (hi, lo) = (lid(x, 1.0, b.lids[i], b.cross), lid(x, -1.0, b.lids[i], b.cross)); (x, hi + 0.03, lo.max(hi - deep * (1.0 - (x / ROUND).powi(4)))) };
                            let run: Option<Vec<P>> = (0..=24).map(|n| { let (x, hi, _) = edges(n); at(x, hi) }).chain((0..=24).rev().map(|n| { let (x, _, lo) = edges(n); at(x, lo) })).collect();
                            if let Some(run) = run && open > 0.03 {
                                s.fill(&Path::of(run), &Map::ID, Paint::Flat(shade).much(0.22));
                            }
                        }
                        // Round it and not over it, so that what's black in it stays black.
                        for k in 0..10 {
                            let (sn, cs) = (k as f32 / 10.0 * TAU).sin_cos();
                            s.glow.spot((p.0 + sn * m * 2.5, p.1 + cs * m * 2.3 * (0.35 + 0.65 * open)), m * 1.3, light(c, 0.13 * open));
                        }
                    } else {
                        s.glow.spot(p, m * 4.6, light(c, 0.20 * open));
                    }
                }
            }
        }
        let f = (go.at - self.heard.fire) * 30.0;
        if (0.0..20.0).contains(&f) {
            let k = span(f, 0.0, 2.0) * (1.0 - span(f, 8.0, 11.0));
            for x in POTS.into_iter().flat_map(|x| [-x, x]) {
                if let Some((p, m)) = live::onto(&shot.cam, s, [x, DECK + 1.8, lip(x)]) {
                    s.glow.spot(p, (m * 3.2).min(260.0), light(EMBER, 0.55 * k));
                }
            }
        }
        if self.cuts.shot == INTO_PIT && into > 1.3 {
            let since = self.heard.slam.map_or(NEVER, |w| go.at - w);
            if !(0.03..0.72).contains(&since) {
                let r = self.red(go.at);
                if let Some((p, m)) = live::onto(&shot.cam, s, [r.0, if since > 0.0 { 1.1 } else { 0.05 }, r.1]) {
                    s.glow.spot(p, m * 0.55, light([255, 20, 24], 0.95));
                }
            }
        }
        // It's shut, and there's a fire in there.
        if self.cuts.shot == LAST && !go.over && into > 1.9 {
            let k = smooth(span(into, 2.7, 0.3)) * (0.16 + 0.84 * go.cue.kick);
            for (x, y) in (0..9).map(|i| (lerp(-JAW, JAW, i as f32 / 8.0), GAPE)).chain([(-JAW, 1.5), (-JAW, 0.4), (JAW, 1.5), (JAW, 0.4)]) {
                if let Some((p, m)) = live::onto(&shot.cam, s, [x, DECK + y, WALL - 1.4]) {
                    s.glow.spot(p, m * 1.3, light(EMBER, 0.95 * k));
                }
            }
        }
    }

    /// What's painted and what's written, once for a song.
    fn write(&mut self, go: &Go) {
        let (title, artist) = (clean(go.title), clean(go.artist));
        // (With nothing to say who it is, it's the channel's.)
        let who = if artist.is_empty() { &title } else { &artist };
        let title = if title.is_empty() { &artist } else { &title };
        self.name = if can_set(title) && !title.is_empty() {
            let text: Vec<char> = title.chars().take(90).map(fold).collect();
            let known: Option<Vec<[u8; 7]>> = text.iter().map(|c| letter(*c)).collect();
            known.map(|l| {
                let mut run: Vec<u8> = l.iter().flat_map(|rows| (0..6u32).map(|x| if x == 5 { 0 } else { rows.iter().enumerate().fold(0u8, |b, (y, r)| b | ((r >> (4 - x)) & 1) << (6 - y)) })).collect();
                run.pop();
                run
            })
        } else {
            // No name, or one in letters there's no type for: it's lit all the same, in stripes.
            Some((0..ACROSS - 8).map(|i| (0..7).fold(0u8, |b, j| b | u8::from((i + j) % 8 < 4) << j)).collect())
        };
        let mut s = Stage::new(SHEET.0, SHEET.1);
        let k = 1.0 / s.k;
        s.ground(INK);
        let rect = |r: [u16; 4]| r.map(|v| f32::from(v) * k);
        // Its irises: fibers in toward the middle, and a dark edge.
        for (on, [core, mid, warm, rim, dark]) in ON_IRIS.into_iter().zip(self.dress.eyes) {
            let [x, y, w, h] = rect(on);
            let (c, r) = ((x + w / 2.0, y + h / 2.0), w / 2.0);
            s.fill(&Path::rect(x, y, w, h), &Map::ID, Paint::Round(c, r, &[(0.0, mix(core, [255, 255, 255], 0.3)), (0.26, core), (0.56, mid), (0.80, warm), (0.91, rim), (0.955, mix(rim, dark, 0.6)), (1.0, dark)]));
            // The dark ones in from its edge, and the light ones out from its middle over them, each a hair that's thickest a third of the way.
            const HAIRS: u32 = 420;
            for i in 0..HAIRS {
                let c1 = |w: u32| chance(i, 300 + w);
                let a = (i as f32 + c1(0)) / HAIRS as f32 * TAU * 2.0;
                let dark_one = i < HAIRS / 2;
                let (from, to) = if dark_one { (r * 0.96, r * (0.42 + 0.34 * c1(1))) } else { (r * (0.16 + 0.12 * c1(1)), r * (0.52 + 0.36 * c1(2))) };
                let (sn, cs) = a.sin_cos();
                let half = r * (0.004 + 0.008 * c1(3));
                let mid = lerp(from, to, 0.33);
                let bend = half * 1.5 * (c1(6) - 0.5);
                let run = vec![(c.0 + sn * from, c.1 + cs * from), (c.0 + sn * mid + cs * (half + bend), c.1 + cs * mid - sn * (half + bend)), (c.0 + sn * to, c.1 + cs * to), (c.0 + sn * mid - cs * (half - bend), c.1 + cs * mid + sn * (half - bend))];
                s.fill(&Path::of(run), &Map::ID, Paint::Flat(if dark_one { mix(rim, dark, 0.22 * c1(4)) } else { mix(core, [255, 255, 255], 0.25) }).much(0.28 + 0.40 * c1(5)));
            }
            // And who it's looking at: all of them, along the foot of it, very small, their ears up.
            let crowd = mix(rim, dark, 0.45);
            let mut all = Path::default();
            for i in 0..12u32 {
                let u = (i as f32 + 0.5) / 12.0 * 2.0 - 1.0;
                let size = r * (0.046 + 0.010 * chance(i, 330)) * (1.0 - 0.40 * u * u);
                let at = (c.0 + u * r * 0.82, c.1 + r * (0.64 - 0.27 * u * u + 0.03 * chance(i, 331)));
                all = all.and(Path::circle(at, size)).and(Path::rect(at.0 - size * 1.1, at.1 + size * 0.8, size * 2.2, size * 1.6));
                for e in [-1.0f32, 1.0] {
                    all = all.and(Path::circle((at.0 + e * size * 0.98, at.1 - size * 1.05), size * 0.74));
                }
                if chance(i, 332) < 0.5 {
                    all = all.and(Path::rect(at.0 + size * 1.75, at.1 - size * 2.9, size * 0.42, size * 4.6));
                }
            }
            s.fill(&all, &Map::ID, Paint::Flat(crowd).much(0.80));
            // What they're standing in, under them.
            let edge = |k: f32| (c.0 + (k * 2.0 - 1.0) * r * 0.86, c.1 + r * (0.71 - 0.27 * (k * 2.0 - 1.0).powi(2)));
            let mut run: Vec<P> = (0..=20).map(|i| edge(i as f32 / 20.0)).collect();
            run.extend((0..=20).map(|i| { let (sn, cs) = lerp(1.10, -1.10, i as f32 / 20.0).sin_cos(); (c.0 + sn * r * 0.97, c.1 + cs * r * 0.97) }));
            s.fill(&Path::of(run), &Map::ID, Paint::Flat(crowd).much(0.80));
        }
        // The tag: whose show it is, cut into steel.
        let [x, y, w, h] = rect(ON_TAG);
        s.fill(&Path::rect(x, y, w, h), &Map::ID, STUD);
        if !can_set(who) || who.is_empty() {
            s.fill(&logo().all, &put(x + w * 0.14, y + h * 0.28, w * 0.33, 0.0), [58, 54, 66]);
        }
        let who = if can_set(who) { who.as_str() } else { "" };
        let mut lines = live::split(who, 12, 3);
        // What's left of a very long one is as many words as go on the last line, or as many letters of one.
        if let Some(last) = lines.last_mut() {
            let mut kept = String::new();
            for word in last.split_whitespace() {
                if !kept.is_empty() && kept.chars().count() + word.chars().count() > 15 {
                    break;
                }
                kept.push_str(if kept.is_empty() { "" } else { " " });
                kept.push_str(word);
            }
            *last = kept.chars().take(18).collect();
        }
        // Each line as wide as there's room for, one close under another.
        let most = h * 0.80 / lines.len().max(1) as f32;
        let lines: Vec<_> = lines.iter().map(|text| { let text = text.to_uppercase(); let l = word(cast_for(&text, go.mark.cast), &text, 0.03); let cap = (most * 0.80).min(h * 0.34).min(w * 0.96 / l.wide.max(0.1)); (l, cap) }).collect();
        let mut top = y + (h * 0.88 - lines.iter().map(|(_, cap)| cap * 1.24).sum::<f32>()) / 2.0;
        for (l, cap) in &lines {
            let at = (x + w / 2.0, top + cap * 0.12);
            s.say(l, (at.0 + 1.2, at.1 + 1.4), *cap, Set::Middle, [246, 248, 255]);
            s.say(l, at, *cap, Set::Middle, [40, 36, 48]);
            top += cap * 1.24;
        }
        // The drum's skin.
        let [x, y, w, h] = rect(ON_SKIN);
        s.fill(&Path::rect(x, y, w, h), &Map::ID, go.mark.paper);
        s.fill(&logo().all, &put(x + w * 0.12, y + h * 0.26, w * 0.34, 0.0), go.mark.ink);
        let line = |s: &mut Stage, r: [u16; 4], ground: Rgb, text: &str, cast, c: Rgb, high: f32, loose: f32| {
            let [x, y, w, h] = rect(r);
            s.fill(&Path::rect(x, y, w, h), &Map::ID, ground);
            let l = word(cast, text, loose);
            let cap = (h * high).min(w * 0.93 / l.wide.max(0.1));
            s.say(&l, (x + w / 2.0, y + (h - cap) / 2.0), cap, Set::Middle, c);
        };
        // The maker's plate; the sign; the cases; and a name that no stud's got the letters for.
        line(&mut s, ON_PLATE, GOLD, who, cast_for(who, &SCRIPT), INK, 0.54, 0.0);
        let text = t::MIND_THE_TEETH.t();
        line(&mut s, ON_SIGN, AMBER, text, cast_for(text, &LOUD), INK, 0.70, 0.08);
        for (r, text) in ON_CASES.into_iter().zip([t::CASE_TONGUE.t().to_string(), t::CASE_WHISKERS.t().to_string(), t::CASE_EYE_L.t().to_string(), t::CASE_EYE_R.t().to_string()]) {
            line(&mut s, r, [40, 38, 46], &text, cast_for(&text, &LOUD), CREAM, 0.80, 0.06);
        }
        line(&mut s, ON_STRAP, LEATHER, if self.name.is_none() { title } else { "" }, cast_for(title, &LOUD), AMBER, 0.76, 0.04);
        s.develop();
        self.sheet = Some(live::screen(&s));
    }
}

/// A name as it's written here: on one line, without its little pictures.
fn clean(name: &str) -> String {
    let kept: String = name.chars().filter(|c| !matches!(*c as u32, 0x200b..=0x200f | 0x2190..=0x2bff | 0xfe00..=0xfe0f | 0x1_f000..)).collect();
    kept.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Whether there's type to set it in, letter by letter from the left: not for those that join up, or go the other way.
fn can_set(name: &str) -> bool {
    !name.chars().any(|c| matches!(c as u32, 0x0590..=0x1dff | 0xfb1d..=0xfdff | 0xfe70..=0xfeff))
}

/// Ears half as big again as a mouse's own, over those, on a head at `j`: `lag` back or forward of it.
fn ears(out: &mut Mesh, j: &Joint, lag: f32, fur: Rgb, id: u16, n: usize) {
    for s in [-1.0f32, 1.0] {
        let lag = lag.clamp(-0.34, 0.34);
        let e = Joint::about([0.11 * s, 0.90, 0.01], [lag, 0.0, 0.0]).then(*j);
        // As thick as it takes for its own to be in there.
        let (near, away) = (-0.022 - 0.21 * lag.max(0.0).sin(), 0.024 - 0.21 * lag.min(0.0).sin());
        // (The smaller a round, the nearer its foot: what's hollow about an ear is low down in it.)
        let p = |r: f32, k: usize, z: f32| { let (sn, c) = (k as f32 / n as f32 * TAU).sin_cos(); let low = (0.145 - r).max(0.0) * 0.55; e.p([(0.180 - low * 0.4) * s + r * sn, 1.050 - low + r * c, 0.01 + z]) };
        let mut disc = |r: f32, z: f32, way: f32, c: Rgb| {
            for k in (1..n - 1).step_by(2) {
                let mut f = quad([p(r, 0, z), p(r, k, z), p(r, k + 1, z), p(r, k + 2, z)], e.v([0.0, 0.0, way]), color(c));
                f.id = id;
                out.push(f);
            }
        };
        disc(0.185, near, -1.0, fur);
        disc(0.145, near - 0.010, -1.0, [238, 184, 188]);
        if n > 30 {
            // From this near it's a hollow, darker the further in.
            disc(0.118, near - 0.012, -1.0, [233, 173, 180]);
            disc(0.084, near - 0.014, -1.0, [226, 159, 169]);
        }
        disc(0.185, away, 1.0, lit(fur, -0.1));
        for k in 0..n {
            let mut f = quad([p(0.185, k, near), p(0.185, k + 1, near), p(0.185, k + 1, away), p(0.185, k, away)], sub(p(0.3, k, 0.0), p(0.0, k, 0.0)), color(fur));
            f.id = id;
            out.push(f);
        }
    }
}

/// How far down a head is that goes down on each whole of `b`: 1 on it, and up again before the next.
fn fall(b: f32) -> f32 {
    let u = b.rem_euclid(1.0);
    (-u * 5.0).exp() + smooth(span(u, 0.80, 0.20))
}

/// Where the drummer's hands are: on what's heard, both up for the first of the bar; and up, and there, when it's stopped.
/// And how far up each is, 0 to 1. `close`, they're wide of her face.
fn hands(go: &Go, close: bool) -> ([paws::Paw; 2], [f32; 2]) {
    const POLE: V3 = [1.0, -0.5, 0.2];
    let (up, low, side) = if close {
        (paw([0.47, 0.86, -0.10], POLE, FIST), paw([0.31, 0.45, -0.32], POLE, FIST), paw([0.44, 0.54, -0.24], POLE, FIST))
    } else {
        (paw([0.40, 0.93, -0.10], [1.0, 0.0, 0.0], FIST), paw([0.17, 0.54, -0.34], POLE, FIST), paw([0.45, 0.64, -0.26], [0.6, -1.0, 0.2], FIST))
    };
    let of = |l: f32, r: f32| ([low.toward(up, l), side.toward(up, r)], [l, r]);
    let (cue, b) = (go.cue, go.beats());
    if let Some(s) = go.stopped {
        // They're heavy, after a while.
        let k = smooth(span(s, 0.0, 0.12));
        let shake = 0.05 * smooth(span(s, go.beat * 4.0, go.beat * 2.0)) * (go.at * 52.0).sin();
        return of(k * (0.95 + shake), k * (0.95 - shake));
    }
    let bar = b.rem_euclid(4.0);
    // Up in the last half beat, and down as it falls.
    let crash = smooth(span(bar, 3.45, 0.35)) + (1.0 - smooth(span(bar, 0.0, 0.10))) * if bar < 1.0 { 1.0 } else { 0.0 };
    let tick = |x: f32| { let u = x.rem_euclid(1.0); 4.0 * u * (1.0 - u) };
    let snare = (1.0 - cue.snap).clamp(0.0, 1.0);
    let (left, right) = ((0.25 * tick(b * 4.0) + 0.55 * snare * snare).min(1.0) * lerp(0.4, 1.0, cue.loud.clamp(0.0, 1.0)), 0.45 * tick(b * 2.0));
    let crash = crash.min(1.0);
    of(lerp(left, 1.0, crash), lerp(right, 1.0, crash))
}

/// One of the crowd from behind, or from in front if `faced`: flat, a line of light round it from what it's looking at, both arms up or one.
/// `tone` is what's on it from our side and `edge` from the other; `near`, all of it's seen. It gives where its lighter is, if it's that kind of a song.
#[allow(clippy::too_many_arguments)]
fn fan(out: &mut Mesh, d: &Dancer, who: u32, b: f32, tone: Rgb, edge: Rgb, faced: bool, near: bool, id: u16, mood: Mood) -> Option<V3> {
    let b = b - d.late;
    let u = b.rem_euclid(1.0);
    let alive = d.heart * (1.0 - mood.still) * (1.0 - 0.75 * mood.calm);
    let down = ((-u * 5.5).exp() + smooth(span(u, 0.80, 0.20))) * alive;
    let die = |k: u32| chance(who, 50 + k + (b.max(0.0) / 16.0) as u32 * 7);
    let kind = (die(0) * 4.0) as u32;
    let hop = if kind == 2 { 0.34 } else { 0.07 } * 4.0 * u * (1.0 - u) * alive;
    let lean = 0.10 * (b * PI).sin() * alive * if kind == 1 { 1.8 } else { 1.0 } + 0.20 * mood.calm * (1.0 - mood.still) * (b * PI / 2.0).sin();
    let (tall, k) = (1.0 - 0.13 * down, d.scale);
    let j = Joint::scaled([k / tall.sqrt(), k * tall, k]).then(Joint::about([0.0; 3], [0.0, 0.0, lean])).then(Joint::moved(add(d.at, [0.0, hop, 0.0])));
    let us = [0.0, 0.0, if faced { 1.0 } else { -1.0 }];
    let way = us[2];
    // The head goes down with a bang; ears stay up a moment longer.
    let bang = if kind == 1 { 0.17 * down } else { 0.03 * down };
    let both = kind == 0 || kind == 2;
    let light = mood.calm > 0.5 && die(6) < 0.7;
    let raised = |s: f32| -> f32 {
        let up = both || (s > 0.0) == (die(3) < 0.5);
        if up { lerp(0.55 + 0.45 * mood.calm, 1.0, 1.0 - 0.8 * down) * (1.0 - mood.still * 0.9) } else { 0.0 }
    };
    let hand = |s: f32, lift: f32| (lerp(0.36, 0.34, lift) * s, lerp(0.34, 1.22, lift));
    let mut shape = |g: f32, z: f32, c: Rgb, inner: Rgb, fine: bool| {
        let (m, i) = (color(c).unlit(), color(inner).unlit());
        let p = |x: f32, y: f32| j.p([x, y, z * way]);
        let mut put = |pts: [V3; 4], m: Mat| { let mut f = quad(pts, us, m); f.id = id; out.push(f) };
        if near {
            put([p(-0.15, 0.0), p(0.15, 0.0), p(0.27 + g, 0.28), p(-0.27 - g, 0.28)], m);
        }
        put([p(-0.27 - g, 0.28), p(0.27 + g, 0.28), p(0.19 + g, 0.62 + g), p(-0.19 - g, 0.62 + g)], m);
        let y = 0.80 - bang;
        put([p(-0.20 - g, y), p(-0.10, y - 0.17), p(0.10, y - 0.17), p(0.20 + g, y)], m);
        put([p(-0.20 - g, y), p(0.20 + g, y), p(0.11 + g, y + 0.16 + g), p(-0.11 - g, y + 0.16 + g)], m);
        for s in [-1.0f32, 1.0] {
            let (ex, ey, r) = (0.18 * s, 1.0 - bang * 0.55, 0.108 + g);
            let e = |a: f32, b: f32| p(ex + a * r, ey + b * r);
            if near {
                put([e(-1.0, 0.0), e(-0.5, -0.87), e(0.5, -0.87), e(1.0, 0.0)], i);
                put([e(-1.0, 0.0), e(1.0, 0.0), e(0.5, 0.87), e(-0.5, 0.87)], i);
            } else {
                // (A few pixels of it: a square on its corner.)
                put([e(-1.08, 0.0), e(0.0, -1.08), e(1.08, 0.0), e(0.0, 1.08)], i);
            }
            // Arms: up with the beat, thumb and little finger out, or a fist.
            let lift = raised(s);
            let (hx, hy) = hand(s, lift);
            let elbow = (lerp(0.36, 0.42, lift) * s, lerp(0.44, 0.80, lift));
            let w = 0.045 + g * 0.8;
            if near || lift > 0.3 {
                put([p(0.16 * s, 0.60 + w), p(0.18 * s, 0.50 - w), p(elbow.0 + w * s, elbow.1 - w), p(elbow.0 - w * s * 0.3, elbow.1 + w)], m);
                put([p(elbow.0 - w, elbow.1), p(elbow.0 + w, elbow.1), p(hx + w, hy), p(hx - w, hy)], m);
            }
            if lift > 0.3 {
                put([p(hx - 0.06 - g, hy - 0.02), p(hx + 0.06 + g, hy - 0.02), p(hx + 0.06 + g, hy + 0.09 + g * 0.5), p(hx - 0.06 - g, hy + 0.09 + g * 0.5)], m);
                if fine && !light && die(5) < 0.7 {
                    for f in [-1.0f32, 1.0] {
                        put([p(hx + 0.02 * f, hy + 0.08), p(hx + 0.065 * f, hy + 0.08), p(hx + 0.085 * f, hy + 0.21), p(hx + 0.05 * f, hy + 0.21)], if f * s > 0.0 { color(edge).unlit() } else { m });
                    }
                }
            }
        }
    };
    shape(0.030, -0.03, edge, edge, false);
    shape(0.0, 0.0, tone, if faced { mix(tone, PINK, 0.35) } else { lit(tone, 0.06) }, near);
    if faced && near {
        // A face: a paler muzzle, two eyes and a nose.
        let y = 0.80 - bang;
        let mut put = |x: f32, y: f32, w: f32, h: f32, z: f32, c: Rgb| {
            let mut f = quad([[x - w, y, 0.0], [x, y - h, 0.0], [x + w, y, 0.0], [x, y + h, 0.0]].map(|p| j.p([p[0], p[1], z * way])), us, color(c).unlit());
            f.id = id;
            out.push(f);
        };
        put(0.0, y - 0.07, 0.10, 0.075, 0.012, lit(mix(tone, edge, 0.25), 0.06));
        put(0.0, y - 0.035, 0.034, 0.026, 0.02, mix(tone, [214, 84, 104], 0.6));
        for s in [-1.0f32, 1.0] {
            put(0.085 * s, y + 0.035, 0.026, 0.034, 0.02, mix(tone, INK, 0.86));
        }
    }
    let s = if raised(1.0) > raised(-1.0) { 1.0 } else { -1.0 };
    let (x, y) = hand(s, raised(s));
    (light && raised(s) > 0.5).then(|| j.p([x, y + 0.12, 0.05 * way]))
}

/// `d`, running: a step for each whole of `b`; on tiptoe if it's that quiet, a finger to its nose; and not, if it's stopped.
fn running(d: &Dancer, b: f32, t: f32, detail: Detail, mood: Mood) -> Mouse {
    let mut m = d.moved(Move::Stand, b, t, detail);
    let q = &mut m.pose;
    let k = 1.0 - mood.still;
    let hush = mood.calm;
    let swing = (b * PI).sin() * k * lerp(1.0, 0.5, hush);
    let up = (b * PI).cos().abs();
    let leg = |s: f32| Leg { swing: 0.95 * s, splay: 0.05, knee: lerp(0.2, 0.35 + 0.7 * (-s).max(0.0), k), tap: 0.5 * hush };
    q.legs = [leg(swing), leg(-swing)];
    q.hop = 0.10 * up * k * (1.0 - 0.7 * hush);
    (q.bend, q.squash, q.ears, q.list) = (lerp(0.05, lerp(0.42, 0.14, hush), k), lerp(1.0, 0.96 + 0.08 * up, k), lerp(0.4, -0.7 + 0.3 * up, k * (1.0 - hush)), 0.0);
    let arm = |k: f32| paw([0.24, 0.52 + 0.10 * k, -0.14 - 0.20 * k], [0.4, -0.6, 1.0], FIST);
    let sh = paw([0.06, 0.74, -0.36], DOWNISH, Grip::Point);
    let of = |a: paws::Paw, quiet: paws::Paw| a.toward(paws::REST, mood.still).toward(quiet, hush * k);
    paws::arms_of(q, [of(arm(-swing), arm(0.0)), of(arm(swing), sh)]);
    q.tail = 0.4 * swing;
    m
}

/// Where whoever's diving is, `u` of the way from the lip to the floor.
fn diver(u: f32) -> V3 {
    let k = u.min(1.0);
    [lerp(2.2, LANDING.0, k), lerp(DECK, 0.26, k) + 9.6 * k * (1.0 - k), lerp(5.8, LANDING.1 + 0.6, k)]
}

/// The one thing any of them smiles about.
fn over(s: &mut Stage, into: f32) {
    if into < 1.0 {
        return;
    }
    let text = t::ITS_OVER.t();
    let w = word(cast_for(text, &LOUD), text, 0.02);
    let (cap, middle) = (52.0, s.middle().0);
    for (dx, dy) in [(-3.0, 0.0), (3.0, 0.0), (0.0, -3.0), (0.0, 3.0), (-2.0, -2.0), (2.0, 2.0), (-2.0, 2.0), (2.0, -2.0)] {
        s.say(&w, (middle + dx, 402.0 + dy), cap, Set::Middle, INK);
    }
    s.say(&w, (middle, 402.0), cap, Set::Middle, WHITE);
}
