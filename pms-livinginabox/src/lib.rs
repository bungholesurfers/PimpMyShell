//! The room Jetsung Wang's jacket reflects on P&D (pms/src/money/interview.rs's `sheen`): a Cornell box, furnished, path traced
//! from inside it and made into a small cube map (a DDS, BC1, every smaller size after it), on the PC of whoever watches, by
//! pms-novideo's tracer. It's the same to the byte for the same Lena (`lena`): everything else is here, the Utah teapot's
//! patches included (data/teapot.pts).
//!
//! - **The box** is Cornell's (the Cornell Program of Computer Graphics, 1984 on): its left wall red, its right wall green, the
//!   rest white, a square light in its ceiling and a tall block standing in it, as its published measurements have them (its
//!   light white, not Cornell's warm one, so that his jacket's black, not brown). Cornell's front is open, for its camera to look
//!   in; this one's is closed, a white wall like the others, as a cube map needs a room all round. And it's wider and deeper than
//!   Cornell's (`ROOMY`), as high, what stands in it as big and as far from the walls it's near.
//! - **The teapot** is Martin Newell's, 1975 (the University of Utah): its 28 bicubic Bezier patches, as Frank Crow posted them,
//!   from the University of Utah's Alpha_1 model repository. It stands on the floor where Cornell's short block would.
//! - **Turner Whitted's corner**, after his 1980 picture: a glass ball and a mirror ball over red and yellow checks.
//! - **A disco ball**, lit as a club's is, by two pin spots aimed at it, throwing its spots all round the room.
//! - **A TV** in the front corner by the green wall, showing PTV's bars.
//! - **Lena**, on all four walls, each lit as a gallery lights a picture: a brass picture light over her, its tube held out from
//!   the wall on two arms, glowing a little blue underneath. She's the picture image processing tested itself on for fifty
//!   years, until she asked, in 2019, for it to be retired, and she's the one thing not here: the user's PC downloads her when
//!   they say it may (pms/src/novideo.rs), and she's `LENA_PIXELS` across, her eyes barred.
//!
//! It's photographed, too, as Cornell's box has been shown since 1984 (`photograph`): its front wall off, from in front of it,
//! looking straight in; P&D sets that beside the room drawn without ray tracing (`plain`), RAY SEX OFF and ON.
//!
//! The cube map is as Direct3D has one (`cube::way`), in the studio's own directions: up is up, and the box's back half lies
//! toward -z, the way the strut's camera looks back at him from, so that his front shows it. It's seen from the box's middle.
//! Each texel is the average of `FINE` by `FINE` looks over it, each the light along it gathered by `PATHS` paths of up to
//! `BOUNCES` bounces: off a mirror (brushed brass's a little at random) or through glass as they go, and off anything matte at
//! random, each matte one lit straight from the ceiling's light, from each picture light and from a dealt cell of the TV's
//! screen, and by what the balls throw onto the walls, floor and
//! ceiling (their caustics), found the other way first: light fired from the lamps at the balls and followed through them to where
//! it lands (a photon map, `Caustics`).

pub mod cube;
pub mod gpu;
pub mod musical;
pub mod plain;

use cube::{Cube, averaged, code, colors_file};
use std::cell::Cell;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use std::f64::consts::{FRAC_PI_2, PI, TAU};

/// How many texels across a face; how many looks a texel (each way); how many paths a look, and how many bounces each.
const SIZE: usize = 256;
const FINE: usize = 2;
const PATHS: usize = 24;
const BOUNCES: usize = 8;
/// How finely each of the teapot's patches is cut into triangles, each way.
const CUTS: usize = 12;

/// The box: how much wider and deeper than Cornell's it is (as high: 5.5 m), its height, its depth (from its front wall at z 0
/// to its back wall), and half its width. What stands in it is as big as in Cornell's, as far from the walls it's near.
const ROOMY: f64 = 2.0;
const HIGH: f64 = 5.5;
const DEEP: f64 = 5.5 * ROOMY;
const HALF: f64 = 5.5 * ROOMY / 2.0;
/// Where it's seen from.
const FROM: V = [0.0, HIGH / 2.0, -DEEP / 2.0];
/// The light in its ceiling: its middle, half its size across and along, and how bright (its light, each of red, green, blue).
const LAMP: (V, f64, f64) = ([0.0, HIGH - 0.01, -DEEP / 2.0], 0.65, 0.53);
const GLOW: V = [12.5, 12.5, 12.5];
/// What each surface gives back of the light on it.
const WHITE: V = [0.725, 0.71, 0.68];
const RED: V = [0.63, 0.065, 0.05];
const GREEN: V = [0.14, 0.45, 0.091];
const POT: V = [0.62, 0.62, 0.6];
/// The tall block: where its foot's middle is (1.2 m from the red wall, 1.15 m from the back), half its width each way, its
/// height, and how far it's turned.
const BLOCK: (V, f64, f64, f64) = ([-HALF + 1.2, 0.0, -DEEP + 1.15], 0.72, 3.3, 0.29);
/// The teapot: where it stands (2.3 m from the green wall, 1.9 m from the back), how big (its patches are 3.15 high), and how
/// far it's turned.
const TEAPOT_AT: (V, f64, f64) = ([HALF - 2.3, 0.0, -DEEP + 1.9], 0.7, -0.45);
/// How much of the light's gathered into a texel's 0 to 1: the light well over white, the walls dim. The map's only for a black
/// jacket's shine, and a map of 0 to 1 holds the light at a few times the walls, not the hundreds of times it is: as bright as
/// the open box's map had them (4.7 in this room), the walls made the whole jacket brown. The light's as Cornell's, so the
/// bigger the room the darker its walls, but not the floor under it, still as far below.
const EXPOSE: f64 = 1.3;

/// Whitted's rug: its middle (in the front half, toward the red wall), half its side, and a check's side; its checks' colors.
const RUG: (V, f64, f64) = ([-HALF + 2.9, 0.0, -2.6], 1.8, 0.45);
const RUG_RED: V = [0.6, 0.06, 0.04];
const RUG_YELLOW: V = [0.75, 0.62, 0.08];
/// Whitted's balls on it, each where its middle is and how big: the glass one in front, the mirror one behind it.
const GLASS: (V, f64) = ([-HALF + 3.3, 0.55, -2.0], 0.55);
const CHROME: (V, f64) = ([-HALF + 2.2, 0.7, -3.3], 0.7);
/// How much the glass bends light (its index), and what the mirror ball gives back of it.
const GLASS_INDEX: f64 = 1.5;
const CHROME_GIVES: V = [0.72, 0.72, 0.74];
/// The disco ball: where its middle is (off the light's middle, so that straight up's still the light) and how big; its bands of
/// tiles, pole to pole; what a tile gives back. It hangs from the ceiling on a chain.
const DISCO: (V, f64) = ([1.6, HIGH - 1.3, -DEEP / 2.0 + 1.5], 0.35);
const DISCO_BANDS: usize = 10;
const DISCO_GIVES: V = [0.85, 0.85, 0.85];
/// The pin spots on it, as a club has them: two small lights high up, one at the back toward the red wall and one at the front
/// toward the green, so that its spots go all round the room; how big each is (its disc's radius) and how bright. They light
/// nothing but the ball.
const PINS: [V; 2] = [[-HALF + 1.0, HIGH - 0.05, -DEEP + 1.5], [HALF - 1.0, HIGH - 0.05, -1.5]];
const PIN_SIZE: f64 = 0.15;
const PIN_GLOW: f64 = 3000.0;
/// How many photons are fired from the ceiling's light at the glass ball, and from each pin spot at the disco ball; and how big
/// the cells they're gathered in on the walls, floor and ceiling are.
const PHOTONS_GLASS: usize = 600_000;
const PHOTONS_PIN: usize = 1_000_000;
const CELL: f64 = 0.025;
/// The most light one dealt cell of the TV's screen is counted as giving a point (keeping its color): right in front of the
/// screen, a cell dealt hardly ever would otherwise make a bright speck wherever a path's bounced there.
const GLOW_MOST: f64 = 0.6;
/// The TV: where its foot's middle is (in the front corner by the green wall; it's turned to face the room's middle), its
/// cabinet (half its width and depth, its height), the set on it (the same), its screen (half its width, its foot and top up
/// the set), what the cabinet's and the set's sides give back, and how bright its bars glow.
const TV_AT: V = [HALF - 1.0, 0.0, -1.0];
const CABINET: (f64, f64, f64) = (0.5, 0.3, 0.55);
const SET: (f64, f64, f64) = (0.45, 0.3, 0.7);
const SCREEN: (f64, f64, f64) = (0.36, 0.08, 0.62);
const WOOD: V = [0.2, 0.12, 0.06];
const PLASTIC: V = [0.04, 0.04, 0.045];
const TV_GLOW: f64 = 1.2;
/// PTV's bars (pms/src/tv.rs's): seven colors, their reverse, and the dark row (each color, and where across it ends).
const BARS: [[u8; 3]; 7] = [[192, 192, 192], [192, 192, 0], [0, 192, 192], [0, 192, 0], [192, 0, 192], [192, 0, 0], [0, 0, 192]];
const REVERSE: [[u8; 3]; 7] = [[0, 0, 192], [19, 19, 19], [192, 0, 192], [19, 19, 19], [0, 192, 192], [19, 19, 19], [192, 192, 192]];
const DARK: [([u8; 3], f64); 7] = [([0, 33, 76], 0.179), ([255, 255, 255], 0.357), ([50, 0, 106], 0.536), ([19, 19, 19], 0.714), ([9, 9, 9], 0.762), ([19, 19, 19], 0.81), ([29, 29, 29], 0.857)];
/// Lena: how many pixels across (and down), her picture's side and its frame's width, how high her middle is (on each wall
/// she's in the middle of it, square to where the room's seen from), and the bar over her eyes (its top, foot, left and right,
/// as parts of the picture). What a print gives back of the light, and the frame.
pub const LENA_PIXELS: usize = 512;
const LENA_SIZE: f64 = 2.8;
const LENA_FRAME: f64 = 0.12;
const LENA_HIGH: f64 = HIGH / 2.0;
const LENA_BAR: (f64, f64, f64, f64) = (0.5, 0.5625, 0.4375, 0.71875);
const PRINT: f64 = 0.85;
const FRAME: V = [0.03, 0.03, 0.03];
/// The picture light over each Lena: a brass tube held out from the wall on two arms from a plate on it. How far out the tube's
/// middle is, how far over her frame's top, its radius and half its length; the plate's half width, half height and thickness,
/// and how far over the tube's middle its middle is; how far either side of the middle each arm is, and half an arm's
/// thickness.
const TUBE_OUT: f64 = 0.9;
const TUBE_UP: f64 = 0.45;
const TUBE_R: f64 = 0.07;
const TUBE_HALF: f64 = 1.0;
const PLATE: (f64, f64, f64, f64) = (0.4, 0.12, 0.03, 0.06);
const ARMS_APART: f64 = 0.3;
const ARM: f64 = 0.018;
/// How high the tubes' middles are.
const TUBE_HIGH: f64 = LENA_HIGH + LENA_SIZE / 2.0 + LENA_FRAME + TUBE_UP;
/// Its glow, on the tube's underside: which way the middle of it faces (from straight down, toward the wall), how far round the
/// tube it goes either way of that, half as long as it is, how big it is, and its light, a little blue, as a cool LED's.
const AIM: f64 = 15.0 * PI / 180.0;
const SPREAD: f64 = 40.0 * PI / 180.0;
const GLOW_HALF: f64 = 0.95;
const GLOW_AREA: f64 = 2.0 * GLOW_HALF * TUBE_R * 2.0 * SPREAD;
const PICTURE_GLOW: V = [135.0, 155.0, 182.0];
/// Its reflector puts its light on her and her frame, not the room: the ways from the tube's middle to the frame's top and to
/// its foot, as how far out into the room each goes for each down (toward the wall, less than 0). Past them it fades, to none a
/// half (over the top) and a quarter (under the foot) further on.
const BEAM_TOP: f64 = -TUBE_OUT / TUBE_UP;
const BEAM_FOOT: f64 = -TUBE_OUT / (TUBE_UP + LENA_SIZE + 2.0 * LENA_FRAME);
/// What brass gives back, as a mirror does, and how brushed it is: how far at random its mirror's way strays.
const BRASS: V = [0.8, 0.58, 0.25];
const BRUSHED: f64 = 0.15;

