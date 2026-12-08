//! The outskirts: the Moon between the back lane and the city, which would be bare ground out to the rim. What a town on the Moon has round its edge, toward its city, all of it our own, in flat colours:
//!
//! - **The fence** along behind the back lane, a gate in it, and **the service road** out through it toward the city's elevated
//!   line (city.rs), lit, with power pylons along it.
//! - **A solar farm** on the left, row on row of panels tilted to the sky; **an outpost** of habs on the right, their windows to
//!   the park; **a container yard** by the gate with its gantry crane; **a dish** listening to Earth.
//! - **Further out:** a regolith mine (its heap, a digger, a conveyor up to a hopper), a cargo pad with a squat hopper standing on
//!   it, and **the mass driver**, a launch track rising off toward the horizon on its pylons, coils round it.
//! - **Moving, drawn each picture** (`moving`): a rover along the road and back, pods shot up the mass driver, the pad's lights
//!   and the dish's and the pylons' red ones blinking. Only what a camera can see (`seen`).
//!
//! All of it past where his ways go (park.rs's `BOUNDS`), so none of it is ever in his way or the cameras'.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use super::super::bumps::{NAVY, PEE, WHITE};
use super::super::solid::{Mesh, Rgb, Side, V3, all, color, cube, one};
use super::dress::{block, dome, ring, rover, tube};
use super::park::{ASPHALT, CONCRETE, CONCRETE_DARK, STEEL, beam, lamp, polygon, quad};
use super::rig::{Xf, put};

const PANEL: Rgb = [34, 52, 112];
const PANEL_BACK: Rgb = [120, 122, 134];
const FENCE: Rgb = [150, 152, 164];
const HEAP: Rgb = [118, 116, 124];
const RUST: Rgb = [200, 110, 50];
const BLINK: Rgb = [255, 60, 50];
const POD: Rgb = [140, 230, 255];
const CONTAINERS: [Rgb; 5] = [[196, 70, 52], [52, 120, 180], [220, 170, 50], [70, 150, 96], [210, 210, 214]];

/// The fence: along x at this z, from here to there, with the gate's gap (its middle, half its width).
const FENCE_Z: f32 = -26.0;
const FENCE_X: (f32, f32) = (-66.0, 64.0);
const GATE: (f32, f32) = (20.0, 5.0);
/// The service road: from the gate toward the city's elevated line, how far, how wide.
const ROAD_FROM: [f32; 2] = [20.0, FENCE_Z + 1.0];
const ROAD_TO: [f32; 2] = [-160.0, -820.0];
const ROAD_LONG: f32 = 400.0;
const ROAD_HALF: f32 = 3.6;
/// The mass driver: where its track begins, which way it goes, how long it is, how high it ends.
const DRIVER_FROM: V3 = [90.0, 2.0, -140.0];
const DRIVER_TO: V3 = [330.0, 46.0, -410.0];
/// The cargo pad, its radius; the dish; the mine's heap.
const PAD: V3 = [-150.0, 0.0, -320.0];
const PAD_R: f32 = 16.0;
const DISH: V3 = [-64.0, 0.0, -196.0];
const MINE: V3 = [176.0, 0.0, -250.0];

/// The way along the road, and across it.
fn road_dir() -> [f32; 2] {
    let (dx, dz) = (ROAD_TO[0] - ROAD_FROM[0], ROAD_TO[1] - ROAD_FROM[1]);
    let l = dx.hypot(dz);
    [dx / l, dz / l]
}

/// A point `along` the road's middle, `across` it (to its right, going out).
fn on_road(along: f32, across: f32) -> V3 {
    let [dx, dz] = road_dir();
    [ROAD_FROM[0] + dx * along - dz * across, 0.0, ROAD_FROM[1] + dz * along + dx * across]
}

/// The road's heading, as `Xf::ry` takes it, for something whose +x goes along it.
fn road_turn() -> f32 {
    let [dx, dz] = road_dir();
    (-dz).atan2(dx)
}

/// The pylons along the road, every so far on its right: where each stands, and how high.
fn pylons() -> Vec<(V3, f32)> {
    (0..8).map(|i| (on_road(30.0 + i as f32 * 48.0, ROAD_HALF + 5.0), 14.0)).collect()
}

