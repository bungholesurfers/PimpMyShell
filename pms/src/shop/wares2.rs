//! More of the goods on the wheel (wares.rs): the factory film, the meter reader's things, the member's card, the emergency pie and the
//! pixel. The tall rat's stands there himself (ph1/tall.rs).

use std::f32::consts::{PI, TAU};

use super::goods::lettered;
use super::wares::{Skin, barrel, ring};
use crate::feed::motion::ease::{chance, hop, lerp, smooth, span};
use crate::feed::pic::{Rgb, mix};
use crate::iss::skate::{ball, face, limb, quad};
use pms_draw::solid::{self, Ctx, Mesh, Side, V3, all, color, cube, one, textured};
use pms_skate::rig::Xf;

const INK: Rgb = [20, 18, 24];
const WHITE: Rgb = [246, 246, 240];

// --- The factory film -----------------------------------------------------------------------------------------------------------------

/// How long he works at one bubble before it's somewhere else, in seconds.
const RUBS: f32 = 1.6;

/// Where the bubble is on its `n`th go: `u` across and `v` up.
fn bubble(n: u32) -> (f32, f32) {
    (0.16 + 0.62 * chance(n, 5), 0.24 + 0.56 * chance(n, 9))
}

/// The set's glass, with the film on it: `secs` in thousandths, and how far its corner's up, likewise.
fn filmed(_: &Ctx, [ms, up]: [i32; 2], u: f32, v: f32, _: V3) -> Rgb {
    let (secs, up) = (ms as f32 / 1000.0, up as f32 / 1000.0);
    // What's on: a sunset, which is what's on every set in a shop.
    let sky = mix([255, 120, 60], [70, 40, 130], (v * 1.3 - 0.35).clamp(0.0, 1.0));
    let sun = ((u - 0.5) * 1.4).hypot(v - 0.46) < 0.17 && (v * 40.0) as i32 % 4 != 0;
    let sea = v < 0.34;
    let shown = if sea { mix([30, 20, 70], [255, 150, 90], if ((v * 60.0 + (u * 9.0).sin()) as i32 % 3) == 0 && (u - 0.5).abs() < 0.24 { 0.7 } else { 0.08 }) } else if sun { [255, 226, 120] } else { sky };
    // The corner that's up shows it as it is.
    if (1.0 - u) * 1.4 + v < up {
        return shown;
    }
    let dull = mix(shown, [196, 200, 206], 0.30);
    let sheen = (1.0 - ((u * 1.4 - (1.0 - v) * 0.7 - 0.30) * 7.0).abs()).max(0.0);
    let mut c = mix(dull, [255; 3], sheen * 0.34);
    // The bubble that won't go: he presses it here, and there it is again.
    let (n, k) = ((secs / RUBS) as u32, (secs / RUBS).fract());
    let pressed = smooth(span(k, 0.55, 0.12));
    for (which, big) in [(n, 1.0 - pressed), (n + 1, pressed)] {
        let (x, y) = bubble(which);
        let r = 0.105 * big;
        let (dx, dy) = ((u - x) * 1.4, v - y);
        let d = dx.hypot(dy);
        if r > 0.01 && d < r {
            let lit = ((dy - dx) / (r * 1.4)).clamp(-1.0, 1.0);
            let rim = smooth((d / r - 0.62) / 0.38);
            c = mix(mix(shown, WHITE, 0.14), if lit > 0.0 { WHITE } else { [30, 26, 44] }, rim * lit.abs() * 0.95);
            if (dx + r * 0.38).hypot(dy - r * 0.38) < r * 0.16 {
                c = WHITE;
            }
        }
    }
    c
}

