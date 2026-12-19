//! The arena round the box, which the house sees once the box's walls are down: the deck, its lip and the pit, the barrier and
//! the house with its risers; the LED walls, the DJ booth and the podiums that come up at the turn; the pulpits on their lifts,
//! the shafts they come up out of, their strings of bulbs; the trusses and the rig's lamps; the organ and its Leslie.

use super::*;

const DECK_TO: f32 = 9.0;
const LIP_RGB: [u8; 3] = [14, 14, 18];
const HOUSE_RGB: [u8; 3] = [20, 19, 24];
const RAIL_RGB: [u8; 3] = [235, 235, 240];
const TRUSS_RGB: [u8; 3] = [150, 150, 158];
const DARK: [u8; 3] = [22, 22, 22];
const SILVER: [u8; 3] = [170, 170, 176];
const MIXER: [u8; 3] = [44, 44, 50];
const KNOB: [u8; 3] = [200, 200, 205];
const VINYL: [u8; 3] = [16, 16, 18];
const SHAFT: [u8; 3] = [8, 8, 10];
const EMBER: [u8; 3] = [120, 50, 10];
const LENS_OFF: [u8; 3] = [30, 30, 34];
const BULB: [u8; 3] = [255, 236, 190];

/// The barrier, how far downstage, how high from the house's floor, and its rail.
const BARRIER: f32 = -1.0;
const BARRIER_HIGH: f32 = 1.1;
const RAIL: f32 = 0.08;

/// The LED walls: the main wall (x, y from and to, z), the columns (x from and to of the right one, y, z), the panels across and
/// down each, how deep their backs are.
const LED_WALL: [f32; 5] = [-5.0, 5.0, 1.2, 9.2, 8.0];
const LED_COLUMN: [f32; 5] = [7.0, 9.0, 0.5, 8.5, 7.0];
const LED_BACK: f32 = 0.3;

/// The trusses: each a beam from and to, 0.4 m square.
const TRUSSES: [(V, V); 4] = [([-9.5, 9.8, 7.6], [9.5, 9.8, 7.6]), ([-7.5, 7.5, 2.5], [-3.2, 7.5, 2.5]), ([3.2, 7.5, 2.5], [7.5, 7.5, 2.5]), ([-9.5, 8.0, -4.0], [9.5, 8.0, -4.0])];
const TRUSS: f32 = 0.4;

/// The podiums: their x, their z, how big (across, up, deep).
const PODIUMS: [f32; 4] = [-1.65, -0.55, 0.55, 1.65];
const PODIUM_Z: f32 = 3.2;
const PODIUM: V = [0.8, 0.5, 0.8];

/// A pulpit: its foot's half width, its top's, its depth's half, how high its front and back are; how far down its shafts go.
const LECTERN: [f32; 5] = [0.4, 0.45, 0.275, 1.0, 1.1];
const SHAFT_DOWN: f32 = 3.6;
/// The pulpits' colors (body, trim, name panel), Samuel's and Darius's.
const PULPIT_RGB: [[[u8; 3]; 3]; 2] = [[[246, 244, 238], [236, 182, 60], [255, 250, 235]], [[92, 56, 30], [196, 150, 64], [66, 40, 22]]];
/// The bulb strings: how high the poles stand over the platform, how far the string sags, how many bulbs, how big each.
const POLE: f32 = 2.5;
const SAG: f32 = 0.35;
const BULBS: usize = 9;
const BULB_SIZE: f32 = 0.07;

/// The organ and its Leslie: where each stands (x, z), its half width and depth, its height, its color; both turned to face the
/// middle and a little out at the house.
const ORGAN: ([f32; 2], [f32; 2], f32, [u8; 3]) = ([-7.0, 6.2], [0.6, 0.3], 0.95, [110, 66, 34]);
const LESLIE: ([f32; 2], [f32; 2], f32, [u8; 3]) = ([-8.15, 6.55], [0.35, 0.275], 1.1, [100, 60, 30]);
const ORGAN_TURN: f32 = 60.0 * std::f32::consts::PI / 180.0;

/// The flat floor's faces from x and z `xs` and `zs` (each in order), at `y`, facing up, leaving out every cell `out` says.
fn tiled(xs: &[f32], zs: &[f32], y: f32, paint: Paint, out: &dyn Fn(f32, f32) -> bool) -> Vec<SetFace> {
    let mut faces = Vec::new();
    for z in zs.windows(2) {
        for x in xs.windows(2) {
            if !out((x[0] + x[1]) / 2.0, (z[0] + z[1]) / 2.0) {
                faces.push(up_face(x[0], x[1], z[0], z[1], y, paint));
            }
        }
    }
    faces
}