/// The outskirts, into what's fixed of the park (park.rs's `FIXED`, by way of dress.rs).
pub(super) fn outskirts(m: &mut Mesh) {
    fence(m);
    service_road(m);
    solar(m);
    outpost(m);
    yard(m);
    dish(m);
    mine(m);
    cargo_pad(m);
    driver(m);
    greenhouse(m);
    far_habs(m);
    boulders(m);
}

/// The greenhouse: three long vaults side by side, their glass lit green from the grow lights inside, an end wall on each.
fn greenhouse(m: &mut Mesh) {
    let (x0, z0, long, r) = (34.0f32, -206.0f32, 40.0f32, 4.0f32);
    for k in 0..3 {
        let z = z0 - k as f32 * (2.0 * r + 0.6);
        // The vault in six panels round, every other one glass.
        let n = 6;
        for i in 0..n {
            let (a0, a1) = (i as f32 / n as f32 * PI, (i + 1) as f32 / n as f32 * PI);
            let p = |a: f32, x: f32| [x, a.sin() * r, z + a.cos() * r];
            let mid = (a0 + a1) / 2.0;
            let c = if i % 2 == 1 { color([120, 230, 120]).unlit() } else { color([200, 210, 214]) };
            m.push(super::park::face([p(a0, x0), p(a0, x0 + long), p(a1, x0 + long), p(a1, x0)], [0.0, mid.sin(), mid.cos()], c));
        }
        let end: Vec<V3> = (0..=n).map(|i| { let a = i as f32 / n as f32 * PI; [x0 + long, a.sin() * r, z + a.cos() * r] }).collect();
        polygon(&end, [1.0, 0.0, 0.0], CONCRETE, false, m);
    }
}

/// Another little cluster of habs out by the cargo pad, and one past the mine, their windows to the park.
fn far_habs(m: &mut Mesh) {
    for (at, r) in [([-96.0f32, 0.0f32, -300.0f32], 7.0f32), ([-110.0, 0.0, -286.0], 5.0), ([236.0, 0.0, -300.0], 8.0)] {
        let mut one = Vec::new();
        dome([0.0; 3], r, &mut one);
        put(&one, &Xf::at(at).then(Xf::ry(PI)), m);
    }
    let mut one = Vec::new();
    block([0.0; 3], 12.0, 10.0, 11.0, &mut one);
    put(&one, &Xf::at([-84.0, 0.0, -318.0]).then(Xf::ry(PI)), m);
    tube([-96.0, 1.6, -300.0], [-110.0, 1.6, -286.0], 1.1, m);
    tube([-96.0, 1.6, -300.0], [-86.0, 1.6, -313.0], 1.1, m);
}

/// Boulders strewn over the ground out there, each a block tipped this way and that, dealt by where it is.
fn boulders(m: &mut Mesh) {
    let deal = |k: i64, i: i64| super::super::solid::noise(&[k, i, 313]).rem_euclid(1000) as f32 / 1000.0;
    for i in 0..60i64 {
        let (x, z) = (-260.0 + deal(1, i) * 520.0, -40.0 - deal(2, i) * 360.0);
        // Not on the road, nor in what's built.
        let [dx, dz] = road_dir();
        let across = (x - ROAD_FROM[0]) * -dz + (z - ROAD_FROM[1]) * dx;
        if across.abs() < 12.0 || (-140.0..-36.0).contains(&x) && (-130.0..-40.0).contains(&z) || (40.0..130.0).contains(&x) && (-135.0..-60.0).contains(&z) {
            continue;
        }
        let s = 0.6 + deal(3, i) * deal(4, i) * 4.0;
        let b = cube([-s, -s * 0.3, -s * 0.8], [s, s * 0.9, s * 0.8], all(color([150, 150, 160])), false);
        put(&b, &Xf::at([x, 0.0, z]).then(Xf::ry(deal(5, i) * TAU)).then(Xf::rz(deal(6, i) * 0.5 - 0.25)), m);
    }
}

