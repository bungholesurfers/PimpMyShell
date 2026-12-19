//! The skate park as it's drawn: what there is to skate, as the game has it laid out (pms-skate's `park`: every ramp, rail and ledge
//! drawn from the very piece that's skated, so that what's seen and what's under his wheels can't disagree), the Moon it's on, the road
//! past it and its lamps. What people have put in it, and the town, are dress.rs's.
//!
//! x grows to the east, z to the north (away from the home shot's camera). In metres.

use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::sync::LazyLock;

use pms_skate::level::{Kind, Level, Of, Piece, Rail, Sweep};
use pms_skate::park::{STEPS, props};

use super::super::bumps::{NAVY, PEE, RED, moon_top};
use pms_draw::solid::{Face, Fixed, Mesh, Rgb, Side, V3, add, all, color, cross, cube, mul, norm, one, only, sub, textured};
use super::data;
use super::rig::{Xf, put};

pub(super) const CONCRETE: Rgb = [176, 176, 186];
pub(super) const CONCRETE_DARK: Rgb = [140, 140, 152];
/// Plywood, as some of the ramps are faced with, and the ribs and sides of those.
pub(super) const PLY: Rgb = [206, 168, 112];
pub(super) const PLY_DARK: Rgb = [140, 108, 70];
/// The bowls' paint; the plaza's paving.
const POOL: Rgb = [136, 176, 198];
const PAVING: Rgb = [186, 176, 164];
pub(super) const STEEL: Rgb = [206, 208, 220];
pub(super) const ASPHALT: Rgb = [52, 52, 62];
pub(super) const CURB: Rgb = [150, 150, 160];
const LINE_PAINT: Rgb = [228, 210, 120];
/// The road's white lines.
const LINE_WHITE: Rgb = [226, 228, 236];
/// What's painted on the ground and drawn by its own color, but gives off no light (skate/gi.rs's `glows`): the lines, the pools.
pub(super) const PAINT: [Rgb; 3] = [LINE_PAINT, LINE_WHITE, BLUE_POOL];
/// A lamp's light, and the pool of it on the road (the street's lamps are blue); the far Moon, and its rim.
pub(super) const LAMP: Rgb = [255, 238, 188];
pub(super) const BLUE_LAMP: Rgb = [70, 170, 255];
pub(super) const BLUE_POOL: Rgb = [46, 70, 104];
/// A floodlight's face.
pub(super) const FLOOD: Rgb = [255, 246, 222];
/// The floodlights over the park, as a night skate park has them, and the light they and the street lamps throw
/// (`assets/skate/park.toml`, which says what each is).
pub(super) fn floods() -> &'static [data::Flood] {
    &data::park().floods
}
pub(super) fn lamps() -> &'static data::Lamps {
    &data::park().lights
}
pub(super) const FAR: Rgb = [134, 134, 144];
const RIM: Rgb = [118, 118, 130];

/// How hard the Moon pulls in the park, as a skate game has it (m/s²), for what drives and flies by there.
pub(super) const FALL: f32 = 9.81;

/// The road across, behind it all: eight lanes, four each way with a raised strip between. Its near edge, a lane's width, the
/// strip's; its far edge and its middle; each lane's middle (the near four going toward +x, the far four toward -x, the inside
/// ones first). The sidewalk along its near side, between it and the park, how wide; the side road (four lanes) off its far
/// side, its middle x and half its width.
pub(super) const ROAD_NEAR: f32 = 56.0;
const LANE_W: f32 = 3.5;
const MEDIAN: f32 = 2.0;
pub(super) const ROAD_FAR: f32 = ROAD_NEAR + 8.0 * LANE_W + MEDIAN;
pub(super) const ROAD_Z: f32 = (ROAD_NEAR + ROAD_FAR) / 2.0;
pub(super) const LANES: [f32; 8] = [
    ROAD_Z - MEDIAN / 2.0 - LANE_W * 0.5,
    ROAD_Z - MEDIAN / 2.0 - LANE_W * 1.5,
    ROAD_Z - MEDIAN / 2.0 - LANE_W * 2.5,
    ROAD_Z - MEDIAN / 2.0 - LANE_W * 3.5,
    ROAD_Z + MEDIAN / 2.0 + LANE_W * 0.5,
    ROAD_Z + MEDIAN / 2.0 + LANE_W * 1.5,
    ROAD_Z + MEDIAN / 2.0 + LANE_W * 2.5,
    ROAD_Z + MEDIAN / 2.0 + LANE_W * 3.5,
];
pub(super) const WALK: f32 = 5.0;
pub(super) const SIDE_X: f32 = 34.0;
pub(super) const ROAD_HALF: f32 = 7.0;
/// How far the ground and the road go, and the rim.
const NEAR_GROUND: f32 = 90.0;
const RIM_AT: f32 = 430.0;
/// How far the park's road goes (out through the rim, to its far foot); the rest of it is `FAR_ROAD`'s, out to where its traffic
/// comes on and goes off (road.rs's `END`), and a little further.
const ROAD_OUT: f32 = RIM_AT + 80.0;
const FAR_OUT: f32 = super::road::END + 100.0;
/// Where the rim's cut through for the road, each way (degrees round from +x, the far side's mirrored), and how far round on either
/// side it slopes up to its full height.
const CUT: (f32, f32) = (4.0, 14.0);
const CUT_SLOPE: f32 = 6.0;
/// Where the rim's low on the city's side (degrees round from +x, as `CUT`: the city's toward -z, 270), so that from the park the city
/// shows down to its low streets rolling back to its towers; how high it is there at the most, and how far round it rises again
/// either side.
const CITY_SIDE: (f32, f32) = (212.0, 328.0);
const CITY_LOW: f32 = 2.6;
const CITY_SLOPE: f32 = 16.0;

/// How far from the kerb the lamps along this side of the road stand: past the park's railing.
const KERB_LAMPS: f32 = 1.8;

// --- What it's made of ----------------------------------------------------------------------------------------------------------

/// A face with these corners, of one color, facing `n`.
pub(super) fn quad(pts: [V3; 4], n: V3, c: Rgb) -> Face {
    Face { pts, n: norm(n), mat: color(c), obj: pts, id: 0 }
}

/// A face of these corners, made of `m`, facing `n`.
pub(super) fn face(pts: [V3; 4], n: V3, m: pms_draw::solid::Mat) -> Face {
    Face { pts, n: norm(n), mat: m, obj: pts, id: 0 }
}

/// A flat polygon (corners in order round it, its own outline convex), facing `n`, as quads fanned from its first corner.
pub(super) fn polygon(pts: &[V3], n: V3, c: Rgb, unlit: bool, out: &mut Mesh) {
    let m = if unlit { color(c).unlit() } else { color(c) };
    let mut i = 1;
    while i + 1 < pts.len() {
        let last = if i + 2 < pts.len() { pts[i + 2] } else { pts[i + 1] };
        out.push(face([pts[0], pts[i], pts[i + 1], last], n, m));
        i += 2;
    }
}

