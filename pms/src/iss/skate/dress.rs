//! What makes the park a place people use, and what's round it out to the rim, so that it never looks empty from anywhere a
//! camera stands. All of it our own, in flat colours (no textures: nothing new for the graphics card's twins).
//!
//! - **Near, in the park:** more to skate (a pyramid, a gap with its kicker and landing, a flat bar and a kinked rail, a manual
//!   pad and cones behind his spot, a bowl, a bench and picnic tables people skate as ledges, a quarter pipe being built out of
//!   plywood with its sawhorses and stack), and what people leave about (trash cans, a boombox on the ledge, a snack kiosk and its
//!   vending machines, parked rovers, string lights, banners, paint and stickers on the ramps, abstract shapes of our own).
//! - **Far, past the road:** a habitat town of domes and blocks with their windows lit, tubes between them, masts with lights on
//!   top, a landing pad with its ship standing on it, another little park off to the right, out to the rim.
//! - **Moving, drawn each picture:** the masts' and the pad's blinking lights (`blinks`). Who's in the park is street.rs's.
//!
//! Where each thing stands is chosen clear of his three lines (park.rs's `skate_map` draws them, and the street riders' tests
//! check every way stays clear of what stands, park.rs's `blocked`).

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use super::super::bumps::{BOOT, NAVY, PEE, RED, WHITE};
use super::super::solid::{Mesh, Rgb, Side, V3, all, color, cube, one, only};
use super::park::{self, CONCRETE, CONCRETE_DARK, LAMP, STEEL, beam, polygon, prism, quad};
use super::rig::{Xf, put};

const PLY: Rgb = [198, 160, 108];
const PLY_DARK: Rgb = [150, 116, 74];
const CONE: Rgb = [246, 118, 34];
const TEAL: Rgb = [44, 176, 176];
const VIOLET: Rgb = [156, 92, 214];
const PINK: Rgb = [236, 96, 168];
const GREEN: Rgb = [92, 196, 96];
const SKY_BLUE: Rgb = [70, 160, 230];
const BIN: Rgb = [70, 104, 92];
const HAB: Rgb = [196, 198, 210];
const HAB_DARK: Rgb = [150, 152, 166];
const WINDOW: Rgb = [255, 222, 150];
const WINDOW_BLUE: Rgb = [150, 220, 255];
const TUBE: Rgb = [170, 172, 186];
const MAST: Rgb = [120, 122, 136];
/// What the paint and stickers on the ramps are, in turn.
const PAINTS: [Rgb; 6] = [PEE, TEAL, PINK, VIOLET, CONE, SKY_BLUE];

/// Where the street riders' cones and pad are, behind his spot (street.rs rides over them): along z = `BAND`.
pub(super) const BAND: f32 = 8.6;
pub(super) const CONES: [f32; 2] = [-6.6, 5.6];
/// The manual pad behind him: from x to x, and how high.
pub(super) const PAD_X: (f32, f32) = (-4.6, -1.8);
pub(super) const PAD_HIGH: f32 = 0.16;
/// A bench people sit on and skate, by the mini ramp; the home ledge's top, where somebody sits watching him.
pub(super) const BENCH: V3 = [3.6, 0.0, 30.0];
pub(super) const LEDGE_TOP: f32 = 0.42;
/// The masts' tops, and the pad's corners, where the lights blink.
const MASTS: [(V3, f32); 4] = [([-46.0, 0.0, 146.0], 34.0), ([58.0, 0.0, 178.0], 44.0), ([126.0, 0.0, 124.0], 28.0), ([-150.0, 0.0, 218.0], 40.0)];
const LANDING: V3 = [-72.0, 0.0, 156.0];
const LANDING_R: f32 = 14.0;

/// A traffic cone, its foot at `at`.
pub(super) fn cone(at: V3, out: &mut Mesh) {
    let [x, _, z] = at;
    out.extend(cube([x - 0.2, 0.0, z - 0.2], [x + 0.2, 0.04, z + 0.2], all(color(CONE)), false));
    out.extend(cube([x - 0.12, 0.04, z - 0.12], [x + 0.12, 0.26, z + 0.12], all(color(CONE)), false));
    out.extend(cube([x - 0.125, 0.26, z - 0.125], [x + 0.125, 0.33, z + 0.125], all(color(WHITE)), false));
    out.extend(cube([x - 0.07, 0.33, z - 0.07], [x + 0.07, 0.5, z + 0.07], all(color(CONE)), false));
}

/// A ring of `n` faces facing out, from radius `r0` at `y0` up to `r1` at `y1`, round `c`: a dome's band, a ship's.
#[allow(clippy::too_many_arguments)]
pub(super) fn ring(c: V3, r0: f32, y0: f32, r1: f32, y1: f32, n: usize, col: Rgb, out: &mut Mesh) {
    for i in 0..n {
        let (a0, a1) = (i as f32 / n as f32 * TAU, (i + 1) as f32 / n as f32 * TAU);
        let p = |a: f32, r: f32, y: f32| [c[0] + a.cos() * r, c[1] + y, c[2] + a.sin() * r];
        let mid = (a0 + a1) / 2.0;
        let slope = (r0 - r1) / (y1 - y0).max(1e-3);
        out.push(quad([p(a0, r0, y0), p(a1, r0, y0), p(a1, r1, y1), p(a0, r1, y1)], [mid.cos(), slope, mid.sin()], col));
    }
}