type V = [f64; 3];

fn add(a: V, b: V) -> V {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn mul(a: V, k: f64) -> V {
    [a[0] * k, a[1] * k, a[2] * k]
}

fn times(a: V, b: V) -> V {
    [a[0] * b[0], a[1] * b[1], a[2] * b[2]]
}

fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn norm(a: V) -> V {
    mul(a, 1.0 / dot(a, a).sqrt().max(1e-12))
}

/// Turned about the vertical by `a`.
fn turned(p: V, a: f64) -> V {
    let (s, c) = a.sin_cos();
    [p[0] * c + p[2] * s, p[1], -p[0] * s + p[2] * c]
}

/// The teapot's patches, from the file: 4 lines of 4 points each, a blank line between patches.
fn patches(text: &str) -> Result<Vec<[V; 16]>, String> {
    let mut points = Vec::new();
    for word in text.split_whitespace() {
        points.push(word.parse::<f64>().map_err(|e| format!("teapot.pts: {word:?}: {e}"))?);
    }
    if points.len() % 48 != 0 {
        return Err(format!("teapot.pts: {} numbers, not whole patches", points.len()));
    }
    Ok(points.chunks(48).map(|p| std::array::from_fn(|i| [p[i * 3], p[i * 3 + 1], p[i * 3 + 2]])).collect())
}

/// A patch at (`s`, `t`), each 0 to 1: Bernstein's cubics both ways.
fn on_patch(p: &[V; 16], s: f64, t: f64) -> V {
    let b = |u: f64| [(1.0 - u).powi(3), 3.0 * u * (1.0 - u).powi(2), 3.0 * u * u * (1.0 - u), u.powi(3)];
    let (bs, bt) = (b(s), b(t));
    let mut out = [0.0; 3];
    for (i, bi) in bt.iter().enumerate() {
        for (j, bj) in bs.iter().enumerate() {
            out = add(out, mul(p[i * 4 + j], bi * bj));
        }
    }
    out
}

/// The teapot as triangles, where it stands in the box, each patch cut `cuts` by `cuts`.
fn teapot(patches: &[[V; 16]], cuts: usize) -> Vec<[V; 3]> {
    let (at, big, turn) = TEAPOT_AT;
    let mut tris = Vec::new();
    for p in patches {
        let pt = |i: usize, j: usize| add(turned(mul(on_patch(p, j as f64 / cuts as f64, i as f64 / cuts as f64), big), turn), at);
        for i in 0..cuts {
            for j in 0..cuts {
                let (a, b, c, d) = (pt(i, j), pt(i, j + 1), pt(i + 1, j + 1), pt(i + 1, j));
                for t in [[a, b, c], [a, c, d]] {
                    // Not the ones a pole of a patch squeezes to nothing.
                    if dot(cross(sub(t[1], t[0]), sub(t[2], t[0])), cross(sub(t[1], t[0]), sub(t[2], t[0]))) > 1e-14 {
                        tris.push(t);
                    }
                }
            }
        }
    }
    tris
}

/// A tree of boxes round the teapot's triangles, for finding the one a ray meets without trying them all.
#[derive(Clone)]
struct Tree {
    nodes: Vec<Node>,
    /// Each triangle as a corner and the two edges from it, as Möller and Trumbore's test takes them.
    tris: Vec<[V; 3]>,
}

#[derive(Clone)]
struct Node {
    lo: V,
    hi: V,
    /// A leaf's triangles (from, count), or (its first child, 0) and its second child.
    first: usize,
    count: usize,
    second: usize,
    /// The axis its children were split along: the first child's triangles are the lower along it.
    axis: usize,
}

impl Tree {
    fn of(mut tris: Vec<[V; 3]>) -> Tree {
        let mut nodes = Vec::new();
        let n = tris.len();
        Tree::split(&mut tris, 0, n, &mut nodes);
        let tris = tris.into_iter().map(|t| [t[0], sub(t[1], t[0]), sub(t[2], t[0])]).collect();
        Tree { nodes, tris }
    }

    fn bounds(tris: &[[V; 3]]) -> (V, V) {
        let mut lo = [f64::MAX; 3];
        let mut hi = [f64::MIN; 3];
        for t in tris {
            for p in t {
                for k in 0..3 {
                    lo[k] = lo[k].min(p[k]);
                    hi[k] = hi[k].max(p[k]);
                }
            }
        }
        (lo, hi)
    }

    /// The node over `tris[from..to]`, and its children: split down the middle of its longest side, by the triangles' middles.
    fn split(tris: &mut [[V; 3]], from: usize, to: usize, nodes: &mut Vec<Node>) -> usize {
        let (lo, hi) = Tree::bounds(&tris[from..to]);
        let me = nodes.len();
        nodes.push(Node { lo, hi, first: from, count: to - from, second: 0, axis: 0 });
        if to - from <= 4 {
            return me;
        }
        let axis = (0..3).max_by(|a, b| (hi[*a] - lo[*a]).total_cmp(&(hi[*b] - lo[*b]))).unwrap_or(0);
        let mid = |t: &[V; 3]| t[0][axis] + t[1][axis] + t[2][axis];
        tris[from..to].sort_by(|a, b| mid(a).total_cmp(&mid(b)));
        let half = (from + to) / 2;
        let left = Tree::split(tris, from, half, nodes);
        let right = Tree::split(tris, half, to, nodes);
        nodes[me].first = left;
        nodes[me].second = right;
        nodes[me].count = 0;
        nodes[me].axis = axis;
        me
    }

    /// How far along the ray (`o`, `d`) it meets a triangle, before `most`, and that triangle's normal: the nearest, or, `any`,
    /// the first it finds.
    fn hit(&self, o: V, d: V, most: f64, any: bool) -> Option<(f64, V)> {
        let inv = [1.0 / d[0], 1.0 / d[1], 1.0 / d[2]];
        let (mut best, mut normal) = (most, None);
        // Deep enough for any tree of halves (a node's children each have half its triangles) of what a pointer can count.
        let mut stack = [0usize; 64];
        let mut top = 1;
        while top > 0 {
            top -= 1;
            let n = &self.nodes[stack[top]];
            let (mut t0, mut t1) = (0.0f64, best);
            for k in 0..3 {
                let (a, b) = ((n.lo[k] - o[k]) * inv[k], (n.hi[k] - o[k]) * inv[k]);
                t0 = t0.max(a.min(b));
                t1 = t1.min(a.max(b));
            }
            if t0 > t1 {
                continue;
            }
            if n.count == 0 {
                // The nearer child looked in first (pushed last): what's found there makes the further one's quicker to pass by.
                let (near, far) = if d[n.axis] >= 0.0 { (n.first, n.second) } else { (n.second, n.first) };
                stack[top] = far;
                stack[top + 1] = near;
                top += 2;
                continue;
            }
            for t in &self.tris[n.first..n.first + n.count] {
                // Möller and Trumbore's.
                let (e1, e2) = (t[1], t[2]);
                let p = cross(d, e2);
                let det = dot(e1, p);
                if det.abs() < 1e-12 {
                    continue;
                }
                let s = sub(o, t[0]);
                let u = dot(s, p) / det;
                if !(0.0..=1.0).contains(&u) {
                    continue;
                }
                let q = cross(s, e1);
                let v = dot(d, q) / det;
                if v < 0.0 || u + v > 1.0 {
                    continue;
                }
                let along = dot(e2, q) / det;
                if along > 1e-6 && along < best {
                    best = along;
                    normal = Some(norm(cross(e1, e2)));
                    if any {
                        return normal.map(|n| (best, n));
                    }
                }
            }
        }
        normal.map(|n| (best, n))
    }
}

/// What a surface does with the light that comes to it.
#[derive(Clone, Copy)]
enum Kind {
    /// Gives it back every way, as much as its `albedo` says.
    Matte,
    /// Gives it back as a mirror, as much of each color as this, its way straying at random as far as the second (0: none).
    Mirror(V, f64),
    /// Lets it through, bent, or gives it back as a mirror, as much as Fresnel says; `inside`, the ray's on its way out of it.
    Glass { inside: bool },
}

/// What a ray meets: how far, the surface's normal there (toward the ray; a disco ball's tile's), what it does with light, what
/// it gives back if it's matte, the light it gives off itself, and which of the room's sides it's on (`SIDES`, for its caustics).
struct Met {
    along: f64,
    n: V,
    kind: Kind,
    albedo: V,
    glow: V,
    side: Option<usize>,
}

impl Met {
    fn matte(along: f64, n: V, albedo: V) -> Met {
        Met { along, n, kind: Kind::Matte, albedo, glow: [0.0; 3], side: None }
    }

    fn glowing(along: f64, n: V, glow: V) -> Met {
        Met { glow, ..Met::matte(along, n, [0.0; 3]) }
    }
}

/// The room's six sides, from inside (red wall, green wall, floor, ceiling, back wall, front wall): which axis each is square to,
/// where along it, which way it faces, and the two axes along it that its cells are laid out by.
const SIDES: [(usize, f64, V, usize, usize); 6] = [
    (0, -HALF, [1.0, 0.0, 0.0], 2, 1),
    (0, HALF, [-1.0, 0.0, 0.0], 2, 1),
    (1, 0.0, [0.0, 1.0, 0.0], 0, 2),
    (1, HIGH, [0.0, -1.0, 0.0], 0, 2),
    (2, -DEEP, [0.0, 0.0, 1.0], 0, 1),
    (2, 0.0, [0.0, 0.0, -1.0], 0, 1),
];
/// Where the room starts along each axis, and how far it goes.
const LOW: V = [-HALF, 0.0, -DEEP];
const SPAN: V = [2.0 * HALF, HIGH, DEEP];

/// Whether `along` is a hit in front of the ray, and nearer than what it's met so far (or, before anything, than `limit`).
fn closer(best: &Option<Met>, limit: f64, along: f64) -> bool {
    along > 1e-6 && along < best.as_ref().map_or(limit, |b| b.along)
}

/// A light's sRGB byte as light, 0 to 1.
fn linear(c: u8) -> f64 {
    let c = f64::from(c) / 255.0;
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

/// How bright a light looks (Rec. 709's weights).
fn bright(c: V) -> f64 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

/// PTV's bars at (`u` across, `v` down) the screen, each 0 to 1, as the light the screen gives off.
fn bars(u: f64, v: f64) -> V {
    let bar = ((u * 7.0) as usize).min(6);
    let c = if v < 2.0 / 3.0 {
        BARS[bar]
    } else if v < 0.75 {
        REVERSE[bar]
    } else {
        DARK.iter().find(|(_, end)| u < *end).map_or([19, 19, 19], |(c, _)| *c)
    };
    c.map(|b| linear(b) * TV_GLOW)
}

/// Where a ray from `o` along `d` meets a box standing at `foot` (its foot's middle), its width and depth halved `half`, `high`
/// tall, turned `turn` about the vertical: how far, and the normal and the point there in the box's own (unturned) space.
fn boxed(o: V, d: V, foot: V, half: (f64, f64), high: f64, turn: f64) -> Option<(f64, V, V)> {
    let (bo, bd) = (turned(sub(o, foot), -turn), turned(d, -turn));
    let (lo, hi) = ([-half.0, 0.0, -half.1], [half.0, high, half.1]);
    let (mut t0, mut t1, mut axis0) = (f64::MIN, f64::MAX, 0usize);
    let mut inside = true;
    for k in 0..3 {
        if bd[k].abs() < 1e-12 {
            inside &= bo[k] >= lo[k] && bo[k] <= hi[k];
            continue;
        }
        let (a, b) = ((lo[k] - bo[k]) / bd[k], (hi[k] - bo[k]) / bd[k]);
        if a.min(b) > t0 {
            t0 = a.min(b);
            axis0 = k;
        }
        t1 = t1.min(a.max(b));
    }
    if !(inside && t0 <= t1 && t0 > 1e-6) {
        return None;
    }
    let mut n = [0.0; 3];
    n[axis0] = -bd[axis0].signum();
    Some((t0, n, add(bo, mul(bd, t0))))
}

/// Where a ray from `o` along `d` first meets a ball, and the ball's outward normal there.
fn ball(o: V, d: V, (c, r): (V, f64)) -> Option<(f64, V)> {
    let oc = sub(o, c);
    let b = dot(oc, d);
    let under = b * b - (dot(oc, oc) - r * r);
    if under < 0.0 {
        return None;
    }
    let root = under.sqrt();
    let along = if -b - root > 1e-6 { -b - root } else { -b + root };
    (along > 1e-6).then(|| (along, mul(sub(add(o, mul(d, along)), c), 1.0 / r)))
}

/// Which way the disco ball's tile at `m` (out from its middle) faces; None in the grout between tiles. Its tiles are in bands
/// pole to pole, each as tall as `DISCO_BANDS` makes them and as many round as fit square.
fn facet(m: V) -> Option<V> {
    let tall = PI / DISCO_BANDS as f64;
    let lat = m[1].clamp(-1.0, 1.0).asin() + FRAC_PI_2;
    let band = (lat / tall).floor().min(DISCO_BANDS as f64 - 1.0);
    let mid = (band + 0.5) * tall - FRAC_PI_2;
    let round = (2.0 * DISCO_BANDS as f64 * mid.cos()).round().max(1.0);
    let wide = TAU / round;
    let lon = m[2].atan2(m[0]) + PI;
    let (fu, fv) = ((lon / wide).fract(), (lat / tall - band).clamp(0.0, 1.0));
    if !(0.07..0.93).contains(&fu) || !(0.07..0.93).contains(&fv) {
        return None;
    }
    let across = ((lon / wide).floor() + 0.5) * wide - PI;
    Some([mid.cos() * across.cos(), mid.sin(), mid.cos() * across.sin()])
}

/// A small piece of something that glows, for lighting what's round it: where it is, which way it faces, how big, and its light.
#[derive(Clone)]
struct Glow {
    p: V,
    n: V,
    area: f64,
    light: V,
}

/// A wall Lena hangs on: which of `SIDES` it is, the axis square to it and where along that it is, which way along that is into
/// the room, the axis along it (across her), where her middle is along that, and which way along it is her right as she's
/// looked at (+1 or -1).
struct Wall {
    side: usize,
    axis: usize,
    at: f64,
    out: f64,
    along: usize,
    mid: f64,
    right: f64,
}

/// The red wall, the green, the back and the front.
const WALLS: [Wall; 4] = [
    Wall { side: 0, axis: 0, at: -HALF, out: 1.0, along: 2, mid: -DEEP / 2.0, right: -1.0 },
    Wall { side: 1, axis: 0, at: HALF, out: -1.0, along: 2, mid: -DEEP / 2.0, right: 1.0 },
    Wall { side: 4, axis: 2, at: -DEEP, out: 1.0, along: 0, mid: 0.0, right: 1.0 },
    Wall { side: 5, axis: 2, at: 0.0, out: -1.0, along: 0, mid: 0.0, right: -1.0 },
];

impl Wall {
    /// The point `out` into the room from it, `up` high, `across` along it from her middle.
    fn point(&self, out: f64, up: f64, across: f64) -> V {
        let mut p = [0.0; 3];
        p[self.axis] = self.at + self.out * out;
        p[1] = up;
        p[self.along] = self.mid + across;
        p
    }

    /// A box's halves along x and along z (as `boxed` takes them), for one `across` (half) wide along the wall and `out` (half)
    /// deep from it.
    fn halves(&self, across: f64, out: f64) -> (f64, f64) {
        if self.along == 0 { (across, out) } else { (out, across) }
    }
}

/// A picture light, where it is: its brass but the tube, as boxes (`boxed`'s foot, halves and height: the plate, the arms), the
/// tube's middle, and a box round all of it (its least and most corners), to pass it by quickly.
#[derive(Clone)]
struct Fixture {
    boxes: [(V, (f64, f64), f64); 3],
    tube: V,
    lo: V,
    hi: V,
}

/// The picture light over Lena on `w`.
fn fixture(w: &Wall) -> Fixture {
    let (half, tall, thick, over) = PLATE;
    let plate = (w.point(thick / 2.0, TUBE_HIGH + over - tall, 0.0), w.halves(half, thick / 2.0), 2.0 * tall);
    let arm_y = TUBE_HIGH + TUBE_R * 0.5;
    let arm = |s: f64| (w.point(TUBE_OUT / 2.0, arm_y - ARM, s * ARMS_APART), w.halves(ARM, TUBE_OUT / 2.0), 2.0 * ARM);
    let (a, b) = (w.point(0.0, TUBE_HIGH - TUBE_R - 0.01, -TUBE_HALF - 0.01), w.point(TUBE_OUT + TUBE_R + 0.01, TUBE_HIGH + over + tall + 0.01, TUBE_HALF + 0.01));
    Fixture { boxes: [plate, arm(-1.0), arm(1.0)], tube: w.point(TUBE_OUT, TUBE_HIGH, 0.0), lo: [a[0].min(b[0]), a[1].min(b[1]), a[2].min(b[2])], hi: [a[0].max(b[0]), a[1].max(b[1]), a[2].max(b[2])] }
}

/// How much of a picture light's light its reflector lets go a way from it that goes `t` out into the room for each down
/// (`BEAM_TOP`, `BEAM_FOOT`).
fn beamed(t: f64) -> f64 {
    let (top, foot) = (BEAM_TOP, BEAM_FOOT);
    if t < top {
        ((t - 1.5 * top) / (-0.5 * top)).clamp(0.0, 1.0)
    } else if t > foot {
        ((0.75 * foot - t) / (-0.25 * foot)).clamp(0.0, 1.0)
    } else {
        1.0
    }
}

/// Whether a ray from `o` along `d` passes through the box from `lo` to `hi` nearer than `most`.
fn passes(o: V, d: V, lo: V, hi: V, most: f64) -> bool {
    let (mut t0, mut t1) = (0.0f64, most);
    for k in 0..3 {
        if d[k].abs() < 1e-12 {
            if o[k] < lo[k] || o[k] > hi[k] {
                return false;
            }
            continue;
        }
        let (a, b) = ((lo[k] - o[k]) / d[k], (hi[k] - o[k]) / d[k]);
        t0 = t0.max(a.min(b));
        t1 = t1.min(a.max(b));
        if t0 > t1 {
            return false;
        }
    }
    true
}

/// Where a ray from `o` along `d` first meets a rod lying along axis `a` (x or z), its middle `c`, its radius `r`, half as long
/// as `half`, its ends flat: how far, and its outward normal there.
fn rod(o: V, d: V, c: V, a: usize, r: f64, half: f64) -> Option<(f64, V)> {
    let (p, q) = if a == 0 { (1, 2) } else { (0, 1) };
    let (op, oq) = (o[p] - c[p], o[q] - c[q]);
    let mut best: Option<(f64, V)> = None;
    let aa = d[p] * d[p] + d[q] * d[q];
    if aa > 1e-12 {
        let b = op * d[p] + oq * d[q];
        let under = b * b - aa * (op * op + oq * oq - r * r);
        if under >= 0.0 {
            let root = under.sqrt();
            for t in [(-b - root) / aa, (-b + root) / aa] {
                if t > 1e-6 && (o[a] + t * d[a] - c[a]).abs() <= half {
                    let mut n = [0.0; 3];
                    n[p] = (op + t * d[p]) / r;
                    n[q] = (oq + t * d[q]) / r;
                    best = Some((t, n));
                    break;
                }
            }
        }
    }
    if d[a].abs() > 1e-12 {
        for end in [-1.0, 1.0] {
            let t = (c[a] + end * half - o[a]) / d[a];
            let (ep, eq) = (op + t * d[p], oq + t * d[q]);
            if t > 1e-6 && best.is_none_or(|(b, _)| t < b) && ep * ep + eq * eq <= r * r {
                let mut n = [0.0; 3];
                n[a] = end;
                best = Some((t, n));
            }
        }
    }
    best
}

/// The box and what's in it.
#[derive(Clone)]
struct Scene {
    /// Its front wall off, for the photograph: and with it, Lena on it and her light.
    open: bool,
    pot: Tree,
    /// Lena's pixels, as each gives back light, row by row from her top left.
    lena: Vec<V>,
    /// The picture lights, a wall's each (`WALLS`).
    fixtures: [Fixture; 4],
    /// How far the TV's turned (to face the room's middle).
    tv_turn: f64,
    /// The TV's screen's cells as lights; and how bright they are, each added to those before it, for dealing one as likely as
    /// it's bright.
    glows: Vec<Glow>,
    dealt: Vec<f64>,
    /// What the balls throw onto the room's sides.
    caustics: Caustics,
}

impl Scene {
    fn new(pot: Tree, lena: Vec<V>) -> Scene {
        let to = sub(FROM, TV_AT);
        let mut scene = Scene { open: false, pot, lena, fixtures: WALLS.each_ref().map(fixture), tv_turn: to[0].atan2(to[2]), glows: Vec::new(), dealt: Vec::new(), caustics: Caustics::none() };
        // The TV's screen's cells.
        let (across, up) = (56, 42);
        let (cw, ch) = (2.0 * SCREEN.0 / f64::from(across), (SCREEN.2 - SCREEN.1) / f64::from(up));
        let set = add(TV_AT, [0.0, CABINET.2, 0.0]);
        for y in 0..up {
            for x in 0..across {
                let (u, v) = ((f64::from(x) + 0.5) / f64::from(across), (f64::from(y) + 0.5) / f64::from(up));
                let local = [-SCREEN.0 + u * 2.0 * SCREEN.0, SCREEN.2 - v * (SCREEN.2 - SCREEN.1), SET.1 + 0.002];
                scene.glows.push(Glow { p: add(set, turned(local, scene.tv_turn)), n: turned([0.0, 0.0, 1.0], scene.tv_turn), area: cw * ch, light: bars(u, v) });
            }
        }
        let mut sum = 0.0;
        scene.dealt = scene.glows.iter().map(|g| {
            sum += bright(g.light) * g.area;
            sum
        }).collect();
        scene
    }

    /// What one of the room's sides (`SIDES`) gives back at `p`: Lena on each wall, framed; the rug on the floor.
    fn side_at(&self, k: usize, p: V) -> V {
        if k == 2 {
            let (at, half, check) = RUG;
            let (dx, dz) = (p[0] - at[0] + half, p[2] - at[2] + half);
            if !((0.0..2.0 * half).contains(&dx) && (0.0..2.0 * half).contains(&dz)) {
                return WHITE;
            }
            return if ((dx / check) as i64 + (dz / check) as i64) % 2 == 0 { RUG_RED } else { RUG_YELLOW };
        }
        let bare = match k {
            0 => RED,
            1 => GREEN,
            _ => WHITE,
        };
        let Some(wall) = WALLS.iter().find(|w| w.side == k) else { return bare };
        let (dy, da) = (p[1] - LENA_HIGH, p[wall.along] - wall.mid);
        let half = LENA_SIZE / 2.0;
        if dy.abs() > half + LENA_FRAME || da.abs() > half + LENA_FRAME {
            bare
        } else if dy.abs() > half || da.abs() > half {
            FRAME
        } else {
            let n = LENA_PIXELS;
            let across = wall.right * da;
            let (u, v) = ((((across / LENA_SIZE + 0.5) * n as f64) as usize).min(n - 1), (((0.5 - dy / LENA_SIZE) * n as f64) as usize).min(n - 1));
            self.lena[v * n + u]
        }
    }

    /// What the ray from `o` along `d` meets first (None only for one that slips through where two walls meet).
    fn meet(&self, o: V, d: V) -> Option<Met> {
        self.meet_within(o, d, f64::MAX, false)
    }

    /// Whether anything's in the way along (`o`, `d`) before `limit`: as soon as something is, without looking for the nearest.
    fn blocked(&self, o: V, d: V, limit: f64) -> bool {
        self.meet_within(o, d, limit, true).is_some()
    }

    /// What it meets first along (`o`, `d`), before `limit`; or, `any`, the first thing it finds there, whatever's nearer.
    fn meet_within(&self, o: V, d: V, limit: f64, any: bool) -> Option<Met> {
        RAYS.with(|r| r.set(r.get() + 1));
        let mut best: Option<Met> = None;
        macro_rules! met {
            ($m:expr) => {{
                best = Some($m);
                if any {
                    return best;
                }
            }};
        }
        // The room's sides, from inside.
        for (k, (axis, at, n, ..)) in SIDES.iter().enumerate() {
            if d[*axis].abs() < 1e-12 || (self.open && k == 5) {
                continue;
            }
            let along = (at - o[*axis]) / d[*axis];
            if !closer(&best, limit, along) {
                continue;
            }
            let p = add(o, mul(d, along));
            if (0..3).all(|j| p[j] >= LOW[j] - 1e-9 && p[j] <= LOW[j] + SPAN[j] + 1e-9) {
                met!(Met { side: Some(k), ..Met::matte(along, *n, self.side_at(k, p)) });
            }
        }
        // The light, just under the ceiling, facing down.
        let (lamp, hx, hz) = LAMP;
        if d[1] > 1e-12 {
            let along = (lamp[1] - o[1]) / d[1];
            let p = add(o, mul(d, along));
            if closer(&best, limit, along) && (p[0] - lamp[0]).abs() <= hx && (p[2] - lamp[2]).abs() <= hz {
                met!(Met::glowing(along, [0.0, -1.0, 0.0], GLOW));
            }
        }
        // The pin spots, each a disc facing the disco ball, glowing on that side.
        for pin in PINS {
            let n = norm(sub(DISCO.0, pin));
            let dn = dot(d, n);
            if dn.abs() < 1e-12 {
                continue;
            }
            let along = dot(sub(pin, o), n) / dn;
            let p = add(o, mul(d, along));
            if closer(&best, limit, along) && dot(sub(p, pin), sub(p, pin)) <= PIN_SIZE * PIN_SIZE {
                met!(Met::glowing(along, mul(n, -dn.signum()), if dn < 0.0 { [PIN_GLOW; 3] } else { [0.0; 3] }));
            }
        }
        // The boxes: the tall block, the TV's cabinet and its set (the screen on the set's front), the disco ball's chain.
        let (foot, half, high, turn) = BLOCK;
        let set = add(TV_AT, [0.0, CABINET.2, 0.0]);
        let chain = [DISCO.0[0], DISCO.0[1] + DISCO.1, DISCO.0[2]];
        let boxes = [
            (foot, (half, half), high, turn, WHITE, false),
            (TV_AT, (CABINET.0, CABINET.1), CABINET.2, self.tv_turn, WOOD, false),
            (set, (SET.0, SET.1), SET.2, self.tv_turn, PLASTIC, true),
            (chain, (0.012, 0.012), HIGH - chain[1], 0.0, [0.35; 3], false),
        ];
        for (foot, half, high, turn, albedo, screen) in boxes {
            if let Some((along, n, p)) = boxed(o, d, foot, half, high, turn).filter(|(along, ..)| closer(&best, limit, *along)) {
                let glow = if screen && n[2] > 0.5 && p[0].abs() <= SCREEN.0 && (SCREEN.1..=SCREEN.2).contains(&p[1]) {
                    bars((p[0] + SCREEN.0) / (2.0 * SCREEN.0), (SCREEN.2 - p[1]) / (SCREEN.2 - SCREEN.1))
                } else {
                    [0.0; 3]
                };
                met!(Met { glow, ..Met::matte(along, turned(n, turn), albedo) });
            }
        }
        // The picture lights: their brass, and their tubes, glowing underneath; only for a ray that comes as high as they are.
        let most = best.as_ref().map_or(limit.min(1e3), |b| b.along.min(1e3));
        let (y0, y1) = (o[1], o[1] + d[1] * most);
        let high = y0.max(y1) >= TUBE_HIGH - TUBE_R - 0.01 && y0.min(y1) <= TUBE_HIGH + PLATE.3 + PLATE.1 + 0.01;
        for (wall, f) in WALLS.iter().zip(&self.fixtures).filter(|(w, _)| high && !(self.open && w.side == 5)) {
            if !passes(o, d, f.lo, f.hi, most) {
                continue;
            }
            for (foot, half, high) in f.boxes {
                if let Some((along, n, _)) = boxed(o, d, foot, half, high, 0.0).filter(|(along, ..)| closer(&best, limit, *along)) {
                    met!(Met { kind: Kind::Mirror(BRASS, BRUSHED), ..Met::matte(along, n, [0.0; 3]) });
                }
            }
            if let Some((along, n)) = rod(o, d, f.tube, wall.along, TUBE_R, TUBE_HALF).filter(|(along, _)| closer(&best, limit, *along)) {
                let p = add(o, mul(d, along));
                let glows = n[1] < -1e-9 && ((-wall.out * n[wall.axis]).atan2(-n[1]) - AIM).abs() <= SPREAD && (p[wall.along] - wall.mid).abs() <= GLOW_HALF;
                met!(if glows { Met::glowing(along, n, PICTURE_GLOW) } else { Met { kind: Kind::Mirror(BRASS, BRUSHED), ..Met::matte(along, n, [0.0; 3]) } });
            }
        }
        // Whitted's balls, and the disco ball.
        if let Some((along, out)) = ball(o, d, GLASS).filter(|(along, _)| closer(&best, limit, *along)) {
            let inside = dot(d, out) > 0.0;
            met!(Met { kind: Kind::Glass { inside }, ..Met::matte(along, if inside { mul(out, -1.0) } else { out }, [0.0; 3]) });
        }
        if let Some((along, out)) = ball(o, d, CHROME).filter(|(along, _)| closer(&best, limit, *along)) {
            met!(Met { kind: Kind::Mirror(CHROME_GIVES, 0.0), ..Met::matte(along, out, [0.0; 3]) });
        }
        if let Some((along, out)) = ball(o, d, DISCO).filter(|(along, _)| closer(&best, limit, *along)) {
            met!(match facet(out) {
                // A tile turned so far that the ray would bounce back into the ball is the grout's, as near as matters.
                Some(tile) if dot(d, tile) < 0.0 => Met { kind: Kind::Mirror(DISCO_GIVES, 0.0), ..Met::matte(along, tile, [0.0; 3]) },
                _ => Met::matte(along, out, [0.03; 3]),
            });
        }
        if let Some((along, n)) = self.pot.hit(o, d, best.as_ref().map_or(limit, |b| b.along), any) {
            met!(Met::matte(along, if dot(n, d) > 0.0 { mul(n, -1.0) } else { n }, POT));
        }
        best
    }

    /// The light coming straight to `at` (on something matte facing `n`): from a point of the ceiling's light, from a point of each
    /// picture light's glow, and from a cell of the TV's screen, each dealt at random, as much as they'd give were they all like it.
    fn lit(&self, at: V, n: V, dice: &mut Dice) -> V {
        let mut on = [0.0; 3];
        let (lamp, hx, hz) = LAMP;
        let from = [lamp[0] + (2.0 * dice.next() - 1.0) * hx, lamp[1], lamp[2] + (2.0 * dice.next() - 1.0) * hz];
        let to = sub(from, at);
        let far = dot(to, to).sqrt();
        let w = mul(to, 1.0 / far);
        let (here, there) = (dot(n, w), w[1]);
        if here > 0.0 && there > 0.0 && !self.blocked(at, w, far - 1e-3) {
            on = add(on, mul(GLOW, here * there * 4.0 * hx * hz / (far * far)));
        }
        for (wall, f) in WALLS.iter().zip(&self.fixtures).filter(|(w, _)| !(self.open && w.side == 5)) {
            let a = AIM + SPREAD * (2.0 * dice.next() - 1.0);
            let mut gn = [0.0; 3];
            gn[wall.axis] = -wall.out * a.sin();
            gn[1] = -a.cos();
            let mut from = add(f.tube, mul(gn, TUBE_R));
            from[wall.along] += GLOW_HALF * (2.0 * dice.next() - 1.0);
            let to = sub(from, at);
            let far = dot(to, to).sqrt();
            let w = mul(to, 1.0 / far);
            let (here, there) = (dot(n, w), -dot(gn, w));
            // How much of it its reflector lets come this way.
            let (out, down) = (-w[wall.axis] * wall.out, w[1]);
            let let_by = if down > 0.0 { beamed(out / down) } else { 0.0 };
            if here > 0.0 && there > 0.0 && let_by > 0.0 && !self.blocked(at, w, far - 1e-3) {
                on = add(on, mul(PICTURE_GLOW, let_by * here * there * GLOW_AREA / (far * far)));
            }
        }
        let Some(all) = self.dealt.last().copied().filter(|all| *all > 0.0) else { return on };
        let pick = dice.next() * all;
        let i = self.dealt.partition_point(|s| *s < pick).min(self.glows.len() - 1);
        let g = &self.glows[i];
        let chance = (self.dealt[i] - if i > 0 { self.dealt[i - 1] } else { 0.0 }) / all;
        let to = sub(g.p, at);
        let far = dot(to, to).sqrt();
        let w = mul(to, 1.0 / far);
        let (here, there) = (dot(n, w), -dot(g.n, w));
        if here > 0.0 && there > 0.0 && chance > 0.0 && !self.blocked(at, w, far - 1e-3) {
            let got = mul(g.light, here * there * g.area / (far * far) / chance);
            let most = got.iter().copied().fold(0.0, f64::max);
            on = add(on, if most > GLOW_MOST { mul(got, GLOW_MOST / most) } else { got });
        }
        on
    }
}

/// What the balls throw onto the room's sides (`SIDES`): the light on each of a side's `CELL` cells, across then up.
#[derive(Clone)]
struct Caustics {
    sides: Vec<Vec<[f32; 3]>>,
}

/// How many cells a side has across and up.
fn cells(k: usize) -> (usize, usize) {
    let (_, _, _, a, b) = SIDES[k];
    ((SPAN[a] / CELL).ceil() as usize, (SPAN[b] / CELL).ceil() as usize)
}

/// Which of side `k`'s cells `p` is in.
fn cell_of(k: usize, p: V) -> usize {
    let (_, _, _, a, b) = SIDES[k];
    let (across, up) = cells(k);
    let u = (((p[a] - LOW[a]) / CELL).max(0.0) as usize).min(across - 1);
    let v = (((p[b] - LOW[b]) / CELL).max(0.0) as usize).min(up - 1);
    v * across + u
}

impl Caustics {
    fn none() -> Caustics {
        Caustics { sides: (0..6).map(|k| vec![[0.0; 3]; cells(k).0 * cells(k).1]).collect() }
    }

    fn at(&self, k: usize, p: V) -> V {
        self.sides[k][cell_of(k, p)].map(f64::from)
    }
}

/// A small generator of numbers that look random, the same from the same seed (never the PC's own randomness: the map's made
/// the same to the byte each time).
#[derive(Clone, Copy)]
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> f64 {
        // SplitMix64.
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        (z >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// A direction about `n`, as many as there's light coming in along each (as a matte surface gathers it).
fn bounce(n: V, dice: &mut Dice) -> V {
    let (a, r) = (std::f64::consts::TAU * dice.next(), dice.next().sqrt());
    let (x, y, z) = (r * a.cos(), r * a.sin(), (1.0 - r * r).max(0.0).sqrt());
    let other = if n[0].abs() > 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] };
    let t = norm(cross(other, n));
    let b = cross(n, t);
    norm(add(add(mul(t, x), mul(b, y)), mul(n, z)))
}

/// The way on off a mirror for a ray along `d` meeting it where it faces `n` (toward the ray): as a mirror gives it back, or,
/// `rough`, strayed that far at random (brushed metal's), kept off the surface.
fn mirrored(d: V, n: V, rough: f64, dice: &mut Dice) -> V {
    let r = sub(d, mul(n, 2.0 * dot(d, n)));
    if rough <= 0.0 {
        return r;
    }
    // A point in the ball of radius 1, dealt evenly.
    let s = loop {
        let s = [2.0 * dice.next() - 1.0, 2.0 * dice.next() - 1.0, 2.0 * dice.next() - 1.0];
        if dot(s, s) <= 1.0 {
            break s;
        }
    };
    let way = norm(add(r, mul(s, rough)));
    let off = dot(way, n);
    if off > 0.0 { way } else { sub(way, mul(n, 2.0 * off)) }
}

/// The way on through glass for a ray along `d` meeting it where it faces `n` (toward the ray), on its way out of it (`inside`)
/// or in: given back as by a mirror as often as Fresnel says (Schlick's), at random, or bent through; and which way off the
/// surface the ray goes on from (to start it a little off it).
fn through_glass(d: V, n: V, inside: bool, dice: &mut Dice) -> (V, V) {
    let eta = if inside { GLASS_INDEX } else { 1.0 / GLASS_INDEX };
    let cos_in = -dot(d, n);
    let sin_out = eta * eta * (1.0 - cos_in * cos_in);
    let r0 = ((1.0 - GLASS_INDEX) / (1.0 + GLASS_INDEX)).powi(2);
    if sin_out > 1.0 || dice.next() < r0 + (1.0 - r0) * (1.0 - cos_in).powi(5) {
        return (sub(d, mul(n, 2.0 * dot(d, n))), n);
    }
    let cos_out = (1.0 - sin_out).sqrt();
    (norm(add(mul(d, eta), mul(n, eta * cos_in - cos_out))), mul(n, -1.0))
}

/// The light coming along `d` to `o`, by one path.
fn light_along(scene: &Scene, o: V, d: V, dice: &mut Dice) -> V {
    let (mut o, mut d) = (o, d);
    let (mut carried, mut got) = ([1.0; 3], [0.0; 3]);
    // Whether it's come straight, or by mirrors and glass only: then what glows is seen as it is. After anything matte, what's
    // come from a light straight, or by the balls, is counted there already (`Scene::lit`, `Caustics`).
    let mut straight = true;
    for _ in 0..BOUNCES {
        let Some(met) = scene.meet(o, d) else { break };
        if straight {
            got = add(got, times(carried, met.glow));
        }
        let hit = add(o, mul(d, met.along));
        match met.kind {
            Kind::Mirror(gives, rough) => {
                carried = times(carried, gives);
                d = mirrored(d, met.n, rough, dice);
                o = add(hit, mul(met.n, 1e-5));
            }
            Kind::Glass { inside } => {
                let (on, off) = through_glass(d, met.n, inside, dice);
                d = on;
                o = add(hit, mul(off, 1e-5));
            }
            Kind::Matte => {
                if met.albedo == [0.0; 3] {
                    break;
                }
                let at = add(hit, mul(met.n, 1e-5));
                let mut on = scene.lit(at, met.n, dice);
                if let Some(k) = met.side {
                    on = add(on, scene.caustics.at(k, hit));
                }
                got = add(got, mul(times(carried, times(met.albedo, on)), 1.0 / PI));
                carried = times(carried, met.albedo);
                straight = false;
                o = at;
                d = bounce(met.n, dice);
            }
        }
    }
    got
}

/// Where photons are fired from: the ceiling's light, or a pin spot.
#[derive(Clone, Copy)]
enum Source {
    Lamp,
    Pin(usize),
}

impl Source {
    /// A point of it dealt at random, which way it faces there, its light, and how big it is.
    fn dealt(self, dice: &mut Dice) -> (V, V, V, f64) {
        match self {
            Source::Lamp => {
                let (lamp, hx, hz) = LAMP;
                let p = [lamp[0] + (2.0 * dice.next() - 1.0) * hx, lamp[1], lamp[2] + (2.0 * dice.next() - 1.0) * hz];
                (p, [0.0, -1.0, 0.0], GLOW, 4.0 * hx * hz)
            }
            Source::Pin(k) => {
                let n = norm(sub(DISCO.0, PINS[k]));
                let other = if n[0].abs() > 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] };
                let t = norm(cross(other, n));
                let b = cross(n, t);
                let (r, a) = (PIN_SIZE * dice.next().sqrt(), TAU * dice.next());
                (add(PINS[k], add(mul(t, r * a.cos()), mul(b, r * a.sin()))), n, [PIN_GLOW; 3], PI * PIN_SIZE * PIN_SIZE)
            }
        }
    }
}