/// How high what there is to stand on is at `x` and `z`: the ground, a ramp's curve, a deck; not a rail, a fence or a lamp.
pub(super) fn height(x: f32, z: f32) -> f32 {
    let l = &*pms_skate::park::PARK;
    l.look([x, 20.0, z], [x, -1.0, z]).filter(|h| h.piece.is_some_and(|p| matches!(l.pieces[p].kind, Kind::Ramp | Kind::Block | Kind::Stairs))).map_or(0.0, |h| h.at[1].max(0.0))
}

/// A glow on the ground, in `c`: under a hover car.
pub(super) fn glow(x: f32, z: f32, rx: f32, rz: f32, c: Rgb, out: &mut Mesh) {
    let pts: Vec<V3> = (0..10).map(|i| {
        let a = i as f32 / 10.0 * TAU;
        [x + rx * a.cos(), 0.006, z + rz * a.sin()]
    }).collect();
    polygon(&pts, [0.0, 1.0, 0.0], c, true, out);
}

/// A profile in x and y (its corners round it counter-clockwise, convex), `wide` along z, its middle at z = 0: what faces down
/// left off. Each side `side`, the ends `ends`.
pub(super) fn prism(profile: &[[f32; 2]], wide: f32, side: Rgb, ends: Rgb, out: &mut Mesh) {
    let half = wide / 2.0;
    for i in 0..profile.len() {
        let (a, b) = (profile[i], profile[(i + 1) % profile.len()]);
        let n = [b[1] - a[1], -(b[0] - a[0]), 0.0];
        if norm(n)[1] < -0.9 {
            continue;
        }
        out.push(quad([[a[0], a[1], -half], [b[0], b[1], -half], [b[0], b[1], half], [a[0], a[1], half]], n, side));
    }
    for (z, nz) in [(-half, -1.0f32), (half, 1.0)] {
        let pts: Vec<V3> = profile.iter().map(|p| [p[0], p[1], z]).collect();
        polygon(&pts, [0.0, 0.0, nz], ends, false, out);
    }
}

/// A beam from `a` to `b`, `half` across each way: a rail, a handrail.
pub(super) fn beam(a: V3, b: V3, half: f32, c: Rgb, out: &mut Mesh) {
    let x = norm(sub(b, a));
    let mut z = cross(x, [0.0, 1.0, 0.0]);
    if z.iter().map(|v| v * v).sum::<f32>() < 1e-6 {
        z = [0.0, 0.0, 1.0];
    }
    let z = norm(z);
    let y = cross(z, x);
    let len = sub(b, a).iter().map(|v| v * v).sum::<f32>().sqrt();
    put(&cube([0.0, -half, -half], [len, half, half], all(color(c)), false), &Xf { x, y, z, t: a }, out);
}

/// A street lamp of our own, of the city's: a slim mast `high` on a square foot, tapering to a ring at its top that holds a bright
/// blue light bar out over the street (+z), lit underneath and on its edge, with a thin blue line up the mast's face.
pub(super) fn lamp(high: f32) -> Mesh {
    let mut m = cube([-0.22, 0.0, -0.22], [0.22, 0.4, 0.22], all(color(CONCRETE_DARK)), false);
    m.extend(cube([-0.1, 0.4, -0.1], [0.1, high * 0.6, 0.1], all(color(CONCRETE_DARK)), false));
    m.extend(cube([-0.07, high * 0.6, -0.07], [0.07, high, 0.07], all(color(STEEL)), false));
    m.extend(cube([-0.08, high, -0.08], [0.08, high + 0.35, 0.08], all(color(BLUE_LAMP).unlit()), false));
    m.extend(lamp_arm(high));
    m
}

/// A street lamp's arm out, and the bar on its end, blue under and round its edge, dark on top; and the blue line up the mast's face
/// under it: another, back to back with a lamp's own on the same mast.
pub(super) fn lamp_arm(high: f32) -> Mesh {
    let mut m = cube([-0.02, 0.5, 0.1], [0.02, high - 0.2, 0.12], all(color(BLUE_LAMP).unlit()), false);
    m.extend(cube([-0.05, high - 0.1, 0.05], [0.05, high, 1.5], all(color(STEEL)), false));
    m.extend(cube([-0.7, high - 0.24, 1.1], [0.7, high - 0.1, 2.0], one(Side::Top, color(NAVY), color(BLUE_LAMP).unlit()), false));
    m
}

/// A floodlight's pole (`floods`): its foot, a mast, a bar across its top, and three heads on it aimed at the park, their faces
/// glowing.
fn flood(foot: [f32; 2], aim: V3, pole: bool) -> Mesh {
    let (x, z) = (foot[0], foot[1]);
    let mut m = Mesh::new();
    if pole {
        m.extend(cube([x - 0.3, 0.0, z - 0.3], [x + 0.3, MAST_FOOT, z + 0.3], all(color(CONCRETE_DARK)), false));
        m.extend(cube([x - MAST, MAST_FOOT, z - MAST], [x + MAST, lamps().high, z + MAST], all(color(STEEL)), false));
    }
    let top = [x, lamps().high - 0.3, z];
    let f = norm(sub(aim, top));
    let r = norm(cross(f, [0.0, 1.0, 0.0]));
    let u = cross(r, f);
    // The bar, across the way it's aimed.
    let bar = |a: f32, b: f32| add(top, add(mul(r, a), mul(u, b)));
    m.push(face([bar(-1.3, 0.35), bar(1.3, 0.35), bar(1.3, 0.25), bar(-1.3, 0.25)], u, color(STEEL)));
    for k in [-0.85f32, 0.0, 0.85] {
        let mid = add(top, mul(r, k));
        let c = |a: f32, b: f32, d: f32| add(mid, add(add(mul(r, a), mul(u, b)), mul(f, d)));
        let (w, h, d) = (0.36, 0.24, 0.16);
        // Its face, glowing, toward the park; its back and sides dark.
        m.push(face([c(-w, -h, d), c(w, -h, d), c(w, h, d), c(-w, h, d)], f, color(FLOOD).unlit()));
        m.push(face([c(w, -h, -d), c(-w, -h, -d), c(-w, h, -d), c(w, h, -d)], mul(f, -1.0), color(NAVY)));
        m.push(face([c(-w, h, -d), c(-w, h, d), c(w, h, d), c(w, h, -d)], u, color(NAVY)));
        m.push(face([c(-w, -h, d), c(-w, -h, -d), c(w, -h, -d), c(w, -h, d)], mul(u, -1.0), color(NAVY)));
        m.push(face([c(-w, -h, -d), c(-w, -h, d), c(-w, h, d), c(-w, h, -d)], mul(r, -1.0), color(NAVY)));
        m.push(face([c(w, -h, d), c(w, -h, -d), c(w, h, -d), c(w, h, d)], r, color(NAVY)));
    }
    m
}

/// How thick a floodlight's mast is from its middle to its side, and how high its foot is.
const MAST: f32 = 0.12;
const MAST_FOOT: f32 = 0.5;

/// Every floodlight in `floods`: a pole at each foot, however many it holds up.
fn floodlights(m: &mut Mesh) {
    let every = floods();
    for (k, f) in every.iter().enumerate() {
        m.extend(flood(f.foot, f.aim, every[..k].iter().all(|other| other.foot != f.foot)));
    }
}