/// A dome `r` round on the ground at `c`, in three bands and a cap, its lit windows round the side that faces the park (-z).
pub(super) fn dome(c: V3, r: f32, out: &mut Mesh) {
    let bands = [(0.0f32, 1.0f32), (0.42, 0.9), (0.75, 0.62), (0.94, 0.28)];
    for w in bands.windows(2) {
        let ((y0, k0), (y1, k1)) = (w[0], w[1]);
        ring(c, r * k0, r * y0, r * k1, r * y1, 8, if y0 == 0.0 { HAB_DARK } else { HAB }, out);
    }
    let cap: Vec<V3> = (0..8).map(|i| { let a = -(i as f32) / 8.0 * TAU; [c[0] + a.cos() * r * 0.28, c[1] + r * 0.94, c[2] + a.sin() * r * 0.28] }).collect();
    polygon(&cap, [0.0, 1.0, 0.0], HAB, false, out);
    // A row of windows round its front, and a door.
    for k in -2..=2 {
        let a = -FRAC_PI_2 + k as f32 * 0.36;
        let (x, z) = (c[0] + a.cos() * r * 0.97, c[2] + a.sin() * r * 0.97);
        let y = r * 0.3;
        let w = r * 0.07;
        out.extend(cube([x - w, y, z - w * 0.3], [x + w, y + w * 1.4, z + w * 0.3], all(color(if k % 2 == 0 { WINDOW } else { WINDOW_BLUE }).unlit()), false));
    }
    let z = c[2] - r * 0.99;
    out.extend(cube([c[0] - r * 0.08, 0.0, z - 0.1], [c[0] + r * 0.08, r * 0.22, z + 0.1], all(color(NAVY)), false));
}

/// A habitat block: `w` wide, `d` deep, `h` high, at `c`: its ground floor set back behind piers, glass, a lit
/// lobby and a canopy over its door; a floor slab showing every floor; windows on its front and both ends, each with its sill,
/// lit warm or cold where somebody's in (the shops' lights, so the bake has them shine at night and dims them by day), dark glass
/// where nobody is; the red stripe under its parapet; on its roof, plant: a box or two, a tank, a mast.
pub(super) fn block(c: V3, w: f32, d: f32, h: f32, out: &mut Mesh) {
    use super::shops::{COOL, WARM};
    let (x0, x1, z0, z1) = (c[0] - w / 2.0, c[0] + w / 2.0, c[2] - d / 2.0, c[2] + d / 2.0);
    let ground = 3.4f32.min(h * 0.4);
    let seed = |k: &[i64]| super::super::solid::noise(&[&[c[0] as i64, c[2] as i64, 91], k].concat());
    // The ground floor, set back, and the body over it.
    out.extend(cube([x0 + 0.6, 0.0, z0 + 0.8], [x1 - 0.6, ground, z1 - 0.6], one(Side::Front, color([34, 40, 50]), color(HAB_DARK)), false));
    out.extend(cube([x0, ground, z0], [x1, h, z1], one(Side::Top, color(HAB_DARK), color(HAB)), false));
    // Piers along its front, the lobby's light behind the glass, the canopy over the door, lit under.
    let piers = ((w / 4.0) as i32).max(2);
    for k in 0..=piers {
        let x = x0 + 0.3 + (w - 0.6) * k as f32 / piers as f32;
        out.extend(cube([x - 0.3, 0.0, z0], [x + 0.3, ground, z0 + 0.6], all(color(HAB)), false));
    }
    out.push(park::face([[x0 + 1.0, ground - 0.5, z0 + 0.78], [x1 - 1.0, ground - 0.5, z0 + 0.78], [x1 - 1.0, ground - 0.2, z0 + 0.78], [x0 + 1.0, ground - 0.2, z0 + 0.78]], [0.0, 0.0, -1.0], color(WARM).unlit()));
    let door = c[0] + (seed(&[1]) % 3) as f32 * w * 0.15 - w * 0.15;
    out.extend(cube([door - 1.6, ground - 0.25, z0 - 1.6], [door + 1.6, ground - 0.05, z0 + 0.6], one(Side::Top, color(HAB_DARK), color([60, 64, 74])), false));
    out.push(park::face([[door - 1.4, ground - 0.26, z0 - 1.4], [door + 1.4, ground - 0.26, z0 - 1.4], [door + 1.4, ground - 0.26, z0 + 0.4], [door - 1.4, ground - 0.26, z0 + 0.4]], [0.0, -1.0, 0.0], color(WARM).unlit()));
    // Floors: a slab every one, windows between, front and ends.
    let floor = 3.1f32;
    let floors = (((h - ground - 1.2) / floor) as i32).max(1);
    for f in 0..floors {
        let y = ground + f as f32 * floor;
        out.extend(cube([x0 - 0.12, y, z0 - 0.12], [x1 + 0.12, y + 0.25, z1 + 0.12], all(color(HAB_DARK)), false));
        // (where, across, its outward normal, how wide the face is, its corner)
        for (side, wide) in [(0usize, w), (1, d), (2, d)] {
            let cols = ((wide / 2.4) as i32).max(1);
            for col in 0..cols {
                let u = (col as f32 + 0.5) / cols as f32 * wide;
                let lit = seed(&[i64::from(f), i64::from(col), side as i64]) % 5;
                let mat = match lit {
                    0 | 1 => color(WARM).unlit(),
                    2 => color(COOL).unlit(),
                    _ => color([46, 56, 70]),
                };
                let (a, b) = (y + 0.75, y + 2.45);
                let (pts, n) = match side {
                    0 => ([[x0 + u - 0.7, a, z0 - 0.03], [x0 + u + 0.7, a, z0 - 0.03], [x0 + u + 0.7, b, z0 - 0.03], [x0 + u - 0.7, b, z0 - 0.03]], [0.0, 0.0, -1.0]),
                    1 => ([[x0 - 0.03, a, z0 + u + 0.6], [x0 - 0.03, a, z0 + u - 0.6], [x0 - 0.03, b, z0 + u - 0.6], [x0 - 0.03, b, z0 + u + 0.6]], [-1.0, 0.0, 0.0]),
                    _ => ([[x1 + 0.03, a, z0 + u - 0.6], [x1 + 0.03, a, z0 + u + 0.6], [x1 + 0.03, b, z0 + u + 0.6], [x1 + 0.03, b, z0 + u - 0.6]], [1.0, 0.0, 0.0]),
                };
                out.push(park::face(pts, n, mat));
                if side == 0 {
                    out.extend(cube([x0 + u - 0.8, a - 0.12, z0 - 0.2], [x0 + u + 0.8, a, z0], all(color(HAB_DARK)), false));
                }
            }
        }
    }
    // The red stripe under the parapet, and the parapet.
    out.extend(cube([x0 - 0.05, h - 0.9, z0 - 0.05], [x1 + 0.05, h - 0.5, z0], all(color(RED)), false));
    for (lo, hi) in [([x0, h, z0], [x1, h + 0.6, z0 + 0.25]), ([x0, h, z1 - 0.25], [x1, h + 0.6, z1]), ([x0, h, z0], [x0 + 0.25, h + 0.6, z1]), ([x1 - 0.25, h, z0], [x1, h + 0.6, z1])] {
        out.extend(cube(lo, hi, all(color(HAB_DARK)), false));
    }
    // Plant on the roof: a box or two, a tank or a mast, dealt by where it is.
    for k in 0..(1 + seed(&[7]) % 2) {
        let (px, pz) = (x0 + w * (0.25 + 0.4 * k as f32), z0 + d * (0.35 + 0.2 * (seed(&[8, k]) % 2) as f32));
        out.extend(cube([px - 1.2, h, pz - 0.9], [px + 1.2, h + 1.4, pz + 0.9], one(Side::Top, color([120, 124, 134]), color([150, 154, 164])), false));
    }
    if seed(&[9]) % 2 == 0 {
        ring([x1 - 2.2, 0.0, z1 - 2.2], 1.3, h, 1.3, h + 2.4, 10, [140, 142, 150], out);
    } else {
        beam([x1 - 1.5, h, z1 - 1.5], [x1 - 1.5, h + 6.0, z1 - 1.5], 0.08, STEEL, out);
        beam([x1 - 2.2, h + 4.5, z1 - 1.5], [x1 - 0.8, h + 4.5, z1 - 1.5], 0.05, STEEL, out);
    }
}