/// A face at `y` facing up, from x0 to x1 and z0 to z1 (u along x, v along z).
fn up_face(x0: f32, x1: f32, z0: f32, z1: f32, y: f32, paint: Paint) -> SetFace {
    face([[x0, y, z0], [x1, y, z0], [x1, y, z1], [x0, y, z1]], paint)
}

/// A face standing at `z`, facing the house (-z), from x0 to x1 and y0 to y1 (u along x, v up).
fn front_face(x0: f32, x1: f32, y0: f32, y1: f32, z: f32, paint: Paint) -> SetFace {
    face([[x0, y0, z], [x1, y0, z], [x1, y1, z], [x0, y1, z]], paint)
}

/// The breaks of a floor's tiles: every `step` from the middle out to `half` either way, and the edges in `more`, in order.
fn breaks(half: f32, step: f32, more: &[f32]) -> Vec<f32> {
    let mut out = vec![-half, half];
    let mut x = 0.0;
    while x < half - 0.01 {
        out.extend([x, -x]);
        x += step;
    }
    out.extend(more);
    out.sort_by(f32::total_cmp);
    out.dedup_by(|a, b| (*a - *b).abs() < 0.01);
    out
}

/// Whether (x, z) is in pulpit `k`'s shaft (or either's, for None).
fn in_shaft(x: f32, z: f32) -> bool {
    let [z0, z1, y0, y1] = TRAP;
    let (x0, x1) = (HALF + y0, HALF + y1);
    (x0..x1).contains(&x.abs()) && (z0..z1).contains(&z)
}

/// A lamp's body (hung under its truss, or standing on the deck) and its lens, facing where it's aimed.
fn lamp(i: usize, f: &Fixture) -> Vec<SetFace> {
    let way = norm(sub(f.aim, f.at));
    let mut out = Vec::new();
    let (thick, long) = if f.name.starts_with('B') { (0.3, 0.35) } else { (0.26, 0.42) };
    out.extend(beam(sub(f.at, mul(way, long)), f.at, thick, Paint::Lit(BLACK)));
    let hang = if f.at[1] > 5.0 { [f.at[0], f.at[1] + 0.3, f.at[2]] } else { [f.at[0], 0.0, f.at[2]] };
    out.extend(beam(sub(f.at, mul(way, long / 2.0)), hang, 0.05, Paint::Lit(BLACK)));
    let across = norm(if way[1].abs() > 0.9 { cross(way, [1.0, 0.0, 0.0]) } else { cross(way, [0.0, 1.0, 0.0]) });
    let up = cross(across, way);
    let r = thick * 0.4;
    let mid = add(f.at, mul(way, 0.002));
    let pt = |a: f32, b: f32| add(mid, add(mul(across, a * r), mul(up, b * r)));
    let lens = face([pt(-1.0, -1.0), pt(1.0, -1.0), pt(1.0, 1.0), pt(-1.0, 1.0)], Paint::Glow { rgb: LENS_OFF, of: Glow::Lens(i as u8) });
    out.push(if dot(lens.n, way) < 0.0 { back_of(lens) } else { lens });
    out
}

/// A four-sided pyramid standing on `foot`, `half` its base's half width, `high` tall.
fn pyramid(foot: V, half: f32, high: f32, paint: Paint) -> Vec<SetFace> {
    let top = add(foot, [0.0, high, 0.0]);
    let c = [[-half, -half], [half, -half], [half, half], [-half, half]].map(|[x, z]| add(foot, [x, 0.0, z]));
    (0..4)
        .map(|i| {
            let f = face([c[i], c[(i + 1) % 4], top, top], paint);
            let out_of = sub(c[i], foot);
            if dot(f.n, out_of) < 0.0 { back_of(f) } else { f }
        })
        .collect()
}