/// The road across behind the park, eight lanes, its sidewalk, the side road going off, the lamps, the lines, and the junction's lights'
/// poles (what they show is traffic.rs's): flat on the Moon, out through the rim each way.
fn road(m: &mut Mesh) {
    let (z0, z1, far) = (ROAD_NEAR, ROAD_FAR, ROAD_OUT);
    let (s0, s1) = (SIDE_X - ROAD_HALF, SIDE_X + ROAD_HALF);
    let up = |x0: f32, z0: f32, x1: f32, z1: f32, y: f32| [[x0, y, z0], [x1, y, z0], [x1, y, z1], [x0, y, z1]];
    m.push(quad(up(-far, z0, far, z1, 0.008), [0.0, 1.0, 0.0], ASPHALT));
    // The side road, off to the junction and away.
    m.push(quad(up(s0, z1, s1, far, 0.008), [0.0, 1.0, 0.0], ASPHALT));
    // The sidewalk along the near side, raised a curb's height, its slabs' joints; and along the far side, broken for the side
    // road.
    let walk = |m: &mut Mesh, x0: f32, z0: f32, x1: f32, z1: f32| m.extend(cube([x0, 0.0, z0], [x1, 0.14, z1], one(Side::Top, color(CONCRETE), color(CONCRETE_DARK)), false));
    m.push(quad(up(-far, z0 - WALK, far, z0 - 0.3, 0.006), [0.0, 1.0, 0.0], CONCRETE_DARK));
    walk(m, -far, z1, s0, z1 + WALK);
    walk(m, s1, z1, far, z1 + WALK);
    let curb = |m: &mut Mesh, x0: f32, z0: f32, x1: f32, z1: f32| m.extend(cube([x0, 0.0, z0], [x1, 0.15, z1], one(Side::Top, color(CURB), color(CONCRETE_DARK)), false));
    curb(m, -far, z0 - 0.3, far, z0);
    curb(m, -far, z1, s0, z1 + 0.3);
    curb(m, s1, z1, far, z1 + 0.3);
    curb(m, s0 - 0.3, z1, s0, far);
    curb(m, s1, z1, s1 + 0.3, far);
    let mut x = -150.0f32;
    while x < 150.0 {
        m.push(face(up(x, z0 - WALK, x + 0.06, z0 - 0.3, 0.009), [0.0, 1.0, 0.0], color(CURB)));
        x += 2.5;
    }
    // The strip down the middle, raised, broken where the side road comes in so that what turns off can cross.
    let (m0, m1) = (ROAD_Z - MEDIAN / 2.0, ROAD_Z + MEDIAN / 2.0);
    for (x0, x1) in [(-far, s0 - 6.0), (s1 + 6.0, far)] {
        m.extend(cube([x0, 0.0, m0], [x1, 0.2, m1], one(Side::Top, color(CONCRETE_DARK), color(CURB)), false));
    }
    // Its lines: a yellow one each side of the strip, white dashes between the lanes; and up the side road, its middle.
    for z in [m0 - 0.25, m1 + 0.15] {
        m.push(face(up(-far, z, far, z + 0.1, 0.012), [0.0, 1.0, 0.0], color(LINE_PAINT).unlit()));
    }
    for k in 1..4 {
        for z in [m0 - k as f32 * LANE_W, m1 + k as f32 * LANE_W] {
            let mut x = -far;
            while x < far {
                if !(s0..s1).contains(&x) || z < m0 {
                    m.push(face(up(x, z - 0.06, x + 3.0, z + 0.06, 0.012), [0.0, 1.0, 0.0], color(LINE_WHITE).unlit()));
                }
                x += 9.0;
            }
        }
    }
    let mut z = z1 + 2.0;
    while z < far {
        for x in [SIDE_X - 0.1, SIDE_X + 0.02] {
            m.push(face(up(x, z, x + 0.08, z + 4.0, 0.012), [0.0, 1.0, 0.0], color(LINE_PAINT).unlit()));
        }
        z += 6.0;
    }
    // The lamps: along the sidewalk every sixteen metres, their blue pools on it and the road; along the strip, back to back, every
    // thirty-two; up the side road.
    let (tall, arm) = (lamp(6.5), lamp_arm(6.5));
    let mut x = -160.0f32;
    while x <= 160.0 {
        put(&tall, &Xf::at([x, 0.0, z0 - KERB_LAMPS]), m);
        m.push(face(up(x - 1.8, z0 - KERB_LAMPS + 0.4, x + 1.8, z0 - 0.3, 0.011), [0.0, 1.0, 0.0], color(BLUE_POOL).unlit()));
        m.push(face(up(x - 1.8, z0, x + 1.8, z0 + 2.2, 0.011), [0.0, 1.0, 0.0], color(BLUE_POOL).unlit()));
        if (x / 16.0).round() as i64 % 2 == 0 && !(s0 - 8.0..s1 + 8.0).contains(&x) {
            put(&tall, &Xf::at([x, 0.2, ROAD_Z]).then(Xf::ry(PI)), m);
            put(&arm, &Xf::at([x, 0.2, ROAD_Z]), m);
        }
        x += 16.0;
    }
    let mut z = z1 + 10.0;
    while z <= 240.0 {
        put(&tall, &Xf::at([s0 - 0.8, 0.0, z]).then(Xf::ry(FRAC_PI_2)), m);
        z += 24.0;
    }
    // The junction's lights: each head's box on its pole, from the ground (or the strip down the middle).
    for (at, face, _) in super::road::HEADS {
        let foot = if (at[2] - ROAD_Z).abs() < 1.0 { 0.2 } else { 0.0 };
        let across = [face[2].abs(), 0.0, face[0].abs()];
        let box_at = |along: f32, side: f32, up: f32| add(at, add(mul(face, along), add(mul(across, side), [0.0, up, 0.0])));
        m.extend(cube(sub(box_at(-0.06, -0.06, 0.0), [0.0, at[1] - foot, 0.0]), box_at(0.06, 0.06, -0.55), all(color(STEEL)), false));
        let (lo, hi) = (box_at(-0.17, -0.2, -0.58), box_at(0.17, 0.2, 0.58));
        m.extend(cube([lo[0].min(hi[0]), lo[1], lo[2].min(hi[2])], [lo[0].max(hi[0]), hi[1], lo[2].max(hi[2])], all(color([38, 40, 46])), false));
    }
}

