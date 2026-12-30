//! What's been bought for the park on the shopping channel (`Thing`), each made at the origin, its foot on the ground and its front to -z, so
//! that the channel's turntable (shop/stage.rs) and the park have the same one.
//!
//! In the park they're drawn every picture with what moves, not baked into its light, so one bought or sent back is there or gone at the next.
//! They stand where nobody skates, as the game doesn't know of them.

use std::f32::consts::{PI, TAU};
use std::sync::LazyLock;

use super::super::bumps::{BOOT, PEE, WHITE};
use super::park::quad;
use super::park::face;
use super::rig::{Xf, put};
use super::shade::Body;
use super::signs;
use crate::shop::Thing;
use pms_draw::solid::{Mesh, Rgb, Side, V3, add, all, color, cross, cube, mul, noise, norm, one, sub};

const TUBE: Rgb = [226, 40, 46];
const TUBE_ARMS: Rgb = [240, 196, 40];
const PINK: Rgb = [246, 104, 150];
const PINK_DARK: Rgb = [214, 70, 120];
const LEGS: Rgb = [236, 150, 160];
const GOLD: Rgb = [246, 196, 62];
const GOLD_DARK: Rgb = [176, 118, 24];
const PLINTH: Rgb = [226, 224, 216];
const CEDAR: Rgb = [150, 92, 54];
const CEDAR_DARK: Rgb = [116, 68, 40];
const FOAM: Rgb = [252, 244, 196];
const DUCK: Rgb = [255, 214, 40];
const BEAK: Rgb = [250, 120, 30];
const SAFE: Rgb = [16, 112, 66];
const TUBES: Rgb = [206, 212, 222];
const WEBBING: [Rgb; 2] = [[40, 156, 92], [240, 242, 236]];
const ROCK: Rgb = [92, 80, 74];
const HOT: Rgb = [255, 176, 70];

/// Where each stands in the park, and which way it's turned: three of them along the road's sidewalk, past the railing, clear of its lamps
/// (one every 16 m) and of whoever walks along its kerb; and the tub where it's quiet, behind the north wall's deck, at the promenade's end.
pub(super) const PLACES: [(Thing, V3, f32); 7] = [
    (Thing::TubeMan, [5.5, 0.0, 54.2], 0.0),
    (Thing::HotTub, [18.6, 0.0, 50.4], 1.2),
    (Thing::GoldCrab, [-22.0, 0.0, 54.2], 0.0),
    (Thing::Flamingos, [-8.0, 0.0, 54.2], 0.0),
    // It has its back to the park: it's the road it was put out for, and its head that's turned.
    (Thing::Duck, [-3.3, 0.0, 53.4], PI),
    (Thing::Sign, [1.6, 0.0, 53.2], 0.0),
    (Thing::LawnChair, [10.2, 0.0, 54.4], 0.35),
];

/// The camera that shows `what` to whoever's just bought it, `ago` seconds in: held still but for the least push in, from where there's nothing in
/// the way and the street behind it: along the sidewalk, for most of them.
pub(super) fn opening(what: Thing, ago: f32) -> super::cam::View {
    let (at, high) = (PLACES.iter().find(|p| p.0 == what).map_or([0.0; 3], |p| p.1), size(what).1);
    let (from, fov): (V3, f32) = match what {
        Thing::TubeMan => ([-5.6, 1.5, 3.0], 58.0),
        Thing::HotTub => ([2.9, 2.3, -3.6], 50.0),
        Thing::GoldCrab => ([-1.6, 1.7, -4.4], 48.0),
        Thing::Flamingos => ([-3.5, 1.15, 2.3], 50.0),
        Thing::Duck => ([-5.6, 1.7, 3.4], 58.0),
        Thing::Sign => ([-1.7, 2.1, -5.0], 50.0),
        Thing::LawnChair => ([-1.6, 1.5, -0.7], 50.0),
    };
    let k = 1.0 - 0.012 * ago;
    let eye = [at[0] + from[0] * k, from[1], at[2] + from[2] * k];
    super::cam::View { shoot: super::cam::Shoot::Orbit, eye, look: [at[0], high * 0.55, at[2]], fov, roll: 0.0, fish: 0.0 }
}

/// What some of them go by besides the time.
#[derive(Clone, Copy, Debug)]
pub(crate) struct How {
    /// How full the station's tank is.
    pub full: f32,
    /// Which way the duck's looking, round from where its body is.
    pub look: f32,
    /// How many seconds it is since anybody fell, and the most it's been.
    pub clean: i64,
    pub record: i64,
    /// How long there's been cover for meteors, in ms.
    pub cover: i64,
    /// Near enough for small print.
    pub near: bool,
}

/// The first meteor comes this long after there's cover for it, and the next each this long after the last, in ms.
const FIRST_METEOR: i64 = 40_000;
const METEORS: i64 = 47 * 60_000;
/// How long one takes to come down, from when it's first seen; and how long after it the next chair does, which takes as long as it says here.
const FALLS: i64 = 1_500;
const NEXT_CHAIR: i64 = 9_000;
const CHAIR_FALLS: i64 = 1_400;
/// How many flat chairs there's ever a pile of: it's cleared away at so many.
const PILE: i64 = 64;