/// Each photon's light is kept in whole numbers of this much, so that the cells' sums are the same in whatever order they come.
const GRAIN: f64 = 1.0 / (1u64 << 40) as f64;

/// Light from the lamps fired at the balls (from the ceiling's light at the glass ball, from the pin spots at the disco ball) and
/// followed off mirrors and through glass to where it first lands on the room's sides: what each cell gets, spread a little
/// over those round it. Only what's come by a ball: what comes straight, the paths find for themselves.
fn caustics(scene: &Scene, progress: &Progress) -> Caustics {
    let jobs = [(Source::Lamp, GLASS, PHOTONS_GLASS), (Source::Pin(0), DISCO, PHOTONS_PIN), (Source::Pin(1), DISCO, PHOTONS_PIN)];
    let sums: Vec<Vec<std::sync::atomic::AtomicU64>> = (0..6).map(|k| (0..cells(k).0 * cells(k).1 * 3).map(|_| std::sync::atomic::AtomicU64::new(0)).collect()).collect();
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get()).min(4);
    std::thread::scope(|scope| {
        for t in 0..threads {
            let sums = &sums;
            scope.spawn(move || {
                for (j, (source, target, many)) in jobs.iter().enumerate() {
                    for i in (t..*many).step_by(threads) {
                        if i % 4096 < threads {
                            progress.photons.fetch_add(4096, Ordering::Relaxed);
                        }
                        // Each photon's own dice, from which it is: the same each time, however many threads.
                        let mut dice = Dice(((j as u64) << 40) ^ (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
                        if let Some((k, at, light)) = photon(scene, *source, *target, *many, &mut dice) {
                            let cell = cell_of(k, at);
                            for (c, l) in light.iter().enumerate() {
                                sums[k][cell * 3 + c].fetch_add((l / (CELL * CELL) / GRAIN).round() as u64, std::sync::atomic::Ordering::Relaxed);
                            }
                        }
                    }
                }
            });
        }
    });
    // Spread over the cells round each: a quarter to each side, a sixteenth to each corner, across and up.
    let mut out = Caustics::none();
    for (k, side) in out.sides.iter_mut().enumerate() {
        let (across, up) = cells(k);
        let got = |u: usize, v: usize, c: usize| sums[k][(v * across + u) * 3 + c].load(std::sync::atomic::Ordering::Relaxed) as f64 * GRAIN;
        for v in 0..up {
            for u in 0..across {
                let mut light = [0.0f64; 3];
                for dv in [-1i64, 0, 1] {
                    for du in [-1i64, 0, 1] {
                        let (uu, vv) = ((u as i64 + du).clamp(0, across as i64 - 1) as usize, (v as i64 + dv).clamp(0, up as i64 - 1) as usize);
                        let w = (2.0 - du.abs() as f64) * (2.0 - dv.abs() as f64) / 16.0;
                        for (c, l) in light.iter_mut().enumerate() {
                            *l += got(uu, vv, c) * w;
                        }
                    }
                }
                side[v * across + u] = light.map(|l| l as f32);
            }
        }
    }
    out
}

/// One photon, one of `many` fired from `source` at the ball `target`: which side it lands on, where, and the light it brings
/// (None if it doesn't come by a ball, or never lands).
fn photon(scene: &Scene, source: Source, (c, r): (V, f64), many: usize, dice: &mut Dice) -> Option<(usize, V, V)> {
    let (from, faces, light, area) = source.dealt(dice);
    // A way dealt evenly within the cone the ball fills, seen from there.
    let axis = sub(c, from);
    let far = dot(axis, axis).sqrt();
    let axis = mul(axis, 1.0 / far);
    let cos_most = (1.0 - (r / far).powi(2)).max(0.0).sqrt();
    let cos_a = 1.0 - dice.next() * (1.0 - cos_most);
    let sin_a = (1.0 - cos_a * cos_a).max(0.0).sqrt();
    let turn = TAU * dice.next();
    let other = if axis[0].abs() > 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] };
    let t = norm(cross(other, axis));
    let b = cross(axis, t);
    let mut d = norm(add(add(mul(t, sin_a * turn.cos()), mul(b, sin_a * turn.sin())), mul(axis, cos_a)));
    let out = dot(faces, d);
    if out <= 0.0 {
        return None;
    }
    // Its share of all the light the source sends into the cone.
    let mut light = mul(light, out * area * TAU * (1.0 - cos_most) / many as f64);
    let (mut o, mut bent) = (from, false);
    for _ in 0..12 {
        let met = scene.meet(o, d)?;
        let hit = add(o, mul(d, met.along));
        match met.kind {
            Kind::Mirror(gives, rough) => {
                light = times(light, gives);
                d = mirrored(d, met.n, rough, dice);
                o = add(hit, mul(met.n, 1e-5));
            }
            Kind::Glass { inside } => {
                let (on, off) = through_glass(d, met.n, inside, dice);
                d = on;
                o = add(hit, mul(off, 1e-5));
            }
            Kind::Matte => return if bent { met.side.map(|k| (k, hit, light)) } else { None },
        }
        bent = true;
    }
    None
}