/// Past the park's road and the rim, out to the horizon: the Moon's ground all round (but under the city, which has its own,
/// city.rs's) and the road on out across it, its sidewalks and the strip down its middle. Not in the baked light: too far off for
/// the park's light, and too big.
pub(super) static FAR_ROAD: LazyLock<Fixed> = LazyLock::new(|| {
    let mut m = Vec::new();
    let (g, w, r) = (RIM_AT + 60.0, 4000.0, FAR_OUT);
    let (z0, z1) = (ROAD_NEAR - WALK, ROAD_FAR + WALK);
    let up = |x0: f32, z0: f32, x1: f32, z1: f32, y: f32| [[x0, y, z0], [x1, y, z0], [x1, y, z1], [x0, y, z1]];
    for (x0, za, x1, zb) in [(-w, g, w, w), (g, -500.0, w, z0), (g, z1, w, g), (-w, -500.0, -g, z0), (-w, z1, -g, g), (-g, -500.0, g, -g), (-w, -4300.0, -2600.0, -500.0), (2600.0, -4300.0, w, -500.0), (-w, -w, w, -4300.0)] {
        m.push(quad(up(x0, za, x1, zb, -0.01), [0.0, 1.0, 0.0], FAR));
    }
    // Past the road's own ends the ground goes on, at the road's width.
    for (x0, x1) in [(r, w), (-w, -r)] {
        m.push(quad(up(x0, z0, x1, z1, -0.01), [0.0, 1.0, 0.0], FAR));
    }
    let (m0, m1) = (ROAD_Z - MEDIAN / 2.0, ROAD_Z + MEDIAN / 2.0);
    for (x0, x1) in [(ROAD_OUT, r), (-r, -ROAD_OUT)] {
        m.push(quad(up(x0, ROAD_NEAR, x1, ROAD_FAR, 0.008), [0.0, 1.0, 0.0], ASPHALT));
        m.push(quad(up(x0, z0, x1, ROAD_NEAR, 0.006), [0.0, 1.0, 0.0], CONCRETE_DARK));
        m.push(quad(up(x0, ROAD_FAR, x1, z1, 0.006), [0.0, 1.0, 0.0], CONCRETE_DARK));
        m.extend(cube([x0, 0.0, m0], [x1, 0.2, m1], one(Side::Top, color(CONCRETE_DARK), color(CURB)), false));
    }
    // The lamps go on as the park's do, out to the rim's far foot (past it they're `FAR_LAMPS`'s dots).
    let (tall, arm) = (lamp(6.5), lamp_arm(6.5));
    let mut x = 176.0f32;
    while x <= ROAD_OUT {
        for x in [x, -x] {
            put(&tall, &Xf::at([x, 0.0, ROAD_NEAR - KERB_LAMPS]), &mut m);
            m.push(face(up(x - 1.8, ROAD_NEAR - KERB_LAMPS + 0.4, x + 1.8, ROAD_NEAR - 0.3, 0.011), [0.0, 1.0, 0.0], color(BLUE_POOL).unlit()));
            m.push(face(up(x - 1.8, ROAD_NEAR, x + 1.8, ROAD_NEAR + 2.2, 0.011), [0.0, 1.0, 0.0], color(BLUE_POOL).unlit()));
            if (x / 16.0).round() as i64 % 2 == 0 {
                put(&tall, &Xf::at([x, 0.2, ROAD_Z]).then(Xf::ry(PI)), &mut m);
                put(&arm, &Xf::at([x, 0.2, ROAD_Z]), &mut m);
            }
        }
        x += 16.0;
    }
    Fixed::of(m, super::super::bumps::fine_twin)
});

/// The road's lamps out past `FAR_ROAD`'s, too far off to be more than their light: one on the kerb and two back to back on the
/// strip down the middle every so far, each way, out to the road's ends.
pub(super) static FAR_LAMPS: LazyLock<Vec<V3>> = LazyLock::new(|| {
    let mut at = Vec::new();
    let mut x = (ROAD_OUT / 32.0).floor() * 32.0 + 32.0;
    while x < super::road::END {
        for side in [-1.0f32, 1.0] {
            at.extend([[side * x, 6.35, ROAD_NEAR - 0.25], [side * x, 6.55, ROAD_Z - 1.55], [side * x, 6.55, ROAD_Z + 1.55]]);
        }
        x += 32.0;
    }
    at
});

/// The far Moon: a plain past the park's ground out to the rim, and the rim, low hills all round, so that the ground meets
/// something wherever a camera looks: cut through where the road goes out each way (`CUT`), its sides sloping down into the cut;
/// and low toward the city (`CITY_SIDE`).
fn far_moon(m: &mut Mesh) {
    let (n, g) = (NEAR_GROUND, RIM_AT + 60.0);
    let up = |x0: f32, z0: f32, x1: f32, z1: f32| [[x0, -0.01, z0], [x1, -0.01, z0], [x1, -0.01, z1], [x0, -0.01, z1]];
    for (x0, z0, x1, z1) in [(-g, -g, g, -n), (-g, n, g, g), (-g, -n, -n, n), (n, -n, g, n)] {
        m.push(quad(up(x0, z0, x1, z1), [0.0, 1.0, 0.0], FAR));
    }
    let k = 144usize;
    for i in 0..k {
        let (a0, a1) = (i as f32 / k as f32 * TAU, (i + 1) as f32 / k as f32 * TAU);
        let high = |j: usize| {
            // How far round from the road's cut, either way.
            let deg = (j % k) as f32 / k as f32 * 360.0;
            let off = [deg, 180.0 - deg].iter().map(|&d| {
                let d = d.rem_euclid(360.0);
                if d < CUT.0 { CUT.0 - d } else if d > CUT.1 { (d - CUT.1).min(360.0 - d + CUT.0) } else { 0.0 }
            }).fold(f32::MAX, f32::min);
            let u = (off / CUT_SLOPE).clamp(0.0, 1.0);
            // Its hills as they were, a hill every three segments, smoothly between.
            let hill = |n: usize| 5.0 + 9.0 * pms_draw::solid::noise(&[(n % (k / 3)) as i64, 77]) as f32 / 255.0;
            let f = (j % 3) as f32 / 3.0;
            let tall = hill(j / 3) * (1.0 - f) + hill(j / 3 + 1) * f;
            let into = (deg - CITY_SIDE.0).min(CITY_SIDE.1 - deg) / CITY_SLOPE;
            let w = into.clamp(0.0, 1.0);
            let w = w * w * (3.0 - 2.0 * w);
            let tall = tall + (tall * CITY_LOW / 14.0 - tall) * w;
            tall * u * u * (3.0 - 2.0 * u)
        };
        let (h0, h1) = (high(i), high(i + 1));
        if h0 < 0.05 && h1 < 0.05 {
            continue;
        }
        let p = |a: f32, r: f32, y: f32| [a.cos() * r, y, a.sin() * r];
        let mid = (a0 + a1) / 2.0;
        let inward = [-mid.cos(), 0.6, -mid.sin()];
        m.push(quad([p(a0, RIM_AT, 0.0), p(a1, RIM_AT, 0.0), p(a1, RIM_AT + 40.0, h1), p(a0, RIM_AT + 40.0, h0)], inward, RIM));
        m.push(quad([p(a0, RIM_AT + 40.0, h0), p(a1, RIM_AT + 40.0, h1), p(a1, RIM_AT + 80.0, 0.0), p(a0, RIM_AT + 80.0, 0.0)], [mid.cos(), 0.6, mid.sin()], RIM));
    }
}

// --- What there is to skate -----------------------------------------------------------------------------------------------------

/// What a piece is faced with: where it's skated, its sides and back, and the stripe along the top of them, if it has one.
#[derive(Clone, Copy)]
pub(super) struct Finish {
    pub top: Rgb,
    pub side: Rgb,
    pub stripe: Option<Rgb>,
}