/// A tube between two habitats, along the ground at `y`, `r` across.
pub(super) fn tube(a: V3, b: V3, r: f32, out: &mut Mesh) {
    beam(a, b, r, TUBE, out);
}

/// A mast: a lattice tower `high`, at `at`, its light on top (blinking: `blinks`).
fn mast(at: V3, high: f32, out: &mut Mesh) {
    let [x, _, z] = at;
    out.extend(cube([x - 1.2, 0.0, z - 1.2], [x + 1.2, 0.4, z + 1.2], all(color(CONCRETE_DARK)), false));
    for (dx, dz) in [(-0.6f32, -0.6f32), (0.6, -0.6), (0.6, 0.6), (-0.6, 0.6)] {
        beam([x + dx, 0.0, z + dz], [x + dx * 0.25, high, z + dz * 0.25], 0.08, MAST, out);
    }
    let mut y = 4.0;
    while y < high - 2.0 {
        let k = 1.0 - 0.75 * y / high;
        out.extend(cube([x - 0.62 * k, y, z - 0.62 * k], [x + 0.62 * k, y + 0.18, z + 0.62 * k], all(color(MAST)), false));
        y += 5.0;
    }
    // A dish partway up, facing the park, and a red-and-white top.
    out.extend(cube([x - 1.1, high * 0.6, z - 1.0], [x + 1.1, high * 0.6 + 2.0, z - 0.85], one(Side::Front, color(WHITE), color(STEEL)), false));
    out.extend(cube([x - 0.2, high, z - 0.2], [x + 0.2, high + 1.4, z + 0.2], all(color(RED)), false));
    out.extend(cube([x - 0.21, high + 0.5, z - 0.21], [x + 0.21, high + 0.9, z + 0.21], all(color(WHITE)), false));
}

/// The landing pad and the ship standing on it: a ring of tall fins, its body, its nose, its windows.
fn landing(out: &mut Mesh) {
    let c = LANDING;
    let pad: Vec<V3> = (0..8).map(|i| { let a = -(i as f32) / 8.0 * TAU; [c[0] + a.cos() * LANDING_R, 0.05, c[2] + a.sin() * LANDING_R] }).collect();
    polygon(&pad, [0.0, 1.0, 0.0], [92, 92, 104], false, out);
    let inner: Vec<V3> = (0..8).map(|i| { let a = -(i as f32) / 8.0 * TAU; [c[0] + a.cos() * 6.0, 0.06, c[2] + a.sin() * 6.0] }).collect();
    polygon(&inner, [0.0, 1.0, 0.0], PEE, false, out);
    let ship = [c[0], 0.0, c[2]];
    ring(ship, 3.0, 2.0, 3.2, 10.0, 8, WHITE, out);
    ring(ship, 3.2, 10.0, 2.6, 18.0, 8, [226, 226, 234], out);
    ring(ship, 2.6, 18.0, 0.6, 24.0, 8, RED, out);
    ring(ship, 2.4, 0.4, 3.0, 2.0, 8, [90, 92, 106], out);
    for k in 0..4 {
        let a = k as f32 * FRAC_PI_2 + PI / 4.0;
        let (dx, dz) = (a.cos(), a.sin());
        let foot = [ship[0] + dx * 5.4, 0.0, ship[2] + dz * 5.4];
        beam([ship[0] + dx * 2.8, 6.0, ship[2] + dz * 2.8], foot, 0.25, RED, out);
        beam([ship[0] + dx * 3.0, 9.0, ship[2] + dz * 3.0], [ship[0] + dx * 3.0, 0.3, ship[2] + dz * 3.0], 0.3, STEEL, out);
    }
    for y in [12.0f32, 14.5] {
        out.extend(cube([ship[0] - 0.7, y, ship[2] - 3.3], [ship[0] + 0.7, y + 1.0, ship[2] - 3.0], all(color(WINDOW).unlit()), false));
    }
}

