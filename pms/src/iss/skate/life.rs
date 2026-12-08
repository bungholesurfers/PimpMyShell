//! Signs of life round the park: what says it's a place people come to, and come back to, rather than a set built for
//! him. Where the home shot and the cameras round his spot see it, between the kiosk and the vert, out of everybody's way:
//!
//! - **The porta-pod**: a blue plastic booth by the vert's deck, its door to the park, a moon on it, OCCUPIED in red over the door
//!   (somebody's in), a lamp over it; and somebody waiting outside, from foot to foot (street.rs's locals).
//! - **The hot dog cart**: SPACE DOGS, its umbrella striped, a lamp under it, the dog on its side; a bin by it.
//! - **A rack of boards** by the bench, three leant on it; **a bike rack** with two fat-tyred bikes by the vending machines.
//! - **The park's rules**, on a board on two posts, as a council puts up: helmets on, no skating on the lander, and so on.
//! - **What's left about**: cans and cups by the bins, a pizza box on the picnic table, a helmet left on the bench.
//!
//! The locals themselves (the waiting one, a pair at each picnic table, one on their phone) move, so they're street.rs's.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use super::super::solid::{Mesh, Rgb, Side, V3, all, color, cube, one};
use super::brands::{Set, Wall, disc, rounded};
use super::park::{STEEL, beam, polygon, quad};
use super::rig::{Xf, put};
use super::shops::{RED, WARM};

/// The porta-pod's plastic, its roof, the cart's steel and paint, the boards' and bikes' colors, the rules board's.
const POD: Rgb = [58, 112, 196];
const POD_ROOF: Rgb = [214, 222, 232];
const CART: Rgb = [196, 44, 38];
const MUSTARD: Rgb = [240, 196, 40];
const BOARD_PAINT: [Rgb; 3] = [[230, 120, 40], [60, 170, 120], [180, 70, 190]];
const BIKE: [Rgb; 2] = [[40, 150, 220], [230, 210, 60]];
const TYRE: Rgb = [30, 30, 34];
const SIGN: Rgb = [28, 92, 58];

/// Where things stand (x, z): the porta-pod (its door's middle, the door to -z), who waits by it is street.rs's; the cart; the
/// rack of boards; the bike rack; the rules board.
pub(super) const POD_AT: [f32; 2] = [-10.2, 31.0];
const CART_AT: [f32; 2] = [4.4, 33.4];
const BOARDS_AT: [f32; 2] = [6.4, 30.6];
const BIKES_AT: [f32; 2] = [4.0, 25.2];
const RULES_AT: [f32; 2] = [-8.6, 34.6];

/// All of it onto `m` (dress.rs's `dress`).
pub(super) fn life(m: &mut Mesh) {
    porta_pod(m);
    cart(m);
    boards(m);
    bikes(m);
    rules(m);
    left_about(m);
}