/// Lena's file: the USC-SIPI test image 4.2.04 as CMU's "The Lenna Story" had it (`lena_std.tif`), as the Internet Archive
/// kept it (lenna.org's, kept in 2018, is the same to the byte; lenna.org itself shows programs a page that checks for robots,
/// CMU's page has gone, and USC-SIPI no longer gives her out): where it's fetched from, the page it was on, its name, length and
/// SHA-256. It's Playboy's picture, which it never gave out, only let be.
pub const LENA_URL: &str = "https://web.archive.org/web/20110623111929id_/http://www.cs.cmu.edu/~chuck/lennapg/lena_std.tif";
pub const LENA_PAGE: &str = "https://web.archive.org/web/20110623111929/http://www.cs.cmu.edu/~chuck/lennapg/";
pub const LENA_NAME: &str = "lena_std.tif";
pub const LENA_BYTES: u64 = 786_572;
pub const LENA_SHA256: &str = "c056da23302d2fb0d946e7ffa11e0d94618224193ff6e2f78ef8097bb8a3569b";

std::thread_local! {
    /// How many rays this thread's cast since it last said (`Progress::rays`).
    static RAYS: Cell<u64> = const { Cell::new(0) };
}

/// Newell's teapot, its 28 patches' control points, 4 by 4 each, as Frank Crow posted them.
const TEAPOT: &str = include_str!("../data/teapot.pts");

