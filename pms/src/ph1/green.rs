//! THE GREEN ROOM: a grand hotel nobody's stayed in for forty years, at night, in the rain. Two red leather chairs face each other over a glass of
//! water. In one there's somebody in a long black coat, who never moves; in the other there's Dennis, whose feet don't reach the edge of it.
//! He's offered a red one and a blue one, takes ages, and takes both.
//!
//! It's green in everything: the dark leans green, fur leans yellow, and what's bright is pale mint (`graded`). Only the chairs are warm, so nothing
//! else may be. The thunder's on the kick, far off, and the water rings with it; every so often it comes near, and then the walls aren't there: only
//! columns of signs, falling, as long as the song's eight bands are loud (`falls`), and the walls come down again behind them.
//!
//! What shines is shaded here, for wherever the camera is: leather (`Bit`), pills, water and glass; the renderer has only light and dark. The black
//! tiles of the floor are holes, and what's under them is the room again, upside down and darker.
//!
//! The room's middle is where the table is, its window at the back (+z), him on the left of us and Dennis on the right.

use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::sync::OnceLock;

use pms_draw::light::cubed;
use pms_draw::solid::{Cam, Face, Lamps, Mat, Mesh, Rgb, Sheet, Spot, V3, add, color, cross, dot, lerp as lerp3, mix, mul, norm, shade, sub, turn};

use super::coat;
use super::live::{self, Camera, Cuts, Dot, Shot, lamp, looks, quad, rod, slab};
use super::look::{LOUD, fitted};
use super::place::{BAND, Go, Place};
use crate::feed::motion::ease::{chance, hop, lerp, out, past, rung, smooth, span};
use crate::feed::motion::letters::Set;
use crate::feed::motion::{Stage, faint};
use crate::lang::ph1 as t;
use crate::mice::cast::{Level, Xf, built};
use crate::mice::worn::{Joints, frame, joints};
use crate::mice::{Detail, Grip, Leg, Mouse, Prop, Squeak, rest};

// --- The room, in metres ---------------------------------------------------------------------------------------------------------------------

/// How far its walls are from its middle, to each side, behind and before; and how high it is.
const WIDE: f32 = 3.3;
const BACK: f32 = 2.5;
const TALL: f32 = 3.7;
/// The window: half as wide as it is, its sill, and its top.
const PANE: f32 = 0.92;
const SILL: f32 = 0.86;
const HEAD: f32 = 3.18;
/// Where the chairs are from the middle, how far each is turned to us from facing the other, and how high its seat is.
const APART: f32 = 1.20;
const TURNED: f32 = 0.52;
const SEAT: f32 = 0.50;
/// How big he is.
const HIS: f32 = 1.30;

const OXBLOOD: Rgb = [170, 16, 20];
const ON_RED: Rgb = [255, 196, 176];
const MINT: Rgb = [206, 255, 224];

/// A place that something stands in, turned as it is: its left, and its back.
#[derive(Clone, Copy)]
struct Stands {
    at: V3,
    facing: f32,
}

impl Stands {
    /// Where a point of it is: +x its left, y up, -z before it.
    fn p(&self, p: V3) -> V3 {
        add(self.at, turn(p, [0.0, self.facing, 0.0]))
    }

    fn v(&self, v: V3) -> V3 {
        turn(v, [0.0, self.facing, 0.0])
    }
}

/// His chair, and Dennis's.
fn his() -> Stands {
    Stands { at: [-APART, 0.0, 0.0], facing: -FRAC_PI_2 + TURNED }
}

fn dennis_s() -> Stands {
    Stands { at: [APART, 0.0, 0.0], facing: FRAC_PI_2 - TURNED }
}

// --- What shines -----------------------------------------------------------------------------------------------------------------------------

/// A bit of something that shines: its corners, which way it faces, how it's bent, its own color, what color shines on it, and how much.
#[derive(Clone, Copy)]
struct Bit {
    pts: [V3; 4],
    n: V3,
    bend: [f32; 2],
    c: Rgb,
    on: Rgb,
    much: f32,
}

/// Which way each corner of a sheet faces: toward whoever sees its rows run from left to right, each next one under the last.
fn ways(rows: &[Vec<V3>], round: bool) -> Vec<Vec<V3>> {
    let last = rows.len().saturating_sub(1);
    rows.iter().enumerate().map(|(r, row)| (0..row.len()).map(|i| {
        let n = row.len();
        let (over, under) = (&rows[r.saturating_sub(1)], &rows[(r + 1).min(last)]);
        let across = if round { sub(row[(i + 1) % n], row[(i + n - 1) % n]) } else { sub(row[(i + 1).min(n - 1)], row[i.saturating_sub(1)]) };
        let v = cross(across, sub(under[i.min(under.len() - 1)], over[i.min(over.len() - 1)]));
        if dot(v, v) > 1e-18 { norm(v) } else { [0.0; 3] }
    }).collect()).collect()
}

/// How a facet between four corners that face these ways is bent, and the way it faces itself.
fn bent(p: [V3; 4], n: [V3; 4]) -> (V3, [f32; 2]) {
    let all = add(add(n[0], n[1]), add(n[2], n[3]));
    let along = sub(p[1], p[0]);
    if dot(all, all) < 1e-6 || dot(along, along) < 1e-14 {
        let lies = cross(sub(p[2], p[0]), sub(p[3], p[1]));
        return (if dot(lies, lies) > 1e-18 { norm(lies) } else { [0.0, 1.0, 0.0] }, [0.0; 2]);
    }
    let me = norm(all);
    let t = norm(sub(along, mul(me, dot(along, me))));
    let v = cross(me, t);
    let v = if dot(v, sub(p[3], p[0])) < 0.0 { mul(v, -1.0) } else { v };
    let lean = |a: usize, b: usize, w: V3| { let m = add(n[a], n[b]); dot(m, w) / dot(m, me).max(0.2) };
    (me, [lean(1, 2, t) - lean(0, 3, t), lean(3, 2, v) - lean(0, 1, v)])
}

/// A sheet of something that shines, in rows: what each facet of it is, `of` says (its color, what shines on it, and how much).
fn sheet(to: &mut Vec<Bit>, rows: &[Vec<V3>], round: bool, of: impl Fn(usize, usize) -> (Rgb, Rgb, f32)) {
    let w = ways(rows, round);
    for r in 0..rows.len().saturating_sub(1) {
        let n = rows[r].len().min(rows[r + 1].len());
        for i in 0..if round { n } else { n.saturating_sub(1) } {
            let j = (i + 1) % n;
            let pts = [rows[r][i], rows[r][j], rows[r + 1][j], rows[r + 1][i]];
            let (n, bend) = bent(pts, [w[r][i], w[r][j], w[r + 1][j], w[r + 1][i]]);
            let (c, on, much) = of(r, i);
            to.push(Bit { pts, n, bend, c, on, much });
        }
    }
}

/// Something round about a line from `at` along `way`: rings, each so far along and so wide, `n` round.
fn lathe(to: &mut Vec<Bit>, at: V3, way: V3, rings: &[(f32, f32)], n: usize, of: impl Fn(usize) -> (Rgb, Rgb, f32)) {
    let f = frame(at, mul(way, -1.0), if way[1].abs() > 0.9 { [0.0, 0.0, 1.0] } else { [0.0, 1.0, 0.0] }, 1.0);
    // From its far end to its near one, so that it faces out.
    let rows: Vec<Vec<V3>> = rings.iter().rev().map(|(along, wide)| (0..n).map(|i| { let (s, c) = (i as f32 / n as f32 * TAU).sin_cos(); f.p([wide.max(1e-4) * s, wide.max(1e-4) * c, *along]) }).collect()).collect();
    let last = rings.len().saturating_sub(2);
    sheet(to, &rows, true, |r, _| of(last - r.min(last)));
}

/// What a camera has in its picture: how far across and up it sees, for each meter ahead.
struct Sight {
    cam: Cam,
    across: f32,
    up: f32,
}

impl Sight {
    fn of(cam: &Cam, s: &Stage) -> Sight {
        let cam = cam.sized(s.w, s.h);
        let (.., far) = cam.basis();
        Sight { cam, across: s.w as f32 / 2.0 / far, up: s.h as f32 / 2.0 / far }
    }

    /// Whether anything within `r` of `p` can be in it.
    fn has(&self, p: V3, r: f32) -> bool {
        let [x, y, z] = self.cam.to(p);
        z > -r && x.abs() < self.across * z.max(0.0) + r * (1.0 + self.across) && y.abs() < self.up * z.max(0.0) + r * (1.0 + self.up)
    }
}

/// `bits` for a camera at `eye`, each with what's on it of the lamps there are (where each is, and how strong): lit, as the place is. One that a
/// light ends on is cut in as many as it takes for that to be round. What `sight` hasn't got in it is left out.
fn shone(to: &mut Mesh, bits: &[Bit], eye: V3, from: &[(V3, f32)], dim: f32, fine: bool, sight: Option<&Sight>) {
    for b in bits {
        let mid = mul(add(b.pts[0], b.pts[2]), 0.5);
        if let Some(s) = sight && !s.has(mid, 0.5 * (live::length(sub(b.pts[0], b.pts[2])) + live::length(sub(b.pts[1], b.pts[3])))) {
            continue;
        }
        let way = sub(eye, mid);
        let far2 = dot(way, way);
        if dot(way, b.n) < -0.25 * far2.sqrt() {
            continue;
        }
        let e = norm(way);
        let c = if dim < 1.0 { shade(b.c, dim) } else { b.c };
        let on = if dim < 1.0 { shade(b.on, dim) } else { b.on };
        let shines = |p: V3, n: V3| {
            let mut k = 0.0f32;
            for (at, strong) in from {
                let h = dot(n, norm(add(norm(sub(*at, p)), e))).max(0.0);
                let h2 = h * h;
                let h8 = h2 * h2 * h2 * h2;
                k += strong * (0.42 * h8 * h8 * h8 * h2 + 0.20 * h8);
            }
            ((k + 0.10 * (1.0 - dot(e, n).max(0.0)).powi(4)) * b.much).min(1.0)
        };
        if b.much <= 0.0 {
            to.push(Face { pts: b.pts, n: b.n, mat: color(c).bent(b.bend), obj: b.pts, id: 0 });
            continue;
        }
        let k = shines(mid, b.n);
        let across = sub(b.pts[1], b.pts[0]);
        let mut cut = None;
        // Only where the light changes across it, and where it's big enough for that to be seen: over a hundredth of how far off it is.
        if fine && k > 0.04 && dot(across, across) > far2 * 0.00011 && (b.bend[0].abs() + b.bend[1].abs()) > 0.05 {
            let t = norm(sub(across, mul(b.n, dot(across, b.n))));
            let v = cross(b.n, t);
            let v = if dot(v, sub(b.pts[3], b.pts[0])) < 0.0 { mul(v, -1.0) } else { v };
            let ends = [(-0.4, -0.4), (0.4, 0.4), (0.4, -0.4), (-0.4, 0.4)].map(|(x, y)| shines(mid, norm(add(b.n, add(mul(t, x * b.bend[0]), mul(v, y * b.bend[1]))))));
            let (lo, hi) = ends.iter().fold((f32::MAX, f32::MIN), |m, k| (m.0.min(*k), m.1.max(*k)));
            if hi - lo > 0.11 {
                cut = Some((t, v));
            }
        }
        if let Some((t, v)) = cut {
            const N: usize = 2;
            let at = |i: usize, j: usize| { let (x, y) = (i as f32 / N as f32, j as f32 / N as f32); lerp3(lerp3(b.pts[0], b.pts[1], x), lerp3(b.pts[3], b.pts[2], x), y) };
            for j in 0..N {
                for i in 0..N {
                    let (x, y) = ((i as f32 + 0.5) / N as f32 - 0.5, (j as f32 + 0.5) / N as f32 - 0.5);
                    let n = norm(add(b.n, add(mul(t, x * b.bend[0]), mul(v, y * b.bend[1]))));
                    let pts = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
                    to.push(Face { pts, n, mat: color(mix(c, on, shines(mid, n))).bent(b.bend.map(|b| b / N as f32)), obj: pts, id: 0 });
                }
            }
        } else {
            to.push(Face { pts: b.pts, n: b.n, mat: color(mix(c, on, k)).bent(b.bend), obj: b.pts, id: 0 });
        }
    }
}

/// A color in the light that's at `p`, as a face that faces `n` has it: for what's in a mirror, which isn't lit where it's drawn.
fn lit_at(c: Rgb, p: V3, n: V3, around: &[[f32; 3]; 6], lamps: &Lamps) -> Rgb {
    let (a, l) = (cubed(around, n), lamps.light(p, n, (1 << lamps.n) - 1));
    std::array::from_fn(|i| (f32::from(c[i]) * (a[i] + l[i])).clamp(0.0, 255.0) as u8)
}

// --- The chairs ------------------------------------------------------------------------------------------------------------------------------

/// Deep buttoning: how wide each cushion is, and how tall.
const CUSHION: (f32, f32) = (0.228, 0.300);

/// A wing chair in red leather, deep buttoned, as it is when it stands at the middle of the room facing us: `fine`, for how close it's seen (0, on a
/// set; 1, from over there, and 2, from in front of it; and 3, in a mirror the size of a coin).
fn wing_chair(fine: usize) -> Vec<Bit> {
    let mut all = Vec::with_capacity(4096);
    let red = |k: f32| (shade(OXBLOOD, k), ON_RED, 0.95f32);
    let far = fine == 0;
    // Its back and its wings: `u` is how far round, -1 the front edge of one wing, over the back, to 1, the other's.
    let across = match fine { 0 => 14, 1 => 36, 2 => 66, _ => 20 };
    let tiny = fine == 3;
    let (lo, hi) = (SEAT - 0.06, 2.06f32);
    // How far the wings come forward, by the height, and how high the back is, by how far across.
    let wing = |y: f32| 0.045 + 0.40 * smooth(span(y, 0.66, 0.34)) * (1.0 - 0.75 * smooth(span(y, 1.62, 0.46)));
    let crest = |x: f32| hi - 0.10 * (x.abs() / 0.46).min(1.0).powi(2);
    let leans = |y: f32| 0.30 + 0.15 * (y - lo) / (hi - lo);
    let inner = |u: f32, k: f32, off: f32| -> V3 {
        // Along the row: the wing, its corner, half the back; and the same on the other side.
        let (side, w) = (u.signum(), u.abs());
        let half = 0.47f32;
        let y = lerp(lo, crest(w.min(0.62) / 0.62 * half), k);
        let (x, z, nx, nz) = if w < 0.58 {
            (w / 0.58 * (half - 0.09), 0.0, 0.0, -1.0)
        } else if w < 0.72 {
            let (s, c) = ((w - 0.58) / 0.14 * FRAC_PI_2 * 0.88).sin_cos();
            (half - 0.09 + 0.09 * s, -0.09 * (1.0 - c), -s, -c)
        } else {
            let k = (w - 0.72) / 0.28;
            (half + 0.012 + 0.035 * k, -0.082 - k * wing(y), -0.985, -0.17)
        };
        [side * (x + nx * off), y, leans(y) + z + nz * off]
    };
    // A cushion at a time, each with its corners at four buttons: puffed out in its middle, and into a pleat at its edges.
    let (wide, tall) = CUSHION;
    let cells = match fine { 0 => 1, 1 => 5, 2 => 8, _ => 2 };
    let on = |x: f32, y: f32| ((x / 0.80).clamp(-1.0, 1.0), ((y - lo) / (hi - lo)).clamp(0.0, 1.0));
    let (n, m) = ((1.60 / wide) as i32 + 2, (hi / tall) as i32 + 1);
    for i in -n..=n {
        for j in 0..=2 * m {
            // Every other one: they're lozenges.
            if (i + j) & 1 != 0 {
                continue;
            }
            let (cx, cy) = (i as f32 * wide / 2.0, j as f32 * tall / 2.0);
            if (cx.abs() - wide / 2.0) > 0.80 || cy + tall / 2.0 < lo || cy - tall / 2.0 > hi {
                continue;
            }
            let (_, k) = on(cx, cy);
            let low = 0.55 + 0.45 * smooth(span(k, 0.0, 0.35));
            let puff = |a: f32, b: f32| ((a * PI).sin() * (b * PI).sin()).max(0.0).powf(0.46);
            let rows: Vec<Vec<V3>> = (0..=cells).map(|r| (0..=cells).map(|c| {
                let (a, b) = (c as f32 / cells as f32, r as f32 / cells as f32);
                let (x, y) = (cx + (a - b) * wide / 2.0, cy - (a + b - 1.0) * tall / 2.0);
                let (u, k) = on(x, y);
                let edge = (1.0 - span(u.abs(), 0.94, 0.06)) * (1.0 - span(k, 0.96, 0.04));
                // A button pulls it in the more.
                let near = (1.0 - (a.min(1.0 - a)).hypot(b.min(1.0 - b)) / 0.16).clamp(0.0, 1.0);
                inner(u, k, if far { 0.02 } else { (0.052 * puff(a, b) - 0.010 * near) * edge + 0.004 })
            }).collect()).collect();
            sheet(&mut all, &rows, false, |r, c| {
                let full = puff((c as f32 + 0.5) / cells as f32, (r as f32 + 0.5) / cells as f32);
                (shade(OXBLOOD, if far { 0.8 } else { (0.16 + 0.88 * full.powf(1.5)) * low }), ON_RED, if far { 0.6 } else { 0.2 + 0.8 * full })
            });
            // The button at its foot.
            let (u, k) = on(cx, cy - tall / 2.0);
            if !far && !tiny && cy - tall / 2.0 > lo && u.abs() < 0.93 && k < 0.95 && k > 0.02 && cx.abs() < 0.80 {
                let (o, a, b) = (inner(u, k, 0.004), inner((u + 0.01).min(1.0), k, 0.004), inner(u, k + 0.01, 0.004));
                let front = cross(sub(b, o), sub(a, o));
                let f = frame(o, front, [0.0, 1.0, 0.0], 0.0125);
                let ring = |r: f32, z: f32| -> Vec<V3> { (0..8).map(|i| { let (s, c) = (i as f32 / 8.0 * TAU).sin_cos(); f.p([r * s, r * c, z]) }).collect() };
                sheet(&mut all, &[ring(0.01, -0.95), ring(0.62, -0.72), ring(1.0, 0.1)], true, |_, _| (shade(OXBLOOD, 0.95), ON_RED, 1.0));
            }
        }
    }
    // Its outside: the same row further out, seen from behind it; duller, and dark, as what's never seen gets no polish.
    let outer: Vec<Vec<V3>> = (0..=6).map(|r| (0..=across / 2).map(|i| inner(1.0 - i as f32 / (across / 2) as f32 * 2.0, 1.0 - r as f32 / 6.0, -0.075)).collect()).collect();
    sheet(&mut all, &outer, false, |_, _| (shade(OXBLOOD, 0.40), ON_RED, 0.30));
    // The roll along its edge: up the front of one wing, over the top, and down the other.
    let rim: Vec<V3> = {
        let n = if far || tiny { 5 } else { 14 };
        let mut run: Vec<V3> = (0..=n).map(|i| inner(-1.0, i as f32 / n as f32, -0.036)).collect();
        run.extend((1..n * 2).map(|i| inner(i as f32 / n as f32 - 1.0, 1.0, -0.036)));
        run.extend((0..=n).map(|i| inner(1.0, 1.0 - i as f32 / n as f32, -0.036)));
        run
    };
    tube(&mut all, &rim, |_| 0.043, if far || tiny { 5 } else { 10 }, |_| red(0.92));
    // The arms: a panel in, a panel out, and a roll along the top of each that ends in a scroll.
    let n = if far || tiny { 8 } else { 18 };
    for side in [1.0f32, -1.0] {
        let top = SEAT + 0.27;
        let roll = [side * 0.555, top, 0.0];
        let ring = |r: f32, z: f32| -> Vec<V3> { (0..n).map(|i| { let (s, c) = (i as f32 / n as f32 * TAU).sin_cos(); [roll[0] + r * s, roll[1] + r * c, z] }).collect() };
        let rows = [(0.0f32, -0.500f32), (0.022, -0.500), (0.030, -0.512), (0.070, -0.512), (0.082, -0.505), (0.092, -0.488), (0.096, -0.45), (0.092, -0.20), (0.090, 0.10), (0.088, 0.34)].map(|(r, z)| ring(r.max(1e-4), z)).to_vec();
        sheet(&mut all, &rows, true, |r, _| if r == 1 { (shade(OXBLOOD, 0.35), ON_RED, 0.3) } else { red(1.0) });
        for (x, out) in [(side * 0.470, -side), (side * 0.640, side)] {
            let z = |i: usize| -0.485 + 0.80 * i as f32 / 6.0;
            let i_of = |i: usize| if out > 0.0 { i } else { 6 - i };
            let rows: Vec<Vec<V3>> = [top - 0.02, SEAT + 0.10, SEAT - 0.04, 0.20].iter().map(|y| (0..=6).map(|i| [x + out * 0.012 * (i as f32 / 6.0 * PI).sin(), *y, z(i_of(i))]).collect()).collect();
            sheet(&mut all, &rows, false, |r, _| red(if out * side < 0.0 { [0.62, 0.40, 0.3][r.min(2)] } else { [0.82, 0.75, 0.62][r.min(2)] }));
        }
        // Its front, under the scroll.
        let rows: Vec<Vec<V3>> = [top - 0.03, SEAT - 0.06, 0.20].iter().map(|y| (0..=3).map(|i| [side * 0.555 + (i as f32 / 3.0 - 0.5) * 0.175, *y, -0.492 - 0.012 * (i as f32 / 3.0 * PI).sin()]).collect()).collect();
        sheet(&mut all, &rows, false, |_, _| red(0.86));
        if !far && !tiny {
            // Brass nails: round the scroll, and down.
            for i in 0..16 {
                let (s, c) = (i as f32 / 16.0 * TAU).sin_cos();
                nail(&mut all, [roll[0] + 0.078 * s, roll[1] + 0.078 * c, -0.512]);
            }
            for i in 0..9 {
                nail(&mut all, [side * 0.482, 0.62 - i as f32 * 0.046, -0.498]);
                nail(&mut all, [side * 0.628, 0.62 - i as f32 * 0.046, -0.498]);
            }
        }
    }
    // The seat: a cushion as wide as there's room for, soft on top and round over its front edge; what it's on, and the feet.
    let (across, deep) = if far || tiny { (5, 5) } else { (20, 18) };
    let rows: Vec<Vec<V3>> = (0..=deep).map(|r| (0..=across).map(|i| {
        let (u, k) = (i as f32 / across as f32 * 2.0 - 1.0, r as f32 / deep as f32);
        let soft = 0.045 * (1.0 - u.powi(4)) * (1.0 - (2.0 * k.min(0.7) / 0.7 - 1.0).powi(4)) - 0.035 * u.abs().powi(6);
        // Back to front, and then down over the edge.
        if k < 0.7 { [u * 0.465, SEAT - 0.030 + soft, 0.34 - 0.80 * k / 0.7] } else { let (s, c) = ((k - 0.7) / 0.3 * PI * 0.72).sin_cos(); [u * (0.465 - 0.01 * (1.0 - c)), SEAT - 0.105 + 0.075 * c - 0.035 * u.abs().powi(6), -0.46 - 0.062 * s] }
    }).collect()).collect();
    sheet(&mut all, &rows, false, |r, i| { let (u, k) = ((i as f32 + 0.5) / across as f32 * 2.0 - 1.0, (r as f32 + 0.5) / deep as f32); red(0.45 + 0.55 * smooth(span(k, 0.05, 0.6)) * (1.0 - 0.3 * u.abs().powi(3))) });
    let rows: Vec<Vec<V3>> = [SEAT - 0.10, SEAT - 0.20, 0.20].iter().enumerate().map(|(r, y)| (0..=8).map(|i| [(i as f32 / 4.0 - 1.0) * 0.475, *y, -0.470 - if r == 1 { 0.018 } else { 0.0 }]).collect()).collect();
    sheet(&mut all, &rows, false, |r, _| red([0.42, 0.72][r.min(1)]));
    // Under it at the back, and its feet: turned wood.
    let behind: Vec<Vec<V3>> = [SEAT + 0.10, 0.20].iter().map(|y| (0..=4).map(|i| [0.60 - 0.30 * i as f32, *y, 0.40]).collect()).collect();
    sheet(&mut all, &behind, false, |_, _| red(0.5));
    for (x, z) in [(0.53f32, -0.42f32), (-0.53, -0.42), (0.50, 0.34), (-0.50, 0.34)] {
        lathe(&mut all, [x, 0.0, z], [0.0, 1.0, 0.0], &[(0.0, 0.022), (0.02, 0.034), (0.05, 0.030), (0.08, 0.024), (0.13, 0.044), (0.18, 0.052), (0.21, 0.052)], if far { 5 } else { 10 }, |_| ([44, 26, 18], [210, 230, 200], 0.6));
    }
    all
}