/// The town past the road: domes, blocks, tubes between, the masts, the landing pad; and a little park of its own off to the right.
fn town(out: &mut Mesh) {
    let domes: [(V3, f32); 10] = [
        ([-38.0, 0.0, 112.0], 8.0),
        ([-14.0, 0.0, 124.0], 11.0),
        ([16.0, 0.0, 116.0], 7.0),
        ([52.0, 0.0, 120.0], 10.0),
        ([84.0, 0.0, 148.0], 13.0),
        ([-96.0, 0.0, 132.0], 9.0),
        ([-120.0, 0.0, 178.0], 14.0),
        ([10.0, 0.0, 178.0], 16.0),
        ([140.0, 0.0, 198.0], 12.0),
        ([-30.0, 0.0, 228.0], 18.0),
    ];
    for (c, r) in domes {
        dome(c, r, out);
    }
    for (c, w, d, h) in [([-62.0, 0.0, 118.0], 12.0, 8.0, 8.0), ([0.0, 0.0, 112.0], 9.0, 6.0, 5.5), ([12.0, 0.0, 140.0], 14.0, 10.0, 13.0), ([-50.0, 0.0, 178.0], 16.0, 10.0, 18.0), ([108.0, 0.0, 116.0], 10.0, 8.0, 7.0), ([60.0, 0.0, 218.0], 20.0, 12.0, 24.0)] {
        block(c, w, d, h, out);
    }
    for (a, b) in [([-30.0, 1.6, 112.0], [-25.0, 1.6, 124.0]), ([-3.0, 1.6, 124.0], [-4.5, 1.6, 112.0]), ([4.5, 1.6, 112.0], [9.0, 1.6, 116.0]), ([16.0, 1.6, 123.0], [13.0, 1.6, 135.0]), ([62.0, 1.6, 120.0], [74.0, 1.6, 140.0]), ([-56.0, 1.6, 118.0], [-46.0, 1.6, 114.0])] {
        tube(a, b, 1.1, out);
    }
    for (at, high) in MASTS {
        mast(at, high, out);
    }
    landing(out);
    // The little park over to the right, past the side road: a half pipe, two quarter pipes and a fence.
    put(&park::half_pipe(&park::MINI), &Xf::at([78.0, 0.0, 30.0]).then(Xf::ry(0.3)), out);
    let qp = park::quarter_pipe(1.4, 4.0);
    put(&qp, &Xf::at([66.0, 0.0, 12.0]).then(Xf::ry(PI)), out);
    put(&qp, &Xf::at([86.0, 0.0, 6.0]), out);
    for k in 0..6 {
        let x = 62.0 + k as f32 * 6.0;
        out.extend(cube([x - 0.06, 0.0, -4.0], [x + 0.06, 1.6, -3.9], all(color(STEEL)), false));
    }
    out.extend(cube([62.0, 1.4, -4.02], [92.0, 1.5, -3.88], all(color(STEEL)), false));
}

/// A string of lights between two poles: the poles, the line sagging between, and a bulb every so far along it in turn of colour.
fn lights(a: V3, b: V3, out: &mut Mesh) {
    let high = 3.4;
    for p in [a, b] {
        out.extend(cube([p[0] - 0.06, 0.0, p[2] - 0.06], [p[0] + 0.06, high + 0.1, p[2] + 0.06], all(color(BOOT)), false));
    }
    let n = 16;
    let at = |u: f32| [a[0] + (b[0] - a[0]) * u, high - 0.9 * 4.0 * u * (1.0 - u), a[2] + (b[2] - a[2]) * u];
    for i in 0..n {
        beam(at(i as f32 / n as f32), at((i + 1) as f32 / n as f32), 0.012, BOOT, out);
    }
    for i in 1..n {
        let p = at(i as f32 / n as f32);
        let c = [PEE, PINK, TEAL, CONE][i % 4];
        out.extend(cube([p[0] - 0.07, p[1] - 0.16, p[2] - 0.07], [p[0] + 0.07, p[1] - 0.02, p[2] + 0.07], all(color(c).unlit()), false));
    }
}