/// What's done so far, for the window that shows it being traced: as many as are done of each, counted as they're done. Each
/// thread adds what it's done as it goes; whoever shows it reads them when it likes.
#[derive(Default)]
pub struct Progress {
    /// Photons fired, of `PHOTONS`.
    pub photons: AtomicU64,
    /// Texels traced, of `TEXELS`.
    pub texels: AtomicU64,
    /// Rays cast: each path's every bounce and every look toward a light.
    pub rays: AtomicU64,
    /// The photograph's pixels taken, of `PHOTO_PIXELS`.
    pub pixels: AtomicU64,
    /// Whether to stop as soon as it can, what's half done dropped: only a race's (`race`) is ever told to.
    pub stop: AtomicBool,
}

/// What it does, for whoever shows it being done: texels across a face, looks a texel, paths a look, bounces a path at most,
/// photons fired, how many texels in all, the teapot's triangles, and how many threads it works on.
pub const SIZE_ACROSS: usize = SIZE;
pub const LOOKS: usize = FINE * FINE;
/// It's traced in rounds: each a look more at every texel of the room (`PATHS_A_LOOK` paths), then `PHOTO_PATHS_A_ROUND` paths
/// more through every pixel of the photograph. `ROUNDS` of them make the quality wanted (`LOOKS` looks a texel, `PHOTO_PATHS`
/// paths a pixel); after them, it goes on, a round at a time, for as long as it's asked to at least (`Effort`).
pub const ROUNDS: usize = LOOKS;
pub const PHOTO_PATHS_A_ROUND: usize = PHOTO_PATHS / ROUNDS;
/// How long a trace somebody's watching goes on for at least, a round more at a time, once it's done its rounds: a fast PC's
/// time, spent on a better room.
pub const WATCHED_FOR: Duration = Duration::from_secs(30);
pub const PATHS_A_LOOK: usize = PATHS;
pub const BOUNCES_MOST: usize = BOUNCES;
pub const PHOTONS: u64 = (PHOTONS_GLASS + 2 * PHOTONS_PIN) as u64;
pub const TEXELS: u64 = (6 * SIZE * SIZE) as u64;
pub const TRIANGLES: usize = 28 * CUTS * CUTS * 2;