/// A brass nail's head, before a chair.
fn nail(to: &mut Vec<Bit>, at: V3) {
    let r = 0.0078f32;
    let p = |x: f32, y: f32, z: f32| add(at, [x * r, y * r, z * r]);
    for (a, b) in [((-1.0f32, 0.0f32), (0.0f32, 1.0f32)), ((0.0, 1.0), (1.0, 0.0)), ((1.0, 0.0), (0.0, -1.0)), ((0.0, -1.0), (-1.0, 0.0))] {
        let n = norm([(a.0 + b.0) * 0.6, (a.1 + b.1) * 0.6, -1.0]);
        to.push(Bit { pts: [p(a.0, a.1, 0.0), p(b.0, b.1, 0.0), p(0.0, 0.0, -0.8), p(0.0, 0.0, -0.8)], n, bend: [0.5, 0.5], c: [150, 112, 48], on: [255, 244, 190], much: 1.0 });
    }
}

/// A tube along `run`, as thick at each point as `wide` says, `n` round.
fn tube(to: &mut Vec<Bit>, run: &[V3], wide: impl Fn(usize) -> f32, n: usize, of: impl Fn(usize) -> (Rgb, Rgb, f32)) {
    let last = run.len().saturating_sub(1);
    let mut side: V3 = [0.0, 0.0, 1.0];
    let rows: Vec<Vec<V3>> = run.iter().enumerate().map(|(k, p)| {
        let long = sub(run[(k + 1).min(last)], run[k.saturating_sub(1)]);
        let d = if dot(long, long) > 1e-14 { norm(long) } else { [0.0, 1.0, 0.0] };
        let s = sub(side, mul(d, dot(side, d)));
        side = if dot(s, s) > 1e-6 { norm(s) } else { norm(cross(d, [0.9, 0.3, 0.1])) };
        let t = cross(d, side);
        (0..n).map(|i| { let (s, c) = (i as f32 / n as f32 * TAU).sin_cos(); add(*p, mul(add(mul(side, c), mul(t, s)), wide(k).max(1e-4))) }).collect()
    }).collect();
    sheet(to, &rows, true, |r, _| of(r));
}

/// Where somebody stands who's as `bits` has it at the middle of the room.
fn stood(bits: &[Bit], s: &Stands) -> Vec<Bit> {
    bits.iter().map(|b| Bit { pts: b.pts.map(|p| s.p(p)), n: s.v(b.n), ..*b }).collect()
}

/// The room again, under its floor.
fn under(bits: &[Bit]) -> Vec<Bit> {
    let down = |p: V3| [p[0], -p[1], p[2]];
    bits.iter().map(|b| Bit { pts: b.pts.map(down), n: down(b.n), ..*b }).collect()
}

// --- Paws and pills --------------------------------------------------------------------------------------------------------------------------

/// A paw of his held out flat, on that side of him (0, his left): the space it's in, its fingers toward -z and its palm up, `big` times
/// as big as his are, and tipped forward as far as `tip`.
fn palm(j: &Joints, side: usize, big: f32, tip: f32) -> Xf {
    let [_, elbow, wrist] = j.arms[side];
    let fore = norm(sub(wrist, elbow));
    let ahead = norm([fore[0], fore[1] * 0.35, fore[2]]);
    // Tipped forward, for whoever's to choose to see.
    let ahead = norm(add(ahead, [0.0, -tip, 0.0]));
    frame(add(add(wrist, mul(fore, 0.040 * j.s * big)), [0.0, 0.014 * j.s * big, 0.0]), ahead, [0.0, 1.0, 0.0], j.s * big)
}

/// How high the hollow of a paw is, so far across it from its middle and so far along.
fn hollow(x: f32, z: f32) -> f32 {
    0.0325 + 0.0085 * (x / 0.0594).hypot(z / 0.0558).min(1.15).powi(3)
}

/// An open paw, as he holds it out: palm up, a little hollow, four short fingers and a thumb, with its pads. `thumb` is the side
/// its thumb's on, and `open`, how far it's open: shut, the fingers are over what's in it.
fn paw(to: &mut Vec<Bit>, x: &Xf, thumb: f32, open: f32, fine: bool) {
    const SKIN: Rgb = [206, 188, 166];
    const PALM: Rgb = [206, 150, 132];
    const PAD: Rgb = [196, 92, 90];
    let shine = |c: Rgb, k: f32| (c, [255, 250, 240], k);
    let (n, m) = if fine { (26, 7) } else { (12, 4) };
    // Its palm, from the middle of the hollow out over the rim and round under it.
    let at = |a: f32, r: f32, y: f32| { let (s, c) = a.sin_cos(); x.p([0.066 * s * r, y, -(0.062 * c * r)]) };
    let mut rows: Vec<Vec<V3>> = (0..=m).map(|r| { let k = (r as f32 / m as f32).max(0.004) * 0.94; (0..n).map(|i| { let a = -(i as f32) / n as f32 * TAU; at(a, k, hollow(0.066 * a.sin() * k, 0.062 * a.cos() * k)) }).collect() }).collect();
    for (r, y) in [(1.00f32, 0.0385f32), (1.045, 0.030), (1.03, 0.014), (0.92, -0.010), (0.66, -0.028), (0.35, -0.036), (0.004, -0.038)] {
        rows.push((0..n).map(|i| at(-(i as f32) / n as f32 * TAU, r, y)).collect());
    }
    rows.reverse();
    // From the outside in, it's pinker.
    sheet(to, &rows, true, |r, _| shine(mix(SKIN, PALM, smooth(span(r as f32, 7.0, m as f32 * 0.5))), 0.28));
    // Four fingers, their ends curled up a little, a pad on each; and the thumb. Each comes out of the palm as thick as it is.
    let finger = |to: &mut Vec<Bit>, from: V3, by: V3, end: V3, thick: f32| {
        let steps = if fine { 10 } else { 3 };
        let mid = |k: f32| lerp3(lerp3(from, by, k), lerp3(by, end, k), k);
        let run: Vec<V3> = (0..=steps).map(|i| x.p(mid(1.0 - (1.0 - i as f32 / steps as f32).powf(1.5)))).collect();
        let s = dot([x.m[0][0], x.m[1][0], x.m[2][0]], [x.m[0][0], x.m[1][0], x.m[2][0]]).sqrt();
        tube(to, &run, |i| { let k = 1.0 - (1.0 - i as f32 / steps as f32).powf(1.5); thick * s * if k > 0.72 { (1.0 - ((k - 0.72) / 0.28).powi(2)).max(0.0).sqrt() * 1.04 } else { 0.92 + 0.166 * k } }, if fine { 12 } else { 6 }, |_| shine(SKIN, 0.34));
        if fine {
            // The pad's on the side that's up, near its end, and only just out of it.
            let (p, q) = (mid(0.58), mid(0.94));
            let along = norm(sub(q, p));
            let across = norm(cross(along, [0.0, 1.0, 0.0]));
            let up = norm(cross(across, along));
            let up = if up[1] < 0.0 { mul(up, -1.0) } else { up };
            let c = add(lerp3(p, q, 0.45), mul(up, thick * 0.62));
            ball(to, |v| x.p(add(c, add(mul(across, v[0] * thick * 0.66), add(mul(up, v[1] * thick * 0.48), mul(along, -v[2] * thick * 0.92))))), 9, |_| shine(PAD, 0.60));
        }
    };
    for (i, (px, long)) in [(-0.0480f32, 0.056f32), (-0.0162, 0.071), (0.0162, 0.070), (0.0480, 0.054)].into_iter().enumerate() {
        let out = px * 1.24;
        let z = -0.044 + 0.018 * (px / 0.048).powi(2);
        let curl = 0.012 + 0.004 * chance(3, i as u32);
        let from = [px * 0.96, 0.0225, z];
        finger(to, from, lerp3([px * 1.02, 0.084, z - 0.046], [out, 0.0245, z - long * 0.75], open), lerp3([px * 0.90, 0.086, z + 0.052], [out * 1.04, 0.0245 + curl, z - long], open), 0.0170);
    }
    finger(to, [thumb * 0.046, 0.0200, 0.010], lerp3([thumb * 0.086, 0.070, 0.0], [thumb * 0.092, 0.0225, -0.006], open), lerp3([thumb * 0.020, 0.098, -0.014], [thumb * 0.103, 0.0400, -0.036], open), 0.0185);
    if fine {
        // Its heel's pad, and three before that, that the pill lies among.
        for (px, pz, rx, rz) in [(0.0f32, 0.035f32, 0.034f32, 0.0145f32), (-0.034, -0.026, 0.0165, 0.013), (0.034, -0.026, 0.0165, 0.013), (0.0, -0.038, 0.0170, 0.0115)] {
            ball(to, |v| x.p([px + v[0] * rx, hollow(px, pz) + 0.0005 + v[1] * 0.0062, pz + v[2] * rz]), 11, |_| shine(PAD, 0.50));
        }
    }
}

/// A ball, put where `at` says each point of one 1 across from its middle goes.
fn ball(to: &mut Vec<Bit>, at: impl Fn(V3) -> V3, n: usize, of: impl Fn(usize) -> (Rgb, Rgb, f32)) {
    let m = (n / 2).max(3);
    let rows: Vec<Vec<V3>> = (0..=m).map(|r| { let (s, c) = ((r as f32 / m as f32 * PI).clamp(0.01, PI - 0.01)).sin_cos(); (0..n).map(|i| { let (a, b) = (i as f32 / n as f32 * TAU).sin_cos(); at([s * a, c, -s * b]) }).collect() }).collect();
    sheet(to, &rows, true, |r, _| of(r));
}

/// Something light goes into and comes out of: its deep color, and what it is where the light comes through.
#[derive(Clone, Copy)]
struct Gel {
    deep: Rgb,
    through: Rgb,
}

const RED: Gel = Gel { deep: [140, 0, 10], through: [255, 70, 48] };
const BLUE: Gel = Gel { deep: [6, 26, 132], through: [64, 164, 255] };
const HALF: f32 = 0.0215;
const LONG: f32 = 0.030;

/// A pill, a capsule in two halves, its middle at `at`, lying along `way`, `s` times as big as it is: lit from `light`, for `eye`.
#[allow(clippy::too_many_arguments)]
fn pill(out: &mut Mesh, at: V3, way: V3, s: f32, gel: Gel, light: V3, eye: V3, flash: f32, n: usize) {
    let f = frame(at, way, if way[1].abs() > 0.9 { [0.0, 0.0, 1.0] } else { [0.0, 1.0, 0.0] }, s);
    // Its outline: round, straight to the seam, where one half goes over the other, and round again.
    let cap = (n / 4).max(3);
    let mut rings: Vec<(f32, f32)> = (0..=cap).map(|i| { let (sn, c) = (i as f32 / cap as f32 * FRAC_PI_2).sin_cos(); (-LONG - HALF * c, HALF * sn) }).collect();
    rings.extend([(-0.012, HALF), (0.0, HALF), (0.0008, HALF * 1.065), (0.004, HALF * 1.075), (0.016, HALF * 1.07)]);
    rings.extend((0..=cap).rev().map(|i| { let (sn, c) = (i as f32 / cap as f32 * FRAC_PI_2).sin_cos(); (LONG + HALF * 1.07 * c, HALF * 1.07 * sn) }));
    let rows: Vec<Vec<V3>> = rings.iter().map(|(z, r)| (0..n).map(|i| { let (sn, c) = (i as f32 / n as f32 * TAU).sin_cos(); f.p([r.max(1e-5) * sn, r.max(1e-5) * c, *z]) }).collect()).collect();
    let w = ways(&rows, true);
    let (l, e) = (norm(sub(light, at)), norm(sub(eye, at)));
    let h = norm(add(l, e));
    let rim = norm([-l[0], l[1] * 0.4, -l[2]]);
    for r in 0..rows.len() - 1 {
        for i in 0..n {
            let j = (i + 1) % n;
            let pts = [rows[r][i], rows[r][j], rows[r + 1][j], rows[r + 1][i]];
            let own = add(add(w[r][i], w[r][j]), add(w[r + 1][j], w[r + 1][i]));
            if dot(own, own) < 1e-6 {
                continue;
            }
            // Its rows run away from us: turned to face out.
            let mid = mul(add(pts[0], pts[2]), 0.5);
            let on_axis = add(at, mul(norm(way), dot(sub(mid, at), norm(way))));
            let face = norm(own);
            let face = if dot(face, sub(mid, on_axis)) + dot(face, sub(on_axis, at)) < 0.0 { mul(face, -1.0) } else { face };
            let sees = dot(face, e);
            if sees < -0.1 {
                continue;
            }
            // Light goes in where it faces the lamp and gathers on the other side of it.
            let gathers = (0.5 - 0.5 * dot(face, l)).powf(1.6);
            let glow = 0.16 + 0.80 * gathers * (0.35 + 0.65 * sees.max(0.0)) + 0.16 * (1.0 - sees.max(0.0)).powi(2) + 0.25 * flash;
            let c = mix(gel.deep, gel.through, glow);
            // Round it the light's narrow, and along it it's long: a lamp with a shade.
            let axis = norm(way);
            let across = |v: V3| { let v = sub(v, mul(axis, dot(v, axis))); if dot(v, v) > 1e-6 { norm(v) } else { v } };
            let spec = 0.95 * smooth(span(dot(across(face), across(h)), 0.965, 0.022)) * smooth(span(dot(face, h), 0.70, 0.10)) + 0.42 * smooth(span(dot(across(face), across(norm(add(rim, e)))), 0.955, 0.03)) * smooth(span(dot(face, e), 0.05, 0.2));
            let c = mix(c, [255, 252, 246], spec.min(1.0));
            // The seam's a dark line.
            let c = if r == cap + 2 { shade(c, 0.45) } else { c };
            out.push(Face { pts, n: face, mat: color(c).unlit(), obj: pts, id: 0 });
        }
    }
}

/// What a pill in a paw does to the paw: a shadow away from the light, and in the middle of it the light that's come through.
fn under_pill(out: &mut Mesh, x: &Xf, way: (f32, f32), light: V3, at: V3, gel: Gel) {
    let l = norm(sub(light, at));
    let side = (dot([x.m[0][0], x.m[1][0], x.m[2][0]], l), dot([x.m[0][2], x.m[1][2], x.m[2][2]], l));
    let off = (-side.0 * 0.016, -side.1 * 0.016);
    for (k, (c, wide, lift)) in [([150, 84, 72], 1.42f32, 0.0008f32), ([96, 44, 40], 1.16, 0.0013), (mix(gel.deep, gel.through, 0.75), 0.52, 0.0018)].into_iter().enumerate() {
        let n = 20;
        let away = if k == 2 { 1.35 } else { 0.7 };
        let p = |i: usize| {
            let (s, c) = (i as f32 / n as f32 * TAU).sin_cos();
            // As long as the pill, along it.
            let (a, b) = (s * (LONG + HALF) * wide.min(1.25), c * HALF * wide);
            let (px, pz) = (a * way.0 - b * way.1 + off.0 * away, a * way.1 + b * way.0 + off.1 * away);
            x.p([px, hollow(px, pz) + lift, pz])
        };
        let mid = x.p([off.0 * away, hollow(off.0, off.1) + lift, off.1 * away]);
        for i in (0..n).step_by(2) {
            let pts = [mid, p(i), p(i + 1), p((i + 2) % n)];
            let n = [x.m[0][1], x.m[1][1], x.m[2][1]];
            out.push(Face { pts, n: norm(n), mat: if k == 2 { color(c).unlit() } else { color(c) }, obj: pts, id: 0 });
        }
    }
}

// --- The room --------------------------------------------------------------------------------------------------------------------------------

/// What's painted on the walls: the sheet's size, and the back wall on it, a wall at the side, and the ceiling.
const SHEET: (usize, usize) = (1024, 1024);
const ON_BACK: [u16; 4] = [0, 0, 1024, 574];
const ON_SIDE: [u16; 4] = [0, 576, 640, 446];
const ON_CEILING: [u16; 4] = [642, 576, 382, 446];
/// How high the panelling is, and how deep the room is before its middle.
const DADO: f32 = 1.12;
const FRONT: f32 = 3.0;

/// Uneven, and the same every time: 0 to 1, about one hill to each whole number.
fn rough(x: f32, y: f32, who: u32) -> f32 {
    let (ix, iy) = (x.floor(), y.floor());
    let (fx, fy) = (smooth(x - ix), smooth(y - iy));
    let n = |a: i32, b: i32| {
        let mut h = (a as u32).wrapping_mul(0x9E37_79B1) ^ (b as u32).wrapping_mul(0x85EB_CA77) ^ who.wrapping_mul(0xC2B2_AE3D);
        h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
        ((h ^ (h >> 13)) & 0xFFFF) as f32 / 65535.0
    };
    let (ix, iy) = (ix as i32, iy as i32);
    let (a, b) = (lerp(n(ix, iy), n(ix + 1, iy), fx), lerp(n(ix, iy + 1), n(ix + 1, iy + 1), fx));
    lerp(a, b, fy)
}

/// The same with smaller hills on it, and smaller ones on those.
fn rougher(x: f32, y: f32, who: u32) -> f32 {
    0.55 * rough(x, y, who) + 0.28 * rough(x * 2.1, y * 2.1, who + 1) + 0.17 * rough(x * 4.3, y * 4.3, who + 2)
}

/// The paper's pattern, 0 to 1: a lattice with something in each of its lozenges that could be a flower, and could be a face with two round ears.
fn damask(x: f32, y: f32) -> f32 {
    let (u, v) = (x / 0.30, y / 0.42);
    // Every other row's half a step over.
    let cell = |u: f32, v: f32| {
        let (u, v) = ((u - u.round()) * 0.30, (v - v.round()) * 0.42);
        let round = |cx: f32, cy: f32, r: f32| 1.0 - span((u.abs() - cx).hypot(v - cy), r - 0.003, 0.006);
        let face = round(0.0, -0.015, 0.046).max(round(0.046, 0.046, 0.032)) - 0.8 * round(0.046, 0.046, 0.018) - 0.7 * round(0.017, 0.0, 0.007);
        let leaf = |cy: f32, up: f32| 1.0 - span((u / 0.020).hypot((v - cy) / 0.060) + 0.4 * up * (v - cy) / 0.06, 0.92, 0.16);
        face.max(leaf(-0.125, 1.0)).max(leaf(0.150, -1.0)).max(round(0.052, -0.095, 0.012))
    };
    let lattice = {
        let bend = 0.5 + 0.5 * (v * TAU).cos();
        let at = (u - u.floor() - 0.5).abs() * 2.0;
        1.0 - span((at - 0.06 - 0.88 * (1.0 - bend)).abs(), 0.03, 0.05)
    };
    cell(u, v).max(cell(u + 0.5, v + 0.5)).max(0.75 * lattice).clamp(0.0, 1.0)
}

/// What's on a wall `x` along it and `y` up it: panelling up to there, paper over that where there's paper left, plaster and laths where there isn't.
fn papered(x: f32, y: f32, long: f32, who: u32) -> Rgb {
    let grime = rougher(x * 1.3, y * 1.1, who + 40);
    let runs = rougher(x * 7.0, y * 0.35, who + 50) * smooth(span(y, 1.0, 2.7));
    let c = if y < DADO {
        // Rails and posts, and in each a panel with a raised middle.
        let grain = rough(x * 60.0, y * 5.0, who + 7) * 0.5 + rough(x * 23.0, y * 2.0, who + 8) * 0.5;
        let wood = |k: f32| shade([58, 58, 42], k * (0.72 + 0.5 * grain));
        let wide = 0.66;
        let (n, u) = ((x / wide).floor(), (x / wide).fract() * wide);
        let gone = chance(who + 3, n as i32 as u32) < 0.16;
        let (l, r, b, t) = (u - 0.075, wide - 0.075 - u, y - 0.26, 0.98 - y);
        let inside = l.min(r).min(b).min(t);
        if y < 0.15 {
            wood(if y > 0.135 { 1.7 } else { 0.62 })
        } else if y > DADO - 0.05 {
            wood(if y > DADO - 0.014 { 2.1 } else { 1.05 })
        } else if inside < 0.0 {
            wood(0.86)
        } else if gone {
            // It's fallen in: the dark, and what's nailed across.
            let lath = (y * 21.0).fract();
            if inside < 0.012 { wood(0.3) } else if lath < 0.55 { shade([70, 68, 50], 0.35 + 0.5 * lath) } else { [8, 12, 9] }
        } else {
            // A molding round it, lit from above and from its left.
            let side = if t <= inside + 1e-4 { 0.40 } else if b <= inside + 1e-4 { 1.75 } else if l <= inside + 1e-4 { 0.60 } else { 1.35 };
            if inside < 0.022 { wood(side) } else if inside < 0.075 { wood(0.70) } else if inside < 0.10 { wood(2.15 - side) } else { wood(1.02) }
        }
    } else {
        let peel = rougher(x * 1.15 + 3.0, y * 0.75 + 9.0, who + 20) + 0.16 * smooth(span(y, 2.2, 1.4)) + 0.10 * (1.0 - span((x / long - 0.5).abs(), 0.36, 0.14)) - 0.16;
        let edge = 0.545;
        // The paper's in strips, each hung on its own.
        let strip = (x / 0.53).floor();
        let peel = peel + 0.07 * (chance(who + 9, strip as i32 as u32) - 0.5);
        if peel < edge {
            let d = damask(x, y + 0.13 * chance(who + 10, strip as i32 as u32));
            let seam = ((x / 0.53).fract() - 0.5).abs() > 0.492;
            let c = mix([46, 74, 58], [96, 132, 104], 0.85 * d);
            let c = if seam { shade(c, 0.72) } else { c };
            // Near where it's torn it's come off the wall, and catches the light.
            let lifts = smooth(span(peel, edge - 0.028, 0.026));
            mix(c, [168, 186, 154], 0.75 * lifts)
        } else {
            let deep = peel - edge;
            let shadow = 1.0 - smooth(span(deep, 0.0, 0.030));
            let plaster = shade([116, 122, 98], 0.78 + 0.34 * rougher(x * 6.0, y * 6.0, who + 60));
            let c = if deep > 0.115 {
                let lath = (y * 26.0 + 0.3 * rough(x * 2.0, y, who)).fract();
                if lath < 0.62 { shade([88, 80, 56], 0.45 + 0.7 * lath) } else { [12, 16, 12] }
            } else if deep > 0.105 { shade(plaster, 1.25) } else { plaster };
            shade(c, 1.0 - 0.62 * shadow)
        }
    };
    // Damp from above, mold in the corners, and a rail to hang pictures from.
    let c = if (2.93..3.0).contains(&y) { shade([66, 66, 48], if y > 2.985 { 2.0 } else if y < 2.94 { 0.5 } else { 1.1 }) } else { c };
    let corner = smooth(span((long / 2.0 - (x - long / 2.0).abs()).min((TALL - y) * 0.8), 0.0, 0.75));
    let k = (0.44 + 0.62 * corner) * (1.10 - 0.55 * smooth(span(runs, 0.46, 0.26))) * (0.70 + 0.55 * grime);
    let mold = smooth(span(rougher(x * 3.0, y * 3.0, who + 70) + 0.3 * (1.0 - corner), 0.66, 0.16));
    mix(shade(c, k), [14, 24, 16], 0.75 * mold)
}