fn fence(m: &mut Mesh) {
    let (gx, gw) = GATE;
    for (x0, x1) in [(FENCE_X.0, gx - gw), (gx + gw, FENCE_X.1)] {
        // Posts every four metres, a rail top and bottom, and the mesh between, seen through: two thin bars.
        let mut x = x0;
        while x <= x1 + 0.01 {
            m.extend(cube([x - 0.06, 0.0, FENCE_Z - 0.06], [x + 0.06, 2.2, FENCE_Z + 0.06], all(color(FENCE)), false));
            x += 4.0;
        }
        for y in [0.3f32, 1.2, 2.1] {
            m.extend(cube([x0, y, FENCE_Z - 0.025], [x1, y + 0.05, FENCE_Z + 0.025], all(color(FENCE)), false));
        }
    }
    // The gate's posts, taller, striped, and its arm up.
    for x in [gx - gw, gx + gw] {
        m.extend(cube([x - 0.2, 0.0, FENCE_Z - 0.2], [x + 0.2, 2.8, FENCE_Z + 0.2], one(Side::Top, color(PEE), color(CONCRETE_DARK)), false));
    }
    beam([gx - gw, 2.4, FENCE_Z], [gx - gw + 0.8, 6.2, FENCE_Z], 0.08, PEE, m);
}

fn service_road(m: &mut Mesh) {
    let turn = road_turn();
    let strip = |m: &mut Mesh, a: f32, b: f32, half: f32, y: f32, c: Rgb| {
        let pts = [on_road(a, -half), on_road(b, -half), on_road(b, half), on_road(a, half)].map(|p| [p[0], y, p[2]]);
        m.push(quad(pts, [0.0, 1.0, 0.0], c));
    };
    strip(m, 0.0, ROAD_LONG, ROAD_HALF, 0.012, ASPHALT);
    // Its middle line, dashed.
    let mut a = 2.0;
    while a < ROAD_LONG {
        strip(m, a, a + 3.0, 0.08, 0.02, PEE);
        a += 9.0;
    }
    // The lamps along its left, every so far, their arms over it.
    let short = lamp(6.0);
    for i in 0..10 {
        let at = on_road(14.0 + i as f32 * 40.0, -ROAD_HALF - 0.8);
        put(&short, &Xf::at(at).then(Xf::ry(turn - FRAC_PI_2)), m);
    }
    // The pylons, a lattice of two legs, a crossarm, and the lines from each to the next.
    let pl = pylons();
    for (at, high) in &pl {
        let [x, _, z] = *at;
        for side in [-1.0f32, 1.0] {
            let [dx, dz] = road_dir();
            let off = [dx * side * 1.2, dz * side * 1.2];
            beam([x + off[0], 0.0, z + off[1]], [x + off[0] * 0.3, *high, z + off[1] * 0.3], 0.12, STEEL, m);
        }
        let [dx, dz] = road_dir();
        beam([x - dz * 2.4, high - 1.0, z + dx * 2.4], [x + dz * 2.4, high - 1.0, z - dx * 2.4], 0.1, STEEL, m);
    }
    for w in pl.windows(2) {
        let ((a, ha), (b, hb)) = (w[0], w[1]);
        let [dx, dz] = road_dir();
        for k in [-2.0f32, 2.0] {
            beam([a[0] - dz * k, ha - 1.1, a[2] + dx * k], [b[0] - dz * k, hb - 1.1, b[2] + dx * k], 0.03, [70, 70, 80], m);
        }
    }
}

/// Rows of panels on the left of the road, each a run of tables tilted to the sky, toward the park.
fn solar(m: &mut Mesh) {
    let tilt = 0.5f32;
    let (deep, high) = (3.0f32, 1.0f32);
    for row in 0..8 {
        let z = -46.0 - row as f32 * 10.0;
        let mut x = -132.0;
        while x < -42.0 {
            let (x0, x1) = (x, x + 7.0);
            // Its face, high at the back and low at the front; its back; a post under it.
            let (zf, zb, yf, yb) = (z + deep * tilt.cos() / 2.0, z - deep * tilt.cos() / 2.0, high, high + deep * tilt.sin());
            let n = [0.0, tilt.cos(), tilt.sin()];
            m.push(quad([[x0, yf, zf], [x1, yf, zf], [x1, yb, zb], [x0, yb, zb]], n, PANEL));
            m.push(quad([[x0, yb, zb], [x1, yb, zb], [x1, yf, zf], [x0, yf, zf]], [0.0, -n[1], -n[2]], PANEL_BACK));
            // A bright edge along its top, as the light catches the frame.
            m.extend(cube([x0, yb, zb - 0.03], [x1, yb + 0.05, zb + 0.03], all(color(STEEL)), false));
            m.extend(cube([(x0 + x1) / 2.0 - 0.1, 0.0, z - 0.1], [(x0 + x1) / 2.0 + 0.1, high + 0.6, z + 0.1], all(color(CONCRETE_DARK)), false));
            x += 7.8;
        }
    }
    // The inverter shed at the farm's corner.
    m.extend(cube([-40.0, 0.0, -50.0], [-34.0, 3.0, -44.0], one(Side::Top, color(CONCRETE), color(CONCRETE_DARK)), false));
}