/// The photograph: how many pixels across and down, how many in all, and how many paths a pixel (each through a point of it
/// dealt at random). How much of the light's gathered into its 0 to 1: more than the cube map's, as the box open lets light
/// out, and a photograph's to look at, not a black jacket's shine.
pub const PHOTO_W: usize = 768;
pub const PHOTO_H: usize = 432;
pub const PHOTO_PIXELS: u64 = (PHOTO_W * PHOTO_H) as u64;
pub const PHOTO_PATHS: usize = 40;
const PHOTO_EXPOSE: f64 = 3.0;

/// Where the photograph's taken from, where it looks, and its field of view up and down, in degrees: Cornell's camera's, 39.3°,
/// as far out in front of the box as fits its height in it (and a little round it), at the middle of that, looking straight in.
/// Its picture's right is toward +x (the green wall), as a camera's is in a world whose x, y and z go as the right hand's
/// thumb and fingers do: Direct3D's and P&D's go as the left's, and theirs, looking this way, is toward -x.
pub fn photo_camera() -> ([f64; 3], [f64; 3], f64) {
    let fov = 39.3f64;
    let back = HIGH / 2.0 * 1.02 / (fov.to_radians() / 2.0).tan();
    ([0.0, HIGH / 2.0, back], [0.0, HIGH / 2.0, back - 1.0], fov)
}