/// A pulpit (0 Samuel's, 1 Darius's) on its lift as it is at rest: standing on the trap over its shaft, turned in.
fn pulpit(k: usize) -> Vec<SetFace> {
    let side = if k == 0 { -1.0 } else { 1.0 };
    let [x, z] = PULPITS[k];
    let foot = [x, WALL, z];
    let turn = -side * PULPIT_TURN;
    let at = |p: V| add(foot, spun(p, turn));
    let [low, high, deep, front, back] = LECTERN;
    // The body: wider at its top than its foot, its top sloping down to its front.
    let wide = |y: f32| low + (high - low) * y / back;
    let slope = |z: f32| front + (back - front) * (z + deep) / (2.0 * deep);
    let shaped = |p: V| {
        let y = if p[1] > 0.0 { slope(p[2]) } else { 0.0 };
        at([p[0].signum() * wide(y), y, p[2]])
    };
    let [body, trim, panel] = PULPIT_RGB[k];
    let mut out = cuboid([-1.0, 0.0, -deep], [1.0, 1.0, deep], &shaped, &|s| (s != 5).then_some(Paint::Lit(body)));
    // Trim: a plinth all round, and a band under the top's front edge.
    out.extend(cuboid([-low - 0.02, 0.0, -deep - 0.02], [low + 0.02, 0.08, deep + 0.02], &at, &|s| (s != 5).then_some(Paint::Lit(trim))));
    let band = |y0: f32, y1: f32| face([at([-wide(y0), y0, -deep - 0.004]), at([wide(y0), y0, -deep - 0.004]), at([wide(y1), y1, -deep - 0.004]), at([-wide(y1), y1, -deep - 0.004])], Paint::Lit(trim));
    out.push(band(0.9, 0.96));
    // Their firm's mark on the front, as big as there's room for; and over it the name panel, for the name to be lettered on.
    out.extend(mark(k, &|x, y, up| at([x * 0.25, 0.38 + y * 0.25, -deep - 0.004 - up * 0.003])));
    let (y0, y1, w) = (0.675, 0.865, 0.4);
    out.push(face([at([-w, y0, -deep - 0.006]), at([w, y0, -deep - 0.006]), at([w, y1, -deep - 0.006]), at([-w, y1, -deep - 0.006])], Paint::Name { who: k as u8, rgb: panel, ink: trim }));
    // On the top: Samuel's papers and his gooseneck mic; Darius's binder and his banker's lamp.
    let on_top = |x: f32, z: f32, up: f32| at([x, slope(z) + up, z]);
    if k == 0 {
        out.push(face([on_top(-0.2, -0.15, 0.003), on_top(0.1, -0.15, 0.003), on_top(0.1, 0.2, 0.003), on_top(-0.2, 0.2, 0.003)], Paint::Lit([240, 238, 232])));
        let (a, b, c) = (on_top(0.3, 0.18, 0.0), on_top(0.3, 0.12, 0.25), on_top(0.24, -0.02, 0.33));
        out.extend(beam(a, b, 0.015, Paint::Lit(BLACK)));
        out.extend(beam(b, c, 0.015, Paint::Lit(BLACK)));
        out.extend(block(sub(c, [0.025; 3]), add(c, [0.025; 3]), Paint::Lit(BLACK)));
    } else {
        let binder = [on_top(-0.12, -0.12, 0.004), on_top(0.2, -0.12, 0.004), on_top(0.2, 0.15, 0.004), on_top(-0.12, 0.15, 0.004)];
        out.push(face(binder, Paint::Lit([26, 24, 22])));
        let (a, b) = (on_top(-0.3, 0.18, 0.0), on_top(-0.3, 0.12, 0.3));
        out.extend(beam(a, b, 0.02, Paint::Lit([196, 150, 64])));
        let shade = [b[0], b[1], b[2]];
        out.extend(cuboid([-0.12, 0.0, -0.05], [0.12, 0.06, 0.05], &|p| add(shade, spun(p, turn)), &|s| (s != 5).then_some(Paint::Lit([40, 130, 70]))));
        let under = |x: f32, z: f32| add(shade, spun([x, -0.001, z], turn));
        let glow = face([under(-0.11, 0.045), under(0.11, 0.045), under(0.11, -0.045), under(-0.11, -0.045)], Paint::Glow { rgb: [255, 220, 150], of: Glow::Banker });
        out.push(if glow.n[1] > 0.0 { back_of(glow) } else { glow });
    }
    out
}