/// The sheet with all of them.
fn painted() -> Sheet {
    let (w, h) = SHEET;
    let on = |r: [u16; 4], x: usize, y: usize| -> Option<(f32, f32)> {
        let (x, y) = (x as f32 - f32::from(r[0]) + 0.5, y as f32 - f32::from(r[1]) + 0.5);
        ((0.0..f32::from(r[2])).contains(&x) && (0.0..f32::from(r[3])).contains(&y)).then(|| (x / f32::from(r[2]), 1.0 - y / f32::from(r[3])))
    };
    let mut px = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            px.push(if let Some((u, v)) = on(ON_BACK, x, y) {
                papered(u * WIDE * 2.0, v * TALL, WIDE * 2.0, 1)
            } else if let Some((u, v)) = on(ON_SIDE, x, y) {
                papered(u * (BACK + FRONT), v * TALL, BACK + FRONT, 200)
            } else if let Some((u, v)) = on(ON_CEILING, x, y) {
                // Plaster, with a map of where the water's been, brown at its edge.
                let (x, y) = (u * WIDE * 2.0, v * (BACK + FRONT));
                let wet = rougher(x * 0.8, y * 0.8, 300);
                let ring = (1.0 - span((wet - 0.52).abs(), 0.0, 0.022)).max(0.7 * (1.0 - span((wet - 0.60).abs(), 0.0, 0.014)));
                let hole = rougher(x * 1.4 + 7.0, y * 1.4, 310) > 0.70;
                let c = if hole { if (y * 24.0).fract() < 0.6 { [40, 40, 28] } else { [8, 12, 9] } } else { mix(shade([92, 104, 86], 0.8 + 0.3 * rougher(x * 5.0, y * 5.0, 320)), [62, 54, 30], 0.7 * ring) };
                shade(c, 0.55)
            } else {
                [0, 0, 0]
            });
        }
    }
    live::sheet(w, h, px)
}

/// A piece of a wall that's on the sheet at `on`, `wide` by `tall` metres: from (`x0`, `y0`) to (`x1`, `y1`) of it, where `p` says each point is.
fn piece(on: [u16; 4], wide: f32, tall: f32, a: (f32, f32), b: (f32, f32), toward: V3, p: impl Fn(f32, f32) -> V3) -> Face {
    let (kx, ky) = (f32::from(on[2]) / wide, f32::from(on[3]) / tall);
    let (l, r) = ((a.0 * kx).round() as u16, (b.0 * kx).round() as u16);
    let (t, m) = (((tall - b.1) * ky).round() as u16, ((tall - a.1) * ky).round() as u16);
    quad([p(a.0, a.1), p(b.0, a.1), p(b.0, b.1), p(a.0, b.1)], toward, color([255; 3]).shows(0, [on[0] + l, on[1] + t, (r - l).max(1), (m - t).max(1)], false))
}

/// The window's bars, its frame and its sill, the curtains, and what's come off the walls (`paper`).
fn joinery(out: &mut Vec<Bit>, small: bool, paper: bool) {
    let wood = |k: f32| (shade([120, 132, 108], k), MINT, 0.35f32);
    let bar = |out: &mut Vec<Bit>, lo: V3, hi: V3, k: f32| {
        for f in slab(lo, hi, color([255; 3])) {
            let (c, on, much) = wood(k * if f.n[2] < -0.5 { 1.0 } else if f.n[1] > 0.5 { 1.3 } else { 0.6 });
            out.push(Bit { pts: f.pts, n: f.n, bend: [0.0; 2], c, on, much });
        }
    };
    let (z, d) = (BACK, 0.05);
    // Its casing, broad and molded, standing out from the wall.
    for side in [-1.0f32, 1.0] {
        let (a, b) = (side * PANE, side * (PANE + 0.15));
        bar(out, [a.min(b), SILL - 0.05, z - d], [a.max(b), HEAD + 0.15, z + 0.02], 0.62);
        let (a, b) = (side * (PANE + 0.02), side * (PANE + 0.06));
        bar(out, [a.min(b), SILL, z - d - 0.025], [a.max(b), HEAD + 0.05, z], 0.74);
    }
    bar(out, [-PANE - 0.15, HEAD, z - d], [PANE + 0.15, HEAD + 0.17, z + 0.02], 0.62);
    bar(out, [-PANE - 0.21, HEAD + 0.15, z - d - 0.06], [PANE + 0.21, HEAD + 0.21, z + 0.02], 0.80);
    bar(out, [-PANE - 0.20, SILL - 0.06, z - 0.17], [PANE + 0.20, SILL, z + 0.02], 0.78);
    // The sashes: two across, four up, one bar between broader.
    let (zb, h) = (z + 0.06, HEAD - SILL);
    for i in 1..3 {
        let x = -PANE + 2.0 * PANE * i as f32 / 3.0;
        bar(out, [x - 0.017, SILL, zb - 0.02], [x + 0.017, HEAD, zb + 0.02], 0.34);
    }
    for i in 1..5 {
        let (y, half) = (SILL + h * i as f32 / 5.0, if i == 2 { 0.034 } else { 0.017 });
        bar(out, [-PANE, y - half, zb - 0.02 - if i == 2 { 0.02 } else { 0.0 }], [PANE, y + half, zb + 0.02], 0.36);
    }
    for (lo, hi) in [([-PANE, SILL, zb - 0.03], [-PANE + 0.045, HEAD, zb + 0.03]), ([PANE - 0.045, SILL, zb - 0.03], [PANE, HEAD, zb + 0.03]), ([-PANE, HEAD - 0.045, zb - 0.03], [PANE, HEAD, zb + 0.03]), ([-PANE, SILL, zb - 0.03], [PANE, SILL + 0.05, zb + 0.03])] {
        bar(out, lo, hi, 0.42);
    }
    // Curtains: velvet that was green, tied back lower down, and torn at the hem.
    let (n, m) = if small { (7, 5) } else { (44, 26) };
    for side in [-1.0f32, 1.0] {
        let rows: Vec<Vec<V3>> = (0..=m).map(|r| (0..=n).map(|i| {
            let (u, k) = (i as f32 / n as f32, r as f32 / m as f32);
            let tied = (-((k - 0.62) / 0.13).powi(2)).exp();
            let wide = 0.56 - 0.33 * tied - 0.10 * smooth(span(k, 0.3, 0.3)) * (1.0 - span(k, 0.62, 0.3));
            let torn = 0.10 * rough(u * 9.0, 3.0, 77 + side as i32 as u32) * smooth(span(k, 0.85, 0.15));
            let y = HEAD + 0.10 - (HEAD - 0.02) * k + torn;
            let x = PANE + 0.30 - wide * (if side > 0.0 { u } else { 1.0 - u }) + 0.05;
            let deep = 0.052 * (1.0 - 0.5 * tied) * ((u * 6.0 + 0.25 * (k * 3.0).sin()) * TAU).sin() + 0.02 * (u * 15.0 * TAU + k * 2.0).sin() * k;
            [side * x, y, z - 0.17 - deep]
        }).collect()).collect();
        sheet(out, &rows, false, |r, i| (shade([44, 78, 58], 0.70 + 0.5 * rough(i as f32 * 0.7, r as f32 * 0.5, 9)), [150, 214, 176], 0.42));
    }
    bar(out, [-PANE - 0.40, HEAD + 0.09, z - 0.19], [PANE + 0.40, HEAD + 0.13, z - 0.15], 0.5);
    // Paper that's come away from the top, and hangs over: each a strip, rolled at its end.
    if !small && paper {
        for (x, y, wide, long, lean) in [(-2.70f32, 2.86f32, 0.42f32, 1.15f32, 0.10f32), (-1.62, 2.90, 0.30, 0.62, -0.06), (1.78, 2.92, 0.44, 1.35, -0.08), (2.62, 2.60, 0.34, 0.80, 0.12)] {
            let rows: Vec<Vec<V3>> = (0..=22).map(|r| (0..=6).map(|i| {
                let (u, k) = (i as f32 / 6.0, r as f32 / 22.0);
                // It leaves the wall, comes out and down, and curls back up.
                let a = 0.12 + 1.0 * k * k + 3.4 * smooth(span(k, 0.62, 0.38)) + 0.12 * (u - 0.5);
                let (mut dy, mut dz) = (0.0f32, 0.0f32);
                for s in 0..12 { let kk = k * (s as f32 + 0.5) / 12.0; let a = a * (kk / k.max(1e-3)).powf(1.5); dy -= a.cos() * long * k / 12.0; dz += a.sin() * long * k / 12.0; }
                [x + (u - 0.5) * wide * (1.0 - 0.25 * k) + lean * k, y + dy, z - 0.012 - dz * 0.75]
            }).collect()).collect();
            let back: Vec<Vec<V3>> = rows.iter().map(|r| r.iter().rev().copied().collect()).collect();
            sheet(out, &rows, false, |r, i| (mix([46, 74, 58], [96, 132, 104], damask(x + i as f32 * 0.06, y - r as f32 * 0.05)), MINT, 0.25));
            sheet(out, &back, false, |_, _| ([138, 146, 116], MINT, 0.2));
        }
    }
}

/// A place in the floor's water: over 0 there's water there, and 0 is its edge.
fn wet(x: f32, z: f32) -> f32 {
    rougher(x * 0.9 + 5.0, z * 0.9 + 2.0, 400) - 0.55 + 0.16 * (1.0 - span((x + 0.1).hypot((z + 1.3) * 0.8), 0.2, 1.3)) - 0.10 * (1.0 - span((x.abs() - APART).hypot(z), 0.3, 0.6))
}

/// The floor: pale tiles and black ones, laid cornerwise. The black ones aren't there, and nor's what's under water: what's below shows.
fn tiles(out: &mut Mesh, small: bool) {
    const SIDE: f32 = 0.52;
    let r2 = std::f32::consts::FRAC_1_SQRT_2;
    let cells = if small { 1 } else { 5 };
    let mut run: Vec<V3> = Vec::with_capacity(8);
    let mut left: Vec<V3> = Vec::with_capacity(8);
    for i in -12..12i32 {
        for j in -12..12i32 {
            if (i + j) & 1 != 0 {
                continue;
            }
            let world = |u: f32, v: f32| -> V3 { let (a, b) = ((i as f32 + u) * SIDE, (j as f32 + v) * SIDE); [(a - b) * r2, 0.0, (a + b) * r2 - 0.25] };
            let mid = world(0.5, 0.5);
            if mid[0].abs() > WIDE + 0.4 || mid[2] > BACK + 0.4 || mid[2] < -FRONT - 0.4 {
                continue;
            }
            let c = shade([124, 136, 116], 0.62 + 0.40 * chance(41, (i * 64 + j) as u32));
            // One in a dozen's cracked: a corner of it is darker, and lower.
            for a in 0..cells {
                for b in 0..cells {
                    let gap = 0.012;
                    let e = |k: i32| gap + (1.0 - 2.0 * gap) * k as f32 / cells as f32;
                    let pts = [world(e(a), e(b)), world(e(a + 1), e(b)), world(e(a + 1), e(b + 1)), world(e(a), e(b + 1))];
                    let stain = 0.80 + 0.34 * rougher(pts[0][0] * 2.2, pts[0][2] * 2.2, 420);
                    // Darker where it's damp, by the water.
                    let damp = pts.iter().map(|p| wet(p[0], p[2])).sum::<f32>() / 4.0;
                    let c = shade(c, stain * (1.0 - 0.38 * smooth(span(damp, -0.07, 0.06))));
                    run.clear();
                    run.extend(pts.iter().map(|p| [p[0].clamp(-WIDE, WIDE), 0.0, p[2].clamp(-FRONT, BACK)]));
                    if !small && pts.iter().any(|p| wet(p[0], p[2]) > 0.0) {
                        // What's dry of it.
                        left.clear();
                        for k in 0..run.len() {
                            let (p, q) = (run[k], run[(k + 1) % run.len()]);
                            let (dp, dq) = (wet(p[0], p[2]), wet(q[0], q[2]));
                            if dp <= 0.0 { left.push(p); }
                            if (dp <= 0.0) != (dq <= 0.0) { left.push(lerp3(p, q, dp / (dp - dq))); }
                        }
                        std::mem::swap(&mut run, &mut left);
                    }
                    let mut k = 1;
                    while k + 1 < run.len() {
                        let four = [run[0], run[k], run[k + 1], run[(k + 2).min(run.len() - 1)]];
                        out.push(Face { pts: four, n: [0.0, 1.0, 0.0], mat: color(c), obj: four, id: 0 });
                        k += 2;
                    }
                }
            }
        }
    }
}

/// The walls, the ceiling and the floor, and all of it again under the floor: `walls`, or none, when it's what's behind them that's to be seen.
fn built_room(small: bool, walls: bool) -> Mesh {
    let mut up = Mesh::new();
    let long = WIDE * 2.0;
    if walls {
        // The back one, round its window.
        let p = |x: f32, y: f32| [x - WIDE, y, BACK];
        let (l, r) = (WIDE - PANE, WIDE + PANE);
        for (a, b) in [((0.0, 0.0), (l, TALL)), ((r, 0.0), (long, TALL)), ((l, 0.0), (r, SILL)), ((l, HEAD), (r, TALL))] {
            up.push(piece(ON_BACK, long, TALL, a, b, [0.0, 0.0, -1.0], p));
        }
        let deep = BACK + FRONT;
        for side in [-1.0f32, 1.0] {
            let p = |x: f32, y: f32| [side * WIDE, y, if side > 0.0 { BACK - x } else { BACK - deep + x }];
            up.push(piece(ON_SIDE, deep, TALL, (0.0, 0.0), (deep, TALL), [-side, 0.0, 0.0], p));
        }
        // The one behind us: the same as the back one, with no window.
        for (a, b) in [((0.0, 0.0), (l, TALL)), ((r, 0.0), (long, TALL))] {
            up.push(piece(ON_BACK, long, TALL, a, b, [0.0, 0.0, 1.0], |x, y| [WIDE - x, y, -FRONT]));
        }
        up.push(piece(ON_CEILING, long, deep, (0.0, 0.0), (long, deep), [0.0, -1.0, 0.0], |x, y| [x - WIDE, TALL, y - FRONT]));
        let mut bits = Vec::new();
        joinery(&mut bits, small, true);
        // Lit from the window and the lamp as it is for somebody in the middle of the room.
        up.extend(bits.iter().map(|b| Face { pts: b.pts, n: b.n, mat: color(b.c).bent(b.bend), obj: b.pts, id: 0 }));
        // Doors, shut: behind us, where the window would be.
        for side in [-1.0f32, 1.0] {
            let door = |x0: f32, x1: f32, y0: f32, y1: f32, z: f32, c: Rgb| slab([(side * x0).min(side * x1), y0, -FRONT], [(side * x0).max(side * x1), y1, -FRONT + z], color(c));
            up.extend(door(0.0, PANE, 0.0, TALL - 0.5, 0.04, [44, 50, 36]));
            for (y0, y1) in [(0.2f32, 1.0f32), (1.15, 1.9), (2.05, 3.0)] {
                up.extend(door(0.12, PANE - 0.14, y0, y1, 0.065, [58, 64, 46]));
            }
            up.extend(door(PANE, PANE + 0.14, 0.0, TALL - 0.36, 0.09, [70, 78, 56]));
        }
        up.extend(slab([-PANE, TALL - 0.5, -FRONT], [PANE, TALL - 0.36, -FRONT + 0.09], color([70, 78, 56])));
    }
    // Under the floor: the same, darker, and a little greener.
    let mut out: Mesh = up.iter().map(|f| {
        let down = |p: V3| [p[0], -p[1], p[2]];
        let pts = f.pts.map(down);
        let mat = if matches!(f.mat.takes, pms_draw::solid::Takes::Shows { .. }) { Mat { ..f.mat } } else { Mat { color: shade(f.mat.color, 0.42), ..f.mat } };
        Face { pts, n: down(f.n), mat, obj: pts, id: 0 }
    }).collect();
    out.extend(up);
    tiles(&mut out, small);
    out
}

/// The dark that the signs hang in, where the walls were: but for where the window is, if that's still standing.
fn dark_walls(window: bool) -> Mesh {
    let dark = color(DARK).unlit();
    let (z, w) = (BACK + 0.012, WIDE + 0.012);
    let mut out = Mesh::new();
    // And in the floor.
    for k in [1.0f32, -1.0] {
        let mut wall = |x0: f32, x1: f32, y0: f32, y1: f32, z: f32, toward: V3| out.push(quad([[x0, y0 * k, z], [x1, y0 * k, z], [x1, y1 * k, z], [x0, y1 * k, z]], toward, dark));
        if window {
            wall(-w, -PANE, 0.0, TALL, z, [0.0, 0.0, -1.0]);
            wall(PANE, w, 0.0, TALL, z, [0.0, 0.0, -1.0]);
            wall(-PANE, PANE, 0.0, SILL, z, [0.0, 0.0, -1.0]);
            wall(-PANE, PANE, HEAD, TALL, z, [0.0, 0.0, -1.0]);
        } else {
            wall(-w, w, 0.0, TALL, z, [0.0, 0.0, -1.0]);
        }
        wall(-w, w, 0.0, TALL, -FRONT - 0.012, [0.0, 0.0, 1.0]);
        out.push(quad([[-w, TALL * k, -FRONT], [w, TALL * k, -FRONT], [w, TALL * k, BACK], [-w, TALL * k, BACK]], [0.0, -k, 0.0], dark));
        for side in [-1.0f32, 1.0] {
            let x = side * w;
            out.push(quad([[x, 0.0, -FRONT], [x, 0.0, BACK], [x, TALL * k, BACK], [x, TALL * k, -FRONT]], [-side, 0.0, 0.0], dark));
        }
    }
    out
}

/// What's on the picture, as it's seen here: dark things lean green, bright ones are mint, and red's still red.
fn graded(s: &mut Stage) {
    static CURVES: OnceLock<[[u8; 256]; 3]> = OnceLock::new();
    let k = CURVES.get_or_init(|| std::array::from_fn(|c| std::array::from_fn(|i| {
        let v = i as f32 / 255.0;
        // Blue, green, red, as they lie.
        let o = match c {
            0 => 0.024 + 0.955 * v - 0.030 * (v * PI).sin() * (1.0 - v),
            1 => 0.032 + 0.968 * v + 0.026 * (v * PI).sin(),
            _ => 0.008 + 0.992 * v - 0.035 * (v * PI).sin() * (1.0 - v),
        };
        (o.clamp(0.0, 1.0) * 255.0) as u8
    })));
    for p in s.pixels_mut().as_chunks_mut::<4>().0 {
        *p = [k[0][p[0] as usize], k[1][p[1] as usize], k[2][p[2] as usize], p[3]];
    }
}

// --- The signs ------------------------------------------------------------------------------------------------------------------------------

/// The signs that fall, each a few strokes on a grid 6 across and 8 down: letters and figures the wrong way about, strokes that are nearly
/// something, and a drop, a crab, a pill, a mouse, a paw, a wedge of cheese and a pH.
const SIGNS: [&[&[(f32, f32)]]; 24] = [
    &[&[(1.0, 0.5), (5.5, 0.5), (5.5, 7.5), (1.0, 7.5)], &[(5.5, 4.0), (2.0, 4.0)]],
    &[&[(5.5, 7.5), (5.5, 0.5), (1.5, 0.5), (0.8, 2.2), (1.5, 4.0), (5.5, 4.0)], &[(3.2, 4.0), (0.6, 7.5)]],
    &[&[(5.8, 0.6), (0.6, 0.6), (3.6, 7.6)], &[(1.6, 4.2), (4.4, 3.6)]],
    &[&[(0.8, 0.6), (5.2, 0.6), (5.2, 3.4), (2.2, 3.2), (0.6, 5.0), (1.8, 7.4), (5.4, 7.0)]],
    &[&[(0.4, 2.6), (0.4, 7.8)], &[(0.4, 3.0), (2.2, 3.0), (2.4, 5.0), (0.4, 5.2)], &[(3.6, 0.4), (3.6, 6.0)], &[(5.8, 0.4), (5.8, 6.0)], &[(3.6, 3.2), (5.8, 3.2)]],
    &[&[(3.0, 0.3), (5.0, 3.9), (5.2, 5.6), (4.2, 7.3), (3.0, 7.6), (1.8, 7.3), (0.8, 5.6), (1.0, 3.9), (3.0, 0.3)], &[(2.2, 5.6), (3.0, 6.3)]],
    &[&[(1.4, 4.4), (3.0, 3.6), (4.6, 4.4), (4.4, 6.0), (3.0, 6.6), (1.6, 6.0), (1.4, 4.4)], &[(1.4, 4.4), (0.3, 3.0), (0.6, 1.2), (1.7, 2.2)], &[(4.6, 4.4), (5.7, 3.0), (5.4, 1.2), (4.3, 2.2)], &[(1.5, 5.8), (0.3, 7.4)], &[(4.5, 5.8), (5.7, 7.4)]],
    &[&[(1.3, 4.2), (3.0, 3.2), (4.7, 4.2), (4.6, 6.4), (3.0, 7.6), (1.4, 6.4), (1.3, 4.2)], &[(1.5, 3.8), (0.3, 2.6), (0.9, 0.9), (2.5, 1.3), (2.6, 3.0)], &[(4.5, 3.8), (5.7, 2.6), (5.1, 0.9), (3.5, 1.3), (3.4, 3.0)]],
    &[&[(0.6, 7.4), (5.6, 7.4), (5.6, 4.6), (0.6, 7.4)], &[(5.6, 4.6), (1.0, 5.0), (0.6, 7.4)], &[(4.0, 6.4), (4.4, 6.6)]],
    &[&[(4.4, 6.6), (4.4, 0.6), (1.0, 1.6), (1.0, 3.2)], &[(4.4, 6.6), (5.6, 6.2), (5.4, 7.4), (4.4, 7.4), (4.4, 6.6)]],
    &[&[(1.2, 5.2), (3.6, 1.4), (5.0, 1.2), (5.4, 2.6), (3.0, 6.6), (1.6, 7.0), (1.2, 5.2)], &[(2.2, 3.6), (4.4, 4.8)]],
    &[&[(1.8, 5.2), (3.0, 4.4), (4.2, 5.2), (4.4, 6.8), (3.0, 7.4), (1.6, 6.8), (1.8, 5.2)], &[(0.6, 3.6), (0.8, 4.2)], &[(2.1, 1.8), (2.2, 2.6)], &[(3.9, 1.8), (3.8, 2.6)], &[(5.4, 3.6), (5.2, 4.2)]],
    &[&[(0.5, 1.6), (5.6, 1.6), (3.0, 4.4)], &[(3.2, 3.0), (2.8, 6.0), (1.0, 7.6)]],
    &[&[(1.0, 0.6), (1.6, 2.4)], &[(3.2, 0.4), (3.6, 2.2)], &[(5.6, 0.8), (4.8, 4.6), (1.6, 7.6)]],
    &[&[(0.4, 2.4), (5.6, 1.8)], &[(3.2, 0.4), (3.2, 5.0), (0.8, 7.6)], &[(3.2, 4.6), (5.6, 7.0)]],
    &[&[(0.8, 1.0), (5.2, 1.0)], &[(0.6, 3.8), (5.4, 3.8)], &[(0.4, 7.0), (5.6, 7.0)], &[(3.0, 3.8), (3.0, 7.0)]],
    &[&[(1.0, 0.8), (1.0, 7.4), (5.6, 5.6)], &[(3.4, 0.8), (3.4, 4.0), (5.6, 3.2)]],
    &[&[(0.6, 3.2), (1.8, 1.0), (5.4, 1.0), (4.0, 5.0), (1.4, 7.6)], &[(2.4, 3.4), (4.6, 4.6)]],
    &[&[(5.4, 1.4), (1.2, 1.4), (1.2, 6.8), (5.4, 6.8)], &[(3.0, 3.0), (5.2, 4.2), (3.0, 5.4)]],
    &[&[(3.0, 0.4), (3.0, 7.6)], &[(0.6, 2.8), (3.0, 2.8), (5.4, 1.6)], &[(0.8, 6.2), (3.0, 5.2)]],
    &[&[(3.2, 4.2), (2.4, 3.6), (3.4, 2.6), (4.8, 3.6), (4.6, 5.4), (2.8, 6.2), (1.0, 5.0), (1.0, 2.6), (2.8, 0.8), (5.4, 1.2)]],
    &[&[(0.6, 0.8), (5.4, 0.8), (5.4, 3.0)], &[(0.6, 0.8), (0.6, 3.0)], &[(1.4, 4.2), (4.8, 4.2), (2.4, 7.6)]],
    &[&[(3.0, 1.0), (3.0, 1.6)], &[(0.8, 3.6), (5.2, 3.6)], &[(3.0, 5.6), (3.0, 6.2)]],
    &[&[(4.8, 0.6), (1.6, 3.8), (4.8, 7.4)], &[(1.0, 0.6), (1.0, 7.4)], &[(5.6, 3.8), (3.4, 3.8)]],
];