/// The porta-pod: a booth 1.2 by 1.2 and 2.3 tall, its roof a pale dome-ish cap, its door to the park with a moon cut in it and a
/// handle, OCCUPIED lit red over it, a lamp over that, a vent pipe up its back.
fn porta_pod(m: &mut Mesh) {
    let [x, z] = POD_AT;
    let (hw, hd, high) = (0.6f32, 0.6f32, 2.25f32);
    m.extend(cube([x - hw, 0.0, z - hd], [x + hw, high, z + hd], one(Side::Front, color([70, 128, 210]), color(POD)), false));
    // The roof: a slab and a low cap.
    m.extend(cube([x - hw - 0.04, high, z - hd - 0.04], [x + hw + 0.04, high + 0.06, z + hd + 0.04], all(color(POD_ROOF)), false));
    m.extend(cube([x - hw * 0.7, high + 0.06, z - hd * 0.7], [x + hw * 0.7, high + 0.16, z + hd * 0.7], all(color(POD_ROOF)), false));
    // The door, inset a little, its frame darker, a moon (two discs, the second cutting the first), the handle.
    let door = Wall { at: [x, 0.0, z - hd], across: [1.0, 0.0, 0.0], up: [0.0, 1.0, 0.0], n: [0.0, 0.0, -1.0] };
    door.fill(&rounded(-0.44, 0.06, 0.44, 2.02, 0.05), 0.01, color([44, 92, 170]), m);
    door.fill(&rounded(-0.4, 0.1, 0.4, 1.98, 0.05), 0.015, color([66, 124, 206]), m);
    door.fill(&disc([0.0, 1.66], 0.13), 0.02, color([226, 230, 236]), m);
    door.fill(&disc([0.06, 1.69], 0.11), 0.025, color([66, 124, 206]), m);
    door.fill(&rounded(0.28, 0.98, 0.34, 1.18, 0.02), 0.03, color(STEEL), m);
    // OCCUPIED, lit, in a slot over the door.
    door.fill(&rounded(-0.36, 2.06, 0.36, 2.2, 0.02), 0.012, color([20, 20, 24]), m);
    Set { cap: 0.07, weight: 0.17, gap: 0.12, lean: 0.0 }.words(&door, "OCCUPIED", [0.0, 2.095], 0.02, color(RED).unlit(), m);
    // The lamp over the door, and a vent pipe up the back.
    m.extend(cube([x - 0.1, high - 0.02, z - hd - 0.16], [x + 0.1, high + 0.04, z - hd], all(color([60, 62, 70])), false));
    m.extend(cube([x - 0.08, high - 0.05, z - hd - 0.14], [x + 0.08, high - 0.02, z - hd - 0.02], all(color(WARM).unlit()), false));
    beam([x + 0.3, high, z + hd - 0.12], [x + 0.3, high + 0.55, z + hd - 0.12], 0.04, [40, 40, 46], m);
    // A step at its door, and a WORM sticker on its side, toward the camera's right.
    m.extend(cube([x - 0.5, 0.0, z - hd - 0.25], [x + 0.5, 0.08, z - hd], all(color([90, 90, 98])), false));
    let side = Wall { at: [x + hw, 0.0, z], across: [0.0, 0.0, -1.0], up: [0.0, 1.0, 0.0], n: [1.0, 0.0, 0.0] };
    side.fill(&rounded(-0.28, 1.3, 0.28, 1.52, 0.04), 0.01, color([248, 248, 250]), m);
    Set { cap: 0.1, weight: 0.2, gap: 0.12, lean: 0.0 }.words(&side, "WORM", [0.0, 1.36], 0.02, color([226, 40, 46]), m);
}