/// A firm's mark (0 OPENAIDS's, 1 MISANTHRO's), on a disc one across from its middle (`at`: across, up, and how many coats of paint
/// over the wood). An AI firm's mark is a hole that everything puckers in to: OPENAIDS's a rosette of petals wound round it,
/// MISANTHRO's a star of creases, no two as long.
fn mark(k: usize, at: &dyn Fn(f32, f32, f32) -> V) -> Vec<SetFace> {
    let round = |a: f32, r: f32, up: f32| at(r * a.sin(), r * a.cos(), up);
    let mut out = Vec::new();
    // A polygon round the middle, in quads.
    let disc = |r: f32, up: f32, rgb: [u8; 3], out: &mut Vec<SetFace>| {
        let p = |i: usize| round(std::f32::consts::TAU * (i as f32 + 0.5) / 8.0, r, up);
        for [a, b, c, d] in [[0, 1, 2, 3], [0, 3, 4, 7], [4, 5, 6, 7]] {
            out.push(face([p(a), p(b), p(c), p(d)], Paint::Lit(rgb)));
        }
    };
    if k == 0 {
        // Each petal leaves the hole, swells, and winds round to its end behind the next one's; every other one darker.
        const PETALS: usize = 8;
        const RUN: [[f32; 3]; 5] = [[0.16, 0.0, 0.1], [0.42, 0.14, 0.22], [0.68, 0.36, 0.33], [0.9, 0.66, 0.27], [1.0, 0.98, 0.08]];
        for i in 0..PETALS {
            let from = std::f32::consts::TAU * i as f32 / PETALS as f32;
            let rgb = if i % 2 == 0 { [206, 138, 34] } else { [150, 88, 22] };
            let up = (i % 2) as f32;
            for s in RUN.windows(2) {
                // As wide as it says where it is, out from its middle line.
                let edge = |[r, a, w]: [f32; 3], side: f32| round(from + a + side * w / r.max(0.3), r + side * w * 0.35, up);
                out.push(face([edge(s[0], -1.0), edge(s[1], -1.0), edge(s[1], 1.0), edge(s[0], 1.0)], Paint::Lit(rgb)));
            }
        }
        disc(0.2, 2.0, [66, 30, 12], &mut out);
    } else {
        const LONG: [f32; 13] = [1.0, 0.74, 0.92, 0.68, 0.97, 0.8, 0.7, 1.0, 0.72, 0.9, 0.76, 0.95, 0.66];
        for (i, long) in LONG.iter().enumerate() {
            let a = std::f32::consts::TAU * (i as f32 + 0.3 * (i % 3) as f32 / 3.0) / LONG.len() as f32;
            let (near, wide) = (0.16, 0.62 * long);
            out.push(face([round(a - 0.2, near, 0.0), round(a - 0.15, wide, 0.0), round(a + 0.15, wide, 0.0), round(a + 0.2, near, 0.0)], Paint::Lit([224, 124, 88])));
            out.push(face([round(a - 0.15, wide, 0.0), round(a - 0.07, *long, 0.0), round(a + 0.07, *long, 0.0), round(a + 0.15, wide, 0.0)], Paint::Lit([224, 124, 88])));
        }
        disc(0.2, 1.0, [120, 48, 34], &mut out);
        disc(0.11, 2.0, [34, 14, 10], &mut out);
    }
    // Facing the house, whichever way round each was drawn.
    let front = sub(at(0.0, 0.0, 1.0), at(0.0, 0.0, 0.0));
    out.into_iter().map(|f| if dot(f.n, front) < 0.0 { back_of(f) } else { f }).collect()
}

/// Lift `k`'s platform under its trap (whose square of flat is its top), its gate along its back and the poles its bulbs hang
/// from, as they are at rest: the platform's top flush with the fallen wall's.
fn lift(k: usize) -> Vec<SetFace> {
    let [z0, z1, y0, y1] = TRAP;
    let (xa, xb) = if k == 0 { (-HALF - y1, -HALF - y0) } else { (HALF + y0, HALF + y1) };
    let mut out = cuboid([xa, -LIFT_RISE + WALL, z0], [xb, 0.0, z1], &|p| p, &|s| match s {
        4 => None,
        5 => Some(Paint::Lit(DARK)),
        _ => Some(Paint::Hazard),
    });
    // The gate: a scissor lattice along the platform's back edge, and its top rail.
    let (gate, z) = (1.1, z1 - 0.03);
    let n = 4;
    for i in 0..n {
        let (a, b) = (xa + (xb - xa) * i as f32 / n as f32, xa + (xb - xa) * (i + 1) as f32 / n as f32);
        out.extend(beam([a, WALL, z], [b, WALL + gate, z], 0.025, Paint::Lit(HAZARD)));
        out.extend(beam([b, WALL, z], [a, WALL + gate, z], 0.025, Paint::Lit(HAZARD)));
    }
    out.extend(beam([xa, WALL + gate, z], [xb, WALL + gate, z], 0.03, Paint::Lit(HAZARD)));
    for x in [xa + 0.02, xb - 0.02] {
        out.extend(beam([x, WALL, z1 - 0.02], [x, WALL + POLE, z1 - 0.02], 0.04, Paint::Lit(BLACK)));
    }
    out
}