pub(super) fn film(secs: f32, yours: bool, out: &mut Mesh) {
    // Its corner lifts, thinks about it, and lies down again.
    let into = secs.rem_euclid(5.0);
    let up = if yours { 0.0 } else { 0.42 * smooth(span(into, 2.6, 0.7)) * (1.0 - smooth(span(into, 3.9, 0.35))) };
    let glass = textured(filmed).with([(secs * 1000.0) as i32, (up * 1000.0) as i32]).unlit();
    out.extend(cube([-1.02, 0.22, -0.10], [1.02, 1.74, 0.10], |s| Some(if s == Side::Front { color([26, 24, 30]) } else { color([44, 42, 50]) }), false));
    let (l, r, low, high, z) = (-0.94f32, 0.94f32, 0.31f32, 1.65f32, -0.112f32);
    // Seen from in front, its left is on the right.
    out.extend(cube([l, low, z], [r, high, z + 0.01], one(Side::Front, glass, color(INK)), false));
    out.extend(cube([-0.10, 0.06, -0.05], [0.10, 0.24, 0.06], all(color([40, 38, 46])), false));
    out.extend(cube([-0.52, 0.0, -0.30], [0.52, 0.07, 0.26], all(color([40, 38, 46])), false));
    // The corner itself, turned back on what's still down, with the tab you're to pull it by.
    let (tall, wide) = (high - low, r - l);
    let across = up / 1.4 * wide;
    let rises = up * tall;
    let tab = |a: V3, b: V3, c: V3, n: V3, col: Rgb| quad([a, b, c, c], n, col);
    let foot = [r - across, low, z - 0.012];
    let side = [r, low + rises, z - 0.012];
    if up > 0.01 {
        let tip = [r - across * 0.92, low + rises * 0.92, z - 0.10 - up * 0.35];
        out.push(tab(foot, side, tip, [0.0, 0.2, -1.0], [226, 230, 236]));
        let near = |k: f32, to: V3| -> V3 { std::array::from_fn(|i| lerp(tip[i], to[i], k)) };
        let blue = |p: V3| [p[0], p[1], p[2] - 0.006];
        out.push(tab(blue(tip), blue(near(0.36, foot)), blue(near(0.36, side)), [0.0, 0.2, -1.0], [30, 111, 217]));
    } else {
        out.push(tab([r, low, z - 0.006], [r - 0.22, low, z - 0.006], [r, low + 0.22, z - 0.006], [0.0, 0.0, -1.0], [30, 111, 217]));
    }
}

// --- The meter reader -----------------------------------------------------------------------------------------------------------------

/// His sheet: a column of meters, and what each said, more of them the longer you watch.
fn sheet(_: &Ctx, [secs, _]: [i32; 2], u: f32, v: f32, _: V3) -> Rgb {
    let paper = [250, 246, 226];
    let (x, y) = (u * 44.0, (1.0 - v) * 56.0);
    if y < 7.0 {
        return if (2.0..42.0).contains(&x) && y > 2.0 { [255, 122, 26] } else { paper };
    }
    let row = ((y - 9.0) / 9.0).floor();
    let into = (y - 9.0) - row * 9.0;
    if (0.0..5.0).contains(&row) {
        let n = row as u32;
        if lettered(&format!("{:>3}", (chance(n, 31) * 100.0) as u32), x - 28.0, into - 2.0) && secs > n as i32 * 900 + 600 {
            return [30, 50, 150];
        }
        // What it is, in a hand nobody can read.
        if (4.0..24.0).contains(&x) && (into - 4.2 - (x * (1.1 + chance(n, 7) * 0.9)).sin() * 1.3 * chance(n + (x / 4.0) as u32, 11)).abs() < 0.55 {
            return [70, 66, 76];
        }
        if into > 8.0 {
            return [206, 214, 226];
        }
    }
    paper
}