/// The room traced: every size of its cube map (each its texels' light, three numbers each, a face after another) and its file;
/// the photograph (`PHOTO_W` by `PHOTO_H`, three sRGB bytes a pixel, a row after another from its top left); and Lena as the
/// walls show her (`lena_rgb`).
pub struct Traced {
    pub levels: Vec<Vec<f32>>,
    pub room: Vec<u8>,
    pub photo: Vec<u8>,
    pub lena: Vec<u8>,
}

/// How many threads it works on: as many as the PC has, four at most.
pub fn threads() -> usize {
    std::thread::available_parallelism().map_or(2, |n| n.get()).min(4)
}

/// How hard it's traced: on how many threads, and for how long at least. However long that is, it takes its rounds (`ROUNDS`);
/// with time to spare, it goes on a round more at a time till it's been at it that long.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Effort {
    pub threads: usize,
    pub at_least: Duration,
}

impl Effort {
    /// Its rounds and no more, on four threads at most (`threads`): the same to the byte every time. For a trace nobody's
    /// watching, and for the dev tool's.
    pub fn quiet() -> Effort {
        Effort { threads: threads(), at_least: Duration::ZERO }
    }

    /// For a trace somebody's sitting watching: on every thread there is, and for `WATCHED_FOR` at least.
    pub fn watched() -> Effort {
        Effort { threads: std::thread::available_parallelism().map_or(2, |n| n.get()), at_least: WATCHED_FOR }
    }
}

/// Where in a texel its `k`th look is, past the first `LOOKS` (a grid of them): spread as evenly over it as can be, however many
/// there are (Roberts' R2).
fn spread(k: usize) -> (f64, f64) {
    const G: f64 = 1.324_717_957_244_746;
    ((0.5 + k as f64 / G).fract(), (0.5 + k as f64 / (G * G)).fract())
}

/// The light in the room as it looks from `FROM` along `d`: `PATHS` paths, each with its own dice from its direction (the same
/// each time), kept as light, 0 to 1, rolled off toward white rather than clipped.
fn looked(scene: &Scene, d: V, out: &mut [f32]) -> f32 {
    let d = norm(d);
    let seed = d.iter().fold(0x5EED_u64, |h, v| (h ^ v.to_bits()).wrapping_mul(0x100_0000_01B3));
    let mut dice = Dice(seed);
    let mut sum = [0.0; 3];
    for _ in 0..PATHS {
        sum = add(sum, light_along(scene, FROM, d, &mut dice));
    }
    for (c, s) in out.iter_mut().zip(sum) {
        let l = s / PATHS as f64 * EXPOSE;
        *c = (l / (1.0 + l * 0.25)).min(1.0) as f32;
    }
    1.0
}

/// The room traced, with `lena` (`lena`'s) on its walls, and photographed. `progress` says how far along it is as it goes, and
/// `rows` is told each row as it's done, for showing it being traced: which (0 to 5, the cube map's faces, as Direct3D numbers
/// them; 6, the photograph), which row, and its light, three numbers 0 to 1 each.
/// In rounds (`ROUNDS`, and more as `effort` says), each a look more at every texel of the room and paths more through every
/// pixel of the photograph: the first `ROUNDS` give what taking them all at once would, to the byte. `progress.texels` and
/// `.pixels` count every round's.
pub fn render(lena: Vec<V>, effort: Effort, progress: &Progress, rows: &(dyn Fn(usize, usize, &[f32]) + Sync)) -> Traced {
    let started = Instant::now();
    let shown = lena_rgb(&lena);
    let patches = patches(TEAPOT).expect("the teapot's patches are as they were posted");
    let scene = Scene::new(Tree::of(teapot(&patches, CUTS)), lena);
    let scene = Scene { caustics: caustics(&scene, progress), ..scene };
    progress.photons.store(PHOTONS, Ordering::Relaxed);
    let open = Scene { open: true, ..scene.clone() };
    let mut cube = Cube::new(SIZE, 3);
    let mut photo = Photo::new();
    let mut round = 0;
    while round < ROUNDS || started.elapsed() < effort.at_least {
        // The first rounds' looks on a grid, as the room's always been traced; then spread between them.
        cube.look(look_at(round), effort.threads, &|face, y, row| {
            progress.texels.fetch_add(SIZE as u64, Ordering::Relaxed);
            progress.rays.fetch_add(RAYS.with(|r| r.replace(0)), Ordering::Relaxed);
            rows(face, y, row);
        }, &|d, out| looked(&scene, d, out));
        photo.round(&open, effort.threads, progress, &|_| {}, rows);
        round += 1;
    }
    finished(cube, &photo.taken(), shown)
}

/// The room traced as `render` traces it, round after round, on `threads` threads, from `scene` (the one the graphics card's
/// tracing, its photons fired), till `progress.stop` says, and then at once, what's half done dropped: a race with the card,
/// which traces it for real. Only `progress` says how it went: what's done, and the rays it took. Each thread's told which it
/// is by `pin` as it starts, on itself, to pin itself to a processor of its own.
fn race(scene: &Scene, threads: usize, progress: &Progress, pin: &(dyn Fn(usize) + Sync)) {
    let open = Scene { open: true, ..scene.clone() };
    let mut cube = Cube::new(SIZE, 3);
    let mut photo = Photo::new();
    let stopped = || progress.stop.load(Ordering::Relaxed);
    let mut round = 0;
    while !stopped() {
        cube.look_on(look_at(round), threads, pin, &|_, _, _| {
            let rays = RAYS.with(|r| r.replace(0));
            if !stopped() {
                progress.texels.fetch_add(SIZE as u64, Ordering::Relaxed);
                progress.rays.fetch_add(rays, Ordering::Relaxed);
            }
        }, &|d, out| if stopped() { 0.0 } else { looked(scene, d, out) });
        photo.round(&open, threads, progress, pin, &|_, _, _| {});
        round += 1;
    }
}

/// Where in each texel the `round`th round looks: the first `LOOKS` on a grid, as the room's always been traced; then spread
/// between them.
pub fn look_at(round: usize) -> (f64, f64) {
    if round < LOOKS { (((round % FINE) as f64 + 0.5) / FINE as f64, ((round / FINE) as f64 + 0.5) / FINE as f64) } else { spread(round) }
}

/// The room traced, from its cube map's looks and its photograph's light (`Photo::taken`'s), and Lena as the walls show her.
pub fn finished(cube: Cube, photo: &[f32], shown: Vec<u8>) -> Traced {
    let levels = averaged(&cube.sizes());
    let room = colors_file(&levels, SIZE);
    let photo = photo.iter().map(|l| code(*l).round() as u8).collect();
    Traced { levels, room, photo, lena: shown }
}

/// The photograph (`photo_camera`) being taken: each pixel's light gathered so far, its own dice as they've been thrown so far
/// (from which pixel it is: the same each time, however many threads), and how many paths each's had.
struct Photo {
    sums: Vec<V>,
    dice: Vec<Dice>,
    paths: usize,
}

impl Photo {
    fn new() -> Photo {
        let (w, h) = (PHOTO_W, PHOTO_H);
        let dice = (0..w * h).map(|i| Dice(0x9407_0000_0000_0000 ^ ((((i / w) as u64) << 20) | (i % w) as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15))).collect();
        Photo { sums: vec![[0.0; 3]; w * h], dice, paths: 0 }
    }