/// How long it's had cover when it's shown on the channel: five seconds short of its first.
pub(crate) const SHOWN_COVER: i64 = FIRST_METEOR - 5_000;

/// How many meteors have hit in `cover` ms of being covered for them.
pub(crate) fn hits(cover: i64) -> i64 {
    if cover < FIRST_METEOR { 0 } else { 1 + (cover - FIRST_METEOR) / METEORS }
}

/// How many claims have been paid by `now` (ms on the wall clock): one for every meteor.
pub(crate) fn claims(now: i64) -> i64 {
    crate::shop::since(crate::shop::When::Cover).map_or(0, |since| hits(now - since))
}

/// The most seconds in a row there's been with nobody falling, of those anybody's seen.
static CLEANEST: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);

pub(crate) fn cleanest() -> i64 {
    CLEANEST.load(std::sync::atomic::Ordering::Relaxed)
}

/// How far from its middle each goes, and how high: for whether it's in the picture, and for the turntable's camera.
pub(crate) fn size(thing: Thing) -> (f32, f32) {
    match thing {
        Thing::TubeMan => (2.0, 5.4),
        Thing::HotTub => (1.7, 1.5),
        Thing::GoldCrab => (1.3, 2.7),
        Thing::Flamingos => (1.9, 1.5),
        Thing::Duck => (2.2, 4.2),
        Thing::Sign => (1.5, 3.5),
        Thing::LawnChair => (0.75, 1.15),
    }
}

/// A ball at `at`, `r` round each way, of `n` facets round and `m` from its foot to its top, lit as if it were round; made with `xf` over it.
pub(crate) fn ball(at: V3, r: V3, (n, m): (usize, usize), c: Rgb, xf: &Xf, out: &mut Mesh) {
    let way = |i: usize, j: usize| {
        let (sin, cos) = (i as f32 / n as f32 * TAU).sin_cos();
        let (up, round) = (j as f32 / m as f32 * PI - PI / 2.0).sin_cos();
        [cos * round, up, sin * round]
    };
    let there = |w: V3| xf.pt(add(at, [w[0] * r[0], w[1] * r[1], w[2] * r[2]]));
    let mat = color(c).bent([2.0 * (PI / n as f32).tan(), 2.0 * (PI / 2.0 / m as f32).tan()]);
    for j in 0..m {
        for i in 0..n {
            let (a, b, c, d) = (way(i, j), way(i + 1, j), way(i + 1, j + 1), way(i, j + 1));
            let mid = add(add(a, b), add(c, d));
            let n = xf.dir([mid[0] / r[0], mid[1] / r[1], mid[2] / r[2]]);
            // Its first two corners aren't the ones that meet at its foot.
            let pts = if j == 0 { [d, c, b, a] } else { [a, b, c, d] }.map(there);
            out.push(face(pts, n, mat));
        }
    }
}

/// A round limb of `n` sides from `a`, `ra` round, to `b`, `rb` round.
pub(crate) fn limb((a, ra): (V3, f32), (b, rb): (V3, f32), n: usize, c: Rgb, out: &mut Mesh) {
    let along = norm(sub(b, a));
    let side = norm(cross(along, if along[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] }));
    let up = cross(side, along);
    let way = |i: usize| {
        let (sin, cos) = (i as f32 / n as f32 * TAU).sin_cos();
        add(mul(side, cos), mul(up, sin))
    };
    for i in 0..n {
        let (p, q) = (way(i), way(i + 1));
        out.push(quad([add(a, mul(p, ra)), add(a, mul(q, ra)), add(b, mul(q, rb)), add(b, mul(p, rb))], norm(add(p, q)), c));
    }
}

/// The same, its sides shaded into one another.
fn neck(from: (V3, f32), to: (V3, f32), n: usize, c: Rgb, out: &mut Mesh) {
    let mut sides: Mesh = Vec::new();
    limb(from, to, n, c, &mut sides);
    out.extend(sides.into_iter().map(|f| pms_draw::solid::Face { mat: f.mat.bent([2.0 * (PI / n as f32).tan(), 0.0]), ..f }));
}

/// The tube man's spine at `t` seconds, from his fan up: it leans one way, then doubles over the other, slower than he would down here, as
/// everything falls up there. And how round he is at each.
fn spine(t: f32) -> [(V3, f32); 9] {
    let mut at = [0.0, 0.55, 0.0];
    std::array::from_fn(|i| {
        let k = i as f32 / 8.0;
        if i > 0 {
            // Each length of him leans a little more than the one under it, a little later.
            let lean = (t * 1.25 - k * 2.2).sin() * 0.62 * k + (t * 2.9 - k * 5.0).sin() * 0.3 * k;
            let nod = (t * 0.83 - k * 1.7).sin() * 0.45 * k;
            at = add(at, mul(norm([lean.sin(), lean.cos().max(0.25), nod.sin()]), 0.56));
        }
        (at, 0.36 - 0.1 * k)
    })
}