/// The hot dog cart: a box on two wheels and a leg, its handle out the back, a steel top with a lid and the bun warmer, a striped
/// umbrella on a pole, SPACE DOGS along its front and the dog, a warm lamp under the umbrella.
fn cart(m: &mut Mesh) {
    let mut c: Mesh = Vec::new();
    c.extend(cube([-0.9, 0.35, -0.4], [0.9, 1.0, 0.4], one(Side::Top, color(STEEL), color(CART)), false));
    c.extend(cube([-0.9, 1.0, -0.42], [0.9, 1.04, 0.42], all(color(STEEL)), false));
    c.extend(cube([-0.7, 1.04, -0.3], [-0.1, 1.16, 0.3], all(color([180, 182, 194])), false));
    c.extend(cube([0.1, 1.04, -0.3], [0.7, 1.12, 0.3], all(color([150, 152, 166])), false));
    for zz in [-0.44f32, 0.44] {
        let wheel: Vec<V3> = (0..12).map(|i| { let a = -(i as f32) / 12.0 * TAU * zz.signum(); [-0.5 + 0.3 * a.cos(), 0.3 + 0.3 * a.sin(), zz] }).collect();
        polygon(&wheel, [0.0, 0.0, zz.signum()], TYRE, false, &mut c);
    }
    c.extend(cube([0.75, 0.0, -0.05], [0.85, 0.35, 0.05], all(color(STEEL)), false));
    beam([0.9, 0.95, -0.3], [1.35, 1.0, -0.3], 0.02, STEEL, &mut c);
    beam([0.9, 0.95, 0.3], [1.35, 1.0, 0.3], 0.02, STEEL, &mut c);
    beam([1.35, 1.0, -0.3], [1.35, 1.0, 0.3], 0.02, STEEL, &mut c);
    // The umbrella: a pole and eight panels, red and white by turns, and the lamp under it.
    beam([0.0, 1.04, 0.0], [0.0, 2.35, 0.0], 0.025, STEEL, &mut c);
    for k in 0..8 {
        let (a0, a1) = (k as f32 / 8.0 * TAU, (k + 1) as f32 / 8.0 * TAU);
        let rim = |a: f32| [1.15 * a.cos(), 2.05, 1.15 * a.sin()];
        let top = [0.0, 2.42, 0.0];
        let (p0, p1) = (rim(a0), rim(a1));
        let mid = (a0 + a1) / 2.0;
        let n = [mid.cos() * 0.37, 1.0, mid.sin() * 0.37];
        let col = if k % 2 == 0 { [236, 236, 240] } else { [214, 50, 46] };
        c.push(quad([p1, p0, top, top], n, col));
        c.push(quad([p0, p1, top, top], [-n[0], -n[1], -n[2]], col));
    }
    c.extend(cube([-0.12, 1.9, -0.12], [0.12, 1.96, 0.12], all(color(WARM).unlit()), false));
    // SPACE DOGS on its front, and the dog: a bun and a sausage, mustard on it.
    let front = Wall { at: [0.0, 0.0, -0.4], across: [1.0, 0.0, 0.0], up: [0.0, 1.0, 0.0], n: [0.0, 0.0, -1.0] };
    front.fill(&rounded(-0.85, 0.7, 0.85, 0.96, 0.04), 0.01, color(MUSTARD), &mut c);
    Set { cap: 0.13, weight: 0.2, gap: 0.12, lean: 0.08 }.words(&front, "SPACE DOGS", [0.0, 0.765], 0.02, color(CART), &mut c);
    front.fill(&rounded(-0.32, 0.42, 0.32, 0.6, 0.09), 0.01, color([222, 160, 84]), &mut c);
    front.fill(&rounded(-0.38, 0.47, 0.38, 0.55, 0.04), 0.015, color([170, 70, 50]), &mut c);
    front.fill(&rounded(-0.26, 0.5, 0.26, 0.52, 0.01), 0.02, color(MUSTARD), &mut c);
    put(&c, &Xf::at([CART_AT[0], 0.0, CART_AT[1]]).then(Xf::ry(0.15)), m);
}

/// A rack of boards: a low steel frame, three boards leant on it, nose up, each its own paint.
fn boards(m: &mut Mesh) {
    let mut r: Mesh = Vec::new();
    r.extend(cube([-0.8, 0.5, -0.03], [0.8, 0.56, 0.03], all(color(STEEL)), false));
    for xx in [-0.75f32, 0.75] {
        r.extend(cube([xx - 0.03, 0.0, -0.03], [xx + 0.03, 0.56, 0.03], all(color(STEEL)), false));
    }
    for (k, paint) in BOARD_PAINT.iter().enumerate() {
        let xx = -0.5 + k as f32 * 0.5;
        // Leant back against the bar: from the ground in front of it up past it.
        let (foot, head) = ([xx, 0.02, -0.28], [xx + 0.04, 0.82, 0.04]);
        let up = [head[0] - foot[0], head[1] - foot[1], head[2] - foot[2]];
        let l = (up[0] * up[0] + up[1] * up[1] + up[2] * up[2]).sqrt();
        let n = [0.0, -up[2] / l, up[1] / l];
        let side = [0.1, 0.0, 0.0];
        let p = |q: V3, s: f32, lift: f32| [q[0] + side[0] * s - n[0] * lift, q[1] + side[1] * s - n[1] * lift, q[2] + side[2] * s - n[2] * lift];
        r.push(quad([p(foot, 1.0, 0.0), p(foot, -1.0, 0.0), p(head, -1.0, 0.0), p(head, 1.0, 0.0)], [-n[0], -n[1], -n[2]], *paint));
        r.push(quad([p(foot, -1.0, 0.0), p(foot, 1.0, 0.0), p(head, 1.0, 0.0), p(head, -1.0, 0.0)], n, [36, 36, 40]));
        for w in [0.15f32, 0.85] {
            let at = [foot[0] + up[0] * w, foot[1] + up[1] * w, foot[2] + up[2] * w];
            r.extend(cube([at[0] - 0.09, at[1] - 0.03, at[2] - 0.06], [at[0] + 0.09, at[1] + 0.03, at[2] - 0.01], all(color([236, 232, 220])), false));
        }
    }
    put(&r, &Xf::at([BOARDS_AT[0], 0.0, BOARDS_AT[1]]).then(Xf::ry(-0.2)), m);
}