/// Habs on the right of the road: domes and blocks, their windows toward the park, and the tubes between.
fn outpost(m: &mut Mesh) {
    // Each made facing -z (as dress.rs's town faces the park from the other side), then turned round to face us.
    let turned = |m: &mut Mesh, draw: &dyn Fn(&mut Mesh), at: V3| {
        let mut one = Vec::new();
        draw(&mut one);
        put(&one, &Xf::at(at).then(Xf::ry(PI)), m);
    };
    for (at, r) in [([62.0f32, 0.0f32, -84.0f32], 8.0f32), ([84.0, 0.0, -100.0], 6.0), ([104.0, 0.0, -82.0], 7.0)] {
        turned(m, &|m| dome([0.0; 3], r, m), at);
    }
    turned(m, &|m| block([0.0; 3], 14.0, 9.0, 9.0, m), [76.0, 0.0, -124.0]);
    turned(m, &|m| block([0.0; 3], 10.0, 8.0, 13.0, m), [118.0, 0.0, -108.0]);
    tube([70.0, 1.6, -84.0], [84.0, 1.6, -100.0], 1.1, m);
    tube([84.0, 1.6, -100.0], [104.0, 1.6, -82.0], 1.1, m);
    tube([84.0, 1.6, -100.0], [78.0, 1.6, -119.0], 1.1, m);
    tube([104.0, 1.6, -82.0], [116.0, 1.6, -103.0], 1.1, m);
    rover([54.0, 0.0, -70.0], 0.7, [244, 226, 186], m);
    rover([96.0, 0.0, -66.0], -0.4, [214, 46, 58], m);
}

/// Containers stacked by the gate, inside the fence's far side, and the gantry crane over them.
fn yard(m: &mut Mesh) {
    let (x0, z0) = (32.0f32, -38.0f32);
    for i in 0..4 {
        for j in 0..3 {
            let stack = 1 + super::super::solid::noise(&[i, j, 77]).rem_euclid(3);
            for k in 0..stack {
                let c = CONTAINERS[super::super::solid::noise(&[i, j, k, 78]).rem_euclid(5) as usize];
                let (x, z, y) = (x0 + i as f32 * 6.6, z0 - j as f32 * 2.9, k as f32 * 2.6);
                m.extend(cube([x, y, z - 2.4], [x + 6.1, y + 2.55, z], one(Side::Top, color([c[0] / 2 + 60, c[1] / 2 + 60, c[2] / 2 + 60]), color(c)), false));
            }
        }
    }
    // The crane: four legs, two girders along, one across, its trolley and hook.
    let (xa, xb, za, zb, high) = (x0 - 2.0, x0 + 28.0, z0 + 1.6, z0 - 10.4, 11.0);
    for (x, z) in [(xa, za), (xb, za), (xa, zb), (xb, zb)] {
        m.extend(cube([x - 0.35, 0.0, z - 0.35], [x + 0.35, high, z + 0.35], all(color(PEE)), false));
    }
    for z in [za, zb] {
        m.extend(cube([xa - 0.4, high, z - 0.4], [xb + 0.4, high + 0.9, z + 0.4], all(color(PEE)), false));
    }
    let tx = x0 + 15.0;
    m.extend(cube([tx - 0.6, high - 0.2, zb - 0.4], [tx + 0.6, high + 1.1, za + 0.4], all(color(RUST)), false));
    beam([tx, high - 0.2, (za + zb) / 2.0], [tx, 6.0, (za + zb) / 2.0], 0.04, [60, 60, 70], m);
    m.extend(cube([tx - 0.4, 5.6, (za + zb) / 2.0 - 0.4], [tx + 0.4, 6.0, (za + zb) / 2.0 + 0.4], all(color(RUST)), false));
}