fn tube_man(t: f32, out: &mut Mesh) {
    out.extend(cube([-0.55, 0.0, -0.45], [0.55, 0.5, 0.45], one(Side::Top, color(BOOT), color([64, 68, 80])), false));
    out.extend(cube([-0.4, 0.5, -0.4], [0.4, 0.58, 0.4], all(color(BOOT)), false));
    let s = spine(t);
    for two in s.windows(2) {
        limb(two[0], two[1], 8, TUBE, out);
    }
    // His arms, from near the top, thrown about by where he's going.
    let shoulder = s[6].0;
    for (k, way) in [(0.0f32, -1.0f32), (1.7, 1.0)] {
        let up = (t * 2.3 + k).sin() * 0.75 + 0.35;
        let elbow = add(shoulder, [way * 0.72, up * 0.5, 0.0]);
        let hand = add(elbow, [way * 0.5, (t * 3.1 + k * 2.0).sin() * 0.7, (t * 1.9 + k).sin() * 0.25]);
        limb((shoulder, 0.17), (elbow, 0.14), 6, TUBE, out);
        limb((elbow, 0.14), (hand, 0.1), 6, TUBE, out);
        // What's at the end of them, streaming.
        for f in [-0.22f32, 0.0, 0.22] {
            limb((hand, 0.05), (add(hand, [way * 0.34, f + (t * 4.0 + f * 9.0).sin() * 0.12, f * 0.4]), 0.02), 4, TUBE_ARMS, out);
        }
    }
    // His face, on the front of the length under the top; and his hair, which is more of the same.
    let ((a, ra), (b, _)) = (s[7], s[8]);
    let up = norm(sub(b, a));
    let front = norm(cross(norm(cross([0.0, 0.0, -1.0], up)), up));
    let front = if front[2] > 0.0 { mul(front, -1.0) } else { front };
    let across = cross(up, front);
    let on = |x: f32, y: f32| add(add(a, mul(front, ra * 1.02)), add(mul(across, x), mul(up, y)));
    let patch = |x: f32, y: f32, w: f32, h: f32, c: Rgb, out: &mut Mesh| out.push(quad([on(x - w, y - h), on(x + w, y - h), on(x + w, y + h), on(x - w, y + h)], front, c));
    for x in [-0.12f32, 0.12] {
        patch(x, 0.36, 0.075, 0.1, WHITE, out);
        let at = |c: V3| add(c, mul(front, 0.012));
        let eye = [on(x - 0.03, 0.3), on(x + 0.03, 0.3), on(x + 0.03, 0.4), on(x - 0.03, 0.4)].map(at);
        out.push(quad(eye, front, BOOT));
    }
    patch(0.0, 0.12, 0.15, 0.055, BOOT, out);
    patch(0.0, 0.135, 0.12, 0.022, WHITE, out);
    for f in [-0.2f32, -0.07, 0.07, 0.2] {
        limb((b, 0.05), (add(b, [f + (t * 3.7 + f * 11.0).sin() * 0.1, 0.42, f * 0.3]), 0.02), 4, TUBE_ARMS, out);
    }
}

/// The tub, `full` (0 to 1) of what it's sold with: as full as the station's own tank.
fn hot_tub(t: f32, full: f32, out: &mut Mesh) {
    const N: usize = 14;
    let (r, inside, high) = (1.45f32, 1.25f32, 0.95f32);
    let at = |i: usize, r: f32, y: f32| {
        let (sin, cos) = (i as f32 / N as f32 * TAU).sin_cos();
        [cos * r, y, sin * r]
    };
    let deep = 0.12 + (high - 0.2) * full.clamp(0.0, 1.0);
    for i in 0..N {
        let (sin, cos) = ((i as f32 + 0.5) / N as f32 * TAU).sin_cos();
        let (j, c) = (i + 1, if i % 2 == 0 { CEDAR } else { CEDAR_DARK });
        out.push(quad([at(i, r, 0.0), at(j, r, 0.0), at(j, r, high), at(i, r, high)], [cos, 0.0, sin], c));
        out.push(quad([at(i, inside, deep), at(j, inside, deep), at(j, inside, high), at(i, inside, high)], [-cos, 0.0, -sin], CEDAR));
        out.push(quad([at(i, inside, high), at(j, inside, high), at(j, r + 0.05, high), at(i, r + 0.05, high)], [0.0, 1.0, 0.0], CEDAR));
        // The hoops round it.
        for y in [0.18f32, 0.68] {
            out.push(quad([at(i, r + 0.02, y), at(j, r + 0.02, y), at(j, r + 0.02, y + 0.07), at(i, r + 0.02, y + 0.07)], [cos, 0.0, sin], [120, 124, 136]));
        }
        out.push(quad([[0.0, deep, 0.0], at(i, inside, deep), at(j, inside, deep), [0.0, deep, 0.0]], [0.0, 1.0, 0.0], PEE));
    }
    // The sight glass on its front, which says how full it is to whoever's looking at it from the ground.
    let front = -r * (PI / N as f32).cos() - 0.03;
    out.extend(cube([-0.13, 0.08, front - 0.02], [0.13, high - 0.03, front + 0.06], all(color(BOOT)), false));
    out.extend(cube([-0.08, 0.12, front - 0.05], [0.08, high - 0.08, front - 0.02], all(color([214, 226, 232])), false));
    out.extend(cube([-0.08, 0.12, front - 0.07], [0.08, deep.max(0.14), front - 0.05], all(color(PEE)), false));
    // Its jets: froth that comes and goes, and drops that go up a long way before they think better of it, at a sixth of the weight.
    for k in 0..14 {
        let (a, far) = (k as f32 * 2.399, inside * 0.82 * ((k as f32 + 0.5) / 14.0).sqrt());
        let big = 0.05 + 0.07 * (t * 1.7 + k as f32 * 1.3).sin().max(0.0);
        let (x, z) = (a.cos() * far, a.sin() * far);
        out.extend(cube([x - big, deep, z - big], [x + big, deep + 0.05, z + big], all(color(FOAM)), false));
        let up = (t * 0.45 + k as f32 * 0.37).fract();
        if k % 2 == 0 {
            let y = deep + 3.2 * up * (1.0 - up);
            let s = 0.025;
            out.extend(cube([x - s, y - s, z - s], [x + s, y + s, z + s], all(color(PEE)), false));
        }
    }
    // The duck, that goes round.
    let a = t * 0.35;
    let mut duck = cube([-0.16, 0.0, -0.11], [0.16, 0.16, 0.11], all(color(DUCK)), false);
    duck.extend(cube([0.02, 0.16, -0.08], [0.18, 0.32, 0.08], all(color(DUCK)), false));
    duck.extend(cube([0.18, 0.2, -0.045], [0.26, 0.24, 0.045], all(color(BEAK)), false));
    for z in [-0.083f32, 0.083] {
        duck.extend(cube([0.1, 0.24, z - 0.004], [0.14, 0.28, z + 0.004], all(color(BOOT)), false));
    }
    put(&duck, &Xf::at([a.cos() * 0.75, deep + 0.03 * (t * 2.0).sin(), a.sin() * 0.75]).then(Xf::ry(-a - PI / 2.0)), out);
}