/// The bike rack: a steel hoop or three, two fat-tyred bikes in it side on to the park.
fn bikes(m: &mut Mesh) {
    let mut b: Mesh = Vec::new();
    for xx in [-0.6f32, 0.0, 0.6] {
        beam([xx, 0.0, -0.3], [xx, 0.75, -0.3], 0.025, STEEL, &mut b);
        beam([xx, 0.75, -0.3], [xx, 0.75, 0.3], 0.025, STEEL, &mut b);
        beam([xx, 0.75, 0.3], [xx, 0.0, 0.3], 0.025, STEEL, &mut b);
    }
    for (k, paint) in BIKE.iter().enumerate() {
        let xx = -0.3 + k as f32 * 0.6;
        // Its wheels fore and aft along z, the frame between, a seat and bars.
        for zz in [-0.55f32, 0.55] {
            let wheel: Vec<V3> = (0..12).map(|i| { let a = i as f32 / 12.0 * TAU; [xx, 0.36 + 0.34 * a.sin(), zz + 0.34 * a.cos()] }).collect();
            polygon(&wheel, [1.0, 0.0, 0.0], TYRE, false, &mut b);
            let back: Vec<V3> = wheel.iter().rev().copied().collect();
            polygon(&back, [-1.0, 0.0, 0.0], TYRE, false, &mut b);
        }
        beam([xx, 0.36, -0.55], [xx, 0.78, -0.1], 0.03, *paint, &mut b);
        beam([xx, 0.78, -0.1], [xx, 0.78, 0.4], 0.03, *paint, &mut b);
        beam([xx, 0.36, -0.55], [xx, 0.4, 0.15], 0.03, *paint, &mut b);
        beam([xx, 0.4, 0.15], [xx, 0.78, -0.1], 0.03, *paint, &mut b);
        beam([xx, 0.36, 0.55], [xx, 0.92, 0.42], 0.03, *paint, &mut b);
        b.extend(cube([xx - 0.07, 0.86, -0.18], [xx + 0.07, 0.9, -0.02], all(color([30, 30, 34])), false));
        beam([xx - 0.25, 0.95, 0.42], [xx + 0.25, 0.95, 0.42], 0.02, [30, 30, 34], &mut b);
    }
    put(&b, &Xf::at([BIKES_AT[0], 0.0, BIKES_AT[1]]).then(Xf::ry(FRAC_PI_2)), m);
}