/// Pulpit `k`'s string of bulbs, sagging between its lift's poles: each bulb two crossed squares, each seen from both sides.
fn bulbs(k: usize) -> Vec<SetFace> {
    let [_, z1, y0, y1] = TRAP;
    let (xa, xb) = if k == 0 { (-HALF - y1 + 0.02, -HALF - y0 - 0.02) } else { (HALF + y0 + 0.02, HALF + y1 - 0.02) };
    let mut out = Vec::new();
    let h = BULB_SIZE / 2.0;
    for i in 0..BULBS {
        let t = (i as f32 + 1.0) / (BULBS as f32 + 1.0);
        let c = [xa + (xb - xa) * t, WALL + POLE - SAG * 4.0 * t * (1.0 - t) - 0.05, z1 - 0.02];
        let paint = Paint::Glow { rgb: BULB, of: Glow::Bulb(k as u8, i as u8) };
        let a = face([add(c, [-h, -h, 0.0]), add(c, [h, -h, 0.0]), add(c, [h, h, 0.0]), add(c, [-h, h, 0.0])], paint);
        let b = face([add(c, [0.0, -h, h]), add(c, [0.0, -h, -h]), add(c, [0.0, h, -h]), add(c, [0.0, h, h])], paint);
        out.extend([a, back_of(a), b, back_of(b)]);
    }
    out
}

/// Pulpit `k`'s shaft: its four sides, striped for their first 0.6 m down, and the coal glowing at its foot.
fn shaft(k: usize) -> Vec<SetFace> {
    let [z0, z1, y0, y1] = TRAP;
    let (xa, xb) = if k == 0 { (-HALF - y1, -HALF - y0) } else { (HALF + y0, HALF + y1) };
    let mut out = Vec::new();
    for (top, foot, paint) in [(0.0, -LIFT_RISE, Paint::Hazard), (-LIFT_RISE, -SHAFT_DOWN, Paint::Lit(SHAFT))] {
        out.extend(cuboid([xa, foot, z0], [xb, top, z1], &|p| p, &|s| (s < 4).then_some(paint)).into_iter().map(back_of));
    }
    out.push(up_face(xa, xb, z0, z1, -SHAFT_DOWN, Paint::Glow { rgb: EMBER, of: Glow::Ember(k as u8) }));
    out
}