/// The crab, in gold, out of blocks a dot of the set's own crab each: on its plinth. Made once.
static CRAB: LazyLock<Mesh> = LazyLock::new(|| {
    let mut out = cube([-0.85, 0.0, -0.5], [0.85, 0.7, 0.5], one(Side::Top, color(WHITE), color(PLINTH)), false);
    out.extend(cube([-0.95, 0.0, -0.6], [0.95, 0.12, 0.6], one(Side::Top, color(WHITE), color(PLINTH)), false));
    out.extend(cube([-0.4, 0.24, -0.51], [0.4, 0.5, -0.5], all(color(GOLD)), false));
    let Some((w, h, mask)) = crate::tv::crab_mask(26) else { return out };
    let dot = 2.2 / w as f32;
    let on = |x: i32, y: i32| x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h && mask[y as usize * w + x as usize] > 120;
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            if !on(x, y) {
                continue;
            }
            let lo = [(x as f32 - w as f32 / 2.0) * dot, 0.7 + (h as i32 - 1 - y) as f32 * dot, -0.22];
            // Only the sides there's nothing against.
            let sides = |s: Side| {
                let bare = match s {
                    Side::Front | Side::Back => true,
                    Side::Left => !on(x - 1, y),
                    Side::Right => !on(x + 1, y),
                    Side::Top => !on(x, y - 1),
                    Side::Bottom => !on(x, y + 1),
                };
                bare.then(|| color(if matches!(s, Side::Front | Side::Back | Side::Top) { GOLD } else { GOLD_DARK }))
            };
            out.extend(cube(lo, [lo[0] + dot, lo[1] + dot, 0.22], sides, false));
        }
    }
    out
});

/// A flamingo, facing `h`, one leg up if `up`; and what it does every so often, which is look round.
fn flamingo(at: V3, h: f32, k: f32, t: f32, out: &mut Mesh) {
    let mut m: Mesh = Vec::new();
    limb(([0.0, 0.0, 0.0], 0.018), ([0.0, 0.62, 0.0], 0.018), 4, LEGS, &mut m);
    limb(([0.0, 0.62, 0.0], 0.018), ([0.08, 0.42, 0.05], 0.018), 4, LEGS, &mut m);
    limb(([0.08, 0.42, 0.05], 0.018), ([-0.04, 0.4, 0.07], 0.018), 4, LEGS, &mut m);
    // The body, and its tail.
    limb(([-0.3, 0.74, 0.0], 0.03), ([-0.12, 0.74, 0.0], 0.15), 7, PINK_DARK, &mut m);
    limb(([-0.12, 0.74, 0.0], 0.15), ([0.12, 0.72, 0.0], 0.15), 7, PINK, &mut m);
    limb(([0.12, 0.72, 0.0], 0.15), ([0.24, 0.76, 0.0], 0.05), 7, PINK, &mut m);
    // The neck, which is most of it; and the head, that turns.
    let look = ((t * 0.31 + k).sin() * 3.0).clamp(-1.0, 1.0) * 0.7;
    let neck = [[0.22, 0.76, 0.0], [0.38, 0.86, 0.0], [0.34, 1.02, 0.0], [0.24, 1.14, 0.0], [0.28, 1.27, 0.0]];
    for (i, two) in neck.windows(2).enumerate() {
        limb((two[0], 0.045 - i as f32 * 0.004), (two[1], 0.041 - i as f32 * 0.004), 5, PINK, &mut m);
    }
    let (sin, cos) = look.sin_cos();
    let head = |x: f32, y: f32| [0.28 + x * cos, 1.27 + y, x * sin];
    limb((head(-0.05, 0.0), 0.04), (head(0.08, 0.0), 0.05), 6, PINK, &mut m);
    limb((head(0.08, 0.0), 0.04), (head(0.17, -0.03), 0.03), 5, WHITE, &mut m);
    limb((head(0.17, -0.03), 0.03), (head(0.2, -0.11), 0.008), 5, BOOT, &mut m);
    put(&m, &Xf::at(at).then(Xf::ry(h)), out);
}