pub(super) const WOOD: Finish = Finish { top: PLY, side: PLY_DARK, stripe: None };
const PLAIN: Finish = Finish { top: CONCRETE, side: CONCRETE_DARK, stripe: None };

fn finish(p: &Piece) -> Finish {
    match p.name {
        "south wall" | "divide" => Finish { stripe: Some(PEE), ..PLAIN },
        "west wall" | "far west wall" | "north wall" | "north-west wall" => Finish { stripe: Some(RED), ..PLAIN },
        "east wall" => Finish { stripe: Some(NAVY), ..PLAIN },
        // The big ones are plywood, the crater and the corners a pool's blue.
        "big wall" | "big east wall" | "big spine" | "south-east bowl" => Finish { stripe: Some(RED), ..WOOD },
        "south-west bowl" | "north-east bowl" | "north-west bowl" | "crater" => Finish { top: POOL, ..PLAIN },
        "gap" => Finish { stripe: Some(PEE), ..WOOD },
        "hill" => Finish { top: PAVING, ..PLAIN },
        "pipe" | "pipe spine" => Finish { stripe: Some(PEE), ..WOOD },
        "spine" => Finish { stripe: Some(RED), ..WOOD },
        "far spine" | "little quarter" => Finish { stripe: Some(NAVY), ..WOOD },
        "plaza" | "stairs" => Finish { top: PAVING, ..PLAIN },
        _ => PLAIN,
    }
}

/// How far round a curve each of its faces goes; and how far the faces round a corner or a bowl may be from what they're the faces of.
const FACET: f32 = 0.17;
const SWING_OFF: f32 = 0.035;

/// A piece of a level, faced as `with` says: along its outline a face at a time, pulled out sideways or swung round as it is, and
/// its two ends.
pub(super) fn piece(p: &Piece, with: Finish, m: &mut Mesh) {
    let pts = p.outline.points(FACET);
    // Each face of its outline: from where to where, and which way it faces; what goes straight down (its back) is its side's.
    let faces: Vec<([f32; 2], [f32; 2], [f32; 2])> = pts
        .windows(2)
        .filter_map(|w| {
            let (a, b) = (w[0].0, w[1].0);
            let d = [b[0] - a[0], b[1] - a[1]];
            (d[0].hypot(d[1]) > 1e-4).then_some((a, b, [-d[1], d[0]]))
        })
        .collect();
    match p.sweep {
        Sweep::Straight { half } => {
            for (a, b, n) in &faces {
                let up = norm([n[0], n[1], 0.0])[1] > 0.02 || n[0] < 0.0 && p.kind == Kind::Ramp;
                m.push(quad([p.out([a[0], a[1], -half]), p.out([b[0], b[1], -half]), p.out([b[0], b[1], half]), p.out([a[0], a[1], half])], p.out_way([n[0], n[1], 0.0]), if up { with.top } else { with.side }));
            }
            // Its ends, down to the ground; and the stripe along the top of them, and of its back.
            let top = p.outline.high();
            for side in [-1.0f32, 1.0] {
                let n = p.out_way([0.0, 0.0, side]);
                for (a, b, _) in faces.iter().filter(|(a, b, _)| b[0] - a[0] > 1e-4) {
                    m.push(quad([p.out([a[0], 0.0, side * half]), p.out([b[0], 0.0, side * half]), p.out([b[0], b[1], side * half]), p.out([a[0], a[1], side * half])], n, with.side));
                }
                if let (Some(c), Some((x0, x1))) = (with.stripe, deck(p)) {
                    let z = side * (half + 0.01);
                    m.push(quad([p.out([x0, top - 0.5, z]), p.out([x1, top - 0.5, z]), p.out([x1, top - 0.2, z]), p.out([x0, top - 0.2, z])], n, c));
                }
            }
            if let (Some(c), Some(back)) = (with.stripe, faces.last().filter(|(a, b, _)| b[0] - a[0] < 1e-4 && a[1] > b[1])) {
                let x = back.0[0] + 0.01;
                m.push(quad([p.out([x, top - 0.5, -half]), p.out([x, top - 0.5, half]), p.out([x, top - 0.2, half]), p.out([x, top - 0.2, -half])], p.out_way([1.0, 0.0, 0.0]), c));
            }
        }
        Sweep::Round { r, half } => {
            let swing = (8.0 * SWING_OFF / (r + p.outline.long())).sqrt();
            let turns = (2.0 * half / swing).ceil().max(2.0) as usize;
            let at = |q: [f32; 2], a: f32| p.out([(r + q[0]) * a.cos() - r, q[1], (r + q[0]) * a.sin()]);
            for k in 0..turns {
                let (a0, a1) = (half * (2.0 * k as f32 / turns as f32 - 1.0), half * (2.0 * (k + 1) as f32 / turns as f32 - 1.0));
                let mid = (a0 + a1) / 2.0;
                for (a, b, n) in &faces {
                    let back = n[1].abs() < 1e-4 && n[0] > 0.0;
                    m.push(quad([at(*a, a0), at(*b, a0), at(*b, a1), at(*a, a1)], p.out_way([n[0] * mid.cos(), n[1], n[0] * mid.sin()]), if back { with.side } else { with.top }));
                }
            }
            // Its ends, where it stops in the open: a corner's are against what it's the corner of.
            if half > std::f32::consts::FRAC_PI_4 + 0.01 {
                for side in [-1.0f32, 1.0] {
                    let n = p.out_way([-half.sin(), 0.0, side * half.cos()]);
                    for (a, b, _) in faces.iter().filter(|(a, b, _)| b[0] - a[0] > 1e-4) {
                        m.push(quad([at([a[0], 0.0], side * half), at([b[0], 0.0], side * half), at(*b, side * half), at(*a, side * half)], n, with.side));
                    }
                }
            }
        }
    }
}

/// From where to where along a ramp's outline its deck goes, the highest level bit of it.
fn deck(p: &Piece) -> Option<(f32, f32)> {
    let top = p.outline.high();
    let level: Vec<f32> = p.outline.points(FACET).iter().filter(|(q, _)| q[1] > top - 1e-3).map(|(q, _)| q[0]).collect();
    Some((level.iter().copied().reduce(f32::min)?, level.iter().copied().reduce(f32::max)?)).filter(|(a, b)| b - a > 0.3)
}

/// The stairs: each step's front and top, under the slope that his wheels have them as, their noses on it; and their sides.
fn stairs(p: &Piece, with: Finish, m: &mut Mesh) {
    let Sweep::Straight { half } = p.sweep else { return };
    let (deep, high) = (p.outline.long(), p.outline.high());
    for k in 1..=STEPS {
        let u = |k: usize| k as f32 / STEPS as f32;
        let (x0, x1, y0, y1) = (deep * u(k), deep * u((k + 1).min(STEPS)), high * u(k - 1), high * u(k));
        m.push(quad([p.out([x0, y0, -half]), p.out([x0, y0, half]), p.out([x0, y1, half]), p.out([x0, y1, -half])], p.out_way([-1.0, 0.0, 0.0]), with.side));
        if x1 > x0 {
            m.push(quad([p.out([x0, y1, -half]), p.out([x1, y1, -half]), p.out([x1, y1, half]), p.out([x0, y1, half])], [0.0, 1.0, 0.0], with.top));
            for side in [-half, half] {
                m.push(quad([p.out([x0, 0.0, side]), p.out([x1, 0.0, side]), p.out([x1, y1, side]), p.out([x0, y1, side])], p.out_way([0.0, 0.0, side]), with.side));
            }
        }
        // A worn yellow line along each nose.
        if k < STEPS {
            m.push(quad([p.out([x0, y1 + 0.004, -half]), p.out([x0 + 0.06, y1 + 0.004, -half]), p.out([x0 + 0.06, y1 + 0.004, half]), p.out([x0, y1 + 0.004, half])], [0.0, 1.0, 0.0], LINE_PAINT));
        }
    }
}