/// How big a sign is on its sheet, and in how many strengths each is there: from hardly there to nearly white.
const SIGN: (usize, usize) = (24, 32);
const STRENGTHS: usize = 5;

/// Every sign in every strength, each on its own dark.
fn signs() -> (Sheet, Vec<u8>) {
    let (w, h) = SIGN;
    let mut masks = vec![0u8; SIGNS.len() * w * h];
    for (n, sign) in SIGNS.iter().enumerate() {
        for y in 0..h {
            for x in 0..w {
                let p = ((x as f32 + 0.5) / w as f32 * 8.0 - 1.0, (y as f32 + 0.5) / h as f32 * 10.0 - 1.0);
                let mut d = 9.0f32;
                for run in *sign {
                    for two in run.windows(2) {
                        let (a, b) = (two[0], two[1]);
                        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                        let k = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / (dx * dx + dy * dy).max(1e-6)).clamp(0.0, 1.0);
                        d = d.min((p.0 - a.0 - dx * k).hypot(p.1 - a.1 - dy * k));
                    }
                }
                // The stroke, and a glow round it.
                let k = (1.0 - span(d, 0.38, 0.34)).max(0.34 * (1.0 - span(d, 0.4, 1.5)).powi(2));
                masks[(n * h + y) * w + x] = (k * 255.0) as u8;
            }
        }
    }
    let colors: [Rgb; STRENGTHS] = [[16, 72, 44], [26, 126, 72], [44, 196, 108], [116, 255, 160], [232, 255, 236]];
    let mut px = vec![DARK; SIGNS.len() * w * h * STRENGTHS];
    for (k, c) in colors.iter().enumerate() {
        for n in 0..SIGNS.len() {
            for y in 0..h {
                for x in 0..w {
                    let m = f32::from(masks[(n * h + y) * w + x]) / 255.0;
                    px[(k * h + y) * SIGNS.len() * w + n * w + x] = mix(DARK, *c, m);
                }
            }
        }
    }
    (live::sheet(SIGNS.len() * w, h * STRENGTHS, px), masks)
}

/// What's between them.
const DARK: Rgb = [3, 12, 8];

/// Where on the sheet a sign is, as strong as that.
fn sign_at(n: usize, strong: usize) -> [u16; 4] {
    [(n % SIGNS.len() * SIGN.0) as u16, (strong.min(STRENGTHS - 1) * SIGN.1) as u16, SIGN.0 as u16, SIGN.1 as u16]
}

/// What's in a column of falling signs: `row` of `rows`, `t` seconds on, when its band's as loud as `level`. None, or which sign and how strong.
/// They stand still, and what falls is the light on them: a bright one, and those it's passed, which fade; every so often one turns into another.
fn falls(col: u32, row: usize, rows: usize, t: f32, level: f32) -> Option<(usize, usize)> {
    let long = 3.0 + level * 0.80 * rows as f32;
    let round = rows as f32 + 7.0 + 8.0 * chance(71, col);
    let fast = 7.0 + 9.0 * chance(72, col);
    let mut best: Option<usize> = None;
    // Two to a column: one's half way round behind the other.
    for k in 0..2 {
        let head = (t * fast + round * (chance(73, col) + 0.5 * k as f32)).rem_euclid(round);
        let behind = head - row as f32;
        if (0.0..long).contains(&behind) {
            let strong = if behind < 1.0 { 4 } else if behind < 2.2 { 3 } else { 2 - ((behind / long * 3.0) as usize).min(2) };
            best = Some(best.map_or(strong, |b| b.max(strong)));
        }
    }
    let turns = (t * (0.6 + 3.0 * chance(74, col * 97 + row as u32).powi(3)) + 9.0 * chance(75, col * 31 + row as u32)) as u32;
    best.map(|strong| ((chance(76 + turns, col * 131 + row as u32) * SIGNS.len() as f32) as usize, strong))
}

/// The song's bands as the signs have them: eight, the low ones first, each as loud as the loudest that's in it.
fn eight(bands: &[f32]) -> [f32; 8] {
    std::array::from_fn(|i| {
        let (a, b) = (i * bands.len() / 8, ((i + 1) * bands.len() / 8).max(i * bands.len() / 8 + 1));
        bands.iter().take(b).skip(a).fold(0.0f32, |m, v| m.max(*v)).clamp(0.0, 1.0)
    })
}

/// A wall of them: from `at`, the top left of it as it's seen, `across` one column along and `down` one row down; `cols` by `rows`.
#[allow(clippy::too_many_arguments)]
fn wall_of_signs(to: &mut Mesh, at: V3, across: V3, down: V3, (cols, rows): (usize, usize), first: u32, t: f32, level: &[f32; 8], much: f32, faint: bool) {
    // They're seen from where they aren't the wrong way about; under the floor, from there too.
    let toward = mul(cross(across, down), if faint { -1.0 } else { 1.0 });
    for c in 0..cols {
        let col = first + c as u32;
        // Its bands are across it, the low ones on the left.
        let band = level[(c * 8 / cols.max(1)).min(7)] * (0.75 + 0.5 * chance(77, col));
        for r in 0..rows {
            let Some((n, strong)) = falls(col, r, rows, t, band * much) else { continue };
            let strong = if faint { strong.saturating_sub(2) } else { strong };
            let p = |x: f32, y: f32| add(at, add(mul(across, c as f32 + x), mul(down, r as f32 + y)));
            to.push(quad([p(0.0, 1.0), p(1.0, 1.0), p(1.0, 0.0), p(0.0, 0.0)], toward, color([255; 3]).shows(1, sign_at(n, strong), false).unlit()));
        }
    }
}

// --- The table, and the glass on it -----------------------------------------------------------------------------------------------------------

/// The table's top; and the glass: how wide its foot and its rim are, how high it is, and how high the water.
const TABLE: f32 = 0.64;
const FOOT: f32 = 0.046;
const RIM: f32 = 0.058;
const HIGH: f32 = 0.185;
const WATER: f32 = 0.118;

/// A little round table: a turned leg on three feet, its top with a molded edge.
fn table(small: bool) -> Vec<Bit> {
    let mut all = Vec::new();
    let n = if small { 8 } else { 40 };
    let wood = |k: f32| (shade([72, 44, 27], k), [206, 230, 196], 0.8f32);
    lathe(&mut all, [0.0; 3], [0.0, 1.0, 0.0], &[(0.08, 0.030), (0.12, 0.050), (0.16, 0.034), (0.22, 0.026), (0.30, 0.048), (0.36, 0.056), (0.42, 0.040), (0.46, 0.024), (0.50, 0.034), (0.54, 0.060), (TABLE - 0.05, 0.10), (TABLE - 0.045, 0.27), (TABLE - 0.040, 0.292), (TABLE - 0.028, 0.300), (TABLE - 0.012, 0.302), (TABLE - 0.004, 0.296), (TABLE, 0.288)], n, |r| wood(if r < 11 { 0.8 } else { 1.0 }));
    // The top: rings of it, with the grain in it, and a pale one where somebody once put something hot.
    let rows: Vec<Vec<V3>> = (0..=8).rev().map(|r| (0..n).map(|i| { let (s, c) = (-(i as f32) / n as f32 * TAU).sin_cos(); let r = 0.288 * (r as f32 / 8.0).max(0.004); [r * s, TABLE, r * c] }).collect()).collect();
    let rows: Vec<Vec<V3>> = rows.into_iter().rev().collect();
    sheet(&mut all, &rows, true, |r, i| { let (s, c) = (i as f32 / n as f32 * TAU).sin_cos(); let rr = r as f32 / 8.0; (shade([72, 44, 27], 0.84 + 0.22 * rough(rr * s * 2.0, rr * c * 9.0, 90)), [206, 230, 196], 0.55) });
    for i in 0..3 {
        let (s, c) = ((i as f32 + 0.25) / 3.0 * TAU).sin_cos();
        let run: Vec<V3> = [(0.02f32, 0.17f32), (0.09, 0.16), (0.15, 0.09), (0.20, 0.035), (0.24, 0.022), (0.262, 0.030)].iter().map(|(r, y)| [r * s, *y, r * c]).collect();
        tube(&mut all, &run, |k| [0.026, 0.026, 0.022, 0.018, 0.020, 0.012][k.min(5)], if small { 4 } else { 9 }, |_| wood(0.7));
    }
    all
}

/// What there is to see from the middle of the room, that way: for what's seen through water, and in it. `flash`, the lightning.
fn around_it(d: V3, flash: f32, soft: bool) -> Rgb {
    let up = d[1];
    let mut c = if up > 0.0 { mix([20, 40, 30], [34, 52, 40], up) } else { mix([30, 52, 40], [84, 116, 94], (-up).powf(0.6)) };
    // The two chairs, one each side.
    let red = smooth(span(d[0].abs(), 0.52, 0.22)) * (1.0 - smooth(span(up, 0.37, 0.25))) * smooth(span(up, -0.55, 0.25));
    c = mix(c, [176, 22, 20], red * if soft { 0.50 } else { 1.0 });
    // The window, with its bars, and what comes in at it.
    if d[2] > 0.15 {
        let (x, y) = (d[0] / d[2] * BACK, 1.0 + d[1] / d[2] * BACK);
        let edge = if soft { 0.75 } else { 0.12 };
        let inside = smooth(span(PANE - x.abs(), -edge / 2.0, edge)) * smooth(span((y - SILL).min(HEAD - y), -edge / 2.0, edge));
        let bars = !soft && (((x / 0.61 + 0.5).fract() - 0.5).abs() < 0.05 || ((y - SILL) / 0.464).fract() < 0.08);
        c = mix(c, if bars { [40, 66, 54] } else { mix([124, 206, 170], [236, 255, 246], flash) }, inside);
    }
    // And a lamp over whoever's looking.
    let lamp = dot(d, [0.10, 0.76, -0.64]);
    mix(c, [250, 255, 240], smooth(span(lamp, 0.93, 0.03)))
}

/// What's seen from `eye` through a ball of water, or a glass of it: `n`, which way it faces where it's looked at. It's all upside down and the
/// wrong way about in there, darker at its edge, and with a bright one on it.
fn through(n: V3, e: V3, flash: f32) -> Rgb {
    let along = dot(n, e).clamp(0.0, 1.0);
    let side = sub(n, mul(e, along));
    // Bent across its middle, the more the further out.
    let d = norm(sub(mul(e, -1.0), mul(side, 1.55)));
    let c = shade(around_it(d, flash, true), 1.12 - 0.55 * (1.0 - along).powi(3));
    let r = sub(mul(n, 2.0 * dot(n, e)), e);
    let shine = 0.05 + 0.85 * (1.0 - along).powi(4);
    let spark = smooth(span(dot(r, [0.10, 0.76, -0.64]), 0.955, 0.02));
    mix(mix(c, around_it(r, flash, true), shine), [255, 255, 250], spark)
}

/// A drop of water, `r` across from its middle, stretched `long` times along `way`, `n` round.
fn drop_of(to: &mut Vec<Bit>, at: V3, r: f32, way: V3, long: f32, n: usize) {
    let f = frame(at, way, if way[1].abs() > 0.9 * live::length(way) { [0.0, 0.0, 1.0] } else { [0.0, 1.0, 0.0] }, 1.0);
    let m = (n / 2).max(3);
    let p = |i: usize, j: usize| -> (V3, V3) {
        let ((s, c), (a, b)) = ((j as f32 / m as f32 * PI).sin_cos(), (i as f32 / n as f32 * TAU).sin_cos());
        let v = [s * a, s * b, c];
        (f.p([v[0] * r, v[1] * r, v[2] * r * long]), norm(f.v([v[0], v[1], v[2] / long])))
    };
    for j in 0..m {
        for i in 0..n {
            let four = [p(i, j), p(i + 1, j), p(i + 1, j + 1), p(i, j + 1)];
            to.push(Bit { pts: four.map(|q| q.0), n: norm(four.iter().fold([0.0; 3], |a, q| add(a, q.1))), bend: [0.0; 2], c: [0; 3], on: [0; 3], much: 0.0 });
        }
    }
}

/// How the water in the glass lies: rings on it, each from a kick, `ago` seconds since and as strong as that; and it may lean.
#[derive(Clone, Copy, Default)]
struct Rings {
    ago: [f32; 4],
    lean: (f32, f32),
}

impl Rings {
    /// How high it is `r` from its middle (1, the glass) and which way it slopes there: up as it goes out.
    fn at(&self, r: f32) -> (f32, f32) {
        let mut sum = (0.0f32, 0.0f32);
        for ago in self.ago {
            if !(0.0..1.4).contains(&ago) {
                continue;
            }
            // It goes in from the glass to the middle, and out again.
            let k = (-ago * 3.2).exp() * span(ago, 0.0, 0.05);
            for (way, from) in [(-1.0f32, 1.0f32), (1.0, -1.0)] {
                let p = (r - from - way * ago * 3.6) * 17.0;
                let near = (-((r - from - way * ago * 3.6) / 0.42).powi(2)).exp();
                sum.0 += k * near * p.sin();
                sum.1 += k * near * p.cos();
            }
        }
        sum
    }
}

/// The glass, its foot in the space `x`, `fine`ly made or not: what's in it, up to `full` of what it holds, and its rim.
fn glass(to: &mut Mesh, x: &Xf, eye: V3, full: f32, rings: &Rings, flash: f32, fine: bool) {
    let n = if fine { 72 } else { 20 };
    let up = norm(x.v([0.0, 1.0, 0.0]));
    let wide = |y: f32| FOOT + (RIM - FOOT) * (y / HIGH);
    let p = |a: f32, r: f32, y: f32| { let (s, c) = a.sin_cos(); x.p([r * s, y, r * c]) };
    let e = norm(sub(eye, x.p([0.0, HIGH / 2.0, 0.0])));
    let put = |to: &mut Mesh, pts: [V3; 4], n: V3, c: Rgb| to.push(Face { pts, n, mat: color(c).unlit(), obj: pts, id: 0 });
    let level = WATER * full;
    let rows = if fine { 14 } else { 4 };
    for i in 0..n {
        let (a, b) = (i as f32 / n as f32 * TAU, (i + 1) as f32 / n as f32 * TAU);
        let (s, c) = ((a + b) / 2.0).sin_cos();
        let out = norm(x.v([s, -(RIM - FOOT) / HIGH, c]));
        let sees = dot(out, e);
        if sees > 0.0 {
            // Its foot: thick, and full of light.
            for k in 0..3 {
                let (y0, y1) = (k as f32 * 0.0052, (k + 1) as f32 * 0.0052);
                let tilt = [-0.7f32, 0.1, 0.8][k];
                let c = mix(through(norm(add(out, mul(up, tilt))), e, flash), [206, 255, 230], [0.10, 0.30, 0.12][k]);
                put(to, [p(a, wide(y0), y0), p(b, wide(y0), y0), p(b, wide(y1), y1), p(a, wide(y1), y1)], out, c);
            }
            // The water.
            for k in 0..rows {
                let y = |k: usize| 0.0156 + (level - 0.0156) * k as f32 / rows as f32;
                let (y0, y1) = (y(k), y(k + 1));
                if y1 <= y0 { continue; }
                // Through a cylinder it's only turned about sideways.
                let side = sub(out, mul(up, dot(out, up)));
                let low = 0.5 - (k as f32 + 0.5) / rows as f32;
                let c = through(norm(add(side, mul(up, -0.35 * low))), e, flash);
                put(to, [p(a, wide(y0), y0), p(b, wide(y0), y0), p(b, wide(y1), y1), p(a, wide(y1), y1)], out, c);
            }
            // Over it there's only glass: it's seen at its edges, and where something's in it.
            let r = sub(mul(out, 2.0 * sees), e);
            let shine = around_it(r, flash, true);
            let edge = sees < 0.34;
            if edge || shine[1] > 190 {
                let c = if edge { mix([70, 110, 92], [214, 255, 236], 1.0 - sees / 0.34) } else { shine };
                let (l, m) = (level + 0.004, HIGH - 0.004);
                put(to, [p(a, wide(l), l), p(b, wide(l), l), p(b, wide(m), m), p(a, wide(m), m)], out, c);
            }
        } else if fine && sees > -0.30 {
            let (l, m) = (level + 0.004, HIGH - 0.004);
            put(to, [p(a, wide(l) - 0.002, l), p(b, wide(l) - 0.002, l), p(b, wide(m) - 0.002, m), p(a, wide(m) - 0.002, m)], mul(out, -1.0), mix([52, 88, 72], [150, 206, 180], (-sees / 0.30).min(1.0)));
        }
        // The rim: a ring that's round itself.
        let turns = if fine { 5 } else { 2 };
        for k in 0..turns {
            let round = |k: usize| { let (s, c) = (k as f32 / turns as f32 * PI).sin_cos(); (wide(HIGH) + 0.0026 * c, HIGH + 0.0030 * s) };
            let (u, v) = (round(k), round(k + 1));
            let (s1, c1) = ((k as f32 + 0.5) / turns as f32 * PI).sin_cos();
            let face = norm(x.v([s * c1, s1, c * c1]));
            if dot(face, e) > -0.05 {
                let r = sub(mul(face, 2.0 * dot(face, e)), e);
                put(to, [p(a, u.0, u.1), p(b, u.0, u.1), p(b, v.0, v.1), p(a, v.0, v.1)], face, mix(around_it(r, flash, true), [220, 255, 240], 0.38));
            }
        }
    }
    // The water's top: seen from over it, and what's over it seen in it.
    let circles = if fine { 26 } else { 4 };
    if dot(up, e) > 0.0 && level > 0.02 {
        for k in 0..circles {
            let (r0, r1) = (k as f32 / circles as f32, (k + 1) as f32 / circles as f32);
            let high = |r: f32| level + 0.0032 * rings.at(r).0 + 0.0016 * smooth(span(r, 0.90, 0.10));
            let slope = rings.at((r0 + r1) / 2.0).1 * 0.95 - 0.9 * smooth(span(r1, 0.93, 0.07));
            for i in 0..n {
                let (a, b) = (i as f32 / n as f32 * TAU, (i + 1) as f32 / n as f32 * TAU);
                let (s, c) = ((a + b) / 2.0).sin_cos();
                let face = norm(x.v([-s * slope + rings.lean.0, 1.0, -c * slope + rings.lean.1]));
                let r = sub(mul(face, 2.0 * dot(face, e)), e);
                let along = dot(face, e).clamp(0.0, 1.0);
                let col = mix(mix([18, 44, 34], [60, 104, 84], (1.0 - along).powi(2)), around_it(r, flash, true), 0.22 + 0.70 * (1.0 - along).powi(3));
                let w = wide(level) - 0.0015;
                put(to, [p(a, w * r0.max(0.001), high(r0)), p(b, w * r0.max(0.001), high(r0)), p(b, w * r1, high(r1)), p(a, w * r1, high(r1))], up, col);
            }
        }
    }
}

// --- What's outside, and what's in the air ----------------------------------------------------------------------------------------------------

/// The lamp: where its flex comes out of the ceiling, and how long that is.
const HANGS: V3 = [0.0, TALL, 0.30];
const FLEX: f32 = 1.30;
/// Where the ceiling drips to.
const PUDDLE: V3 = [-0.12, 0.004, -1.30];

/// Where its bulb is, swung so far to each side.
fn bulb(swing: (f32, f32)) -> V3 {
    let (a, b) = (swing.0.sin(), swing.1.sin());
    add(HANGS, [FLEX * a, -FLEX * (1.0 - a * a - b * b).max(0.1).sqrt(), FLEX * b])
}

/// The lamp over the table: an enamel shade on a long flex.
fn hanging(to: &mut Mesh, swing: (f32, f32), eye: V3, from: &[(V3, f32)], small: bool) {
    let at = bulb(swing);
    let way = norm(sub(HANGS, at));
    let n = if small { 6 } else { 24 };
    let mut bits = Vec::new();
    // From its rim up to its neck.
    lathe(&mut bits, at, way, &[(-0.045, 0.190), (-0.038, 0.193), (-0.020, 0.170), (0.015, 0.128), (0.060, 0.088), (0.100, 0.056), (0.125, 0.036), (0.170, 0.032), (0.185, 0.012)], n, |r| (if r < 1 { [196, 214, 190] } else { [22, 62, 46] }, [214, 255, 232], 0.9));
    shone(to, &bits, eye, from, 1.0, false, None);
    // Its inside, white and lit.
    let f = frame(at, mul(way, -1.0), [0.0, 0.0, 1.0], 1.0);
    let ring = |r: f32, z: f32, i: usize| { let (s, c) = (i as f32 / n as f32 * TAU).sin_cos(); f.p([r * s, r * c, z]) };
    for i in 0..n {
        for (a, b, c) in [((0.188f32, -0.044f32), (0.120f32, 0.012f32), [226, 240, 178]), ((0.120, 0.012), (0.040, 0.090), [255, 255, 214])] {
            let pts = [ring(a.0, a.1, i), ring(a.0, a.1, i + 1), ring(b.0, b.1, i + 1), ring(b.0, b.1, i)];
            let mid = mul(add(pts[0], pts[2]), 0.5);
            to.push(quad(pts, sub(at, mid), color(c).unlit()));
        }
    }
    let mut lit = live::blob(add(at, mul(way, -0.012)), [0.030, 0.036, 0.030], if small { 5 } else { 10 }, [255, 255, 236]);
    lit.iter_mut().for_each(|f| f.mat = color([255, 255, 236]).unlit());
    to.extend(lit);
    to.extend(rod(add(at, mul(way, 0.18)), HANGS, 0.006, color([20, 30, 24])));
}