/// Where the six of them stand, from their middle, and which way each faces.
const FLOCK: [(f32, f32, f32); 6] = [(-1.35, 0.2, 0.3), (-0.75, -0.45, 1.9), (-0.1, 0.35, -0.6), (0.5, -0.3, 0.2), (1.05, 0.4, 2.7), (1.6, -0.2, -0.3)];

/// The duck: the tub's, for somebody with a bigger tub. Its body's still, and its head looks `look` round from where that faces.
fn duck(look: f32, near: bool, out: &mut Mesh) {
    let fine = |n: usize, m: usize| if near { (n * 2, m * 2) } else { (n, m) };
    let body = Xf::at([0.0; 3]);
    ball([0.0, 1.22, 0.12], [1.42, 1.22, 1.72], fine(10, 6), DUCK, &body, out);
    // Its tail, which is up; and a wing down each side.
    neck(([0.0, 1.55, 1.25], 0.62), ([0.0, 2.35, 2.0], 0.12), if near { 12 } else { 6 }, DUCK, out);
    ball([0.0, 2.35, 2.0], [0.13; 3], fine(6, 4), DUCK, &body, out);
    for side in [-1.0f32, 1.0] {
        let wing = Xf::at([side * 1.2, 1.4, 0.35]).then(Xf::ry(side * 0.18));
        ball([0.0; 3], [0.34, 0.62, 1.02], fine(8, 4), [250, 200, 26], &wing, out);
    }
    let head = Xf::at([0.0, 2.98, -0.62]).then(Xf::ry(look));
    neck(([0.0, 1.9, -0.5], 1.0), ([0.0, 2.6, -0.62], 0.72), if near { 16 } else { 8 }, DUCK, out);
    ball([0.0, 0.18, 0.0], [1.02, 1.02, 1.02], fine(10, 6), DUCK, &head, out);
    // The bill: two halves that never meet.
    ball([0.0, 0.1, -1.12], [0.52, 0.13, 0.5], fine(8, 4), BEAK, &head, out);
    ball([0.0, -0.1, -1.04], [0.42, 0.1, 0.42], fine(8, 4), [226, 92, 20], &head, out);
    for side in [-1.0f32, 1.0] {
        ball([side * 0.44, 0.46, -0.76], [0.2, 0.25, 0.16], fine(6, 4), WHITE, &head, out);
        ball([side * 0.46, 0.46, -0.89], [0.11, 0.15, 0.07], fine(6, 4), BOOT, &head, out);
        ball([side * 0.42, 0.53, -0.955], [0.035, 0.04, 0.02], (6, 4), WHITE, &head, out);
    }
}

/// The sign: how long it is since anybody fell, over how long it's ever been.
fn sign(clean: i64, record: i64, near: bool, out: &mut Mesh) {
    use crate::lang::shop as t;
    const WIDE: f32 = 1.3;
    let (low, high) = (1.5f32, 3.5f32);
    for x in [-0.95f32, 0.95] {
        out.extend(cube([x - 0.05, 0.0, 0.02], [x + 0.05, high - 0.1, 0.12], all(color(TUBES)), false));
    }
    out.extend(cube([-WIDE, low, -0.06], [WIDE, high, 0.02], one(Side::Front, color(WHITE), color(TUBES)), false));
    let front = -0.066;
    let plate = |x0: f32, y0: f32, x1: f32, y1: f32, z: f32, c: Rgb| quad([[x0, y0, z], [x1, y0, z], [x1, y1, z], [x0, y1, z]], [0.0, 0.0, -1.0], c);
    out.push(plate(-WIDE + 0.06, low + 0.06, WIDE - 0.06, high - 0.06, front, SAFE));
    // Four cards, a figure each, that turn over; and the same again, small, for the record.
    let figures = |n: i64| format!("{:04}", n.clamp(0, 9999));
    let cards = |n: i64, x: f32, y: f32, tall: f32, out: &mut Mesh| {
        let wide = tall * 0.66;
        for (i, figure) in figures(n).chars().enumerate() {
            let x = x + i as f32 * (wide + tall * 0.08);
            out.push(plate(x, y, x + wide, y + tall, front - 0.006, BOOT));
            signs::letters(&figure.to_string(), [x + wide / 2.0, y + tall * 0.17], tall * 0.66, wide * 0.8, front - 0.012, WHITE, out);
            out.push(plate(x, y + tall * 0.49, x + wide, y + tall * 0.51, front - 0.016, [70, 74, 84]));
        }
    };
    cards(clean, -0.92, low + 0.66, 0.66, out);
    cards(record, 0.38, low + 0.1, 0.17, out);
    if near {
        signs::letters(t::SIGN_OVER.t(), [0.0, high - 0.38], 0.2, 2.2, front - 0.006, WHITE, out);
        signs::letters(t::SIGN_UNDER.t(), [0.0, low + 0.42], 0.14, 2.3, front - 0.006, WHITE, out);
        signs::letters(t::SIGN_RECORD.t(), [-0.12, low + 0.13], 0.12, 0.8, front - 0.006, [255, 226, 90], out);
    }
}