/// A fence: posts, a bar along their tops and rails below; the bars of the one across a gap people come in by, yellow.
fn fence(p: &Piece, m: &mut Mesh) {
    const HIGH: f32 = 1.1;
    let top = p.outline.high();
    let foot = if p.name == "fence" { top - HIGH } else { 0.0 };
    let bar = match p.name {
        "gate" => PEE,
        "railing" => STEEL,
        _ => RED,
    };
    let x = p.outline.long() / 2.0;
    let at: Vec<V3> = match p.sweep {
        Sweep::Straight { half } => {
            let n = (half / 1.1).ceil().max(1.0) as usize;
            (0..=n).map(|k| p.out([x, 0.0, half * (2.0 * k as f32 / n as f32 - 1.0)])).collect()
        }
        Sweep::Round { r, half } => {
            let n = (2.0 * half * r / 2.2).ceil().max(2.0) as usize;
            (0..=n).map(|k| half * (2.0 * k as f32 / n as f32 - 1.0)).map(|a| p.out([(r + x) * a.cos() - r, 0.0, (r + x) * a.sin()])).collect()
        }
    };
    let over = |q: V3, y: f32| [q[0], y, q[2]];
    for q in &at {
        m.extend(cube([q[0] - 0.03, foot, q[2] - 0.03], [q[0] + 0.03, top - 0.03, q[2] + 0.03], all(color(STEEL)), false));
    }
    for w in at.windows(2) {
        beam(over(w[0], top - 0.03), over(w[1], top - 0.03), 0.035, bar, m);
        // A rail half way down; on one as tall as a gate, one every so often down it, so that it's seen to be in the way.
        let rails = ((top - foot) / 0.55).round().max(2.0) as usize;
        for k in 1..rails {
            let y = top - (top - foot) * k as f32 / rails as f32;
            beam(over(w[0], y), over(w[1], y), 0.02, STEEL, m);
        }
    }
}

/// A level, as it's skated: its pieces, the steel along its ramps' tops, its rails on their legs, and its ledges' edges.
fn level(l: &Level, m: &mut Mesh) {
    let from = m.len();
    for p in &l.pieces {
        match p.kind {
            Kind::Ramp | Kind::Block | Kind::Prop if super::yard::ours(p.name) => super::yard::lot_piece(p, m),
            Kind::Prop => {}
            Kind::Wall => fence(p, m),
            Kind::Stairs => stairs(p, finish(p), m),
            Kind::Ramp | Kind::Block => piece(p, finish(p), m),
        }
    }
    // Where pieces cross (the pyramid's two banks, each with the top), what they both have is drawn once: drawn twice, which shows
    // would change from one picture to the next.
    let (mut seen, mut k) = (std::collections::HashSet::new(), 0);
    m.retain(|f| {
        k += 1;
        if k <= from {
            return true;
        }
        let mut corners = f.pts.map(|p| p.map(|x| (x * 1000.0).round() as i64));
        corners.sort_unstable();
        seen.insert((corners, f.n.map(|x| (x * 100.0).round() as i64)))
    });
    for r in &l.rails {
        match r.of {
            Of::Coping => beam(r.a, r.b, 0.04, STEEL, m),
            Of::Ledge => {
                let c = match r.name {
                    "hubba" | "south pad" | "north pad" | "yard pad" | "valley pad" => RED,
                    "plaza ledge" | "promenade" | "container edge" => STEEL,
                    _ => PEE,
                };
                let drop = |p: V3| [p[0], p[1] - 0.02, p[2]];
                beam(drop(r.a), drop(r.b), 0.024, c, m);
            }
            // The lot's I-beam is the yard's to draw (yard.rs).
            Of::Rail if r.name == "beam rail" => {}
            Of::Rail => {
                let [a, b] = bar(r);
                beam(a, b, BAR, match r.name { "round bar" | "west rail" | "plaza rail" | "crater rail" => PEE, "hill rail" | "pipeline" => RED, _ => STEEL }, m);
                for (q, y) in posts(r, l) {
                    m.extend(cube([q[0] - POST, y, q[2] - POST], [q[0] + POST, q[1] - 0.06, q[2] + POST], all(color(CONCRETE_DARK)), false));
                    if y < 0.01 {
                        m.extend(cube([q[0] - 0.14, 0.0, q[2] - 0.14], [q[0] + 0.14, 0.03, q[2] + 0.14], all(color(CONCRETE_DARK)), false));
                    }
                }
            }
        }
    }
    // Under the pipe, its flat.
    let ([x, z], (_, _, flat, wide)) = (pms_skate::park::plan().pipe_at, pms_skate::park::plan().pipe);
    m.push(quad([[x - flat / 2.0, 0.01, z - wide / 2.0], [x + flat / 2.0, 0.01, z - wide / 2.0], [x + flat / 2.0, 0.01, z + wide / 2.0], [x - flat / 2.0, 0.01, z + wide / 2.0]], [0.0, 1.0, 0.0], PLY));
}

/// How thick a rail's bar is from its middle to its side, and its posts.
const BAR: f32 = 0.035;
const POST: f32 = 0.03;

/// A rail's bar, end to end: its top's where his trucks are, the bar under that.
fn bar(r: &Rail) -> [V3; 2] {
    [r.a, r.b].map(|p| [p[0], p[1] - BAR, p[2]])
}

/// Where a rail's posts are: each where it meets the rail's line (its top's 6 cm under that), and the height of the ground under it.
/// One near each end, and every 2 m or so between.
fn posts<'a>(r: &'a Rail, l: &'a Level) -> impl Iterator<Item = (V3, f32)> + 'a {
    let n = (r.long() / 2.0).ceil().max(1.0) as usize;
    (0..=n).map(move |k| {
        let q = r.at(0.12 + (r.long() - 0.24) * k as f32 / n as f32);
        (q, l.high_at(q[0], q[2]))
    })
}

/// What's too thin for the baked light to shadow (its texels are a fraction of a metre, a rail's bar 7 cm across and its posts 6, a
/// floodlight's mast 24), which casts its shadows as a skater does instead (shade.rs), and which the bake leaves out of what's in a
/// light's way (gi.rs's `Tri::thin`): each rail, its bar and posts as capsules (ends, radius), its bar's middle, and the ground under
/// that; each floodlight's mast (`mast`), its middle and foot.
pub(super) struct Thin {
    pub limbs: Vec<(V3, V3, f32)>,
    pub mid: V3,
    pub ground: V3,
    /// Its bar (or mast), end to end; and a box round all of it.
    pub bar: [V3; 2],
    pub lo: V3,
    pub hi: V3,
    pub mast: bool,
}