pub(super) fn reader(secs: f32, out: &mut Mesh) {
    // The board, leaning back, his sheet clipped to it.
    let mut board = Mesh::new();
    board.extend(cube([-0.56, 0.0, -0.03], [0.56, 1.46, 0.03], all(color([150, 96, 52])), false));
    board.extend(cube([-0.49, 0.06, -0.045], [0.49, 1.32, -0.03], one(Side::Front, textured(sheet).with([(secs * 1000.0) as i32, 0]), color(WHITE)), false));
    board.extend(cube([-0.24, 1.26, -0.10], [0.24, 1.42, -0.03], all(color([176, 184, 198])), false));
    limb(([-0.14, 1.42, -0.06], 0.035), ([0.14, 1.42, -0.06], 0.035), 8, [214, 220, 230], &mut board);
    out.extend(solid::place(&board, [1.0; 3], [0.16, 0.24, 0.0], [-0.36, 0.0, 0.10]));
    // His hat, on the floor beside it.
    let mut hat = Mesh::new();
    let dome = |k: usize| { let (s, c) = (k as f32 / 6.0 * PI / 2.0).sin_cos(); [0.05 + s * 0.36, c * 0.42] };
    for k in 0..6 {
        barrel(dome(k), dome(k + 1), 22, Skin::Plain(if k == 1 { [255, 122, 26] } else { WHITE }), &mut hat);
    }
    barrel([0.0, 0.52], [0.05, 0.52], 22, Skin::Plain([214, 216, 220]), &mut hat);
    ring(0.05, 0.40, 0.52, 22, color([236, 236, 232]), &mut hat);
    // The ridge along the top of it.
    for k in 0..8 {
        let at = |k: usize| { let (s, c) = ((k as f32 / 8.0 - 0.5) * 2.2).sin_cos(); ([0.0, 0.05 + c * 0.385, s * 0.44], 0.045) };
        limb(at(k), at(k + 1), 6, [226, 228, 232], &mut hat);
    }
    out.extend(solid::place(&hat, [1.0, 1.0, 1.12], [0.0; 3], [0.66, 0.0, 0.12]));
    // And his torch, which looks at everything in turn.
    let looks = (secs * 0.9).sin() * 0.5;
    let mut torch = Mesh::new();
    limb(([0.0, 0.0, 0.30], 0.075), ([0.0, 0.0, -0.12], 0.075), 10, [250, 204, 30], &mut torch);
    limb(([0.0, 0.0, -0.12], 0.075), ([0.0, 0.0, -0.26], 0.13), 10, INK, &mut torch);
    let mut lit = Mesh::new();
    ball([0.0, 0.0, -0.26], [0.115, 0.115, 0.03], (12, 4), [255, 252, 214], &Xf::at([0.0; 3]), &mut lit);
    torch.extend(lit.into_iter().map(|f| solid::Face { mat: f.mat.unlit(), ..f }));
    out.extend(solid::place(&torch, [1.0; 3], [0.0, looks, 0.0], [0.40, 0.09, -0.62]));
}

// --- The tank's miles -----------------------------------------------------------------------------------------------------------------

/// The card's front: the station's drop, a chip, and the number of the only member there is.
fn member(_: &Ctx, [c, turn]: [i32; 2], u: f32, v: f32, _: V3) -> Rgb {
    let of = [(c >> 16) as u8, (c >> 8) as u8, c as u8];
    let (x, y) = (u * 86.0, (1.0 - v) * 54.0);
    let light = (1.0 - ((u + v * 0.5 - 0.75 - (turn as f32 / 1000.0).sin() * 0.7) * 5.0).abs()).max(0.0);
    let base = mix(mix(of, [60, 34, 8], (1.0 - v) * 0.30), [255; 3], light * 0.55);
    if !(1.6..84.4).contains(&x) || !(1.6..52.4).contains(&y) {
        return [214, 162, 58];
    }
    // The drop, and the ring it goes round in.
    let (dx, dy) = (x - 68.0, y - 17.0);
    let d = dx.hypot(dy);
    if d < 5.2 || (dy < 0.0 && dy > -11.0 && dx.abs() < 4.6 * (1.0 + dy / 11.0)) {
        return mix([255, 255, 255], of, 0.12);
    }
    let orbit = (dx * 0.94 + dy * 0.34).powi(2) / 210.0 + (dy * 0.94 - dx * 0.34).powi(2) / 26.0;
    if (orbit - 1.0).abs() < 0.13 {
        return [120, 70, 14];
    }
    if (7.0..19.0).contains(&x) && (12.0..21.0).contains(&y) {
        return if ((x - 7.0) % 4.0) < 0.5 || ((y - 12.0) % 3.0) < 0.5 { [150, 110, 40] } else { [250, 222, 140] };
    }
    if lettered("0000 0000 0001", (x - 7.0) / 1.12, (y - 32.0) / 1.5) {
        return [70, 40, 8];
    }
    base
}