/// A lawn chair at `xf`, `flat` (0 to 1) of the way to being no chair at all.
fn chair(flat: f32, xf: &Xf, out: &mut Mesh) {
    let mut m: Mesh = Vec::new();
    let k = 1.0 - flat * 0.95;
    let y = |v: f32| v * k + 0.02 * flat;
    // What's upright when it's a chair lies out behind when it isn't.
    let back = |v: f32| [y(0.42 + v * 0.62), 0.26 + v * 0.2 + v * flat * 0.4];
    for x in [-0.29f32, 0.29] {
        let splay = flat * 0.12 * x.signum();
        let [top, far] = back(1.0);
        for (a, b) in [
            ([x, y(0.0), -0.3 - flat * 0.12], [x + splay, y(0.44), 0.26]),
            ([x + splay, y(0.0), 0.34 + flat * 0.1], [x, y(0.42), -0.24]),
            ([x, y(0.42), -0.26], [x, y(0.42), 0.26]),
            ([x, y(0.42), 0.26], [x, top, far]),
            ([x - splay, y(0.64), -0.24], [x, back(0.4)[0], back(0.4)[1]]),
            ([x, y(0.42), -0.24], [x - splay, y(0.64), -0.24]),
        ] {
            limb((a, 0.016), (b, 0.016), 5, TUBES, &mut m);
        }
    }
    for (a, z) in [(y(0.0), -0.3 - flat * 0.12), (y(0.0), 0.34 + flat * 0.1), (y(0.42), -0.26)] {
        limb(([-0.29, a, z], 0.016), ([0.29, a, z], 0.016), 5, TUBES, &mut m);
    }
    // The webbing, over and under: across the seat and up the back.
    for i in 0..6 {
        let (c, z) = (WEBBING[i % 2], -0.24 + i as f32 * 0.085);
        for n in [1.0f32, -1.0] {
            m.push(quad([[-0.29, y(0.425), z], [0.29, y(0.425), z], [0.29, y(0.425), z + 0.07], [-0.29, y(0.425), z + 0.07]], [0.0, n, 0.0], c));
        }
        let ([y0, z0], [y1, z1]) = (back(i as f32 / 6.0 + 0.03), back(i as f32 / 6.0 + 0.15));
        for n in [1.0f32, -1.0] {
            m.push(quad([[-0.29, y0, z0], [0.29, y0, z0], [0.29, y1, z1], [-0.29, y1, z1]], [0.0, 0.3 * n, -n], c));
        }
    }
    put(&m, xf, out);
}

/// How long ago the last meteor hit, in ms (less than none: how long till the first), and how many have.
fn last_hit(cover: i64) -> (i64, i64) {
    let n = hits(cover);
    if n == 0 { (cover - FIRST_METEOR, 0) } else { ((cover - FIRST_METEOR) % METEORS, n) }
}

/// What the cover's for: the chair there is, on all there have been, `ago` ms after the `n`th meteor, with the next in `till`.
fn covered(ago: i64, n: i64, till: i64, out: &mut Mesh) {
    let each = 0.045;
    // The one that was just hit is on the pile by the time the next is on it.
    let flat = (n % PILE - 1).max(0);
    for i in 0..flat {
        let j = noise(&[i, 11]).rem_euclid(1000) as f32 / 1000.0;
        chair(1.0, &Xf::at([(j - 0.5) * 0.14, i as f32 * each, (j * 7.0).fract() * 0.12 - 0.06]).then(Xf::ry((j * 13.0).fract() * 0.9 - 0.45)), out);
    }
    let top = flat as f32 * each;
    if n > 0 {
        // Flat in a tenth of a second.
        let k = (ago as f32 / 90.0).clamp(0.0, 1.0);
        if n % PILE != 0 {
            chair(k, &Xf::at([0.0, top, 0.0]), out);
        }
        // What it threw up: slow, as it's thrown on the Moon.
        let s = ago as f32 / 1000.0;
        for i in 0..18 {
            let a = i as f32 * 2.399;
            let (out_by, up) = (0.7 + (i % 5) as f32 * 0.28, 1.2 + (i % 4) as f32 * 0.5);
            let y = top + up * s - 0.81 * s * s;
            if y > 0.0 && s < 6.0 {
                let r = if i % 3 == 0 { 0.07 } else { 0.04 };
                let at = [a.cos() * out_by * s, y, a.sin() * out_by * s];
                out.extend(cube(sub(at, [r; 3]), add(at, [r; 3]), all(color(if i % 3 == 0 { ROCK } else { [150, 148, 144] })), false));
            }
        }
    }
    // The next chair, let down from wherever they come from: it lands a little hard.
    let since = if n == 0 { i64::MAX } else { ago - NEXT_CHAIR };
    if n == 0 || since > 0 {
        let k = (since as f32 / CHAIR_FALLS as f32).min(1.0);
        let on = if n == 0 || n % PILE == 0 { top } else { top + each };
        let after = (since.min(1 << 20) as f32 - CHAIR_FALLS as f32) / 1000.0;
        let hop = if (0.0..0.7).contains(&after) { (after / 0.7 * PI).sin() * 0.16 } else { 0.0 };
        chair(0.0, &Xf::at([0.0, on + (1.0 - k * k) * 9.0 + hop, 0.0]).then(Xf::ry((1.0 - k) * 2.4)), out);
    }
    if till < FALLS {
        // Down out of the south, and hot at the front.
        let k = till as f32 / FALLS as f32;
        let from = [-16.0f32, 34.0, 20.0];
        let at = add([0.0, top + 0.5, 0.0], mul(from, k));
        let along = norm(from);
        ball(at, [0.3, 0.26, 0.3], (7, 4), ROCK, &Xf::at([0.0; 3]), out);
        for (r, far, c) in [(0.3f32, 2.0f32, HOT), (0.2, 4.4, [255, 226, 150]), (0.36, 1.0, [255, 120, 40])] {
            let mut tail: Mesh = Vec::new();
            limb((add(at, mul(along, 0.05)), r), (add(at, mul(along, far)), 0.02), 6, c, &mut tail);
            out.extend(tail.into_iter().map(|f| pms_draw::solid::Face { mat: f.mat.unlit(), ..f }));
        }
    }
}