/// The dish: a dish twelve metres across on its pedestal, tipped up toward Earth over the park, its feed on a tripod.
fn dish(m: &mut Mesh) {
    let mut d = Vec::new();
    ring([0.0; 3], 1.2, 0.0, 4.0, 1.2, 12, WHITE, &mut d);
    ring([0.0; 3], 4.0, 1.2, 6.0, 2.6, 12, WHITE, &mut d);
    // Its back, so it's never seen through.
    ring([0.0; 3], 6.0, 2.6, 1.2, 0.0, 12, [196, 198, 210], &mut d);
    for k in 0..3 {
        let a = k as f32 / 3.0 * TAU;
        beam([a.cos() * 5.6, 2.4, a.sin() * 5.6], [0.0, 6.0, 0.0], 0.06, STEEL, &mut d);
    }
    d.extend(cube([-0.35, 5.8, -0.35], [0.35, 6.6, 0.35], all(color(NAVY)), false));
    let (x, _, z) = (DISH[0], DISH[1], DISH[2]);
    m.extend(cube([x - 2.0, 0.0, z - 2.0], [x + 2.0, 1.0, z + 2.0], all(color(CONCRETE_DARK)), false));
    m.extend(cube([x - 0.8, 1.0, z - 0.8], [x + 0.8, 7.0, z + 0.8], one(Side::Top, color(CONCRETE), color(CONCRETE_DARK)), false));
    put(&d, &Xf::at([x, 7.4, z]).then(Xf::rx(0.75)), m);
}

/// The mine: a heap of regolith, a digger at its foot, a conveyor from it up to a hopper on legs.
fn mine(m: &mut Mesh) {
    let [x, _, z] = MINE;
    let (w, d, h) = (34.0f32, 22.0f32, 11.0f32);
    let top = [x, h, z];
    let corners = [[x - w / 2.0, 0.0, z + d / 2.0], [x + w / 2.0, 0.0, z + d / 2.0], [x + w / 2.0, 0.0, z - d / 2.0], [x - w / 2.0, 0.0, z - d / 2.0]];
    for i in 0..4 {
        let (a, b) = (corners[i], corners[(i + 1) % 4]);
        let n = super::super::solid::norm(super::super::solid::cross(super::super::solid::sub(b, a), super::super::solid::sub(top, a)));
        polygon(&[a, b, top], n, HEAP, false, m);
    }
    // The digger: its body on tracks, its boom and bucket into the heap.
    let (dx, dz) = (x - 6.0, z + d / 2.0 + 5.0);
    m.extend(cube([dx - 2.4, 0.0, dz - 1.6], [dx + 2.4, 1.0, dz + 1.6], all(color([50, 50, 58])), false));
    m.extend(cube([dx - 1.8, 1.0, dz - 1.3], [dx + 1.6, 3.0, dz + 1.3], one(Side::Top, color(PEE), color(RUST)), false));
    beam([dx, 2.6, dz - 1.0], [dx + 1.0, 6.0, dz - 4.5], 0.25, RUST, m);
    beam([dx + 1.0, 6.0, dz - 4.5], [dx + 1.4, 2.0, dz - 7.0], 0.2, RUST, m);
    m.extend(cube([dx + 0.6, 1.0, dz - 7.8], [dx + 2.2, 2.2, dz - 6.6], all(color([60, 60, 66])), false));
    // The conveyor up off the heap's far side to the hopper, and the hopper.
    let hop = [x + w / 2.0 + 16.0, 0.0, z - 6.0];
    beam([x + w / 4.0, h * 0.5, z - 2.0], [hop[0] - 2.0, 13.0, hop[2]], 0.5, [90, 92, 104], m);
    for (ox, oz) in [(-2.0f32, -2.0f32), (2.0, -2.0), (2.0, 2.0), (-2.0, 2.0)] {
        m.extend(cube([hop[0] + ox - 0.25, 0.0, hop[2] + oz - 0.25], [hop[0] + ox + 0.25, 9.0, hop[2] + oz + 0.25], all(color(STEEL)), false));
    }
    ring([hop[0], 9.0, hop[2]], 1.0, 0.0, 3.4, 5.0, 8, CONCRETE, m);
}