    /// `PHOTO_PATHS_A_ROUND` paths more through each pixel of `scene` (its front wall off), on `threads` threads. Its rows are
    /// dealt to them in order, so that it's taken from the top down; `rows` is told each as it's done (as 6), as all its paths so
    /// far make it.
    fn round(&mut self, scene: &Scene, threads: usize, progress: &Progress, started: &(dyn Fn(usize) + Sync), rows: &(dyn Fn(usize, usize, &[f32]) + Sync)) {
        let (w, h) = (PHOTO_W, PHOTO_H);
        let (eye, _, fov) = photo_camera();
        let tall = (fov.to_radians() / 2.0).tan();
        let wide = tall * w as f64 / h as f64;
        let paths = self.paths + PHOTO_PATHS_A_ROUND;
        let next = std::sync::Mutex::new(self.sums.chunks_mut(w).zip(self.dice.chunks_mut(w)).enumerate());
        std::thread::scope(|scope| {
            for k in 0..threads.max(1) {
                let next = &next;
                scope.spawn(move || {
                    started(k);
                    while !progress.stop.load(Ordering::Relaxed) {
                        let Some((y, (sums, dice))) = next.lock().expect("the photograph's rows").next() else { break };
                        let mut row = vec![0f32; w * 3];
                        for x in 0..w {
                            let (dice, sum) = (&mut dice[x], &mut sums[x]);
                            for _ in 0..PHOTO_PATHS_A_ROUND {
                                let (sx, sy) = ((x as f64 + dice.next()) / w as f64, (y as f64 + dice.next()) / h as f64);
                                let d = norm([(2.0 * sx - 1.0) * wide, (1.0 - 2.0 * sy) * tall, -1.0]);
                                *sum = add(*sum, light_along(scene, eye, d, dice));
                            }
                            for c in 0..3 {
                                row[x * 3 + c] = toned(sum[c], paths);
                            }
                        }
                        progress.pixels.fetch_add(w as u64, Ordering::Relaxed);
                        progress.rays.fetch_add(RAYS.with(|r| r.replace(0)), Ordering::Relaxed);
                        rows(6, y, &row);
                    }
                });
            }
        });
        self.paths = paths;
    }

    /// As it's been taken: each pixel's light, 0 to 1, three numbers a pixel, a row after another from its top left.
    fn taken(&self) -> Vec<f32> {
        self.sums.iter().flat_map(|s| s.map(|c| toned(c, self.paths))).collect()
    }
}

/// A pixel's light from the sum of `paths` paths' (one of its three numbers), kept as light, 0 to 1, rolled off toward white
/// rather than clipped.
pub fn toned(sum: f64, paths: usize) -> f32 {
    let l = sum / paths as f64 * PHOTO_EXPOSE;
    (l / (1.0 + l * 0.25)).min(1.0) as f32
}

/// Lena as the walls show her (`lena`'s), as sRGB bytes: three a pixel, `LENA_PIXELS` across, a row after another from her top
/// left, her eyes barred. For the room drawn without ray tracing (`plain`).
pub fn lena_rgb(lena: &[V]) -> Vec<u8> {
    lena.iter().flat_map(|p| p.map(|c| code((c / PRINT) as f32).round() as u8)).collect()
}

/// The length of the room's file: its header and every size of its six faces, in BC1.
pub fn file_length() -> usize {
    148 + 6 * (0..=SIZE.trailing_zeros()).map(|k| (SIZE >> k).div_ceil(4).pow(2) * 8).sum::<usize>()
}

/// The room as it is without Lena: a cube map of nothing but the checks a game shows where a texture's missing, magenta and
/// black, `CHECKS` across a face; as long as the traced one's file, in the same form.
pub fn checkers() -> Vec<u8> {
    const CHECKS: usize = 8;
    let magenta = [1.0, 0.0, 1.0];
    let levels: Vec<Vec<f32>> = (0..=SIZE.trailing_zeros())
        .map(|k| {
            let s = SIZE >> k;
            (0..6 * s * s)
                .flat_map(|i| {
                    let (x, y) = (i % s * CHECKS / s, i / s % s * CHECKS / s);
                    if s >= CHECKS && (x + y) % 2 == 0 { magenta } else if s >= CHECKS { [0.0; 3] } else { [0.5, 0.0, 0.5] }
                })
                .collect()
        })
        .collect();
    colors_file(&levels, SIZE)
}

/// Lena's TIFF (the USC-SIPI test image 4.2.04, 512 by 512, as `lena_std.tif` has it: big-endian, one strip of 8-bit red, green
/// and blue, not compressed) as the walls show her: `LENA_PIXELS` across, each the average of the light of the picture's pixels it
/// covers, as a print gives it back; those under the bar over her eyes black. Anything that isn't laid out just so isn't her.
pub fn lena(tiff: &[u8]) -> Result<Vec<V>, String> {
    let (w, h, pixels) = tiff_rgb(tiff)?;
    if w != 512 || h != 512 {
        return Err(format!("{w} by {h}: not her"));
    }
    let k = LENA_PIXELS;
    let part = |i: usize| i as f64 / k as f64;
    let (top, foot, left, right) = LENA_BAR;
    let mut out = Vec::with_capacity(k * k);
    for cy in 0..k {
        for cx in 0..k {
            if part(cy) < foot && part(cy + 1) > top && part(cx) < right && part(cx + 1) > left {
                out.push([0.01; 3]);
                continue;
            }
            let (y0, y1, x0, x1) = (cy * h / k, (cy + 1) * h / k, cx * w / k, (cx + 1) * w / k);
            let mut sum = [0.0; 3];
            for y in y0..y1 {
                for x in x0..x1 {
                    for (c, s) in sum.iter_mut().enumerate() {
                        *s += linear(pixels[(y * w + x) * 3 + c]);
                    }
                }
            }
            let count = ((y1 - y0) * (x1 - x0)) as f64;
            out.push(sum.map(|s| s / count * PRINT));
        }
    }
    Ok(out)
}

/// A TIFF of one strip of 8-bit red, green and blue, not compressed, in either byte order: its width, its height, and its
/// pixels. Nothing else is read: no other layout, and no tag that would point anywhere else.
fn tiff_rgb(b: &[u8]) -> Result<(usize, usize, &[u8]), String> {
    let big = match b.get(..4) {
        Some(b"MM\0*") => true,
        Some(b"II*\0") => false,
        _ => return Err("not a TIFF".into()),
    };
    let u16_at = |at: usize| b.get(at..at + 2).map(|s| if big { u16::from_be_bytes([s[0], s[1]]) } else { u16::from_le_bytes([s[0], s[1]]) });
    let u32_at = |at: usize| b.get(at..at + 4).map(|s| if big { u32::from_be_bytes([s[0], s[1], s[2], s[3]]) } else { u32::from_le_bytes([s[0], s[1], s[2], s[3]]) });
    let ifd = u32_at(4).ok_or("cut short")? as usize;
    let tags = u16_at(ifd).ok_or("cut short")? as usize;
    let (mut w, mut h, mut offset, mut length) = (0usize, 0usize, None, None);
    let (mut bits_ok, mut plain, mut rgb, mut three, mut chunky) = (false, true, false, false, true);
    for i in 0..tags.min(64) {
        let at = ifd + 2 + 12 * i;
        let (tag, kind, count) = (u16_at(at).ok_or("cut short")?, u16_at(at + 2).ok_or("cut short")?, u32_at(at + 4).ok_or("cut short")?);
        // A short or a long, held in the entry itself.
        let one = || -> Option<usize> {
            match (kind, count) {
                (3, 1) => u16_at(at + 8).map(usize::from),
                (4, 1) => u32_at(at + 8).map(|v| v as usize),
                _ => None,
            }
        };
        match tag {
            256 => w = one().ok_or("its width")?,
            257 => h = one().ok_or("its height")?,
            258 => {
                let to = u32_at(at + 8).ok_or("cut short")? as usize;
                bits_ok = kind == 3 && count == 3 && (0..3).all(|c| u16_at(to + 2 * c) == Some(8));
            }
            259 => plain = one() == Some(1),
            262 => rgb = one() == Some(2),
            277 => three = one() == Some(3),
            273 => offset = one(),
            279 => length = one(),
            284 => chunky = one() == Some(1),
            _ => {}
        }
    }
    let (Some(offset), Some(length)) = (offset, length) else { return Err("not one strip".into()) };
    if !(bits_ok && plain && rgb && three && chunky) || w == 0 || h == 0 || length != w * h * 3 {
        return Err("not 8-bit RGB in one plain strip".into());
    }
    let pixels = b.get(offset..offset + length).ok_or("cut short")?;
    Ok((w, h, pixels))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_checkers_file_is_as_long_as_the_traced_one_and_magenta_and_black() {
        let file = checkers();
        assert_eq!(file.len(), file_length());
        // The first block of the first face: one color, magenta in 5:6:5.
        assert_eq!(&file[148..150], &0xF81Fu16.to_le_bytes());
    }

    #[test]
    fn a_tiff_not_laid_out_as_hers_is_refused() {
        assert!(lena(b"not a tiff at all").is_err());
        let mut t = vec![0u8; 8 + 4 * 4 * 3 + 2 + 12 * 9 + 4 + 6];
        t[..4].copy_from_slice(b"MM\0*");
        assert!(lena(&t).is_err(), "no tags");
    }

    #[test]
    fn a_small_tiff_of_hers_reads_and_a_wrong_size_is_refused() {
        // A 4 by 4 picture laid out as hers is: its strip at 8, its tags after it.
        let (w, h) = (4usize, 4usize);
        let mut t = b"MM\0*".to_vec();
        let ifd = 8 + w * h * 3;
        t.extend((ifd as u32).to_be_bytes());
        t.extend((0..w * h * 3).map(|i| (i * 7) as u8));
        let bits_at = ifd + 2 + 12 * 9 + 4;
        let entries: [(u16, u16, u32, u32); 9] = [(256, 3, 1, (w as u32) << 16), (257, 3, 1, (h as u32) << 16), (258, 3, 3, bits_at as u32), (259, 3, 1, 1 << 16), (262, 3, 1, 2 << 16), (273, 4, 1, 8), (277, 3, 1, 3 << 16), (279, 4, 1, (w * h * 3) as u32), (284, 3, 1, 1 << 16)];
        t.extend(9u16.to_be_bytes());
        for (tag, kind, count, value) in entries {
            t.extend(tag.to_be_bytes());
            t.extend(kind.to_be_bytes());
            t.extend(count.to_be_bytes());
            t.extend(value.to_be_bytes());
        }
        t.extend(0u32.to_be_bytes());
        t.extend([0, 8, 0, 8, 0, 8]);
        let (rw, rh, px) = tiff_rgb(&t).expect("it reads");
        assert_eq!((rw, rh, px.len(), px[3]), (4, 4, 48, 21));
        assert!(lena(&t).is_err(), "4 by 4 isn't her");
    }
}