/// `thing` at `t` seconds, at the origin, as `how` says it is.
pub(crate) fn thing(thing: Thing, t: f32, how: &How, out: &mut Mesh) {
    match thing {
        Thing::TubeMan => tube_man(t, out),
        Thing::HotTub => hot_tub(t, how.full, out),
        Thing::Duck => duck(how.look, how.near, out),
        Thing::Sign => sign(how.clean, how.record, how.near, out),
        Thing::LawnChair => {
            let (ago, n) = last_hit(how.cover);
            covered(ago, n, if n == 0 { -ago } else { METEORS - ago }, out);
        }
        Thing::GoldCrab => out.extend_from_slice(&CRAB),
        Thing::Flamingos => {
            for (i, (x, z, h)) in FLOCK.into_iter().enumerate() {
                flamingo([x, 0.0, z], h, i as f32 * 1.7, t, out);
            }
        }
    }
}

/// What a shadow of it's cast by, as limbs, at the origin.
fn casts(thing: Thing, t: f32) -> Vec<(V3, V3, f32)> {
    match thing {
        Thing::TubeMan => {
            let s = spine(t);
            s.windows(2).step_by(2).map(|two| (two[0].0, two[1].0, two[0].1)).chain([([0.0, 0.0, 0.0], [0.0, 0.5, 0.0], 0.5)]).collect()
        }
        Thing::HotTub => vec![([-0.6, 0.4, 0.0], [0.6, 0.4, 0.0], 0.9), ([0.0, 0.4, -0.6], [0.0, 0.4, 0.6], 0.9)],
        Thing::GoldCrab => vec![([-0.5, 0.3, 0.0], [0.5, 0.3, 0.0], 0.5), ([-0.7, 1.4, 0.0], [0.7, 1.4, 0.0], 0.45)],
        // Each a leg and a neck in one, and a body across it, the way it faces.
        Thing::Flamingos => FLOCK
            .iter()
            .flat_map(|&(x, z, h)| {
                let there = Xf::at([x, 0.0, z]).then(Xf::ry(h));
                [([0.0, 0.0, 0.0], [0.26, 1.27, 0.0], 0.035), ([-0.2, 0.74, 0.0], [0.16, 0.74, 0.0], 0.14)].map(|(a, b, r)| (there.pt(a), there.pt(b), r))
            })
            .collect(),
        Thing::Duck => vec![([0.0, 1.2, -0.5], [0.0, 1.2, 0.8], 1.2), ([0.0, 3.16, -0.62], [0.0, 3.1, -0.6], 1.0)],
        Thing::Sign => vec![([-0.95, 0.0, 0.07], [-0.95, 3.4, 0.07], 0.05), ([0.95, 0.0, 0.07], [0.95, 3.4, 0.07], 0.05), ([-0.9, 2.1, 0.0], [0.9, 2.1, 0.0], 0.4), ([-0.9, 2.9, 0.0], [0.9, 2.9, 0.0], 0.4)],
        Thing::LawnChair => vec![([-0.2, 0.42, 0.0], [0.2, 0.42, 0.0], 0.24)],
    }
}

/// How far the duck's head has to turn for a camera at `eye`, from where its body faces; `since`, how long it is since the camera changed, in
/// seconds: it's quick to notice, and goes a little too far.
fn looks_at(eye: V3, at: V3, h: f32, cuts: u32, since: f32) -> f32 {
    let to = sub(eye, at);
    // A turn of nothing faces -z.
    let round = |a: f32| (a + PI).rem_euclid(TAU) - PI;
    let want = round((-to[0]).atan2(-to[2]) - h);
    let from = if cuts.is_multiple_of(2) { 1.4 } else { -1.4 };
    let k = (since / 0.23).clamp(0.0, 1.0);
    let there = k * k * (3.0 - 2.0 * k);
    let past = if since > 0.23 { ((since - 0.23) * 11.0).cos() * (-(since - 0.23) * 7.0).exp() * 0.07 } else { 0.07 * there };
    want + from * (1.0 - there) - past * from.signum()
}