/// The night: a sky that's lit from under it, the backs of houses, and the rain. `flash`, the lightning, and `low`, how much there is of it a long
/// way off; `t`, when it is, which is always the same when nothing moves (`still`).
fn outside(to: &mut Mesh, dots: &mut Vec<Dot>, t: f32, flash: f32, low: f32, still: bool, small: bool) {
    const FAR: f32 = 15.0;
    let n = if small { 6 } else { 22 };
    for i in 0..n {
        let y = |i: usize| -5.0 + 17.0 * i as f32 / n as f32;
        let up = ((y(i) + y(i + 1)) / 2.0 / 9.0).clamp(0.0, 1.0);
        let c = mix([34, 74, 58], [8, 20, 16], smooth(up));
        let c = mix(c, [120, 206, 172], low * 0.6 * (1.0 - up).powi(2));
        let c = mix(c, [206, 255, 236], flash * (0.92 - 0.35 * up));
        to.push(quad([[-16.0, y(i), FAR], [16.0, y(i), FAR], [16.0, y(i + 1), FAR], [-16.0, y(i + 1), FAR]], [0.0, 0.0, -1.0], color(c).unlit()));
    }
    for i in 0..13u32 {
        let (x, w, h) = (-9.5 + 1.5 * i as f32 + chance(5, i), 1.2 + 1.3 * chance(6, i), 1.6 + 2.9 * chance(7, i));
        let z = 11.0 + 2.0 * chance(8, i);
        let c = mix([5, 15, 11], [22, 48, 38], 0.5 * chance(9, i) + 0.4 * flash);
        to.push(quad([[x, -5.0, z], [x + w, -5.0, z], [x + w, h, z], [x, h, z]], [0.0, 0.0, -1.0], color(c).unlit()));
        // A chimney; and somebody's still up.
        to.push(quad([[x + 0.2, h, z], [x + 0.5, h, z], [x + 0.5, h + 0.4, z], [x + 0.2, h + 0.4, z]], [0.0, 0.0, -1.0], color(c).unlit()));
        for k in 0..3 {
            if chance(10 + k, i) < 0.42 {
                let (wx, wy) = (x + 0.15 + (w - 0.5) * chance(20 + k, i), h - 0.6 - 0.7 * k as f32);
                to.push(quad([[wx, wy, z - 0.02], [wx + 0.2, wy, z - 0.02], [wx + 0.2, wy + 0.3, z - 0.02], [wx, wy + 0.3, z - 0.02]], [0.0, 0.0, -1.0], color([150, 184, 96]).unlit()));
            }
        }
    }
    // The rain: streaks of it, or drops when they've stopped.
    let long = if still { 0.05 } else { 0.42 };
    for i in 0..if small { 10 } else { 90u32 } {
        let z = BACK + 0.35 + 4.5 * chance(30, i);
        let wide = 1.6 + 0.55 * (z - BACK);
        let x = (chance(31, i) * 2.0 - 1.0) * wide;
        let y = 5.0 - (t * 8.5 + 6.5 * chance(32, i)).rem_euclid(6.5);
        let w = if still { 0.012 } else { 0.0055 };
        let c = mix([70, 128, 104], [214, 255, 240], (0.35 * chance(33, i) + 0.6 * flash + 0.3 * low).min(1.0));
        to.push(quad([[x - w, y, z], [x + w, y, z], [x + w, y + long, z], [x - w, y + long, z]], [0.0, 0.0, -1.0], color(c).unlit()));
    }
    if small {
        return;
    }
    // What's on the glass: beads that hang there, and a few that've had enough and run.
    for i in 0..84u32 {
        let (x, y) = ((chance(40, i) * 2.0 - 1.0) * (PANE - 0.05), SILL + 0.06 + (HEAD - SILL - 0.1) * chance(41, i));
        dots.push(Dot { at: [x, y, BACK + 0.045], r: 0.0045 + 0.0055 * chance(42, i).powi(2), c: mix([96, 170, 138], [226, 255, 244], 0.5 * chance(43, i) + 0.5 * flash) });
    }
    for i in 0..9u32 {
        let x = (chance(44, i) * 2.0 - 1.0) * (PANE - 0.1);
        let p = t * (0.22 + 0.25 * chance(45, i)) + 3.0 * chance(46, i);
        // It stops, and goes on.
        let y = HEAD - (p + 0.10 * (p * 9.0).sin()).rem_euclid(HEAD - SILL);
        for k in 0..5 {
            dots.push(Dot { at: [x + 0.012 * ((y + k as f32 * 0.05) * 14.0).sin(), y + 0.028 * k as f32, BACK + 0.045], r: 0.010 - 0.0016 * k as f32, c: [170, 236, 206] });
        }
    }
}

/// Lightning itself, out beyond the houses: which one it is, and how bright yet.
fn bolt(to: &mut Mesh, which: u32, bright: f32) {
    if bright < 0.12 {
        return;
    }
    let mut run: Vec<(f32, f32)> = vec![((chance(which, 50) * 2.0 - 1.0) * 1.6, 11.0)];
    for i in 0..16u32 {
        let (x, y) = run[run.len() - 1];
        run.push((x + (chance(which, 60 + i) - 0.5) * 1.25, y - 0.45 - 0.45 * chance(which, 80 + i)));
    }
    let (u, v) = ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
    let c = mix([150, 230, 200], [250, 255, 252], bright);
    to.extend(live::neon(&run, [0.0, 0.0, 14.0], u, v, 0.055 * bright + 0.012, [0.0, 0.0, -1.0], c));
    // What comes off it.
    for k in [4usize, 8] {
        let mut side = vec![run[k]];
        let way = if chance(which, 90 + k as u32) < 0.5 { -1.0 } else { 1.0 };
        for i in 0..6u32 {
            let (x, y) = side[side.len() - 1];
            side.push((x + way * 0.55 * chance(which, 100 + k as u32 * 8 + i), y - 0.35 * chance(which, 180 + k as u32 * 8 + i) - 0.12));
        }
        to.extend(live::neon(&side, [0.0, 0.0, 14.02], u, v, 0.024 * bright + 0.008, [0.0, 0.0, -1.0], c));
    }
}

/// Rings on the wet floor from a drip, `ago` seconds since it fell; and the drops it threw up.
fn dripped(to: &mut Mesh, at: V3, ago: f32, eye: V3, flash: f32, small: bool) {
    if !(0.0..1.3).contains(&ago) {
        return;
    }
    let n = if small { 10 } else { 40 };
    for k in 0..3 {
        let t = ago - 0.10 * k as f32;
        if t <= 0.0 {
            continue;
        }
        let r = 0.03 + 0.62 * out(t / 1.6);
        let w = 0.013 * (1.0 - t / 1.3).max(0.0).powf(1.5) / (1.0 + 0.6 * k as f32);
        for i in 0..n {
            let p = |i: usize, r: f32| { let (s, c) = (i as f32 / n as f32 * TAU).sin_cos(); add(at, [r * s, 0.002, r * c]) };
            let mid = ((i as f32 + 0.5) / n as f32 * TAU).cos();
            // Bright on the far side, where the window's in it.
            to.push(quad([p(i, r - w), p(i + 1, r - w), p(i + 1, r + w), p(i, r + w)], [0.0, 1.0, 0.0], color(mix([58, 104, 82], [206, 255, 232], (0.35 + 0.6 * mid.max(0.0)).min(1.0))).unlit()));
        }
    }
    if small || ago > 0.42 {
        return;
    }
    let mut bits = Vec::new();
    for i in 0..9u32 {
        let (s, c) = (i as f32 / 9.0 * TAU + chance(120, i)).sin_cos();
        let (fast, up) = (0.35 + 0.4 * chance(121, i), 1.1 + 0.9 * chance(122, i));
        let y = up * ago - 4.9 * ago * ago;
        if y > 0.0 {
            drop_of(&mut bits, add(at, [s * fast * ago, y, c * fast * ago]), 0.007 + 0.005 * chance(123, i), [0.0, 1.0, 0.0], 1.2, 6);
        }
    }
    wet_through(to, &bits, eye, flash);
}

/// Dust, that the light from the window catches: `t` seconds on.
fn dust(dots: &mut Vec<Dot>, n: u32, t: f32, bright: f32) {
    for i in 0..n {
        let drift = |k: u32| (t * (0.06 + 0.08 * chance(130 + k, i)) + TAU * chance(140 + k, i)).sin();
        let at = [(chance(150, i) * 2.0 - 1.0) * 2.3 + 0.2 * drift(0), 0.25 + 2.3 * chance(151, i) + 0.12 * drift(1), (chance(152, i) * 2.0 - 1.0) * 1.9 + 0.2 * drift(2)];
        dots.push(Dot { at, r: 0.0022 + 0.0028 * chance(153, i), c: mix([44, 84, 64], [206, 255, 228], bright * (0.25 + 0.75 * chance(154, i))) });
    }
}

// --- What's stopped in the air ----------------------------------------------------------------------------------------------------------------

/// The water that's left the glass: out of it at `from`, over to him, and stopped there, a hand's breadth from his nose (`to_him`). It leaves as a
/// sheet with thick edges, turning over as it goes; that tears into fingers, and each has let go of its drops.
fn thrown_water(bits: &mut Vec<Bit>, from: V3, way: V3, to_him: V3, fine: bool) {
    let (n, steps) = if fine { (12, 28) } else { (6, 8) };
    // It goes up and over, and falls a little.
    let across = sub(to_him, from);
    let path = |k: f32| -> V3 {
        let p = add(from, mul(across, k));
        add(add(p, [0.0, 0.34 * (k.min(1.1) * PI * 0.90).sin(), 0.0]), mul(way, 0.12 * (k.min(1.0) * PI).sin() * (1.0 - k)))
    };
    let long = norm(across);
    let side = norm(cross(long, [0.0, 1.0, 0.0]));
    let over = cross(side, long);
    // Something with a middle line, so wide and so thick there, lying over by an angle.
    let strip = |bits: &mut Vec<Bit>, at: &dyn Fn(f32) -> V3, of: &dyn Fn(f32) -> (f32, f32, f32)| {
        let rows: Vec<Vec<V3>> = (0..=steps).map(|i| {
            let k = i as f32 / steps as f32;
            let (p, q) = (at((k - 0.02).max(0.0)), at((k + 0.02).min(1.0)));
            let d = norm(sub(q, p));
            let s = norm(cross(d, over));
            let u = cross(s, d);
            let (wide, thick, lies) = of(k);
            let (ls, lc) = lies.sin_cos();
            let (a, b) = (add(mul(s, lc), mul(u, ls)), sub(mul(u, lc), mul(s, ls)));
            let mid = at(k);
            (0..n).map(|j| {
                let (sn, c) = (j as f32 / n as f32 * TAU).sin_cos();
                // Thin in its middle, and round at both edges.
                let lip = thick * (0.45 + 0.55 * c.abs().powi(2)).max(0.05);
                add(mid, add(mul(a, c * wide), mul(b, sn * lip)))
            }).collect()
        }).collect();
        let begun = bits.len();
        sheet(bits, &rows, true, |_, _| ([0; 3], [0; 3], 0.0));
        // Facing out, whichever way round it was built.
        let mids: Vec<V3> = rows.iter().map(|r| mul(r.iter().fold([0.0; 3], |a, p| add(a, *p)), 1.0 / n as f32)).collect();
        for (i, b) in bits[begun..].iter_mut().enumerate() {
            let mid = mids[(i / n).min(mids.len() - 1)];
            if dot(b.n, sub(mul(add(b.pts[0], b.pts[2]), 0.5), mid)) < 0.0 {
                b.n = mul(b.n, -1.0);
            }
        }
    };
    strip(bits, &|k| path(0.80 * k), &|k| {
        let lump = 1.0 + 0.16 * (k * 21.0).sin() + 0.10 * (k * 37.0 + 1.0).sin();
        (lerp(0.046, 0.125, smooth(k)) * lump * (1.0 - 0.55 * smooth(span(k, 0.86, 0.14))), lerp(0.044, 0.012, smooth(span(k, 0.0, 0.8))) * lump, 0.5 + 1.5 * k)
    });
    let fingers = if fine { 13 } else { 4 };
    for f in 0..fingers {
        let u = f as u32;
        let leaves = 0.34 + 0.34 * chance(201, u);
        let reach = (if f < 6 { 0.99 } else { 0.80 + 0.12 * chance(203, u) }) - leaves;
        let a = f as f32 * 2.399;
        let far = 0.09 + 0.17 * chance(204, u);
        let (out_s, out_u) = (a.cos() * far, a.sin() * far * 0.9);
        let at = move |k: f32| -> V3 {
            let spread = 0.25 * k + 0.75 * k.powf(1.6);
            add(path(leaves + reach * k), add(mul(side, out_s * spread + 0.010 * (k * 9.0 + a).sin() * k), mul(over, out_u * spread - 0.07 * k * k)))
        };
        let base = 0.027 * (0.65 + 0.6 * chance(206, u));
        // It thins, and is thick again where it's about to let go, and ends in a round one.
        strip(bits, &at, &|k| {
            let neck = base * (1.0 - 0.74 * k.powf(0.6)) * (1.0 + 0.40 * (k * 17.0 + a).sin() * k);
            let bead = (0.017 + 0.008 * chance(207, u)) * (1.0 - ((k - 0.93) / 0.068).powi(2)).max(0.0).sqrt();
            let w = neck.max(bead) * if k >= 1.0 { 0.05 } else { 1.0 };
            (w, w, 0.0)
        });
        // What it's let go of, further on.
        for i in 0..if fine { 3u32 } else { 1 } {
            let k = 1.05 + 0.07 * i as f32 + 0.03 * chance(208 + i, u);
            let p = add(at(1.0), mul(sub(at(1.0), at(0.90)), (k - 1.0) * 9.0));
            drop_of(bits, p, 0.013 - 0.003 * i as f32, sub(at(1.0), at(0.9)), 1.25, if fine { 8 } else { 5 });
        }
    }
    // And the rest of it.
    for i in 0..if fine { 70u32 } else { 10 } {
        let k = 0.10 + 0.90 * chance(210, i).powf(0.75);
        let a = TAU * chance(211, i);
        let r = (0.08 + 0.30 * chance(212, i)) * (0.3 + 0.8 * k);
        let at = add(path(k), add(mul(side, a.cos() * r), mul(over, a.sin() * r - 0.03)));
        let big = 0.0050 + 0.0140 * chance(213, i).powi(3);
        drop_of(bits, at, big, add(long, mul(over, 0.6 * (chance(214, i) - 0.5))), 1.0 + 0.7 * chance(215, i).powi(2), if big > 0.009 { 8 } else { 5 });
    }
}

/// `bits`, which are water.
fn wet_through(to: &mut Mesh, bits: &[Bit], eye: V3, flash: f32) {
    for b in bits {
        let mid = mul(add(b.pts[0], b.pts[2]), 0.5);
        let e = norm(sub(eye, mid));
        if dot(b.n, e) > -0.1 {
            to.push(Face { pts: b.pts, n: b.n, mat: color(through(b.n, e, flash)).unlit(), obj: b.pts, id: 0 });
        }
    }
}

/// A crown of water, as a drop leaves one where it lands: at `at`, `r` across, and `tall`.
fn crown(all: &mut Vec<Bit>, at: V3, r: f32, tall: f32, fine: bool) {
    let (points, n, m) = if fine { (9, 45, 6) } else { (5, 10, 3) };
    let p = |i: usize, k: f32| -> V3 {
        let a = i as f32 / n as f32 * TAU;
        // Up to a point, and down between.
        let point = (0.5 + 0.5 * (a * points as f32 + 0.8 * (a * 2.0).sin()).cos()).powf(1.7);
        let high = tall * (0.40 + 0.60 * point) * (0.85 + 0.3 * rough(a * 1.5, 0.5, 220));
        let out = r * (0.80 + 0.42 * k * k + 0.10 * k * point);
        let (s, c) = a.sin_cos();
        add(at, [out * s, high * k, out * c])
    };
    let rows: Vec<Vec<V3>> = (0..=m).map(|j| (0..n).map(|i| p(i, 1.0 - j as f32 / m as f32)).collect()).collect();
    let mut bits = Vec::new();
    sheet(&mut bits, &rows, true, |_, _| ([0; 3], [0; 3], 0.0));
    // Both its sides: it's thin.
    let inner: Vec<Bit> = bits.iter().map(|b| Bit { n: mul(b.n, -1.0), ..*b }).collect();
    all.extend(bits);
    all.extend(inner);
    for i in 0..points {
        let u = i as u32;
        let a = i as f32 / points as f32 * TAU;
        let (s, c) = a.sin_cos();
        let high = tall * (1.08 + 0.5 * chance(221, u));
        drop_of(all, add(at, [r * 1.36 * s, high, r * 1.36 * c]), 0.010 + 0.007 * chance(222, u), [0.0, 1.0, 0.0], 1.2, 8);
    }
}

// --- Who's in it ----------------------------------------------------------------------------------------------------------------------------

/// `q`, let down (or up) until the foot of it is on a seat that high.
fn sits(q: &mut Squeak, seat: f32) {
    let foot = joints(q).root.p([0.0, 0.162, 0.0])[1];
    q.at[1] += seat - foot;
}

/// Him in his chair, his hands on his knees. He doesn't move, but for what he's asked to.
fn he_sits() -> Squeak {
    let mut q = rest(his().p([0.0, 0.0, -0.07]), his().facing);
    q.scale = HIS;
    q.legs = [Leg { swing: 1.3, splay: 0.1, knee: 1.2, tap: 0.0 }; 2];
    q.arms = [([0.06, -0.21, -0.22], [1.0, -0.3, 0.3]), ([-0.06, -0.21, -0.22], [-1.0, -0.3, 0.3])];
    q.nod = 0.03;
    sits(&mut q, SEAT);
    q
}

/// The same, with both his paws out.
fn offers() -> Squeak {
    let mut q = he_sits();
    q.arms = [([-0.038, -0.020, -0.355], [1.0, -0.9, 0.1]), ([0.038, -0.020, -0.355], [-1.0, -0.9, 0.1])];
    q.nod = 0.10;
    q
}

/// How much bigger his paws are than they'd be: they're held out to us.
const BIG: f32 = 1.32;

/// Both of them open.
fn open_paws(small: bool) -> Vec<Bit> {
    let mut all = Vec::new();
    let j = joints(&offers());
    for (side, out) in [(0, 1.0), (1, -1.0)] {
        paw(&mut all, &palm(&j, side, BIG, 0.42), out, 1.0, !small);
    }
    all
}

/// How much lightning there is, all the while it's stopped.
const HELD: f32 = 0.62;

/// `m` as it's in the floor, in the light there is.
fn in_floor(to: &mut Mesh, m: &Mouse, level: Level, light: &[[f32; 3]; 6], lamps: &[Spot]) {
    let mut l = Lamps::default();
    lamps.iter().for_each(|s| l.add(*s));
    let down = |p: V3| [p[0], -p[1], p[2]];
    for f in built(m, level, false) {
        let mid = mul(add(f.pts[0], f.pts[2]), 0.5);
        let c = if f.mat.lit { lit_at(f.mat.color, mid, f.n, light, &l) } else { f.mat.color };
        let pts = f.pts.map(down);
        to.push(Face { pts, n: down(f.n), mat: color(shade(c, 0.42)).unlit(), obj: pts, id: 0 });
    }
}

/// Somebody who only turns his head: he's made once, looking straight ahead, and again only when something of his changes; and for each picture
/// his head's turned, and his neck as much as it goes with it.
#[derive(Default)]
struct Turns {
    made: Mesh,
    of: Option<Mouse>,
    /// How far each corner of each face goes with his head: all the way, or not at all, or some.
    goes: Vec<[f32; 4]>,
}

impl Turns {
    fn turned(&mut self, to: &mut Mesh, m: &Mouse, eye: V3) {
        let ahead = |yaw: f32| Mouse { pose: Squeak { yaw, nod: 0.0, ..m.pose }, ..m.clone() };
        let straight = ahead(0.0);
        let as_made = joints(&straight.pose).head;
        if self.of.as_ref() != Some(&straight) {
            self.made = built(&straight, Level::Face, true);
            self.of = Some(straight);
        }
        if self.goes.len() != self.made.len() {
            let aside = ahead(0.6);
            let way = carried(&as_made, &joints(&aside.pose).head);
            let there = built(&aside, Level::Face, true);
            self.goes = self.made.iter().zip(&there).map(|(a, b)| std::array::from_fn(|i| {
                let all = sub(way.p(a.pts[i]), a.pts[i]);
                (dot(sub(b.pts[i], a.pts[i]), all) / dot(all, all).max(1e-9)).clamp(0.0, 1.0)
            })).map(|all: [f32; 4]| all.map(|k| if k > 0.8 { 1.0 } else { k })).collect();
        }
        let way = carried(&as_made, &joints(&m.pose).head);
        for (f, goes) in self.made.iter().zip(&self.goes) {
            let pts: [V3; 4] = std::array::from_fn(|i| if goes[i] <= 0.0 { f.pts[i] } else { lerp3(f.pts[i], way.p(f.pts[i]), goes[i]) });
            let n = if goes[0] + goes[2] > 1.0 { norm(way.v(f.n)) } else { f.n };
            let e = sub(eye, pts[0]);
            if dot(n, e) > -0.3 * live::length(e) {
                to.push(Face { pts, n, obj: pts, id: 60, ..*f });
            }
        }
    }
}

/// What takes a point that's with `from` to where it is with `to`.
fn carried(from: &Xf, to: &Xf) -> Xf {
    let col = |x: &Xf, j: usize| [x.m[0][j], x.m[1][j], x.m[2][j]];
    let s2 = dot(col(from, 0), col(from, 0)).max(1e-9);
    // The way back, then there.
    let back = [0, 1, 2].map(|j| mul(col(from, j), 1.0 / s2));
    let back = Xf { m: back, t: [0, 1, 2].map(|j| -dot(back[j], from.t)) };
    back.then(*to)
}

/// Where the glass is when it's all stopped: Dennis's foot caught it.
fn knocked() -> Xf {
    frame([0.30, 0.98, -0.16], [0.25, 0.45, -1.0], [-0.90, 0.42, 0.10], 1.0)
}

/// The water that's come out of it, and what's come through the ceiling: a string of drops, and the crown that the first of them left.
fn splash(small: bool) -> Vec<Bit> {
    let mut all = Vec::new();
    let x = knocked();
    let nose = joints(&he_sits()).head.p([0.0, 0.80, -0.44]);
    thrown_water(&mut all, x.p([0.0, HIGH * 0.72, 0.0]), x.v([0.0, 1.0, 0.0]), nose, !small);
    crown(&mut all, PUDDLE, 0.085, 0.13, !small);
    for i in 0..7u32 {
        let y = 0.34 + 0.43 * i as f32 + 0.1 * chance(230, i);
        drop_of(&mut all, add(PUDDLE, [0.006 * (chance(231, i) - 0.5), y, 0.0]), 0.014 + 0.006 * chance(232, i), [0.0, 1.0, 0.0], 1.35, if small { 5 } else { 10 });
    }
    all
}

/// Dennis in his: right at the back of it, his legs straight out, and still on the seat. His feet go, one and then the other, a beat to each.
fn dennis_sits(beats: f32) -> Squeak {
    let mut q = rest(dennis_s().p([0.0, 0.0, 0.05]), dennis_s().facing);
    let kick = |k: f32| 0.20 * (1.0 - (2.0 * (k.rem_euclid(1.0)) - 1.0).abs()).powf(1.4);
    let (a, b) = (kick(beats / 2.0 + 0.1), kick(beats / 2.0 + 0.6));
    q.legs = [Leg { swing: 1.42 + a, splay: 0.26, knee: 0.0, tap: -0.35 }, Leg { swing: 1.42 + b, splay: 0.26, knee: 0.0, tap: -0.35 }];
    q.arms = [([0.05, -0.22, -0.10], [1.0, -0.2, 0.6]), ([-0.05, -0.22, -0.10], [-1.0, -0.2, 0.6])];
    q.ears = 0.2;
    sits(&mut q, SEAT + 0.042);
    q
}

/// Dennis, as he is.
fn dennis(pose: Squeak, detail: Detail, more: &[Prop]) -> Mouse {
    let mut props = vec![Prop::Sweatband(BAND)];
    props.extend_from_slice(more);
    Mouse { pose, fur: crate::mice::FUR, detail, props }
}

/// And him, in his coat, for whoever's at `eye`; with his glasses, unless what's in them is to be put there after.
fn him(pose: Squeak, detail: Detail, eye: V3, glasses: bool) -> Mouse {
    let mut props = vec![coat::seated(18, 38, 38, pose.at, eye)];
    if glasses {
        props.push(coat::lenses_for(0, pose.at, eye));
    }
    Mouse { pose, fur: coat::FUR, detail, props }
}