/// The DJ booth as it is risen: its body, its lime edge, and on top its decks, its mixer and the laptop.
fn booth() -> Vec<SetFace> {
    let [x, z] = BOOTH;
    let [w, d, h] = BOOTH_SIZE;
    let (front, back) = (z - d / 2.0, z + d / 2.0);
    let mut out = cuboid([x - w / 2.0, 0.0, front], [x + w / 2.0, h, back], &|p| p, &|s| (s != 5).then_some(Paint::Lit(BLACK)));
    out.push(front_face(x - w / 2.0, x + w / 2.0, h - 0.04, h, front - 0.005, Paint::Glow { rgb: LIME, of: Glow::Lime }));
    // The decks: plinths, platters, records and their labels, tonearms.
    for sx in [-0.52, 0.52] {
        out.extend(block([x + sx - 0.21, h, z - 0.17], [x + sx + 0.21, h + 0.05, z + 0.17], Paint::Lit(MIXER)));
        out.extend(prism(x + sx, z, 0.15, h + 0.05, h + 0.07, 12, Paint::Lit(SILVER), false));
        out.extend(prism(x + sx, z, 0.14, h + 0.07, h + 0.075, 12, Paint::Lit(VINYL), false));
        out.extend(prism(x + sx, z, 0.04, h + 0.075, h + 0.077, 8, Paint::Glow { rgb: LIME, of: Glow::Lime }, false));
        out.extend(beam([x + sx + 0.17, h + 0.09, z + 0.13], [x + sx + 0.05, h + 0.08, z - 0.04], 0.012, Paint::Lit(SILVER)));
    }
    // The mixer: its knobs, its faders, and its meters (from the foot, nearest him, out toward the house).
    out.extend(block([x - 0.18, h, z - 0.15], [x + 0.18, h + 0.06, z + 0.15], Paint::Lit(MIXER)));
    for (i, kx) in [-0.12, -0.04, 0.04, 0.12].into_iter().enumerate() {
        for kz in [0.05, 0.11] {
            out.extend(pyramid([x + kx, h + 0.06, z + kz], 0.018, 0.025 + 0.002 * i as f32, Paint::Lit(KNOB)));
        }
    }
    for fx in [-0.06, 0.06] {
        out.extend(block([x + fx - 0.012, h + 0.06, z - 0.1], [x + fx + 0.012, h + 0.075, z - 0.06], Paint::Lit(KNOB)));
    }
    let meters: [[u8; 3]; 6] = [[60, 220, 60], [60, 220, 60], [60, 220, 60], [250, 210, 40], [250, 210, 40], [240, 40, 30]];
    for (c, mx) in [-0.15, 0.15].into_iter().enumerate() {
        for (i, rgb) in meters.into_iter().enumerate() {
            let mz = z + 0.12 - 0.04 * i as f32;
            out.push(up_face(x + mx - 0.012, x + mx + 0.012, mz - 0.012, mz + 0.012, h + 0.061, Paint::Glow { rgb, of: Glow::Meter(c as u8, i as u8) }));
        }
    }
    // The laptop on its stand behind the mixer, its screen to him and its lid's back, with NOVID's eye, to the house.
    let (ly, lz) = (h + 0.15, z + 0.22);
    out.extend(block([x - 0.1, h, lz - 0.05], [x + 0.1, ly, lz + 0.05], Paint::Lit(MIXER)));
    out.extend(block([x - 0.165, ly, lz - 0.11], [x + 0.165, ly + 0.015, lz + 0.11], Paint::Lit(SILVER)));
    let (hinge, lean) = (lz - 0.11, 15.0f32.to_radians());
    let top = [ly + 0.015 + 0.22 * lean.cos(), hinge - 0.22 * lean.sin()];
    let lid = |x0: f32, x1: f32, off: f32, paint: Paint| face([[x0, ly + 0.015, hinge - off], [x1, ly + 0.015, hinge - off], [x1, top[0], top[1] - off], [x0, top[0], top[1] - off]], paint);
    let back = lid(x - 0.165, x + 0.165, 0.0, Paint::Lit(SILVER));
    out.push(if back.n[2] > 0.0 { back_of(back) } else { back });
    let screen = lid(x - 0.165, x + 0.165, -0.004, Paint::Lit([16, 16, 20]));
    out.push(if screen.n[2] < 0.0 { back_of(screen) } else { screen });
    let eye = lid(x - 0.06, x + 0.06, 0.002, Paint::Eye);
    let eye = SetFace { pts: [lerp(eye.pts[0], eye.pts[3], 0.35), lerp(eye.pts[1], eye.pts[2], 0.35), lerp(eye.pts[1], eye.pts[2], 0.75), lerp(eye.pts[0], eye.pts[3], 0.75)], ..eye };
    out.push(if eye.n[2] > 0.0 { back_of(eye) } else { eye });
    out
}