pub(super) fn miles(turned: i32, out: &mut Mesh) {
    let [r, g, b] = super::tier(super::your_miles().unwrap_or(0)).2;
    let front = textured(member).with([i32::from(r) << 16 | i32::from(g) << 8 | i32::from(b), turned]).unlit();
    let mut card = Mesh::new();
    card.extend(cube([-0.98, -0.62, -0.02], [0.98, 0.62, 0.02], |s| Some(match s { Side::Front => front, Side::Back => color([52, 40, 26]), _ => color([226, 172, 64]) }), false));
    // Its stripe, on the back.
    card.push(quad([[0.98, 0.18, 0.022], [-0.98, 0.18, 0.022], [-0.98, 0.42, 0.022], [0.98, 0.42, 0.022]], [0.0, 0.0, 1.0], INK));
    out.extend(solid::place(&card, [1.0; 3], [0.10, 0.0, 0.10], [0.0, 0.98, 0.0]));
}

// --- The emergency pie ----------------------------------------------------------------------------------------------------------------

/// How big the pie is, and from where to where round it there's none left.
const PIE: f32 = 0.50;
const CUT: (f32, f32) = (0.10, 1.35);

/// The pie stood up in its box, as a meter's: with a slice out of it.
fn pie(out: &mut Mesh) {
    const N: usize = 40;
    let at = |a: f32, r: f32, z: f32| -> V3 { [a.sin() * r, 0.98 + a.cos() * r, z] };
    let (from, to) = (CUT.1, CUT.0 + TAU);
    for i in 0..N {
        let (a, b) = (lerp(from, to, i as f32 / N as f32), lerp(from, to, (i + 1) as f32 / N as f32));
        // Its lid, latticed; its rim, crimped; and its side.
        let lattice: solid::Tex = |_, _, _, _, p| {
            let hole = |v: f32| ((v * 7.0).rem_euclid(1.0) - 0.5).abs() < 0.27;
            let (x, y) = (p[0] + p[1], p[0] - p[1]);
            if hole(x) && hole(y) { [158, 20, 36] } else if hole(x) { [236, 178, 96] } else { [214, 148, 66] }
        };
        out.push(face([at(a, 0.0, -0.20), at(b, 0.0, -0.20), at(b, PIE * 0.84, -0.17), at(a, PIE * 0.84, -0.17)], [0.0, 0.0, -1.0], textured(lattice)));
        let crimp = if i % 2 == 0 { 1.0 } else { 0.96 };
        out.push(quad([at(a, PIE * 0.84, -0.19), at(b, PIE * 0.84, -0.19), at(b, PIE * crimp, -0.15), at(a, PIE * crimp, -0.15)], [a.sin() * 0.3, a.cos() * 0.3, -1.0], if i % 2 == 0 { [206, 134, 58] } else { [186, 114, 46] }));
        out.push(quad([at(a, PIE, -0.15), at(b, PIE, -0.15), at(b, PIE * 0.86, 0.0), at(a, PIE * 0.86, 0.0)], [a.sin(), a.cos(), -0.2], [176, 182, 194]));
    }
    for a in [CUT.1, CUT.0] {
        let n = if a == CUT.1 { [-a.cos(), a.sin(), 0.0] } else { [a.cos(), -a.sin(), 0.0] };
        out.push(quad([at(a, 0.0, -0.20), at(a, PIE * 0.9, -0.17), at(a, PIE * 0.9, 0.0), at(a, 0.0, 0.0)], n, [150, 26, 40]));
    }
}