/// Him again, for `Turns`: as fine as he can be, but his coat no finer than it needs. His glasses are made with his head straight, so they're made
/// for somebody who's as far round from that as `eye` is from where he looks.
fn him_there(pose: Squeak, eye: V3) -> Mouse {
    let back = carried(&joints(&pose).head, &joints(&Squeak { yaw: 0.0, nod: 0.0, ..pose }).head);
    let props = vec![coat::seated_there(18, 38, 38, pose.at, eye), coat::lenses_for(0, pose.at, back.p(eye))];
    Mouse { pose, fur: coat::FUR, detail: Detail::Face, props }
}

/// A mouse as fine as can be however small it is in the picture, but for what of it faces away from `eye`; `id`, for its outline.
fn finest(to: &mut Mesh, m: &Mouse, eye: V3, id: u16) {
    to.extend(built(m, Level::Face, true).into_iter().filter(|f| { let e = sub(eye, f.pts[0]); dot(f.n, e) > -0.3 * live::length(e) }).map(|f| Face { id, ..f }));
}

/// A pill in a paw of Dennis's.
fn held_by(to: &mut Mesh, j: &Joints, side: usize, gel: Gel, light: V3, eye: V3, flash: f32) {
    let x = &j.hands[side];
    let at = x.p([0.0, 0.058, -0.020]);
    pill(to, at, x.v([if side == 0 { 1.0 } else { -1.0 }, 0.12, 0.5]), 1.05 * j.s, gel, light, eye, flash, 20);
}

// --- What's in his glasses --------------------------------------------------------------------------------------------------------------------

/// What's before him, for his glasses: Dennis, leaning in, his chair behind him, and what's held out to him; or, `far`, all the way over there, in a
/// chair that's too big, with the window beside him. It's laid out before a glass at the middle of it all that looks along -z, in the colors it
/// has there.
fn before_him(far: bool) -> Mesh {
    let mut l = Lamps::default();
    let light: V3 = [0.5, 0.9, 0.3];
    let away = if far { -1.32 } else { -0.76 };
    l.add(lamp(light, [0.0, 0.0, away], [255, 250, 226], if far { 1.9 } else { 1.55 }, 60.0, 9.0));
    l.add(lamp([-1.2, 0.5, away - 0.64], [0.0, 0.0, away], [130, 255, 206], 1.6, 60.0, 9.0));
    let mut world = Mesh::new();
    let mut d = rest([0.0, if far { -0.74 } else { -0.79 }, away], PI);
    d.ears = 0.7;
    d.nod = 0.06;
    d.arms = [([0.03, -0.24, -0.10], [1.0, -0.2, 0.6]), ([-0.03, -0.24, -0.10], [-1.0, -0.2, 0.6])];
    if far {
        d.legs = [Leg { swing: 1.4, splay: 0.3, knee: 0.0, tap: -0.2 }; 2];
    }
    world.extend(built(&dennis(d, Detail::Hero, &[]), Level::Hero, true));
    let chair = Stands { at: [0.0, if far { -1.06 } else { -1.22 }, away - if far { 0.02 } else { 0.44 }], facing: PI };
    shone(&mut world, &stood(&wing_chair(3), &chair), [0.0; 3], &[(light, 0.8)], 1.0, false, None);
    if !far {
        for (side, gel) in [(1.0f32, RED), (-1.0, BLUE)] {
            let x = frame([0.185 * side, -0.165, -0.42], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0], 1.16);
            let mut paws = Vec::new();
            paw(&mut paws, &x, side, 1.0, false);
            shone(&mut world, &paws, [0.0; 3], &[(light, 0.8)], 1.0, false, None);
            pill(&mut world, x.p([0.0, 0.0325 + HALF * 1.1, -0.006]), x.v([0.8, 0.0, 0.5 * side]), 1.35, gel, light, [0.0; 3], 0.35, 14);
        }
    }
    for f in &mut world {
        f.mat = color(if f.mat.lit { lit_at(f.mat.color, f.pts[0], f.n, &AROUND, &l) } else { f.mat.color }).unlit();
    }
    if far {
        // The window, over to one side, with its bars.
        for i in 0..3 {
            for j in 0..5 {
                let (x, y) = (-2.0 + 0.40 * i as f32, -0.45 + 0.36 * j as f32);
                world.push(quad([[x, y, -2.2], [x + 0.35, y, -2.2], [x + 0.35, y + 0.31, -2.2], [x, y + 0.31, -2.2]], [0.0, 0.0, 1.0], color(mix([96, 176, 144], [206, 255, 234], j as f32 / 4.0)).unlit()));
            }
        }
        // The floor, in squares.
        for i in -5..5i32 {
            for j in 0..7i32 {
                if (i + j) & 1 == 0 {
                    let (x, z) = (i as f32 * 0.5, -0.5 - j as f32 * 0.5);
                    world.push(quad([[x, -1.06, z], [x + 0.5, -1.06, z], [x + 0.5, -1.06, z - 0.5], [x, -1.06, z - 0.5]], [0.0, 1.0, 0.0], color([96, 122, 100]).unlit()));
                }
            }
        }
    }
    world
}

/// `world` (`before_him`) as it's in both his glasses, turned for each to be in the middle of it, for somebody at `eye`.
fn in_them(world: &[Face], j: &Joints, eye: V3) -> [Vec<coat::Shown>; 2] {
    [0, 1].map(|side| {
        let x = coat::lens(j, side, 0.0);
        let (heart, back) = (x.t, norm([x.m[0][2], x.m[1][2], x.m[2][2]]));
        // The way it's seen that the middle of the glass shows.
        let e = norm(sub(eye, heart));
        let n = mul(back, -1.0);
        let way = norm(sub(mul(n, 2.0 * dot(n, e)), e));
        let f = frame(heart, way, [0.0, 1.0, 0.0], HIS);
        let placed: Mesh = world.iter().map(|w| { let pts = w.pts.map(|p| f.p(p)); Face { pts, n: norm(f.v(w.n)), obj: pts, ..*w } }).collect();
        coat::seen_in(&x, eye, &placed, |f| f.mat.color)
    })
}

/// Both his glasses, and that in them.
fn glasses(to: &mut Mesh, shown: &[Vec<coat::Shown>; 2], eye: V3, j: &Joints, slipped: f32, flash: f32) {
    for (side, shown) in shown.iter().enumerate() {
        coat::on_glass(to, &coat::lens(j, side, slipped), eye, shown, |c| if flash > 0.0 { mix(c, MINT, 0.10 * flash) } else { c }, |d| {
            mix(mix([8, 18, 14], [112, 160, 136], smooth(span(d[1], -0.1, 1.2))), MINT, 0.4 * flash * smooth(span(d[1], -0.3, 1.0)))
        }, 40 + side as u16);
    }
}

// --- The place ------------------------------------------------------------------------------------------------------------------------------

/// When each shot ends, in seconds: the room, him, the glass, his paws, ages, both, all of it stopped; and the last one doesn't.
static ENDS: [f32; 7] = [3.0, 6.0, 10.0, 13.0, 16.0, 18.0, 20.5];
const ROOM: usize = 0;
const HIM: usize = 1;
const GLASS: usize = 2;
const PAWS: usize = 3;
const AGES: usize = 4;
const BOTH: usize = 5;
const STILL: usize = 6;
const AWAKE: usize = 7;

pub(super) struct Green {
    small: bool,
    /// The room; the same without its walls; and with what's in their place when it's all stopped.
    fixed: Mesh,
    open: Mesh,
    still: Mesh,
    painted: Sheet,
    /// The signs, and only where their strokes are.
    signs: Sheet,
    strokes: Vec<u8>,
    /// Both chairs, as they are close to and from further off; and the table.
    chairs: [Vec<Bit>; 2],
    further: [Vec<Bit>; 2],
    table: Vec<Bit>,
    /// What's in his glasses, close to and far off (`before_him`).
    near: [Vec<coat::Shown>; 2],
    far: [Vec<coat::Shown>; 2],
    /// The water that's left the glass, and the crown on the floor.
    splash: Vec<Bit>,
    /// His paws, open.
    paws: Vec<Bit>,
    /// How much of `still` there was before Dennis was in it; and him, turning his head.
    held: Option<usize>,
    turns: Turns,
    /// What he wakes up to; and what Walt's brought.
    pods: Mesh,
    bass: Mesh,
    cuts: Cuts,
    /// When the last four kicks fell, and snares, the latest first; how many kicks there'd been; and how hard the last snare was.
    kicks: [f32; 4],
    snaps: [f32; 4],
    kicked: Option<u32>,
    snapped: f32,
    /// When lightning last struck near, and how many times it has.
    struck: f32,
    strikes: u32,
    /// The bands, eight of them: up at once, and down over a third of a second. And when that was.
    level: [f32; 8],
    was: f32,
}

/// What a shot goes by.
struct Now {
    shot: usize,
    /// Seconds into it, how far through it that is, and beats.
    into: f32,
    along: f32,
    beats: f32,
    /// Seconds into the video, and since the last four kicks and snares.
    at: f32,
    kicks: [f32; 4],
    snaps: [f32; 4],
    /// How much lightning there is, whether it's taken the walls with it, and how much there is of it far off.
    flash: f32,
    gone: bool,
    low: f32,
    /// How long it's all been stopped, if it has.
    stopped: Option<f32>,
    seed: u32,
}

/// What a picture of the room is of.
struct Seen {
    cam: Cam,
    mice: Vec<Mouse>,
    /// Those who are in `moving` already, and only wanted in the floor.
    below: Vec<Mouse>,
    moving: Mesh,
    dots: Vec<Dot>,
    /// Which chairs are there to be seen, his and Dennis's, and whether they're close.
    chairs: [bool; 2],
    close: bool,
    /// The glass: where it stands, how full it is, and whether it's close.
    glass: Option<(Xf, f32, bool)>,
    /// Another lamp, before whoever this is of: where it is, and what it's on.
    key: Option<(V3, V3, f32)>,
    front: f32,
    swing: (f32, f32),
    /// Whether what's outside's to be seen, and what's in the floor.
    window: bool,
    floor: bool,
    still: bool,
}

impl Seen {
    fn new(cam: Cam) -> Seen {
        Seen { cam, mice: Vec::new(), below: Vec::new(), moving: Vec::new(), dots: Vec::new(), chairs: [true; 2], close: false, glass: None, key: None, front: 0.09, swing: (0.0, 0.0), window: true, floor: true, still: false }
    }
}

/// The glass, standing where it stands.
fn on_the_table() -> Xf {
    frame([0.0, TABLE, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0], 1.0)
}

pub(super) fn new(small: bool) -> Green {
    let chair = wing_chair(if small { 0 } else { 2 });
    let far = wing_chair(if small { 0 } else { 1 });
    let table = table(small);
    let (signs, strokes) = signs();
    // Everything that's always there is in the floor too.
    let mut below = Mesh::new();
    for bits in [stood(&far, &his()), stood(&far, &dennis_s()), table.clone()] {
        below.extend(under(&bits).iter().map(|b| Face { pts: b.pts, n: b.n, mat: color(shade(b.c, 0.46)).bent(b.bend), obj: b.pts, id: 0 }));
    }
    let with = |mut m: Mesh| { m.extend(below.iter().copied()); m };
    let mut still = with(built_room(small, false));
    if !small {
        let mut bits = Vec::new();
        joinery(&mut bits, small, false);
        still.extend(bits.iter().map(|b| Face { pts: b.pts, n: b.n, mat: color(b.c).bent(b.bend), obj: b.pts, id: 0 }));
    }
    still.extend(dark_walls(true));
    walls_of_signs(&mut still, 3.7, &[0.95, 0.8, 0.6, 0.72, 0.5, 0.66, 0.42, 0.55], true, true);
    let mut g = Green {
        small,
        fixed: with(built_room(small, true)),
        open: { let mut m = with(built_room(small, false)); m.extend(dark_walls(false)); m },
        still,
        painted: painted(),
        signs,
        strokes,
        chairs: [stood(&chair, &his()), stood(&chair, &dennis_s())],
        further: [stood(&far, &his()), stood(&far, &dennis_s())],
        table,
        near: in_them(&before_him(false), &joints(&offers()), his().p([0.0, 1.71, -1.60])),
        far: in_them(&before_him(true), &joints(&he_sits()), his().p([-0.50, 1.36, -1.85])),
        splash: splash(small),
        paws: open_paws(small),
        held: None,
        turns: Turns::default(),
        pods: built_pods(small),
        bass: if small { Vec::new() } else { built_bass() },
        cuts: Cuts::new(&ENDS),
        kicks: [-9.0; 4],
        snaps: [-9.0; 4],
        kicked: None,
        snapped: 0.0,
        struck: -9.0,
        strikes: 0,
        level: [0.0; 8],
        was: 0.0,
    };
    g.forget();
    g
}

/// The signs where the walls were: at the back and at both sides, and, `all`, behind us as well; and in the floor.
fn walls_of_signs(to: &mut Mesh, t: f32, level: &[f32; 8], all: bool, window: bool) {
    const W: f32 = 0.150;
    let rows = (TALL / 0.200) as usize;
    let h = TALL / rows as f32;
    let (back, side) = ((WIDE * 2.0 / W) as usize, ((BACK + FRONT) / W) as usize);
    let (bw, sw) = (WIDE * 2.0 / back as f32, (BACK + FRONT) / side as f32);
    for (y, down, faint) in [(TALL, -h, false), (-TALL, h, true)] {
        let begun = to.len();
        wall_of_signs(to, [-WIDE, y, BACK], [bw, 0.0, 0.0], [0.0, down, 0.0], (back, rows), 100, t, level, 1.0, faint);
        if window {
            // Not where the window's still standing.
            let kept: Mesh = to.drain(begun..).filter(|f| { let m = mul(add(f.pts[0], f.pts[2]), 0.5); !(m[0].abs() < PANE + 0.02 && (SILL..HEAD).contains(&m[1].abs())) }).collect();
            to.extend(kept);
        }
        wall_of_signs(to, [-WIDE, y, -FRONT], [0.0, 0.0, sw], [0.0, down, 0.0], (side, rows), 200, t, level, 1.0, faint);
        wall_of_signs(to, [WIDE, y, BACK], [0.0, 0.0, -sw], [0.0, down, 0.0], (side, rows), 300, t, level, 1.0, faint);
        if all {
            wall_of_signs(to, [WIDE, y, -FRONT], [-bw, 0.0, 0.0], [0.0, down, 0.0], (back, rows), 400, t, level, 1.0, faint);
        }
    }
}

/// The light that's there anyway; and what `flash` of lightning makes of it.
const AROUND: [[f32; 3]; 6] = [[0.12, 0.17, 0.14], [0.10, 0.15, 0.12], [0.15, 0.22, 0.18], [0.05, 0.08, 0.06], [0.16, 0.24, 0.20], [0.13, 0.18, 0.14]];

fn around(flash: f32) -> [[f32; 3]; 6] {
    let mut a = AROUND;
    // It comes in at the window.
    for (way, k) in [(0, 0.16), (1, 0.16), (2, 0.10), (4, 0.85), (5, 0.05)] {
        for (v, c) in a[way].iter_mut().zip([0.78, 1.0, 0.92]) {
            *v += flash * k * c;
        }
    }
    a
}

/// The lamps, and where they are for what shines.
fn lights(flash: f32, swing: (f32, f32), key: Option<(V3, V3, f32)>) -> (Vec<Spot>, Vec<(V3, f32)>) {
    let (window, hung) = ([0.25, 3.1, 3.3], bulb(swing));
    let day = mix([150, 236, 200], [214, 255, 240], flash);
    let (at, on, strong) = key.unwrap_or(([0.3, 3.3, -2.6], [0.0, 0.7, 0.1], 0.62));
    let down = norm(sub(hung, HANGS));
    let lamps = vec![
        lamp(at, on, [240, 255, 218], strong, if key.is_some() { 34.0 } else { 46.0 }, 10.0),
        lamp(window, [0.0, 0.3, -0.9], day, 1.15 + 2.4 * flash, 44.0, 12.0),
        lamp(add(hung, mul(down, -0.02)), add(hung, down), [246, 255, 186], if key.is_some() { 0.80 } else { 1.15 }, 71.0, 6.0),
        // What the table and the floor give back of it.
        lamp([0.0, 0.05, 0.1], [0.0, 3.0, 0.1], [206, 240, 170], 0.30, 80.0, 4.5),
    ];
    (lamps, vec![(at, 0.75 * strong), (window, 0.75 + 0.9 * flash), (hung, 0.65)])
}

impl Place for Green {
    fn begin(&mut self, _seed: u32) {
        self.forget();
        self.cuts = Cuts::new(&ENDS);
    }

    fn draw(&mut self, s: &mut Stage, camera: &mut Camera, go: &Go) -> f32 {
        self.felt(go);
        let now = self.now(go);
        s.ground([3, 9, 6]);
        match now.shot {
            ROOM => self.room(s, camera, &now),
            HIM => self.furniture(s, camera, &now),
            GLASS => self.water(s, camera, &now),
            PAWS => self.paws(s, camera, &now),
            AGES => self.ages(s, camera, &now),
            BOTH => self.both(s, camera, &now),
            STILL => self.stopped(s, camera, &now),
            _ => self.awake(s, camera, &now),
        }
        if now.shot != AWAKE {
            graded(s);
        }
        s.corners(0.42);
        // They run down all of it as he goes, and off it again as he comes to.
        let (comes, goes) = match now.shot {
            STILL if now.stopped.is_none() => (span(now.along, 0.76, 0.22), 0.0),
            AWAKE => (1.0, span(now.into, 0.10, 0.75)),
            _ => (0.0, 0.0),
        };
        if comes > 0.0 && goes < 1.0 {
            self.covered(s, &now, comes, goes, go.over);
        }
        if now.shot == PAWS { smooth(span(now.into, 0.0, 0.2)) } else { 0.0 }
    }
}

impl Green {
    /// Nothing's been heard yet.
    fn forget(&mut self) {
        self.cuts = Cuts { long: self.cuts.long, ..Cuts::new(&ENDS) };
        (self.kicks, self.snaps, self.struck, self.strikes) = ([-9.0; 4], [-9.0; 4], -9.0, 0);
    }

    /// What's been heard: when the kicks and the snares fell, how loud the bands are, when lightning struck, and which shot it is by now.
    fn felt(&mut self, go: &Go) {
        let (cue, at) = (go.cue, go.at);
        if at < self.cuts.began - 0.5 || at < self.was - 0.5 {
            // Back to an earlier part of it.
            self.forget();
        }
        while self.cuts.shot < ENDS.len() && at > ENDS[self.cuts.shot] + 2.0 {
            // And on past the end of this one.
            self.cuts.shot += 1;
            self.cuts.began = ENDS[self.cuts.shot - 1];
        }
        let every = if self.cuts.long > 0.62 { 1 } else if self.cuts.long < 0.36 { 4 } else { 2 };
        let cut = self.cuts.goes(cue.beat, at, every);
        let mut kick = false;
        if self.kicked != Some(cue.kicks) {
            if self.kicked.is_some() && at - self.kicks[0] > 0.16 {
                self.kicks = [at, self.kicks[0], self.kicks[1], self.kicks[2]];
                kick = true;
            }
            self.kicked = Some(cue.kicks);
        }
        if cue.snap > self.snapped + 0.3 && at - self.snaps[0] > 0.30 {
            self.snaps = [at, self.snaps[0], self.snaps[1], self.snaps[2]];
        }
        self.snapped = cue.snap;
        // It strikes near on a kick (or, with none, when it likes), where there's a window to see it at, and not again for a good while.
        let quiet = at - self.kicks[0] > 2.5;
        let there = matches!(self.cuts.shot, ROOM | PAWS | AGES) && at - self.cuts.began > if self.cuts.shot == ROOM { 0.7 } else { 1.0 };
        if go.stopped.is_none() && there && !cut && (kick || quiet) && at - self.struck > 5.2 {
            self.struck = at;
            self.strikes += 1;
        }
        let gone = (at - self.was).clamp(0.0, 0.5);
        for (l, b) in self.level.iter_mut().zip(eight(&cue.bands)) {
            *l = b.max(*l - 3.0 * gone);
        }
        self.was = at;
    }

    fn now(&self, go: &Go) -> Now {
        let at = go.at;
        let into = (at - self.cuts.began).max(0.0);
        let ago = at - self.struck;
        // Up in a picture or two, and then down over a second and a half. Before his paws it's further off.
        let flash = if self.cuts.shot == PAWS { 0.38 } else { 1.0 } * if ago < 0.0 { 0.0 } else { smooth(span(ago, 0.0, 0.05)) * (-(ago - 0.05).max(0.0) * 2.4).exp() };
        let since = |all: [f32; 4]| all.map(|k| at - k);
        let (kicks, snaps) = (since(self.kicks), since(self.snaps));
        Now {
            shot: if go.stopped.is_some() { STILL } else { self.cuts.shot.min(AWAKE) },
            into,
            along: self.cuts.along(at),
            beats: into / self.cuts.long.max(0.1),
            at,
            kicks,
            snaps,
            flash: if flash < 0.01 { 0.0 } else { flash },
            gone: (0.0..0.62).contains(&ago),
            low: 0.55 * (-kicks[0].max(0.0) * 4.0).exp() * go.heat.min(1.0),
            stopped: go.stopped,
            seed: go.seed.wrapping_add(self.strikes),
        }
    }

    /// How far the lamp's swung: a little always, and more from every kick.
    fn swing(&self, now: &Now) -> (f32, f32) {
        let knock: f32 = now.kicks.iter().map(|k| rung(*k, 0.42, 1.1)).sum();
        (0.030 * (now.at * 1.9).sin() + 0.030 * knock, 0.022 * (now.at * 1.55 + 1.0).sin())
    }

    /// A picture of the room and of what's in it, on `s`.
    fn film(&self, s: &mut Stage, camera: &mut Camera, now: &Now, set: Seen) {
        let Seen { cam, mice, below, mut moving, mut dots, chairs, close, glass: stands, key, front, swing, window, floor, still } = set;
        let eye = cam.basis().0;
        let (lamps, from) = lights(now.flash, swing, key);
        let light = around(now.flash);
        let sight = Sight::of(&cam, s);
        for (bits, there) in if close { &self.chairs } else { &self.further }.iter().zip(chairs) {
            if there {
                shone(&mut moving, bits, eye, &from, if close { 0.85 } else { 1.0 }, close && !self.small, Some(&sight));
            }
        }
        if let Some((x, full, fine)) = stands {
            shone(&mut moving, &self.table, eye, &from, 1.0, false, Some(&sight));
            glass(&mut moving, &x, eye, full, &Rings { ago: now.kicks, lean: (0.0, 0.0) }, now.flash, fine && !self.small);
        }
        let gone = now.gone && !still;
        if window && gone {
            hanging(&mut moving, swing, eye, &from, self.small);
        } else if window {
            outside(&mut moving, &mut dots, if still { 11.3 } else { now.at }, now.flash, now.low, still, self.small);
            bolt(&mut moving, now.seed, now.flash);
            hanging(&mut moving, swing, eye, &from, self.small);
            if !still {
                let (cols, rows) = if self.small { (8, 6) } else { (22, 21) };
                let (w, h) = (PANE * 2.0 / cols as f32, (HEAD - SILL) / rows as f32);
                for (y, down, faint) in [(HEAD, -h, false), (-HEAD, h, true)] {
                    wall_of_signs(&mut moving, [-PANE, y, BACK + 0.09], [w, 0.0, 0.0], [0.0, down, 0.0], (cols, rows), 0, now.at, &self.level, 0.85, faint);
                }
            }
        }
        if gone {
            walls_of_signs(&mut moving, now.at, &self.level.map(|l| 0.35 + 0.65 * l), false, false);
        }
        if floor {
            // Whoever's here is in the floor too.
            for m in mice.iter().chain(&below) {
                in_floor(&mut moving, m, if self.small { Level::Low } else { Level::Mid }, &light, &lamps);
            }
            for ago in now.snaps {
                if !still {
                    dripped(&mut moving, PUDDLE, ago, eye, now.flash, self.small);
                }
            }
        }
        let fixed = if still { &self.still } else if gone { &self.open } else { &self.fixed };
        let lit = [0.94, 1.08, 0.88].map(|v| v * front);
        let shot = Shot { cam, fixed, moving, mice, around: light, sun: None, front: lit, floor: None, shadow: None, lamps, beams: 0, haze: 0.0, fog: None, screens: [Some(&self.painted), Some(&self.signs)], dots };
        camera.film(s, &shot);
        if window {
            // The lamp's own light, in the damp.
            if let Some((p, u)) = live::onto(&cam, s, bulb(swing)) {
                s.glow.spot(p, 0.75 * u, [0.13, 0.15, 0.08]);
                s.glow.spot(p, 0.20 * u, [0.30, 0.32, 0.20]);
            }
            s.develop();
        }
    }