/// The cargo pad: a ring of concrete with a painted cross, and a squat hopper standing on it, its legs out.
fn cargo_pad(m: &mut Mesh) {
    let n = 20;
    let disc: Vec<V3> = (0..n).map(|i| { let a = -(i as f32) / n as f32 * TAU; [PAD[0] + a.cos() * PAD_R, 0.03, PAD[2] + a.sin() * PAD_R] }).collect();
    polygon(&disc, [0.0, 1.0, 0.0], CONCRETE, false, m);
    for (lo, hi) in [([-9.0f32, -0.6f32], [9.0f32, 0.6f32]), ([-0.6, -9.0], [0.6, 9.0])] {
        m.push(quad([[PAD[0] + lo[0], 0.05, PAD[2] + hi[1]], [PAD[0] + hi[0], 0.05, PAD[2] + hi[1]], [PAD[0] + hi[0], 0.05, PAD[2] + lo[1]], [PAD[0] + lo[0], 0.05, PAD[2] + lo[1]]], [0.0, 1.0, 0.0], PEE));
    }
    let c = [PAD[0] + 3.0, 0.0, PAD[2] - 2.0];
    ring(c, 4.2, 2.0, 4.6, 4.4, 10, [214, 216, 226], m);
    ring(c, 4.6, 4.4, 2.0, 7.2, 10, [214, 216, 226], m);
    ring(c, 2.0, 7.2, 0.6, 8.0, 10, WHITE, m);
    ring(c, 2.6, 0.6, 4.2, 2.0, 10, [70, 70, 80], m);
    for k in 0..4 {
        let a = k as f32 / 4.0 * TAU + 0.4;
        beam([c[0] + a.cos() * 4.0, 3.0, c[2] + a.sin() * 4.0], [c[0] + a.cos() * 6.4, 0.2, c[2] + a.sin() * 6.4], 0.16, STEEL, m);
        m.extend(cube([c[0] + a.cos() * 6.4 - 0.5, 0.0, c[2] + a.sin() * 6.4 - 0.5], [c[0] + a.cos() * 6.4 + 0.5, 0.2, c[2] + a.sin() * 6.4 + 0.5], all(color(STEEL)), false));
    }
}

/// The mass driver: its track (two rails on a spine) rising off toward the horizon on pylons, and coils round it every so far.
fn driver(m: &mut Mesh) {
    let along = |u: f32| -> V3 { std::array::from_fn(|k| DRIVER_FROM[k] + (DRIVER_TO[k] - DRIVER_FROM[k]) * u) };
    let (dx, dz) = { let (x, z) = (DRIVER_TO[0] - DRIVER_FROM[0], DRIVER_TO[2] - DRIVER_FROM[2]); let l = x.hypot(z); (x / l, z / l) };
    let (sx, sz) = (-dz, dx);
    beam(along(0.0), along(1.0), 0.6, CONCRETE_DARK, m);
    for k in [-1.0f32, 1.0] {
        let off = |p: V3| [p[0] + sx * k * 0.9, p[1] + 0.7, p[2] + sz * k * 0.9];
        beam(off(along(0.0)), off(along(1.0)), 0.12, STEEL, m);
    }
    let n = 12;
    for i in 0..=n {
        let p = along(i as f32 / n as f32);
        if p[1] > 1.5 {
            m.extend(cube([p[0] - 0.7, 0.0, p[2] - 0.7], [p[0] + 0.7, p[1] - 0.4, p[2] + 0.7], all(color(CONCRETE)), false));
        }
        if i % 2 == 0 {
            // A coil: a square hoop round the track.
            let r = 2.2;
            let c = [p[0], p[1] + 0.8, p[2]];
            for (a, b) in [((-1.0f32, -1.0f32), (1.0f32, -1.0f32)), ((1.0, -1.0), (1.0, 1.0)), ((1.0, 1.0), (-1.0, 1.0)), ((-1.0, 1.0), (-1.0, -1.0))] {
                let at = |(s, y): (f32, f32)| [c[0] + sx * s * r, c[1] + y * r, c[2] + sz * s * r];
                beam(at(a), at(b), 0.22, RUST, m);
            }
        }
    }
    // Its loading end: a shed on the ground with the track coming out of it.
    let p = along(0.0);
    m.extend(cube([p[0] - 6.0, 0.0, p[2] - 5.0], [p[0] + 4.0, 5.0, p[2] + 5.0], one(Side::Top, color(CONCRETE), color(CONCRETE_DARK)), false));
    m.extend(cube([p[0] - 6.05, 3.6, p[2] - 5.05], [p[0] + 4.05, 4.2, p[2] + 5.05], all(color(NAVY)), false));
}