/// The park's rules: a green council board on two posts, facing the park, in white.
fn rules(m: &mut Mesh) {
    let [x, z] = RULES_AT;
    for dx in [-0.75f32, 0.75] {
        m.extend(cube([x + dx - 0.04, 0.0, z - 0.04], [x + dx + 0.04, 1.6, z + 0.04], all(color([90, 92, 100])), false));
    }
    let wall = Wall { at: [x, 0.0, z - 0.05], across: [1.0, 0.0, 0.0], up: [0.0, 1.0, 0.0], n: [0.0, 0.0, -1.0] };
    m.extend(cube([x - 0.9, 0.9, z - 0.05], [x + 0.9, 2.05, z + 0.05], all(color([24, 70, 44])), false));
    wall.fill(&rounded(-0.85, 0.95, 0.85, 2.0, 0.03), 0.005, color(SIGN), m);
    let head = Set { cap: 0.11, weight: 0.2, gap: 0.12, lean: 0.0 };
    head.words(&wall, "SKATE PARK RULES", [0.0, 1.8], 0.01, color([250, 250, 250]), m);
    let small = Set { cap: 0.06, weight: 0.18, gap: 0.12, lean: 0.0 };
    for (k, line) in ["1. HELMETS ON AT ALL TIMES", "2. NO SKATING ON THE LANDER", "3. DROP IN ONE AT A TIME", "4. MIND THE LOW G", "5. CLEAN UP AFTER YOURSELF"].iter().enumerate() {
        small.words(&wall, line, [0.0, 1.62 - k as f32 * 0.13], 0.01, color([226, 236, 228]), m);
    }
}

/// What's left about: cans and cups round the bins and the picnic tables, a pizza box on one, a helmet on the bench, a ball by the
/// kiosk.
fn left_about(m: &mut Mesh) {
    let can = |at: V3, c: Rgb, lying: bool, m: &mut Mesh| {
        if lying {
            m.extend(cube([at[0] - 0.06, 0.0, at[2] - 0.035], [at[0] + 0.06, 0.07, at[2] + 0.035], all(color(c)), false));
        } else {
            m.extend(cube([at[0] - 0.035, at[1], at[2] - 0.035], [at[0] + 0.035, at[1] + 0.12, at[2] + 0.035], all(color(c)), false));
        }
    };
    can([-6.6, 0.0, 5.0], [220, 40, 40], true, m);
    can([-7.5, 0.0, 5.9], [40, 120, 220], true, m);
    can([10.1, 0.0, 14.2], [250, 250, 250], true, m);
    can([-11.3, 0.78, 23.1], [110, 246, 56], false, m);
    can([-8.0, 0.78, 24.6], [236, 76, 166], false, m);
    can([-8.9, 0.78, 24.3], [250, 250, 250], false, m);
    // A pizza box, open, on the second table: its lid up at the back.
    let mut box_: Mesh = cube([-0.22, 0.78, -0.22], [0.22, 0.83, 0.22], one(Side::Top, color([226, 190, 120]), color([200, 170, 120])), false);
    box_.push(quad([[-0.22, 0.83, 0.22], [0.22, 0.83, 0.22], [0.22, 1.25, 0.3], [-0.22, 1.25, 0.3]], [0.0, 0.2, -1.0], [200, 170, 120]));
    box_.push(quad([[0.22, 0.83, 0.22], [-0.22, 0.83, 0.22], [-0.22, 1.25, 0.3], [0.22, 1.25, 0.3]], [0.0, -0.2, 1.0], [200, 170, 120]));
    box_.extend(cube([-0.18, 0.83, -0.18], [0.18, 0.84, 0.18], all(color([230, 170, 60])), false));
    put(&box_, &Xf::at([-8.6, 0.0, 24.5]).then(Xf::ry(-0.1 + PI)), m);
    // A helmet left on the bench, its visor gold.
    let [bx, _, bz] = super::dress::BENCH;
    m.extend(cube([bx - 0.75, 0.47, bz - 0.12], [bx - 0.5, 0.67, bz + 0.12], one(Side::Front, color([210, 170, 60]), color([236, 236, 240])), false));
    // A ball by the kiosk, against its wall.
    let ball: Vec<V3> = (0..10).map(|i| { let a = i as f32 / 10.0 * TAU; [-2.95, 0.15 + 0.15 * a.sin(), 26.2 + 0.15 * a.cos()] }).collect();
    polygon(&ball, [1.0, 0.0, 0.0], [240, 120, 40], false, m);
}