    /// The signs, down the whole picture: how far down they've come, and how far they've gone again. In the middle of them there may be something to
    /// read (`over`).
    fn covered(&self, s: &mut Stage, now: &Now, comes: f32, goes: f32, over: bool) {
        let (w, h) = (s.w, s.h);
        let k = s.k;
        let (cw, ch) = if s.small() { (3.0, 4.0) } else { (SIGN.0 as f32 * k, SIGN.1 as f32 * k) };
        let (cols, rows) = ((w as f32 / cw).ceil() as usize, (h as f32 / ch).ceil() as usize);
        let small = s.small();
        let px = s.pixels_mut().as_chunks_mut::<4>().0;
        for c in 0..cols {
            let late = chance(400, c as u32);
            // Row by row, a column at a time.
            let to = (comes * 1.6 - 0.6 * late) * (rows as f32 + 1.0);
            let from = (goes * 1.6 - 0.6 * chance(401, c as u32)) * (rows as f32 + 1.0);
            for r in 0..rows {
                if (r as f32) >= to.floor() || (r as f32) < from.floor() {
                    continue;
                }
                let behind = (to - r as f32).min(if goes > 0.0 { r as f32 - from + 1.0 } else { 99.0 });
                let strong = if behind < 2.0 { 1.0 } else { 0.30 + 0.45 * chance(402, (c * 64 + r) as u32) };
                let n = (chance(403 + (now.at * (2.0 + 6.0 * chance(404, (c * 64 + r) as u32))) as u32, (c * 64 + r) as u32) * SIGNS.len() as f32) as usize % SIGNS.len();
                let lit = if behind < 2.0 { [224, 255, 232] } else { mix([24, 130, 74], [70, 240, 140], strong) };
                let (x0, y0) = ((c as f32 * cw) as usize, (r as f32 * ch) as usize);
                let (x1, y1) = ((((c + 1) as f32 * cw) as usize).min(w), (((r + 1) as f32 * ch) as usize).min(h));
                for y in y0..y1 {
                    for x in x0..x1 {
                        let m = if small {
                            if (x - x0) < 2 && (y - y0) < 3 { 0.7 } else { 0.0 }
                        } else {
                            let (u, v) = (((x as f32 / k) as usize).saturating_sub(c * SIGN.0).min(SIGN.0 - 1), ((y as f32 / k) as usize).saturating_sub(r * SIGN.1).min(SIGN.1 - 1));
                            self.strokes.get((n * SIGN.1 + v) * SIGN.0 + u).map_or(0.0, |m| f32::from(*m) / 255.0)
                        };
                        let o = mix(DARK, lit, m * if behind < 2.0 { 1.0 } else { 0.35 + 0.65 * strong });
                        px[y * w + x] = [o[2], o[1], o[0], 255];
                    }
                }
            }
        }
        if over && !small {
            let much = smooth(span(comes, 0.75, 0.2)) * (1.0 - smooth(span(goes, 0.15, 0.3)));
            if much > 0.0 {
                let (word, cap) = fitted(&LOUD, t::ITS_OVER.t(), 92.0, 40.0, 470.0, 0.02);
                let mid = s.middle();
                s.say(&word, (mid.0, 240.0 + cap / 2.0), cap, Set::Middle, faint([232, 255, 238], much));
            }
        }
    }

    /// The room, and the two of them in it.
    fn room(&mut self, s: &mut Stage, camera: &mut Camera, now: &Now) {
        let k = smooth(now.along.min(1.0) * 0.5 + 0.25) * 2.0 - 0.5;
        let shake = 0.006 * rung(now.kicks[0], 9.0, 7.0);
        let cam = looks([lerp(-0.26, 0.10, k), lerp(0.90, 1.04, k) + shake, lerp(-2.94, -2.68, k)], [0.0, 1.10 + shake, 0.3], 54.0);
        let eye = cam.basis().0;
        let mut set = Seen::new(cam);
        let mut d = dennis_sits(now.at / self.cuts.long.max(0.1));
        // He looks at the lamp when it goes, and at him.
        d.nod = -0.06;
        d.yaw = -0.05;
        set.mice = vec![him(he_sits(), Detail::Hero, eye, true), dennis(d, Detail::Hero, &[])];
        self.both_fine(camera, &mut set, eye);
        set.glass = Some((on_the_table(), 1.0, false));
        set.swing = self.swing(now);
        dust(&mut set.dots, if self.small { 0 } else { 90 }, now.at, 0.35 + 0.6 * now.flash);
        self.film(s, camera, now, set);
    }

    /// Both of them, he the first of `set`'s mice and Dennis the second: as fine as if they were close to, where there's a card to draw them.
    fn both_fine(&mut self, camera: &Camera, set: &mut Seen, eye: V3) {
        if self.small || !camera.on_card() || set.mice.len() < 2 {
            return;
        }
        set.below = std::mem::take(&mut set.mice);
        self.turns.turned(&mut set.moving, &him_there(set.below[0].pose, eye), eye);
        finest(&mut set.moving, &set.below[1], eye, 61);
    }

    /// Him. He could be part of the chair.
    fn furniture(&mut self, s: &mut Stage, camera: &mut Camera, now: &Now) {
        let h = his();
        let k = now.along.min(1.1);
        let cam = looks(h.p([lerp(-0.62, -0.40, k), 1.36, lerp(-1.95, -1.70, k)]), h.p([0.02, 1.16, -0.05]), 37.0);
        let eye = cam.basis().0;
        let q = he_sits();
        let j = joints(&q);
        let mut set = Seen::new(cam);
        glasses(&mut set.moving, &self.far, eye, &j, 0.0, now.flash);
        set.mice = vec![him(q, Detail::Face, eye, false)];
        set.chairs = [true, false];
        set.close = true;
        set.key = Some((h.p([1.3, 2.7, -1.6]), h.p([0.0, 0.95, -0.3]), 0.70));
        set.swing = self.swing(now);
        (set.window, set.floor) = (true, false);
        self.film(s, camera, now, set);
    }

    /// The glass, its water ringing with the thunder; and past it Dennis, whose feet don't reach.
    fn water(&mut self, s: &mut Stage, camera: &mut Camera, now: &Now) {
        let k = now.along.min(1.1);
        // Close down by the glass, so that it's big, and he isn't; and all of it over where the credits are.
        let cam = looks([lerp(-0.330, -0.290, k), TABLE + lerp(0.222, 0.210, k), lerp(-0.235, -0.205, k)], [0.50, TABLE + 0.088, 0.02], 58.0);
        let mut set = Seen::new(cam);
        let mut d = dennis_sits(now.at / self.cuts.long.max(0.1));
        d.nod = 0.10;
        set.mice = vec![dennis(d, Detail::Face, &[])];
        set.chairs = [false, true];
        set.glass = Some((on_the_table(), 1.0, true));
        set.key = Some(([-0.6, 2.6, -1.5], [1.0, 0.8, 0.0], 0.62));
        set.swing = self.swing(now);
        set.floor = false;
        self.film(s, camera, now, set);
    }

    /// Both paws out, one in each; and all of it again in both his glasses, small and bent, with Dennis in the middle.
    fn paws(&mut self, s: &mut Stage, camera: &mut Camera, now: &Now) {
        let h = his();
        let q = offers();
        let j = joints(&q);
        let k = smooth(now.along.min(1.0));
        let cam = looks(h.p([0.0, lerp(1.72, 1.69, k), lerp(-1.66, -1.54, k)]), h.p([0.0, 1.172, -0.38]), 33.0);
        let eye = cam.basis().0;
        let mut set = Seen::new(cam);
        let key = h.p([1.15, 2.7, -1.5]);
        let (_, from) = lights(now.flash, (0.0, 0.0), Some((key, h.p([0.0, 1.0, -0.3]), 0.68)));
        let mut paws = Vec::new();
        for (side, gel) in [(0usize, RED), (1, BLUE)] {
            // The red one on the first beat, and the blue one on the next.
            let opens = past(span(now.beats, side as f32 + 0.0, 0.55), 1.2);
            let x = palm(&j, side, BIG, 0.42);
            // Palms up, his thumbs are outside.
            let out = if side == 0 { 1.0 } else { -1.0 };
            if opens < 1.0 || now.beats < 1.6 {
                paw(&mut paws, &x, out, opens, !self.small);
            }
            let at = x.p([0.0, 0.0325 + HALF * 1.02, -0.006]);
            let a = -0.50f32 * out;
            // Each has its moment, on the beat, in turn.
            let turn = (now.beats - side as f32).rem_euclid(2.0);
            let glint = if now.beats > 2.0 { (-turn * 2.6).exp() } else { 0.0 };
            pill(&mut set.moving, at, x.v([a.cos(), 0.0, a.sin()]), HIS * BIG, gel, key, eye, glint, if self.small { 8 } else { 32 });
            under_pill(&mut set.moving, &x, (a.cos(), a.sin()), key, at, gel);
        }
        shone(&mut set.moving, if paws.is_empty() { &self.paws } else { &paws }, eye, &from, 1.0, false, None);
        glasses(&mut set.moving, &self.near, eye, &j, 0.0, now.flash);
        set.mice = vec![him(q, Detail::Face, eye, false)];
        set.chairs = [true, false];
        set.close = true;
        set.key = Some((key, h.p([0.0, 1.0, -0.3]), 0.68));
        set.front = 0.11;
        (set.window, set.floor) = (false, false);
        self.film(s, camera, now, set);
    }

    /// He takes ages. Nobody minds: one of them can't be seen to.
    fn ages(&mut self, s: &mut Stage, camera: &mut Camera, now: &Now) {
        let b = now.beats;
        let near = (2.0..4.0).contains(&b);
        let d = weighs(b);
        let j = joints(&d);
        let cam = if near {
            let n = dennis_s();
            looks(n.p([0.10, 1.12, -1.45]), n.p([0.0, 1.02, 0.0]), 33.0)
        } else {
            looks([lerp(0.02, 0.10, now.along), 1.18, -2.80], [0.06, 1.05, 0.0], 47.0)
        };
        let eye = cam.basis().0;
        let mut set = Seen::new(cam);
        let key = [0.2, 2.9, -2.2];
        // Which has which: they've changed over since.
        let swapped = (2.0..5.0).contains(&b);
        held_by(&mut set.moving, &j, 0, if swapped { BLUE } else { RED }, key, eye, 0.1);
        held_by(&mut set.moving, &j, 1, if swapped { RED } else { BLUE }, key, eye, 0.1);
        let q = he_sits();
        set.mice = vec![dennis(d, if near { Detail::Face } else { Detail::Hero }, &[])];
        if !near {
            cobwebs(&mut set.moving, &joints(&q), b);
            set.mice.insert(0, him(q, Detail::Hero, eye, true));
            self.both_fine(camera, &mut set, eye);
        }
        set.chairs = [!near, true];
        set.close = near;
        // It's drying up.
        set.glass = Some((on_the_table(), 1.0 - 0.13 * b.floor().clamp(0.0, 6.0), false));
        set.key = Some((key, if near { [1.2, 0.9, 0.0] } else { [0.0, 0.9, 0.0] }, 0.72));
        set.swing = self.swing(now);
        set.floor = !near;
        self.film(s, camera, now, set);
    }

    /// Both. And something of his does move.
    fn both(&mut self, s: &mut Stage, camera: &mut Camera, now: &Now) {
        // It's told in four, however many beats there are for it.
        let there = ((ENDS[BOTH] - ENDS[AGES]) / self.cuts.long.max(0.1)).round().clamp(1.0, 16.0);
        let b = now.beats * 4.0 / there;
        if b < 1.5 {
            let n = dennis_s();
            let cam = looks(n.p([0.12, 1.02, -1.55]), n.p([0.0, 1.10, 0.0]), 38.0);
            let eye = cam.basis().0;
            let mut d = dennis_sits(0.0);
            // Down, and up, and they're in the air.
            let (dip, up) = (smooth(span(b, 0.0, 0.4)), past(span(b, 0.42, 0.35), 1.4));
            let y = lerp(lerp(-0.05, -0.13, dip), 0.20, up);
            d.arms = [([0.04, y, -0.26 + 0.10 * up], [1.0, -0.6, 0.2]), ([-0.04, y, -0.26 + 0.10 * up], [-1.0, -0.6, 0.2])];
            d.nod = lerp(0.12, -0.50, up);
            d.jaw = smooth(span(b, 0.7, 0.5));
            d.ears = lerp(0.2, 1.0, up);
            let j = joints(&d);
            let mut set = Seen::new(cam);
            let key = n.p([-0.9, 2.6, -1.8]);
            let flown = (b - 0.62).max(0.0) * self.cuts.long.min(0.7);
            for (side, gel) in [(0usize, RED), (1, BLUE)] {
                if flown <= 0.0 {
                    held_by(&mut set.moving, &j, side, gel, key, eye, 0.2);
                } else {
                    let from = j.hands[side].p([0.0, 0.058, -0.02]);
                    let at = add(from, [0.0, 2.6 * flown - 3.2 * flown * flown, 0.0]);
                    let (s, c) = (flown * 11.0 + side as f32).sin_cos();
                    pill(&mut set.moving, at, n.v([c, s, 0.3]), 1.05, gel, key, eye, 0.3, 20);
                }
            }
            set.mice = vec![dennis(d, Detail::Face, &[Prop::Lids(0)])];
            set.chairs = [false, true];
            set.close = true;
            set.key = Some((key, n.p([0.0, 0.9, 0.0]), 0.75));
            set.floor = false;
            self.film(s, camera, now, set);
            return;
        }
        let h = his();
        let cam = looks(h.p([0.02, 1.68, -1.42]), h.p([0.0, 1.285, -0.2]), 31.0);
        let eye = cam.basis().0;
        let mut q = he_sits();
        q.nod = 0.06;
        let slipped = past(span(b, 1.95, 0.22), 1.0);
        let j = joints(&q);
        let mut set = Seen::new(cam);
        glasses(&mut set.moving, &self.near, eye, &j, slipped, now.flash);
        // He blinks, once.
        q.blink = hop(span(b, 2.45, 0.30));
        let mut m = him(q, Detail::Face, eye, false);
        m.props.push(Prop::Lids(lerp(30.0, 0.0, smooth(span(b, 2.0, 0.2))) as u8));
        set.mice = vec![m];
        set.chairs = [true, false];
        set.close = true;
        set.key = Some((h.p([1.0, 2.7, -1.5]), h.p([0.0, 1.2, -0.2]), 0.78));
        set.front = 0.11;
        (set.window, set.floor) = (false, false);
        self.film(s, camera, now, set);
    }

    /// Everything's stopped: the rain, the dust, Dennis, halfway out of his chair, the two of them over his open mouth, and the water, a hand's
    /// breadth from a nose that hasn't moved. Only the camera goes on, round them, and he turns to keep it in his glasses.
    fn stopped(&mut self, s: &mut Stage, camera: &mut Camera, now: &Now) {
        // Round and round for as long as the song's stopped; or through a good half of it, on the beat.
        let a = match now.stopped {
            Some(t) => -0.75 + 0.42 * t,
            None => { let b = now.beats; let step = b.floor() + smooth(b.fract()) * 0.55 + b.fract() * 0.45; -0.95 + 0.40 * step }
        };
        let (sn, c) = a.sin_cos();
        // It goes over the backs of the chairs, and low before them.
        let over = smooth(span(sn.abs(), 0.45, 0.45));
        let eye = [lerp(2.45, 2.25, over) * sn, lerp(1.02 + 0.10 * c, 2.78, over), if c > 0.0 { -2.30 * c } else { -2.0 * c }];
        let cam = looks(eye, [-0.10 * sn, lerp(1.14, 0.92, over), 0.0], lerp(55.0, 48.0, over));
        let mut set = Seen::new(cam);
        let n = dennis_s();
        let mut d = rest(n.p([0.02, 0.62, -0.42]), n.facing);
        d.tip = 0.30;
        d.legs = [Leg { swing: 1.25, splay: 0.45, knee: 0.35, tap: -0.3 }, Leg { swing: 0.55, splay: 0.35, knee: 0.9, tap: 0.3 }];
        d.arms = [([0.27, 0.20, -0.02], [1.0, -0.4, 0.4]), ([-0.27, 0.13, 0.05], [-1.0, -0.4, 0.4])];
        d.nod = -0.42;
        d.jaw = 1.0;
        d.ears = 1.0;
        d.tail = 0.8;
        let j = joints(&d);
        let q = {
            let mut q = he_sits();
            // Where the camera is from him: he only turns his head, and only so far.
            let to = sub(eye, joints(&q).head.p([0.0, 0.8, 0.0]));
            let at = turn(to, [0.0, -q.facing, 0.0]);
            let yaw = (-at[0]).atan2(-at[2]);
            let far = yaw.abs();
            q.yaw = yaw.clamp(-1.25, 1.25) * (1.0 - smooth(span(far, 2.3, 0.8)));
            q.nod = 0.03 - 0.18 * over * (1.0 - smooth(span(far, 1.6, 0.8)));
            q
        };
        let light = [0.4, 2.6, 0.2];
        let mouth = j.head.p([0.0, 0.80, -0.34]);
        for (gel, off, way) in [(RED, [-0.06, 0.13, 0.02], [0.7, 0.6, 0.3]), (BLUE, [0.0, 0.27, -0.04], [-0.5, 0.75, 0.5])] {
            pill(&mut set.moving, add(mouth, off), way, 1.30, gel, light, eye, 0.45, if self.small { 8 } else { 22 });
        }
        let x = knocked();
        wet_through(&mut set.moving, &self.splash, eye, 0.5);
        dust(&mut set.dots, if self.small { 0 } else { 150 }, 3.0, 0.8);
        set.mice = vec![him(q, Detail::Hero, eye, true), dennis(d, Detail::Face, &[Prop::Lids(0)])];
        if camera.on_card() && !self.small {
            // They're as fine from over there as from here: with nothing else going on, it'd be seen if they changed. Dennis is as he is for as
            // long as it's stopped, so he's with what's kept; and he himself is, but for his head.
            set.mice[0] = him_there(q, eye);
            if self.held.is_none() {
                self.held = Some(self.still.len());
                let (lamps, _) = lights(HELD, set.swing, None);
                self.still.extend(built(&set.mice[1], Level::Face, true).into_iter().map(|f| Face { id: 61, ..f }));
                set.mice.iter().for_each(|m| in_floor(&mut self.still, m, Level::Mid, &around(HELD), &lamps));
            }
            self.turns.turned(&mut set.moving, &set.mice[0], eye);
            set.mice.clear();
        } else if let Some(n) = self.held.take() {
            self.still.truncate(n);
        }
        set.glass = Some((x, 0.16, true));
        set.still = true;
        set.front = 0.11;
        let held = Now { flash: HELD, low: 0.0, gone: false, kicks: [9.0; 4], snaps: [9.0; 4], ..*now };
        self.film(s, camera, &held, set);
    }
}

/// Dennis choosing, `b` beats in: how he is.
fn weighs(b: f32) -> Squeak {
    let mut d = dennis_sits(b * 0.5);
    let n = b.max(0.0).floor();
    let k = past(span(b - n, 0.0, 0.30), 1.3);
    // Each beat's another way to look at it: where each paw is (out, up, forward), and his head (chin, turned to his left, on one side).
    const WAYS: [[[f32; 3]; 3]; 8] = [
        [[0.04, -0.06, -0.27], [-0.04, -0.06, -0.27], [0.10, 0.0, 0.0]],
        [[0.06, 0.04, -0.27], [-0.05, -0.12, -0.27], [0.02, 0.42, 0.10]],
        [[0.05, -0.12, -0.27], [-0.06, 0.04, -0.27], [0.02, -0.42, -0.10]],
        [[-0.170, 0.000, -0.310], [-0.05, -0.12, -0.27], [0.18, 0.05, 0.0]],
        [[0.05, -0.12, -0.27], [0.170, 0.000, -0.310], [0.18, -0.05, 0.0]],
        [[0.16, 0.14, -0.10], [-0.05, -0.12, -0.27], [0.0, 0.12, 0.34]],
        [[0.05, -0.08, -0.29], [-0.05, -0.08, -0.29], [-0.16, 0.0, 0.0]],
        [[0.08, 0.00, -0.26], [-0.08, 0.00, -0.26], [0.0, 0.0, 0.22]],
    ];
    let (was, now) = (WAYS[(n.max(1.0) as usize - 1) % 8], WAYS[n as usize % 8]);
    let mixed = |a: [f32; 3], b: [f32; 3]| lerp3(a, b, k);
    d.arms = [(mixed(was[0], now[0]), [1.0, -0.8, 0.3]), (mixed(was[1], now[1]), [-1.0, -0.8, 0.3])];
    let h = mixed(was[2], now[2]);
    (d.nod, d.yaw, d.tilt) = (h[0], h[1], h[2]);
    // Two sniffs.
    if n == 3.0 || n == 4.0 {
        d.nod += 0.05 * ((b - n) * TAU * 2.0).sin().max(0.0);
    }
    d
}

/// What's grown on him since: webs from his ear to his chair and from his nose to his lap, more of them on every beat.
fn cobwebs(to: &mut Mesh, j: &Joints, b: f32) {
    let h = his();
    let (ear, nose) = (j.head.p([-0.16, 1.06, 0.0]), j.head.p([0.0, 0.77, -0.36]));
    let (wing, crest) = (h.p([-0.50, 1.62, -0.05]), h.p([-0.30, 2.02, 0.28]));
    let (knee, middle, chest) = (h.p([-0.22, 0.62, -0.52]), h.p([0.02, 0.66, -0.44]), h.p([0.06, 1.02, -0.36]));
    // A thread has no line round it: it takes the number of what it's before.
    let thread = |to: &mut Mesh, a: V3, b: V3, sag: f32, id: u16| {
        let p = |k: f32| add(lerp3(a, b, k), [0.0, -sag * 4.0 * k * (1.0 - k), 0.0]);
        for i in 0..6 {
            to.extend(rod(p(i as f32 / 6.0), p((i + 1) as f32 / 6.0), 0.0021, color([150, 190, 168]).unlit()).into_iter().map(|f| Face { id, ..f }));
        }
    };
    let n = b.max(0.0) as usize;
    let web = |to: &mut Mesh, o: V3, ends: &[V3], rounds: usize, id: u16| {
        for e in ends {
            thread(to, o, *e, 0.030, id);
        }
        for r in 1..=rounds {
            for two in ends.windows(2) {
                let k = r as f32 / (rounds + 1) as f32;
                thread(to, lerp3(o, two[0], k), lerp3(o, two[1], k), 0.05 * k, id);
            }
        }
    };
    if n >= 1 {
        web(to, ear, &[wing, lerp3(wing, crest, 0.5), crest], 2 * (n.min(4) - 1), 0);
    }
    if n >= 4 {
        web(to, nose, &[knee, middle, chest], 2 * (n.min(6) - 3), 60);
    }
}