/// A pennant string: triangles in turn of colour between two points high up.
fn pennants(a: V3, b: V3, out: &mut Mesh) {
    let n = 10;
    let at = |u: f32| [a[0] + (b[0] - a[0]) * u, a[1] + (b[1] - a[1]) * u - 0.5 * 4.0 * u * (1.0 - u), a[2] + (b[2] - a[2]) * u];
    for i in 0..n {
        beam(at(i as f32 / n as f32), at((i + 1) as f32 / n as f32), 0.01, BOOT, out);
        let (p, q) = (at((i as f32 + 0.15) / n as f32), at((i as f32 + 0.85) / n as f32));
        let tip = [(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0 - 0.45, (p[2] + q[2]) / 2.0];
        let c = PAINTS[i % PAINTS.len()];
        let d = [q[0] - p[0], 0.0, q[2] - p[2]];
        let n_ = [-d[2], 0.0, d[0]];
        out.push(quad([p, q, tip, tip], n_, c));
        out.push(quad([q, p, tip, tip], [-n_[0], 0.0, -n_[2]], c));
    }
}

/// A banner pole: tall, a long strip of colour down from its arm, our own shapes on it (a moon, a wheel), no words.
fn banner(at: V3, c: Rgb, out: &mut Mesh) {
    let [x, _, z] = at;
    out.extend(cube([x - 0.08, 0.0, z - 0.08], [x + 0.08, 6.0, z + 0.08], all(color(STEEL)), false));
    out.extend(cube([x - 0.05, 5.8, z - 0.05], [x + 1.3, 5.9, z + 0.05], all(color(STEEL)), false));
    for (s, nz) in [(-0.02f32, -1.0f32), (0.02, 1.0)] {
        out.push(quad([[x + 0.15, 2.4, z + s], [x + 1.25, 2.4, z + s], [x + 1.25, 5.8, z + s], [x + 0.15, 5.8, z + s]], [0.0, 0.0, nz], c));
        let disc: Vec<V3> = (0..8).map(|i| { let a = -nz * i as f32 / 8.0 * TAU; [x + 0.7 + 0.32 * a.cos(), 4.6 + 0.32 * a.sin(), z + s * 2.0] }).collect();
        polygon(&disc, [0.0, 0.0, nz], WHITE, false, out);
        out.push(quad([[x + 0.35, 3.0, z + s * 2.0], [x + 1.05, 3.0, z + s * 2.0], [x + 0.7, 3.7, z + s * 2.0], [x + 0.7, 3.7, z + s * 2.0]], [0.0, 0.0, nz], PEE));
    }
}

/// Paint on a ramp's side, flat on a wall facing `n` at `c` (`across` along the wall): a dab of our own shape, `k` choosing which.
fn sticker(c: V3, across: V3, n: V3, size: f32, k: usize, out: &mut Mesh) {
    let col = PAINTS[k % PAINTS.len()];
    let at = |u: f32, v: f32| [c[0] + across[0] * u * size + n[0] * 0.012, c[1] + v * size, c[2] + across[2] * u * size + n[2] * 0.012];
    let pts: Vec<V3> = match k % 3 {
        // A disc, a diamond, a star-ish burst.
        0 => (0..10).map(|i| { let a = i as f32 / 10.0 * TAU; at(a.cos(), a.sin()) }).collect(),
        1 => vec![at(0.0, -1.0), at(0.8, 0.0), at(0.0, 1.0), at(-0.8, 0.0)],
        _ => (0..8).map(|i| { let a = i as f32 / 8.0 * TAU; let r = if i % 2 == 0 { 1.0 } else { 0.55 }; at(a.cos() * r, a.sin() * r) }).collect(),
    };
    // Wound round the way that faces `n`.
    let first = pts[0];
    let cross_n = super::super::solid::cross(super::super::solid::sub(pts[1], first), super::super::solid::sub(pts[2], first));
    let mut pts = pts;
    if super::super::solid::dot(cross_n, n) < 0.0 {
        pts.reverse();
    }
    if k % 3 == 2 {
        // Not convex: drawn as a disc's worth of triangles from its middle.
        let mid = at(0.0, 0.0);
        for i in 0..pts.len() {
            out.push(park::face([mid, pts[i], pts[(i + 1) % pts.len()], pts[(i + 1) % pts.len()]], n, color(col)));
        }
    } else {
        polygon(&pts, n, col, false, out);
    }
}

/// A bench: a slab on two legs, `long` along its heading, at `at` turned `h`; skated as a ledge, sat on.
fn bench(at: V3, h: f32, long: f32, out: &mut Mesh) {
    let mut m = cube([-long / 2.0, 0.38, -0.22], [long / 2.0, 0.46, 0.22], one(Side::Top, color(PLY), color(PLY_DARK)), false);
    for x in [-long / 2.0 + 0.2, long / 2.0 - 0.2] {
        m.extend(cube([x - 0.06, 0.0, -0.18], [x + 0.06, 0.38, 0.18], all(color(CONCRETE_DARK)), false));
    }
    m.extend(cube([-long / 2.0, 0.45, -0.24], [long / 2.0, 0.47, -0.2], all(color(STEEL)), false));
    put(&m, &Xf::at(at).then(Xf::ry(h)), out);
}

/// A picnic table and its two benches.
fn picnic(at: V3, h: f32, out: &mut Mesh) {
    let mut m = cube([-0.9, 0.72, -0.4], [0.9, 0.78, 0.4], one(Side::Top, color(PLY), color(PLY_DARK)), false);
    for (x, z) in [(-0.7f32, -0.3f32), (0.7, -0.3), (-0.7, 0.3), (0.7, 0.3)] {
        m.extend(cube([x - 0.05, 0.0, z - 0.05], [x + 0.05, 0.72, z + 0.05], all(color(PLY_DARK)), false));
    }
    for z in [-0.72f32, 0.72] {
        m.extend(cube([-0.9, 0.4, z - 0.14], [0.9, 0.45, z + 0.14], one(Side::Top, color(PLY), color(PLY_DARK)), false));
        for x in [-0.7f32, 0.7] {
            m.extend(cube([x - 0.04, 0.0, z - 0.04], [x + 0.04, 0.4, z + 0.04], all(color(PLY_DARK)), false));
        }
    }
    put(&m, &Xf::at(at).then(Xf::ry(h)), out);
}

/// A trash can.
fn bin(at: V3, out: &mut Mesh) {
    let [x, _, z] = at;
    out.extend(cube([x - 0.3, 0.0, z - 0.3], [x + 0.3, 0.85, z + 0.3], one(Side::Top, color([40, 44, 50]), color(BIN)), false));
    out.extend(cube([x - 0.33, 0.78, z - 0.33], [x + 0.33, 0.88, z + 0.33], all(color([92, 130, 116])), false));
}

/// A boombox on its side on the ledge, its two speakers to us.
fn boombox(at: V3, out: &mut Mesh) {
    let [x, y, z] = at;
    out.extend(cube([x - 0.32, y, z - 0.1], [x + 0.32, y + 0.26, z + 0.1], all(color([52, 54, 64])), false));
    for dx in [-0.18f32, 0.18] {
        let disc: Vec<V3> = (0..8).map(|i| { let a = -(i as f32) / 8.0 * TAU; [x + dx + 0.09 * a.cos(), y + 0.13 + 0.09 * a.sin(), z - 0.102] }).collect();
        polygon(&disc, [0.0, 0.0, -1.0], [150, 152, 166], false, out);
    }
    out.extend(cube([x - 0.05, y + 0.16, z - 0.104], [x + 0.05, y + 0.22, z - 0.1], all(color(PEE).unlit()), false));
    beam([x - 0.26, y + 0.26, z], [x - 0.2, y + 0.38, z], 0.012, STEEL, out);
    beam([x + 0.2, y + 0.38, z], [x + 0.26, y + 0.26, z], 0.012, STEEL, out);
    beam([x - 0.2, y + 0.38, z], [x + 0.2, y + 0.38, z], 0.012, STEEL, out);
}

/// The snack kiosk and its two vending machines, lit, at `at` facing -z.
fn kiosk(at: V3, out: &mut Mesh) {
    let [x, _, z] = at;
    out.extend(cube([x - 1.6, 0.0, z - 1.0], [x + 1.6, 1.1, z + 1.0], one(Side::Front, color(RED), color(HAB)), false));
    out.extend(cube([x - 1.7, 1.1, z - 1.1], [x + 1.7, 1.18, z + 1.1], all(color(PLY)), false));
    for dx in [-1.55f32, 1.55] {
        out.extend(cube([x + dx - 0.06, 1.18, z + 0.85], [x + dx + 0.06, 2.4, z + 0.97], all(color(STEEL)), false));
    }
    out.extend(cube([x - 1.6, 2.4, z + 0.8], [x + 1.6, 2.7, z + 1.0], all(color(PEE).unlit()), false));
    // An awning, striped, over the counter.
    for k in 0..6 {
        let x0 = x - 1.8 + k as f32 * 0.6;
        let p = |xx: f32, y: f32, zz: f32| [xx, y, zz];
        out.push(quad([p(x0, 2.3, z - 1.5), p(x0 + 0.6, 2.3, z - 1.5), p(x0 + 0.6, 2.75, z + 1.0), p(x0, 2.75, z + 1.0)], [0.0, 1.0, -0.45], if k % 2 == 0 { WHITE } else { RED }));
    }
    for (dx, c) in [(2.4f32, SKY_BLUE), (3.4, GREEN)] {
        out.extend(cube([x + dx - 0.45, 0.0, z - 0.4], [x + dx + 0.45, 1.9, z + 0.4], one(Side::Front, color(NAVY), color(c)), false));
        out.extend(cube([x + dx - 0.36, 0.7, z - 0.43], [x + dx + 0.2, 1.75, z - 0.4], all(color(c).unlit()), false));
        out.extend(cube([x + dx + 0.24, 1.1, z - 0.43], [x + dx + 0.36, 1.5, z - 0.4], all(color(PEE).unlit()), false));
    }
}

/// A parked rover: a low chassis on six wheels, two seats, a dish on a mast, turned `h`.
pub(super) fn rover(at: V3, h: f32, body: Rgb, out: &mut Mesh) {
    let mut m = cube([-1.5, 0.5, -0.8], [1.5, 0.75, 0.8], one(Side::Top, color(body), color(HAB_DARK)), false);
    for x in [-1.1f32, 0.0, 1.1] {
        for z in [-0.95f32, 0.95] {
            m.extend(cube([x - 0.32, 0.0, z - 0.12], [x + 0.32, 0.64, z + 0.12], |s| Some(color(if matches!(s, Side::Front | Side::Back) { [70, 72, 84] } else { [40, 40, 48] })), false));
        }
    }
    for z in [-0.35f32, 0.35] {
        m.extend(cube([-0.4, 0.75, z - 0.25], [0.1, 0.95, z + 0.25], all(color(BOOT)), false));
        m.extend(cube([-0.45, 0.95, z - 0.25], [-0.32, 1.4, z + 0.25], all(color(BOOT)), false));
    }
    m.extend(cube([0.9, 0.75, -0.04], [0.98, 2.1, 0.04], all(color(STEEL)), false));
    m.extend(cube([0.65, 2.0, -0.45], [0.72, 2.6, 0.45], one(Side::Right, color(WHITE), color(STEEL)), false));
    m.extend(cube([1.42, 0.55, -0.6], [1.52, 0.7, -0.35], all(color(LAMP).unlit()), false));
    m.extend(cube([1.42, 0.55, 0.35], [1.52, 0.7, 0.6], all(color(LAMP).unlit()), false));
    put(&m, &Xf::at(at).then(Xf::ry(h)), out);
}

/// A quarter pipe being built: its ribs, half its plywood, sawhorses, a stack of sheets, and cones round it.
fn building(at: V3, h: f32, out: &mut Mesh) {
    let (r, wide) = (1.8, 4.0);
    let mut m = Vec::new();
    let n = 6;
    let p = |i: usize| {
        let a = FRAC_PI_2 * i as f32 / n as f32;
        (r * a.sin(), r * (1.0 - a.cos()), a)
    };
    // The ribs, every so far across.
    for k in 0..5 {
        let z = -wide / 2.0 + k as f32 * wide / 4.0;
        for i in 0..n {
            let ((x0, y0, _), (x1, y1, _)) = (p(i), p(i + 1));
            beam([x0, y0, z], [x1, y1, z], 0.05, PLY_DARK, &mut m);
        }
        beam([r, 0.0, z], [r, r, z], 0.05, PLY_DARK, &mut m);
        beam([0.0, 0.02, z], [r, 0.02, z], 0.04, PLY_DARK, &mut m);
    }
    // Half of it sheeted.
    for i in 0..n {
        let ((x0, y0, a0), (x1, y1, a1)) = (p(i), p(i + 1));
        let a = (a0 + a1) / 2.0;
        m.push(quad([[x0, y0 + 0.02, -wide / 2.0], [x1, y1 + 0.02, -wide / 2.0], [x1, y1 + 0.02, 0.1], [x0, y0 + 0.02, 0.1]], [-a.sin(), a.cos(), 0.0], PLY));
    }
    put(&m, &Xf::at(at).then(Xf::ry(h)), out);
    let ahead = |dx: f32, dz: f32| {
        let (c, s) = (h.cos(), h.sin());
        [at[0] + dx * c + dz * s, 0.0, at[2] - dx * s + dz * c]
    };
    // The stack of sheets, and two sawhorses with a sheet across them.
    let stack = ahead(-1.5, 3.4);
    out.extend(cube([stack[0] - 1.2, 0.0, stack[2] - 0.6], [stack[0] + 1.2, 0.35, stack[2] + 0.6], one(Side::Top, color(PLY), color(PLY_DARK)), false));
    let horse = ahead(-2.2, -0.5);
    for dz in [-0.6f32, 0.6] {
        for dx in [-0.25f32, 0.25] {
            beam([horse[0] + dx * 1.6, 0.0, horse[2] + dz], [horse[0], 0.75, horse[2] + dz], 0.035, PLY_DARK, out);
        }
    }
    out.extend(cube([horse[0] - 0.6, 0.75, horse[2] - 1.0], [horse[0] + 0.6, 0.79, horse[2] + 1.0], all(color(PLY)), false));
    for (dx, dz) in [(-0.6f32, -3.0f32), (2.6, -2.8), (3.0, 2.8), (-0.4, 3.1)] {
        cone(ahead(dx, dz), out);
    }
}

/// An above-ground bowl: an octagon, its wall curving down inside from a coping to a flat, its outside a wall.
fn bowl(c: V3, out: &mut Mesh) {
    let (r, flat, high) = (5.4f32, 2.6f32, 1.7f32);
    let rings = [(flat, 0.0f32), (flat + 1.0, 0.18), (flat + 1.9, 0.62), (flat + 2.5, 1.2), (r, high)];
    for w in rings.windows(2) {
        let ((r0, y0), (r1, y1)) = (w[0], w[1]);
        for i in 0..8 {
            let (a0, a1) = (i as f32 / 8.0 * TAU, (i + 1) as f32 / 8.0 * TAU);
            let q = |a: f32, rr: f32, y: f32| [c[0] + a.cos() * rr, y + 0.01, c[2] + a.sin() * rr];
            let mid = (a0 + a1) / 2.0;
            let (dr, dy) = (r1 - r0, y1 - y0);
            let n = [-mid.cos() * dy, dr, -mid.sin() * dy];
            out.push(quad([q(a0, r0, y0), q(a0, r1, y1), q(a1, r1, y1), q(a1, r0, y0)], n, CONCRETE));
        }
    }
    let floor: Vec<V3> = (0..8).map(|i| { let a = -(i as f32) / 8.0 * TAU; [c[0] + a.cos() * flat, 0.012, c[2] + a.sin() * flat] }).collect();
    polygon(&floor, [0.0, 1.0, 0.0], CONCRETE, false, out);
    ring(c, r + 0.9, 0.0, r + 0.9, high, 8, CONCRETE_DARK, out);
    for i in 0..8 {
        let (a0, a1) = (i as f32 / 8.0 * TAU, (i + 1) as f32 / 8.0 * TAU);
        let q = |a: f32, rr: f32| [c[0] + a.cos() * rr, high, c[2] + a.sin() * rr];
        out.push(quad([q(a0, r), q(a1, r), q(a1, r + 0.9), q(a0, r + 0.9)], [0.0, 1.0, 0.0], CONCRETE));
        beam(q(a0, r + 0.05), q(a1, r + 0.05), 0.05, STEEL, out);
    }
    sticker([c[0], 0.5, c[2] - r - 0.9], [1.0, 0.0, 0.0], [0.0, 0.0, -1.0], 0.5, 1, out);
}

/// A pyramid: a flat top, a bank down each of its four sides; at `c`, turned `h`.
fn pyramid(c: V3, h: f32, top: f32, high: f32, run: f32, out: &mut Mesh) {
    let (t, b) = (top / 2.0, top / 2.0 + run);
    let mut m = Vec::new();
    let corners = [[-1.0f32, -1.0f32], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];
    for i in 0..4 {
        let (p, q) = (corners[i], corners[(i + 1) % 4]);
        let n = [(p[0] + q[0]) / 2.0 * high, run, (p[1] + q[1]) / 2.0 * high];
        m.push(quad([[p[0] * b, 0.0, p[1] * b], [p[0] * t, high, p[1] * t], [q[0] * t, high, q[1] * t], [q[0] * b, 0.0, q[1] * b]], n, if i % 2 == 0 { CONCRETE } else { CONCRETE_DARK }));
    }
    m.push(quad([[-t, high, -t], [-t, high, t], [t, high, t], [t, high, -t]], [0.0, 1.0, 0.0], CONCRETE));
    m.extend(cube([-t - 0.02, high, -t - 0.02], [t + 0.02, high + 0.03, -t + 0.05], all(color(PEE)), false));
    put(&m, &Xf::at(c).then(Xf::ry(h)), out);
}

/// A gap: a kicker, a stretch of nothing, and a landing ramp down, along +z from `c`.
fn gap(c: V3, out: &mut Mesh) {
    put(&park::kicker(2.4, 2.4, 0.55), &Xf::at(c).then(Xf::ry(-FRAC_PI_2)), out);
    let land = [c[0], 0.0, c[2] + 4.6];
    let mut m = Vec::new();
    prism(&[[0.0, 0.0], [0.0, 0.75], [-0.9, 0.75], [-3.2, 0.0]], 2.6, CONCRETE, CONCRETE_DARK, &mut m);
    put(&m, &Xf::at(land).then(Xf::ry(FRAC_PI_2)), out);
    for dx in [-1.6f32, 1.6] {
        cone([c[0] + dx, 0.0, c[2] + 2.6], out);
    }
}

/// A kinked rail: down, flat, down, on legs, along x from `c`.
fn kinked(c: V3, out: &mut Mesh) {
    let pts = [[0.0f32, 0.8f32], [2.0, 0.5], [3.6, 0.5], [5.6, 0.2]];
    for w in pts.windows(2) {
        let (a, b) = (w[0], w[1]);
        beam([c[0] + a[0], a[1], c[2]], [c[0] + b[0], b[1], c[2]], 0.04, STEEL, out);
    }
    for p in pts {
        out.extend(cube([c[0] + p[0] - 0.035, 0.0, c[2] - 0.035], [c[0] + p[0] + 0.035, p[1] - 0.04, c[2] + 0.035], all(color(CONCRETE_DARK)), false));
    }
    // Its run up: a little stair-height block it drops from.
    out.extend(cube([c[0] - 2.6, 0.0, c[2] - 1.0], [c[0] - 0.3, 0.75, c[2] + 1.0], one(Side::Top, color(CONCRETE), color(CONCRETE_DARK)), false));
}

/// Everything here that stands still, onto the park.
pub(super) fn dress(m: &mut Mesh) {
    // Behind his spot, where the street riders go by: two cones, a low manual pad, a bin, and on the home ledge, a boombox.
    // (The first behind the riders' lanes, where they turn; the second in it, to ollie.)
    cone([CONES[0], 0.0, BAND + 1.1], m);
    cone([CONES[1], 0.0, BAND], m);
    m.extend(cube([PAD_X.0, 0.0, BAND - 0.5], [PAD_X.1, PAD_HIGH, BAND + 0.5], one(Side::Top, color(CONCRETE), color(CONCRETE_DARK)), false));
    m.extend(cube([PAD_X.0, PAD_HIGH - 0.03, BAND - 0.52], [PAD_X.1, PAD_HIGH, BAND - 0.5], all(color(PINK)), false));
    bin([-7.0, 0.0, 5.4], m);
    bin([9.6, 0.0, 14.6], m);
    boombox([-4.15, LEDGE_TOP, 3.95], m);
    // Round the street: picnic tables and a bench, the kiosk, string lights, a pyramid.
    picnic([-11.6, 0.0, 23.0], 0.2, m);
    picnic([-8.4, 0.0, 24.4], -0.1, m);
    bench(BENCH, 0.0, 2.2, m);
    kiosk([-4.6, 0.0, 27.4], m);
    lights([-11.2, 0.0, 24.2], [-2.2, 0.0, 29.6], m);
    lights([-2.2, 0.0, 29.6], [6.8, 0.0, 28.6], m);
    pyramid([-25.4, 0.0, 21.2], 0.35, 1.6, 0.5, 1.3, m);
    // Pennants over the vert, from deck rail to deck rail at the near end, and along its far end.
    for z in [25.2f32, 36.8] {
        pennants([-12.2, 5.6, z], [-29.8, 5.6, z], m);
    }
    banner([-15.4, 0.0, 40.6], TEAL, m);
    banner([10.4, 0.0, 40.6], PINK, m);
    banner([-31.0, 0.0, 40.0], CONE, m);
    // Paint on the ramps: the vert's near end, the mini ramp's, the home quarter pipe's side, the funbox's.
    for (i, (c, size)) in [([-14.6f32, 1.6f32, 24.98f32], 0.7f32), ([-27.4, 2.3, 24.98], 0.6), ([-13.0, 3.4, 24.98], 0.35), ([-28.5, 0.9, 24.98], 0.4)].into_iter().enumerate() {
        sticker(c, [1.0, 0.0, 0.0], [0.0, 0.0, -1.0], size, i, m);
    }
    for (i, c) in [[10.0f32, 0.9f32, 26.99f32], [16.2, 1.2, 26.99]].into_iter().enumerate() {
        sticker(c, [1.0, 0.0, 0.0], [0.0, 0.0, -1.0], 0.35, i + 3, m);
    }
    // Rovers parked by the lander, a bowl, a quarter pipe being built, the gap, a flat bar and a kinked rail.
    // The space trade's brands: signs in the town, stickers on the ramps.
    super::brands::brands(m);
    rover([7.2, 0.0, 45.0], 0.5, [214, 46, 58], m);
    rover([-11.0, 0.0, 47.5], -0.3, [244, 226, 186], m);
    bowl(super::street::BOWL, m);
    building([26.0, 0.0, 40.0], PI, m);
    gap([-47.0, 0.0, 4.0], m);
    kinked([-19.0, 0.0, -5.5], m);
    m.extend(cube([4.4, 0.32, -4.6], [8.6, 0.38, -4.54], all(color(STEEL)), false));
    for x in [4.6f32, 8.4] {
        m.extend(cube([x - 0.03, 0.0, -4.6], [x + 0.03, 0.32, -4.54], all(color(CONCRETE_DARK)), false));
    }
    town(m);
    super::life::life(m);
    super::shops::strip(m);
    super::outskirts::outskirts(m);
}

/// The lights that blink: on each mast's top, a red one, once every two seconds and a half, each mast in its own time; round the
/// landing pad, white ones chasing round it. Only what `seen` says the camera can see.
pub(super) fn blinks(t: f32, seen: &dyn Fn(V3, f32) -> bool, out: &mut Mesh) {
    for (i, (at, high)) in MASTS.iter().enumerate() {
        let top = [at[0], high + 1.5, at[2]];
        if (t * 0.4 + i as f32 * 0.29).fract() < 0.22 && seen(top, 1.0) {
            out.extend(cube([top[0] - 0.45, top[1], top[2] - 0.45], [top[0] + 0.45, top[1] + 0.6, top[2] + 0.45], all(color([255, 60, 50]).unlit()), false));
        }
    }
    if seen(LANDING, LANDING_R + 2.0) {
        let lit = (t * 4.0).floor() as i64;
        for k in 0..8 {
            if (k - lit).rem_euclid(4) != 0 {
                continue;
            }
            let a = k as f32 / 8.0 * TAU;
            let p = [LANDING[0] + a.cos() * (LANDING_R - 0.6), 0.06, LANDING[2] + a.sin() * (LANDING_R - 0.6)];
            out.extend(cube([p[0] - 0.4, p[1], p[2] - 0.4], [p[0] + 0.4, p[1] + 0.3, p[2] + 0.4], only(Side::Top, color(WHITE).unlit()), false));
        }
    }
}