/// What moves out there, at `t` seconds: a rover along the road and back, a pod shot up the mass driver every half minute, the
/// cargo pad's lights going round, the pylons' and the dish's red lights blinking. Only what `seen` says a camera can see.
pub(super) fn moving(t: f32, seen: &dyn Fn(V3, f32) -> bool, out: &mut Mesh) {
    // The rover: out along the road and back in two minutes, slowing at each end, on its right side going out and its left back.
    let u = (t / 120.0).fract();
    let (gone, back) = if u < 0.5 { (u * 2.0, false) } else { (2.0 - u * 2.0, true) };
    let eased = gone * gone * (3.0 - 2.0 * gone);
    let at = on_road(8.0 + eased * (ROAD_LONG - 30.0), if back { -1.8 } else { 1.8 });
    if seen(at, 3.0) {
        let h = road_turn() + if back { PI } else { 0.0 };
        rover(at, h, [70, 160, 230], out);
    }
    // A pod up the mass driver: four seconds from the shed to the end, faster and faster, its glow behind it.
    let p = (t / 30.0).fract() * 30.0;
    if p < 4.0 {
        let k = (p / 4.0) * (p / 4.0);
        for (i, back) in [0.0f32, 0.015, 0.03, 0.05].into_iter().enumerate() {
            let u = (k - back).max(0.0);
            let c: V3 = std::array::from_fn(|j| DRIVER_FROM[j] + (DRIVER_TO[j] - DRIVER_FROM[j]) * u);
            let c = [c[0], c[1] + 1.0, c[2]];
            if !seen(c, 2.0) {
                continue;
            }
            let s = if i == 0 { 0.9 } else { 0.6 - i as f32 * 0.12 };
            out.extend(cube([c[0] - s, c[1] - s * 0.6, c[2] - s], [c[0] + s, c[1] + s * 0.6, c[2] + s], all(color(if i == 0 { WHITE } else { POD }).unlit()), false));
        }
    }
    // The pad's lights, chasing round it.
    if seen(PAD, PAD_R + 2.0) {
        let lit = (t * 3.0).floor() as i64;
        for k in 0..12i64 {
            if (k - lit).rem_euclid(3) != 0 {
                continue;
            }
            let a = k as f32 / 12.0 * TAU;
            let c = [PAD[0] + a.cos() * (PAD_R - 0.5), 0.0, PAD[2] + a.sin() * (PAD_R - 0.5)];
            out.extend(cube([c[0] - 0.3, 0.05, c[2] - 0.3], [c[0] + 0.3, 0.35, c[2] + 0.3], all(color(PEE).unlit()), false));
        }
    }
    // The red lights: on each pylon's top and the dish's feed, each in its own time.
    let mut tops: Vec<V3> = pylons().iter().map(|(at, high)| [at[0], high + 0.4, at[2]]).collect();
    tops.push([DISH[0], 16.0, DISH[2]]);
    for (i, top) in tops.iter().enumerate() {
        if (t * 0.45 + i as f32 * 0.37).fract() < 0.25 && seen(*top, 1.0) {
            out.extend(cube([top[0] - 0.4, top[1], top[2] - 0.4], [top[0] + 0.4, top[1] + 0.5, top[2] + 0.4], all(color(BLINK).unlit()), false));
        }
    }
}