pub(super) fn emergency(secs: f32, yours: bool, out: &mut Mesh) {
    const RED: Rgb = [206, 24, 30];
    // The box, open at the front.
    out.extend(cube([-0.82, 0.16, 0.0], [0.82, 1.80, 0.10], all(color([120, 12, 18])), false));
    for (lo, hi) in [([-0.82f32, 0.16f32], [-0.70f32, 1.80f32]), ([0.70, 0.16], [0.82, 1.80]), ([-0.70, 0.16], [0.70, 0.30]), ([-0.70, 1.66], [0.70, 1.80])] {
        out.extend(cube([lo[0], lo[1], -0.34], [hi[0], hi[1], 0.0], all(color(RED)), false));
    }
    pie(out);
    // Its glass: a glint, while there is any; and what's left of it round the edges, once it's been an emergency.
    let z = -0.335;
    let glint = |x: f32, wide: f32, out: &mut Mesh| {
        let k = 0.5;
        out.push(quad([[x, 0.34, z], [x + wide, 0.34, z], [x + wide + k, 1.62, z], [x + k, 1.62, z]], [0.0, 0.0, -1.0], [236, 246, 255]));
    };
    if yours {
        for i in 0..14u32 {
            let a = i as f32 / 14.0 * TAU;
            let edge = |a: f32| -> [f32; 2] { let (s, c) = a.sin_cos(); let k = 0.69 / s.abs().max(c.abs()); [s * k, 0.98 + c * k * 0.98] };
            let ([x0, y0], [x1, y1]) = (edge(a), edge(a + TAU / 14.0));
            let (s, c) = (a + PI / 14.0).sin_cos();
            let r = 0.44 + chance(i, 3) * 0.18;
            out.push(quad([[x0, y0, z], [x1, y1, z], [s * r, 0.98 + c * r, z], [s * r, 0.98 + c * r, z]], [0.0, 0.0, -1.0], if i % 2 == 0 { [206, 224, 236] } else { [176, 200, 216] }));
        }
    } else {
        glint(-0.52, 0.035, out);
        glint(-0.42, 0.012, out);
    }
    // The hammer, on its chain, tapping at it to see.
    let into = secs.rem_euclid(3.6);
    let taps = if into > 2.0 { hop(((into - 2.0) / 0.32).fract()) * f32::from(u8::from(into < 2.96)) } else { 0.0 };
    let swing = if yours { 0.0 } else { taps * 0.34 };
    let mut hammer = Mesh::new();
    limb(([0.0, 0.0, 0.0], 0.035), ([0.0, 0.52, 0.0], 0.03), 8, [240, 200, 60], &mut hammer);
    limb(([0.0, 0.52, 0.13], 0.075), ([0.0, 0.52, -0.13], 0.06), 10, [196, 204, 216], &mut hammer);
    out.extend(solid::place(&hammer, [1.0; 3], [-swing, 0.0, 0.0], [1.02, 0.30, -0.30]));
    for i in 0..7 {
        let k = i as f32 / 6.0;
        ball([lerp(0.80, 1.02, k), 0.62 - hop(k) * 0.20 - k * 0.30, -0.28], [0.026; 3], (6, 4), [150, 156, 170], &Xf::at([0.0; 3]), out);
    }
}

// --- The stuck pixel ------------------------------------------------------------------------------------------------------------------

/// One pixel, as big as the wheel will take, with its neighbors, which work.
pub(super) fn pixel(secs: f32, out: &mut Mesh) {
    const SIDE: f32 = 0.56;
    for (ix, iy) in (-1..=1).flat_map(|x| (0..3).map(move |y| (x, y))) {
        let stuck = (ix, iy) == (0, 1);
        let (x, y) = (ix as f32 * (SIDE + 0.06), 0.10 + iy as f32 * (SIDE + 0.06));
        // The rest go through whatever's on; it doesn't.
        let n = (secs * 1.4) as u32;
        let shown: Rgb = [[60, 66, 150], [150, 70, 60], [70, 130, 150], [150, 130, 80]][(chance(n + (ix + 1) as u32 * 7, iy as u32 + 3) * 4.0) as usize % 4];
        let (c, z) = if stuck { ([0, 255, 0], -0.24) } else { (mix(shown, INK, 0.35), -0.10) };
        let front = if stuck { color(c).unlit() } else { color(c) };
        out.extend(cube([x - SIDE / 2.0, y, z], [x + SIDE / 2.0, y + SIDE, 0.12], |s| Some(if s == Side::Front { front } else if stuck { color([0, 150, 10]) } else { color(mix(c, INK, 0.5)) }), false));
    }
}