// --- What he wakes up to ----------------------------------------------------------------------------------------------------------------------

/// The pods: how far round the wall of them the middle of it is from each, how far apart they are across it and up it, and how many each way.
const ROUND: f32 = 15.0;
const APIECE: (f32, f32) = (1.42, 1.62);
const PODS: (i32, i32) = (17, 13);
/// Half as wide as one is, half as long, how deep, and how far it leans back.
const POD: (f32, f32, f32) = (0.52, 0.70, 0.52);
const LEANS: f32 = 0.86;

const GEL: Rgb = [255, 92, 160];
const DEEP: Rgb = [30, 6, 18];

/// Where a pod is, `c` along from Dennis's and `r` up from it: the middle of what's in it, its foot before it and what's in it facing up its y.
fn pod_at(c: i32, r: i32) -> (Stands, Xf) {
    let a = c as f32 * APIECE.0 / ROUND;
    // Every other column's half a step up.
    let y = (r as f32 + if c & 1 != 0 { 0.5 } else { 0.0 }) * APIECE.1;
    let stands = Stands { at: [ROUND * a.sin(), y, ROUND * a.cos() - ROUND], facing: a };
    // Its open side's half up and half toward the middle of it all.
    let f = frame(stands.at, stands.v([0.0, -LEANS.cos(), -LEANS.sin()]), stands.v([0.0, LEANS.sin(), -LEANS.cos()]), 1.0);
    (stands, f)
}

/// What never changes of them: the shells, the pipes between, and, of those that are far off, whoever's in them.
fn built_pods(small: bool) -> Mesh {
    let mut out = Mesh::new();
    let put = |out: &mut Mesh, bits: &[Bit]| out.extend(bits.iter().map(|b| Face { pts: b.pts, n: b.n, mat: color(b.c).bent(b.bend), obj: b.pts, id: 0 }));
    let (cols, rows) = if small { (5, 4) } else { PODS };
    for c in -cols..=cols {
        let near_c = c.abs() <= 2;
        // A pipe up behind each column, with a collar at every pod.
        let (s, _) = pod_at(c, 0);
        let mut bits = Vec::new();
        let n = if near_c && !small { 14 } else { 5 };
        for (x, r) in [(0.0f32, 0.17f32), (0.36, 0.055), (-0.33, 0.07), (0.62, 0.04)] {
            if r < 0.1 && (small || c.abs() > 9) {
                continue;
            }
            let ring = |y: f32, r: f32| -> Vec<V3> { (0..n).map(|i| { let (sn, co) = (i as f32 / n as f32 * TAU).sin_cos(); let p = s.p([x + r * sn, 0.0, 1.02 - r * co]); [p[0], y, p[2]] }).collect() };
            let high = rows as f32 * APIECE.1 + 4.0;
            let mut all = vec![ring(high, r)];
            if near_c && r > 0.1 && !small {
                for k in (-8..=8i32).rev() {
                    let y = s.at[1] + k as f32 * APIECE.1 * 0.25;
                    all.extend([ring(y + 0.05, r), ring(y + 0.045, r + 0.035), ring(y - 0.045, r + 0.035), ring(y - 0.05, r)]);
                }
            }
            all.push(ring(-high, r));
            sheet(&mut bits, &all, true, |_, _| ([64, 34, 46], GEL, 0.0));
        }
        put(&mut out, &bits);
        for r in -rows..=rows {
            let near = near_c && r.abs() <= 2 && !small;
            let (stands, f) = pod_at(c, r);
            // Its shell: from the rim down round it.
            let (n, m) = if near { (40, 9) } else if c.abs() < 7 && !small { (14, 3) } else { (8, 2) };
            let rows: Vec<Vec<V3>> = (0..=m).map(|k| {
                let k = k as f32 / m as f32;
                let (sn, co) = (k * FRAC_PI_2 * 0.96).sin_cos();
                (0..n).map(|i| { let (a, b) = (-(i as f32) / n as f32 * TAU).sin_cos(); let rib = if near { 1.0 + 0.016 * (k * 34.0).sin() } else { 1.0 }; f.p([POD.0 * co * a * rib, -POD.2 * sn, POD.1 * co * b * rib]) }).collect()
            }).collect();
            let mut bits = Vec::new();
            sheet(&mut bits, &rows, true, |r, _| (if near && r % 2 == 1 { [58, 30, 44] } else { [76, 40, 56] }, [255, 170, 206], 0.0));
            // Its rim, round itself.
            let run: Vec<V3> = (0..=if near { 40 } else { 10 }).map(|i| { let (a, b) = (i as f32 / if near { 40.0 } else { 10.0 } * TAU).sin_cos(); f.p([POD.0 * a, 0.0, POD.1 * b]) }).collect();
            tube(&mut bits, &run, |_| 0.036, if near { 10 } else { 4 }, |_| ([176, 104, 128], [255, 220, 236], 0.0));
            if near {
                // What feeds it, from the pipe.
                let from = stands.p([0.10, 0.10, 0.90]);
                let to = f.p([0.30, 0.02, 0.62]);
                let run: Vec<V3> = (0..=14).map(|i| { let k = i as f32 / 14.0; add(lerp3(from, to, k), [0.0, 0.22 * (k * PI).sin(), 0.0]) }).collect();
                tube(&mut bits, &run, |i| if i % 2 == 0 { 0.030 } else { 0.024 }, 8, |_| ([48, 24, 34], GEL, 0.0));
            }
            put(&mut out, &bits);
        }
    }
    // And behind it all, nothing much.
    for i in 0..12 {
        let a = |i: usize| (i as f32 / 12.0 - 0.5) * 2.6;
        let p = |a: f32, y: f32| [(ROUND + 1.6) * a.sin(), y, (ROUND + 1.6) * a.cos() - ROUND];
        let (l, r) = (a(i), a(i + 1));
        out.push(quad([p(l, -26.0), p(r, -26.0), p(r, 26.0), p(l, 26.0)], [0.0, 0.0, -1.0], color([14, 3, 9]).unlit()));
    }
    out
}

/// What's in a pod, as bright as `k`: up to its rim, and round whoever's in it rings, `ring` of the way through one.
fn gel(to: &mut Mesh, f: &Xf, k: f32, ring: f32, fine: bool, eye: V3) {
    let up = norm(f.v([0.0, 1.0, 0.0]));
    let n = if fine { 40 } else { 8 };
    let p = |i: usize, r: f32| { let (a, b) = (i as f32 / n as f32 * TAU).sin_cos(); f.p([POD.0 * 0.97 * r * a, -0.045, POD.1 * 0.97 * r * b]) };
    if !fine {
        let c = mix(DEEP, GEL, k);
        for i in 0..n / 2 {
            to.push(quad([p(0, 0.0), p(2 * i, 1.0), p(2 * i + 1, 1.0), p(2 * i + 2, 1.0)], up, color(c).unlit()));
        }
        return;
    }
    const CIRCLES: usize = 16;
    for r in 0..CIRCLES {
        let (a, b) = (r as f32 / CIRCLES as f32, (r + 1) as f32 / CIRCLES as f32);
        for i in 0..n {
            let pts = [p(i, a), p(i + 1, a), p(i + 1, b), p(i, b)];
            let mid = mul(add(pts[0], pts[2]), 0.5);
            let e = norm(sub(eye, mid));
            let angle = (i as f32 + 0.5) / n as f32 * TAU;
            let wave = ((b * 26.0 - ring * TAU * 2.0).sin() * 0.30 + 0.12 * (angle * 5.0 + b * 9.0).sin()) * smooth(span(b, 0.25, 0.3));
            let bright = k * (0.80 + 0.35 * (1.0 - b)) + 0.20 * wave;
            let c = mix(mix([92, 8, 44], GEL, bright.clamp(0.0, 1.0)), [255, 214, 232], (0.75 * wave.max(0.0).powi(2) * 6.0 * (1.0 - dot(e, up).max(0.0))).min(0.7));
            to.push(quad(pts, up, color(c).unlit()));
        }
    }
}

/// What color whoever's in one is.
fn fur_of(who: u32) -> Rgb {
    [[176, 168, 172], [138, 124, 126], [226, 218, 218], [156, 124, 108], [104, 98, 106]][(chance(302, who) * 5.0) as usize % 5]
}

/// Whoever's in one a long way off: a head on the pink, with something over its ears, nodding.
fn far_sleeper(to: &mut Mesh, f: &Xf, c: Rgb, nod: f32, close: bool) {
    let h = frame(f.p([0.0, 0.10, 0.24]), f.v([0.0, 0.42 - nod, -1.0]), f.v([0.0, 1.0, 0.42 - nod]), 1.0);
    let n = if close { 9 } else { 6 };
    let mut bits = Vec::new();
    ball(&mut bits, |v| h.p([v[0] * 0.20, v[1] * 0.17, v[2] * 0.18]), n, |_| (c, c, 0.0));
    let belly = frame(f.p([0.0, -0.075, -0.14]), f.v([0.0, 0.0, -1.0]), f.v([0.0, 1.0, 0.0]), 1.0);
    ball(&mut bits, |v| belly.p([v[0] * 0.20, v[1] * 0.15, v[2] * 0.23]), n, |_| (c, c, 0.0));
    to.extend(bits.iter().map(|b| Face { pts: b.pts, n: b.n, mat: color(b.c).bent(b.bend), obj: b.pts, id: 0 }));
    let flat = |to: &mut Mesh, pts: [V3; 4], c: Rgb| to.push(quad(pts.map(|p| h.p(p)), h.v([0.0, 0.2, -1.0]), color(c)));
    for s in [-1.0f32, 1.0] {
        let e = |x: f32, y: f32| [s * (0.15 + x), 0.18 + y, 0.0];
        flat(to, [e(-0.10, -0.04), e(0.0, -0.11), e(0.10, -0.03), e(0.04, 0.10)], c);
        flat(to, [e(-0.06, -0.02), e(0.0, -0.07), e(0.065, -0.01), e(0.03, 0.06)].map(|p| [p[0], p[1], -0.01]), [232, 170, 176]);
        // The headphones' cups.
        flat(to, [[s * 0.17, -0.06, -0.10], [s * 0.225, -0.05, -0.04], [s * 0.225, 0.07, -0.04], [s * 0.17, 0.08, -0.10]], [12, 10, 14]);
    }
    flat(to, [[-0.040, -0.015, -0.292], [0.040, -0.015, -0.292], [0.036, -0.080, -0.292], [-0.036, -0.080, -0.292]], [255, 150, 160]);
    flat(to, [[-0.11, 0.03, -0.15], [0.11, 0.03, -0.15], [0.045, -0.065, -0.280], [-0.045, -0.065, -0.280]], shade(c, 1.08));
}

/// Walt's bass, standing up: its middle at the middle of its body, its front toward -z and its neck up y.
fn built_bass() -> Mesh {
    const DEPTH: f32 = 0.085;
    let mut bits = Vec::new();
    let bout = |y: f32, at: f32, wide: f32, tall: f32| wide * (1.0 - ((y - at) / tall).powi(2)).max(0.0).sqrt();
    let wide = |y: f32| bout(y, -0.155, 0.285, 0.265).max(bout(y, 0.215, 0.215, 0.205)).max(if (-0.10..0.20).contains(&y) { 0.165 } else { 0.012 });
    let arch = |x: f32, y: f32| -DEPTH - 0.040 * (1.0 - (x / wide(y).max(0.02)).powi(2)).max(0.0).sqrt();
    let (rows, across) = (30usize, 14usize);
    let high = |r: usize| 0.42 * (r as f32 / rows as f32 * PI).cos();
    let front: Vec<Vec<V3>> = (0..=rows).map(|r| { let y = high(r); (0..=across).map(|i| { let x = (i as f32 / across as f32 * 2.0 - 1.0) * wide(y); [x, y, arch(x, y)] }).collect() }).collect();
    // Pale in the middle and dark at the edge.
    sheet(&mut bits, &front, false, |r, i| {
        let (x, y) = (((i as f32 + 0.5) / across as f32 * 2.0 - 1.0).abs(), (high(r) / 0.42).abs());
        (mix([232, 138, 52], [96, 34, 12], smooth(span(x.max(y), 0.45, 0.55))), [0; 3], 0.0)
    });
    let mut out: Mesh = bits.iter().map(|b| Face { pts: b.pts, n: b.n, mat: color(b.c).bent(b.bend), obj: b.pts, id: 0 }).collect();
    for r in 0..rows {
        let (y0, y1) = (high(r), high(r + 1));
        for s in [-1.0f32, 1.0] {
            let (a, b) = (s * wide(y0), s * wide(y1));
            let n = norm([y0 - y1, b - a, 0.0]);
            out.push(quad([[a, y0, -DEPTH], [b, y1, -DEPTH], [b, y1, DEPTH], [a, y0, DEPTH]], if n[0] * s < 0.0 { mul(n, -1.0) } else { n }, color([124, 50, 18])));
        }
    }
    let ink = color([20, 12, 12]);
    for s in [-1.0f32, 1.0] {
        // The holes in it.
        let run = [(0.088f32, 0.085f32), (0.074, 0.060), (0.094, 0.000), (0.114, -0.060), (0.100, -0.085)];
        for w in run.windows(2) {
            let p = |(x, y): (f32, f32), d: f32| [s * (x + d), y - 0.02, arch(x, y - 0.02) - 0.003];
            out.push(quad([p(w[0], -0.007), p(w[0], 0.007), p(w[1], 0.007), p(w[1], -0.007)], [0.0, 0.0, -1.0], ink.unlit()));
        }
    }
    out.extend(slab([-0.075, -0.075, -DEPTH - 0.075], [0.075, -0.060, -DEPTH - 0.030], color([214, 170, 112])));
    out.extend(slab([-0.030, -0.340, -DEPTH - 0.060], [0.030, -0.190, -DEPTH - 0.042], ink));
    out.extend(slab([-0.026, 0.080, -DEPTH - 0.066], [0.026, 0.860, -DEPTH - 0.046], ink));
    out.extend(slab([-0.022, 0.390, -DEPTH - 0.046], [0.022, 0.900, -DEPTH - 0.004], color([124, 50, 18])));
    out.extend(live::blob([0.0, 0.935, -DEPTH - 0.030], [0.040, 0.050, 0.040], 9, [124, 50, 18]));
    for i in 0..4 {
        let x = (i as f32 - 1.5) * 0.011;
        out.extend(rod([x * 1.6, -0.200, -DEPTH - 0.064], [x, 0.870, -DEPTH - 0.074], 0.0016, color([226, 222, 210]).unlit()));
    }
    out
}

impl Green {
    /// He wakes up. It's a pod, and it's pink, and they're all in one, as far as can be seen, with their ears full of this. He looks one way, where
    /// Walt is, and the other, where Dot is; and goes back to sleep.
    fn awake(&mut self, s: &mut Stage, camera: &mut Camera, now: &Now) {
        let (t, b) = (now.into, now.beats);
        // Close to him for a bar; and then back, and back.
        let k = smooth(span(t, 1.35, 2.35)).powf(1.35);
        let far = lerp(2.15, 21.0, k);
        let a = lerp(0.10, -0.12, smooth(span(t, 0.0, 3.6)));
        let eye = [far * a.sin(), lerp(1.12, 1.9, k), -far * a.cos()];
        let cam = looks(eye, [0.0, lerp(0.22, 0.30, k), lerp(0.05, 0.0, k)], lerp(41.0, 56.0, k));
        let mut moving = Mesh::new();
        let mut dots = Vec::new();
        let mut lit: Vec<(V3, f32)> = Vec::new();
        let mut beside: Vec<(i32, i32, Rgb, f32)> = Vec::new();
        let beat = b.fract();
        let nod = (1.0 - beat).powi(2);
        let (cols, rows) = if self.small { (5, 4) } else { PODS };
        let reach = far + 6.0;
        for c in -cols..=cols {
            for r in -rows..=rows {
                let (stands, f) = pod_at(c, r);
                let to = cam.to(stands.at);
                if to[2] < 0.3 || (to[0].abs() - 1.0) > to[2] * 0.80 || (to[1].abs() - 1.0) > to[2] * 0.60 {
                    continue;
                }
                let who = ((c + 40) * 97 + r + 40) as u32;
                // Each is as bright as its band: the low ones low down, going out from him with the beat.
                let ring = ((c * c) as f32 * 0.9 + (r * r) as f32).sqrt();
                let band = self.level[((r + rows) * 8 / (rows * 2 + 1)).clamp(0, 7) as usize];
                let wave = (-((b * 2.4 - ring).rem_euclid(9.6)) * 0.9).exp();
                let bright = (0.42 + 0.45 * band + 0.40 * wave).min(1.0);
                lit.push((f.p([0.0, 0.05, 0.0]), bright));
                let fine = ring < 2.3 && k < 0.75 && !self.small;
                gel(&mut moving, &f, bright, b * 0.5 + chance(300, who), fine, eye);
                let awake = matches!((c, r), (0, 0) | (-1, 0) | (1, 0) | (0, 1));
                if !awake && ring < 2.3 && !self.small {
                    // Those beside him are as much of a mouse as he is.
                    beside.push((c, r, fur_of(who), 0.42 + 0.14 * (1.0 - (b - 0.10 * chance(301, who)).rem_euclid(1.0)).powi(2)));
                } else if !awake && (ring < 7.5 || self.small) && ring <= reach {
                    let late = 0.10 * chance(301, who);
                    let n = (1.0 - (b - late).rem_euclid(1.0)).powi(2);
                    far_sleeper(&mut moving, &f, fur_of(who), 0.26 * n, ring < 4.0);
                } else if !awake {
                    dots.push(Dot { at: f.p([0.0, 0.16, 0.22]), r: 0.17, c: mix([70, 34, 48], [190, 110, 136], bright) });
                }
            }
        }
        // Dennis: awake, looks left, looks right, and then he's had enough.
        let lie = |c: i32, scale: f32, deep: f32| -> Squeak {
            let (stands, f) = pod_at(c, 0);
            let mut q = rest(f.p([0.0, -0.13 * scale - deep, -0.42 * scale]), stands.facing);
            q.scale = scale;
            q.tip = 0.62;
            q.legs = [Leg { swing: 1.2, splay: 0.3, knee: 0.9, tap: 0.0 }; 2];
            q
        };
        let sinks = smooth(span(t, 1.9, 0.9));
        let mut d = lie(0, 1.0, 0.15 * sinks);
        let look = |from: f32, to: f32| smooth(span(b, from, 0.35)) * (1.0 - smooth(span(b, to, 0.35)));
        d.yaw = 0.85 * look(0.8, 1.8) - 0.85 * look(2.0, 3.0);
        d.nod = 0.42 + 0.10 * nod * sinks;
        d.ears = lerp(0.9, -0.3, sinks);
        d.arms = [([0.13, -0.25, -0.13], [1.0, -0.2, 0.3]), ([-0.13, -0.25, -0.13], [-1.0, -0.2, 0.3])];
        // Shut; wide open; a blink between one look and the other; and shut.
        let lids = lerp(lerp(100.0, 0.0, out(span(t, 0.12, 0.12))), 100.0, smooth(span(b, 3.2, 0.5)));
        d.blink = hop(span(b, 1.85, 0.25));
        // Walt, who only just fits, with his bass on; and Dot, with her sticks.
        let mut w = lie(-1, 1.40, 0.0);
        w.arms = [([0.06, 0.09, -0.27], [1.0, -0.4, 0.0]), ([0.03 - 0.03 * nod, -0.24, -0.29], [-0.8, -0.6, 0.0])];
        w.grips = [Grip::Fist, Grip::Fist];
        w.nod = 0.45 + 0.12 * nod;
        let x = joints(&w).torso;
        let held = frame(x.p([-0.02, 0.18, -0.30]), x.v([0.0, 0.05, -1.0]), x.v([0.20, 1.0, 0.0]), 1.12);
        moving.extend(self.bass.iter().map(|f| { let pts = f.pts.map(|p| held.p(p)); Face { pts, n: norm(held.v(f.n)), obj: pts, id: 70, ..*f } }));
        let mut o = lie(1, 0.74, 0.0);
        let hit = |odd: f32| { let k = (b + odd).rem_euclid(2.0); if k < 1.0 { (1.0 - k).powi(2) } else { 0.0 } };
        o.arms = [([0.12, 0.02 + 0.14 * (1.0 - hit(0.0)), -0.26], [1.0, -0.5, 0.2]), ([-0.12, 0.02 + 0.14 * (1.0 - hit(1.0)), -0.26], [-1.0, -0.5, 0.2])];
        o.grips = [Grip::Fist, Grip::Fist];
        o.nod = 0.45 + 0.16 * nod;
        let j = joints(&o);
        for (side, x) in [1.0f32, -1.0].into_iter().zip(&j.hands) {
            moving.extend(rod(x.p([0.0, 0.0, 0.05]), x.p([-side * 0.05, 0.10, -0.30]), 0.010, color([232, 196, 140])));
        }
        // And in the next one up, somebody who ought to know better, with his glasses on.
        let mut m = lie(0, 1.12, 0.0);
        m.at = add(m.at, [0.0, APIECE.1, 0.0]);
        m.arms = d.arms;
        m.nod = 0.42 + 0.10 * nod;
        let detail = if k < 0.6 { Detail::Face } else { Detail::Hero };
        let mut mice = vec![
            dennis(d, detail, &[Prop::Headphones, Prop::Lids(lids.clamp(0.0, 100.0) as u8)]),
            Mouse { pose: w, fur: [58, 54, 60], detail: Detail::Hero, props: vec![Prop::Headphones, Prop::Lids(100)] },
            Mouse { pose: o, fur: [242, 240, 236], detail: Detail::Hero, props: vec![Prop::Headphones, Prop::Lids(100)] },
            Mouse { pose: m, fur: coat::FUR, detail: Detail::Hero, props: vec![Prop::Headphones, coat::lenses()] },
        ];
        for (c, r, fur, chin) in beside {
            let mut q = lie(c, 1.0, 0.0);
            q.at[1] += r as f32 * APIECE.1;
            (q.nod, q.arms, q.ears) = (chin, d.arms, -0.2);
            mice.push(Mouse { pose: q, fur, detail: Detail::Hero, props: vec![Prop::Headphones, Prop::Lids(100)] });
        }
        if camera.on_card() && !self.small && k < 0.6 {
            // As fine as he was close to, until he's too small for it to be seen.
            let d = mice.remove(0);
            finest(&mut moving, &d, eye, 71);
        }
        let lamps = vec![
            lamp([1.2, 3.4, -3.2], [0.0, 0.2, 0.0], [255, 232, 226], 1.10, 44.0, 9.0),
            lamp([-2.2, -1.6, -1.6], [0.0, 0.2, 0.0], [255, 60, 130], 0.8, 60.0, 8.0),
            lamp([0.0, 9.0, -9.0], [0.0, 0.0, 1.0], [255, 120, 170], 0.7, 50.0, 40.0),
        ];
        let around = [[0.30, 0.14, 0.20], [0.30, 0.14, 0.20], [0.34, 0.20, 0.25], [0.46, 0.10, 0.24], [0.18, 0.06, 0.10], [0.56, 0.34, 0.40]];
        let shot = Shot { cam, fixed: &self.pods, moving, mice, around, sun: None, front: [0.26, 0.22, 0.21], floor: None, shadow: None, lamps, beams: 0, haze: 0.0, fog: Some((0.011, [44, 6, 26])), screens: [None, None], dots };
        camera.film(s, &shot);
        // The pink's light, in the damp over each: less of it the more of them there are.
        let wide = lerp(1.25, 0.70, k);
        for (at, k) in lit.iter().take(420) {
            if let Some((p, u)) = live::onto(&cam, s, *at) {
                s.glow.spot(p, wide * u, live::glow(GEL, 0.17 * k * k));
            }
        }
        s.develop();
    }
}
