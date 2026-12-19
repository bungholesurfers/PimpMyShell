//! What's either side of the park, between its fences and the flats out by the horizon: where people leave their cars, and what
//! they eat once they have. All of it our own, in flat colours, and past the park's walls, so never in his way or the cameras'.
//!
//! - **To the left, WcDong's**: a burger bar of the sort every town has, its golden arches the other way up. Brick and glass under a
//!   red roof with lit ribs; inside, the counter, the menu over it, the queue, people at the tables; its clown on the bench out
//!   front; a play place of tubes at its side; its name up a tall pole by the road. Round it runs the fly-thru (the traffic's
//!   outside lane turns in for it, traffic.rs's `flythru`): the menu board behind, the window at the side; and its car park.
//! - **Behind that, the garden**: a dome of struts with a lawn and trees in it, the only green there is.
//! - **To the right, PARKING SPACE**: a car park of four decks, open sided, lit under each, cars nose out along them, a ramp
//!   winding up its end, its stairs lit in a glass tower under a big blue P; its way in, a barrier and whoever's in the booth.
//!   **The car wash** by the road, its brushes out.
//! - **Out by the horizon**, flats each side (dress.rs's `block`).
//!
//! Signs are art, not text: never translated.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use pms_draw::solid::{Mesh, Rgb, Side, V3, add, all, color, cube, one};
use super::brands::{Set, Wall, rounded};
use super::dress::block;
use super::park::{ASPHALT, CONCRETE, CONCRETE_DARK, ROAD_NEAR, STEEL, WALK, beam, face, lamp, polygon, prism, quad};
use super::rig::{Xf, put};
use super::shops::{BLUE, COOL, GOLD, GREEN, RED, SIGN_RED, TUBE, WARM, boxed, glow, person};
use super::traffic::{lump, parked};

/// How high the ground of the car parks is over the Moon's; their lines; what's painted yellow.
const UP: f32 = 0.03;
const LINE: Rgb = [226, 228, 232];
const WARN: Rgb = [244, 196, 40];
const BRICK: Rgb = [134, 82, 60];
const BRICK_DARK: Rgb = [98, 60, 46];
const TILE: Rgb = [186, 150, 118];
const CREAM: Rgb = [238, 228, 206];
const LEAF: [Rgb; 3] = [[64, 138, 62], [86, 160, 70], [48, 116, 66]];
const LAWN: Rgb = [84, 146, 66];
const BARK: Rgb = [104, 76, 54];
/// What people leave in a car park.
const CARS: [Rgb; 9] = [[196, 32, 38], [232, 232, 236], [40, 42, 48], [150, 156, 166], [38, 84, 160], [224, 178, 48], [62, 120, 84], [120, 70, 140], [214, 116, 46]];

/// Where WcDong's is: its front's middle, its front to the park (+x); half as wide as it is along the road's side, and how deep.
const BAR: V3 = [-84.0, 0.0, 22.0];
const BAR_HALF: f32 = 11.0;
const BAR_DEEP: f32 = 15.0;
/// Its fly-thru, as its cars go (traffic.rs): in off the road down behind it, past the menu, round and along its side past the
/// window, and out by its car park: the x of the lane behind, the z of the one by the window, the x of the one out; the two
/// places they stop.
pub(super) const THRU_BACK: f32 = -102.5;
pub(super) const THRU_SIDE: f32 = 9.1;
pub(super) const THRU_OUT: f32 = -72.0;
pub(super) const THRU_MENU: [f32; 2] = [THRU_BACK, 31.0];
pub(super) const THRU_WINDOW: [f32; 2] = [-89.5, THRU_SIDE];

/// Where the decks are: their front's middle, their front to the park (-x); half as long, how deep, how far apart, how many over
/// the ground's.
const DECKS: V3 = [84.0, 0.0, -8.0];
const DECKS_HALF: f32 = 24.0;
const DECKS_DEEP: f32 = 32.0;
const DECK_UP: f32 = 3.1;
const DECKS_OVER: usize = 3;

/// All of it, onto the park's faces (dress.rs's `dress`).
pub(super) fn lots(out: &mut Mesh) {
    let mut all = Vec::new();
    let m = &mut all;
    // Built facing -z, as the strip is, then turned to the park: its left end then is the far one, its right end by the road.
    let mut bar = Vec::new();
    wcdongs(&mut bar);
    put(&bar, &Xf::at(BAR).then(Xf::ry(-FRAC_PI_2)), m);
    bar_lot(m);
    pole_sign([-65.8, 0.0, 48.6], m);
    menu([THRU_BACK - 3.0, 0.0, THRU_MENU[1] - 2.0], m);
    garden([-97.0, 0.0, -39.0], 14.0, m);
    let mut decks_ = Vec::new();
    decks(&mut decks_);
    put(&decks_, &Xf::at(DECKS).then(Xf::ry(FRAC_PI_2)), m);
    car_wash([112.0, 0.0, 38.0], m);
    flats(m);
    billboard(m);
    // But the undersides of what stands on the ground, which nobody ever sees.
    out.extend(all.into_iter().filter(|f| f.n[1] > -0.9 || f.pts.iter().any(|p| p[1] > 0.5)));
}

/// Anything from 0 to 99, the same every time for the same `k`.
fn deal(k: &[i64]) -> i64 {
    i64::from(super::super::hash(&[&[612], k].concat()) % 100)
}

/// A flat bit of ground at `y`, from (x0, z0) to (x1, z1).
fn flat(x0: f32, z0: f32, x1: f32, z1: f32, y: f32, c: Rgb, m: &mut Mesh) {
    m.push(quad([[x0, y, z0], [x1, y, z0], [x1, y, z1], [x0, y, z1]], [0.0, 1.0, 0.0], c));
}

/// Bays painted side by side: `n` of them from `at`, each `wide` along `along` (x, or z), their lines `deep` the other way; a car
/// in so many of a hundred of them, nose in or tail in, the first `whole` of them drawn whole, the rest as `lump` has them.
struct Bays {
    at: V3,
    along_x: bool,
    n: usize,
    wide: f32,
    deep: f32,
    full: i64,
    whole: bool,
    seed: i64,
}

impl Bays {
    fn draw(&self, skip: &[usize], m: &mut Mesh) {
        let [x, y, z] = self.at;
        let place = |a: f32, b: f32| if self.along_x { (x + a, z + b) } else { (x + b, z + a) };
        for k in 0..=self.n {
            let (x0, z0) = place(k as f32 * self.wide - 0.05, 0.0);
            let (x1, z1) = place(k as f32 * self.wide + 0.05, self.deep);
            flat(x0.min(x1), z0.min(z1), x0.max(x1), z0.max(z1), y + 0.008, LINE, m);
        }
        for k in (0..self.n).filter(|k| !skip.contains(k)) {
            let d = |j: i64| deal(&[self.seed, k as i64, j]);
            if d(1) >= self.full {
                continue;
            }
            let (cx, cz) = place((k as f32 + 0.5) * self.wide + (d(2) as f32 - 50.0) * 0.004, self.deep * 0.5 + (d(3) as f32 - 50.0) * 0.006);
            let yaw = if self.along_x { FRAC_PI_2 } else { 0.0 } + if d(4) < 50 { PI } else { 0.0 } + (d(5) as f32 - 50.0) * 0.0012;
            if self.whole && d(6) < 60 {
                parked(d(7) as usize, d(8) as u32, [cx, y, cz], yaw, m);
            } else {
                lump([cx, y, cz], yaw, CARS[d(9) as usize % CARS.len()], d(10) < 30, m);
            }
        }
    }
}

/// Somebody outside, so in a suit: standing at `at`, facing `yaw` from facing -z; a bag in their hand, if they've one, in its color.
fn suited(at: V3, yaw: f32, suit: Rgb, bag: Option<Rgb>, out: &mut Mesh) {
    let mut m = Vec::new();
    for x in [-0.11f32, 0.11] {
        boxed([x - 0.09, 0.0, -0.1], [x + 0.09, 0.82, 0.1], suit, &mut m);
    }
    boxed([-0.24, 0.8, -0.15], [0.24, 1.42, 0.15], suit, &mut m);
    boxed([-0.2, 0.9, 0.15], [0.2, 1.46, 0.36], [214, 216, 224], &mut m);
    for x in [-0.31f32, 0.31] {
        boxed([x - 0.07, 0.78, -0.1], [x + 0.07, 1.38, 0.09], suit, &mut m);
    }
    m.extend(cube([-0.19, 1.44, -0.19], [0.19, 1.84, 0.19], one(Side::Front, color([210, 170, 60]), color([236, 236, 240])), false));
    if let Some(c) = bag {
        boxed([0.22, 0.46, -0.14], [0.44, 0.8, 0.14], c, &mut m);
    }
    put(&m, &Xf::at(at).then(Xf::ry(yaw)), out);
}