/// What the camera's at and since when, for what goes by that; and how the park is.
pub(super) struct Seen {
    pub eye: V3,
    pub cuts: u32,
    pub ms: i64,
    pub clean: f32,
}

/// When the camera last cut: which cut it was, and the moment, in ms.
static CUT: std::sync::Mutex<(u32, i64)> = std::sync::Mutex::new((u32::MAX, 0));

/// How long it's been since the camera's last cut, in seconds.
fn since_cut(cuts: u32, ms: i64) -> f32 {
    let mut last = CUT.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if last.0 != cuts {
        *last = (cuts, ms);
    }
    (ms - last.1).max(0) as f32 / 1000.0
}

/// What's been bought, in the park at `t` seconds: what `seen` says the camera can see of it, each with where its middle is (it's lit as
/// the park is there), and each one's shadow's caster, onto `bodies`.
pub(super) fn bought(t: f32, from: &Seen, seen: &dyn Fn(V3, f32) -> bool, bodies: &mut Vec<Body>) -> Vec<(Mesh, V3)> {
    let clean = from.clean as i64;
    CLEANEST.fetch_max(clean, std::sync::atomic::Ordering::Relaxed);
    let since = since_cut(from.cuts, from.ms);
    let mut out = Vec::new();
    for (what, at, h) in PLACES {
        let (round, high) = size(what);
        let mid = [at[0], at[1] + high / 2.0, at[2]];
        // A meteor's seen from a long way off, and so is a pile of chairs.
        let about = if what == Thing::LawnChair { 20.0 } else { round.max(high / 2.0) };
        if !crate::shop::stands(what) || !seen(mid, about) {
            continue;
        }
        let there = Xf::at(at).then(Xf::ry(h));
        let mut m: Mesh = Vec::new();
        let far = sub(from.eye, mid);
        let how = How {
            full: crate::iss::tank_of(&crate::iss::now()),
            look: looks_at(from.eye, at, h, from.cuts, since),
            clean,
            record: cleanest(),
            cover: crate::shop::since(crate::shop::When::Cover).map_or(0, |since| from.ms - since),
            near: super::super::fine::fine() && far[0].hypot(far[2]) < 34.0,
        };
        thing(what, t, &how, &mut m);
        let mut placed: Mesh = Vec::new();
        put(&m, &there, &mut placed);
        out.push((placed, mid));
        bodies.push(Body::of(casts(what, t).into_iter().map(|(a, b, r)| (there.pt(a), there.pt(b), r)).collect(), mid));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use pms_skate::world::{Ask, Show, mid};

    /// How long anybody's inside each thing's place, and how near the nearest ever comes, over `PMS_ROUNDS` rounds (6): nobody's to go through
    /// one, as the game doesn't know they're there.
    #[test]
    #[ignore = "measures"]
    fn who_goes_through_what_is_bought() {
        let rounds: i64 = std::env::var("PMS_ROUNDS").ok().and_then(|r| r.parse().ok()).unwrap_or(6);
        let mut show = Show::default();
        let mut found = PLACES.map(|(what, ..)| (what, 0.0f32, f32::MAX, 0i64));
        for n in 0..rounds {
            let from = (7_000_000 + n * 13) * 60_000;
            for k in 0..60 * 20 {
                let ms = from + k * 50;
                let park = show.at(ms, &Ask::default());
                for one in park.people.iter().filter(|p| !p.hidden) {
                    let m = mid(one);
                    for ((_, at, h), f) in PLACES.iter().zip(&mut found) {
                        let there = Xf::at(*at).then(Xf::ry(*h));
                        let d = sub(m, there.t);
                        let (x, z) = (d[0] * there.x[0] + d[2] * there.x[2], d[0] * there.z[0] + d[2] * there.z[2]);
                        let (wide, deep) = match f.0 {
                            Thing::TubeMan => (0.55, 0.45),
                            Thing::HotTub => (1.45, 1.45),
                            Thing::GoldCrab => (0.95, 0.6),
                            Thing::Flamingos => (1.75, 0.55),
                            Thing::Duck => (1.45, 1.95),
                            Thing::Sign => (1.3, 0.12),
                            Thing::LawnChair => (0.45, 0.5),
                        };
                        let out = (x.abs() - wide).max(0.0).hypot((z.abs() - deep).max(0.0));
                        if out < f.2 {
                            (f.2, f.3) = (out, ms);
                        }
                        f.1 += if out < 0.25 { 0.05 } else { 0.0 };
                    }
                }
            }
        }
        for (what, inside, near, ms) in found {
            println!("{what:?}: somebody in it for {inside:.2} s of {} minutes; the nearest {near:.2} m from it, at {ms}", rounds);
        }
        assert!(found.iter().all(|f| f.1 == 0.0));
    }
}