impl Thin {
    fn of(limbs: Vec<(V3, V3, f32)>, mid: V3, ground: V3, bar: [V3; 2], mast: bool) -> Thin {
        let ends = limbs.iter().flat_map(|(a, b, _)| [*a, *b]);
        let round = limbs.iter().map(|l| l.2).fold(0.0f32, f32::max) * 1.5 + 0.02;
        let lo = ends.clone().fold([f32::MAX; 3], |lo, p| std::array::from_fn(|k| lo[k].min(p[k] - round)));
        let hi = ends.fold([f32::MIN; 3], |hi, p| std::array::from_fn(|k| hi[k].max(p[k] + round)));
        Thin { limbs, mid, ground, bar, lo, hi, mast }
    }

    /// How far `p` is from its bar.
    pub(super) fn from(&self, p: V3) -> f32 {
        let [a, b] = self.bar;
        let ab = sub(b, a);
        let k = (pms_draw::solid::dot(sub(p, a), ab) / pms_draw::solid::dot(ab, ab).max(1e-6)).clamp(0.0, 1.0);
        let off = sub(p, add(a, mul(ab, k)));
        pms_draw::solid::dot(off, off).sqrt()
    }

    /// Half its bar's length.
    pub(super) fn half(&self) -> f32 {
        let ab = sub(self.bar[1], self.bar[0]);
        pms_draw::solid::dot(ab, ab).sqrt() / 2.0
    }
}

pub(super) static THIN: LazyLock<Vec<Thin>> = LazyLock::new(|| {
    let l = &*pms_skate::park::PARK;
    l.rails
        .iter()
        .filter(|r| matches!(r.of, Of::Rail))
        .map(|r| {
            let [a, b] = bar(r);
            // As round as the bar's and posts' square is, near enough: between as wide as a side and as a diagonal. The lot's I-beam is
            // its flanges and its web (yard.rs), on cinder blocks, which are no posts and shadow as the baked light has them.
            let mut limbs = vec![(a, b, BAR * 1.2)];
            if r.name == "beam rail" {
                let down = |y: f32| (sub(r.a, [0.0, y, 0.0]), sub(r.b, [0.0, y, 0.0]));
                limbs = [(0.01, 0.071), (0.07, 0.05), (0.13, 0.071)].map(|(y, round)| { let (a, b) = down(y); (a, b, round) }).to_vec();
            } else {
                limbs.extend(posts(r, l).map(|(q, y)| ([q[0], y, q[2]], [q[0], q[1] - 0.06, q[2]], POST * 1.2)));
            }
            let mid = mul(add(a, b), 0.5);
            let ground = [mid[0], l.high_at(mid[0], mid[2]), mid[2]];
            Thin::of(limbs, mid, ground, [a, b], false)
        })
        .chain(floods().iter().enumerate().filter(|(k, f)| floods()[..*k].iter().all(|other| other.foot != f.foot)).map(|(_, f)| {
            let [x, z] = f.foot;
            let (a, b) = ([x, MAST_FOOT, z], [x, lamps().high, z]);
            // Its foot's on the Moon's flat: the game's pillar for it (`props`) is as high as it, and its ground there too.
            Thin::of(vec![(a, b, MAST * 1.2)], mul(add(a, b), 0.5), [x, 0.0, z], [a, b], true)
        }))
        .collect()
});

/// Where what's called `name` is put in the park, all of them, and how each is turned.
pub(super) fn put_at(name: &'static str) -> impl Iterator<Item = (V3, f32)> {
    props().iter().filter(move |p| p.name == name).map(|p| ([p.at[0], 0.0, p.at[1]], p.h))
}

// --- All of it --------------------------------------------------------------------------------------------------------------------

/// The park, but the flag and what moves: handed to the graphics card once, and kept there.
pub(super) static PARK: LazyLock<Fixed> = LazyLock::new(|| {
    let ground = NEAR_GROUND;
    let mut m = cube([-ground, -0.2, -ground], [ground, 0.0, ground], only(Side::Top, textured(moon_top)), false);
    far_moon(&mut m);
    road(&mut m);
    level(&pms_skate::park::PARK, &mut m);
    super::yard::yard(&mut m);
    // The floodlights round the park, and a few lamps of its own past its fences, facing away: one lit the deck it stood by white.
    floodlights(&mut m);
    let short = lamp(4.6);
    for (x, z, h) in [(-58.5, 8.0, -FRAC_PI_2), (-58.5, -8.0, -FRAC_PI_2), (63.0, 6.0, FRAC_PI_2), (63.0, 30.0, FRAC_PI_2), (-15.0, -50.0, PI), (16.0, -50.0, PI)] {
        put(&short, &Xf::at([x, 0.0, z]).then(Xf::ry(h)), &mut m);
    }
    // What makes it a place people use, and the town out past the road (dress.rs).
    super::dress::dress(&mut m);
    Fixed::of(m, super::super::bumps::fine_twin)
});

#[cfg(test)]
mod tests {
    use super::*;

    /// What the game has standing for a floodlight's mast (the level's `props`) is where one's drawn: a mast moved and not in the
    /// game is one he rides through; and one in the game and not drawn, one he rides round for nothing.
    #[test]
    fn the_game_has_the_masts_where_theyre_drawn() {
        let feet: Vec<[f32; 2]> = floods().iter().map(|f| f.foot).collect();
        for p in props().iter().filter(|p| p.name == "flood") {
            assert!(feet.iter().any(|f| (f[0] - p.at[0]).hypot(f[1] - p.at[1]) < 0.01), "the game has a mast at {:?} that isn't drawn", p.at);
        }
        for f in &feet {
            let has = props().iter().any(|p| p.name == "flood" && (f[0] - p.at[0]).hypot(f[1] - p.at[1]) < 0.01);
            assert!(has || !pms_skate::park::inside([f[0], 0.0, f[1]]), "the mast at {f:?} is in the park and not in the game");
        }
    }