/// Every piece of the arena.
pub(super) fn pieces() -> Vec<Piece> {
    let piece = |id, era, moves, faces| Piece { id, era, moves, faces };
    let from = Era::From(TURN);
    let mut out = Vec::new();

    // The deck, in 2 m tiles cut round the box's floor and the shafts, and the squares over the shafts while the walls stand.
    let [z0, z1, y0, y1] = TRAP;
    let edges = [HALF, HALF + y0, HALF + y1];
    let xs = breaks(HOUSE_HALF, 2.0, &[edges, edges.map(|x| -x)].concat());
    let mut zs = vec![0.0, 2.0, 4.0, 6.0, 8.0, DECK_TO, z0, z1, DEEP];
    zs.sort_by(f32::total_cmp);
    let boxed = |x: f32, z: f32| (x.abs() < HALF && z < DEEP) || in_shaft(x, z);
    out.push(piece(Id::Deck, Era::Always, Moves::Still, tiled(&xs, &zs, 0.0, Paint::Lit(DECK), &boxed)));
    let hatches = [-1.0f32, 1.0].map(|s| {
        let (a, b) = (s * (HALF + y0), s * (HALF + y1));
        up_face(a.min(b), a.max(b), z0, z1, 0.0, Paint::Lit(DECK))
    });
    out.push(piece(Id::DeckHatches, Era::Till(TURN), Moves::Still, hatches.to_vec()));

    // The lip, the deck's sides and back, down to the house's floor.
    let mut faces = vec![front_face(-HOUSE_HALF, HOUSE_HALF, HOUSE, 0.0, 0.0, Paint::Lit(LIP_RGB))];
    faces.extend(cuboid([-HOUSE_HALF, HOUSE, 0.0], [HOUSE_HALF, 0.0, DECK_TO], &|p| p, &|s| matches!(s, 1..=3).then_some(Paint::Lit(LIP_RGB))));
    out.push(piece(Id::Lip, Era::Always, Moves::Still, faces));

    // The house's floor, the pit and the floor rows, as far back as the first riser; the barrier; the conductor's podium.
    let first_riser = CROWD[4].0 + RISER / 2.0;
    let xs = breaks(HOUSE_HALF, 2.0, &[]);
    out.push(piece(Id::House, Era::Always, Moves::Still, tiled(&xs, &[first_riser, -4.0, -2.0, 0.0], HOUSE, Paint::Lit(HOUSE_RGB), &|_, _| false)));
    let mut faces = block([-HOUSE_HALF + 0.5, HOUSE, BARRIER - 0.04], [HOUSE_HALF - 0.5, HOUSE + BARRIER_HIGH - RAIL, BARRIER + 0.04], Paint::Lit(BLACK));
    faces.extend(block([-HOUSE_HALF + 0.5, HOUSE + BARRIER_HIGH - RAIL, BARRIER - 0.06], [HOUSE_HALF - 0.5, HOUSE + BARRIER_HIGH, BARRIER + 0.06], Paint::Lit(RAIL_RGB)));
    out.push(piece(Id::Barrier, Era::Always, Moves::Still, faces));
    out.push(piece(Id::KPodium, Era::Always, Moves::Still, cuboid([-0.35, HOUSE, -0.95], [0.35, HOUSE + 0.3, -0.25], &|p| p, &|s| (s != 5).then_some(Paint::Lit(BLACK)))));

    // The risers, a row's on each.
    let mut faces = Vec::new();
    for (z, top, ..) in &CROWD[4..] {
        faces.extend(cuboid([-HOUSE_HALF, HOUSE, z - RISER / 2.0], [HOUSE_HALF, *top, z + RISER / 2.0], &|p| p, &|s| (s != 5 && s != 0).then_some(Paint::Lit(LIP_RGB))));
    }
    out.push(piece(Id::Risers, Era::Always, Moves::Still, faces));

    // The LED walls: the main wall's 5 x 4 panels, the columns' 4 each, each with its back.
    let [x0, x1, y0, y1, z] = LED_WALL;
    let mut faces = cuboid([x0, y0, z], [x1, y1, z + LED_BACK], &|p| p, &|s| (s != 0).then_some(Paint::Lit(BLACK)));
    for row in 0..4u16 {
        for col in 0..5u16 {
            let (a, b) = (x0 + 2.0 * f32::from(col), y1 - 2.0 * f32::from(row + 1));
            faces.push(front_face(a, a + 2.0, b, b + 2.0, z, Paint::Led { screen: Screen::Wall, x: 8 * col, y: 8 * row, w: 8, h: 8 }));
        }
    }
    out.push(piece(Id::LedWall, from, Moves::Still, faces));
    let [c0, c1, y0, y1, z] = LED_COLUMN;
    let mut faces = Vec::new();
    for (k, (a, b)) in [(-c1, -c0), (c0, c1)].into_iter().enumerate() {
        faces.extend(cuboid([a, y0, z], [b, y1, z + LED_BACK], &|p| p, &|s| (s != 0).then_some(Paint::Lit(BLACK))));
        for row in 0..4u16 {
            let y = y1 - 2.0 * f32::from(row + 1);
            faces.push(front_face(a, b, y, y + 2.0, z, Paint::Led { screen: Screen::Column(k as u8), x: 0, y: 16 * row, w: 16, h: 16 }));
        }
    }
    out.push(piece(Id::LedColumns, from, Moves::Still, faces));

    // The booth, its strip, the podiums.
    out.push(piece(Id::Booth, from, Moves::Rises, booth()));
    let front = BOOTH[1] - BOOTH_SIZE[1] / 2.0 - 0.004;
    let strip = [-0.78f32, -0.25, 0.28].into_iter().enumerate().map(|(k, a)| front_face(a, a + 0.5, 0.35, 0.85, front, Paint::Led { screen: Screen::Strip, x: 12 * k as u16, y: 0, w: 12, h: 12 })).collect();
    out.push(piece(Id::BoothStrip, from, Moves::Rises, strip));
    let mut faces = Vec::new();
    for x in PODIUMS {
        let (lo, hi) = ([x - PODIUM[0] / 2.0, 0.0, PODIUM_Z - PODIUM[2] / 2.0], [x + PODIUM[0] / 2.0, PODIUM[1], PODIUM_Z + PODIUM[2] / 2.0]);
        faces.extend(cuboid(lo, hi, &|p| p, &|s| (s != 5).then_some(Paint::Lit(BLACK))));
        faces.push(front_face(lo[0], hi[0], hi[1] - 0.04, hi[1], lo[2] - 0.004, Paint::Glow { rgb: LIME, of: Glow::Lime }));
    }
    out.push(piece(Id::Podiums, from, Moves::Podiums, faces));

    // The pulpits, their lifts, their shafts, their bulbs.
    out.push(piece(Id::PulpitSamuel, from, Moves::Lift(0), pulpit(0)));
    out.push(piece(Id::PulpitDarius, from, Moves::Lift(1), pulpit(1)));
    out.push(piece(Id::LiftSamuel, from, Moves::Lift(0), lift(0)));
    out.push(piece(Id::LiftDarius, from, Moves::Lift(1), lift(1)));
    out.push(piece(Id::ShaftSamuel, from, Moves::Still, shaft(0)));
    out.push(piece(Id::ShaftDarius, from, Moves::Still, shaft(1)));
    out.push(piece(Id::BulbsSamuel, from, Moves::Lift(0), bulbs(0)));
    out.push(piece(Id::BulbsDarius, from, Moves::Lift(1), bulbs(1)));

    // The trusses and the lamps on them.
    out.push(piece(Id::Trusses, Era::Always, Moves::Still, TRUSSES.iter().flat_map(|(a, b)| beam(*a, *b, TRUSS, Paint::Lit(TRUSS_RGB))).collect()));
    out.push(piece(Id::Lamps, Era::Always, Moves::Still, RIG.iter().enumerate().filter(|(_, f)| f.body).flat_map(|(i, f)| lamp(i, f)).collect()));

    // The Hammond and its Leslie: cabinets, the organ's two manuals, the Leslie's louvres and its horn's mouths on top.
    let mut faces = Vec::new();
    for (at, half, high, rgb) in [ORGAN, LESLIE] {
        faces.extend(turned_block([at[0], 0.0, at[1]], half, high, ORGAN_TURN, &|s| (s != 5).then_some(Paint::Lit(rgb))));
    }
    let (at, half, high, _) = ORGAN;
    let organ = |p: V| add([at[0], 0.0, at[1]], spun(p, ORGAN_TURN));
    for y in [high - 0.15, high - 0.09] {
        faces.extend(cuboid([-half[0] + 0.08, y, -half[1] - 0.1], [half[0] - 0.08, y + 0.03, -half[1] + 0.02], &organ, &|s| (s != 5).then_some(Paint::Lit([236, 232, 220]))));
    }
    let (at, half, high, _) = LESLIE;
    let leslie = |p: V| add([at[0], 0.0, at[1]], spun(p, ORGAN_TURN));
    for k in 0..3 {
        let y = 0.25 + 0.2 * k as f32;
        let f = face([leslie([-half[0] + 0.06, y, -half[1] - 0.003]), leslie([half[0] - 0.06, y, -half[1] - 0.003]), leslie([half[0] - 0.06, y + 0.08, -half[1] - 0.003]), leslie([-half[0] + 0.06, y + 0.08, -half[1] - 0.003])], Paint::Lit([40, 26, 14]));
        faces.push(f);
    }
    faces.extend(beam(leslie([-0.25, high + 0.08, 0.0]), leslie([0.25, high + 0.08, 0.0]), 0.08, Paint::Lit([30, 24, 20])));
    out.push(piece(Id::Organ, Era::Always, Moves::Still, faces));
    out
}