// --- WcDong's ----------------------------------------------------------------------------------------------------------------

/// The arches, the other way up: a W of two deep curves side by side, its foot's middle at `mid` on `wall`, `tall`, standing out
/// `thick` either side of `lift` off it; gold, and lit. Its back's drawn too (`both`), for a sign seen from both sides.
fn arches(wall: &Wall, mid: [f32; 2], tall: f32, thick: f32, lift: f32, both: bool, out: &mut Mesh) {
    let (half, stroke) = (tall * 0.3, tall * 0.085);
    const N: usize = 14;
    // Each curve from its left end down and up again: steep at its sides, round at its foot; the strokes thinner at the foot.
    let line: Vec<[f32; 2]> = (0..=N).map(|i| {
        let u = i as f32 / N as f32 * 2.0 - 1.0;
        let u = u.signum() * u.abs().powf(0.72);
        [u * half, stroke + (tall - stroke) * u.abs().powf(2.6)]
    }).collect();
    let rim: Vec<([f32; 2], [f32; 2])> = (0..=N).map(|i| {
        let (a, b) = (line[i.saturating_sub(1)], line[(i + 1).min(N)]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let l = dx.hypot(dy).max(1e-6);
        let h = stroke * (0.72 + 0.28 * (line[i][1] / tall));
        let n = [-dy / l * h, dx / l * h];
        ([line[i][0] + n[0], (line[i][1] + n[1]).min(tall)], [line[i][0] - n[0], (line[i][1] - n[1]).min(tall)])
    }).collect();
    let gold = glow(GOLD);
    let back = Wall { n: wall.n.map(|c| -c), ..*wall };
    for (side, ahead) in [(-1.0f32, 0.0f32), (1.0, 0.004)] {
        let at = |p: [f32; 2]| [mid[0] + side * (half - stroke * 0.45) + p[0], mid[1] + p[1]];
        for w in rim.windows(2) {
            let (a, b) = (w[0], w[1]);
            let q = [at(a.0), at(a.1), at(b.1), at(b.0)];
            wall.fill(&q, lift + thick + ahead, gold, out);
            if both {
                back.fill(&q, -lift + thick + ahead, gold, out);
            }
            for (p, r, way) in [(a.0, b.0, 1.0f32), (a.1, b.1, -1.0)] {
                let (p, r) = (at(p), at(r));
                let n = [(-(r[1] - p[1])) * way, (r[0] - p[0]) * way];
                let n = add(wall.across.map(|c| c * n[0]), wall.up.map(|c| c * n[1]));
                out.push(face([wall.point(p, lift - thick), wall.point(r, lift - thick), wall.point(r, lift + thick), wall.point(p, lift + thick)], n, color(GOLD)));
            }
        }
    }
}

/// Its name on `wall`, its baseline's middle at `mid`, `cap` tall: the c a small one.
fn name(wall: &Wall, mid: [f32; 2], cap: f32, lift: f32, m: pms_draw::solid::Mat, out: &mut Mesh) {
    let big = Set { cap, weight: 0.17, gap: 0.12, lean: 0.0 };
    let small = Set { cap: cap * 0.68, weight: 0.23, gap: 0.12, lean: 0.0 };
    let gap = cap * 0.13;
    let parts = [("W", big), ("C", small), ("DONG'S", big)];
    let wide: f32 = parts.iter().map(|(t, s)| s.lines(t).1).sum::<f32>() + gap * 2.0;
    let mut pen = mid[0] - wide / 2.0;
    for (t, s) in parts {
        let w = s.lines(t).1;
        s.words(wall, t, [pen + w / 2.0, mid[1]], lift, m, out);
        pen += w + gap;
    }
}

/// A burger on `wall`, its foot's middle at `mid`, `r` half as wide as it is: its buns, its lettuce, its cheese and its meat.
fn burger(wall: &Wall, mid: [f32; 2], r: f32, lift: f32, out: &mut Mesh) {
    let bun = color([226, 156, 70]).unlit();
    let layer = |y0: f32, y1: f32, w: f32| rounded(mid[0] - r * w, mid[1] + r * y0, mid[0] + r * w, mid[1] + r * y1, r * 0.1);
    wall.fill(&layer(0.0, 0.32, 0.94), lift, bun, out);
    wall.fill(&layer(0.32, 0.56, 1.0), lift, color([112, 62, 40]).unlit(), out);
    wall.fill(&layer(0.54, 0.64, 1.06), lift + 0.004, color([250, 196, 52]).unlit(), out);
    wall.fill(&layer(0.64, 0.76, 1.08), lift, color([116, 190, 70]).unlit(), out);
    let top: Vec<[f32; 2]> = (0..=8).map(|i| i as f32 / 8.0 * PI).map(|a| [mid[0] + r * a.cos(), mid[1] + r * (0.76 + 0.62 * a.sin())]).collect();
    wall.fill(&top, lift, bun, out);
}

/// The burger bar, facing -z, the middle of its front at the origin.
fn wcdongs(out: &mut Mesh) {
    let (w, d) = (BAR_HALF, BAR_DEEP);
    let (kerb, open, eave, top) = (0.14f32, 2.85f32, 3.15f32, 5.1f32);
    let room = 6.4f32;
    let wall = Wall::facing_park([0.0, 0.0, 0.0]);
    // What it stands on: a step all round, but for the fly-thru's side.
    out.extend(cube([-w - 0.5, 0.0, -2.4], [w + 1.2, kerb, d + 0.6], one(Side::Top, color(CONCRETE), color(CONCRETE_DARK)), false));
    // The kitchen behind the room, its front the room's back wall: lit, as the room is.
    out.extend(cube([-w, 0.0, room], [w, eave, d], one(Side::Front, glow(WARM), color(BRICK)), false));
    out.extend(cube([-w + 0.02, kerb, 0.1], [w - 0.02, kerb + 0.02, room], one(Side::Top, color(TILE), color(TILE)), false));
    // Its front and its sides: a low brick wall, piers, glass between.
    let sill = 0.85f32;
    for (a, b) in [(-w, -1.5), (1.5, w)] {
        boxed([a, kerb, 0.0], [b, sill, 0.25], BRICK, out);
    }
    let piers = [-w, -7.0, -3.2, 2.7, 6.5, w - 0.5];
    for x in piers {
        boxed([x, kerb, 0.0], [x + 0.5, eave, 0.3], BRICK, out);
    }
    for pair in [(-w + 0.5, -7.0), (-6.5, -3.2), (3.2, 6.5), (7.0, w - 0.5)] {
        let mid = (pair.0 + pair.1) / 2.0;
        boxed([mid - 0.04, sill, 0.02], [mid + 0.04, open, 0.1], STEEL, out);
        boxed([pair.0, open - 0.5, 0.02], [pair.1, open - 0.44, 0.1], STEEL, out);
    }
    boxed([-w, open, 0.0], [w, eave, 0.3], CREAM, out);
    for (x0, x1) in [(-w, -w + 0.25), (w - 0.25, w)] {
        boxed([x0, kerb, 0.3], [x1, sill, room], BRICK, out);
        for z in [2.2f32, 4.3] {
            boxed([x0, sill, z], [x1, eave, z + 0.4], BRICK, out);
        }
        boxed([x0, open, 0.3], [x1, eave, room], CREAM, out);
    }
    // The doors: two leaves in red frames, the arches on each.
    for x in [-1.3f32, 0.04] {
        for (a, b) in [(x, x + 0.1), (x + 1.16, x + 1.26)] {
            boxed([a, kerb, 0.04], [b, 2.4, 0.14], SIGN_RED, out);
        }
        boxed([x, 2.3, 0.04], [x + 1.26, 2.42, 0.14], SIGN_RED, out);
        boxed([x + 0.1, 1.0, 0.05], [x + 1.16, 1.08, 0.12], STEEL, out);
    }
    // The room: lights along its ceiling; the counter, its tills, the menu over it, who's serving; the queue; the tables.
    for z in [1.4f32, 3.6] {
        let y = eave - 0.06;
        for (a, b) in [(-w + 1.0, -1.0), (1.0, w - 1.0)] {
            out.push(face([[a, y, z], [a, y, z + 0.7], [b, y, z + 0.7], [b, y, z]], [0.0, -1.0, 0.0], glow(WARM)));
        }
    }
    let f = kerb + 0.02;
    boxed([-5.4, f, 4.5], [5.4, f + 1.08, 5.1], SIGN_RED, out);
    boxed([-5.5, f + 1.08, 4.42], [5.5, f + 1.14, 5.18], CREAM, out);
    boxed([-5.4, f + 0.55, 4.48], [5.4, f + 0.68, 4.5], GOLD, out);
    let menu = Wall::facing_park([0.0, 0.0, room - 0.04]);
    for k in 0..6 {
        let x = -5.0 + k as f32 * 2.0;
        menu.fill(&rounded(x - 0.92, 1.95, x + 0.92, 2.85, 0.06), 0.02, color([40, 28, 24]).unlit(), out);
        if k % 2 == 0 {
            burger(&menu, [x - 0.4, 2.12], 0.34, 0.04, out);
        } else {
            // Fries, in their box.
            for j in 0..5 {
                let a = x - 0.66 + j as f32 * 0.13;
                menu.fill(&[[a, 2.3], [a + 0.08, 2.3], [a + 0.08, 2.66 + (j % 3) as f32 * 0.05], [a, 2.66 + (j % 3) as f32 * 0.05]], 0.035, color([250, 206, 84]).unlit(), out);
            }
            menu.fill(&[[x - 0.66, 2.08], [x - 0.1, 2.08], [x - 0.02, 2.46], [x - 0.74, 2.46]], 0.04, color(SIGN_RED).unlit(), out);
        }
        for j in 0..3 {
            let y = 2.66 - j as f32 * 0.2;
            menu.fill(&[[x + 0.14, y], [x + 0.76, y], [x + 0.76, y + 0.07], [x + 0.14, y + 0.07]], 0.03, color(if j == 0 { GOLD } else { [236, 226, 206] }).unlit(), out);
        }
    }
    for (k, x) in [-3.6f32, 0.0, 3.6].into_iter().enumerate() {
        boxed([x - 0.22, f + 1.14, 4.6], [x + 0.22, f + 1.42, 4.8], [44, 46, 54], out);
        person([x + 0.1, f, 5.6], 0.0, 40 + k, false, out);
        // Their caps, WcDong's own.
        boxed([x - 0.04, f + 1.68, 5.42], [x + 0.24, f + 1.78, 5.74], SIGN_RED, out);
    }
    for (k, (x, z)) in [(-3.5f32, 3.8f32), (-3.6, 2.9), (0.1, 3.8), (0.0, 2.95), (0.2, 2.1), (3.7, 3.8)].into_iter().enumerate() {
        person([x, f, z], PI, 51 + k * 3, false, out);
    }
    for (k, x) in [-9.4f32, -6.6, 6.6, 9.4].into_iter().enumerate() {
        boxed([x - 0.55, f + 0.7, 1.0], [x + 0.55, f + 0.76, 1.8], CREAM, out);
        boxed([x - 0.06, f, 1.34], [x + 0.06, f + 0.7, 1.46], STEEL, out);
        for (z0, z1) in [(0.36f32, 0.8f32), (2.0, 2.44)] {
            boxed([x - 0.6, f, z0], [x + 0.6, f + 0.45, z1], if k % 2 == 0 { SIGN_RED } else { GOLD }, out);
        }
        boxed([x - 0.6, f + 0.45, 2.34], [x + 0.6, f + 1.1, 2.44], if k % 2 == 0 { SIGN_RED } else { GOLD }, out);
        boxed([x - 0.2, f + 0.76, 1.2], [x + 0.1, f + 0.88, 1.45], SIGN_RED, out);
        person([x - 0.25, f, 2.22], 0.0, 63 + k * 5, true, out);
        if k != 1 {
            person([x + 0.25, f, 0.58], PI, 66 + k * 7, true, out);
        }
    }
    roof(w, d, eave, top, out);
    // Over the door, the arches on a red front; its name on a board each side of them.
    out.extend(cube([-2.3, eave - 0.25, -1.3], [2.3, top + 1.9, -0.1], all(color(SIGN_RED)), false));
    let front = Wall::facing_park([0.0, 0.0, -1.3]);
    front.fill(&rounded(-2.1, eave - 0.05, 2.1, top + 1.7, 0.2), 0.01, color(SIGN_RED).unlit(), out);
    arches(&front, [0.0, eave + 0.25], 3.0, 0.07, 0.1, false, out);
    for side in [-1.0f32, 1.0] {
        let x = side * 6.6;
        out.extend(cube([x - 3.9, eave + 0.3, -1.15], [x + 3.9, eave + 1.75, -0.85], one(Side::Front, color(SIGN_RED).unlit(), color(SIGN_RED)), false));
        name(&Wall::facing_park([0.0, 0.0, -1.15]), [x, eave + 0.55], 0.92, 0.03, color([250, 250, 250]).unlit(), out);
    }
    window(out);
    clown([-5.4, kerb, -1.35], out);
    play_place([w + 5.6, 0.0, 3.4], out);
    // Its back door, its bins, and somebody out there for some air.
    out.extend(cube([3.0, kerb, d], [4.0, 2.2, d + 0.04], all(color([90, 94, 104])), false));
    for k in 0..3 {
        let x = 5.4 + k as f32 * 1.3;
        boxed([x - 0.5, kerb, d + 0.1], [x + 0.5, 1.3, d + 0.9], [[60, 96, 76], [60, 96, 76], [70, 74, 84]][k], out);
    }
    // Over a dozen served: on the kerb by the door, the board that says so.
    boxed([4.1, kerb, -1.9], [5.5, 1.3, -1.8], SIGN_RED, out);
    let board = Wall::facing_park([0.0, 0.0, -1.9]);
    let set = Set { cap: 0.2, weight: 0.18, gap: 0.12, lean: 0.0 };
    for (k, line) in ["OVER", "12", "SERVED"].iter().enumerate() {
        set.words(&board, line, [4.8, 1.0 - k as f32 * 0.32], 0.01, color([250, 250, 250]), out);
    }
    wall.fill(&[[-1.2, 2.46], [1.2, 2.46], [1.2, 2.8], [-1.2, 2.8]], 0.02, color([30, 26, 26]).unlit(), out);
    Set { cap: 0.2, weight: 0.17, gap: 0.12, lean: 0.0 }.words(&wall, "OPEN 24/655", [0.0, 2.53], 0.03, glow(GREEN), out);
}

/// Its roof: red, sloping up and in from its eaves all round, lit gold along them and up its ribs; flat on top, with its plant.
fn roof(w: f32, d: f32, eave: f32, top: f32, out: &mut Mesh) {
    let (o, i) = (0.9f32, 0.75f32);
    let lo = [[-w - o, -o], [w + o, -o], [w + o, d + o], [-w - o, d + o]];
    let hi = [[-w + i, i], [w - i, i], [w - i, d - i], [-w + i, d - i]];
    for k in 0..4 {
        let j = (k + 1) % 4;
        let (a, b, c, e) = (lo[k], lo[j], hi[j], hi[k]);
        let out_way = [[0.0f32, -1.0f32], [1.0, 0.0], [0.0, 1.0], [-1.0, 0.0]][k];
        let n = [out_way[0] * (top - eave), o + i, out_way[1] * (top - eave)];
        out.push(quad([[a[0], eave, a[1]], [b[0], eave, b[1]], [c[0], top, c[1]], [e[0], top, e[1]]], n, SIGN_RED));
        // Its ribs, lit, and the line along its eaves.
        let long = (b[0] - a[0]).hypot(b[1] - a[1]);
        let ribs = (long / 2.6).round() as usize;
        for r in 1..ribs {
            let u = r as f32 / ribs as f32;
            let at = |p: [f32; 2], q: [f32; 2], y: f32| [p[0] + (q[0] - p[0]) * u + out_way[0] * 0.04, y + 0.06, p[1] + (q[1] - p[1]) * u + out_way[1] * 0.04];
            let (p, q) = (at(a, b, eave), at(e, c, top));
            let side = [out_way[1].abs() * 0.07, 0.0, out_way[0].abs() * 0.07];
            out.push(face([add(p, side.map(|v| -v)), add(p, side), add(q, side), add(q, side.map(|v| -v))], n, glow(GOLD)));
        }
    }
    // The line along the eaves: its top's under the roof, on its walls'.
    out.extend(cube([-w - o, eave - 0.16, -o], [w + o, eave, d + o], |s| (s != Side::Top).then(|| glow(GOLD)), false));
    out.push(quad([[-w - o, eave - 0.17, -o], [w + o, eave - 0.17, -o], [w + o, eave - 0.17, d + o], [-w - o, eave - 0.17, d + o]], [0.0, -1.0, 0.0], CREAM));
    out.push(quad([[-w + i, top - 0.3, i], [w - i, top - 0.3, i], [w - i, top - 0.3, d - i], [-w + i, top - 0.3, d - i]], [0.0, 1.0, 0.0], [96, 98, 108]));
    for (x, z, s, h) in [(-5.0f32, 8.0f32, 1.3f32, 1.2f32), (1.0, 10.5, 1.0, 1.6), (6.0, 7.0, 1.5, 1.0)] {
        boxed([x - s, top - 0.3, z - s * 0.7], [x + s, top - 0.3 + h, z + s * 0.7], [150, 154, 164], out);
    }
}

/// The fly-thru's window, at the side: lit, open, who's at it handing out a bag; its hood, its name over it.
fn window(out: &mut Mesh) {
    let x = -BAR_HALF;
    // Where the cars stop for it, across the front as it's built: how far back that is.
    let z = BAR[0] - THRU_WINDOW[0] + 2.6;
    let side = Wall { at: [x, 0.0, 0.0], across: [0.0, 0.0, -1.0], up: [0.0, 1.0, 0.0], n: [-1.0, 0.0, 0.0] };
    side.fill(&[[-z - 1.1, 0.95], [-z + 1.1, 0.95], [-z + 1.1, 2.35], [-z - 1.1, 2.35]], 0.02, glow(WARM), out);
    for (a, b, c, e) in [(-1.2f32, -1.08f32, 0.85f32, 2.45f32), (1.08, 1.2, 0.85, 2.45), (-1.2, 1.2, 0.83, 0.95), (-1.2, 1.2, 2.35, 2.47)] {
        out.extend(cube([x - 0.12, c, z + a], [x, e, z + b], all(color(SIGN_RED)), false));
    }
    let mut who = Vec::new();
    person([0.0; 3], 0.0, 77, false, &mut who);
    boxed([-0.14, 1.52, -0.16], [0.14, 1.62, 0.16], SIGN_RED, &mut who);
    boxed([0.12, 0.98, -0.62], [0.36, 1.3, -0.4], [236, 226, 200], &mut who);
    put(&who, &Xf::at([x - 0.02, 0.1, z]).then(Xf::ry(FRAC_PI_2)), out);
    // The hood, and what it's called.
    out.extend(cube([x - 0.85, 2.62, z - 1.7], [x, 2.74, z + 1.7], all(color(GOLD)), false));
    out.push(face([[x - 0.75, 2.61, z - 1.4], [x - 0.75, 2.61, z + 1.4], [x - 0.15, 2.61, z + 1.4], [x - 0.15, 2.61, z - 1.4]], [0.0, -1.0, 0.0], glow(WARM)));
    let over = Wall { at: [x - 0.92, 0.0, 0.0], ..side };
    over.fill(&rounded(-z - 2.2, 3.35, -z + 2.2, 4.25, 0.12), 0.02, color(SIGN_RED).unlit(), out);
    Set { cap: 0.5, weight: 0.18, gap: 0.12, lean: 0.0 }.words(&over, "FLY-THRU", [-z, 3.56], 0.04, color([250, 250, 250]).unlit(), out);
}

/// The clown, on his bench out front, an arm along its back, waiting for somebody to sit by him and have their picture taken.
fn clown(at: V3, out: &mut Mesh) {
    let mut m = Vec::new();
    for y in [0.42f32, 0.72, 0.92] {
        let (z0, z1) = if y < 0.5 { (-0.25, 0.25) } else { (0.2, 0.27) };
        boxed([-1.0, y, z0], [1.0, y + if y < 0.5 { 0.07 } else { 0.12 }, z1], GOLD, &mut m);
    }
    for x in [-0.85f32, 0.8] {
        boxed([x, 0.0, -0.22], [x + 0.06, 1.0, 0.24], [60, 62, 70], &mut m);
    }
    let (yellow, white, hair) = ([250, 204, 40], [246, 246, 244], [206, 28, 30]);
    let x = -0.45f32;
    // His legs, striped, his shoes far too big for them; himself; his arms, striped too.
    for dx in [-0.14f32, 0.14] {
        boxed([x + dx - 0.09, 0.49, -0.42], [x + dx + 0.09, 0.66, 0.1], yellow, &mut m);
        for j in 0..3 {
            boxed([x + dx - 0.08, 0.1 + j as f32 * 0.14, -0.46], [x + dx + 0.08, 0.24 + j as f32 * 0.14, -0.32], if j % 2 == 0 { hair } else { white }, &mut m);
        }
        boxed([x + dx - 0.12, 0.0, -0.78], [x + dx + 0.12, 0.13, -0.3], hair, &mut m);
    }
    boxed([x - 0.23, 0.6, -0.14], [x + 0.23, 1.14, 0.16], yellow, &mut m);
    for j in 0..4 {
        let a = 0.23 + j as f32 * 0.14;
        boxed([x + a, 0.98, 0.02], [x + a + 0.14, 1.1, 0.16], if j % 2 == 0 { hair } else { white }, &mut m);
    }
    boxed([x - 0.34, 0.66, -0.2], [x - 0.22, 1.1, 0.06], white, &mut m);
    // His face: white, a red nose and a smile; and his hair, out at the sides.
    boxed([x - 0.13, 1.16, -0.14], [x + 0.13, 1.44, 0.12], white, &mut m);
    boxed([x - 0.035, 1.28, -0.19], [x + 0.035, 1.34, -0.14], hair, &mut m);
    boxed([x - 0.08, 1.2, -0.15], [x + 0.08, 1.235, -0.14], hair, &mut m);
    boxed([x - 0.16, 1.4, -0.12], [x + 0.16, 1.56, 0.16], hair, &mut m);
    for (a, b) in [(-0.25f32, -0.13f32), (0.13, 0.25)] {
        boxed([x + a, 1.26, -0.08], [x + b, 1.5, 0.14], hair, &mut m);
    }
    put(&m, &Xf::at(at), out);
}

/// The play place: towers on legs, tubes in four colours between them, a slide down to a pit of balls, a fence round it.
fn play_place(at: V3, out: &mut Mesh) {
    const PAINT: [Rgb; 4] = [SIGN_RED, GOLD, [44, 110, 200], [60, 160, 84]];
    let mut m = Vec::new();
    flat(-3.9, -3.6, 3.9, 8.6, 0.05, [70, 120, 150], &mut m);
    let towers = [[-2.2f32, -1.2f32], [2.2, 0.4], [-1.8, 4.4], [2.4, 5.8]];
    for (k, [x, z]) in towers.into_iter().enumerate() {
        for (dx, dz) in [(-0.6f32, -0.6f32), (0.6, -0.6), (0.6, 0.6), (-0.6, 0.6)] {
            boxed([x + dx - 0.06, 0.0, z + dz - 0.06], [x + dx + 0.06, 3.4, z + dz + 0.06], STEEL, &mut m);
        }
        out_box([x, 2.3, z], 0.75, 0.55, PAINT[k], &mut m);
        // Its roof, to a point.
        let t = [x, 4.6, z];
        for (a, b, n) in [([-0.9f32, -0.9f32], [0.9f32, -0.9f32], [0.0f32, -1.0f32]), ([0.9, -0.9], [0.9, 0.9], [1.0, 0.0]), ([0.9, 0.9], [-0.9, 0.9], [0.0, 1.0]), ([-0.9, 0.9], [-0.9, -0.9], [-1.0, 0.0])] {
            polygon(&[[x + a[0], 3.4, z + a[1]], [x + b[0], 3.4, z + b[1]], t], [n[0], 0.7, n[1]], PAINT[(k + 1) % 4], false, &mut m);
        }
    }
    for (k, (a, b)) in [(0usize, 1usize), (1, 3), (3, 2), (2, 0)].into_iter().enumerate() {
        let p = |i: usize| [towers[i][0], 2.35, towers[i][1]];
        beam(p(a), p(b), 0.46, PAINT[(k + 2) % 4], &mut m);
    }
    beam([2.2, 2.2, -0.2], [0.2, 0.5, -2.6], 0.4, GOLD, &mut m);
    boxed([-1.8, 0.05, -3.4], [1.4, 0.5, -1.9], [44, 110, 200], &mut m);
    for k in 0..14i64 {
        let (x, z) = (-1.6 + deal(&[k, 31]) as f32 * 0.028, -3.25 + deal(&[k, 32]) as f32 * 0.012);
        boxed([x - 0.1, 0.5, z - 0.1], [x + 0.1, 0.64, z + 0.1], PAINT[(k % 4) as usize], &mut m);
    }
    for (a, b) in [([-3.8f32, -3.5f32], [3.8f32, -3.5f32]), ([3.8, -3.5], [3.8, 8.5]), ([3.8, 8.5], [-3.8, 8.5])] {
        beam([a[0], 1.0, a[1]], [b[0], 1.0, b[1]], 0.04, GOLD, &mut m);
        beam([a[0], 0.5, a[1]], [b[0], 0.5, b[1]], 0.03, GOLD, &mut m);
    }
    suited([0.4, 0.05, 2.2], 0.4, [236, 96, 168], None, &mut m);
    put(&m, &Xf::at(at), out);
}

/// A box about `c`, `half` each way across and `up` each way up.
fn out_box(c: V3, half: f32, up: f32, col: Rgb, out: &mut Mesh) {
    out.extend(cube([c[0] - half, c[1] - up, c[2] - half], [c[0] + half, c[1] + up, c[2] + half], all(color(col)), false));
}

/// Its car park, and the way round it: the ground, the bays, the lane's arrows, its lamps, its ways in and out over the kerb.
fn bar_lot(m: &mut Mesh) {
    let (x0, x1, z0, z1) = (-131.0f32, -63.4f32, -20.0f32, ROAD_NEAR - WALK);
    // In pieces, so that the light's as fine near the park as it needs to be.
    for (a, b) in [(x0, -108.0f32), (-108.0, -86.0), (-86.0, x1)] {
        flat(a, z0, b, 14.0, UP, ASPHALT, m);
        flat(a, 14.0, b, z1, UP, ASPHALT, m);
    }
    // Its kerb, down its sides and along its far end.
    for (lo, hi) in [([x0 - 0.3, z0 - 0.3], [x1 + 0.3, z0]), ([x0 - 0.3, z0], [x0, z1]), ([x1, z0], [x1 + 0.3, z1])] {
        m.extend(cube([lo[0], 0.0, lo[1]], [hi[0], 0.16, hi[1]], one(Side::Top, color(CONCRETE), color(CONCRETE_DARK)), false));
    }
    // Over the sidewalk and its kerb to the road: where the fly-thru turns in, and where it comes out.
    for x in [THRU_BACK, THRU_OUT] {
        apron(x, m);
    }
    for (bays, skip) in [
        (Bays { at: [-69.6, UP, -18.0], along_x: false, n: 23, wide: 2.75, deep: 5.2, full: 52, whole: true, seed: 1 }, &[21usize, 22][..]),
        (Bays { at: [-81.6, UP, 10.9], along_x: false, n: 8, wide: 2.75, deep: 4.9, full: 70, whole: true, seed: 2 }, &[3, 4][..]),
        (Bays { at: [-126.0, UP, -2.6], along_x: true, n: 17, wide: 2.75, deep: 5.2, full: 46, whole: false, seed: 3 }, &[][..]),
        (Bays { at: [-126.0, UP, -19.0], along_x: true, n: 17, wide: 2.75, deep: 5.2, full: 40, whole: false, seed: 4 }, &[][..]),
        (Bays { at: [-130.0, UP, 8.0], along_x: false, n: 14, wide: 2.75, deep: 5.2, full: 34, whole: false, seed: 5 }, &[][..]),
    ] {
        bays.draw(skip, m);
    }
    // Arrows along the fly-thru's lane, and the way to its door painted across.
    for (x, z, h) in [(THRU_BACK, 42.0f32, FRAC_PI_2), (THRU_BACK, 20.0, FRAC_PI_2), (-95.0, THRU_SIDE, 0.0), (THRU_OUT, 20.0, -FRAC_PI_2), (THRU_OUT, 40.0, -FRAC_PI_2)] {
        let mut a = Vec::new();
        flat(-1.1, -0.09, 0.3, 0.09, 0.0, LINE, &mut a);
        a.push(quad([[0.3, 0.0, -0.36], [1.1, 0.0, 0.0], [1.1, 0.0, 0.0], [0.3, 0.0, 0.36]], [0.0, 1.0, 0.0], LINE));
        put(&a, &Xf::at([x, UP + 0.01, z]).then(Xf::ry(h)), m);
    }
    for k in 0..7 {
        let x = -81.2 + k as f32 * 1.6;
        flat(x, 20.2, x + 0.8, 23.8, UP + 0.009, LINE, m);
    }
    let post = lamp(9.4);
    for (x, z, h) in [(-64.2f32, -13.0f32, -FRAC_PI_2), (-64.2, 22.0, -FRAC_PI_2), (-76.2, -6.0, PI), (-100.0, -10.0, PI), (-122.0, -10.0, PI), (-106.4, 36.0, FRAC_PI_2)] {
        put(&post, &Xf::at([x, 0.0, z]).then(Xf::ry(h)), m);
    }
    // Who's about: on their way in, on their way back with what they've got.
    suited([-74.6, UP, 21.4], FRAC_PI_2, [70, 160, 230], None, m);
    suited([-76.0, UP, 22.6], -FRAC_PI_2, [246, 160, 60], Some([236, 226, 200]), m);
    suited([-70.6, UP, 3.4], 2.2, [92, 196, 96], Some([236, 226, 200]), m);
    suited([-92.0, UP, 38.6], 0.5, [244, 226, 186], None, m);
}

/// A way over the sidewalk and its kerb from the car park to the road, about `x`: up over the kerb and down.
fn apron(x: f32, m: &mut Mesh) {
    let (z0, z1) = (ROAD_NEAR - WALK, ROAD_NEAR);
    let (a, b) = (x - 3.6, x + 3.6);
    let rise = 0.165;
    flat(a, z0, b, z1 - 1.2, UP, ASPHALT, m);
    m.push(quad([[a, UP, z1 - 1.2], [b, UP, z1 - 1.2], [b, rise, z1 - 0.3], [a, rise, z1 - 0.3]], [0.0, 1.0, -0.15], ASPHALT));
    flat(a, z1 - 0.3, b, z1, rise, ASPHALT, m);
    m.push(quad([[a, rise, z1], [b, rise, z1], [b, 0.012, z1 + 0.6], [a, 0.012, z1 + 0.6]], [0.0, 1.0, 0.25], ASPHALT));
    for z in [a - 0.12, b] {
        flat(z, z0, z + 0.12, z1 - 1.2, UP + 0.01, WARN, m);
    }
}

/// Its sign up its pole by the road, seen from the park and from both ways along: the arches over its name.
fn pole_sign(at: V3, m: &mut Mesh) {
    let [x, _, z] = at;
    for dz in [-1.5f32, 1.5] {
        boxed([x - 0.22, 0.0, z + dz - 0.22], [x + 0.22, 12.6, z + dz + 0.22], [214, 216, 222], m);
    }
    m.extend(cube([x - 0.35, 8.6, z - 4.3], [x + 0.35, 11.6, z + 4.3], all(color(SIGN_RED)), false));
    // Toward the park (+x), and away from it.
    for side in [1.0f32, -1.0] {
        let wall = Wall { at: [x + 0.35 * side, 0.0, z], across: [0.0, 0.0, side], up: [0.0, 1.0, 0.0], n: [side, 0.0, 0.0] };
        wall.fill(&rounded(-4.2, 8.7, 4.2, 11.5, 0.25), 0.01, glow(SIGN_RED), m);
        name(&wall, [0.0, 9.5], 1.2, 0.04, color([250, 250, 250]).unlit(), m);
        let under = Wall { at: [x + 0.2 * side, 0.0, z], ..wall };
        under.fill(&rounded(-2.6, 7.3, 2.6, 8.4, 0.12), 0.01, color([248, 244, 232]).unlit(), m);
        Set { cap: 0.4, weight: 0.17, gap: 0.12, lean: 0.0 }.words(&under, if side > 0.0 { "$1 MOONBURGER" } else { "NOW HIRING" }, [0.0, 7.6], 0.03, color(SIGN_RED).unlit(), m);
    }
    m.extend(cube([x - 0.2, 7.25, z - 2.65], [x + 0.2, 8.45, z + 2.65], all(color([60, 62, 70])), false));
    arches(&Wall { at: [x, 0.0, z], across: [0.0, 0.0, -1.0], up: [0.0, 1.0, 0.0], n: [1.0, 0.0, 0.0] }, [0.0, 11.9], 6.4, 0.3, 0.0, true, m);
}

/// The fly-thru's menu, behind: three lit boards on a post, and the box you shout at.
fn menu(at: V3, m: &mut Mesh) {
    let mut b = Vec::new();
    boxed([-2.2, 0.0, 0.0], [2.2, 0.5, 0.3], BRICK_DARK, &mut b);
    let wall = Wall::facing_park([0.0; 3]);
    for k in 0..3 {
        let x = -1.5 + k as f32 * 1.5;
        boxed([x - 0.72, 0.5, 0.0], [x + 0.72, 2.5, 0.25], [50, 44, 44], &mut b);
        wall.fill(&rounded(x - 0.64, 0.6, x + 0.64, 2.4, 0.05), 0.01, if k == 1 { glow(GOLD) } else { glow(WARM) }, &mut b);
        burger(&wall, [x, 1.3], 0.38, 0.03, &mut b);
    }
    boxed([-2.9, 0.0, -0.1], [-2.6, 1.3, 0.2], SIGN_RED, &mut b);
    put(&b, &Xf::at(at).then(Xf::ry(-FRAC_PI_2)), m);
}

// --- The garden ---------------------------------------------------------------------------------------------------------------

/// The garden, under a dome `r` round at `c`: its struts (the glass is too clear to see), a lawn with a path across it, trees, a
/// pond, lights among them.
fn garden(c: V3, r: f32, m: &mut Mesh) {
    let [x, _, z] = c;
    let lawn: Vec<V3> = (0..16).map(|i| -(i as f32) / 16.0 * TAU).map(|a| [x + a.cos() * (r - 0.4), 0.06, z + a.sin() * (r - 0.4)]).collect();
    polygon(&lawn, [0.0, 1.0, 0.0], LAWN, false, m);
    flat(x - r + 0.5, z - 0.8, x + r - 0.5, z + 0.8, 0.075, [206, 190, 160], m);
    let pond: Vec<V3> = (0..10).map(|i| -(i as f32) / 10.0 * TAU).map(|a| [x - 5.0 + a.cos() * 3.0, 0.08, z + 5.6 + a.sin() * 2.2]).collect();
    polygon(&pond, [0.0, 1.0, 0.0], [60, 120, 168], false, m);
    // The frame: rings, and ribs from each to the next, every other ring's turned half a step, as a geodesic's are.
    const ROUND: usize = 12;
    let rings = [(0.0f32, 0.0f32), (0.36, 0.5), (0.68, 0.0), (0.9, 0.5)];
    let at = |k: usize, i: usize| {
        let (up, off) = rings[k];
        let (a, flat_) = ((i as f32 + off) / ROUND as f32 * TAU, (1.0 - up * up).sqrt());
        [x + a.cos() * flat_ * r, 0.1 + up * r, z + a.sin() * flat_ * r]
    };
    let mut strut = |a: V3, b: V3| beam(a, b, 0.07, [206, 210, 220], m);
    for k in 0..rings.len() {
        for i in 0..ROUND {
            strut(at(k, i), at(k, i + 1));
            if k + 1 < rings.len() {
                let turned = usize::from(rings[k].1 > 0.0);
                strut(at(k, i), at(k + 1, i + turned));
                strut(at(k, i), at(k + 1, (i + turned + ROUND - 1) % ROUND));
            } else if i % 2 == 0 {
                strut(at(k, i), [x, 0.1 + r, z]);
            }
        }
    }
    m.extend(cube([x - r - 0.3, 0.0, z - 0.2], [x - r, 0.4, z + 0.2], all(color(CONCRETE)), false));
    for k in 0..14i64 {
        let (a, far) = (deal(&[k, 71]) as f32 / 100.0 * TAU, 4.0 + deal(&[k, 72]) as f32 / 100.0 * (r - 7.0));
        let p = [x + a.cos() * far, 0.06, z + a.sin() * far];
        if (p[2] - z).abs() < 1.6 || (p[0] - x + 5.0).hypot(p[2] - z - 5.6) < 3.6 {
            continue;
        }
        tree(p, 3.4 + deal(&[k, 73]) as f32 * 0.03, k, m);
    }
    for dx in [-8.0f32, 0.0, 8.0] {
        boxed([x + dx - 0.05, 0.06, z + 1.15], [x + dx + 0.05, 3.0, z + 1.25], STEEL, m);
        m.extend(cube([x + dx - 0.2, 3.0, z + 1.0], [x + dx + 0.2, 3.35, z + 1.4], all(glow(WARM)), false));
    }
}

/// A tree at `p`, `high`: its trunk, and its leaves in three rounds of a ring each, the widest lowest.
fn tree(p: V3, high: f32, k: i64, m: &mut Mesh) {
    boxed([p[0] - 0.14, p[1], p[2] - 0.14], [p[0] + 0.14, p[1] + high * 0.4, p[2] + 0.14], BARK, m);
    let wide = high * 0.34;
    for (j, (y0, y1, r0, r1)) in [(0.3f32, 0.58f32, 1.0f32, 0.62f32), (0.52, 0.8, 0.82, 0.45), (0.74, 1.0, 0.58, 0.04)].into_iter().enumerate() {
        super::dress::ring(p, wide * r0, high * y0, wide * r1, high * y1, 7, LEAF[(k as usize + j) % 3], m);
    }
}

// --- PARKING SPACE ---------------------------------------------------------------------------------------------------------------

/// The decks, facing -z, the middle of their front at the origin.
fn decks(out: &mut Mesh) {
    let (w, d) = (DECKS_HALF, DECKS_DEEP);
    const STRIPE: [Rgb; 4] = [[230, 180, 40], [204, 60, 50], [50, 150, 150], [60, 110, 200]];
    let top = DECK_UP * DECKS_OVER as f32;
    for z in [0.0f32, 16.0] {
        for x in [-w, 0.0] {
            flat(x, z, x + w, z + 16.0, UP, ASPHALT, out);
        }
    }
    // Its columns, all the way up.
    for i in 0..7 {
        for z in [0.35f32, 10.6, 21.0, d - 0.35] {
            let x = -w + 0.4 + i as f32 * (2.0 * w - 0.8) / 6.0;
            boxed([x - 0.28, 0.0, z - 0.28], [x + 0.28, top - 0.4, z + 0.28], CONCRETE_DARK, out);
        }
    }
    for k in 0..=DECKS_OVER {
        let y = DECK_UP * k as f32;
        if k > 0 {
            for x in [-w, 0.0] {
                out.extend(cube([x, y - 0.4, 0.0], [x + w, y, d], one(Side::Top, color([92, 94, 104]), color(CONCRETE)), false));
            }
            // Round its edge, a wall to the waist, its deck's stripe along it; open where the ramp comes in.
            for (lo, hi) in [([-w, 0.0], [w, 0.22]), ([-w, d - 0.22], [w, d]), ([w - 0.22, 0.22], [w, d - 0.22]), ([-w, 0.22], [-w + 0.22, 6.6]), ([-w, 15.4], [-w + 0.22, d - 0.22])] {
                boxed([lo[0], y, lo[1]], [hi[0], y + 1.0, hi[1]], CONCRETE, out);
            }
            Wall::facing_park([0.0; 3]).fill(&[[-w, y + 0.4], [w, y + 0.4], [w, y + 0.62], [-w, y + 0.62]], 0.01, color(STRIPE[k]), out);
        }
        // Lights under the deck over it, in tubes.
        if k < DECKS_OVER {
            let yl = y + DECK_UP - 0.42;
            for z in [4.6f32, 15.8, 27.4] {
                for j in 0..6 {
                    let x = -w + 4.0 + j as f32 * 8.0;
                    out.push(face([[x - 1.6, yl, z - 0.14], [x - 1.6, yl, z + 0.14], [x + 1.6, yl, z + 0.14], [x + 1.6, yl, z - 0.14]], [0.0, -1.0, 0.0], glow(TUBE)));
                }
            }
        }
        // Its bays: nose out along the front, along the back, and the two rows back to back in the middle.
        let (seed, y) = (20 + k as i64 * 4, y + if k == 0 { UP } else { 0.0 });
        let full = [88, 74, 58, 36][k];
        let from = if k == 0 { 5 } else { 1 };
        for (row, z) in [(0i64, 0.5f32), (1, d - 5.5)] {
            Bays { at: [-w + 1.6 + from as f32 * 2.7, y, z], along_x: true, n: 16 - from, wide: 2.7, deep: 5.0, full: if row == 0 { full } else { full / 2 }, whole: row == 0 && k == DECKS_OVER, seed: seed + row }.draw(&[], out);
        }
        if k > 0 {
            Bays { at: [-w + 7.0, y, 11.0], along_x: true, n: 13, wide: 2.7, deep: 5.0, full: full / 2, whole: false, seed: seed + 2 }.draw(&[], out);
        }
    }
    // On the roof: two lamps, and somebody looking at the view.
    for x in [-12.0f32, 12.0] {
        let mut l = lamp(4.4);
        for f in &mut l {
            for p in &mut f.pts {
                p[1] += top;
            }
        }
        put(&l, &Xf::at([x, 0.0, 21.0]).then(Xf::ry(PI)), out);
    }
    suited([-21.0, top, 1.1], 0.2, [214, 46, 58], None, out);
    // Its name over its roof's edge, on a frame.
    let name = Wall::facing_park([0.0, 0.0, 0.6]);
    let set = Set { cap: 2.1, weight: 0.17, gap: 0.13, lean: 0.0 };
    let (_, wide) = set.lines("PARKING SPACE");
    for k in 0..7 {
        let x = -wide / 2.0 + k as f32 * wide / 6.0;
        boxed([x - 0.07, top + 1.0, 0.75], [x + 0.07, top + 3.7, 0.9], STEEL, out);
    }
    for y in [top + 1.2, top + 3.5] {
        boxed([-wide / 2.0 - 0.2, y, 0.75], [wide / 2.0 + 0.2, y + 0.1, 0.88], STEEL, out);
    }
    set.words(&name, "PARKING SPACE", [0.0, top + 1.4], 0.0, glow(COOL), out);
    spiral([-w - 8.2, 0.0, 11.0], out);
    stairs([w + 3.2, 0.0, 3.6], out);
    way_in(out);
}

/// The ramp, winding up round a drum at `c` from the ground to the roof, a turn a deck: its road, its underside, the wall up its
/// outside.
fn spiral(c: V3, out: &mut Mesh) {
    const A_TURN: usize = 12;
    let (r0, r1, high) = (3.6f32, 8.0f32, DECK_UP * DECKS_OVER as f32);
    let n = A_TURN * DECKS_OVER;
    let p = |r: f32, i: usize, y: f32| {
        // It comes off the decks' end, and goes round.
        let a = i as f32 / A_TURN as f32 * TAU;
        [c[0] + r * a.cos(), y + high * i as f32 / n as f32, c[2] + r * a.sin()]
    };
    for i in 0..n {
        let mid = (i as f32 + 0.5) / A_TURN as f32 * TAU;
        let way = [mid.cos(), 0.0, mid.sin()];
        out.push(quad([p(r0, i, 0.04), p(r1, i, 0.04), p(r1, i + 1, 0.04), p(r0, i + 1, 0.04)], [0.0, 1.0, 0.0], ASPHALT));
        if i >= A_TURN / 4 {
            out.push(quad([p(r0, i, -0.3), p(r1, i, -0.3), p(r1, i + 1, -0.3), p(r0, i + 1, -0.3)], [0.0, -1.0, 0.0], CONCRETE));
        }
        // Where it meets the decks, the wall's open.
        if !(i % A_TURN == 0 || i % A_TURN == A_TURN - 1) {
            out.push(quad([p(r1 + 0.2, i, -0.3), p(r1 + 0.2, i + 1, -0.3), p(r1 + 0.2, i + 1, 0.95), p(r1 + 0.2, i, 0.95)], way, CONCRETE));
            out.push(quad([p(r1, i, 0.0), p(r1, i + 1, 0.0), p(r1, i + 1, 0.95), p(r1, i, 0.95)], way.map(|v| -v), CONCRETE_DARK));
            out.push(quad([p(r1, i, 0.95), p(r1, i + 1, 0.95), p(r1 + 0.2, i + 1, 0.95), p(r1 + 0.2, i, 0.95)], [0.0, 1.0, 0.0], WARN));
        }
    }
    super::dress::ring(c, r0, 0.0, r0, high + 1.0, A_TURN, CONCRETE_DARK, out);
    let cap: Vec<V3> = (0..A_TURN).map(|i| -(i as f32) / A_TURN as f32 * TAU).map(|a| [c[0] + r0 * a.cos(), high + 1.0, c[2] + r0 * a.sin()]).collect();
    polygon(&cap, [0.0, 1.0, 0.0], CONCRETE, false, out);
}

/// The stairs, in a tower of glass at the decks' end, lit, a landing at each deck; the P on its roof, all four sides.
fn stairs(c: V3, out: &mut Mesh) {
    let [x, _, z] = c;
    let (h, high) = (3.0f32, DECK_UP * DECKS_OVER as f32 + 3.2);
    boxed([x - h, 0.0, z + h - 0.3], [x + h, high, z + h], CONCRETE, out);
    for (dx, dz) in [(-h, -h), (h - 0.4, -h)] {
        boxed([x + dx, 0.0, z + dz], [x + dx + 0.4, high, z + dz + 0.4], CONCRETE, out);
    }
    out.extend(cube([x - h + 0.4, 0.0, z + h - 0.36], [x + h - 0.4, high - 0.4, z + h - 0.3], one(Side::Front, glow(WARM), color(CONCRETE)), false));
    for k in 0..DECKS_OVER + 1 {
        let y = DECK_UP * k as f32;
        boxed([x - h + 0.1, y, z - h + 0.1], [x + h - 0.1, y + 0.2, z + h - 0.3], CONCRETE_DARK, out);
        // The flight up to the next, across its glass.
        if k < DECKS_OVER {
            let (a, b) = if k % 2 == 0 { (-2.2f32, 2.2f32) } else { (2.2, -2.2) };
            beam([x + a, y + 0.3, z - 1.2], [x + b, y + DECK_UP + 0.1, z - 1.2], 0.16, [204, 206, 214], out);
            beam([x + a, y + 1.3, z - 1.9], [x + b, y + DECK_UP + 1.1, z - 1.9], 0.04, WARN, out);
        }
        for dx in [-1.0f32, 1.0] {
            boxed([x + dx - 0.04, y + 0.2, z - h + 0.02], [x + dx + 0.04, y + DECK_UP, z - h + 0.1], STEEL, out);
        }
    }
    out.extend(cube([x - h - 0.2, high, z - h - 0.2], [x + h + 0.2, high + 0.35, z + h + 0.2], one(Side::Top, color([96, 98, 108]), color(CONCRETE)), false));
    // The P: a blue box that turns its face every way, white on it.
    let (y, s) = (high + 0.35, 2.1f32);
    boxed([x - 0.3, y, z - 0.3], [x + 0.3, y + 1.0, z + 0.3], STEEL, out);
    out.extend(cube([x - s, y + 1.0, z - s], [x + s, y + 1.0 + 2.0 * s, z + s], all(glow(BLUE)), false));
    for (n, across) in [([0.0f32, 0.0, -1.0], [1.0f32, 0.0, 0.0]), ([-1.0, 0.0, 0.0], [0.0, 0.0, -1.0]), ([1.0, 0.0, 0.0], [0.0, 0.0, 1.0]), ([0.0, 0.0, 1.0], [-1.0, 0.0, 0.0])] {
        let wall = Wall { at: add([x, 0.0, z], n.map(|v| v * s)), across, up: [0.0, 1.0, 0.0], n };
        Set { cap: 2.7, weight: 0.2, gap: 0.1, lean: 0.0 }.words(&wall, "P", [0.0, y + 1.75], 0.03, color([250, 250, 250]).unlit(), out);
    }
}

/// The way in at the decks' front: a booth and who's in it, the barriers either side of it, what it says over them; and the road to it
/// from the park's end of the street.
fn way_in(out: &mut Mesh) {
    let x = -DECKS_HALF + 6.6;
    // The road along the front, and off to the street (its left as it's built is the street's end).
    flat(-DECKS_HALF - 35.0, -8.6, DECKS_HALF + 6.0, -2.0, UP, ASPHALT, out);
    flat(x - 5.0, -2.0, x + 5.0, 0.0, UP, ASPHALT, out);
    for k in 0..9 {
        let a = -DECKS_HALF - 33.0 + k as f32 * 9.5;
        flat(a, -5.36, a + 3.0, -5.24, UP + 0.01, LINE, out);
    }
    let post = lamp(6.5);
    for a in [-46.0f32, -17.0, 12.0] {
        put(&post, &Xf::at([a, 0.0, -9.3]), out);
    }
    boxed([x - 0.8, 0.0, -2.2], [x + 0.8, 0.18, 1.8], CONCRETE, out);
    boxed([x - 0.6, 0.18, -0.6], [x + 0.6, 1.1, 1.2], [60, 110, 200], out);
    boxed([x - 0.5, 1.1, 0.9], [x + 0.5, 2.3, 1.1], [60, 110, 200], out);
    boxed([x - 0.7, 2.3, -0.7], [x + 0.7, 2.45, 1.3], [236, 236, 240], out);
    out.push(face([[x - 0.5, 2.29, -0.5], [x - 0.5, 2.29, 0.9], [x + 0.5, 2.29, 0.9], [x + 0.5, 2.29, -0.5]], [0.0, -1.0, 0.0], glow(WARM)));
    person([x, 0.3, 0.3], 0.0, 23, false, out);
    // One barrier down, the other up.
    for (side, up) in [(-1.0f32, 0.0f32), (1.0, 1.1)] {
        let from = [x + side * 0.9, 1.0, -1.6];
        boxed([from[0] - 0.14, 0.0, -1.75], [from[0] + 0.14, 1.1, -1.45], WARN, out);
        for j in 0..5 {
            let at = |u: f32| [from[0] + side * u * up.cos(), from[1] + u * up.sin(), from[2]];
            beam(at(j as f32 * 0.7), at((j + 1) as f32 * 0.7), 0.05, if j % 2 == 0 { [204, 40, 40] } else { [240, 240, 240] }, out);
        }
    }
    // What's over them, on the first deck's wall.
    let over = Wall::facing_park([0.0, 0.0, 0.0]);
    for (dx, text, c) in [(-2.9f32, "IN", GREEN), (2.9, "OUT", RED)] {
        over.fill(&rounded(x + dx - 1.2, DECK_UP - 0.36, x + dx + 1.2, DECK_UP + 0.36, 0.08), 0.03, color([22, 24, 30]).unlit(), out);
        Set { cap: 0.46, weight: 0.18, gap: 0.12, lean: 0.0 }.words(&over, text, [x + dx, DECK_UP - 0.23], 0.05, glow(c), out);
    }
    over.fill(&rounded(4.0, DECK_UP - 0.36, 15.6, DECK_UP + 0.36, 0.08), 0.03, color([22, 24, 30]).unlit(), out);
    Set { cap: 0.44, weight: 0.17, gap: 0.12, lean: 0.0 }.words(&over, "PLENTY OF SPACE", [9.8, DECK_UP - 0.22], 0.05, glow(GREEN), out);
}

// --- The rest --------------------------------------------------------------------------------------------------------------------

/// The car wash by the road, its mouth to the park: a tunnel, lit, its brushes standing in it, water under them; its name over it;
/// a car waiting its turn.
fn car_wash(at: V3, m: &mut Mesh) {
    let mut b = Vec::new();
    let (w, long, high) = (3.6f32, 15.0f32, 4.0f32);
    flat(-w - 2.0, -15.0, w + 2.0, long + 2.0, UP, ASPHALT, &mut b);
    for (a, c) in [(-w, -w + 0.4), (w - 0.4, w)] {
        boxed([a, 0.0, 0.0], [c, high, long], [56, 124, 176], &mut b);
    }
    b.extend(cube([-w, high, -0.4], [w, high + 1.6, long], |s| Some(color(match s { Side::Top => [96, 98, 108], Side::Bottom => CREAM, _ => [240, 240, 244] })), false));
    boxed([-w + 0.4, 0.0, long - 0.2], [w - 0.4, high, long], [40, 60, 84], &mut b);
    for z in [1.2f32, 5.0, 9.0, 12.6] {
        b.push(face([[-2.4, high - 0.02, z], [-2.4, high - 0.02, z + 0.5], [2.4, high - 0.02, z + 0.5], [2.4, high - 0.02, z]], [0.0, -1.0, 0.0], glow(TUBE)));
    }
    flat(-2.6, 0.6, 2.6, long - 0.6, UP + 0.01, [96, 140, 166], &mut b);
    for (k, (x, z, c)) in [(-2.4f32, 2.6f32, [44, 120, 210]), (2.4, 2.6, [44, 120, 210]), (-2.4, 6.4, [214, 60, 60]), (2.4, 6.4, [214, 60, 60]), (-2.4, 10.2, [240, 196, 50]), (2.4, 10.2, [240, 196, 50])].into_iter().enumerate() {
        // A brush: a star of bristles on a pole, its points a little round from its neighbour's.
        let star: Vec<[f32; 2]> = (0..8).map(|i| (i as f32 + k as f32 * 0.3) / 8.0 * TAU).map(|a| [0.62 * a.cos(), 0.62 * a.sin()]).collect();
        let mut s = Vec::new();
        prism(&star, 2.9, c, c, &mut s);
        put(&s, &Xf::at([x, 1.75, z]).then(Xf::rx(FRAC_PI_2)), &mut b);
    }
    let over = Wall::facing_park([0.0, 0.0, -0.4]);
    over.fill(&rounded(-w + 0.15, high + 0.12, w - 0.15, high + 1.48, 0.15), 0.01, color([20, 40, 80]).unlit(), &mut b);
    Set { cap: 0.62, weight: 0.17, gap: 0.12, lean: 0.1 }.words(&over, "MOONSHINE", [0.0, high + 0.72], 0.03, glow(COOL), &mut b);
    Set { cap: 0.3, weight: 0.17, gap: 0.14, lean: 0.0 }.words(&over, "CAR WASH", [0.0, high + 0.26], 0.03, glow(GOLD), &mut b);
    parked(1, 1, [0.2, UP, -6.0], -FRAC_PI_2, &mut b);
    suited([-2.9, UP, -3.6], 0.8, [120, 140, 200], None, &mut b);
    put(&b, &Xf::at(at).then(Xf::ry(FRAC_PI_2)), m);
    // Its way off the road.
    apron(at[0] - 8.0, m);
    flat(at[0] - 11.6, at[2] + 5.6, at[0] - 4.4, ROAD_NEAR - WALK, UP, ASPHALT, m);
}

/// Flats out toward the horizon, each side, their windows to the park: each turned to face it.
fn flats(m: &mut Mesh) {
    for (x, z, w, d, h) in [
        (-150.0f32, -34.0f32, 18.0f32, 11.0f32, 19.0f32),
        (-157.0, -4.0, 14.0, 11.0, 28.0),
        (-149.0, 26.0, 20.0, 11.0, 16.0),
        (-180.0, 12.0, 16.0, 12.0, 37.0),
        (-176.0, -52.0, 14.0, 12.0, 31.0),
        (138.0, -38.0, 18.0, 11.0, 22.0),
        (146.0, -6.0, 14.0, 12.0, 31.0),
        (142.0, 24.0, 18.0, 11.0, 18.0),
        (170.0, 10.0, 16.0, 12.0, 40.0),
        (172.0, -50.0, 14.0, 12.0, 28.0),
    ] {
        // Built where it says, so that each has its own windows lit (`block` deals them by where it's put), then turned there.
        let mut one = Vec::new();
        block([x, 0.0, z], w, d, h, &mut one);
        let there = Xf::at([x, 0.0, z]).then(Xf::ry(if x < 0.0 { -FRAC_PI_2 } else { FRAC_PI_2 })).then(Xf::at([-x, 0.0, -z]));
        put(&one, &there, m);
    }
}

/// WcDong's again, on the mart's roof across the road, for whoever's looking that way.
fn billboard(m: &mut Mesh) {
    let (x0, x1, y0, y1, z) = (13.0f32, 24.4f32, 5.3f32, 8.9f32, super::park::ROAD_FAR + WALK + 3.2);
    for x in [x0 + 1.2, (x0 + x1) / 2.0, x1 - 1.2] {
        boxed([x - 0.12, 4.4, z + 0.3], [x + 0.12, y1 - 0.2, z + 0.5], STEEL, m);
    }
    m.extend(cube([x0, y0, z], [x1, y1, z + 0.3], all(color([60, 62, 70])), false));
    let wall = Wall::facing_park([0.0, 0.0, z]);
    wall.fill(&rounded(x0 + 0.1, y0 + 0.1, x1 - 0.1, y1 - 0.1, 0.1), 0.01, glow(SIGN_RED), m);
    arches(&wall, [x0 + 2.0, y0 + 0.5], 2.7, 0.05, 0.1, false, m);
    let mid = (x0 + x1) / 2.0 + 1.7;
    name(&wall, [mid, y0 + 2.0], 0.95, 0.03, color([250, 250, 250]).unlit(), m);
    Set { cap: 0.46, weight: 0.17, gap: 0.12, lean: 0.0 }.words(&wall, "NEXT CRATER LEFT", [mid, y0 + 0.85], 0.03, glow(GOLD), m);
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::park;

    /// None of it's in the park, nor on the road but where the ways off it cross the kerb, nor on the sidewalk across it.
    #[test]
    fn its_all_past_the_parks_fences() {
        let mut m = Vec::new();
        lots(&mut m);
        assert!(m.len() > 10_000);
        for p in m.iter().flat_map(|f| f.pts) {
            assert!(!pms_skate::park::inside(p), "in the park: {p:?}");
            let on_road = (ROAD_NEAR..park::ROAD_FAR + WALK).contains(&p[2]) && p[2] > ROAD_NEAR + 0.65;
            assert!(!on_road || p[1] > 4.0, "on the road: {p:?}");
        }
    }

    /// The arches are gold, stand as tall as they're asked to, and face both ways where they should.
    #[test]
    fn the_arches_stand_up() {
        let wall = Wall::facing_park([0.0; 3]);
        for both in [false, true] {
            let mut m = Vec::new();
            arches(&wall, [0.0, 2.0], 3.0, 0.1, 0.2, both, &mut m);
            let (lo, hi) = m.iter().flat_map(|f| f.pts).fold((f32::MAX, f32::MIN), |(lo, hi), p| (lo.min(p[1]), hi.max(p[1])));
            assert!((lo - 2.0).abs() < 0.15 && (hi - 5.0).abs() < 1e-3, "{lo} to {hi}");
            assert!(m.iter().all(|f| f.mat.color == GOLD));
            assert_eq!(m.iter().any(|f| f.n[2] > 0.9 && !f.mat.lit), both);
        }
    }
}