    /// No two of the park's faces are drawn over each other, facing the same way on the same spot, over more than `MOST` square metres,
    /// where the cameras go: which of them shows would change from one picture to the next as the camera moves, each lit by its own
    /// light (a z-fight). What's built twice is the usual cause (a deck's underside, a floodlight's mast, the pyramid's top, each 4 m²
    /// and more); what's left is corners and what's inside something else, each under a square metre.
    #[test]
    fn no_two_faces_are_drawn_over_each_other() {
        use pms_draw::solid::dot;
        use std::collections::HashMap;
        const MOST: f32 = 2.0;
        let faces: &[Face] = &PARK;
        let plane = |f: &Face| dot(f.n, f.pts[0]);
        let mid = |f: &Face| f.pts.iter().fold([0.0; 3], |s, p| add(s, mul(*p, 0.25)));
        let area = |f: &Face| {
            let c = cross(sub(f.pts[1], f.pts[0]), sub(f.pts[3], f.pts[0]));
            dot(c, c).sqrt()
        };
        // Whether `p`, on `b`'s plane, is inside it.
        let inside = |p: V3, b: &Face| {
            let side = |k: usize| dot(cross(sub(b.pts[(k + 1) % 4], b.pts[k]), sub(p, b.pts[k])), b.n);
            (0..4).all(|k| side(k) > 1e-5) || (0..4).all(|k| side(k) < -1e-5)
        };
        // How much of `a` is over `b`, near enough.
        let over = |a: &Face, b: &Face| {
            let spots = (0..10).flat_map(|i| (0..10).map(move |j| ((i as f32 + 0.5) / 10.0, (j as f32 + 0.5) / 10.0)));
            let at = |u: f32, v: f32| std::array::from_fn(|k| (a.pts[0][k] * (1.0 - u) + a.pts[1][k] * u) * (1.0 - v) + (a.pts[3][k] * (1.0 - u) + a.pts[2][k] * u) * v);
            spots.filter(|&(u, v)| inside(at(u, v), b)).count() as f32 / 100.0 * area(a)
        };
        // Those where a camera may look: near enough, and not under the ground.
        let mut by: HashMap<([i32; 3], i64), Vec<usize>> = HashMap::new();
        for (i, f) in faces.iter().enumerate() {
            let m = mid(f);
            if m[0].hypot(m[2]) < 140.0 && !(f.n[1] < -0.9 && m[1] < 0.06) {
                by.entry((f.n.map(|x| (x * 50.0).round() as i32), (plane(f) * 500.0).round() as i64)).or_default().push(i);
            }
        }
        let bounds: Vec<(V3, V3)> = faces.iter().map(|f| (f.pts.iter().fold([f32::MAX; 3], |lo, p| std::array::from_fn(|k| lo[k].min(p[k]))), f.pts.iter().fold([f32::MIN; 3], |hi, p| std::array::from_fn(|k| hi[k].max(p[k]))))).collect();
        let apart = |i: usize, j: usize| (0..3).any(|k| bounds[i].1[k] < bounds[j].0[k] - 0.001 || bounds[j].1[k] < bounds[i].0[k] - 0.001);
        let mut fights = Vec::new();
        for (&(n, d), these) in &by {
            for dd in [0, 1] {
                let Some(those) = by.get(&(n, d + dd)) else { continue };
                for &i in these {
                    for &j in those {
                        let (a, b) = (&faces[i], &faces[j]);
                        if (dd == 0 && j <= i) || apart(i, j) || dot(a.n, b.n) < 0.999 || (plane(a) - plane(b)).abs() > 0.001 {
                            continue;
                        }
                        let shared = over(a, b).max(over(b, a));
                        if shared > MOST {
                            fights.push(format!("{shared:.1} m² at {:?}, facing {:?}", mid(a).map(|x| (x * 10.0).round() / 10.0), a.n.map(|x| x.round())));
                        }
                    }
                }
            }
        }
        assert!(fights.is_empty(), "{} pairs of faces drawn over each other: {:?}", fights.len(), &fights[..fights.len().min(10)]);
    }

    /// Whatever's drawn in the park between somebody's shins and their shoulders is something they'd run into: a piece of the level, or one of
    /// its rails.
    #[test]
    fn whats_drawn_is_in_the_way() {
        let l = &*pms_skate::park::PARK;
        let mut m = Mesh::new();
        level(l, &mut m);
        floodlights(&mut m);
        super::super::dress::dress(&mut m);
        let mut through = std::collections::BTreeMap::<(i32, i32), (usize, V3)>::new();
        let mut looked = 0;
        for f in &m {
            for (u, v) in (0..7).flat_map(|i| (0..7).map(move |j| (i as f32 / 6.0, j as f32 / 6.0))) {
                let at = |k: usize| (f.pts[0][k] * (1.0 - u) + f.pts[1][k] * u) * (1.0 - v) + (f.pts[3][k] * (1.0 - u) + f.pts[2][k] * u) * v;
                let p = [at(0), at(1), at(2)];
                let Some(hit) = l.look([p[0], 30.0, p[2]], [p[0], -1.0, p[2]]) else { continue };
                let under = hit.at[1];
                // Not what stands on something nobody's on top of.
                if !(0.3..1.3).contains(&(p[1] - under)) || !pms_skate::park::inside(p) || hit.piece.is_some_and(|i| l.pieces[i].kind == Kind::Prop) {
                    continue;
                }
                looked += 1;
                let solid = l.apart(p).0 < 0.45 || l.rail_by([p[0], under, p[2]], 0.2).is_some();
                if !solid {
                    let e = through.entry(((p[0] / 2.0).floor() as i32, (p[2] / 2.0).floor() as i32)).or_insert((0, p));
                    e.0 += 1;
                }
            }
        }
        for (n, p) in through.values() {
            println!("{n} at {p:.1?}");
        }
        assert!(looked > 5_000 && through.is_empty(), "{} places in {looked} looked at", through.len());
    }

    /// What's drawn is what's skated: a look straight down at the park's picture, and the level's own, anywhere in it, find the same
    /// height, to a few centimetres (a curve's faces are flat), but for what isn't skated.
    #[test]
    fn whats_drawn_is_whats_skated() {
        let l = &*pms_skate::park::PARK;
        let mut m = Vec::new();
        for p in l.pieces.iter().filter(|p| matches!(p.kind, Kind::Ramp | Kind::Block)) {
            piece(p, finish(p), &mut m);
        }
        let drawn = |x: f32, z: f32| {
            m.iter().filter(|f| f.n[1] > 0.02).filter_map(|f| {
                let n = norm(cross(sub(f.pts[1], f.pts[0]), sub(f.pts[2], f.pts[0])));
                let sides: Vec<f32> = (0..4).map(|i| { let (a, b) = (f.pts[i], f.pts[(i + 1) % 4]); (b[0] - a[0]) * (z - a[2]) - (b[2] - a[2]) * (x - a[0]) }).collect();
                let within = sides.iter().all(|s| *s >= -1e-4) || sides.iter().all(|s| *s <= 1e-4);
                (within && n[1].abs() > 1e-3).then(|| f.pts[0][1] - (n[0] * (x - f.pts[0][0]) + n[2] * (z - f.pts[0][2])) / n[1])
            }).fold(0.0f32, f32::max)
        };
        let (mut looked, mut off) = (0, 0);
        for i in 0..148 {
            for j in 0..130 {
                let (x, z) = (-55.0 + i as f32 * 0.78 + 0.13, -46.0 + j as f32 * 0.76 + 0.21);
                let Some(hit) = l.look([x, 30.0, z], [x, -1.0, z]) else { continue };
                // Not where it's nearly straight up: a centimetre along is a lot more up.
                if hit.piece.is_some_and(|p| !matches!(l.pieces[p].kind, Kind::Ramp | Kind::Block)) || hit.n[1] < 0.35 {
                    continue;
                }
                looked += 1;
                off += usize::from((drawn(x, z) - hit.at[1]).abs() > 0.06);
            }
        }
        assert!(looked > 12_000 && off * 200 < looked, "{off} of {looked} places aren't as high as they're skated");
    }
}
