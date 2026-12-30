//! THE FREEWAY: a man in a long black coat, on a road that doesn't end, and two in white who'd like a word with him.

use std::f32::consts::{PI, TAU};
use std::rc::Rc;

use pms_draw::solid::{Cam, Face, Mesh, Rgb, Sheet, Spot, V3, add, bend_of, color, cross, dot, mul, norm, shade, sub};

use super::live::{self, Camera, Cuts, Dot, Shot, lamp, looks, quad};
use super::look::{LABEL, fitted, wrapped};
use super::place::{Go, Place, dennis, dot as drummer, walt};
use crate::feed::motion::ease::{chance, hop, lerp, out, rung, smooth, span};
use crate::feed::motion::ink::Path;
use crate::feed::motion::letters::{Set, Word};
use crate::feed::motion::{Paint, Stage};
use crate::feed::shape::{Map, P};
use crate::lang::ph1 as t;
use crate::mice::cast::{Level, Xf, built};
use crate::mice::worn::{Tailor, Worn, frame as held_by, joints};
use crate::mice::{Detail, Grip, Leg, Mouse, Prop, Squeak, rest};

// --- What shines -----------------------------------------------------------------------------------------------------------------------------

/// What a thing's made of, by how it gives back what's round it: each is a picture of the freeway all round, as that sees it, on the sheet
/// `Shine` has. The gun, its brass, the blade and the cars are lit by nothing else.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Gloss {
    /// Polished: the barrel, the blade, a wheel's rim.
    Steel,
    /// The slide: blackened, and rubbed.
    Black,
    /// The frame: molded, and hardly shining.
    Poly,
    Brass,
    /// The big car's: black with silver in it, under lacquer.
    Paint,
    /// And silver, lower down it.
    Silver,
    /// White, as cars are; and his coat.
    Cream,
    Leather,
    /// The same, with a shot just fired beside it.
    Warm,
    /// Dark glass, and mirrored glasses.
    Glass,
}

const GLOSSES: usize = 10;

/// What a bit's looked at as: something that shines, a color as it is, or somewhere on the painted sheet.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Of {
    Gloss(Gloss),
    Flat(Rgb),
    Painted([u16; 4]),
}

/// A facet: its corners, which way it lies, and which way it's shaded as facing at each of them.
#[derive(Clone, Copy)]
struct Bit {
    p: [V3; 4],
    lies: V3,
    n: [V3; 4],
    of: Of,
}

/// Something made of them, in a space of its own.
#[derive(Clone, Default)]
struct Part {
    bits: Vec<Bit>,
}

/// How near two corners' ways have to be (the cosine of what's between them) for the edge they share to be round, not sharp.
const CREASE: f32 = 0.80;

fn middle_of(p: &[V3]) -> V3 {
    let k = 1.0 / p.len().max(1) as f32;
    p.iter().fold([0.0; 3], |a, q| add(a, mul(*q, k)))
}

impl Part {
    fn bit(&mut self, p: [V3; 4], toward: V3, of: Of) {
        let mut n = cross(sub(p[2], p[0]), sub(p[3], p[1]));
        if dot(n, n) < 1e-14 {
            return;
        }
        n = norm(n);
        if dot(n, toward) < 0.0 {
            n = mul(n, -1.0);
        }
        self.bits.push(Bit { p, lies: n, n: [n; 4], of });
    }

    /// Rings of as many points each, one after another: what's between them. They're closed if they go `round`; all of it faces out from its
    /// middle, or `toward`.
    fn rings(&mut self, rings: &[Vec<V3>], round: bool, toward: Option<V3>, of: impl Fn(usize, usize) -> Of) {
        let mut made: Vec<(Bit, f32)> = Vec::new();
        let mut out = 0.0;
        for (k, two) in rings.windows(2).enumerate() {
            let (a, b) = (&two[0], &two[1]);
            let n = a.len().min(b.len());
            let heart = middle_of(&[middle_of(a), middle_of(b)]);
            for i in 0..if round { n } else { n.saturating_sub(1) } {
                let j = (i + 1) % n;
                let p = [a[i], a[j], b[j], b[i]];
                let c = cross(sub(p[2], p[0]), sub(p[3], p[1]));
                let area = dot(c, c).sqrt();
                if area < 1e-9 {
                    continue;
                }
                let way = mul(c, 1.0 / area);
                out += area * match toward {
                    Some(t) => dot(way, t),
                    None => dot(way, norm(sub(middle_of(&p), heart))),
                };
                made.push((Bit { p, lies: way, n: [way; 4], of: of(k, i) }, area));
            }
        }
        let flip = if out < 0.0 { -1.0 } else { 1.0 };
        self.bits.extend(made.into_iter().map(|(mut b, _)| {
            b.lies = mul(b.lies, flip);
            b.n = [b.lies; 4];
            b
        }));
    }

    /// What's inside a ring that lies flat: cut into triangles, whatever its shape.
    fn lid(&mut self, ring: &[V3], toward: V3, of: Of) {
        let n = norm(toward);
        let u = norm(cross(if n[1].abs() > 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] }, n));
        let v = cross(n, u);
        let flat: Vec<P> = ring.iter().map(|p| (dot(*p, u), dot(*p, v))).collect();
        let turn = |a: P, b: P, c: P| (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
        let area: f32 = (0..flat.len()).map(|i| { let (a, b) = (flat[i], flat[(i + 1) % flat.len()]); a.0 * b.1 - b.0 * a.1 }).sum();
        let mut left: Vec<usize> = if area > 0.0 { (0..ring.len()).collect() } else { (0..ring.len()).rev().collect() };
        while left.len() > 2 {
            let m = left.len();
            let ear = (0..m).find(|i| {
                let (a, b, c) = (flat[left[(i + m - 1) % m]], flat[left[*i]], flat[left[(i + 1) % m]]);
                turn(a, b, c) > 1e-9 && left.iter().enumerate().all(|(k, q)| {
                    let near = k == (i + m - 1) % m || k == *i || k == (i + 1) % m;
                    let q = flat[*q];
                    near || !(turn(a, b, q) >= 0.0 && turn(b, c, q) >= 0.0 && turn(c, a, q) >= 0.0)
                })
            }).unwrap_or(0);
            let (a, b, c) = (ring[left[(ear + m - 1) % m]], ring[left[ear]], ring[left[(ear + 1) % m]]);
            let way = cross(sub(b, a), sub(c, a));
            if dot(way, way) > 1e-12 {
                self.bits.push(Bit { p: [a, b, c, c], lies: n, n: [n; 4], of });
            }
            left.remove(ear);
        }
    }

    /// An outline of `z` and `y`, as thick as from `x0` to `x1`, its edges taken off by `bevel`.
    fn plate(&mut self, line: &[P], x0: f32, x1: f32, bevel: f32, face: Of, edge: Of) {
        let n = line.len();
        let area: f32 = (0..n).map(|i| { let (a, b) = (line[i], line[(i + 1) % n]); a.0 * b.1 - b.0 * a.1 }).sum();
        let s = if area > 0.0 { 1.0 } else { -1.0 };
        let square = |a: P, b: P| { let (x, y) = (b.0 - a.0, b.1 - a.1); let l = x.hypot(y).max(1e-6); (-y / l * s, x / l * s) };
        let inner: Vec<P> = (0..n).map(|i| {
            let (a, b, c) = (line[(i + n - 1) % n], line[i], line[(i + 1) % n]);
            let (p, q) = (square(a, b), square(b, c));
            let k = bevel / (1.0 + p.0 * q.0 + p.1 * q.1).max(0.35);
            (b.0 + (p.0 + q.0) * k, b.1 + (p.1 + q.1) * k)
        }).collect();
        let at = |l: &[P], x: f32| l.iter().map(|p| [x, p.1, p.0]).collect::<Vec<V3>>();
        let b = bevel * (x1 - x0).signum();
        self.rings(&[at(&inner, x0), at(line, x0 + b), at(line, x1 - b), at(&inner, x1)], true, None, |_, _| edge);
        let way = (x1 - x0).signum();
        self.lid(&at(&inner, x0), [-way, 0.0, 0.0], face);
        self.lid(&at(&inner, x1), [way, 0.0, 0.0], face);
    }

    /// A box from `lo` to `hi`, its edges taken off by `bevel`.
    fn block(&mut self, lo: V3, hi: V3, bevel: f32, of: Of) {
        self.plate(&[(lo[2], lo[1]), (hi[2], lo[1]), (hi[2], hi[1]), (lo[2], hi[1])], lo[0], hi[0], bevel, of, of);
    }

    /// Turned about a line from `at` along `way`: rings, each so wide and so far along.
    fn turned(&mut self, at: V3, way: V3, rings: &[P], n: usize, of: impl Fn(usize, usize) -> Of) {
        let w = norm(way);
        let u = norm(cross(if w[1].abs() > 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] }, w));
        let v = cross(w, u);
        let ring = |(r, z): P| (0..n).map(|i| { let (s, c) = (TAU * i as f32 / n as f32).sin_cos(); add(add(at, mul(w, z)), add(mul(u, r * s), mul(v, r * c))) }).collect::<Vec<V3>>();
        // Each band faces square to its outline, which says itself which side is out: what's on its right, as it goes.
        for (k, two) in rings.windows(2).enumerate() {
            let (a, b) = (ring(two[0]), ring(two[1]));
            let (dr, dz) = (two[1].0 - two[0].0, two[1].1 - two[0].1);
            for i in 0..n {
                let j = (i + 1) % n;
                let (s, c) = (TAU * (i as f32 + 0.5) / n as f32).sin_cos();
                let toward = add(mul(add(mul(u, s), mul(v, c)), dz), mul(w, -dr));
                let p = if two[0].0 < 1e-5 { [b[i], b[j], a[j], a[j]] } else if two[1].0 < 1e-5 { [a[i], a[j], b[j], b[j]] } else { [a[i], a[j], b[j], b[i]] };
                self.bit(p, toward, of(k, i));
            }
        }
    }

    /// A bar along a path in the plane of `z` and `y`: so wide (in x) and so thick at each point, its edges taken off.
    fn bar(&mut self, path: &[(P, f32, f32)], of: Of) {
        let last = path.len() - 1;
        let rings: Vec<Vec<V3>> = path.iter().enumerate().map(|(i, ((z, y), wide, thick))| {
            let (a, b) = (path[i.saturating_sub(1)].0, path[(i + 1).min(last)].0);
            let (dz, dy) = (b.0 - a.0, b.1 - a.1);
            let l = dz.hypot(dy).max(1e-6);
            let (nz, ny) = (-dy / l, dz / l);
            let (w, t) = (wide / 2.0, thick / 2.0);
            let e = (w.min(t) * 0.45).min(1.0);
            [(-w + e, -t), (w - e, -t), (w, -t + e), (w, t - e), (w - e, t), (-w + e, t), (-w, t - e), (-w, -t + e)].iter().map(|(x, k)| [*x, y + ny * k, z + nz * k]).collect()
        }).collect();
        self.rings(&rings, true, None, |_, _| of);
        for (r, way) in [(&rings[0], sub(middle_of(&rings[0]), middle_of(&rings[1]))), (&rings[last], sub(middle_of(&rings[last]), middle_of(&rings[last - 1])))] {
            self.lid(r, way, of);
        }
    }

    /// Edges that aren't sharp, rounded: each corner shaded as facing between the facets that meet there nearly flat.
    fn eased(mut self) -> Part {
        let key = |p: V3| p.map(|v| (v * 128.0).round() as i32);
        let mut all: Vec<([i32; 3], usize, usize)> = self.bits.iter().enumerate().flat_map(|(b, bit)| (0..4).map(move |c| (key(bit.p[c]), b, c))).collect();
        all.sort_unstable();
        let mut i = 0;
        while i < all.len() {
            let end = i + all[i..].iter().take_while(|a| a.0 == all[i].0).count();
            for a in i..end {
                let own = self.bits[all[a].1].lies;
                let mut sum = [0.0f32; 3];
                let mut last = usize::MAX;
                for other in &all[i..end] {
                    if other.1 != last && dot(self.bits[other.1].lies, own) > CREASE {
                        sum = add(sum, self.bits[other.1].lies);
                    }
                    last = other.1;
                }
                self.bits[all[a].1].n[all[a].2] = norm(sum);
            }
            i = end;
        }
        self
    }

}

/// How wide a picture all round is, which is a quarter more than all round, for what goes over its ends; and how tall, straight up to straight
/// down.
const ROUND: (usize, usize) = (640, 256);
const TURNS: f32 = 1.25;

/// A light near enough to be seen on what shines: where, its color, and how far off it's half as strong.
#[derive(Clone, Copy)]
struct Near {
    at: V3,
    rgb: [f32; 3],
    half: f32,
}

/// What's all round, as each thing that shines gives it back.
struct Shine {
    sheet: Sheet,
}

/// The sky's color where it's palest, and the light's way: from the left, high, and a little ahead.
const SUN: V3 = [-0.46, 0.80, 0.385];

/// What's seen of the freeway from between its lanes, that way: light, 1 for white.
fn round_us(d: V3) -> [f32; 3] {
    let flat = d[0].hypot(d[2]).max(1e-4);
    let across = (d[0] / flat).abs();
    // The walls, and how high they stand that way.
    let top = 0.46 * across;
    let top = top / (1.0 + top * top).sqrt();
    let mixed = |a: [f32; 3], b: [f32; 3], k: f32| -> [f32; 3] { let k = smooth(k); std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k) };
    if d[1] > top {
        // Pale at the bottom, a bank of bright cloud halfway up, and a deeper green straight over.
        let up = d[1];
        let cloud = (-((up - 0.52) / 0.20).powi(2)).exp() * (0.75 + 0.25 * (d[0] * 5.0 + d[2] * 3.0).sin());
        let sky = mixed([0.80, 0.95, 0.84], [0.30, 0.48, 0.38], (up - 0.25) / 0.75);
        let sun = dot(d, norm(SUN)).max(0.0);
        let k = 0.55 * cloud + 0.5 * sun.powi(8) + 5.0 * span(sun, 0.990, 0.006);
        return [sky[0] + k, sky[1] + k, sky[2] + k * 0.95];
    }
    if d[1] > -0.012 {
        // Slats, sunlit on the right, and in their own shade on the left.
        let along = d[2] / d[0].abs().max(0.05);
        let slat = 0.5 + 0.5 * (along * 14.0).sin() * (1.0 - (along.abs() / 3.0).min(1.0));
        let c = if d[0] > 0.0 { mixed([0.34, 0.42, 0.35], [0.66, 0.78, 0.66], slat) } else { mixed([0.05, 0.08, 0.06], [0.15, 0.21, 0.17], slat) };
        // Traffic, and the dark under it.
        return mixed([0.03, 0.05, 0.04], c, d[1] / 0.10 + 0.05);
    }
    // The road: bright a way off, and dark right under.
    mixed([0.52, 0.63, 0.54], [0.10, 0.14, 0.115], (-d[1] - 0.05) / 0.75)
}

/// A picture all round, each of its pixels the middle of those about it: three times over, a couple of hands wide.
fn softened(px: &[[f32; 3]], w: usize, h: usize) -> Vec<[f32; 3]> {
    const R: usize = 3;
    let mut now: Vec<[f32; 3]> = px.iter().map(|c| c.map(|v| v.min(2.5))).collect();
    let run = |now: &mut Vec<[f32; 3]>, from: usize, step: usize, n: usize| {
        let line: Vec<[f32; 3]> = (0..n).map(|i| now[from + i * step]).collect();
        let at = |i: isize| line[i.clamp(0, n as isize - 1) as usize];
        let mut sum = (-(R as isize)..=R as isize).fold([0.0f32; 3], |a, i| add(a, at(i)));
        for i in 0..n {
            now[from + i * step] = mul(sum, 1.0 / (2 * R + 1) as f32);
            sum = add(sub(sum, at(i as isize - R as isize)), at(i as isize + R as isize + 1));
        }
    };
    for _ in 0..2 {
        (0..h).for_each(|y| run(&mut now, y * w, 1, w));
        (0..w).for_each(|x| run(&mut now, x, w, h));
    }
    now
}

impl Shine {
    fn new() -> Shine {
        let (w, h) = ROUND;
        let way = |x: usize, y: usize, w: usize, h: usize| -> V3 {
            let (s, c) = (((x as f32 + 0.5) / w as f32 - 0.5) * TURNS * TAU).sin_cos();
            let up = 1.0 - 2.0 * (y as f32 + 0.5) / h as f32;
            let r = (1.0 - up * up).max(0.0).sqrt();
            [r * s, up, r * c]
        };
        let sharp: Vec<[f32; 3]> = (0..w * h).map(|i| round_us(way(i % w, i / w, w, h))).collect();
        // What's rough sees it blurred: that's done small.
        let (sw, sh) = (w / 10, h / 8);
        let ways: Vec<V3> = (0..sw * sh).map(|i| way(i % sw, i / sw, sw, sh)).collect();
        let small: Vec<[f32; 3]> = ways.iter().map(|d| round_us(*d).map(|v| v.min(2.2))).collect();
        let blurred = |power: i32| -> Vec<[f32; 3]> {
            ways.iter().map(|d| {
                let (mut sum, mut all) = ([0.0f32; 3], 1e-6f32);
                // (Only once round: the last quarter's the first again.)
                for (e, c) in ways.iter().zip(&small).skip(1).step_by(2) {
                    let k = dot(*d, *e);
                    if k > 0.0 {
                        let k = k.powi(power);
                        all += k;
                        (0..3).for_each(|i| sum[i] += c[i] * k);
                    }
                }
                sum.map(|v| v / all)
            }).collect()
        };
        let (soft, dull) = (blurred(40), blurred(5));
        // And a little of that, for lacquer and polish: an edge in it is a hand wide, not a line.
        let near = softened(&sharp, w, h);
        let from = |small: &[[f32; 3]], x: usize, y: usize| -> [f32; 3] {
            let (u, v) = (((x as f32 + 0.5) / 10.0 - 0.5).clamp(0.0, sw as f32 - 1.001), ((y as f32 + 0.5) / 8.0 - 0.5).clamp(0.0, sh as f32 - 1.001));
            let (i, j, fu, fv) = (u as usize, v as usize, u.fract(), v.fract());
            std::array::from_fn(|c| lerp(lerp(small[j * sw + i][c], small[j * sw + i + 1][c], fu), lerp(small[(j + 1) * sw + i][c], small[(j + 1) * sw + i + 1][c], fu), fv))
        };
        let px = (0..GLOSSES).flat_map(|g| (0..w * h).map(move |i| (g, i))).map(|(g, i)| {
            let (x, y) = (i % w, i / w);
            let (a, b, c) = (sharp[i], from(&soft, x, y), from(&dull, x, y));
            let to = |f: &dyn Fn(usize) -> f32| -> Rgb { std::array::from_fn(|k| (f(k).clamp(0.0, 1.0) * 255.0 + 0.5) as u8) };
            // Metal has less of the sky's green in it than the sky has.
            let paler = |c: [f32; 3], k: f32| -> [f32; 3] { let l = c[0] * 0.3 + c[1] * 0.5 + c[2] * 0.2; c.map(|v| v + (l - v) * k) };
            let (a, b, c, m) = (paler(a, 0.35), paler(b, 0.45), paler(c, 0.35), paler(near[i], 0.35));
            match g {
                0 => to(&|k| (a[k] * 0.35 + m[k] * 0.35 + b[k] * 0.3).powf(1.25) * [0.98, 1.0, 0.97][k]),
                1 => to(&|k| 0.018 + 0.66 * b[k].powf(2.0) * [0.94, 1.0, 0.98][k] + 0.05 * c[k]),
                2 => to(&|k| [0.020, 0.025, 0.024][k] + 0.19 * c[k].powf(1.6) + 0.10 * b[k].powf(3.0)),
                3 => to(&|k| ((a[k] * 0.2 + m[k] * 0.4 + b[k] * 0.4).powf(1.1) * [1.08, 0.84, 0.44][k]) + [0.10, 0.06, 0.01][k]),
                4 => to(&|k| [0.034, 0.042, 0.042][k] + 0.14 * c[k] + 0.66 * (0.7 * m[k] + 0.3 * b[k]).powf(1.6) * [0.96, 1.0, 0.98][k]),
                5 => to(&|k| [0.05, 0.055, 0.055][k] + 0.50 * c[k] + 0.34 * b[k].powf(1.5)),
                6 => to(&|k| [0.30, 0.32, 0.30][k] + 0.46 * c[k] + 0.22 * b[k].powf(1.5)),
                7 => { let (b, m) = (paler(b, 0.72), paler(m, 0.72)); to(&|k| [0.016, 0.020, 0.021][k] + (0.42 * b[k].powf(4.2) + 0.22 * m[k].powf(4.0)) * [0.94, 1.0, 0.97][k]) }
                8 => to(&|k| [0.40, 0.31, 0.17][k] + 0.42 * b[k].powf(2.0) + 0.25 * m[k].powf(3.0)),
                _ => to(&|k| 0.014 + 0.46 * (0.6 * m[k] + 0.4 * b[k]).powf(1.9) * [0.84, 1.0, 0.92][k]),
            }
        });
        Shine { sheet: live::sheet(w, h * GLOSSES, px.collect::<Vec<Rgb>>()) }
    }

    /// Which way on the pictures a way is: how far round (in turns, -0.5 to 0.5) and how far down (0 to 1).
    fn way(d: V3) -> P {
        (d[0].atan2(d[2]) / TAU, (0.5 - 0.5 * d[1]).clamp(0.0, 1.0))
    }

    /// `part`, where `x` puts it, as it's seen from `eye`: what faces away's left out. It's outlined as `id`.
    fn show(&self, out: &mut Mesh, part: &Part, x: &Xf, eye: V3, near: &[Near], id: u16) {
        // How big it's made, for its ways to be one long.
        let k = 1.0 / dot(x.v([1.0, 0.0, 0.0]), x.v([1.0, 0.0, 0.0])).sqrt().max(1e-9);
        for b in &part.bits {
            let p0 = x.p(b.p[0]);
            let lies = mul(x.v(b.lies), k);
            if dot(lies, sub(p0, eye)) >= 0.0 {
                continue;
            }
            let p = [p0, x.p(b.p[1]), x.p(b.p[2]), x.p(b.p[3])];
            let mut face = Face { pts: p, n: lies, mat: color([0; 3]).unlit(), obj: p, id };
            match b.of {
                Of::Flat(c) => {
                    // What's near lights it as it's turned to it.
                    let mut l = [1.0f32; 3];
                    for n in near {
                        let to = sub(n.at, p0);
                        let far = live::length(to).max(1e-4);
                        let k = 0.8 * dot(lies, to).max(0.0) / far / (1.0 + (far / n.half).powi(2));
                        (0..3).for_each(|i| l[i] += n.rgb[i] * k);
                    }
                    face.mat.color = std::array::from_fn(|i| (f32::from(c[i]) * l[i]).min(255.0) as u8);
                }
                Of::Painted(r) => face.mat = face.mat.shows(1, r, false),
                Of::Gloss(g) => self.glossed(&mut face, b, x, k, g, eye, near),
            }
            out.push(face);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn glossed(&self, face: &mut Face, b: &Bit, x: &Xf, k: f32, g: Gloss, eye: V3, near: &[Near]) {
        let p = face.pts;
        let given = |i: usize| -> V3 {
            let n = mul(x.v(b.n[i]), k);
            // What's molded's lit as it faces; what's polished, by what it gives back.
            let d = norm(sub(p[i], eye));
            let r = sub(d, mul(n, 2.0 * dot(d, n)));
            if g == Gloss::Poly { norm(add(mul(n, 0.65), mul(r, 0.35))) } else { r }
        };
        let mut w: [P; 4] = std::array::from_fn(|i| Shine::way(given(i)));
        for i in 1..4 {
            // The short way round.
            w[i].0 -= (w[i].0 - w[0].0).round();
        }
        let mut g = g;
        // (What's lacquered has its pictures whole.)
        if !near.is_empty() && !matches!(g, Gloss::Paint | Gloss::Silver | Gloss::Glass | Gloss::Cream) {
            let mid = middle_of(&p);
            let n = mul(x.v(add(add(b.n[0], b.n[1]), add(b.n[2], b.n[3]))), 0.25 * k);
            let r = { let d = norm(sub(mid, eye)); sub(d, mul(n, 2.0 * dot(d, n))) };
            let mut more = [0.0f32; 3];
            for l in near {
                let to = sub(l.at, mid);
                let far = dot(to, to).sqrt().max(1e-4);
                let to = mul(to, 1.0 / far);
                let fade = 1.0 / (1.0 + (far / l.half).powi(2));
                let (dull, bright) = match g { Gloss::Poly => (0.22, 0.10), Gloss::Black => (0.20, 0.8), Gloss::Paint | Gloss::Glass => (0.10, 1.2), _ => (0.45, 1.4) };
                let much = fade * (dull * dot(n, to).max(0.0) + bright * dot(r, to).max(0.0).powi(12));
                (0..3).for_each(|i| more[i] += l.rgb[i] * much);
            }
            if g == Gloss::Leather {
                // A picture of its own, for its creases to stay on it.
                if more[0] > 0.14 { g = Gloss::Warm; }
            } else if more.iter().any(|v| *v > 0.02) {
                let at = w.iter().fold((0.0, 0.0), |a, q| (a.0 + q.0 * 0.25, a.1 + q.1 * 0.25));
                let c = self.color(g, at);
                face.mat.color = std::array::from_fn(|i| (f32::from(c[i]) + more[i] * 255.0).min(255.0) as u8);
                return;
            }
        }
        // Its picture's a box on the sheet, as near as one is to the four ways its corners give back: along whichever of its sides goes more round
        // than down.
        let along = ((w[1].0 - w[0].0 + w[2].0 - w[3].0) * 0.5, (w[1].1 - w[0].1 + w[2].1 - w[3].1) * 0.5);
        let up = ((w[3].0 - w[0].0 + w[2].0 - w[1].0) * 0.5, (w[3].1 - w[0].1 + w[2].1 - w[1].1) * 0.5);
        let turned = along.0.abs() + up.1.abs() < up.0.abs() + along.1.abs();
        let (dx, dy) = if turned { (up.0, along.1) } else { (along.0, up.1) };
        let mid = w.iter().fold((0.0, 0.0), |a, q| (a.0 + q.0 * 0.25, a.1 + q.1 * 0.25));
        // u goes from its first corner to its second, and v up from its first to its last: the corners begin where that's right.
        let q = match (turned, dx < 0.0, dy > 0.0) {
            (false, false, false) => [0, 1, 2, 3],
            (false, true, false) => [1, 0, 3, 2],
            (false, false, true) => [3, 2, 1, 0],
            (false, true, true) => [2, 3, 0, 1],
            (true, false, false) => [0, 3, 2, 1],
            (true, true, false) => [3, 0, 1, 2],
            (true, false, true) => [1, 2, 3, 0],
            (true, true, true) => [2, 1, 0, 3],
        };
        face.pts = q.map(|i| p[i]);
        face.obj = face.pts;
        let (wide, tall) = (ROUND.0 as f32, ROUND.1 as f32);
        let span = |mid: f32, d: f32, all: f32| -> (u16, u16) {
            let lo = ((mid - d.abs() * 0.5) * all).clamp(0.0, all - 1.0);
            let hi = ((mid + d.abs() * 0.5) * all).clamp(lo, all);
            (lo as u16, ((hi - lo).round() as u16).max(1).min((all - lo.floor()) as u16))
        };
        let (x0, w0) = span(mid.0.clamp(-0.6, 0.6) / TURNS + 0.5, dx / TURNS, wide);
        let (y0, h0) = span(mid.1, dy, tall);
        face.mat = face.mat.shows(0, [x0, y0 + (g as usize * ROUND.1) as u16, w0, h0], false);
    }

    /// What `g` gives back that way.
    fn color(&self, g: Gloss, (round, down): P) -> Rgb {
        let x = ((round.clamp(-0.6, 0.6) / TURNS + 0.5) * ROUND.0 as f32) as usize;
        let y = ((down * ROUND.1 as f32) as usize).min(ROUND.1 - 1);
        self.sheet.color(x.min(ROUND.0 - 1), y + g as usize * ROUND.1)
    }
}
// --- The pistol ------------------------------------------------------------------------------------------------------------------------------

/// In millimeters: the bore along z, its muzzle toward -z, the slide's back at z 0; y up from the bore; x to its left. What comes out of it
/// comes out on its right.
struct Gun {
    slide: Part,
    barrel: Part,
    frame: Part,
    trigger: Part,
    selector: Part,
    magazine: Part,
    /// A cartridge, waiting on top of the magazine, its point toward -z; and the case of one, about its own middle.
    round: Part,
    case: Part,
}

/// How far the slide runs back, and how far of that it takes the barrel with it.
const RUN: f32 = 40.0;
const LOCKED: f32 = 4.0;
/// Where a case leaves, with the slide where it is.
const PORT: V3 = [-9.0, 9.0, -70.0];
/// The grip's middle: how far back it is, `y` up; it leans.
fn grip_z(y: f32) -> f32 {
    -45.0 - (y + 20.0) * 0.34
}

const STEEL: Of = Of::Gloss(Gloss::Steel);
const BLACK: Of = Of::Gloss(Gloss::Black);
const POLY: Of = Of::Gloss(Gloss::Poly);
const BRASS: Of = Of::Gloss(Gloss::Brass);
const COPPER: Rgb = [186, 112, 78];
/// Down a hole.
const HOLE: Of = Of::Flat([5, 7, 7]);
const DIM: Of = Of::Flat([16, 20, 19]);
const PAINTED_WHITE: Of = Of::Flat([226, 240, 226]);

/// As the gun's held: how far back its slide is and its trigger pulled (0 to 1), and its selector over.
#[derive(Clone, Copy, Default)]
struct Worked {
    back: f32,
    pull: f32,
    auto: f32,
    /// How far the next round has come up and gone in.
    fed: f32,
}

/// The slide, cut across: from its foot on its right side, up, over and down its left, `cut` into its sides where they're cut for a grip.
fn slide_ring(z: f32, cut: f32, less: f32) -> Vec<V3> {
    let right = [(-11.6, -12.0), (-12.7, -10.9), (-12.7, -7.4), (-12.7 + cut, -6.9), (-12.7 + cut, 4.9), (-12.7, 5.4), (-12.7, 6.6), (-12.2, 7.6), (-8.4, 11.9), (-7.4, 12.5), (-2.6, 12.5), (-2.2, 12.1)];
    let left = right.iter().rev().map(|(x, y)| (-x, *y));
    let lean = |y: f32| if cut.abs() > 1e-3 || less < 0.0 { (y + 1.0) * 0.16 } else { 0.0 };
    right.iter().copied().chain(left).map(|(x, y)| { let k = 1.0 - less.max(0.0) / 12.0; [x * k, y * k, z + if (3.0..9.0).contains(&(y + 9.9)) || y == 4.9 { lean(y) } else { 0.0 }] }).collect()
}

fn slide(fine: bool) -> Part {
    let mut p = Part::default();
    // Its back half: cuts to pull it by, each a step down and a slope up.
    let cuts = |from: f32, n: usize| -> Vec<(f32, f32)> {
        (0..n).flat_map(|i| { let z = from - i as f32 * 4.3; [(z, 0.0), (z - 0.25, 1.35), (z - 1.1, 1.35), (z - 2.9, 0.0)] }).collect()
    };
    let mut back = vec![slide_ring(0.0, 0.0, 0.9), slide_ring(-0.9, 0.0, 0.0)];
    if fine {
        back.extend(cuts(-6.0, 9).into_iter().map(|(z, c)| slide_ring(z, c, -1.0)));
    }
    back.extend([slide_ring(-47.0, 0.0, 0.0), slide_ring(-64.0, 0.0, 0.0)]);
    p.rings(&back, true, None, |_, _| BLACK);
    p.lid(&back[0], [0.0, 0.0, 1.0], BLACK);
    // The plate at its back, and what strikes, showing in it.
    p.plate(&[(0.4, -9.5), (0.4, 6.5), (-1.0, 6.5), (-1.0, -9.5)], -6.8, 6.8, 0.3, BLACK, BLACK);
    p.turned([0.0, -1.0, 0.3], [0.0, 0.0, 1.0], &[(2.6, 0.0), (2.6, 0.7), (2.0, 0.9), (0.0, 0.9)], 14, |_, _| STEEL);
    let mut front = vec![slide_ring(-102.0, 0.0, 0.0), slide_ring(-138.0, 0.0, 0.0)];
    if fine {
        front.extend(cuts(-144.0, 6).into_iter().map(|(z, c)| slide_ring(z, c, -1.0)));
    }
    front.extend([slide_ring(-176.0, 0.0, 0.0), slide_ring(-184.6, 0.0, 0.0), slide_ring(-186.0, 0.0, 1.4)]);
    p.rings(&front, true, None, |_, _| BLACK);
    let nose = &front[front.len() - 1];
    p.lid(nose, [0.0, 0.0, -1.0], BLACK);
    // Round the barrel, at the front.
    p.turned([0.0, 0.0, -186.0], [0.0, 0.0, -1.0], &[(9.4, -0.1), (9.0, 0.5), (7.6, 0.5), (7.3, -0.2)], 24, |_, _| BLACK);
    p.turned([0.0, 0.0, -186.1], [0.0, 0.0, -1.0], &[(7.4, 0.0), (0.0, 0.0)], 24, |_, _| HOLE);
    // Between the two, where it's open on top and on its right: its left side and its foot, thick, and dark inside.
    let ring = slide_ring(0.0, 0.0, 0.0);
    let n = ring.len();
    // From the top's left edge down the left, under, and up the right as far as the port's sill.
    let mut run: Vec<P> = vec![(3.4, 12.5)];
    run.extend(ring[n - 10..].iter().filter(|q| q[0] > 7.0).map(|q| (q[0], q[1])));
    run.extend([(-11.6, -12.0), (-12.7, -10.9), (-12.7, 0.2), (-12.2, 0.8), (-9.0, 0.8), (-9.0, -7.0), (9.0, -7.0), (9.0, 8.4), (3.4, 9.4)]);
    let at = |z: f32| run.iter().map(|(x, y)| [*x, *y, z]).collect::<Vec<V3>>();
    p.rings(&[at(-64.0), at(-102.0)], true, None, |_, i| if (run.len() - 5..run.len() - 2).contains(&i) { HOLE } else { BLACK });
    // The breech's face, with what grips a case; and the port's front.
    let hole: Vec<P> = vec![(-12.7, 0.2), (-12.7, 6.6), (-12.2, 7.6), (-8.4, 11.9), (-7.4, 12.5), (3.4, 12.5), (3.4, 9.4), (9.0, 8.4), (9.0, -7.0), (-9.0, -7.0), (-9.0, 0.2)];
    p.lid(&hole.iter().map(|(x, y)| [*x, *y, -64.0]).collect::<Vec<_>>(), [0.0, 0.0, -1.0], STEEL);
    p.lid(&hole.iter().map(|(x, y)| [*x, *y, -102.0]).collect::<Vec<_>>(), [0.0, 0.0, 1.0], DIM);
    p.turned([0.0, 0.0, -64.05], [0.0, 0.0, -1.0], &[(5.6, 0.0), (5.6, -0.0), (1.4, 0.0)], 16, |_, _| BLACK);
    p.turned([0.0, 0.0, -64.1], [0.0, 0.0, -1.0], &[(1.4, 0.0), (0.0, 0.0)], 10, |_, _| HOLE);
    p.plate(&[(-50.0, 2.6), (-50.0, 5.4), (-65.6, 6.0), (-65.6, 2.6)], -11.0, -13.15, 0.35, STEEL, BLACK);
    p.turned([-12.6, 4.0, -52.4], [-1.0, 0.0, 0.0], &[(0.8, 0.0), (0.8, 0.75), (0.0, 0.75)], 10, |_, _| BLACK);
    // What it's aimed by: two posts and a bead between.
    for s in [1.0f32, -1.0] {
        p.plate(&[(-4.5, 12.3), (-4.5, 17.4), (-6.5, 18.0), (-10.5, 18.0), (-16.0, 12.3)], 2.3 * s, 9.6 * s, 0.5, BLACK, BLACK);
        p.turned([5.6 * s, 15.6, -4.45], [0.0, 0.0, 1.0], &[(1.15, 0.0), (1.15, 0.1), (0.0, 0.1)], 10, |_, _| PAINTED_WHITE);
    }
    p.plate(&[(-4.5, 12.3), (-4.5, 14.2), (-10.5, 14.2), (-16.0, 12.3)], -2.4, 2.4, 0.2, BLACK, BLACK);
    p.plate(&[(-172.0, 12.3), (-173.0, 17.6), (-178.0, 17.6), (-181.0, 12.3)], -1.9, 1.9, 0.4, BLACK, BLACK);
    p.turned([0.0, 15.6, -172.6], [0.0, 0.0, 1.0], &[(1.2, 0.0), (1.2, 0.15), (0.0, 0.15)], 10, |_, _| PAINTED_WHITE);
    // Where its selector can point: once, or for as long as it's held.
    let mark = |p: &mut Part, y: f32, z: f32, c: Rgb| p.turned([12.72, y, z], [1.0, 0.0, 0.0], &[(0.85, 0.0), (0.85, 0.08), (0.0, 0.08)], 8, |_, _| Of::Flat(c));
    mark(&mut p, 5.9, -19.0, [222, 236, 222]);
    for i in 0..3 {
        mark(&mut p, -9.0, -16.4 - i as f32 * 2.6, [214, 60, 44]);
    }
    p
}

/// The barrel: as it lies when the slide's home.
fn barrel(fine: bool) -> Part {
    let mut p = Part::default();
    let n = if fine { 28 } else { 12 };
    p.turned([0.0; 3], [0.0, 0.0, -1.0], &[(7.0, 98.0), (7.0, 189.2), (6.4, 190.4), (5.5, 190.8), (4.9, 190.2)], n, |_, _| STEEL);
    // Its bore, with its lands.
    p.turned([0.0; 3], [0.0, 0.0, -1.0], &[(4.9, 190.2), (4.6, 184.0), (4.6, 170.0), (0.0, 170.0)], 24, |k, i| if k == 2 { HOLE } else if i % 4 < 2 { Of::Flat([62, 72, 68]) } else { Of::Flat([22, 28, 27]) });
    // The chamber: square, and level with the slide's top when it's shut.
    p.plate(&[(-66.0, -8.0), (-66.0, 12.2), (-100.4, 12.2), (-101.6, 10.8), (-101.6, -4.0), (-92.0, -8.0)], -8.6, 3.2, 0.7, STEEL, STEEL);
    p.plate(&[(-66.0, -8.0), (-66.0, 9.0), (-101.6, 9.0), (-101.6, -4.0), (-92.0, -8.0)], 3.2, 8.6, 0.4, STEEL, STEEL);
    p.turned([0.0, 0.0, -65.9], [0.0, 0.0, 1.0], &[(5.6, 0.0), (5.0, -0.6), (0.0, -0.6)], 16, |k, _| if k == 0 { STEEL } else { HOLE });
    // A slot over it, to see whether it's loaded.
    p.plate(&[(-66.2, 12.1), (-66.2, 12.35), (-71.0, 12.35), (-71.0, 12.1)], -3.6, -1.6, 0.05, HOLE, HOLE);
    p
}

/// The frame, cut across under the slide: a trough where the spring is (`deep`), or solid; its foot at `foot`.
fn trough(z: f32, half: f32, foot: f32, deep: bool) -> Vec<V3> {
    let (h, b) = (half, 3.0f32);
    let top = if deep { [(-h + 4.0, -12.4), (-h + 4.0, -19.6), (h - 4.0, -19.6), (h - 4.0, -12.4)] } else { [(-h + 4.0, -12.4), (-h + 5.0, -12.4), (h - 5.0, -12.4), (h - 4.0, -12.4)] };
    [(-h + b, foot), (-h + b * 0.3, foot + b * 0.3), (-h, foot + b), (-h, -13.4), (-h + 0.9, -12.4)].into_iter().chain(top).chain([(h - 0.9, -12.4), (h, -13.4), (h, foot + b), (h - b * 0.3, foot + b * 0.3), (h - b, foot)]).map(|(x, y)| [x, y, z]).collect()
}

/// The grip, cut across at `y`: how far out it is that way round (from its left, by its front, to its right).
fn grip_ring(y: f32, n: usize) -> Vec<V3> {
    (0..n).map(|i| grip_at(y, i as f32 / n as f32 * TAU)).collect()
}

fn grip_at(y: f32, a: f32) -> V3 {
    let (s, c) = a.sin_cos();
    let down = ((-20.0 - y) / 90.0).clamp(0.0, 1.0);
    // Nearly a box with round corners, wider at its heel.
    let round = |v: f32| v.signum() * v.abs().powf(0.62);
    let half = 13.6 + 1.6 * smooth(down) - 0.8 * hop(down);
    let deep = 26.5 + 1.2 * down;
    // A finger's place, three times down its front; and a palm's, at its back, under the web of the hand.
    let fingers = if s < 0.0 { let k = ((y + 30.0) / 21.5).rem_euclid(1.0); (-s).powi(2) * if (-97.0..-31.0).contains(&y) { 2.5 * (0.5 - 0.5 * (k * TAU).cos()) } else { 0.0 } } else { 0.0 };
    let palm = if s > 0.0 { s * s * (3.0 * hop(span(down, 0.25, 0.7)) - 7.0 * (1.0 - smooth(down / 0.22))) } else { 0.0 };
    [half * round(c), y, grip_z(y) + deep * round(s) + fingers + palm]
}

fn frame(fine: bool) -> Part {
    let mut p = Part::default();
    // What holds the spring, with three slots under it for a lamp nobody's bought; over the trigger; and back over the web of the hand.
    let mut rings = vec![trough(-175.0, 11.4, -23.0, true), trough(-174.0, 12.9, -24.6, true)];
    for z in if fine { &[-164.0f32, -153.5, -143.0][..] } else { &[] } {
        rings.extend([trough(z - 2.6, 12.9, -24.6, true), trough(z - 2.2, 12.9, -21.6, true), trough(z + 2.2, 12.9, -21.6, true), trough(z + 2.6, 12.9, -24.6, true)]);
    }
    rings.extend([(-134.0, -25.0), (-126.0, -26.0), (-74.0, -27.0), (-66.0, -29.0)].map(|(z, f)| trough(z, 12.9, f, true)));
    p.rings(&rings, true, None, |_, _| POLY);
    p.lid(&rings[0], [0.0, 0.0, -1.0], POLY);
    let back: Vec<Vec<V3>> = [(-66.0, 12.9, -29.0), (-24.0, 12.9, -29.0), (-12.0, 12.6, -24.0), (-4.0, 11.8, -20.2), (3.0, 10.0, -18.4), (7.0, 7.6, -17.6), (8.6, 5.2, -16.6)].iter().map(|(z, h, f)| trough(*z, *h, *f, false)).collect();
    p.rings(&back, true, None, |_, _| POLY);
    p.lid(&back[0], [0.0, 0.0, -1.0], HOLE);
    p.lid(&back[6], [0.0, 0.0, 1.0], POLY);
    // The spring, on its rod.
    p.turned([0.0, -15.6, 0.0], [0.0, 0.0, -1.0], &[(0.0, 187.4), (2.2, 187.4), (2.9, 186.6), (2.9, 176.0)].map(|(r, z)| (r, z)).into_iter().rev().collect::<Vec<_>>(), 14, |_, _| STEEL);
    if fine {
        let coil: Vec<P> = (0..44).flat_map(|i| { let z = 90.0 + i as f32 * 2.1; [(2.6, z), (3.6, z + 0.5), (3.6, z + 1.1), (2.6, z + 1.6)] }).collect();
        p.turned([0.0, -15.6, 0.0], [0.0, 0.0, -1.0], &coil, 10, |_, _| STEEL);
    }
    // The grip.
    let (n, m) = if fine { (40, 34) } else { (16, 8) };
    let mut rings: Vec<Vec<V3>> = (0..=m).map(|j| grip_ring(-20.0 - 88.0 * j as f32 / m as f32, n)).collect();
    let foot = rings[m].clone();
    let mid = middle_of(&foot);
    rings.push(foot.iter().map(|q| add(add(mid, mul(sub(*q, mid), 0.95)), [0.0, -1.6, -0.5])).collect());
    p.rings(&rings, true, None, |_, _| POLY);
    p.lid(&rings[m + 1], [0.0, -1.0, 0.0], DIM);
    if fine {
        stipple(&mut p);
    }
    // Round the trigger, squared off in front, with a hook there for another finger.
    let guard: Vec<(P, f32, f32)> = [(-129.0, -23.0, 11.0, 6.0), (-131.0, -29.0, 11.0, 5.4), (-131.4, -37.0, 11.0, 5.2), (-132.6, -45.0, 11.0, 5.0), (-136.2, -51.6, 10.6, 4.6)].iter().map(|(z, y, w, t)| ((*z, *y), *w, *t)).collect();
    p.bar(&guard, POLY);
    let under: Vec<(P, f32, f32)> = [(-136.6, -52.2, 10.6, 4.4), (-129.0, -54.2, 10.8, 4.8), (-112.0, -55.4, 10.8, 4.4), (-94.0, -55.0, 10.8, 4.4), (-80.0, -53.0, 11.2, 4.8), (-70.0, -48.6, 12.4, 6.4), (-60.0, -43.0, 14.0, 9.0), (-52.0, -39.0, 15.0, 10.0)].iter().map(|(z, y, w, t)| ((*z, *y), *w, *t)).collect();
    p.bar(&under, POLY);
    if fine {
        for i in 0..5 {
            let y = -31.0 - i as f32 * 3.4;
            let z = -134.0 - 0.06 * i as f32;
            p.block([-4.4, y - 0.7, z - 0.9 - 0.1 * i as f32], [4.4, y + 0.7, z + 1.0], 0.3, POLY);
        }
    }
    // The catch that holds the slide back, what lets it off, the magazine's button, and the pins.
    p.plate(&[(-90.0, -14.0), (-66.0, -14.0), (-58.0, -13.0), (-56.4, -14.6), (-58.0, -17.4), (-68.0, -18.2), (-90.0, -17.8)], 12.6, 14.6, 0.5, BLACK, BLACK);
    if fine {
        for i in 0..4 {
            p.block([14.2, -16.9, -65.6 + i as f32 * 2.0], [15.3, -14.0, -64.6 + i as f32 * 2.0], 0.25, BLACK);
        }
    }
    p.turned([12.9, -32.0, -61.0], [1.0, 0.0, 0.0], &[(4.6, 0.0), (4.6, 1.0), (4.1, 2.2), (3.4, 2.3), (3.0, 1.9), (0.0, 1.9)], 18, |_, _| POLY);
    for s in [1.0f32, -1.0] {
        p.plate(&[(-116.0, -14.6), (-106.0, -14.6), (-106.0, -18.2), (-116.0, -18.2)], 12.6 * s, 14.4 * s, 0.4, BLACK, BLACK);
        for (z, y, r) in [(-97.0, -20.4, 2.3), (-72.0, -22.0, 1.9), (-31.0, -24.0, 2.3)] {
            p.turned([12.7 * s, y, z], [s, 0.0, 0.0], &[(r, 0.0), (r, 0.35), (r * 0.8, 0.5), (0.0, 0.5)], 12, |_, _| STEEL);
        }
    }
    p
}

/// What keeps it from slipping: a point for each of some hundreds of places on both its sides, and down its back.
fn stipple(p: &mut Part) {
    let (mut y, mut row) = (-33.0f32, 0);
    while y > -101.0 {
        for (from, to) in [(-0.56f32, 0.56f32), (PI - 0.56, PI + 0.56)] {
            // As far apart along it, wherever round it they are.
            let ends = (grip_at(y, from), grip_at(y, to));
            let n = 13 - row % 2;
            for i in 0..n {
                let want = lerp(ends.0[2], ends.1[2], (i as f32 + 0.5) / n as f32);
                let (mut lo, mut hi) = (from, to);
                for _ in 0..12 {
                    let m = (lo + hi) / 2.0;
                    if (grip_at(y, m)[2] < want) == (ends.0[2] < ends.1[2]) { lo = m } else { hi = m }
                }
                let a = (lo + hi) / 2.0;
                let at = grip_at(y, a);
                let out = norm(cross(sub(grip_at(y, a + 0.02), at), sub(grip_at(y - 1.0, a), at)));
                let out = if out[0] * at[0] < 0.0 { mul(out, -1.0) } else { out };
                let along = norm(sub(grip_at(y, a + 0.02), grip_at(y, a - 0.02)));
                let up = cross(out, along);
                let base = |u: f32, v: f32| add(at, add(mul(along, u * 1.35), mul(up, v * 1.05)));
                let tip = |u: f32, v: f32| add(add(at, mul(out, 0.85)), add(mul(along, u * 0.40), mul(up, v * 0.34)));
                let c = [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)];
                for k in 0..4 {
                    let (a, b) = (c[k], c[(k + 1) % 4]);
                    let q = [base(a.0, a.1), base(b.0, b.1), tip(b.0, b.1), tip(a.0, a.1)];
                    p.bit(q, add(sub(middle_of(&q), at), mul(out, 0.2)), POLY);
                }
                p.bit(c.map(|(u, v)| tip(u, v)), out, POLY);
            }
        }
        y -= 2.15;
        row += 1;
    }
}

/// About its pin, at 0.
fn trigger() -> Part {
    let mut p = Part::default();
    let path: Vec<(P, f32, f32)> = [(0.0, 3.0, 7.4, 6.0), (0.4, -3.0, 7.4, 6.0), (2.6, -9.0, 7.4, 5.0), (2.8, -15.0, 7.4, 4.4), (0.2, -20.5, 7.0, 3.8), (-3.4, -24.6, 6.4, 3.0)].iter().map(|(z, y, w, t)| ((*z, *y), *w, *t)).collect();
    p.bar(&path, BLACK);
    // The one inside it, that has to be pressed first.
    let small: Vec<(P, f32, f32)> = [(-2.4, -5.0, 2.4, 3.0), (-0.6, -10.0, 2.4, 3.6), (-0.4, -15.0, 2.4, 3.6), (-2.2, -19.4, 2.4, 2.6)].iter().map(|(z, y, w, t)| ((*z, *y), *w, *t)).collect();
    p.bar(&small, STEEL);
    p
}

const TRIGGER_PIN: V3 = [0.0, -24.0, -99.0];
const SELECTOR_AT: V3 = [12.4, -1.2, -19.0];

/// About its own middle: a drum with a lever on it, up.
fn selector() -> Part {
    let mut p = Part::default();
    p.turned([0.0; 3], [1.0, 0.0, 0.0], &[(5.0, 0.0), (5.0, 1.8), (4.4, 2.5), (0.0, 2.5)], 20, |_, _| STEEL);
    p.plate(&[(-1.7, -1.0), (1.7, -1.0), (1.3, 5.4), (0.0, 6.4), (-1.3, 5.4)], 2.2, 4.2, 0.5, BLACK, BLACK);
    p.turned([4.2, 4.0, 0.0], [1.0, 0.0, 0.0], &[(0.6, 0.0), (0.6, 0.1), (0.0, 0.1)], 8, |_, _| PAINTED_WHITE);
    p
}

/// A magazine that's more than twice as long as the grip it's in.
fn magazine(fine: bool) -> Part {
    let mut p = Part::default();
    // Cut across: round at the corners, with a groove along both its sides.
    let ring = |y: f32, k: f32| -> Vec<V3> {
        let half = [(10.9, -8.0), (10.9, -4.6), (9.9, -3.8), (9.9, 5.8), (10.9, 6.6), (10.9, 11.0), (9.6, 14.6), (6.0, 16.4)];
        let front = [(4.4, -16.6), (8.6, -14.2)];
        let one: Vec<P> = front.iter().chain(&half).copied().collect();
        one.iter().copied().chain(one.iter().rev().map(|(x, z)| (-x, *z))).map(|(x, z)| [x * k, y, grip_z(y) + z * k]).collect()
    };
    let end = -207.0;
    p.rings(&[ring(-15.0, 0.96), ring(-17.0, 1.0), ring(-108.0, 1.0), ring(-150.0, 1.0), ring(end, 1.0)], true, None, |_, _| BLACK);
    p.lid(&ring(-15.0, 0.96), [0.0, 1.0, 0.0], DIM);
    // Holes down it, to count what's left by.
    if fine {
        for i in 0..8 {
            let y = -119.0 - i as f32 * 10.4;
            for s in [1.0f32, -1.0] {
                let at = [9.9 * s, y, grip_z(y) + 1.2];
                p.turned(at, [s, 0.0, 0.0], &[(2.7, 0.06), (2.1, 0.06)], 14, |_, _| HOLE);
                p.turned(at, [s, 0.0, 0.0], &[(2.1, 0.06), (1.5, 0.5), (0.0, 0.7)], 14, |_, _| BRASS);
            }
        }
    }
    // Its foot: a plate that's wider, and what it's dropped on.
    let base = |y: f32, k: f32, dz: f32| -> Vec<V3> {
        [(5.0, -20.5), (11.6, -18.0), (13.2, -13.0), (13.2, 14.0), (11.6, 18.4), (6.0, 20.4)].iter().copied().chain([(-6.0, 20.4), (-11.6, 18.4), (-13.2, 14.0), (-13.2, -13.0), (-11.6, -18.0), (-5.0, -20.5)]).map(|(x, z): P| [x * k, y, grip_z(y) + z * k + dz]).collect()
    };
    let rings = [base(end + 3.0, 0.93, 0.0), base(end + 1.6, 1.0, 0.0), base(end - 3.0, 1.0, 0.0), base(end - 3.4, 0.95, 0.0), base(end - 4.4, 0.95, 0.0), base(end - 4.8, 1.0, 0.0), base(end - 10.0, 1.0, 0.0), base(end - 12.0, 0.90, 0.0)];
    p.rings(&rings, true, None, |_, _| POLY);
    p.lid(&rings[0], [0.0, 1.0, 0.0], POLY);
    p.lid(&rings[7], [0.0, -1.0, 0.0], POLY);
    p
}

/// A case's outline: its rim, the groove over it, and its mouth; from its foot, 19 long.
fn case_line() -> Vec<P> {
    vec![(0.0, 0.5), (2.3, 0.5), (2.4, 0.0), (4.6, 0.0), (4.95, 0.4), (4.95, 1.3), (4.3, 1.7), (4.3, 2.3), (4.95, 3.1), (4.85, 11.0), (4.75, 19.0), (4.4, 19.1), (4.3, 18.6), (4.3, 7.0), (0.0, 7.0)]
}

fn case(fine: bool) -> Part {
    let mut p = Part::default();
    let line = if fine { case_line() } else { vec![(0.0, 0.0), (4.9, 0.0), (4.9, 1.4), (4.4, 1.9), (4.9, 2.8), (4.75, 19.0), (0.0, 18.9)] };
    let line: Vec<P> = line.into_iter().map(|(r, z)| (r, z - 9.5)).collect();
    p.turned([0.0; 3], [0.0, 0.0, -1.0], &line.into_iter().collect::<Vec<_>>(), if fine { 24 } else { 10 }, |k, _| match (fine, k) {
        (true, 0) => STEEL,
        (true, 12) => Of::Flat([70, 46, 16]),
        (true, 13) | (false, 5) => Of::Flat([26, 18, 10]),
        _ => BRASS,
    });
    p
}

/// A cartridge, its case's foot at 0.
fn round() -> Part {
    let mut p = Part::default();
    p.turned([0.0; 3], [0.0, 0.0, -1.0], &case_line()[..11], 20, |_, _| BRASS);
    bullet(&mut p, 18.8, 20);
    p
}

/// A bullet, its foot `from` along -z.
fn bullet(p: &mut Part, from: f32, n: usize) {
    let line = [(4.7, 0.0), (4.7, 1.6), (4.45, 4.0), (3.9, 6.4), (3.0, 8.6), (1.8, 10.0), (0.0, 10.6)];
    p.turned([0.0, 0.0, -from], [0.0, 0.0, -1.0], &line, n, |k, i| {
        // Copper, which nothing here's a picture for: light on one side of it, by hand.
        let up = (i as f32 / n as f32 * TAU).cos();
        Of::Flat(shade(COPPER, (0.72 + 0.42 * up + if k > 2 { 0.10 } else { 0.0 }).clamp(0.3, 1.35)))
    });
}

impl Gun {
    fn new(fine: bool) -> Gun {
        Gun { slide: slide(fine).eased(), barrel: barrel(fine).eased(), frame: frame(fine).eased(), trigger: trigger().eased(), selector: selector().eased(), magazine: magazine(fine).eased(), round: round().eased(), case: case(fine).eased() }
    }

    /// It, put by `x` (from its millimeters), working as `w` says, seen from `eye`.
    #[allow(clippy::too_many_arguments)]
    fn show(&self, out: &mut Mesh, shine: &Shine, x: &Xf, w: Worked, eye: V3, near: &[Near], id: u16) {
        let back = w.back.clamp(0.0, 1.05) * RUN;
        let moved = |t: V3| Xf::moved(t).then(*x);
        shine.show(out, &self.frame, x, eye, near, id);
        shine.show(out, &self.magazine, x, eye, near, id);
        shine.show(out, &self.slide, &moved([0.0, 0.0, back]), eye, near, id);
        // The barrel goes back with it a little way, and its back end drops out of its lock as it does.
        let k = smooth((back - 0.8) / (LOCKED + 1.5));
        let tilt = Xf::about([0.0, -4.0, -176.0], [0.066 * k, 0.0, 0.0]).then(Xf::moved([0.0, -0.8 * k, back.min(LOCKED)]));
        shine.show(out, &self.barrel, &tilt.then(*x), eye, near, id);
        if back > 8.0 {
            // The next one, up from the magazine, and in.
            let up = w.fed.clamp(0.0, 1.0);
            let at = Xf::about([0.0; 3], [0.10 * (1.0 - up), 0.0, 0.0]).then(moved([0.0, lerp(-7.6, -1.6, smooth(up * 1.6)), lerp(-34.0, -62.0, up)]));
            shine.show(out, &self.round, &at, eye, near, id);
        }
        let pull = Xf::about([0.0; 3], [-0.24 * w.pull.clamp(0.0, 1.0), 0.0, 0.0]).then(moved(TRIGGER_PIN));
        shine.show(out, &self.trigger, &pull, eye, near, id);
        let over = Xf::about([0.0; 3], [PI * w.auto.clamp(0.0, 1.0), 0.0, 0.0]).then(moved(add(SELECTOR_AT, [0.0, 0.0, back])));
        shine.show(out, &self.selector, &over, eye, near, id);
    }
}
// --- The long blade --------------------------------------------------------------------------------------------------------------------------

/// In meters: held at 0, its point toward -z, its edge down.
const BLADE: f32 = 0.86;

/// How far up its back is there, `z` from the guard: it bends a little.
fn bow(z: f32) -> f32 {
    0.060 * (z / BLADE).powi(2)
}

fn blade() -> Part {
    let mut p = Part::default();
    let from = 0.135f32;
    // Cut across: its back, the ridge along each side of it, where it was hardened, and its edge.
    let cut = |z: f32, k: f32| -> Vec<V3> {
        let y = bow(z);
        let up = 0.030 * (1.0 - 0.25 * z / BLADE);
        [(0.0025, up), (0.0050, up * 0.36), (0.0032, -up * 0.42), (0.0, -up), (-0.0032, -up * 0.42), (-0.0050, up * 0.36), (-0.0025, up)].iter().map(|(x, h)| [x * k, y + h * k + if k < 1.0 { up * (1.0 - k) } else { 0.0 }, -from - z]).collect()
    };
    let n = 18;
    let mut rings: Vec<Vec<V3>> = (0..=n).map(|i| cut(BLADE * 0.95 * i as f32 / n as f32, 1.0)).collect();
    rings.push(cut(BLADE * 0.975, 0.72));
    rings.push(cut(BLADE * 0.992, 0.36));
    rings.push(cut(BLADE, 0.04));
    p.rings(&rings, true, None, |_, _| STEEL);
    // The collar, the guard, and the grip: skin with cord over it, crossed.
    p.block([-0.007, -0.030, -from - 0.022], [0.007, 0.032, -from + 0.004], 0.002, BRASS);
    p.turned([0.0, 0.0, -from + 0.012], [0.0, 0.0, -1.0], &[(0.030, -0.004), (0.052, -0.004), (0.055, 0.0), (0.052, 0.005), (0.0, 0.005)], 24, |_, _| BLACK);
    p.turned([0.0, 0.0, -from + 0.012], [0.0, 0.0, 1.0], &[(0.052, 0.004), (0.0, 0.004)], 24, |_, _| BLACK);
    let grip = |z: f32, k: f32| (0..12).map(|i| { let (s, c) = (i as f32 / 12.0 * TAU).sin_cos(); [0.0145 * k * s, 0.0205 * k * c, z] }).collect::<Vec<V3>>();
    p.rings(&[grip(-from + 0.012, 1.0), grip(-0.06, 0.95), grip(0.05, 0.95), grip(0.125, 1.02)], true, None, |_, _| Of::Flat([30, 34, 34]));
    for i in 0..9 {
        let z = -from + 0.026 + i as f32 * 0.0275;
        for s in [1.0f32, -1.0] {
            let d = |r: f32| [[0.0152 * s, 0.0, z - r], [0.0142 * s, r * 0.72, z], [0.0152 * s, 0.0, z + r], [0.0142 * s, -r * 0.72, z]];
            p.bit(d(0.0088), [s, 0.0, 0.0], Of::Flat([196, 204, 186]));
        }
        let (a, b) = (z - 0.0137, z + 0.0137);
        for (x, y) in [(a, b), (b, a)] {
            p.rings(&[(0..=6).map(|k| { let t = k as f32 / 6.0; let an = -1.35 + 2.7 * t; [0.0168 * an.cos(), 0.0222 * an.sin(), lerp(x, y, t) - 0.003] }).collect(), (0..=6).map(|k| { let t = k as f32 / 6.0; let an = -1.35 + 2.7 * t; [0.0168 * an.cos(), 0.0222 * an.sin(), lerp(x, y, t) + 0.003] }).collect()], false, Some([1.0, 0.0, 0.0]), |_, _| POLY);
            p.rings(&[(0..=6).map(|k| { let t = k as f32 / 6.0; let an = -1.35 + 2.7 * t; [-0.0168 * an.cos(), 0.0222 * an.sin(), lerp(x, y, t) - 0.003] }).collect(), (0..=6).map(|k| { let t = k as f32 / 6.0; let an = -1.35 + 2.7 * t; [-0.0168 * an.cos(), 0.0222 * an.sin(), lerp(x, y, t) + 0.003] }).collect()], false, Some([-1.0, 0.0, 0.0]), |_, _| POLY);
        }
    }
    p.turned([0.0, 0.0, 0.122], [0.0, 0.0, 1.0], &[(0.0215, 0.0), (0.0225, 0.006), (0.020, 0.016), (0.0, 0.018)], 16, |_, _| BLACK);
    p.eased()
}
// --- The road --------------------------------------------------------------------------------------------------------------------------------

/// Half as wide as it is, from wall to wall; how far a lane is across, and where the first begins; how high the walls are.
const HALF: f32 = 7.7;
const LANE: f32 = 3.2;
const WALL: f32 = 4.6;
/// How far apart what's beside it is: a slab of its concrete, a panel of its wall, a light pole and a gantry.
const SLAB: f32 = 5.0;
const PANEL: f32 = 6.0;
const POLE: f32 = 30.0;
/// How far it's seen before the haze has it all, and what the haze is.
const REACH: f32 = 430.0;
const THICK: f32 = 1.0 / 165.0;
const HAZE: Rgb = [208, 233, 206];

const PALE_WALL: Rgb = [178, 197, 172];

/// The freeway as a picture has it: which way it bends (1 over how wide a ring it'd be: to +x, ahead), and how far along it the picture is.
/// What's on it is so far along (z, where it's straight), so far across and so high.
#[derive(Clone, Copy)]
struct Road {
    bend: f32,
    along: f32,
}

/// The light on what faces `n`, out in the open: from the Sun, the sky and the road.
fn daylight(n: V3) -> f32 {
    let sun = dot(n, norm(SUN)).max(0.0);
    0.40 + 0.62 * sun + 0.12 * n[1]
}

/// `c` in the shade or the sun, and what the haze has made of it `far` off: only of what's past where the picture's own fog leaves off.
fn hazed(c: Rgb, light: f32, far: f32) -> Rgb {
    let k = 1.0 - (-(far - 40.0).max(0.0) * THICK).exp();
    std::array::from_fn(|i| { let v = (f32::from(c[i]) * light).min(255.0); (v + (f32::from(HAZE[i]) - v) * k) as u8 })
}

impl Road {
    /// Where so far along it, across it and up is; and the space there, its front (-z) back the way we came.
    fn at(&self, z: f32, x: f32, y: f32) -> V3 {
        let a = z * self.bend;
        let (s, c) = a.sin_cos();
        if self.bend.abs() < 1e-6 {
            return [x, y, z];
        }
        let r = 1.0 / self.bend;
        [r - (r - x) * c, y, (r - x) * s]
    }

    /// A space so far along it and across, that's turned as it is there: z along it, x across.
    fn space(&self, z: f32, x: f32, y: f32) -> Xf {
        Xf::about([0.0; 3], [0.0, z * self.bend, 0.0]).then(Xf::moved(self.at(z, x, y)))
    }

    /// Everything of it that `cam` could see: its slabs, its walls, its lamps.
    fn lay(&self, out: &mut Mesh, cam: &Cam, small: bool) {
        let (eye, _, _, ahead, _) = cam.basis();
        let flat = |p: V3| live::length([p[0] - eye[0], 0.0, p[2] - eye[2]]);
        // Which stretch of it's seen: before us, and a little behind.
        let level = ahead[2] / ahead[0].hypot(ahead[2]).max(1e-3);
        let (back, on) = (if level > 0.6 { 4.0 } else if level > 0.0 { 40.0 } else { REACH }, if level < -0.6 { 4.0 } else if level < 0.0 { 40.0 } else { REACH });
        let (from, to) = (eye[2] - back, eye[2] + on);
        let side = |z: f32| (z - eye[2]).abs();
        let mut put = |p: [V3; 4], toward: V3, c: Rgb, light: f32| {
            let mid = middle_of(&p);
            if p.iter().any(|q| dot(sub(*q, eye), ahead) > 0.1) {
                out.push(quad(p, toward, color(hazed(c, light, flat(mid))).unlit()));
            }
        };
        // The ground, a slab at a time and then by stretches of them: lanes, each darker down its middle, where engines drip.
        let first = ((from + self.along) / SLAB).floor() as i32;
        let mut n = first;
        let lanes: Vec<(f32, f32, Rgb)> = {
            let edge = LANE * 2.0;
            let mut all = vec![(-HALF, -edge - 0.62, [122, 134, 124]), (-edge - 0.62, -edge - 0.08, [150, 163, 151]), (-edge - 0.08, -edge + 0.06, [226, 216, 138])];
            for l in 0..4 {
                let x = -edge + l as f32 * LANE;
                let c = [[178, 195, 175], [170, 187, 168], [174, 191, 171], [167, 183, 165]][l];
                all.extend([(x + if l == 0 { 0.06 } else { 0.0 }, x + 0.42, c), (x + 0.42, x + 1.02, shade(c, 0.93)), (x + 1.02, x + 2.02, shade(c, 0.985)), (x + 2.02, x + 2.62, shade(c, 0.92)), (x + 2.62, x + LANE - if l == 3 { 0.06 } else { 0.0 }, c)]);
            }
            all.extend([(edge - 0.06, edge + 0.08, [238, 246, 236]), (edge + 0.08, HALF, [146, 159, 147])]);
            all
        };
        while (n as f32) * SLAB - self.along < to {
            let z0 = n as f32 * SLAB - self.along;
            let far = side(z0 + SLAB / 2.0);
            // Even slabs, so that the same are joined whenever it's asked.
            let many = if far < 45.0 { 1 } else if far < 110.0 { 2 } else { 6 };
            let many = many - n.rem_euclid(many);
            let z1 = z0 + many as f32 * SLAB;
            let tone = if many == 1 { 0.965 + 0.07 * chance(n as u32, 3) } else { 1.0 };
            for (i, (a, b, c)) in lanes.iter().enumerate() {
                if small && i > 2 && i < 23 && (i - 3) % 5 != 0 {
                    continue;
                }
                let b = if small && (3..23).contains(&i) { a + LANE } else { *b };
                // The wall's shadow, over the left of it.
                let shade = if *a < -HALF + 2.4 && *a > -HALF - 1.0 { 0.60 } else { 0.97 };
                put([self.at(z0, *a, 0.0), self.at(z0, b, 0.0), self.at(z1, b, 0.0), self.at(z1, *a, 0.0)], [0.0, 1.0, 0.0], *c, shade * tone);
            }
            if many == 1 && !small {
                // Where slabs meet; and the joins along it.
                for l in 0..4 {
                    let x = -LANE * 2.0 + l as f32 * LANE;
                    put([self.at(z0 - 0.03, x, 0.004), self.at(z0 - 0.03, x + LANE, 0.004), self.at(z0 + 0.03, x + LANE, 0.004), self.at(z0 + 0.03, x, 0.004)], [0.0, 1.0, 0.0], [104, 116, 106], 0.95);
                }
            }
            n += many;
        }
        // The lanes' dashes.
        let mut n = ((from + self.along) / 8.0).floor() as i32;
        while (n as f32) * 8.0 - self.along < to.min(eye[2] + 200.0) {
            let z0 = n as f32 * 8.0 - self.along;
            for l in 1..4 {
                let x = -LANE * 2.0 + l as f32 * LANE;
                put([self.at(z0, x - 0.07, 0.008), self.at(z0, x + 0.07, 0.008), self.at(z0 + 2.6, x + 0.07, 0.008), self.at(z0 + 2.6, x - 0.07, 0.008)], [0.0, 1.0, 0.0], [240, 248, 238], 1.0);
            }
            n += 1;
        }
        // The walls: slats on a base, a cap along the top; fewer and flatter the further off they are.
        let mut n = ((from + self.along) / PANEL).floor() as i32;
        while (n as f32) * PANEL - self.along < to {
            let z0 = n as f32 * PANEL - self.along;
            let far = side(z0 + PANEL / 2.0);
            let ribs = if small { if far < 40.0 { 3 } else { 1 } } else if far < 34.0 { 10 } else if far < 90.0 { 5 } else { 1 };
            for s in [-1.0f32, 1.0] {
                let who = chance(n as u32, if s > 0.0 { 11 } else { 12 });
                let c = shade(PALE_WALL, 0.93 + 0.12 * who);
                let inward = |z: f32| { let a = z * self.bend; [-s * a.cos(), 0.0, s * a.sin()] };
                let face = inward(z0);
                // The one on the right has the Sun on it.
                let lit = daylight([-s, 0.0, 0.0]) * if s < 0.0 { 0.80 } else { 1.0 };
                let (x, x1) = (HALF * s, (HALF + 0.17) * s);
                let z1 = z0 + PANEL;
                // Its foot, that turns wheels back: a slope and a lip.
                put([self.at(z0, x - 0.42 * s, 0.0), self.at(z1, x - 0.42 * s, 0.0), self.at(z1, x - 0.10 * s, 0.34), self.at(z0, x - 0.10 * s, 0.34)], [face[0], 0.8, face[2]], c, lit * 1.10 + 0.10);
                put([self.at(z0, x - 0.10 * s, 0.34), self.at(z1, x - 0.10 * s, 0.34), self.at(z1, x - 0.02 * s, 0.92), self.at(z0, x - 0.02 * s, 0.92)], face, c, lit * 1.04);
                let each = PANEL / ribs as f32;
                for r in 0..ribs {
                    let a = z0 + r as f32 * each;
                    let up = [0.92, WALL];
                    let wall = |z0: f32, x0: f32, z1: f32, x1: f32| [self.at(z0, x0, up[0]), self.at(z1, x1, up[0]), self.at(z1, x1, up[1]), self.at(z0, x0, up[1])];
                    if ribs == 1 {
                        put(wall(a, x, a + each, x), face, c, lit * 0.90);
                        continue;
                    }
                    // A slat, its side, what's behind it, and its other side.
                    let (b, d) = (a + each * 0.54, a + each);
                    put(wall(a, x, b, x), face, c, lit * (0.97 + 0.07 * chance((n * 16 + r) as u32, 9)));
                    put(wall(b, x1, d, x1), face, c, lit * 0.66);
                    if far < 60.0 {
                        put([self.at(b, x, 0.92), self.at(d, x, 0.92), self.at(d, x1, 0.92), self.at(b, x1, 0.92)], [0.0, 1.0, 0.0], c, if s < 0.0 { 0.50 } else { 1.02 });
                    }
                    let across = |z: f32, w: f32, l: f32, put: &mut dyn FnMut([V3; 4], V3, Rgb, f32)| { let h = z * self.bend; put(wall(z, x, z, x1), [w * h.sin(), 0.0, w * h.cos()], c, l) };
                    across(b, 1.0, daylight([0.0, 0.0, 1.0]) * 0.85, &mut put);
                    across(a, -1.0, 0.42, &mut put);
                }
                // The cap.
                put([self.at(z0, x - 0.10 * s, WALL), self.at(z1, x - 0.10 * s, WALL), self.at(z1, x - 0.10 * s, WALL + 0.26), self.at(z0, x - 0.10 * s, WALL + 0.26)], face, c, lit * 1.12);
                put([self.at(z0, x - 0.10 * s, WALL), self.at(z1, x - 0.10 * s, WALL), self.at(z1, x + 0.17 * s, WALL), self.at(z0, x + 0.17 * s, WALL)], [0.0, -1.0, 0.0], c, 0.35);
            }
            n += 1;
        }
        // Lamps over it, from one wall and then the other.
        let mut bars = Mesh::new();
        let mut n = ((from + self.along) / POLE).floor() as i32;
        while (n as f32) * POLE - self.along < to {
            let z = n as f32 * POLE - self.along;
            let s = if n % 2 == 0 { 1.0f32 } else { -1.0 };
            let far = flat(self.at(z, 0.0, 0.0));
            let c = hazed([92, 106, 96], 0.8, far);
            let thick = 0.055f32.max(far * 0.0011);
            let (x, y) = ((HALF + 0.35) * s, 9.4);
            let path = [(x, 0.9), (x, y - 0.9), (x - 0.25 * s, y - 0.25), (x - 0.9 * s, y + 0.1), (x - 2.9 * s, y + 0.35)];
            for w in path.windows(2) {
                bars.extend(live::rod(self.at(z, w[0].0, w[0].1), self.at(z, w[1].0, w[1].1), thick * if w[0].1 < 5.0 { 1.3 } else { 1.0 }, color(c).unlit()));
            }
            let head = self.space(z, x - 3.3 * s, y + 0.36);
            let p = |x: f32, y: f32, z: f32| head.p([x, y, z]);
            put([p(-0.55, 0.0, -0.16), p(0.55, 0.0, -0.16), p(0.55, 0.0, 0.16), p(-0.55, 0.0, 0.16)], [0.0, -1.0, 0.0], [214, 226, 210], 1.0);
            put([p(-0.55, 0.0, -0.16), p(0.55, 0.0, -0.16), p(0.45, 0.17, -0.10), p(-0.45, 0.17, -0.10)], [0.0, 0.2, -1.0], [92, 106, 96], 0.8);
            put([p(-0.55, 0.0, 0.16), p(0.55, 0.0, 0.16), p(0.45, 0.17, 0.10), p(-0.45, 0.17, 0.10)], [0.0, 0.2, 1.0], [92, 106, 96], 0.9);
            n += 1;
        }
        out.append(&mut bars);
    }

    /// The sky over it, down to where it ends; and a town that's nowhere near.
    fn sky(&self, s: &mut Stage, cam: &Cam, out: &mut Mesh) {
        let (eye, _, _, ahead, _) = cam.basis();
        let flat = norm([ahead[0], 0.0, ahead[2]]);
        let low = live::onto(cam, s, add(eye, mul(flat, 100.0))).map_or(if ahead[1] > 0.0 { 900.0 } else { -400.0 }, |p| p.0.1);
        s.ground(Paint::Along((0.0, low - 520.0), (0.0, low + 10.0), &[(0.0, [138, 180, 150]), (0.35, [176, 209, 182]), (0.75, [212, 234, 212]), (1.0, [222, 240, 220])]));
        if s.small() {
            return;
        }
        for i in 0..46u32 {
            let a = i as f32 / 46.0 * TAU + 0.05 * chance(i, 40);
            let way = [a.sin(), 0.0, a.cos()];
            if dot(way, flat) < 0.35 {
                continue;
            }
            // Taller in the middle of it.
            let tall = 9.0 + 22.0 * chance(i, 41) + 60.0 * (0.5 + 0.5 * (a * 2.0 - 0.7).cos()).powi(6) * chance(i, 42);
            let wide = 9.0 + 12.0 * chance(i, 43);
            let far = 380.0 + 70.0 * chance(i, 44);
            let mid = add([eye[0], 0.0, eye[2]], mul(way, far));
            let across = mul([way[2], 0.0, -way[0]], wide);
            let k = 0.80 + 0.10 * chance(i, 45);
            let c: Rgb = std::array::from_fn(|j| lerp([112.0, 142.0, 122.0][j], f32::from(HAZE[j]), k) as u8);
            out.push(quad([sub(mid, across), add(mid, across), add(add(mid, across), [0.0, tall, 0.0]), add(sub(mid, across), [0.0, tall, 0.0])], mul(way, -1.0), color(c).unlit()));
        }
    }
}
// --- The big car -----------------------------------------------------------------------------------------------------------------------------

/// Theirs, in meters: its wheels on y 0, its nose toward -z, x to its left.
struct Suv {
    /// All of it that's steel, but for what's in the other three: its front and side windows, its wheels (about their own middles, their outsides
    /// to +x), and what's under it.
    body: Part,
    glass: Part,
    wheel: Part,
    under: Part,
    /// What a blade has left along its right side, once it has gone all the way.
    gash: Part,
}

const WHEELS: [V3; 4] = [[0.80, 0.42, -1.44], [-0.80, 0.42, -1.44], [0.80, 0.42, 1.36], [-0.80, 0.42, 1.36]];
const TIRE: f32 = 0.42;
const NOSE: f32 = -2.30;
const TAIL: f32 = 2.30;
/// How high its sides go, to the windows; and how high it is.
const BELT: f32 = 1.06;
const ROOF: f32 = 1.74;

const PAINT: Of = Of::Gloss(Gloss::Paint);
const SILVER: Of = Of::Gloss(Gloss::Silver);
const CREAMY: Of = Of::Gloss(Gloss::Cream);
const LEATHER: Of = Of::Gloss(Gloss::Leather);
const GLASS: Of = Of::Gloss(Gloss::Glass);

/// Round at a corner: from 0 at `a` up to 1 at `b`, as a quarter of a ring goes.
fn quarter(v: f32, a: f32, b: f32) -> f32 {
    let k = span(v, a.min(b), (b - a).abs());
    let k = if b < a { 1.0 - k } else { k };
    (1.0 - (1.0 - k) * (1.0 - k)).max(0.0).sqrt()
}

/// How far out its side is, there: fuller over the wheels, a line along it under the handles, and round at both its ends.
fn flank(z: f32, y: f32) -> f32 {
    let up = |a: f32, b: f32| smooth(span(y, a, b - a));
    let mut x = 0.905 + 0.045 * up(0.30, 0.52) - 0.012 * up(0.62, 0.80) + 0.020 * up(0.80, 0.83) - 0.052 * up(0.86, BELT);
    for w in [WHEELS[0], WHEELS[2]] {
        let far = ((z - w[2]).powi(2) + (y - w[1]).powi(2)).sqrt();
        x += 0.034 * (1.0 - smooth(span(far, 0.52, 0.16)));
    }
    x - 0.20 * (1.0 - quarter(z, NOSE, NOSE + 0.34)) - 0.12 * (1.0 - quarter(z, TAIL, TAIL - 0.22))
}

/// Where its side ends, below: its sill, but over a wheel.
fn hem(z: f32) -> f32 {
    WHEELS.iter().step_by(2).map(|w| { let d = 0.515 * 0.515 - (z - w[2]).powi(2); if d > 0.0 { w[1] + d.sqrt() } else { 0.0 } }).fold(0.34, f32::max)
}

/// How high its sides go: to its windows, and lower to its nose.
fn shoulder(z: f32) -> f32 {
    BELT - 0.075 * smooth(span(-z, 0.95, 1.2)) - 0.075 * (1.0 - quarter(z, NOSE, NOSE + 0.12))
}

impl Suv {
    fn new(fine: bool) -> Suv {
        Suv { body: Suv::body(fine).eased(), glass: Suv::glass().eased(), wheel: Suv::wheel(fine).eased(), under: Suv::under(fine).eased(), gash: Suv::gash(TAIL) }
    }

    fn body(fine: bool) -> Part {
        let mut p = Part::default();
        // Cuts across it, closer together where it bends: at its ends and over its wheels.
        let mut zs: Vec<f32> = vec![NOSE, NOSE + 0.02, NOSE + 0.06, NOSE + 0.12, NOSE + 0.20, NOSE + 0.34, -0.85, -0.6, -0.2, 0.2, 0.55, 1.95, 2.02, TAIL - 0.22, TAIL - 0.12, TAIL - 0.06, TAIL - 0.02, TAIL];
        let m = if fine { 16 } else { 8 };
        for w in WHEELS.iter().step_by(2) {
            zs.extend((0..=m).map(|i| w[2] - 0.515 * (i as f32 / m as f32 * PI).cos()));
            zs.extend([w[2] - 0.516, w[2] + 0.516]);
        }
        zs.sort_by(f32::total_cmp);
        zs.dedup_by(|a, b| (*a - *b).abs() < 0.004);
        let rows: &[f32] = if fine { &[0.0, 0.18, 0.36, 0.50, 0.60, 0.66, 0.72, 0.80, 0.90, 1.0] } else { &[0.0, 0.36, 0.60, 0.70, 1.0] };
        let side = |s: f32| -> Vec<Vec<V3>> {
            zs.iter().map(|z| { let low = hem(*z); rows.iter().map(|k| { let y = lerp(low, shoulder(*z), *k); [flank(*z, y) * s, y, *z] }).collect() }).collect()
        };
        for s in [1.0f32, -1.0] {
            p.rings(&side(s), false, Some([s, 0.0, 0.0]), |k, i| { let z = zs[k.min(zs.len() - 2)] * 0.5 + zs[(k + 1).min(zs.len() - 1)] * 0.5; if lerp(hem(z), shoulder(z), (rows[i] + rows[(i + 1).min(rows.len() - 1)]) / 2.0) < 0.585 { SILVER } else { PAINT } });
            // Round its wheels: a lip, and the dark they're in.
            for w in WHEELS.iter().step_by(2) {
                let arc = |r: f32, x: f32| (0..=20).map(|i| { let a = -0.05 + (PI + 0.10) * i as f32 / 20.0; [x, w[1] + r * a.sin(), w[2] - r * a.cos()] }).collect::<Vec<V3>>();
                let x = 0.972 * s;
                p.rings(&[arc(0.512, x - 0.05 * s), arc(0.512, x + 0.012 * s), arc(0.555, x + 0.012 * s), arc(0.575, x - 0.012 * s)], false, Some([s, 0.0, 0.0]), |_, _| POLY);
                p.rings(&[arc(0.512, x - 0.04 * s), arc(0.512, 0.46 * s)], false, Some([0.0, -1.0, 0.0]), |_, _| HOLE);
                p.lid(&arc(0.512, 0.46 * s), [s, 0.0, 0.0], HOLE);
            }
        }
        // Its hood, with a bulge down the middle of it, and its shoulders beside the windows.
        let across: &[f32] = &[-1.0, -0.94, -0.80, -0.56, -0.50, -0.25, 0.0, 0.25, 0.50, 0.56, 0.80, 0.94, 1.0];
        let hood: Vec<Vec<V3>> = zs.iter().filter(|z| **z < -0.55).map(|z| across.iter().map(|k| {
            let x = flank(*z, BELT) * k;
            let bulge = 0.022 * (1.0 - smooth(span(k.abs(), 0.48, 0.10)));
            let edge = 0.050 * smooth(span(1.0 - k.abs(), 0.0, 0.14));
            [x, shoulder(*z) + edge + bulge * span(*z, NOSE + 0.1, 0.4), *z]
        }).collect()).collect();
        p.rings(&hood, false, Some([0.0, 1.0, 0.0]), |_, _| PAINT);
        // Over the windows: its roof, from side to side, and what holds it up.
        let roof = |z: f32| ROOF - 0.10 * (1.0 - quarter(z, -0.50, -0.05)) - 0.06 * (1.0 - quarter(z, 2.14, 1.80));
        let over: Vec<Vec<V3>> = [-0.50f32, -0.44, -0.34, -0.20, 0.0, 0.4, 0.9, 1.4, 1.8, 1.96, 2.08, 2.14].iter().map(|z| [-1.0f32, -0.96, -0.88, -0.70, -0.35, 0.0, 0.35, 0.70, 0.88, 0.96, 1.0].iter().map(|k| [0.755 * k, roof(*z) - 0.012 - 0.06 * k.powi(6) - 0.02 * k * k, *z]).collect()).collect();
        p.rings(&over, false, Some([0.0, 1.0, 0.0]), |_, _| PAINT);
        let under: Vec<Vec<V3>> = over.iter().step_by(11).map(|r| r.iter().map(|q| add(*q, [0.0, -0.03, 0.0])).collect()).collect();
        p.rings(&under, false, Some([0.0, -1.0, 0.0]), |_, _| Of::Flat([58, 66, 60]));
        for s in [1.0f32, -1.0] {
            // Each from its foot to its head: how far along, and how wide, there and there.
            for (z0, w0, z1, w1) in [(-0.93f32, 0.10f32, -0.42f32, 0.09f32), (0.30, 0.11, 0.34, 0.10), (1.22, 0.11, 1.20, 0.10), (2.06, 0.26, 1.97, 0.26)] {
                let (foot, head) = ([0.880 * s, BELT - 0.02, z0], [0.742 * s, roof(z1.clamp(-0.3, 1.8)) - 0.07, z1]);
                let ring = |c: V3, w: f32| [[c[0] + 0.004 * s, c[1], c[2] - w / 2.0], [c[0] + 0.012 * s, c[1], c[2]], [c[0] + 0.004 * s, c[1], c[2] + w / 2.0], [c[0] - 0.05 * s, c[1], c[2] + w / 2.0], [c[0] - 0.05 * s, c[1], c[2] - w / 2.0]].to_vec();
                p.rings(&[ring(foot, w0), ring(head, w1)], true, None, |_, _| if z0 > 0.0 && z0 < 2.0 { BLACK } else { PAINT });
            }
            // A bar on its roof, a strip under its windows, another along its doors, a step, its handles and the lines round its doors.
            let line = |y: f32, off: f32, z0: f32, z1: f32, n: usize| (0..=n).map(|i| { let z = lerp(z0, z1, i as f32 / n as f32); [(flank(z, y) + off) * s, y, z] }).collect::<Vec<V3>>();
            p.rings(&[line(BELT - 0.030, 0.004, -0.9, 2.10, 10), line(BELT - 0.004, 0.006, -0.9, 2.10, 10), line(BELT + 0.012, -0.006, -0.9, 2.10, 10)], false, Some([s, 0.0, 0.0]), |_, _| STEEL);
            p.rings(&[line(0.545, 0.002, -0.88, 0.80, 8), line(0.555, 0.022, -0.88, 0.80, 8), line(0.600, 0.022, -0.88, 0.80, 8), line(0.612, 0.002, -0.88, 0.80, 8)], false, Some([s, 0.0, 0.0]), |_, _| STEEL);
            p.block([(0.70 * s).min(0.965 * s), 0.265, -0.84], [(0.70 * s).max(0.965 * s), 0.315, 0.76], 0.015, POLY);
            p.block([(0.60 * s).min(0.64 * s), ROOF - 0.045, 0.02], [(0.60 * s).max(0.64 * s), ROOF + 0.012, 1.70], 0.012, STEEL);
            for z in [-0.30f32, 0.58] {
                let x = flank(z, 0.875);
                p.block([(x * s).min((x + 0.030) * s), 0.862, z], [(x * s).max((x + 0.030) * s), 0.892, z + 0.17], 0.008, STEEL);
            }
            for z in [-0.88f32, 0.02, 0.84] {
                let cut = |d: f32| (0..=8).map(|i| { let y = lerp(0.36, BELT - 0.03, i as f32 / 8.0); [(flank(z, y) + 0.002) * s, y, z + d] }).collect::<Vec<V3>>();
                p.rings(&[cut(-0.006), cut(0.006)], false, Some([s, 0.0, 0.0]), |_, _| HOLE);
            }
            // The mirror on its door.
            p.block([(0.90 * s).min(1.13 * s), 1.05, -0.78], [(0.90 * s).max(1.13 * s), 1.20, -0.66], 0.03, PAINT);
            // Its lamps, in front: one over the other in a dark box, with an orange one round the corner; and behind, red.
            let (a, b) = ((0.50 * s).min(0.745 * s), (0.50 * s).max(0.745 * s));
            p.block([a, 0.625, NOSE - 0.012], [b, 0.935, NOSE + 0.10], 0.01, STEEL);
            p.block([a + 0.014, 0.640, NOSE - 0.016], [b - 0.014, 0.920, NOSE + 0.05], 0.004, HOLE);
            for y in [0.712f32, 0.848] {
                p.turned([0.622 * s, y, NOSE - 0.017], [0.0, 0.0, -1.0], &[(0.062, 0.0), (0.056, 0.004), (0.050, 0.002), (0.036, 0.004), (0.0, 0.010)], 16, |k, _| if k > 1 { Of::Flat([250, 255, 244]) } else { STEEL });
            }
            p.block([(0.745 * s).min(0.800 * s), 0.640, NOSE + 0.045], [(0.745 * s).max(0.800 * s), 0.920, NOSE + 0.16], 0.008, Of::Flat([226, 150, 62]));
            p.block([(0.665 * s).min(0.775 * s), 0.64, TAIL - 0.06], [(0.665 * s).max(0.775 * s), 1.02, TAIL + 0.014], 0.01, Of::Flat([150, 40, 34]));
            p.block([(0.675 * s).min(0.765 * s), 0.74, TAIL - 0.06], [(0.675 * s).max(0.765 * s), 0.82, TAIL + 0.018], 0.004, Of::Flat([226, 226, 206]));
            p.turned([0.60 * s, 0.455, NOSE - 0.135], [0.0, 0.0, -1.0], &[(0.055, 0.0), (0.048, 0.004), (0.0, 0.012)], 12, |k, _| if k > 0 { Of::Flat([226, 238, 222]) } else { STEEL });
        }
        // Its front: all grille, a chrome frame with a dozen bars in it; and its bumper.
        let nose: Vec<V3> = [-1.0f32, -0.9, -0.5, 0.0, 0.5, 0.9, 1.0].iter().map(|k| [flank(NOSE, 0.98) * k, shoulder(NOSE) + 0.050 * smooth(span(1.0 - k.abs(), 0.0, 0.14)), NOSE]).chain([1.0f32, -1.0].iter().map(|k| [flank(NOSE, 0.5) * k, 0.40, NOSE])).collect();
        p.lid(&nose, [0.0, 0.0, -1.0], PAINT);
        p.block([-0.475, 0.615, NOSE - 0.045], [0.475, 0.955, NOSE + 0.02], 0.022, STEEL);
        p.block([-0.440, 0.648, NOSE - 0.047], [0.440, 0.922, NOSE - 0.02], 0.002, HOLE);
        for i in 1..10 {
            let x = -0.44 + 0.088 * i as f32;
            p.block([x - 0.008, 0.648, NOSE - 0.056], [x + 0.008, 0.922, NOSE - 0.04], 0.004, STEEL);
        }
        for i in 1..4 {
            let y = 0.648 + 0.0685 * i as f32;
            p.block([-0.440, y - 0.010, NOSE - 0.064], [0.440, y + 0.010, NOSE - 0.04], 0.005, STEEL);
        }
        let bumper = |z: f32, d: f32, of: Of, p: &mut Part| {
            let ring = |x: f32| { let back = 0.16 * (1.0 - quarter(1.0 - x.abs() / 0.93, 0.0, 0.30)); [(0.575, 0.0), (0.565, -0.07), (0.535, -0.095), (0.430, -0.100), (0.385, -0.080), (0.320, -0.03), (0.310, 0.02)].iter().map(|(y, o)| [x, *y, z + d * (o + back)]).collect::<Vec<V3>>() };
            let xs = [-0.93f32, -0.91, -0.86, -0.78, -0.66, -0.40, -0.36, 0.0, 0.36, 0.40, 0.66, 0.78, 0.86, 0.91, 0.93];
            p.rings(&xs.map(ring), false, Some([0.0, 0.0, -d]), |_, i| if i == 4 || i == 5 { POLY } else { of });
        };
        bumper(NOSE - 0.03, 1.0, STEEL, &mut p);
        bumper(TAIL + 0.02, -1.0, SILVER, &mut p);
        p.block([-0.26, 0.315, NOSE - 0.120], [0.26, 0.375, NOSE - 0.05], 0.006, HOLE);
        // Its plate: two of something.
        p.block([-0.16, 0.425, NOSE - 0.142], [0.16, 0.525, NOSE - 0.12], 0.004, Of::Flat([214, 226, 208]));
        for x in [-0.045f32, 0.045] {
            for (lo, hi) in [([-0.026f32, 0.500f32], [0.026f32, 0.512f32]), ([-0.026, 0.469], [0.026, 0.481]), ([-0.026, 0.438], [0.026, 0.450]), ([0.014, 0.475], [0.026, 0.512]), ([-0.026, 0.438], [-0.014, 0.475])] {
                p.bit([[x + lo[0], lo[1], NOSE - 0.1425], [x + hi[0], lo[1], NOSE - 0.1425], [x + hi[0], hi[1], NOSE - 0.1425], [x + lo[0], hi[1], NOSE - 0.1425]], [0.0, 0.0, -1.0], Of::Flat([30, 52, 40]));
            }
        }
        // Its back door, and the window in it.
        let back: Vec<V3> = [[-0.80, 0.40], [0.80, 0.40], [0.785, BELT], [-0.785, BELT]].iter().map(|q: &[f32; 2]| [q[0], q[1], TAIL]).collect();
        p.lid(&back, [0.0, 0.0, 1.0], PAINT);
        p.rings(&[vec![[-0.785, BELT, TAIL], [0.785, BELT, TAIL]], vec![[-0.785, BELT + 0.06, TAIL - 0.02], [0.785, BELT + 0.06, TAIL - 0.02]]], false, Some([0.0, 0.3, 1.0]), |_, _| PAINT);
        p.rings(&[vec![[-0.74, BELT + 0.06, TAIL - 0.02], [0.74, BELT + 0.06, TAIL - 0.02]], vec![[-0.68, 1.60, 2.13], [0.68, 1.60, 2.13]]], false, Some([0.0, 0.3, 1.0]), |_, _| GLASS);
        for s in [1.0f32, -1.0] {
            p.rings(&[vec![[0.74 * s, BELT + 0.06, TAIL - 0.02], [0.68 * s, 1.60, 2.13]], vec![[0.885 * s, BELT, TAIL - 0.10], [0.752 * s, 1.67, 2.02]]], false, Some([0.2 * s, 0.3, 1.0]), |_, _| PAINT);
        }
        p.rings(&[vec![[-0.68, 1.60, 2.13], [0.68, 1.60, 2.13]], vec![[-0.752, 1.67, 2.13], [0.752, 1.67, 2.13]]], false, Some([0.0, 0.3, 1.0]), |_, _| PAINT);
        p.block([-0.34, 0.80, TAIL - 0.01], [0.34, 0.84, TAIL + 0.03], 0.01, STEEL);
        // What's in it: a dashboard, a wheel, two seats, and the dark.
        let dark = Of::Flat([20, 25, 23]);
        p.block([-0.78, 0.86, -0.92], [0.78, 1.055, -0.62], 0.04, Of::Flat([34, 41, 37]));
        p.block([-0.80, 0.36, -0.90], [0.80, 0.40, 2.05], 0.01, dark);
        p.lid(&[[-0.80, 0.40, 1.10], [0.80, 0.40, 1.10], [0.74, 1.62, 1.10], [-0.74, 1.62, 1.10]], [0.0, 0.0, -1.0], dark);
        for x in [0.38f32, -0.38] {
            p.block([x - 0.27, 0.42, 0.42], [x + 0.27, 1.20, 0.56], 0.05, Of::Flat([52, 60, 54]));
            p.block([x - 0.14, 1.20, 0.44], [x + 0.14, 1.36, 0.54], 0.04, Of::Flat([46, 54, 48]));
        }
        p
    }

    fn glass() -> Part {
        let mut p = Part::default();
        let front = |k: f32| -> Vec<V3> { [-1.0f32, -0.7, -0.35, 0.0, 0.35, 0.7, 1.0].iter().map(|x| [lerp(0.86, 0.72, k) * x, lerp(1.08, 1.655, k), lerp(-0.98, -0.47, k) - 0.06 * (1.0 - x * x)]).collect() };
        p.rings(&[front(0.0), front(0.5), front(1.0)], false, Some([0.0, 0.3, -1.0]), |_, _| GLASS);
        Suv::sides(&mut p);
        p
    }

    /// The glass in its sides.
    fn sides(p: &mut Part) {
        for s in [1.0f32, -1.0] {
            let at = |z: f32, k: f32| [lerp(0.872, 0.744, k) * s, lerp(BELT, 1.64, k), z];
            for (z0, z1, h0, h1) in [(-0.90f32, 0.27f32, -0.42f32, 0.30f32), (0.34, 1.18, 0.38, 1.16), (1.26, 1.98, 1.24, 1.90)] {
                p.rings(&[vec![at(z0, 0.0), at(z1, 0.0)], vec![at(lerp(z0, h0, 0.5), 0.5), at(lerp(z1, h1, 0.5), 0.5)], vec![at(h0, 1.0), at(h1, 1.0)]], false, Some([s, 0.0, 0.0]), |_, _| GLASS);
            }
        }
    }

    fn wheel(fine: bool) -> Part {
        let mut p = Part::default();
        let (n, r) = (if fine { 32 } else { 16 }, TIRE);
        // Its tire, with grooves round it; the rim, and six spokes in it.
        let side = [-1.0f32, 1.0];
        let half = 0.135;
        let mut line: Vec<P> = vec![(0.262, -half + 0.01), (r - 0.05, -half), (r - 0.012, -half + 0.022), (r, -half + 0.045)];
        for g in [-0.045f32, 0.0, 0.045] {
            line.extend([(r, g - 0.009), (r - 0.018, g - 0.007), (r - 0.018, g + 0.007), (r, g + 0.009)]);
        }
        line.extend([(r, half - 0.045), (r - 0.012, half - 0.022), (r - 0.05, half), (0.262, half - 0.01)]);
        p.turned([0.0; 3], [1.0, 0.0, 0.0], &line, n, |k, _| if (4..16).contains(&k) && (k - 4) % 4 != 3 { HOLE } else { POLY });
        if fine {
            // Blocks round its shoulders.
            for i in 0..n {
                let a = i as f32 / n as f32 * TAU;
                for s in side {
                    let q = |x: f32, r: f32, b: f32| [x * s, r * (a + b).sin(), r * (a + b).cos()];
                    p.bit([q(half - 0.040, r + 0.001, 0.0), q(half - 0.040, r + 0.001, 0.05), q(half - 0.012, r - 0.008, 0.05), q(half - 0.012, r - 0.008, 0.0)], [0.2 * s, a.sin(), a.cos()], HOLE);
                }
            }
        }
        p.turned([0.0; 3], [1.0, 0.0, 0.0], &[(0.225, 0.02), (0.225, 0.06), (0.250, half - 0.02), (0.268, half - 0.004), (0.262, half + 0.004), (0.246, half - 0.006), (0.236, 0.07), (0.236, 0.00)], n, |k, _| if k < 2 { Of::Flat([36, 43, 40]) } else { STEEL });
        p.turned([0.05, 0.0, 0.0], [1.0, 0.0, 0.0], &[(0.19, 0.0), (0.19, 0.01), (0.0, 0.01)], n, |k, i| if k == 1 { Of::Flat(if i % 4 == 0 { [70, 80, 74] } else { [84, 95, 88] }) } else { DIM });
        p.turned([0.02, 0.0, 0.0], [1.0, 0.0, 0.0], &[(0.236, 0.0), (0.0, 0.0)], n, |_, _| HOLE);
        for i in 0..6 {
            let a = i as f32 / 6.0 * TAU;
            let spoke = |r: f32, w: f32, x: f32| { let (s, c) = a.sin_cos(); [[x - 0.02, r * s + w * c, r * c - w * s], [x, r * s + w * 0.55 * c, r * c - w * 0.55 * s], [x, r * s - w * 0.55 * c, r * c + w * 0.55 * s], [x - 0.02, r * s - w * c, r * c + w * s]].to_vec() };
            p.rings(&[spoke(0.05, 0.036, 0.112), spoke(0.13, 0.030, 0.118), spoke(0.20, 0.040, 0.116), spoke(0.248, 0.062, 0.108)], false, Some([1.0, 0.0, 0.0]), |_, _| STEEL);
        }
        p.turned([0.0; 3], [1.0, 0.0, 0.0], &[(0.070, 0.095), (0.062, 0.128), (0.040, 0.136), (0.0, 0.138)], 16, |_, _| STEEL);
        // Its back.
        p.turned([0.0; 3], [-1.0, 0.0, 0.0], &[(0.262, half - 0.012), (0.20, 0.04), (0.0, 0.04)], n, |_, _| DIM);
        p
    }

    /// What nobody's meant to see: its floor, two rails, the engine's foot, a shaft to the back axle, springs, a tank and an exhaust.
    fn under(fine: bool) -> Part {
        let mut p = Part::default();
        let n = if fine { 14 } else { 8 };
        p.lid(&[[-0.86, 0.345, -0.90], [0.86, 0.345, -0.90], [0.86, 0.345, 0.82], [-0.86, 0.345, 0.82]], [0.0, -1.0, 0.0], Of::Flat([40, 48, 44]));
        for (a, b) in [(NOSE + 0.1, -0.90), (0.82, TAIL - 0.05)] {
            p.lid(&[[-0.52, 0.44, a], [0.52, 0.44, a], [0.52, 0.44, b], [-0.52, 0.44, b]], [0.0, -1.0, 0.0], Of::Flat([30, 36, 33]));
        }
        for s in [1.0f32, -1.0] {
            p.block([(0.36 * s).min(0.46 * s), 0.27, -2.10], [(0.36 * s).max(0.46 * s), 0.40, 2.12], 0.012, BLACK);
            // A spring at each wheel, and the arm it's on.
            for w in [WHEELS[0], WHEELS[2]] {
                let coil: Vec<P> = (0..7).flat_map(|i| { let y = i as f32 * 0.042; [(0.036, y), (0.056, y + 0.012), (0.056, y + 0.022), (0.036, y + 0.034)] }).collect();
                p.turned([0.56 * s, 0.34, w[2] + 0.02], [0.0, 1.0, 0.0], &coil, n, |_, _| STEEL);
            }
            p.plate(&[(-1.62, 0.30), (-1.26, 0.30), (-1.36, 0.34), (-1.52, 0.34)], 0.20 * s, 0.68 * s, 0.01, BLACK, BLACK);
        }
        for z in [-1.02f32, 0.05, 0.92, 1.95] {
            p.block([-0.40, 0.285, z - 0.05], [0.40, 0.38, z + 0.05], 0.01, BLACK);
        }
        // The sump, with fins, and the gearbox behind it.
        p.block([-0.19, 0.24, -1.86], [0.19, 0.42, -1.06], 0.03, STEEL);
        for i in 0..6 {
            p.block([-0.17, 0.222, -1.78 + i as f32 * 0.12], [0.17, 0.244, -1.74 + i as f32 * 0.12], 0.004, STEEL);
        }
        p.turned([0.0, 0.36, -1.02], [0.0, 0.0, 1.0], &[(0.17, 0.0), (0.16, 0.10), (0.11, 0.32), (0.09, 0.60), (0.06, 0.66), (0.0, 0.66)], n, |_, _| STEEL);
        p.turned([0.0, 0.35, -0.40], [0.0, 0.0, 1.0], &[(0.05, 0.0), (0.05, 0.06), (0.036, 0.08), (0.036, 1.52), (0.052, 1.54), (0.052, 1.62)], n, |_, _| STEEL);
        p.turned([-0.72, 0.42, 1.36], [1.0, 0.0, 0.0], &[(0.045, 0.0), (0.045, 0.52), (0.09, 0.58), (0.145, 0.66), (0.155, 0.72), (0.145, 0.78), (0.09, 0.86), (0.045, 0.92), (0.045, 1.44)], n, |_, _| BLACK);
        // The tank, on one side; on the other what's burned goes: a pipe, a box, and out at the back.
        p.block([0.50, 0.25, -0.55], [0.80, 0.36, 0.55], 0.03, BLACK);
        let pipe = |p: &mut Part, run: &[V3], r: f32| for w in run.windows(2) {
            p.turned(w[0], sub(w[1], w[0]), &[(r, 0.0), (r, live::length(sub(w[1], w[0])))], n, |_, _| STEEL);
        };
        pipe(&mut p, &[[-0.20, 0.30, -1.30], [-0.30, 0.28, -1.00], [-0.62, 0.28, -0.66], [-0.62, 0.28, 0.10]], 0.030);
        p.turned([-0.62, 0.28, 0.06], [0.0, 0.0, 1.0], &[(0.03, 0.0), (0.10, 0.03), (0.105, 0.06), (0.105, 0.66), (0.10, 0.69), (0.03, 0.72)], n, |_, _| STEEL);
        pipe(&mut p, &[[-0.62, 0.28, 0.76], [-0.62, 0.30, 0.90], [-0.58, 0.60, 1.30], [-0.60, 0.34, 1.80], [-0.60, 0.33, 2.36]], 0.030);
        p.turned([-0.60, 0.33, 2.30], [0.0, 0.0, 1.0], &[(0.034, 0.0), (0.042, 0.02), (0.042, 0.16), (0.034, 0.16), (0.034, 0.04), (0.0, 0.04)], n, |k, _| if k > 3 { HOLE } else { STEEL });
        p
    }

    /// What a blade's done along its right side, from its nose as far back as `to`: over its wheels, not across them.
    fn gash(to: f32) -> Part {
        let mut p = Part::default();
        let from = NOSE + 0.24;
        let to = to.clamp(from + 0.02, TAIL - 0.10);
        let n = (((to - from) / 0.10).ceil() as usize).max(2);
        let edge = |up: f32, off: f32| (0..=n).map(|i| {
            let z = from + (to - from) * i as f32 / n as f32;
            let ends = ((z - from) / 0.35).min(1.0).min((to - z) / 0.16);
            let wide = ends.max(0.0) * (0.75 + 0.5 * chance(((z - from) / 0.10) as u32, 71));
            let y = 0.985 + 0.012 * (z * 2.3).sin() + up * wide;
            [-(flank(z, y) + 0.004 + off * wide), y, z]
        }).collect::<Vec<V3>>();
        let side = Some([-1.0, 0.0, 0.0]);
        p.rings(&[edge(0.042, 0.0), edge(0.022, 0.030), edge(0.016, 0.002)], false, side, |_, _| STEEL);
        p.rings(&[edge(0.018, 0.001), edge(-0.018, 0.001)], false, side, |_, _| HOLE);
        p.rings(&[edge(-0.016, 0.002), edge(-0.024, 0.034), edge(-0.046, 0.0)], false, side, |_, _| STEEL);
        p
    }

    /// It, put by `x`: its front wheels turned `steer`, all of them rolled round `roll`; what's under it, if that's seen, `cut` if it has been, and
    /// its windows, if they're not to be seen through.
    #[allow(clippy::too_many_arguments)]
    fn show(&self, out: &mut Mesh, shine: &Shine, x: &Xf, roll: f32, sunk: f32, glazed: bool, cut: bool, eye: V3, near: &[Near], id: u16) {
        let body = Xf::moved([0.0, -sunk, 0.0]).then(*x);
        shine.show(out, &self.body, &body, eye, near, id);
        shine.show(out, &self.under, &body, eye, near, id);
        if glazed {
            shine.show(out, &self.glass, &body, eye, near, id);
        }
        if cut {
            shine.show(out, &self.gash, &body, eye, near, id);
        }
        for w in WHEELS {
            // (The same wheel on both sides, turned about.)
            let round = Xf::about([0.0; 3], [if w[0] > 0.0 { roll } else { -roll }, 0.0, 0.0]);
            let side = Xf::about([0.0; 3], [0.0, if w[0] > 0.0 { 0.0 } else { PI }, 0.0]);
            shine.show(out, &self.wheel, &round.then(side).then(Xf::moved(w)).then(*x), eye, near, id);
        }
    }
}
// --- What else is on it ----------------------------------------------------------------------------------------------------------------------

/// A car nobody'd look at twice, in meters: how long and wide it is, its sides' height at its nose, at its windows and at its tail, and its
/// roof's; where its windows begin and end, at their feet and at their heads, from its nose (0) to its tail (1).
#[derive(Clone, Copy)]
struct Saloon {
    long: f32,
    wide: f32,
    nose: f32,
    belt: f32,
    tail: f32,
    roof: f32,
    foot: P,
    head: P,
    tire: f32,
    open: bool,
}

const SALOON: Saloon = Saloon { long: 3.7, wide: 1.56, nose: 0.62, belt: 0.80, tail: 0.80, roof: 1.20, foot: (0.29, 0.86), head: (0.43, 0.74), tire: 0.28, open: false };
const COUPE: Saloon = Saloon { long: 3.6, wide: 1.56, nose: 0.56, belt: 0.76, tail: 0.84, roof: 1.10, foot: (0.32, 0.92), head: (0.50, 0.70), tire: 0.29, open: false };
const VAN: Saloon = Saloon { long: 3.9, wide: 1.62, nose: 0.76, belt: 0.92, tail: 0.94, roof: 1.62, foot: (0.13, 0.985), head: (0.27, 0.97), tire: 0.30, open: false };
/// Dennis's: as small as they come, and round, with its roof down.
const BUBBLE: Saloon = Saloon { long: 2.15, wide: 1.20, nose: 0.52, belt: 0.70, tail: 0.66, roof: 1.12, foot: (0.27, 0.80), head: (0.36, 0.70), tire: 0.23, open: true };

/// `spec`, its nose toward -z and its wheels on y 0.
fn saloon(spec: &Saloon, paint: Of) -> Part {
    let mut p = Part::default();
    let (l, w) = (spec.long, spec.wide / 2.0);
    let z = |k: f32| (k - 0.5) * l;
    let wheels = [0.19f32, 0.80];
    let arch = spec.tire * 1.22;
    let hem = |k: f32| wheels.iter().map(|v| { let d = arch * arch - ((k - v) * l).powi(2); if d > 0.0 { spec.tire + d.sqrt() } else { 0.0 } }).fold(spec.tire * 0.72, f32::max);
    let shoulder = |k: f32| { let a = lerp(spec.nose, spec.belt, smooth(k / spec.foot.0.max(0.2))); lerp(a, spec.tail, smooth(span(k, spec.foot.1 - 0.1, 0.16))) - 0.16 * (1.0 - quarter(k, 0.0, 0.055)) - 0.10 * (1.0 - quarter(k, 1.0, 0.96)) };
    let plan = |k: f32, y: f32| (w - 0.17 * (1.0 - quarter(k, 0.0, 0.11)) - 0.12 * (1.0 - quarter(k, 1.0, 0.92))) * (0.94 + 0.06 * hop(span(y, spec.tire * 0.4, spec.belt * 1.05)));
    let mut ks: Vec<f32> = vec![0.0, 0.006, 0.02, 0.05, 0.11, 0.34, 0.42, 0.5, 0.58, 0.64, 0.92, 0.96, 0.985, 0.995, 1.0];
    for v in wheels {
        ks.extend((0..=8).map(|i| v - arch / l * (i as f32 / 8.0 * PI).cos()));
    }
    ks.sort_by(f32::total_cmp);
    ks.retain(|k| (0.0..=1.0).contains(k));
    let rows = [0.0f32, 0.35, 0.62, 0.80, 0.92, 1.0];
    for s in [1.0f32, -1.0] {
        let side: Vec<Vec<V3>> = ks.iter().map(|k| rows.iter().map(|r| { let y = lerp(hem(*k), shoulder(*k), *r); [plan(*k, y) * s, y, z(*k)] }).collect()).collect();
        p.rings(&side, false, Some([s, 0.0, 0.0]), |_, _| paint);
        // A strip along it, dark, and the lines round its door.
        let line = |y: f32, off: f32| (0..=8).map(|i| { let k = lerp(0.30, 0.70, i as f32 / 8.0); [(plan(k, y) + off) * s, y, z(k)] }).collect::<Vec<V3>>();
        let y = spec.belt * 0.60;
        p.rings(&[line(y - 0.025, 0.004), line(y, 0.014), line(y + 0.025, 0.004)], false, Some([s, 0.0, 0.0]), |_, _| POLY);
        for k in [0.36f32, 0.62] {
            let cut = |d: f32| (0..=4).map(|i| { let y = lerp(spec.tire * 0.8, spec.belt - 0.02, i as f32 / 4.0); [(plan(k, y) + 0.002) * s, y, z(k) + d] }).collect::<Vec<V3>>();
            p.rings(&[cut(-0.006), cut(0.006)], false, Some([s, 0.0, 0.0]), |_, _| HOLE);
        }
        // Its lamps.
        p.block([(w * 0.50 * s).min(w * 0.84 * s), spec.nose * 0.66, z(0.0) - 0.006], [(w * 0.50 * s).max(w * 0.84 * s), spec.nose * 0.86, z(0.02)], 0.012, Of::Flat([226, 238, 224]));
        p.block([(w * 0.46 * s).min(w * 0.86 * s), spec.tail * 0.62, z(0.985)], [(w * 0.46 * s).max(w * 0.86 * s), spec.tail * 0.80, z(1.0) + 0.008], 0.010, Of::Flat([170, 48, 40]));
        for v in wheels {
            let arc = |r: f32, x: f32| (0..=10).map(|i| { let a = PI * i as f32 / 10.0; [x, spec.tire + r * a.sin(), z(v) - r * a.cos()] }).collect::<Vec<V3>>();
            p.rings(&[arc(arch, w * 0.96 * s), arc(arch, w * 0.60 * s)], false, Some([0.0, -1.0, 0.0]), |_, _| HOLE);
            p.lid(&arc(arch, w * 0.62 * s), [s, 0.0, 0.0], HOLE);
        }
    }
    // Over it: its hood, and its trunk.
    let across = [-1.0f32, -0.92, -0.70, -0.35, 0.0, 0.35, 0.70, 0.92, 1.0];
    let top: Vec<Vec<V3>> = ks.iter().map(|k| across.iter().map(|a| { let y = shoulder(*k); [plan(*k, y) * a, y + 0.055 * smooth(span(1.0 - a.abs(), 0.0, 0.5)), z(*k)] }).collect()).collect();
    let well = spec.open;
    p.rings(&top, false, Some([0.0, 1.0, 0.0]), |k, _| if well && ks[k] > 0.33 && ks[k] < 0.72 { HOLE } else { paint });
    // Its ends, and a bumper on each.
    for (k, d) in [(0.0f32, -1.0f32), (1.0, 1.0)] {
        let end: Vec<V3> = across.iter().map(|a| { let y = shoulder(k); [plan(k, y) * a, y + 0.055 * smooth(span(1.0 - a.abs(), 0.0, 0.5)), z(k)] }).chain([1.0f32, -1.0].iter().map(|a| [plan(k, 0.3) * a, spec.tire * 0.72, z(k)])).collect();
        p.lid(&end, [0.0, 0.0, d], paint);
        let (a, b) = (z(k) + d * 0.05, z(k) - d * 0.06);
        p.block([-w * 0.93, spec.tire * 0.75, a.min(b)], [w * 0.93, spec.tire * 0.75 + 0.15, a.max(b)], 0.03, if paint == PAINT { SILVER } else { POLY });
        p.block([-0.15, spec.tire * 0.75 + 0.03, (z(k) + d * 0.052).min(z(k))], [0.15, spec.tire * 0.75 + 0.12, (z(k) + d * 0.052).max(z(k))], 0.002, Of::Flat([206, 218, 200]));
    }
    p.block([-w * 0.42, spec.nose * 0.68, z(0.0) - 0.004], [w * 0.42, spec.nose * 0.84, z(0.02)], 0.01, HOLE);
    // Its windows, and the roof over them; or a windshield by itself, in a frame.
    let (x0, x1) = (w * 0.90, w * 0.70);
    let (y0, y1) = (spec.belt - 0.01, spec.roof);
    let at = |k: f32, h: f32, a: f32| [lerp(x0, x1, h) * a, lerp(y0, y1, h), z(k)];
    let (f, h) = (spec.foot, spec.head);
    let between = |a: f32, b: f32, t: f32| lerp(a, b, t);
    if spec.open {
        p.rings(&[vec![at(f.0, 0.0, -0.92), at(f.0, 0.0, 0.92)], vec![at(h.0, 0.86, -0.92), at(h.0, 0.86, 0.92)]], false, Some([0.0, 0.2, -1.0]), |_, _| GLASS);
        for s in [1.0f32, -1.0] {
            p.rings(&[vec![at(f.0, 0.0, 0.92 * s), at(f.0 - 0.012, 0.0, 1.0 * s), at(f.0 + 0.02, 0.0, 1.0 * s)], vec![at(h.0, 0.9, 0.92 * s), at(h.0 - 0.012, 0.9, 1.0 * s), at(h.0 + 0.02, 0.9, 1.0 * s)]], true, None, |_, _| STEEL);
        }
        p.rings(&[[(0.0, 0.0), (0.02, 0.0), (0.02, 0.03), (0.0, 0.03)].map(|(dz, dy)| add(at(h.0, 0.88, -1.0), [0.0, dy, dz])).to_vec(), [(0.0, 0.0), (0.02, 0.0), (0.02, 0.03), (0.0, 0.03)].map(|(dz, dy)| add(at(h.0, 0.88, 1.0), [0.0, dy, dz])).to_vec()], true, None, |_, _| STEEL);
        // Its roof, folded behind; and the back of a seat.
        for i in 0..3 {
            let k = i as f32;
            p.block([-w * 0.80, spec.belt - 0.03 + 0.035 * k, z(0.75) - 0.02 * k], [w * 0.80, spec.belt + 0.02 + 0.035 * k, z(0.86) - 0.03 * k], 0.02, Of::Flat([70, 80, 72]));
        }
        return p.eased();
    }
    let ring = |h: f32| -> Vec<V3> {
        let (a, b) = (between(f.0, spec.head.0, h), between(f.1, spec.head.1, h));
        let m = 0.018;
        [(a + m, 1.0), (a, 0.90), (a - m * 0.4, 0.0), (a, -0.90), (a + m, -1.0), (b - m, -1.0), (b, -0.90), (b + m * 0.3, 0.0), (b, 0.90), (b - m, 1.0)].iter().map(|(k, x)| at(*k, h, *x)).collect()
    };
    let glass: Vec<Vec<V3>> = [0.0f32, 0.5, 0.94].iter().map(|k| ring(*k)).collect();
    p.rings(&glass, true, None, |_, _| GLASS);
    let lid = |g: f32, y: f32| ring(0.94).iter().map(|q| { let c = [0.0, y1, (z(h.0) + z(h.1)) / 2.0]; [c[0] + (q[0] - c[0]) * g, y1 - 0.02 + y, c[2] + (q[2] - c[2]) * g] }).collect::<Vec<V3>>();
    p.rings(&[lid(1.02, -0.01), lid(0.98, 0.022), lid(0.86, 0.040), lid(0.5, 0.052), lid(0.02, 0.055)], true, Some([0.0, 1.0, 0.0]), |_, _| paint);
    // What holds it up: at its corners, and between its doors.
    for s in [1.0f32, -1.0] {
        for (a, b, wide) in [(f.0 + 0.018, h.0 + 0.018, 0.045f32), (f.1 - 0.018, h.1 - 0.018, 0.08), (0.60, 0.585, 0.05)] {
            let post = |k: f32, y: f32| { let q = at(k, y, 1.012 * s); [add(q, [0.0, 0.0, -wide / 2.0]), add(q, [0.012 * s, 0.0, 0.0]), add(q, [0.0, 0.0, wide / 2.0])].to_vec() };
            p.rings(&[post(a, 0.0), post(b, 0.95)], false, Some([s, 0.2, 0.0]), |_, _| if wide == 0.05 { BLACK } else { paint });
        }
        p.block([(w * 0.93 * s).min(w * 1.10 * s), spec.belt - 0.02, z(f.0 + 0.05)], [(w * 0.93 * s).max(w * 1.10 * s), spec.belt + 0.08, z(f.0 + 0.05) + 0.07], 0.015, paint);
    }
    p.eased()
}

/// A plain wheel, `r` to its tread, about its own middle, its outside to +x.
fn hoop(r: f32, wide: f32) -> Part {
    let mut p = Part::default();
    p.turned([0.0; 3], [1.0, 0.0, 0.0], &[(r * 0.62, -wide), (r * 0.94, -wide), (r, -wide * 0.7), (r, wide * 0.7), (r * 0.94, wide), (r * 0.64, wide)], 18, |_, _| POLY);
    p.turned([0.0; 3], [1.0, 0.0, 0.0], &[(r * 0.66, wide), (r * 0.60, wide * 0.7), (r * 0.30, wide * 0.55), (r * 0.16, wide * 0.9), (0.0, wide * 0.95)], 18, |k, i| if k == 1 && i % 3 == 0 { HOLE } else { SILVER });
    p.eased()
}

/// Walt's: a cab with a nose, two chimneys, and a trailer twice as high as anything else; its nose toward -z, from 0 on back.
struct Lorry {
    cab: Part,
    trailer: Part,
}

/// How long the cab is, where its trailer begins and ends, how high its roof is, and half as wide as it is.
const CAB: f32 = 3.0;
const TRAILER: P = (3.25, 13.0);
const LID: f32 = 3.30;
const BESIDE: f32 = 1.22;

fn lorry() -> Lorry {
    let mut c = Part::default();
    let red = SILVER;
    // Its nose: narrower than what's behind, round at the front, with a grille as tall as a mouse.
    let nose = |z: f32, k: f32| [(-0.62 * k, 0.55), (-0.66 * k, 0.9), (-0.64 * k, 1.35), (-0.48 * k, 1.56), (0.0, 1.62), (0.48 * k, 1.56), (0.64 * k, 1.35), (0.66 * k, 0.9), (0.62 * k, 0.55)].map(|(x, y): P| [x, y - 0.06 * (1.0 - k), z]).to_vec();
    let rings = [nose(0.02, 0.92), nose(0.10, 0.98), nose(0.30, 1.0), nose(1.30, 1.06)];
    c.rings(&rings, false, None, |_, _| red);
    c.lid(&rings[0], [0.0, 0.0, -1.0], STEEL);
    c.block([-0.46, 0.62, -0.02], [0.46, 1.46, 0.06], 0.03, STEEL);
    for i in 0..11 {
        let x = -0.40 + 0.08 * i as f32;
        c.block([x - 0.024, 0.68, -0.035], [x + 0.024, 1.40, 0.0], 0.006, if i % 2 == 0 { STEEL } else { HOLE });
    }
    c.block([-1.15, 0.30, -0.16], [1.15, 0.58, 0.12], 0.04, STEEL);
    for s in [1.0f32, -1.0] {
        // Over its front wheels; its lamps on them.
        let arc = |r: f32, x: f32| (0..=10).map(|i| { let a = -0.1 + (PI + 0.2) * i as f32 / 10.0; [x, 0.46 + r * a.sin(), 0.72 - r * a.cos()] }).collect::<Vec<V3>>();
        c.rings(&[arc(0.60, 0.64 * s), arc(0.62, 1.10 * s), arc(0.54, 1.14 * s)], false, Some([0.3 * s, 1.0, 0.0]), |_, _| red);
        c.turned([0.92 * s, 0.98, 0.10], [0.0, 0.0, -1.0], &[(0.12, 0.0), (0.135, 0.06), (0.12, 0.09), (0.10, 0.08), (0.0, 0.10)], 14, |k, _| if k > 2 { Of::Flat([232, 244, 228]) } else { STEEL });
        // The tanks under its doors, and its chimneys.
        c.turned([0.92 * s, 0.52, 1.45], [0.0, 0.0, 1.0], &[(0.0, 0.0), (0.24, 0.02), (0.26, 0.06), (0.26, 1.10), (0.24, 1.14), (0.0, 1.16)], 16, |_, _| STEEL);
        c.turned([1.06 * s, 1.0, 2.86], [0.0, 1.0, 0.0], &[(0.08, 0.0), (0.08, 0.5), (0.11, 0.55), (0.11, 1.5), (0.07, 1.56), (0.07, 2.62), (0.055, 2.62), (0.055, 2.4), (0.0, 2.4)], 14, |k, _| if k > 6 { HOLE } else { STEEL });
        c.block([(1.08 * s).min(1.30 * s), 1.92, 1.20], [(1.08 * s).max(1.30 * s), 2.32, 1.26], 0.02, STEEL);
    }
    // The cab: windows in two sides and the front; its roof with a shield on it, horns, and five small lamps.
    c.block([-1.05, 0.55, 1.28], [1.05, 1.72, CAB], 0.06, red);
    for x in [-1.03f32, 0.95] {
        c.block([x, 1.70, 1.30], [x + 0.08, 2.52, 1.40], 0.01, red);
        c.block([x, 1.70, 2.20], [x + 0.08, 2.52, CAB], 0.02, red);
    }
    c.block([-1.02, 1.72, 2.4], [1.02, 2.5, CAB - 0.02], 0.02, Of::Flat([24, 30, 28]));
    c.block([-1.06, 2.48, 1.22], [1.06, 2.62, CAB], 0.05, red);
    c.rings(&[vec![[-0.96, 2.60, 1.50], [0.96, 2.60, 1.50]], vec![[-1.0, 3.05, 2.05], [1.0, 3.05, 2.05]], vec![[-1.0, 3.28, 2.75], [1.0, 3.28, 2.75]]], false, Some([0.0, 1.0, -0.6]), |_, _| red);
    for s in [1.0f32, -1.0] {
        c.lid(&[[0.98 * s, 2.60, 1.50], [1.0 * s, 3.05, 2.05], [1.0 * s, 3.28, 2.75], [1.0 * s, 2.60, 2.75]], [s, 0.0, 0.0], red);
        c.turned([0.42 * s, 2.72, 1.72], [0.0, 0.0, -1.0], &[(0.03, -0.3), (0.03, 0.1), (0.06, 0.24), (0.09, 0.30), (0.07, 0.29), (0.0, 0.1)], 12, |k, _| if k > 3 { HOLE } else { STEEL });
    }
    for i in 0..5 {
        c.block([-0.86 + 0.40 * i as f32, 2.62, 1.26], [-0.74 + 0.40 * i as f32, 2.69, 1.36], 0.015, Of::Flat([240, 190, 96]));
    }
    c.block([-0.95, 1.68, 1.30], [0.95, 1.76, 1.50], 0.02, POLY);
    let mut b = Part::default();
    // Its trailer: sides and a lid in ribs, a frame of steel round its back doors, a skirt, and what hangs under it.
    let (z0, z1) = TRAILER;
    let n = 40;
    for s in [1.0f32, -1.0] {
        let line = |y: f32| (0..=n * 4).map(|i| { let k = i % 4; [(BESIDE - if k == 1 || k == 2 { 0.0 } else { 0.03 }) * s, y, z0 + (z1 - z0) * (i as f32 / 4.0 + if k == 1 { -0.13 } else if k == 2 { -0.02 } else { 0.0 }) / n as f32] }).collect::<Vec<V3>>();
        b.rings(&[line(0.96), line(2.1), line(LID - 0.08)], false, Some([s, 0.0, 0.0]), |_, _| SILVER);
        b.block([((BESIDE - 0.06) * s).min((BESIDE + 0.02) * s), 0.84, z0], [((BESIDE - 0.06) * s).max((BESIDE + 0.02) * s), 0.98, z1], 0.015, STEEL);
        b.block([((BESIDE - 0.06) * s).min((BESIDE + 0.02) * s), LID - 0.10, z0], [((BESIDE - 0.06) * s).max((BESIDE + 0.02) * s), LID + 0.02, z1], 0.015, STEEL);
        b.block([((BESIDE - 0.02) * s).min((BESIDE + 0.03) * s), 0.86, z1 - 0.10], [((BESIDE - 0.02) * s).max((BESIDE + 0.03) * s), LID + 0.02, z1 + 0.03], 0.012, STEEL);
        b.block([(0.86 * s).min(1.10 * s), 0.60, z1 - 0.06], [(0.86 * s).max(1.10 * s), 0.74, z1 + 0.02], 0.012, Of::Flat([176, 50, 42]));
        // A door each, its bars and its hinges.
        b.block([(0.02 * s).min((BESIDE - 0.05) * s), 0.98, z1 - 0.02], [(0.02 * s).max((BESIDE - 0.05) * s), LID - 0.12, z1 + 0.012], 0.012, SILVER);
        for x in [0.30f32, 0.82] {
            b.turned([x * s, 0.92, z1 + 0.035], [0.0, 1.0, 0.0], &[(0.018, 0.0), (0.018, 2.28)], 8, |_, _| STEEL);
            b.block([x * s - 0.065, 1.62, z1 + 0.03], [x * s + 0.065, 1.68, z1 + 0.06], 0.008, STEEL);
        }
    }
    let ribs = 26;
    let rib = |x: f32| (0..=ribs * 4).map(|i| { let k = i % 4; [x, LID + if k == 1 || k == 2 { 0.028 } else { 0.0 }, z0 + (z1 - z0) * (i as f32 / 4.0 + if k == 1 { -0.12 } else if k == 2 { -0.02 } else { 0.0 }) / ribs as f32] }).collect::<Vec<V3>>();
    b.rings(&[rib(-BESIDE + 0.03), rib(-0.6), rib(0.0), rib(0.6), rib(BESIDE - 0.03)], false, Some([0.0, 1.0, 0.0]), |_, _| SILVER);
    b.lid(&[[-BESIDE, 0.9, z0], [BESIDE, 0.9, z0], [BESIDE, LID, z0], [-BESIDE, LID, z0]], [0.0, 0.0, -1.0], SILVER);
    b.block([-0.5, 0.62, CAB - 0.4], [0.5, 0.90, z1 - 0.4], 0.02, HOLE);
    b.block([-1.12, 0.56, z1 - 0.12], [1.12, 0.78, z1 - 0.02], 0.02, STEEL);
    Lorry { cab: c.eased(), trailer: b.eased() }
}

/// Dot's, in meters: its wheels on y 0, its nose toward -z.
fn motorbike() -> Part {
    let mut p = Part::default();
    // Its tank, its seat and its tail: one line from its lamp to its end.
    let ring = |z: f32, y: f32, w: f32, h: f32| (0..14).map(|i| { let (s, c) = (i as f32 / 14.0 * TAU).sin_cos(); [w * s.signum() * s.abs().powf(0.8), y + h * c, z] }).collect::<Vec<V3>>();
    p.rings(&[ring(-0.40, 0.74, 0.02, 0.02), ring(-0.36, 0.74, 0.10, 0.09), ring(-0.22, 0.76, 0.135, 0.12), ring(-0.05, 0.75, 0.125, 0.11), ring(0.05, 0.70, 0.085, 0.07)], true, None, |_, _| PAINT);
    p.rings(&[ring(0.02, 0.67, 0.08, 0.05), ring(0.12, 0.67, 0.11, 0.045), ring(0.30, 0.69, 0.11, 0.045), ring(0.40, 0.74, 0.09, 0.04)], true, None, |_, _| POLY);
    p.rings(&[ring(0.36, 0.76, 0.09, 0.05), ring(0.52, 0.84, 0.06, 0.04), ring(0.64, 0.90, 0.02, 0.012)], true, None, |_, _| PAINT);
    p.block([-0.045, 0.835, 0.585], [0.045, 0.875, 0.65], 0.008, Of::Flat([190, 44, 36]));
    // Its lamp's fairing, a screen on it, and its bars.
    p.rings(&[ring(-0.70, 0.82, 0.03, 0.05), ring(-0.66, 0.83, 0.11, 0.11), ring(-0.52, 0.86, 0.13, 0.12), ring(-0.42, 0.84, 0.09, 0.08)], true, None, |_, _| PAINT);
    p.turned([0.0, 0.81, -0.69], [0.0, 0.0, -1.0], &[(0.065, -0.02), (0.060, 0.015), (0.0, 0.025)], 14, |_, _| Of::Flat([250, 255, 240]));
    p.rings(&[vec![[-0.09, 0.93, -0.62], [0.0, 0.95, -0.66], [0.09, 0.93, -0.62]], vec![[-0.075, 1.04, -0.50], [0.0, 1.06, -0.53], [0.075, 1.04, -0.50]]], false, Some([0.0, 0.5, -1.0]), |_, _| GLASS);
    p.turned([-0.26, 0.92, -0.42], [1.0, 0.0, 0.0], &[(0.0, 0.0), (0.020, 0.0), (0.020, 0.12), (0.012, 0.12), (0.012, 0.40), (0.020, 0.40), (0.020, 0.52), (0.0, 0.52)], 10, |k, _| if (3..5).contains(&k) { STEEL } else { POLY });
    // What holds its wheels, and what drives them: fins, and four pipes into one.
    for s in [1.0f32, -1.0] {
        p.turned([0.085 * s, 0.30, -0.66], norm([0.0, 0.62, 0.24]), &[(0.022, 0.0), (0.022, 0.30), (0.016, 0.32), (0.016, 0.66)], 10, |_, _| STEEL);
        p.turned([0.075 * s, 0.32, 0.02], norm([0.0, -0.02, 0.50]), &[(0.022, 0.0), (0.018, 0.52)], 8, |_, _| BLACK);
        p.turned([0.05 * s, 0.50, -0.30], norm([0.03 * s, -0.7, 0.10]), &[(0.018, 0.0), (0.018, 0.30)], 8, |_, _| STEEL);
    }
    p.block([-0.12, 0.30, -0.28], [0.12, 0.62, 0.06], 0.03, BLACK);
    for i in 0..5 {
        p.block([-0.145, 0.42 + 0.036 * i as f32, -0.26], [0.145, 0.434 + 0.036 * i as f32, -0.02], 0.004, STEEL);
    }
    p.turned([-0.10, 0.26, -0.22], norm([-0.06, 0.10, 0.66]), &[(0.03, 0.0), (0.03, 0.30), (0.055, 0.36), (0.055, 0.70), (0.04, 0.74), (0.0, 0.70)], 12, |k, _| if k > 3 { HOLE } else { STEEL });
    p.eased()
}

/// All of what's on it that isn't theirs, and what it rolls on.
struct Traffic {
    cars: [(Part, Saloon); 5],
    bubble: Part,
    lorry: Lorry,
    bike: Part,
    hoops: [Part; 4],
}

impl Traffic {
    fn new() -> Traffic {
        Traffic {
            cars: [(saloon(&SALOON, SILVER), SALOON), (saloon(&COUPE, PAINT), COUPE), (saloon(&VAN, CREAMY), VAN), (saloon(&SALOON, CREAMY), SALOON), (saloon(&SALOON, PAINT), SALOON)],
            bubble: saloon(&BUBBLE, CREAMY),
            lorry: lorry(),
            bike: motorbike(),
            hoops: [hoop(0.29, 0.085), hoop(BUBBLE.tire, 0.075), hoop(0.46, 0.14), hoop(0.31, 0.05)],
        }
    }

    /// A car of the ones nobody looks at, put by `x`, its wheels turned `roll`.
    #[allow(clippy::too_many_arguments)]
    fn car(&self, out: &mut Mesh, shine: &Shine, which: usize, x: &Xf, roll: f32, eye: V3, id: u16) {
        let (part, spec) = &self.cars[which % self.cars.len()];
        shine.show(out, part, x, eye, &[], id);
        self.wheels(out, shine, 0, x, [(spec.wide / 2.0 - 0.09, spec.tire, (0.19 - 0.5) * spec.long), (spec.wide / 2.0 - 0.09, spec.tire, (0.80 - 0.5) * spec.long)], roll, eye, id);
    }

    #[allow(clippy::too_many_arguments)]
    fn wheels(&self, out: &mut Mesh, shine: &Shine, hoop: usize, x: &Xf, at: impl IntoIterator<Item = (f32, f32, f32)>, roll: f32, eye: V3, id: u16) {
        for (w, y, z) in at {
            for s in [1.0f32, -1.0] {
                let turned = Xf::about([0.0; 3], [roll * s, 0.0, 0.0]).then(Xf::about([0.0; 3], [0.0, if s > 0.0 { 0.0 } else { PI }, 0.0]));
                shine.show(out, &self.hoops[hoop], &turned.then(Xf::moved([w * s, y, z])).then(*x), eye, &[], id);
            }
        }
    }

    /// Walt's lorry, its nose at `x`.
    fn lorry(&self, out: &mut Mesh, shine: &Shine, x: &Xf, roll: f32, eye: V3, id: u16) {
        shine.show(out, &self.lorry.cab, x, eye, &[], id);
        shine.show(out, &self.lorry.trailer, x, eye, &[], id);
        self.wheels(out, shine, 2, x, [(0.98, 0.46, 0.72), (0.98, 0.46, 2.55), (0.98, 0.46, 3.60), (1.04, 0.46, 11.2), (1.04, 0.46, 12.3)], roll, eye, id);
    }

    fn motorbike(&self, out: &mut Mesh, shine: &Shine, x: &Xf, roll: f32, eye: V3, id: u16) {
        shine.show(out, &self.bike, x, eye, &[], id);
        for (z, w) in [(-0.68f32, 1.0f32), (0.52, 1.0)] {
            shine.show(out, &self.hoops[3], &Xf::about([0.0; 3], [roll * w, 0.0, 0.0]).then(Xf::moved([0.0, 0.31, z])).then(*x), eye, &[], id);
        }
    }
}
// --- Who's on it -----------------------------------------------------------------------------------------------------------------------------

/// The twins' fur, their hair, their suits, and what's under those.
const PALE_FUR: Rgb = [226, 226, 220];
const PALE_HAIR: Rgb = [250, 250, 240];
const SUIT: Rgb = [232, 238, 232];
const SHIRT: Rgb = [176, 190, 184];
const SILK: Rgb = [214, 224, 220];
/// A paw's.
const PAW: Rgb = [246, 226, 218];

/// How far round and out from the middle of a mouse its clothes lie, there: `a` from its front to its left.
fn round_him(y: f32) -> P {
    let line = [(0.24f32, 0.300f32, 0.275f32), (0.33, 0.300, 0.262), (0.42, 0.296, 0.258), (0.50, 0.288, 0.250), (0.57, 0.262, 0.222), (0.62, 0.222, 0.180), (0.655, 0.150, 0.140)];
    let i = line.iter().position(|l| y < l.0).unwrap_or(line.len() - 1).max(1);
    let (p, q) = (line[i - 1], line[i]);
    let k = ((y - p.0) / (q.0 - p.0)).clamp(-1.0, 1.0);
    (lerp(p.1, q.1, k), lerp(p.2, q.2, k))
}

/// A twin's suit: a white coat to its knees, buttoned once, over a shirt and a tie that are hardly darker.
fn sew_suit(t: &mut Tailor) {
    let (j, close) = (t.j, t.close());
    let (n, m) = match t.level { Level::Face => (36, 12), Level::Hero => (26, 9), Level::Mid => (16, 6), _ => (10, 3) };
    let at = |a: f32, y: f32, off: f32| { let (s, c) = a.sin_cos(); let (rx, rz) = round_him(y); j.torso.p([(rx + off) * s, y, -0.008 - (rz + off) * c]) };
    // Where its edge is from its middle, `k` of the way down: a V to its button, and away again under it.
    let edge = |k: f32| 0.05 + 0.60 * (1.0 - smooth(k / 0.52)) + 0.34 * smooth(span(k, 0.60, 0.55));
    let rows: Vec<Vec<V3>> = (0..=m).map(|r| {
        let k = r as f32 / m as f32;
        let y = lerp(0.655, 0.165, k);
        let e = edge(k);
        (0..=n).map(|i| {
            let a = e + (TAU - 2.0 * e) * i as f32 / n as f32;
            let hang = smooth(span(k, 0.55, 0.45));
            at(a, y, 0.006 + 0.030 * hang + 0.012 * hang * (a * 7.0).sin())
        }).collect()
    }).collect();
    t.both_sides(&rows, false, |r, i| shade(SUIT, 1.0 - 0.05 * f32::from(u8::from((i + r / 3) % 5 == 0))), shade(SUIT, 0.72));
    if close {
        for s in [1.0f32, -1.0] {
            // A lapel, with a notch in it.
            let rows: Vec<Vec<V3>> = (0..=8).map(|r| {
                let k = r as f32 / 8.0 * 0.52;
                let wide = 0.36 * smooth(k / 0.10) * (1.0 - smooth(span(k, 0.24, 0.29))) * if r == 3 { 0.72 } else { 1.0 };
                let y = lerp(0.655, 0.165, k);
                (0..=2).map(|i| { let u = i as f32 / 2.0; let u = if s > 0.0 { u } else { 1.0 - u }; at((edge(k) - 0.02 + wide * u) * s, y, 0.017 - 0.006 * u) }).collect()
            }).collect();
            t.both_sides(&rows, false, |_, _| shade(SUIT, 1.04), SUIT);
        }
        // His shirt, his tie, and the button.
        let rows: Vec<Vec<V3>> = (0..=6).map(|r| { let y = lerp(0.648, 0.40, r as f32 / 6.0); (0..=8).map(|i| at(lerp(-0.75, 0.75, i as f32 / 8.0), y, -0.004)).collect() }).collect();
        t.cloth(&rows, false, |_, _| SHIRT);
        let tie: Vec<Vec<V3>> = [(0.640f32, 0.030f32), (0.612, 0.022), (0.600, 0.030), (0.50, 0.046), (0.42, 0.052), (0.39, 0.004)].iter().map(|(y, w)| [-1.0f32, 0.0, 1.0].iter().map(|k| { let p = at(0.0, *y, 0.010 - 0.006 * k.abs()); add(p, j.torso.v([w * k * 1.0, 0.0, 0.0])) }).collect()).collect();
        t.both_sides(&tie, false, |r, _| if r == 0 { shade(SILK, 0.86) } else { SILK }, SILK);
        let b = at(0.03, 0.398, 0.024);
        let x = held_by(b, j.torso.v([0.0, 0.0, -1.0]), j.torso.v([0.0, 1.0, 0.0]), j.s);
        t.turned(&x, &[(0.0, -0.006), (0.010, -0.004), (0.012, 0.0)], 10, |_, _| shade(SHIRT, 0.7));
    }
    for [shoulder, elbow, wrist] in j.arms {
        let (a, b) = (norm(sub(elbow, shoulder)), norm(sub(wrist, elbow)));
        let s = j.s;
        let p = |k: V3, w: V3, l: f32| add(k, mul(w, l * s));
        let run = [(p(shoulder, a, -0.056), 0.020 * s), (p(shoulder, a, -0.040), 0.050 * s), (p(shoulder, a, 0.0), 0.069 * s), (p(elbow, a, -0.065), 0.065 * s), (add(mul(add(p(elbow, a, -0.02), p(elbow, b, 0.02)), 0.5), mul(sub(elbow, mul(add(p(elbow, a, -0.02), p(elbow, b, 0.02)), 0.5)), 0.5)), 0.066 * s), (p(elbow, b, 0.065), 0.064 * s), (p(wrist, b, -0.026), 0.063 * s), (p(wrist, b, -0.022), 0.056 * s)];
        t.limb(&run, t.round().min(16), |_| SUIT);
        if close {
            t.limb(&[(p(wrist, b, -0.05), 0.052 * s), (p(wrist, b, 0.006), 0.054 * s), (p(wrist, b, 0.008), 0.046 * s)], 14, |_| shade(SHIRT, 1.15));
        }
    }
}

/// Their hair: long white locks, from a parting down over their shoulders; how far they've swung, forward and to the left, in the world, and how
/// far they stand up off them, in percent; and 100 if he's the wrong way up, with 1 more if he's close to.
fn sew_locks(t: &mut Tailor) {
    let j = t.j;
    let [on, left, up, over] = t.with.map(|v| f32::from(v) / 100.0);
    // Two of them side by side have fewer and thicker ones than one by himself close to.
    let (count, points, n) = match t.level { Level::Face if t.with[3] % 100 != 0 => (13, 9, 6), Level::Face | Level::Hero => (10, 7, 5), Level::Mid => (8, 6, 4), _ => (5, 4, 3) };
    // Whichever way down is for it; the wrong way up, it hasn't far to go.
    let down = [0.0, if over > 0.5 { 0.62 } else { -1.0 }, 0.0];
    let swing = [left * 0.30, 0.0, on * 0.30];
    for side in [1.0f32, -1.0] {
        for layer in 0..2 {
            for i in 0..count {
                let who = (i * 2 + layer) as u32 + if side > 0.0 { 0 } else { 100 };
                // Round from beside his forehead to the back of him.
                let a = lerp(0.62, PI - 0.02, (i as f32 + 0.5 * layer as f32) / (count as f32 - 0.5));
                let long = 0.40 + 0.10 * chance(who, 1) - if layer == 0 { 0.08 } else { 0.0 };
                let fat = (0.0185 - 0.002 * layer as f32) * j.s * if count < 9 { 1.6 } else if count < 11 { 1.25 } else { 1.0 };
                let run: Vec<(V3, f32)> = (0..points).map(|k| {
                    let k = k as f32 / (points - 1) as f32;
                    // Over his skull from the parting, and then it hangs.
                    let along = k * (long + 0.16);
                    let over = (along / 0.17).min(1.0);
                    let polar = lerp(0.10, 1.32 + 0.12 * layer as f32, over);
                    let (ps, pc) = polar.sin_cos();
                    let off = 1.07 + 0.05 * layer as f32;
                    let from = [0.20 * off * ps * a.sin() * side, 0.80 + 0.17 * off * pc, -0.01 - 0.18 * off * ps * a.cos()];
                    let head = j.head.p(from);
                    let hang = (along - 0.17).max(0.0) * j.s;
                    let out = norm(add(j.head.v([a.sin() * side, 0.0, -a.cos()]), [0.0; 3]));
                    let free = hang / j.s;
                    // Clear of his shoulders, and the way he's moving, more toward its end.
                    let clear = 0.10 * smooth(free / 0.16) * j.s;
                    let lift = up * free * 1.1;
                    let wave = 0.012 * (k * 9.0 + who as f32).sin() * over;
                    let p = add(add(head, mul(down, hang * (1.0 - 0.6 * up))), add(mul(out, clear + lift * j.s + wave), mul(swing, free * free * 5.0 * j.s)));
                    // Wound tight in places.
                    let knot = 1.0 + 0.13 * (k * 31.0 + who as f32 * 1.7).sin();
                    (p, if k >= 1.0 { fat * 0.45 } else { fat * knot * (1.0 - 0.25 * k) })
                }).collect();
                t.limb(&run, n, |k| if (k + who as usize) % 3 == 0 { shade(PALE_HAIR, 0.86) } else { PALE_HAIR });
            }
        }
    }
}

/// Their glasses: white, small and square, with ice in them.
fn sew_ice(t: &mut Tailor) {
    let (head, s) = (t.j.head, t.j.s);
    let ring = |w: f32, h: f32, k: f32| -> Vec<P> { [(1.0f32, 0.55f32), (0.72, 1.0), (-0.72, 1.0), (-1.0, 0.45), (-0.80, -0.75), (-0.50, -1.0), (0.55, -1.0), (0.86, -0.70)].iter().map(|(z, y)| (y * h, z * w * k)).collect() };
    for side in [1.0f32, -1.0] {
        // x ahead, z to his left.
        let x = held_by(head.p([0.078 * side, 0.856, -0.192]), head.v([-1.0, 0.0, -0.22 * side]), head.v([0.0, 1.0, -0.10]), s);
        t.plate(&x, &ring(0.052, 0.036, side), 0.0, 0.014, [240, 246, 240], [206, 216, 210]);
        t.plate(&x, &ring(0.043, 0.027, side), 0.013, 0.0155, [120, 156, 154], [120, 156, 154]);
        if t.close() {
            // Sky, in the upper half of each.
            let q = |z: f32, y: f32| x.p([0.0165, y * 0.027, z * 0.043 * side]);
            t.light([q(-0.70, 0.75), q(0.70, 0.75), q(0.86, 0.35), q(-0.88, 0.10)], x.p([-0.05, 0.0, 0.0]), [206, 232, 222]);
        }
        t.limb(&[(head.p([0.122 * side, 0.862, -0.176]), 0.007 * s), (head.p([0.196 * side, 0.868, -0.02]), 0.006 * s)], 5, |_| [236, 242, 236]);
    }
    t.limb(&[(head.p([0.030, 0.866, -0.200]), 0.006 * s), (head.p([-0.030, 0.866, -0.200]), 0.006 * s)], 5, |_| [236, 242, 236]);
}

/// A belt across a twin, from over his left shoulder to his right hip.
fn sew_belt(t: &mut Tailor) {
    let j = t.j;
    let at = |a: f32, y: f32| { let (s, c) = a.sin_cos(); let (rx, rz) = round_him(y); j.torso.p([(rx + 0.030) * s, y, -0.008 - (rz + 0.030) * c]) };
    let rows: Vec<Vec<V3>> = (0..=10).map(|i| { let k = i as f32 / 10.0; let (a, y) = (lerp(0.95, -0.95, k), lerp(0.64, 0.26, k)); vec![at(a - 0.10, y + 0.030), at(a + 0.10, y - 0.030)] }).collect();
    t.both_sides(&rows, false, |_, _| [66, 76, 70], [66, 76, 70]);
    let x = held_by(at(-0.95, 0.27), j.torso.v([-0.8, 0.0, -0.5]), j.torso.v([0.0, 1.0, 0.0]), j.s);
    t.slab(&x, [-0.026, -0.03, -0.014], [0.026, 0.03, 0.01], [176, 52, 44]);
}

/// A finger from a fist to what it's on: there, in the hand's own space, in tenths of a millimeter.
fn sew_finger(t: &mut Tailor) {
    let (hand, s) = (t.j.hands[1], t.j.s);
    let to = [t.with[0], t.with[1], t.with[2]].map(|v| f32::from(v) / 10_000.0);
    let from = [-0.006, 0.016, -0.018];
    let bend = add(mul(add(from, to), 0.5), [-0.014, 0.004, -0.010]);
    let at = |k: f32| { let (a, b) = (from, to); std::array::from_fn(|i| (1.0 - k) * (1.0 - k) * a[i] + 2.0 * k * (1.0 - k) * bend[i] + k * k * b[i]) };
    let run: Vec<(V3, f32)> = [(0.0, 1.0f32), (0.25, 1.0), (0.5, 0.98), (0.72, 0.95), (0.88, 0.80), (0.97, 0.45), (1.0, 0.0)].iter().map(|(k, r)| (hand.p(at(*k)), 0.0165 * r * s)).collect();
    t.limb(&run, t.round().min(12), |_| PAW);
}

fn finger(to: V3) -> Prop {
    let [x, y, z] = to.map(|v| (v * 10_000.0).clamp(-3000.0, 3000.0) as i16);
    Prop::Worn(Worn { id: 203, with: [x, y, z, 0], sew: sew_finger })
}

/// Which way a thing in a hand points, and where it's held: `at` in its own millimeters is where the middle of the fist goes.
fn held(hand: V3, aim: V3, up: V3, at: V3, size: f32) -> Xf {
    let x = held_by(hand, aim, up, size);
    Xf { t: sub(hand, x.v(at)), ..x }
}

/// Where the pistol's held.
fn grip_at_hand() -> V3 {
    [0.0, -50.0, grip_z(-50.0) + 1.0]
}

/// How many times its size it is: it's for a mouse that's a meter tall.
const BIG: f32 = 0.00170;

/// A twin: how he stands, how his hair's swung, whether he's belted in, whether he's the wrong way up, and whether he's by himself and close to.
fn twin(pose: Squeak, swing: [f32; 3], belted: bool, over: bool, close: bool) -> Mouse {
    let w = |v: f32| ((v * 50.0).round() * 2.0).clamp(-300.0, 300.0) as i16;
    let mut props = vec![Prop::Lids(26), Prop::Worn(Worn { id: 201, with: [0; 4], sew: sew_suit }), Prop::Worn(Worn { id: 202, with: [w(swing[0]), w(swing[1]), w(swing[2]), if over { 100 } else { 0 } + i16::from(close)], sew: sew_locks }), Prop::Worn(Worn { id: 204, with: [0; 4], sew: sew_ice })];
    if belted {
        props.push(Prop::Worn(Worn { id: 205, with: [0; 4], sew: sew_belt }));
    }
    Mouse { pose, fur: PALE_FUR, detail: Detail::Face, props }
}

/// Him: his coat's skirts and how they fly (percent), without the coat itself: that's made by itself (`Coat`), to shine as the gun does.
struct Coat {
    was: Option<(Squeak, [i16; 3])>,
    /// How many faces he has himself, before what he has on, for how his paws are.
    his: Vec<([Grip; 2], usize)>,
    part: Part,
}

impl Coat {
    /// What he has on over his fur, for how he stands; kept while that's the same.
    fn of(&mut self, pose: &Squeak, fly: [i16; 3], small: bool) -> &Part {
        if self.was.as_ref().is_none_or(|w| w.0 != *pose || w.1 != fly) {
            let bare = Mouse { pose: *pose, fur: super::coat::FUR, detail: Detail::Hero, props: Vec::new() };
            let clad = Mouse { props: vec![super::coat::coat(fly[0], fly[1], fly[2])], ..bare.clone() };
            let level = if small { Level::Mid } else { Level::Hero };
            let from = match self.his.iter().find(|h| h.0 == pose.grips) {
                Some(h) => h.1,
                None => {
                    let n = built(&bare, level, true).len();
                    self.his.push((pose.grips, n));
                    n
                }
            };
            let faces = built(&clad, level, true);
            self.part.bits.clear();
            self.part.bits.extend(faces.iter().skip(from).map(|f| {
                // What's black, and what's shone on it by whoever made it, is leather.
                let c = f.mat.color.map(i32::from);
                let k = (c[1] - 23).max(0) as f32 / 201.0;
                let hide = (c[0] - 20 - (176.0 * k) as i32).abs() < 5 && (c[2] - 24 - (188.0 * k) as i32).abs() < 5;
                let (u, v) = bend_of(f);
                let n = |a: f32, b: f32| norm(add(f.n, add(mul(u, a), mul(v, b))));
                let day = |n: V3| shade(f.mat.color, daylight(n) * 1.05);
                Bit { p: f.pts, lies: f.n, n: [n(-0.5, -0.5), n(0.5, -0.5), n(0.5, 0.5), n(-0.5, 0.5)], of: if hide { LEATHER } else { Of::Flat(day(f.n)) } }
            }));
            self.was = Some((*pose, fly));
        }
        &self.part
    }
}

/// What `faces` keep the Sun off, on the road.
fn darken(out: &mut Mesh, faces: &[Face], ground: f32, eye: V3) {
    out.extend(live::cast(faces, norm(SUN), ground, SHADE).map(|mut f| {
        f.mat = color(hazed(SHADE, 1.0, live::length(sub(f.pts[0], eye)))).unlit();
        f
    }));
}

/// The same of a few boxes, put by `x`: as much as there is of a car.
fn darken_boxes(out: &mut Mesh, x: &Xf, boxes: &[(V3, V3)], ground: f32, eye: V3) {
    for (lo, hi) in boxes {
        let c: [V3; 8] = std::array::from_fn(|i| x.p([if i & 1 == 0 { lo[0] } else { hi[0] }, if i & 2 == 0 { lo[1] } else { hi[1] }, if i & 4 == 0 { lo[2] } else { hi[2] }]));
        let mid = middle_of(&c);
        let faces = [[0usize, 1, 3, 2], [4, 5, 7, 6], [0, 1, 5, 4], [2, 3, 7, 6], [0, 2, 6, 4], [1, 3, 7, 5]].map(|q| { let p = q.map(|i| c[i]); quad(p, sub(middle_of(&p), mid), color([0; 3])) });
        darken(out, &faces, ground, eye);
    }
}

const SUV_BOXES: [(V3, V3); 3] = [([-0.90, 0.34, NOSE + 0.1], [0.90, 1.04, TAIL - 0.05]), ([-0.80, 1.0, -0.75], [0.80, 1.40, 2.15]), ([-0.72, 1.3, -0.40], [0.72, 1.72, 2.05])];

/// A mouse (`faces`, the first so many its own) gone to nothing much: each of its facets by itself, `k` of the way to being gone, on the air; all that's whole is its teeth.
#[allow(clippy::too_many_arguments)]
fn ghost(out: &mut Mesh, dots: &mut Vec<Dot>, m: &Mouse, (faces, him): (&[Face], usize), k: f32, t: f32, wind: V3, eye: V3) {
    let heart = add(m.pose.at, [0.0, 0.6 * m.pose.scale, 0.0]);
    for (i, f) in faces.iter().enumerate() {
        // His hair and his suit are thinner than he is.
        if i >= him && i % 7 != 0 {
            continue;
        }
        let mid = middle_of(&f.pts);
        let who = i as u32;
        let out_of = norm(sub(mid, heart));
        let far = k * (0.01 + 0.05 * chance(who, 5) * chance(who, 4));
        let go = add(mul(out_of, far), mul(wind, k * k * 0.6 * chance(who, 6).powi(3)));
        let size = (1.0 - 0.70 * k).max(0.2) * (0.85 + 0.3 * (t * 9.0 + chance(who, 7) * TAU).sin() * k);
        // Brightest round its edge, as glass is.
        let facing = dot(f.n, norm(sub(eye, mid)));
        if facing < -0.35 {
            continue;
        }
        let rim = 1.0 - facing.abs();
        let c = mix_rgb([92, 138, 120], [250, 255, 250], (rim * 1.5 - 0.12 + 0.30 * chance(who, 8).powi(3)).clamp(0.0, 1.0));
        let p = f.pts.map(|q| add(add(mid, mul(sub(q, mid), size.max(0.05))), go));
        out.push(Face { pts: p, n: if facing < 0.0 { mul(f.n, -1.0) } else { f.n }, mat: color(c).unlit(), obj: p, id: 0 });
        if i % 23 == 0 {
            let drift = chance(who, 9);
            let on = (t * 1.4 + drift).fract();
            dots.push(Dot { at: add(add(mid, go), add(mul(out_of, 0.12 * on), mul(wind, on * 0.7 * k))), r: 0.006 + 0.010 * drift * (1.0 - on), c: [226, 246, 232] });
        }
    }
    // Two of them, long, with the roots they've got.
    let head = joints(&m.pose).head;
    let x = Xf { m: head.m, t: head.t };
    for s in [1.0f32, -1.0] {
        for (lo, hi, z) in [(0.655f32, 0.735f32, -0.292f32), (0.735, 0.775, -0.286)] {
            let w = if lo < 0.7 { 0.017 } else { 0.010 };
            let p = [[0.019 * s - w, lo, z], [0.019 * s + w, lo, z], [0.019 * s + w, hi, z], [0.019 * s - w, hi, z]].map(|q| x.p(q));
            out.push(quad(p, x.v([0.0, 0.0, -1.0]), color([255, 255, 250]).unlit()));
        }
        // And where his eyes would be.
        let p: Vec<V3> = (0..8).map(|i| { let (a, b) = (i as f32 / 8.0 * TAU).sin_cos(); x.p([0.085 * s + 0.036 * a, 0.858 + 0.040 * b, -0.182]) }).collect();
        for i in [1usize, 3, 5] {
            out.push(quad([p[0], p[i], p[i + 1], p[(i + 2).min(7)]], x.v([0.0, 0.0, -1.0]), color([34, 52, 46]).unlit()));
        }
    }
}

fn mix_rgb(a: Rgb, b: Rgb, k: f32) -> Rgb {
    pms_draw::solid::mix(a, b, k)
}
// --- What's painted --------------------------------------------------------------------------------------------------------------------------

/// The sheet the signs are on, and where each is: over the road, on the board of lamps, and on Dennis's roof.
const SHEET: (usize, usize) = (1024, 432);
const SIGN: [u16; 4] = [0, 0, 1024, 300];
const DELAYS: [u16; 4] = [0, 304, 640, 124];
const STUDENT: [u16; 4] = [648, 304, 368, 124];

fn painted(go: &Go) -> Sheet {
    let mut px = vec![[0u8; 3]; SHEET.0 * SHEET.1];
    let mut lay = |r: [u16; 4], s: &Stage| {
        let [x, y, w, h] = r.map(usize::from);
        for (j, row) in s.pixels().as_chunks::<4>().0.chunks_exact(w).take(h).enumerate() {
            for (i, p) in row.iter().enumerate() {
                if let Some(to) = px.get_mut((y + j) * SHEET.0 + x + i) {
                    *to = [p[2], p[1], p[0]];
                }
            }
        }
    };
    let made = |r: [u16; 4]| Stage::new(usize::from(r[2]), usize::from(r[3]));
    let white: Rgb = [236, 248, 234];
    // Over the road: the song, as somewhere it goes; and whoever it's by, straight on.
    let mut s = made(SIGN);
    let wide = s.wide();
    s.ground(Paint::Along((0.0, 0.0), (0.0, 480.0), &[(0.0, [38, 108, 74]), (1.0, [30, 92, 62])]));
    let rim = Path::round(14.0, 14.0, wide - 28.0, 452.0, 44.0);
    s.fill(&rim, &Map::ID, white);
    s.fill(&Path::round(26.0, 26.0, wide - 52.0, 428.0, 34.0), &Map::ID, [34, 100, 68]);
    // An arrow, for the lane that's his.
    s.fill(&Path::of(vec![(-26.0, -120.0), (26.0, -120.0), (26.0, 34.0), (74.0, 34.0), (0.0, 124.0), (-74.0, 34.0), (-26.0, 34.0)]), &Map::shift(wide - 176.0, 250.0), white);
    let room = wide - 400.0;
    let (title, artist) = (go.title.trim(), go.artist.trim());
    if title.is_empty() && artist.is_empty() {
        s.fill(&Path::of(vec![(-26.0, -120.0), (26.0, -120.0), (26.0, 34.0), (74.0, 34.0), (0.0, 124.0), (-74.0, 34.0), (-26.0, 34.0)]), &Map::shift(wide * 0.38, 250.0), white);
    } else {
        let lines = if title.is_empty() { Vec::new() } else { [7.0f32, 10.0, 14.0, 20.0, 30.0].into_iter().map(|w| wrapped(&LABEL, title, w, 0.02)).filter(|l| !l.is_empty()).max_by(|a, b| { let k = |l: &Vec<Rc<Word>>| { let w = l.iter().map(|w| w.wide).fold(0.1, f32::max); (room / w).min(250.0 / (l.len() as f32 * 1.45 - 0.45)).min(124.0) }; k(a).total_cmp(&k(b)) }).unwrap_or_default() };
        let widest = lines.iter().map(|w| w.wide).fold(0.1, f32::max);
        let cap = (room / widest).min(250.0 / (lines.len().max(1) as f32 * 1.45 - 0.45)).min(124.0);
        let all = cap * (lines.len() as f32 * 1.45 - 0.45).max(0.0);
        let by = (!artist.is_empty()).then(|| fitted(&LABEL, artist, 62.0, 34.0, room, 0.02));
        let foot = by.as_ref().map_or(0.0, |b| b.1 + if lines.is_empty() { 0.0 } else { 52.0 });
        let top = 240.0 - (all + foot) / 2.0;
        for (i, l) in lines.iter().enumerate() {
            s.say(l, (96.0, top + cap * 1.45 * i as f32), cap, Set::Left, white);
        }
        if let Some((w, c)) = by {
            s.say(&w, (96.0, top + all + foot - c), c, Set::Left, [196, 226, 204]);
        }
    }
    lay(SIGN, &s);
    // Lamps, in rows.
    let mut s = made(DELAYS);
    let wide = s.wide();
    s.ground([18, 24, 21]);
    let (w, cap) = fitted(&LABEL, t::EXPECT_DELAYS.t(), 236.0, 60.0, wide - 220.0, 0.10);
    s.say(&w, (wide / 2.0, 240.0 - cap / 2.0), cap, Set::Middle, [255, 190, 60]);
    let across = usize::from(DELAYS[2]);
    for (i, p) in s.pixels_mut().as_chunks_mut::<4>().0.iter_mut().enumerate() {
        if i % across % 5 == 4 || i / across % 5 == 4 {
            *p = [(f32::from(p[0]) * 0.42) as u8, (f32::from(p[1]) * 0.42) as u8, (f32::from(p[2]) * 0.42) as u8, 255];
        }
    }
    lay(DELAYS, &s);
    let mut s = made(STUDENT);
    let wide = s.wide();
    s.ground([246, 208, 62]);
    s.fill(&Path::round(18.0, 18.0, wide - 36.0, 444.0, 40.0), &Map::ID, [30, 32, 28]);
    s.fill(&Path::round(34.0, 34.0, wide - 68.0, 412.0, 28.0), &Map::ID, [246, 208, 62]);
    let lines = wrapped(&LABEL, t::STUDENT_DRIVER.t(), 7.0, 0.03);
    let widest = lines.iter().map(|w| w.wide).fold(0.1, f32::max);
    let cap = ((wide - 160.0) / widest).min(300.0 / (lines.len().max(1) as f32 * 1.4 - 0.4));
    let all = cap * (lines.len() as f32 * 1.4 - 0.4);
    for (i, l) in lines.iter().enumerate() {
        s.say(l, (wide / 2.0, 240.0 - all / 2.0 + cap * 1.4 * i as f32), cap, Set::Middle, [30, 32, 28]);
    }
    lay(STUDENT, &s);
    live::sheet(SHEET.0, SHEET.1, px)
}

/// A gantry: two legs, a beam of lattice, and a sign (`shows`) on it that faces whoever's coming (toward -z).
fn gantry(shows: [u16; 4], wide: f32) -> Part {
    let mut p = Part::default();
    let gray = |l: f32| Of::Flat(shade([128, 144, 130], l));
    for s in [1.0f32, -1.0] {
        p.block([(HALF - 0.05) * s - 0.18, 0.0, -0.18], [(HALF - 0.05) * s + 0.18, 7.6, 0.18], 0.03, gray(if s > 0.0 { 0.62 } else { 0.86 }));
    }
    for (y, z) in [(5.9f32, -0.35f32), (7.3, -0.35), (5.9, 0.35), (7.3, 0.35)] {
        p.block([-HALF, y - 0.06, z - 0.06], [HALF, y + 0.06, z + 0.06], 0.01, gray(0.7));
    }
    for i in 0..14 {
        let x = -HALF + i as f32 * HALF / 7.0;
        for z in [-0.35f32, 0.35] {
            let (a, b) = if i % 2 == 0 { (5.9, 7.3) } else { (7.3, 5.9) };
            p.rings(&[vec![[x - 0.04, a, z], [x + 0.04, a, z]], vec![[x + HALF / 7.0 - 0.04, b, z], [x + HALF / 7.0 + 0.04, b, z]]], false, Some([0.0, 0.0, z]), |_, _| gray(0.6));
        }
    }
    let tall = wide * f32::from(shows[3]) / f32::from(shows[2]);
    let (y, z) = (6.6, -0.62);
    p.block([-wide / 2.0 - 0.03, y - tall / 2.0 - 0.03, z + 0.01], [wide / 2.0 + 0.03, y + tall / 2.0 + 0.03, z + 0.14], 0.01, gray(0.5));
    p.bit([[-wide / 2.0, y - tall / 2.0, z], [wide / 2.0, y - tall / 2.0, z], [wide / 2.0, y + tall / 2.0, z], [-wide / 2.0, y + tall / 2.0, z]], [0.0, 0.0, -1.0], Of::Painted(shows));
    p
}

// --- The place -------------------------------------------------------------------------------------------------------------------------------

/// The road and where it says it goes; whoever drives the lorry; the man on top of it; the two behind him; what he sends them; how it's done; the
/// long blade; and what comes of it. When the song stops, everything else does.
const ROAD: usize = 0;
const CAB_SHOT: usize = 1;
const ON_TOP: usize = 2;
const TWINS: usize = 3;
const SLOWLY: usize = 4;
const PISTOL: usize = 5;
const BLADE_SHOT: usize = 6;
const BELTED: usize = 7;
const AFTER: usize = 8;
const HANGS: usize = 9;
const ENDS: [f32; 8] = [2.4, 4.0, 6.5, 8.7, 10.6, 13.4, 19.6, 21.5];

/// What a shadow's dark is, on the road.
const SHADE: Rgb = [98, 116, 102];
/// The light round a mouse: from +x, -x, +y, -y, +z and -z.
const AROUND: [[f32; 3]; 6] = [[0.50, 0.57, 0.49], [0.42, 0.49, 0.42], [0.66, 0.76, 0.65], [0.38, 0.44, 0.37], [0.52, 0.59, 0.51], [0.50, 0.57, 0.49]];

pub(super) struct Freeway {
    small: bool,
    shine: Shine,
    /// The pistol, near to and further off.
    guns: [Gun; 2],
    blade: Part,
    suv: Suv,
    traffic: Traffic,
    gantries: [Part; 2],
    /// Steering wheels, a small one and another; and the glass there is in the big car when it is seen into.
    helms: [Part; 2],
    panes: Part,
    coat: Coat,
    /// A bullet by itself; and the two of them in their car, as they are when it is not on its wheels.
    slug: Part,
    /// A hubcap.
    cap: Part,
    riders: Mesh,
    /// The one up through the roof, for when he is nothing but facets; and how many of those are himself.
    gone: Option<(Mesh, usize)>,
    /// Him and Dennis, as fine as they are from close by, for how each was last.
    fine: [Option<(Squeak, Mesh)>; 2],
    painted: Option<Sheet>,
    cuts: Cuts,
    kicks: [f32; 2],
    snaps: [f32; 2],
    kicked: Option<u32>,
    snapped: f32,
    /// How bright its cymbals are, slowly; and when he last fired, the latest first.
    hiss: f32,
    fired: [f32; 24],
    /// How many more are to come of the burst he is firing.
    burst: u32,
    was: f32,
    paced: Option<(f32, f32)>,
}

pub(super) fn new(small: bool) -> Freeway {
    Freeway {
        small,
        shine: Shine::new(),
        guns: [Gun::new(!small), Gun::new(false)],
        blade: blade(),
        suv: Suv::new(!small),
        traffic: Traffic::new(),
        gantries: [gantry(SIGN, 9.2), gantry(DELAYS, 7.4)],
        helms: [helm(0.15), helm(0.21)],
        panes: { let mut p = Part::default(); Suv::sides(&mut p); p },
        coat: Coat { was: None, his: Vec::new(), part: Part::default() },
        slug: { let mut p = Part::default(); bullet(&mut p, 0.0, 20); p.eased() },
        riders: Mesh::new(),
        gone: None,
        fine: [None, None],
        cap: { let mut p = Part::default(); p.turned([0.0; 3], [0.0, 0.0, 1.0], &[(0.0, 0.030), (0.045, 0.028), (0.055, 0.012), (0.10, 0.018), (0.15, 0.024), (0.178, 0.018), (0.19, 0.0), (0.180, -0.006), (0.0, -0.002)], 30, |k, i| if k == 3 && i % 3 == 0 { HOLE } else { STEEL }); p.eased() },
        painted: None,
        cuts: Cuts::new(&ENDS),
        kicks: [-9.0; 2],
        snaps: [-9.0; 2],
        kicked: None,
        snapped: 0.0,
        hiss: 0.0,
        fired: [-9.0; 24],
        burst: 0,
        was: 0.0,
        paced: None,
    }
}

/// A picture of it, as it's being made: which shot, how far into it on its own clock (slower where there's no beat), and how long ago what fell.
struct Now<'a> {
    go: &'a Go<'a>,
    shot: usize,
    t: f32,
    /// The same, thirty to the second: a mouse moves by that, for each way it stands to do for two pictures.
    step: f32,
    pace: f32,
    kick: f32,
    snap: f32,
    small: bool,
}

/// What a picture's of.
#[derive(Default)]
struct Scene {
    moving: Mesh,
    mice: Vec<Mouse>,
    dots: Vec<Dot>,
    lamps: Vec<Spot>,
    near: Vec<Near>,
}

impl Place for Freeway {
    fn begin(&mut self, _: u32) {
        self.painted = None;
        self.forget();
    }

    fn draw(&mut self, s: &mut Stage, camera: &mut Camera, go: &Go) -> f32 {
        if self.painted.is_none() {
            self.painted = Some(painted(go));
        }
        self.felt(go);
        let now = self.now(go);
        match now.shot {
            ROAD => self.the_road(s, camera, &now),
            CAB_SHOT => self.the_cab(s, camera, &now),
            ON_TOP => self.on_top(s, camera, &now),
            TWINS => self.the_twins(s, camera, &now),
            SLOWLY => self.slowly(s, camera, &now),
            PISTOL => self.the_pistol(s, camera, &now),
            BLADE_SHOT => return self.the_blade(s, camera, &now),
            BELTED => self.belted(s, camera, &now),
            AFTER => self.after(s, camera, &now),
            _ => {
                self.hangs(s, camera, &now);
                return if go.at > 10.1 { smooth(now.t / 0.3) } else { 0.0 };
            }
        }
        0.0
    }
}

impl Freeway {
    fn forget(&mut self) {
        self.cuts = Cuts { long: self.cuts.long, ..Cuts::new(&ENDS) };
        (self.kicks, self.snaps, self.fired, self.burst, self.kicked, self.paced, self.was) = ([-9.0; 2], [-9.0; 2], [-9.0; 24], 0, None, None, 0.0);
    }

    /// What's been heard: when a kick fell and a snare, when he fired (on the cymbals and the snare), and which shot it is by now.
    fn felt(&mut self, go: &Go) {
        let (cue, at) = (go.cue, go.at);
        if at < self.cuts.began - 0.5 || at < self.was - 0.5 {
            self.forget();
        }
        while self.cuts.shot < ENDS.len() && at > ENDS[self.cuts.shot] + 2.0 {
            self.cuts.shot += 1;
            self.cuts.began = ENDS[self.cuts.shot - 1];
        }
        self.cuts.goes(cue.beat, at, if self.cuts.long < 0.36 { 2 } else { 1 });
        if self.kicked != Some(cue.kicks) {
            if self.kicked.is_some() && at - self.kicks[0] > 0.2 {
                self.kicks = [at, self.kicks[0]];
            }
            self.kicked = Some(cue.kicks);
        }
        let snare = cue.snap > self.snapped + 0.3 && at - self.snaps[0] > 0.2;
        if snare {
            self.snaps = [at, self.snaps[0]];
        }
        self.snapped = cue.snap;
        let hiss = cue.bands[14..].iter().sum::<f32>() / 6.0;
        let gone = (at - self.was).clamp(0.0, 0.5);
        let hat = hiss > self.hiss + 0.10 && hiss > 0.2;
        self.hiss = hiss.max(self.hiss - 4.0 * gone);
        // Nobody's finger is quicker than that; and with nothing to go by, it's one now and then.
        let last = at - self.fired[0];
        if snare {
            self.burst = 3;
        }
        if go.stopped.is_none() && ((self.burst > 0 && last > 0.098) || (hat && last > 0.098) || last > (go.beat * 2.0).max(1.4)) {
            self.burst = self.burst.saturating_sub(1);
            self.fired.rotate_right(1);
            self.fired[0] = at;
        }
        self.was = at;
    }

    fn now<'a>(&mut self, go: &'a Go<'a>) -> Now<'a> {
        let into = (go.at - self.cuts.began).max(0.0);
        // A shot keeps the pace it began at.
        let pace = match self.paced {
            Some((began, pace)) if began == self.cuts.began => pace,
            _ => lerp(0.55, 1.0, smooth(span(go.heat, 0.06, 0.2))),
        };
        self.paced = Some((self.cuts.began, pace));
        let ago = |v: f32| if (0.0..9.0).contains(&(go.at - v)) { go.at - v } else { 9.0 };
        let shot = if go.stopped.is_some() { HANGS } else { self.cuts.shot.min(AFTER) };
        let t = if shot == HANGS { go.stopped.unwrap_or(0.0) } else { into * pace };
        Now { go, shot, t, step: (t * 30.0).floor() / 30.0, pace, kick: ago(self.kicks[0]), snap: ago(self.snaps[0]), small: self.small }
    }

    /// How long ago he fired each time, the latest first, on the shot's own clock: those of this shot.
    fn shots(&self, now: &Now) -> impl Iterator<Item = (usize, f32)> {
        let (at, began, pace) = (now.go.at, self.cuts.began, now.pace);
        self.fired.into_iter().enumerate().filter(move |(_, f)| *f >= began - 0.02 && *f <= at).map(move |(i, f)| (i, (at - f) * pace))
    }

    fn film(&self, s: &mut Stage, camera: &mut Camera, cam: Cam, scene: Scene, dim: f32) {
        self.film_lit(s, camera, cam, scene, dim, 0.12);
    }

    /// `scene`, by `cam`: `dim`, how much of the Sun something keeps off; `front`, how much light there is from our side.
    #[allow(clippy::too_many_arguments)]
    fn film_lit(&self, s: &mut Stage, camera: &mut Camera, cam: Cam, scene: Scene, dim: f32, front: f32) {
        let shot = Shot {
            cam,
            fixed: &[],
            moving: scene.moving,
            mice: scene.mice,
            around: AROUND.map(|c| c.map(|v| v * (1.0 - 0.25 * dim))),
            sun: Some((norm(SUN), 0.60 * (1.0 - dim))),
            front: [front; 3],
            floor: None,
            shadow: None,
            lamps: scene.lamps,
            beams: 0,
            haze: 0.0,
            fog: Some((THICK, HAZE)),
            screens: [Some(&self.shine.sheet), self.painted.as_ref()],
            dots: scene.dots,
        };
        camera.film(s, &shot);
    }

    /// Him: standing as `q` says, with his coat flying so (percent), and a pistol or a blade in his right paw, pointed `aim`.
    #[allow(clippy::too_many_arguments)]
    fn him(&mut self, scene: &mut Scene, q: Squeak, fly: [f32; 3], pistol: Option<(V3, Worked)>, long: Option<V3>, eye: V3, ground: Option<f32>) -> Xf {
        let j = joints(&q);
        let hand = j.hands[1];
        let mut props = vec![super::coat::lenses_for(0, [0.0; 3], eye)];
        let mut held_at = hand;
        if let Some((aim, w)) = pistol {
            let x = held(hand.t, aim, [0.0, 1.0, 0.0], grip_at_hand(), BIG * q.scale);
            self.guns[usize::from(live::length(sub(x.t, eye)) > 0.9)].show(&mut scene.moving, &self.shine, &x, w, eye, &scene.near, 5002);
            let on = sub(x.p(add(TRIGGER_PIN, [-2.0, -12.0, lerp(-4.5, 0.5, w.pull)])), hand.t);
            props.push(finger([0usize, 1, 2].map(|i| (on[0] * hand.m[0][i] + on[1] * hand.m[1][i] + on[2] * hand.m[2][i]) / (q.scale * q.scale).max(0.1))));
            held_at = x;
        }
        if let Some(aim) = long {
            let x = held_by(hand.t, aim, [0.0, 1.0, 0.0], q.scale);
            self.shine.show(&mut scene.moving, &self.blade, &x, eye, &scene.near, 5001);
            held_at = x;
        }
        let small = self.small;
        let coat = self.coat.of(&q, fly.map(|v| v.round() as i16), small);
        self.shine.show(&mut scene.moving, coat, &Xf::moved([0.0; 3]), eye, &scene.near, 5003);
        if let Some(ground) = ground {
            let clad = Mouse { pose: q, fur: super::coat::FUR, detail: Detail::Chorus, props: vec![super::coat::coat(fly[0] as i16 / 6 * 6, 72, 48)] };
            darken(&mut scene.moving, &built(&clad, Level::Low, false), ground, eye);
        }
        scene.mice.push(Mouse { pose: q, fur: super::coat::FUR, detail: Detail::Face, props });
        held_at
    }

    /// A shot's light, `age` seconds after it: on what's near, and as a star of four at the muzzle, another each time.
    fn flash(scene: &mut Scene, gun: &Xf, age: f32, who: u32, big: f32, cam: &Cam, q: &Squeak) {
        let k = (1.0 - age / 0.055).clamp(0.0, 1.0);
        if k <= 0.0 {
            return;
        }
        let eye = cam.basis().0;
        let first = scene.moving.len();
        let at = gun.p([0.0, 0.0, -206.0]);
        let aim = norm(gun.v([0.0, 0.0, -1.0]));
        let (u, v) = (norm(gun.v([1.0, 0.0, 0.0])), norm(gun.v([0.0, 1.0, 0.0])));
        let turn = 0.785 + 0.5 * (chance(who, 21) - 0.5);
        for (size, c) in [(1.0f32, [255u8, 206, 112]), (0.72, [255, 238, 176]), (0.42, [255, 255, 240])] {
            for i in 0..4 {
                let a = turn + i as f32 * PI / 2.0 + 0.22 * (chance(who, 22 + i) - 0.5);
                let long = big * size * (0.17 + 0.16 * chance(who, 30 + i)) * (0.6 + 0.4 * k);
                let (s, co) = a.sin_cos();
                let out_ = add(add(mul(u, s), mul(v, co)), mul(aim, 0.35));
                let across = add(mul(u, co), mul(v, -s));
                let near = add(at, mul(sub(eye, at), 0.004 * (1.0 - size)));
                let p = [near, add(near, add(mul(out_, long * 0.26), mul(across, 0.030 * size))), add(near, mul(out_, long)), add(near, add(mul(out_, long * 0.26), mul(across, -0.030 * size)))];
                for n in [aim, mul(aim, -1.0)] {
                    scene.moving.push(Face { pts: p, n, mat: color(c).unlit(), obj: p, id: 0 });
                }
            }
            // And a tongue, straight on.
            let long = big * size * (0.22 + 0.12 * chance(who, 40));
            for across in [u, v] {
                let p = [at, add(at, add(mul(aim, long * 0.4), mul(across, 0.036 * size))), add(at, mul(aim, long)), add(at, add(mul(aim, long * 0.4), mul(across, -0.036 * size)))];
                let n = norm(cross(aim, across));
                for n in [n, mul(n, -1.0)] {
                    scene.moving.push(Face { pts: p, n, mat: color(c).unlit(), obj: p, id: 0 });
                }
            }
        }
        // And again in each of his glasses, over what's always in them.
        let burst: Mesh = scene.moving[first..].to_vec();
        let j = joints(q);
        for side in 0..2 {
            let behind = |d: V3| { let up = d[1]; mix_rgb(mix_rgb([13, 19, 17], [84, 72, 44], span(-up, 0.10, 0.9).powi(2)), [212, 214, 180], smooth(span(up, -0.12, 0.95))) };
            super::coat::mirrored(&mut scene.moving, &{ let x = super::coat::lens(&j, side, 0.0); Xf { t: x.p([0.0, 0.0, -0.0022]), ..x } }, cam, &burst, |f| f.mat.color, behind, 0);
        }
        for i in 0..14u32 {
            let far = 0.10 + 0.5 * chance(who, 50 + i) * (1.0 - 0.6 * k);
            let off = add(mul(aim, far), add(mul(u, (chance(who, 70 + i) - 0.5) * far), mul(v, (chance(who, 90 + i) - 0.5) * far)));
            scene.dots.push(Dot { at: add(at, off), r: 0.005, c: [255, 232, 150] });
        }
    }

    /// The light of the shots just fired, for what's drawn after this: `gun` is where he'll have it.
    fn lit_by(scene: &mut Scene, gun: &Xf, age: f32) {
        let k = (1.0 - age / 0.07).clamp(0.0, 1.0);
        if k > 0.0 {
            let at = gun.p([0.0, 10.0, -240.0]);
            scene.near.push(Near { at, rgb: [1.7 * k, 1.35 * k, 0.75 * k], half: 0.34 });
            scene.lamps.push(lamp(at, gun.p([0.0, -20.0, 300.0]), [255, 214, 130], 1.5 * k, 100.0, 2.2));
        }
    }

    /// The cases of his last shots in the air, and on the ground if there's any: brass, turning.
    fn cases(&self, scene: &mut Scene, gun: &Xf, shots: &[(usize, f32)], drift: V3, ground: f32, eye: V3) {
        let size = live::length(gun.v([0.0, 1.0, 0.0]));
        for (i, age) in shots {
            let who = (self.fired[*i] * 60.0) as u32;
            let age = (age - 0.028).max(0.0);
            if age <= 0.0 || age > 1.6 {
                continue;
            }
            let out_ = norm(gun.v([-1.0, 0.0, 0.0]));
            let mut at = gun.p(PORT);
            let mut v = add(mul(out_, 1.5 + 0.7 * chance(who, 1)), add([0.0, 2.0 + 0.7 * chance(who, 2), 0.0], add(mul(gun.v([0.0, 0.0, 1.0]), (0.5 + 0.5 * chance(who, 3)) / size.max(1e-6)), drift)));
            // It falls, and off what it falls on, less each time.
            let mut left = age;
            for _ in 0..4 {
                let h = at[1] - ground;
                let land = (v[1] + (v[1] * v[1] + 2.0 * 9.8 * h.max(0.0)).sqrt()) / 9.8;
                if left < land {
                    break;
                }
                at = [at[0] + v[0] * land, ground, at[2] + v[2] * land];
                v = [v[0] * 0.6, (9.8 * land - v[1]) * 0.38, v[2] * 0.6];
                left -= land;
            }
            at = [at[0] + v[0] * left, (at[1] + v[1] * left - 4.9 * left * left).max(ground + 0.012), at[2] + v[2] * left];
            let spin = Xf::about([0.0; 3], [age * (22.0 + 16.0 * chance(who, 4)), age * 5.0, age * 9.0 * (chance(who, 5) - 0.5)]);
            let x = spin.then(Xf::scaled([size; 3])).then(Xf::moved(at));
            self.shine.show(&mut scene.moving, &self.guns[1].case, &x, eye, &[], 5004);
        }
    }

    /// How a pistol works, `age` seconds after it's fired.
    fn working(age: f32) -> Worked {
        let back = if age < 0.022 { out(age / 0.022) } else { 1.0 - smooth(span(age, 0.045, 0.050)) };
        Worked { back, pull: 1.0 - smooth(span(age, 0.05, 0.06)), auto: 1.0, fed: span(age, 0.045, 0.045) }
    }
}

/// Which way a slide of a hand from its shoulder is, for a mouse that faces `facing`, for it to be where it's wanted in the world.
fn reach(q: &Squeak, side: usize, to: V3) -> V3 {
    let shoulder = joints(q).arms[side][0];
    let d = sub(to, shoulder);
    let (s, c) = q.facing.sin_cos();
    let k = 1.0 / q.scale.max(0.1);
    [(d[0] * c - d[2] * s) * k, d[1] * k, (d[0] * s + d[2] * c) * k]
}
// --- Its shots -------------------------------------------------------------------------------------------------------------------------------

/// How fast they go, in meters a second.
const FAST: f32 = 27.0;
/// Where he stands on the trailer, from the lorry's nose.
const STANDS: f32 = 7.6;

/// Standing with his feet apart, facing so: how a man stands who's waiting for a car.
fn planted(at: V3, facing: f32) -> Squeak {
    let mut q = rest(at, facing);
    q.legs = [Leg { swing: 0.02, splay: 0.30, knee: 0.08, tap: 0.0 }, Leg { swing: 0.02, splay: 0.30, knee: 0.08, tap: 0.0 }];
    q.grips = [Grip::Fist; 2];
    q.arms[0] = ([0.12, -0.30, -0.02], [1.0, 0.0, 0.6]);
    q
}

/// A mouse at a wheel: both paws on it, and its legs away under the dashboard.
fn driving(at: V3, scale: f32, turned: f32) -> Squeak {
    let mut q = rest(at, 0.0);
    q.scale = scale;
    q.legs = [Leg { swing: 1.35, splay: 0.12, knee: 0.5, tap: 0.0 }; 2];
    q.grips = [Grip::Fist; 2];
    let (s, c) = turned.sin_cos();
    q.arms = [([-0.06 - 0.02 * c, -0.05 - 0.10 * s, -0.36], [1.0, -0.6, 0.0]), ([0.06 + 0.02 * c, -0.05 + 0.10 * s, -0.36], [-1.0, -0.6, 0.0])];
    q
}

/// A steering wheel, `r` across, about its own middle, its face toward +z.
fn helm(r: f32) -> Part {
    let mut p = Part::default();
    let ring = |a: f32| (0..8).map(|i| { let (s, c) = (i as f32 / 8.0 * TAU).sin_cos(); let d = r + 0.018 * c; [d * a.cos(), d * a.sin(), 0.018 * s] }).collect::<Vec<V3>>();
    p.rings(&(0..=24).map(|i| ring(i as f32 / 24.0 * TAU)).collect::<Vec<_>>(), true, None, |_, _| POLY);
    p.block([-r, -0.016, -0.02], [r, 0.016, 0.0], 0.006, POLY);
    p.block([-0.05, -0.05, -0.025], [0.05, 0.05, 0.01], 0.01, POLY);
    p.eased()
}

impl Freeway {
    /// How far a car's down on its springs, for the last kick.
    fn sprung(now: &Now) -> f32 {
        let t = now.kick;
        if t > 1.5 { return 0.0; }
        0.13 * (-5.5 * t).exp() * (t * 17.0).sin().max(-0.35)
    }

    /// How far ahead a gantry is that goes over on a kick: every fourth beat, at `fast` a second.
    fn ahead(now: &Now, fast: f32) -> f32 {
        let b = now.go.beats();
        ((b / 4.0).ceil() * 4.0 - b) * now.go.beat.clamp(0.2, 2.0) * fast
    }

    /// Dennis in his: where it goes, and how he sits in it, looking straight before him.
    fn dennis_goes(&self, scene: &mut Scene, x: &Xf, facing: f32, roll: f32, winks: bool, eye: V3) {
        let id = 5020;
        self.shine.show(&mut scene.moving, &self.traffic.bubble, x, eye, &[], id);
        self.traffic.wheels(&mut scene.moving, &self.shine, 1, x, [(BUBBLE.wide / 2.0 - 0.08, BUBBLE.tire, -0.31 * BUBBLE.long), (BUBBLE.wide / 2.0 - 0.08, BUBBLE.tire, 0.30 * BUBBLE.long)], roll, eye, id);
        // What he's got on the back of it.
        let mut sign = Part::default();
        let [_, _, w, h] = STUDENT;
        let tall = 0.86 * f32::from(h) / f32::from(w);
        for (z, d) in [(0.0f32, 1.0f32), (-0.03, -1.0)] {
            let s = -d;
            sign.bit([[-0.43 * s, 0.0, z], [0.43 * s, 0.0, z], [0.43 * s, tall, z], [-0.43 * s, tall, z]], [0.0, 0.0, d], Of::Painted(STUDENT));
        }
        self.shine.show(&mut scene.moving, &sign, &Xf::about([0.0; 3], [-0.12, 0.0, 0.0]).then(Xf::moved([0.0, BUBBLE.tail + 0.10, BUBBLE.long * 0.40])).then(*x), eye, &[], id + 1);
        let d = dennis([0.0; 3], 0.0);
        let mut q = driving([0.0; 3], 0.86, 0.0);
        q.at = x.p([0.24, 0.20, 0.16]);
        q.facing = facing;
        q.ears = 0.5;
        self.shine.show(&mut scene.moving, &self.helms[0], &Xf::about([0.0; 3], [0.35, 0.0, 0.0]).then(Xf::moved([0.24, 0.70, -0.22])).then(*x), eye, &[], id);
        scene.mice.push(Mouse { pose: q, fur: d.fur, detail: Detail::Hero, props: d.props });
        if winks {
            for z in [-0.49f32, 0.49] {
                scene.dots.push(Dot { at: x.p([-BUBBLE.wide / 2.0 + 0.08, 0.50, z * BUBBLE.long]), r: 0.06, c: [255, 196, 80] });
            }
        }
    }

    /// Dot on hers.
    #[allow(clippy::too_many_arguments)]
    fn dot_goes(&self, scene: &mut Scene, x: &Xf, facing: f32, lean: f32, roll: f32, sticks: bool, eye: V3) {
        let leant = Xf::about([0.0; 3], [0.0, 0.0, lean]).then(*x);
        self.traffic.motorbike(&mut scene.moving, &self.shine, &leant, roll, eye, 5030);
        let d = drummer([0.0; 3], 0.0);
        let mut q = rest(leant.p([0.0, 0.40, 0.16]), facing);
        (q.scale, q.bend, q.list) = (d.scale, 0.42, lean);
        q.legs = [Leg { swing: 0.75, splay: 0.36, knee: 1.1, tap: 0.0 }; 2];
        q.grips = [Grip::Fist; 2];
        q.arms = if sticks { [([0.16, 0.34, -0.04], [1.0, 0.0, 0.0]), ([-0.16, 0.34, -0.04], [-1.0, 0.0, 0.0])] } else { [([0.03, -0.10, -0.42], [1.0, 0.2, 0.0]), ([-0.03, -0.10, -0.42], [-1.0, 0.2, 0.0])] };
        if sticks {
            q.bend = 0.0;
            for h in joints(&q).hands {
                scene.moving.extend(live::rod(sub(h.t, [0.0, 0.05, 0.0]), add(h.t, [0.02, 0.24, 0.0]), 0.010, color([232, 214, 170]).unlit()));
            }
        }
        scene.mice.push(Mouse { pose: q, fur: d.fur, detail: Detail::Hero, props: d.props });
    }

    /// The road, a sign over it, and what's on it: from in among it.
    fn the_road(&mut self, s: &mut Stage, camera: &mut Camera, now: &Now) {
        let t = now.t;
        let run = 11.0 * t;
        let road = Road { bend: 1.0 / 420.0, along: 12.0 + run };
        let eye = road.at(0.0, -0.3, lerp(1.05, 1.35, smooth(t / 2.4)));
        let cam = looks(eye, road.at(20.0, 0.2, lerp(4.4, 5.2, smooth(t / 2.4))), 48.0).rolled(0.015 * (t * 1.3).sin());
        let mut scene = Scene::default();
        road.sky(s, &cam, &mut scene.moving);
        road.lay(&mut scene.moving, &cam, now.small);
        // It comes slowly, for it to be read; and then it's gone over.
        let z = 23.0 - 9.5 * smooth(t / 2.2) - 30.0 * span(t, 2.15, 1.2);
        self.shine.show(&mut scene.moving, &self.gantries[0], &road.space(z, 0.0, 0.0), eye, &[], 5040);
        let away = Xf::about([0.0; 3], [0.0, PI, 0.0]);
        let on = |z: f32, x: f32| away.then(road.space(z, x, 0.0));
        let lorry = on(34.0 + 3.0 * t, -1.6);
        self.traffic.lorry(&mut scene.moving, &self.shine, &lorry, -t * 40.0, eye, 5010);
        darken_boxes(&mut scene.moving, &lorry, &[([-1.2, 0.7, 0.2], [1.2, 3.3, 13.0])], 0.0, eye);
        let mut q = planted(lorry.p([0.0, LID + 0.03, STANDS]), road.bend * 40.0);
        q.arms[1] = ([-0.12, -0.30, -0.02], [-1.0, 0.0, 0.6]);
        scene.mice.push(Mouse { pose: q, fur: super::coat::FUR, detail: Detail::Hero, props: vec![super::coat::coat(90, 40, 60)] });
        for (i, (z, x, v)) in [(9.0f32, 4.8f32, 13.0f32), (-9.0, 4.8, 24.0), (52.0, 1.6, 3.0), (70.0, 4.8, 0.0), (-2.0, -4.8, 22.0), (58.0, -4.8, 2.0)].into_iter().enumerate() {
            let z = z + v * t;
            let car = on(z, x);
            if z > -4.0 {
                self.traffic.car(&mut scene.moving, &self.shine, i, &car, -t * 60.0, eye, 5011 + i as u16);
                darken_boxes(&mut scene.moving, &car, &[([-0.7, 0.3, -1.7], [0.7, 0.8, 1.7]), ([-0.6, 0.8, -0.4], [0.6, 1.2, 1.0])], 0.0, eye);
            }
        }
        let z = 9.4 - 2.4 * t;
        let car = on(z, 1.5);
        // (He turns with the road a little at a time, not to be made again at every picture.)
        self.dennis_goes(&mut scene, &car, PI + (z * road.bend * 200.0).round() / 200.0, -t * 12.0, false, eye);
        if !now.small {
            self.finely(&mut scene, 0, eye);
        }
        darken_boxes(&mut scene.moving, &car, &[([-0.5, 0.3, -1.0], [0.5, 0.7, 1.0])], 0.0, eye);
        let z = -3.0 + 14.0 * t;
        let lean = 0.35 * (t * 2.6).sin();
        self.dot_goes(&mut scene, &on(z, 0.1 + 1.0 * (t * 2.6).cos()), PI, lean, -t * 60.0, false, eye);
        self.film(s, camera, cam, scene, 0.0);
        s.corners(0.22);
    }

    /// Walt, at the wheel; and then all of the lorry, from down beside it, with who's on top of it, and who's behind.
    fn the_cab(&mut self, s: &mut Stage, camera: &mut Camera, now: &Now) {
        let t = now.t;
        let per = now.go.beat.clamp(0.25, 1.3) * now.pace;
        let cut = per * (0.8 / per).round().max(1.0);
        let road = Road { bend: -1.0 / 420.0, along: 900.0 - FAST * t };
        let (eye, cam) = if t < cut {
            let k = t / cut;
            let eye = [lerp(2.62, 2.40, k), 2.40, lerp(1.44, 1.52, k)];
            (eye, looks(eye, [0.45, 2.15, 1.56], 40.0))
        } else {
            let k = (t - cut) / 0.9;
            let eye = [lerp(7.2, 6.6, k), lerp(1.15, 1.05, k), lerp(-0.6, 1.8, k)];
            (eye, looks(eye, [0.9, 2.95, lerp(10.2, 10.8, k)], 44.0).rolled(-0.05))
        };
        let mut scene = Scene::default();
        road.sky(s, &cam, &mut scene.moving);
        // The lorry's in a lane of its own, and stays where it is: it's the road that goes.
        self.under(&mut scene, &road, &cam, -1.6, now);
        self.lorry_goes(&mut scene, now, eye);
        if t >= cut {
            let mut q = planted([0.62, LID + 0.03, STANDS + 0.6], PI + 0.10);
            q.scale = 1.25;
            q.arms[1] = ([-0.08, -0.31, -0.06], [-1.0, 0.0, 0.6]);
            self.him(&mut scene, q, [-80.0 + 9.0 * (now.step * 9.0).sin(), 62.0, 80.0], Some(([0.1, -1.0, 0.2], Worked::default())), None, eye, None);
            if !now.small {
                self.finely(&mut scene, 0, eye);
            }
            let x = Xf::moved([3.2, 0.0, 25.0 - 3.0 * (t - cut)]);
            self.suv.show(&mut scene.moving, &self.shine, &x, t * 60.0, Freeway::sprung(now), true, false, eye, &[], 5000);
            darken_boxes(&mut scene.moving, &x, &SUV_BOXES, 0.0, eye);
        }
        self.film_lit(s, camera, cam, scene, 0.0, if t < cut { 0.55 } else { 0.0 });
        s.corners(0.22);
    }

    /// The last mouse put in it, as fine as from close by, however far off it is, for its ears to be round; kept as the `which`th of the two there can be.
    fn finely(&mut self, scene: &mut Scene, which: usize, eye: V3) {
        let Some(m) = scene.mice.pop() else { return };
        // Where he is doesn't change how he's made: he's moved there.
        if self.fine[which].as_ref().is_none_or(|f| f.0 != Squeak { at: f.0.at, ..m.pose }) {
            self.fine[which] = Some((m.pose, built(&m, Level::Face, true).iter().map(|f| Face { id: 1500 + which as u16, ..*f }).collect()));
        }
        if let Some((made, faces)) = &self.fine[which] {
            let by = sub(m.pose.at, made.at);
            scene.moving.extend(faces.iter().filter(|f| dot(f.n, sub(add(f.pts[0], by), eye)) < 0.0).map(|f| Face { pts: f.pts.map(|p| add(p, by)), obj: f.obj.map(|p| add(p, by)), ..*f }));
        }
    }

    /// The road under something that stays at 0 across, in the lane `lane`.
    fn under(&self, scene: &mut Scene, road: &Road, cam: &Cam, lane: f32, now: &Now) {
        let mut all = Mesh::new();
        let to = Xf::moved([-lane, 0.0, 0.0]);
        let eye = cam.basis().0;
        let ahead = cam.basis().3;
        let seen = looks(add(eye, [lane, 0.0, 0.0]), add(add(eye, [lane, 0.0, 0.0]), ahead), 46.0);
        road.lay(&mut all, &seen, now.small);
        for f in &mut all {
            f.pts = f.pts.map(|p| to.p(p));
            f.obj = f.pts;
        }
        scene.moving.append(&mut all);
    }

    /// The lorry where it's seen from on it: at 0, its nose toward -z, with Walt in it.
    fn lorry_goes(&self, scene: &mut Scene, now: &Now, eye: V3) {
        let t = now.t;
        self.traffic.lorry(&mut scene.moving, &self.shine, &Xf::moved([0.0; 3]), t * 58.0, eye, 5010);
        darken_boxes(&mut scene.moving, &Xf::moved([0.0; 3]), &[([-1.2, 0.7, 0.2], [1.2, 3.3, 13.0])], 0.0, eye);
        let w = walt([0.0; 3], 0.0);
        let turned = 0.06 * (now.step * 2.0).sin();
        let mut q = driving([0.50, 0.98, 1.98], w.scale, turned);
        // He's got the song on.
        q.nod = 0.10 * (-(now.kick * 30.0).floor() / 5.0).exp();
        self.shine.show(&mut scene.moving, &self.helms[1], &Xf::about([0.0; 3], [0.0, 0.0, turned]).then(Xf::about([0.0; 3], [0.5, 0.0, 0.0])).then(Xf::moved([0.50, 1.80, 1.36])), eye, &[], 5010);
        scene.mice.push(Mouse { pose: q, fur: w.fur, detail: Detail::Face, props: vec![Prop::Lids(40)] });
    }

    /// Him on the trailer, firing at what's behind.
    fn on_top(&mut self, s: &mut Stage, camera: &mut Camera, now: &Now) {
        let t = now.t;
        let road = Road { bend: -1.0 / 420.0, along: 1600.0 - FAST * t };
        let shots: Vec<(usize, f32)> = self.shots(now).collect();
        let last = shots.first().map_or(9.0, |s| s.1);
        let recoil = ((-last * 22.0).exp() * 6.0).round() / 6.0;
        let push = t / 2.5;
        let eye = [lerp(0.10, -0.12, push), LID + 0.60 + 0.05 * push, STANDS + lerp(2.05, 1.72, push)];
        let cam = looks(eye, [0.24, LID + 0.72, STANDS - 0.1], 44.0).rolled(0.05 + 0.004 * recoil);
        let mut scene = Scene::default();
        road.sky(s, &cam, &mut scene.moving);
        self.under(&mut scene, &road, &cam, -1.6, now);
        self.lorry_goes(&mut scene, now, eye);
        // Over his head, on a kick: what it says is for whoever's behind.
        let z = Freeway::ahead(now, FAST);
        for z in [STANDS - z, STANDS - z + 4.0 * now.go.beat.clamp(0.2, 2.0) * FAST] {
            self.shine.show(&mut scene.moving, &self.gantries[0], &Xf::about([0.0; 3], [0.0, PI, 0.0]).then(Xf::moved([1.6, 0.0, z])), eye, &[], 5040);
        }
        let dark = 1.0 - span((z - 1.0).abs(), 0.6, 2.4);
        let mut q = planted([0.0, LID + 0.03, STANDS], PI + 0.08);
        q.twist = -0.18;
        q.yaw = 0.12;
        q.nod = 0.05;
        q.bend = 0.10 - 0.05 * recoil;
        let aim = norm([0.62, 0.0 + 0.10 * recoil, 1.0]);
        q.arms[1] = (reach(&q, 1, add([0.36, LID + 0.62 + 0.03 * recoil, STANDS + 0.38], mul(aim, -0.05 * recoil))), [-1.0, -0.7, 0.4]);
        q.arms[0] = ([0.16, -0.27, 0.10], [1.0, 0.0, 0.6]);
        let hand = joints(&q).hands[1].t;
        let gun = held(hand, aim, [0.0, 1.0, 0.0], grip_at_hand(), BIG);
        Freeway::lit_by(&mut scene, &gun, last);
        let fly = [-86.0 + 9.0 * (now.step * 11.0).sin(), 70.0 + 8.0 * (now.step * 7.3).sin(), 88.0];
        self.him(&mut scene, q, fly, Some((aim, Freeway::working(last))), None, eye, Some(LID + 0.03));
        if let Some((i, age)) = shots.first() {
            Freeway::flash(&mut scene, &gun, *age, (self.fired[*i] * 60.0) as u32, 1.0, &cam, &q);
        }
        self.cases(&mut scene, &gun, &shots, [0.0, 0.0, 2.4], LID + 0.03, eye);
        self.film(s, camera, cam, scene, 0.7 * dark);
        s.corners(0.22);
    }

    /// The twins in theirs, from before it.
    fn the_twins(&mut self, s: &mut Stage, camera: &mut Camera, now: &Now) {
        let t = now.t;
        let road = Road { bend: -1.0 / 420.0, along: 1600.0 - FAST * t };
        let k = smooth(t / 2.2);
        let eye = [lerp(0.46, 0.08, k), lerp(1.86, 1.78, k), lerp(-2.42, -1.98, k)];
        let cam = looks(eye, [0.0, lerp(1.13, 1.17, k), 0.0], 44.0).rolled(-0.02);
        let mut scene = Scene::default();
        road.sky(s, &cam, &mut scene.moving);
        self.under(&mut scene, &road, &cam, -1.6, now);
        self.suv_goes(&mut scene, now, eye, t);
        // What he sends them gets as far as their hood.
        for (i, age) in self.shots(now) {
            let who = (self.fired[i] * 60.0) as u32;
            let z = lerp(-1.95, -1.05, chance(who, 7));
            let at = [(chance(who, 6) - 0.5) * 1.15, shoulder(z) + 0.074 - Freeway::sprung(now), z];
            let round = |r: f32, up: f32| (0..8).map(|i| { let (s, c) = (i as f32 / 8.0 * TAU).sin_cos(); add(at, [r * s, up, r * c]) }).collect::<Vec<V3>>();
            for (r, up, c) in [(0.034f32, 0.002f32, [226u8, 244, 232]), (0.020, 0.005, [10, 14, 12])] {
                let p = round(r, up);
                for i in [1usize, 3, 5] {
                    scene.moving.push(quad([p[0], p[i], p[i + 1], p[(i + 2).min(7)]], [0.0, 1.0, 0.0], color(c).unlit()));
                }
            }
            if age < 0.30 {
                for i in 0..26u32 {
                    let c = |n: u32| chance(who.wrapping_mul(31).wrapping_add(i), n) - 0.5;
                    let v = [2.6 * c(8), 1.6 + 1.6 * c(9), 2.0 * c(10) + 0.8];
                    for back in 0..3 {
                        let a = (age - 0.012 * back as f32).max(0.0);
                        let hot = 1.0 - age / 0.30;
                        scene.dots.push(Dot { at: add(add(at, mul(v, a)), [0.0, -4.9 * a * a, 0.0]), r: 0.003 + 0.004 * hot, c: mix_rgb([240, 150, 50], [255, 250, 214], hot) });
                    }
                }
            }
        }
        let z = Freeway::ahead(now, FAST);
        self.shine.show(&mut scene.moving, &self.gantries[0], &Xf::moved([1.6, 0.0, 4.0 * now.go.beat.clamp(0.2, 2.0) * FAST - z - 2.0]), eye, &[], 5040);
        let dark = 1.0 - span((z - 1.0).abs(), 0.6, 2.4);
        for (i, (z, x)) in [(22.0f32, 3.2f32), (30.0, -3.2), (44.0, 0.0), (52.0, 6.4)].into_iter().enumerate() {
            let car = Xf::moved([x, 0.0, z + 2.0 * (t + i as f32).sin()]);
            self.traffic.car(&mut scene.moving, &self.shine, i + 1, &car, t * 60.0, eye, 5011 + i as u16);
            darken_boxes(&mut scene.moving, &car, &[([-0.7, 0.3, -1.7], [0.7, 0.8, 1.7])], 0.0, eye);
        }
        self.film_lit(s, camera, cam, scene, 0.7 * dark, 0.34);
        s.corners(0.22);
    }

    /// Their car at 0, its nose toward -z, with both of them in it: `t` into what they do there.
    fn suv_goes(&self, scene: &mut Scene, now: &Now, eye: V3, t: f32) {
        let sunk = Freeway::sprung(now);
        let x = Xf::moved([0.0; 3]);
        self.suv.show(&mut scene.moving, &self.shine, &x, t * 60.0, sunk, false, false, eye, &scene.near, 5000);
        self.shine.show(&mut scene.moving, &self.panes, &Xf::moved([0.0, -sunk, 0.0]), eye, &[], 5000);
        darken_boxes(&mut scene.moving, &x, &SUV_BOXES, 0.0, eye);
        let turned = 0.10 * (now.step * 1.7).sin();
        self.shine.show(&mut scene.moving, &self.helms[1], &Xf::about([0.0; 3], [0.0, 0.0, turned]).then(Xf::about([0.0; 3], [0.35, 0.0, 0.0])).then(Xf::moved([0.38, 1.08 - sunk, -0.36])), eye, &[], 5000);
        // Together, from side to side, on the snare.
        let side = if (now.go.beats() as i32 / 2) % 2 == 0 { 1.0 } else { -1.0 };
        let lean = 0.10 * side * smooth((now.snap * 30.0).floor() / 4.8).min(1.0);
        let low = (sunk * 100.0).round() / 100.0;
        for (i, sx) in [0.38f32, -0.38].into_iter().enumerate() {
            let mut q = driving([sx, 0.57 - low, 0.10], 0.96, turned);
            q.sway = lean;
            q.tilt = lean * 0.8;
            q.nod = 0.04 + 0.5 * low;
            let mut belted = false;
            if i == 1 {
                q.arms = [([0.08, -0.30, -0.10], [1.0, 0.0, 0.6]), ([-0.08, -0.30, -0.10], [-1.0, 0.0, 0.6])];
                // There's one of them who has thought about it.
                let k = span(now.step, 1.0, 0.7);
                if k > 0.0 {
                    let over = smooth(k);
                    let hand = lerp3([0.10, 0.04, -0.16], [-0.38, -0.24, -0.22], over);
                    q.arms[0] = (hand, [1.0, -0.4, -0.4]);
                    q.grips[0] = Grip::Fist;
                    belted = k > 0.55;
                }
            } else {
                // And the other's noticed.
                q.yaw = -0.55 * smooth(span(now.step, 1.45, 0.25));
            }
            scene.mice.push(twin(q, [0.35 + 0.1 * (now.step * 8.0 + i as f32).sin(), lean * 2.0, 2.0 * low], belted, false, false));
        }
    }

    /// One of them, up through its roof; three bullets, no faster than a man walks; and what a bullet does to him, which is not much.
    fn slowly(&mut self, s: &mut Stage, camera: &mut Camera, now: &Now) {
        let t = now.t;
        let road = Road { bend: -1.0 / 420.0, along: 1600.0 - 1.6 * t };
        // The first of them gets there on a beat.
        let per = now.go.beat.clamp(0.25, 1.1) * now.pace;
        let hit = per * (0.95 / per).round().max(1.0);
        let speed = 1.45;
        let first = 0.18 + speed * (t - hit);
        let k = smooth(span(t, 0.0, hit + 0.1));
        let eye = [lerp(-0.72, -1.20, k), lerp(2.12, 2.16, k), lerp(first.min(0.0) - 0.16, -0.86, k * k)];
        let cam = looks(eye, [0.0, lerp(2.13, 2.12, k), lerp(first.min(0.0) + 0.06, 0.06, k * k)], 44.0).rolled(-0.02);
        let mut scene = Scene::default();
        road.sky(s, &cam, &mut scene.moving);
        self.under(&mut scene, &road, &cam, -1.6, now);
        self.suv.show(&mut scene.moving, &self.shine, &Xf::moved([0.0; 3]), t * 4.0, 0.0, true, false, eye, &[], 5000);
        scene.moving.extend(live::slab([-0.36, ROOF - 0.02, -0.16], [0.36, ROOF + 0.012, 0.44], color([16, 20, 18]).unlit()));
        let mut q = rest([0.0, 1.40, 0.16], 0.0);
        q.bend = 0.04;
        // Whole again, and his cuff wants seeing to.
        let cuff = smooth(span(now.step, hit + 0.62, 0.3));
        cuffs(&mut q, cuff, now.go.beats());
        q.nod = 0.22 * cuff;
        let m = twin(q, [0.24, 0.0, 0.05], false, false, true);
        let gone = smooth(span(t, hit - 0.05, 0.10)) * (1.0 - smooth(span(t, hit + 0.50, 0.22)));
        let mut twice = None;
        if gone > 0.01 {
            if self.gone.is_none() {
                let his = built(&Mouse { props: Vec::new(), ..m.clone() }, Level::Face, true).len();
                self.gone = Some((built(&m, Level::Face, true).to_vec(), his));
            }
            if let Some((faces, his)) = &self.gone {
                ghost(&mut scene.moving, &mut scene.dots, &m, (faces, *his), 0.42 * gone, t * 0.4, [0.0, 0.05, 0.8], eye);
            }
            twice = Some(gone);
        } else {
            scene.mice.push(m);
        }
        let mut rings = Vec::new();
        for (i, (x, y, back)) in [(-0.02f32, 2.16f32, 0.0f32), (0.05, 2.30, 0.42), (-0.10, 1.98, 0.70)].into_iter().enumerate() {
            let z = first - back;
            if z > 1.7 {
                continue;
            }
            let at = [x, y, z];
            let turned = Xf::about([0.0; 3], [0.0, 0.0, t * 9.0 + i as f32]).then(Xf::about([0.0; 3], [0.0, PI, 0.0])).then(Xf::scaled([0.0042; 3])).then(Xf::moved(at));
            self.shine.show(&mut scene.moving, &self.slug, &turned, eye, &[], 5004);
            for n in 0..9 {
                let d = 0.030 + 0.085 * n as f32;
                rings.push((sub(at, [0.0, 0.0, d]), 0.030 + 0.20 * d, (1.0 - n as f32 / 9.0).powf(1.2) * if twice.is_some() && i == 0 { 0.7 } else { 1.0 }));
            }
        }
        self.film_lit(s, camera, cam, scene, 0.0, 0.26);
        if !now.small {
            ripples(s, &cam, [0.0, 0.0, 1.0], &rings);
        }
        s.corners(0.24);
    }

    /// The pistol, so slowly that each of its parts is seen to do what it does; once every other beat.
    fn the_pistol(&mut self, s: &mut Stage, camera: &mut Camera, now: &Now) {
        let t = now.t;
        let per = now.go.beat.clamp(0.36, 1.2) * now.pace;
        let turn = per * if per < 0.42 { 4.0 } else { 2.0 };
        // The first one's half a beat in.
        let since = (t - per * 0.5).rem_euclid(turn);
        let shots = ((t - per * 0.5) / turn).floor();
        let fired = t > per * 0.5;
        let slow = 0.105 / (turn * 0.62);
        let age = if fired { since * slow } else { 9.0 };
        let road = Road { bend: 1.0 / 500.0, along: 40.0 };
        let mut q = planted([0.0; 3], PI);
        q.yaw = 0.10;
        q.nod = 0.04;
        let recoil = if fired { smooth(span(age, 0.004, 0.03)) * (1.0 - smooth(span(age, 0.045, 0.06))) } else { 0.0 };
        let aim = norm([0.10, 0.02 + 0.075 * recoil, 1.0]);
        q.arms[1] = (reach(&q, 1, add([0.17, 0.72 + 0.014 * recoil, 0.42], mul(aim, -0.022 * recoil))), [-1.0, -0.8, 0.2]);
        let hand = joints(&q).hands[1].t;
        let gun = held(hand, aim, [0.0, 1.0, 0.0], grip_at_hand(), BIG);
        let k = t / 2.8;
        let look = gun.p([0.0, 4.0, -142.0]);
        let eye = add(look, [lerp(0.58, 0.46, k), lerp(0.10, 0.16, k), lerp(0.20, 0.06, k)]);
        let cam = looks(eye, look, 44.0).rolled(0.03);
        let mut scene = Scene::default();
        road.sky(s, &cam, &mut scene.moving);
        road.lay(&mut scene.moving, &cam, now.small);
        // Its flash is over sooner than the rest of it is slow.
        let burnt = if fired { since * 0.055 / 0.15 } else { 9.0 };
        Freeway::lit_by(&mut scene, &gun, burnt);
        let working = if fired { Freeway::working(age) } else { Worked { pull: smooth(span(t, per * 0.12, per * 0.36)), auto: 1.0, ..Worked::default() } };
        // The trigger's pulled again before it goes.
        let next = smooth(span(since, turn * 0.80, turn * 0.2));
        let working = Worked { pull: working.pull.max(if fired { next } else { 0.0 }), ..working };
        self.him(&mut scene, q, [40.0 + 14.0 * (now.step * 1.6).sin(), 60.0, 62.0], Some((aim, working)), None, eye, Some(0.0));
        if fired {
            Freeway::flash(&mut scene, &gun, burnt, 700 + shots as u32, 0.72, &cam, &q);
            // This one's case, and the ones before it.
            let born = gun.p(PORT);
            let left = norm(gun.v([-1.0, 0.0, 0.0]));
            for n in 0..2 {
                let a = (since + turn * n as f32) * 0.16 - 0.024 * 0.16 / slow.max(0.01);
                if a <= 0.0 || (n == 1 && shots < 1.0) {
                    continue;
                }
                let who = 900 + shots as u32 - n;
                let v = add(add(mul(left, 0.62), [0.0, 1.15, 0.0]), [0.0, 0.0, -0.22 - 0.2 * chance(who, 3)]);
                let at = add(add(born, mul(v, a)), [0.0, -4.9 * a * a, 0.0]);
                let spin = Xf::about([0.0; 3], [a * 13.0, 0.25 + a * 7.0, a * 3.0]);
                self.shine.show(&mut scene.moving, &self.guns[0].case, &spin.then(Xf::scaled([BIG; 3])).then(Xf::moved(at)), eye, &scene.near, 5004);
            }
        }
        self.film_lit(s, camera, cam, scene, 0.0, 0.18);
        s.corners(0.24);
    }

    /// Him in the road, his back to us and the long blade low, and what comes down it at him. He doesn't move. It does.
    fn the_blade(&mut self, s: &mut Stage, camera: &mut Camera, now: &Now) -> f32 {
        // On the beat: when it gets to him, and when it leaves the ground. With no beat to go by it all has to be there still, and hangs longer.
        let t = now.t / now.pace;
        let calm = (1.0 - now.pace) / 0.45;
        let per = now.go.beat.clamp(0.25, 1.3);
        let on = |v: f32| per * (v / per).round().max(1.0);
        let (there, over) = (on(lerp(2.0, 1.7, calm)), on(lerp(3.5, 2.9, calm)));
        if t < there {
            self.waits(s, camera, now, t / there);
            return 0.0;
        }
        if t < over {
            self.along_it(s, camera, now, t - there, over - there);
            return 0.0;
        }
        let k = (t - over) / lerp(2.7, 3.5, calm);
        self.over_him(s, camera, now, k, t, 0.0);
        smooth(k / 0.08)
    }

    /// Him as he stands there: his coat flying, and how far the blade's come up behind what it's done.
    fn stands(&mut self, scene: &mut Scene, t: f32, done: f32, eye: V3) -> Xf {
        let mut q = planted([-0.15, 0.0, 0.0], PI);
        q.arms[1] = (lerp3([-0.17, -0.26, -0.06], [-0.27, -0.02, 0.05], done), [-1.0, 0.2, 0.6]);
        q.nod = 0.06;
        let aim = lerp3([0.62, -0.30, 0.50], [0.86, 0.34, -0.24], done);
        let fly = [58.0 + 22.0 * (t * 3.1).sin() + 8.0 * (t * 7.7).sin(), 72.0 + 10.0 * (t * 4.3).cos(), 52.0];
        self.him(scene, q, fly, None, Some(aim), eye, Some(0.0))
    }

    /// It comes, `k` of the way.
    fn waits(&mut self, s: &mut Stage, camera: &mut Camera, now: &Now, k: f32) {
        let t = now.t;
        let road = Road { bend: 1.0 / 420.0, along: 12.0 };
        let push = smooth(k);
        let eye = [lerp(0.70, 0.60, push), lerp(0.42, 0.36, push), lerp(-2.45, -2.15, push)];
        let cam = looks(eye, [0.16, 0.98, 2.0], 46.0).rolled(-0.03);
        let mut scene = Scene::default();
        road.sky(s, &cam, &mut scene.moving);
        road.lay(&mut scene.moving, &cam, now.small);
        self.shine.show(&mut scene.moving, &self.gantries[1], &road.space(64.0, 0.0, 0.0), eye, &[], 5040);
        let blade = self.stands(&mut scene, now.step, 0.0, eye);
        let z = lerp(88.0, 5.5, k.powf(1.15));
        let x = road.space(z, 1.12, 0.0);
        self.suv.show(&mut scene.moving, &self.shine, &x, t * 60.0, Freeway::sprung(now), true, false, eye, &[], 5000);
        darken_boxes(&mut scene.moving, &x, &SUV_BOXES, 0.0, eye);
        self.film(s, camera, cam, scene, 0.0);
        // Down its edge, on the snare.
        let run = now.snap / 0.34;
        if run < 1.0 && !now.small && let Some((p, _)) = live::onto(&cam, s, blade.p([0.0, 0.02, -0.16 - 0.80 * run])) {
            s.glint(p, 46.0 * hop(run), 4, 0.5, [0.85, 1.0, 0.88]);
            s.develop();
        }
        s.corners(0.24);
    }

    /// The blade along the side of it, `t` into that of `long`: from low down beside him.
    fn along_it(&mut self, s: &mut Stage, camera: &mut Camera, now: &Now, t: f32, long: f32) {
        let k = (t / long).clamp(0.0, 1.0);
        let road = Road { bend: 1.0 / 420.0, along: 12.0 };
        let eye = [lerp(0.20, 0.34, k), lerp(0.66, 0.74, k), lerp(-1.55, -1.30, k)];
        let cam = looks(eye, [lerp(0.66, 0.74, k), lerp(0.86, 0.90, k), 0.9], 58.0).rolled(-0.06);
        let mut scene = Scene::default();
        road.sky(s, &cam, &mut scene.moving);
        road.lay(&mut scene.moving, &cam, now.small);
        // Where the point of it is: that's what goes along the car, not the other way about.
        let mut q = planted([-0.15, 0.0, 0.0], PI);
        q.arms[1] = ([-0.24, 0.02, -0.16], [-1.0, 0.2, 0.6]);
        q.nod = 0.06;
        let aim = norm([0.74, 0.34 + 0.015 * (t * 60.0).sin(), 0.58]);
        let hand = joints(&q).hands[1].t;
        let tip = add(hand, mul(aim, 0.90));
        let x0 = tip[0] + 0.93;
        let z = lerp(tip[2] - NOSE + 0.1, tip[2] - TAIL + 0.35, k);
        let cut = tip[2] - z;
        let x = Xf::about([0.0; 3], [0.0, 0.0, -0.05 * k]).then(Xf::moved([x0, 0.02 * k, z]));
        // The sparks light what's near.
        let flick = 0.7 + 0.3 * chance((now.go.clock() * 24.0) as u32, 5);
        scene.near.push(Near { at: add(tip, [-0.10, 0.05, -0.12]), rgb: [1.3 * flick, 1.0 * flick, 0.55 * flick], half: 0.30 });
        scene.lamps.push(lamp(add(tip, [0.0, 0.1, 0.1]), [-0.2, 0.7, 0.0], [255, 214, 130], 0.9 * flick, 80.0, 2.5));
        let near = std::mem::take(&mut scene.near);
        self.suv.show(&mut scene.moving, &self.shine, &x, t * 14.0, 0.0, true, false, eye, &near, 5000);
        scene.near = near;
        self.shine.show(&mut scene.moving, &Suv::gash(cut), &x, eye, &scene.near, 5000);
        darken_boxes(&mut scene.moving, &x, &SUV_BOXES, 0.0, eye);
        let fly = [88.0 + 7.0 * (now.step * 9.0).sin(), 84.0, 60.0];
        self.him(&mut scene, q, fly, None, Some(aim), eye, Some(0.0));
        sparks(&mut scene, tip, [-0.55, 0.75, -2.6], now.go.clock(), 150, 1.0);
        self.film(s, camera, cam, scene, 0.0);
        if let Some((p, _)) = live::onto(&cam, s, tip) && !now.small {
            s.glow.spot(p, 60.0, [0.55 * flick, 0.42 * flick, 0.20 * flick]);
            s.glint(p, 70.0 * flick, 4, 0.4 + flick, [1.0, 0.86, 0.55]);
            s.develop();
        }
        s.corners(0.24);
    }

    /// Where it is, `k` of the way over him: off the ground, up, over on its back, and on past us.
    fn flight(k: f32) -> Xf {
        let k = k.clamp(0.0, 1.15);
        // Its middle, by how far it has got; it hangs longest where it is highest.
        let run = if k < 0.5 { 0.5 * out(k * 2.0) } else { 0.5 + 0.5 * smooth((k - 0.5) * 2.0) * (k - 0.5) * 2.0 };
        let (a, b, c) = ([1.15, 0.95, 5.4], [0.12, 2.74, 2.35], [-0.55, 3.25, -3.6]);
        let way = |a: V3, b: V3, k: f32| lerp3(a, b, k);
        let at = if run < 0.5 { way(a, b, run * 2.0) } else { way(b, c, run * 2.0 - 1.0) };
        let mid = [0.0, 0.92, 0.0];
        // Over about its own length, round as it goes, and its nose down a little.
        let roll = lerp(0.15, 2.0 * PI * 0.98, 0.10 * k + 0.90 * run);
        let (yaw, dip) = (lerp(0.05, 2.05, run), 0.24 * (run * PI).sin());
        Xf::about(mid, [0.0, 0.0, roll]).then(Xf::about(mid, [dip, 0.0, 0.0])).then(Xf::about(mid, [0.0, yaw, 0.0])).then(Xf::moved(sub(at, mid)))
    }

    /// And over: `round` is how far the camera's gone round it, from behind him.
    fn over_him(&mut self, s: &mut Stage, camera: &mut Camera, now: &Now, k: f32, t: f32, round: f32) {
        let road = Road { bend: 1.0 / 420.0, along: 12.0 };
        let mid = [0.10, 1.35, 0.6];
        let from = [lerp(0.46, 0.34, k), lerp(0.24, 0.20, k), -1.72];
        let d = sub(from, mid);
        let (sn, c) = round.sin_cos();
        let out_ = 1.0 + 0.55 * smooth(round * 1.4);
        let eye = [mid[0] + (d[0] * c + d[2] * sn) * out_, lerp(from[1], 0.85, (round * 0.5).sin().abs()), mid[2] + (d[2] * c - d[0] * sn) * out_];
        let cam = looks(eye, [mid[0], 1.30, mid[2]], 62.0).rolled(-0.03 + 0.05 * round.sin());
        let mut scene = Scene::default();
        road.sky(s, &cam, &mut scene.moving);
        road.lay(&mut scene.moving, &cam, now.small);
        self.shine.show(&mut scene.moving, &self.gantries[1], &road.space(26.0, 0.0, 0.0), eye, &[], 5040);
        let x = Freeway::flight(k);
        self.suv.show(&mut scene.moving, &self.shine, &x, t * 9.0, 0.0, false, true, eye, &[], 5000);
        darken_boxes(&mut scene.moving, &x, &SUV_BOXES, 0.0, eye);
        self.aboard(&mut scene, &x, eye);
        self.stands(&mut scene, if round == 0.0 { now.step } else { t }, smooth(k / 0.25), eye);
        if round != 0.0 && !now.small {
            self.finely(&mut scene, 0, eye);
        }
        // What's come off it, and what he'd fired before that.
        for i in 0..70u32 {
            let c = |n: u32| chance(i, 200 + n);
            let from = x.p([-0.95, 0.985, lerp(NOSE, TAIL, c(0))]);
            let away = [(c(1) - 0.6) * 1.6, 0.3 - 1.3 * k + (c(2) - 0.3) * 1.2, (c(3) - 0.5) * 1.6];
            let at = add(from, mul(away, 0.25 + k));
            if at[1] > 0.02 {
                scene.dots.push(Dot { at, r: 0.006 + 0.007 * c(4), c: if i % 3 == 0 { [255, 226, 150] } else { [226, 248, 236] } });
            }
        }
        for i in 0..16u32 {
            let c = |n: u32| chance(i, 230 + n);
            let at = [-1.1 + 2.3 * c(0), 0.35 + 1.5 * c(1) + 0.25 * k - 0.5 * k * k, -0.9 + 2.0 * c(2)];
            let spin = Xf::about([0.0; 3], [c(3) * 6.0 + k * 5.0, c(4) * 6.0 + k * 3.0, c(5) * 6.0]);
            self.shine.show(&mut scene.moving, &self.guns[1].case, &spin.then(Xf::scaled([BIG * 1.25; 3])).then(Xf::moved(at)), eye, &[], 5004);
        }
        if round != 0.0 {
            // Who was behind it, as they were: she with her sticks up. And Dennis, who hasn't stopped, as he was hardly going.
            self.dot_goes(&mut scene, &Xf::about([0.0; 3], [0.0, 0.5, 0.0]).then(Xf::moved([2.0, 0.0, -1.7])), 0.5, 0.06, 0.0, true, eye);
            let car = Xf::moved([2.7, 0.0, 3.4 - 0.95 * now.t]);
            self.dennis_goes(&mut scene, &car, 0.0, now.t * 4.0, (now.t * 1.5).fract() < 0.5, eye);
            if !now.small {
                self.finely(&mut scene, 1, eye);
            }
            darken_boxes(&mut scene.moving, &car, &[([-0.5, 0.3, -1.0], [0.5, 0.7, 1.0])], 0.0, eye);
        }
        // It keeps the Sun off him as it goes.
        let over = (1.0 - ((k - 0.52) / 0.20).abs()).clamp(0.0, 1.0);
        self.film(s, camera, cam, scene, 0.75 * smooth(over));
        s.corners(0.24);
    }

    /// The two of them in it, whichever way up it is.
    fn aboard(&mut self, scene: &mut Scene, x: &Xf, eye: V3) {
        if self.riders.is_empty() {
            for (i, sx) in [0.38f32, -0.38].into_iter().enumerate() {
                let mut q = driving([sx, 0.52, 0.10], 0.98, 0.3);
                if i == 1 {
                    q.arms = [([0.03, 0.12, -0.30], [1.0, 0.0, 0.0]), ([-0.03, 0.12, -0.30], [-1.0, 0.0, 0.0])];
                    q.grips = [Grip::Open; 2];
                }
                q.jaw = 0.0;
                self.riders.extend(built(&twin(q, [0.0, 0.2, 0.0], i == 1, true, false), if self.small { Level::Low } else { Level::Hero }, true).iter().copied());
            }
        }
        carried(&mut scene.moving, &self.riders, x, eye, 5050);
    }

    /// The big car, lying on its roof, for whoever comes along: `yaw` round, there, and how it's rocking.
    fn on_its_back(at: V3, yaw: f32, rock: f32) -> Xf {
        Xf::about([0.0, ROOF / 2.0, 0.0], [0.0, 0.0, PI + rock]).then(Xf::about([0.0; 3], [0.0, yaw, 0.0])).then(Xf::moved(add(at, [0.0, 0.012 + 0.5 * rock.abs(), 0.0])))
    }

    /// The two of them in it, afterward: one of them on what's now the floor, and one of them not.
    fn belted(&mut self, s: &mut Stage, camera: &mut Camera, now: &Now) {
        // Without a beat it's slower, but not by so much that it isn't over in time.
        let now = &Now { t: now.t / now.pace * now.pace.max(0.8), step: now.step / now.pace * now.pace.max(0.8), ..*now };
        let t = now.step;
        let road = Road { bend: 1.0 / 420.0, along: 25.0 };
        let eye = [lerp(0.16, 0.06, t / 2.0), 0.46, lerp(-3.05, -2.75, t / 2.0)];
        let cam = looks(eye, [0.0, 0.40, 0.0], 33.0).rolled(0.02);
        let mut scene = Scene::default();
        road.sky(s, &cam, &mut scene.moving);
        self.under(&mut scene, &road, &cam, -1.6, now);
        let rock = 0.035 * rung(t, 1.7, 3.0);
        let x = Freeway::on_its_back([0.0; 3], 0.0, rock);
        self.suv.show(&mut scene.moving, &self.shine, &x, t * 5.0 * (1.0 - t / 3.0).max(0.0), 0.0, false, true, eye, &[], 5000);
        self.shine.show(&mut scene.moving, &self.panes, &x, eye, &[], 5000);
        // A look, from one to the other, on the snare; and one back.
        let look = smooth(span(t, 0.62, 0.16)) * (1.0 - smooth(span(t, 1.30, 0.16)));
        let back = smooth(span(t, 0.86, 0.16)) * (1.0 - smooth(span(t, 1.30, 0.16)));
        let tidy = 1.0 - smooth(span(t, 0.50, 0.2)) + smooth(span(t, 1.40, 0.2));
        let mut q = driving([-0.38, 0.62, 0.04], 0.96, 0.0);
        q.arms = [([0.07, -0.33, -0.05], [1.0, 0.0, 0.6]), ([-0.07, -0.33, -0.05], [-1.0, 0.0, 0.6])];
        cuffs(&mut q, 0.35 + 0.65 * tidy.min(1.0), now.go.beats());
        // (He's the other way up, so it's the other way round.)
        q.yaw = -0.75 * back;
        let m = twin(q, [0.0, 0.05 * (t * 3.0).sin(), 0.0], true, true, false);
        carried(&mut scene.moving, &built(&m, if self.small { Level::Mid } else { Level::Face }, true), &x, eye, 5050);
        let mut q = rest([-0.38, -0.22, 0.06], 0.0);
        q.scale = 0.96;
        q.legs = [Leg { swing: 1.4, splay: 0.3, knee: 0.2, tap: 0.0 }; 2];
        cuffs(&mut q, 0.35 + 0.65 * tidy.min(1.0), now.go.beats());
        q.yaw = -0.75 * look;
        q.tilt = 0.06;
        scene.mice.push(twin(q, [0.0, 0.1, 0.05], false, false, false));
        // What's still coming down.
        for i in 0..60u32 {
            let c = |n: u32| chance(i, 300 + n);
            let y = 1.2 - (t * (0.25 + 0.3 * c(0)) + 1.2 * c(1)) % 1.2;
            scene.dots.push(Dot { at: [-1.1 + 2.2 * c(2) + 0.05 * (t * 2.0 + 9.0 * c(3)).sin(), y, -1.6 + 1.6 * c(4)], r: 0.003 + 0.003 * c(5), c: [232, 246, 232] });
        }
        self.film_lit(s, camera, cam, scene, 0.35, 0.42);
        s.corners(0.24);
    }

    /// Him, from in front: what he's done is behind him, and he doesn't look. And somebody's only now got here.
    fn after(&mut self, s: &mut Stage, camera: &mut Camera, now: &Now) {
        // Without a beat it's slower, but not by so much that it isn't over in time.
        let now = &Now { t: now.t / now.pace * now.pace.max(0.8), step: now.step / now.pace * now.pace.max(0.8), ..*now };
        let t = now.t;
        let road = Road { bend: 1.0 / 420.0, along: 12.0 };
        let k = smooth(t / 2.6);
        let eye = [lerp(0.34, 0.24, k), lerp(0.60, 0.66, k), lerp(2.35, 2.05, k)];
        let cam = looks(eye, [-0.14, 0.82, 0.0], 45.0).rolled(0.02);
        let mut scene = Scene::default();
        road.sky(s, &cam, &mut scene.moving);
        road.lay(&mut scene.moving, &cam, now.small);
        let mut q = planted([-0.08, 0.0, 0.0], PI);
        q.arms[1] = ([-0.05, -0.10, -0.25], [-1.0, -0.7, 0.3]);
        // Then he puts his glasses straight.
        let up = smooth(span(now.step, 0.7, 0.35)) * (1.0 - smooth(span(now.step, 1.55, 0.4)));
        q.arms[0] = (lerp3([0.12, -0.30, -0.02], [-0.10, 0.25, -0.26], up), lerp3([1.0, 0.0, 0.6], [1.0, -0.4, 0.0], up));
        if up > 0.4 {
            q.grips[0] = Grip::Point;
        }
        q.nod = 0.03 + 0.10 * up;
        let fly = [lerp(66.0, 14.0, smooth(now.step / 1.8)) + 5.0 * (now.step * 3.4).sin(), 60.0, 58.0];
        self.him(&mut scene, q, fly, None, Some(norm([0.30, 0.80, -0.62])), eye, Some(0.0));
        let wreck = Freeway::on_its_back([1.5, 0.0, -6.0], 0.95, 0.02 * rung(t, 1.5, 2.0));
        // Its wheels run down, and stay as they are.
        let run = t.min(3.5);
        self.suv.show(&mut scene.moving, &self.shine, &wreck, 2.0 * run * (1.0 - run / 7.0), 0.0, true, true, eye, &[], 5000);
        darken_boxes(&mut scene.moving, &wreck, &SUV_BOXES, 0.0, eye);
        // One of its hubcaps, on its own since then: along, round, and down.
        let roll = span(t, 0.0, 1.35);
        let ring = (t - 1.35).max(0.0);
        let r = 0.19;
        let lean = if ring > 0.0 { lerp(1.25, 0.03, out(ring / 1.1)) } else { 1.40 };
        let spin = if ring > 0.0 { 14.0 * ring + 16.0 * ring * ring } else { 0.0 };
        let at = lerp3([1.3, 0.0, -4.6], [0.60, 0.0, -0.30], roll);
        let cap = Xf::about([0.0; 3], [0.0, 0.0, roll * 4.6 / r]).then(Xf::about([0.0; 3], [PI / 2.0 - lean, 0.0, 0.0])).then(Xf::about([0.0; 3], [0.0, 1.45 + spin, 0.0])).then(Xf::moved(add(at, [0.0, r * lean.sin() + 0.02, 0.0])));
        if ring < 1.1 || self.small {
            self.shine.show(&mut scene.moving, &self.cap, &cap, eye, &[], 5060);
        } else {
            self.shine.show(&mut scene.moving, &self.cap, &Xf::about([0.0; 3], [PI / 2.0, 0.0, 0.0]).then(Xf::moved(add(at, [0.0, 0.03, 0.0]))), eye, &[], 5060);
        }
        let z = 1.55 - 1.15 * t;
        let car = Xf::about([0.0; 3], [0.0, 0.10 * smooth(span(t, 1.2, 1.4)), 0.0]).then(Xf::moved([-1.72 - 0.10 * smooth(span(t, 1.2, 1.4)), 0.0, z]));
        self.dennis_goes(&mut scene, &car, 0.10 * smooth(span(t, 1.2, 1.4)), t * 5.0, (now.go.clock() * 1.5).fract() < 0.5, eye);
        if !now.small {
            self.finely(&mut scene, 0, eye);
        }
        darken_boxes(&mut scene.moving, &car, &[([-0.5, 0.3, -1.0], [0.5, 0.7, 1.0])], 0.0, eye);
        self.film_lit(s, camera, cam, scene, 0.0, 0.2);
        s.corners(0.24);
    }

    /// The song's stopped, so it all has: it hangs over him, and only we go round it; and somebody who was going so slowly that he hasn't noticed.
    fn hangs(&mut self, s: &mut Stage, camera: &mut Camera, now: &Now) {
        let t = now.t;
        self.over_him(s, camera, now, 0.50, 3.0, 0.02 + 0.38 * t);
    }

}

/// `k` of the way to seeing to a cuff: one paw at the other's wrist, and a tug, on the beat.
fn cuffs(q: &mut Squeak, k: f32, beats: f32) {
    let tug = 0.018 * hop((beats.fract() * 12.0).floor() / 12.0);
    let (l, r) = (q.arms[0], q.arms[1]);
    q.arms[0] = (lerp3(l.0, [-0.17 + tug, -0.09, -0.30], k), lerp3(l.1, [1.0, -0.5, 0.0], k));
    q.arms[1] = (lerp3(r.0, [0.17, -0.10, -0.26], k), lerp3(r.1, [-1.0, -0.6, 0.0], k));
    if k > 0.4 {
        q.grips = [Grip::Fist, Grip::Fist];
    }
}

/// `faces`, made once, put by `x`, in the light there is that way up.
fn carried(out: &mut Mesh, faces: &[Face], x: &Xf, eye: V3, id: u16) {
    for f in faces {
        let p = f.pts.map(|p| x.p(p));
        let n = x.v(f.n);
        if dot(n, sub(p[0], eye)) >= 0.0 {
            continue;
        }
        let l = (daylight(n) * 1.18 + 0.08).min(1.15);
        let mat = color([0usize, 1, 2].map(|i| (f32::from(f.mat.color[i]) * l * [0.95, 1.03, 0.94][i]).min(255.0) as u8)).unlit();
        out.push(Face { pts: p, n, mat, obj: p, id });
    }
}

/// Sparks from `at`, thrown `way`: `many` of them, `k` as bright.
fn sparks(scene: &mut Scene, at: V3, way: V3, t: f32, many: u32, k: f32) {
    for i in 0..many {
        let life = 0.16 + 0.34 * chance(i, 61);
        let on = t / life + chance(i, 62);
        let (n, age) = (on.floor() as u32, on.fract() * life);
        let c = |v: u32| chance(i.wrapping_mul(131).wrapping_add(n.wrapping_mul(17)), v) - 0.5;
        let v = add(way, [2.6 * c(63), 2.6 * c(64), 2.4 * c(65)]);
        // A streak: three points along where it's been.
        for back in 0..3 {
            let a = (age - 0.010 * back as f32).max(0.0);
            let p = add(add(at, mul(v, a)), [0.0, -4.9 * a * a, 0.0]);
            if p[1] > 0.01 {
                let hot = (1.0 - age / life) * k;
                scene.dots.push(Dot { at: p, r: 0.0045 + 0.005 * hot, c: mix_rgb([240, 140, 40], [255, 250, 214], hot) });
            }
        }
    }
}

/// Rings in the air, each round `way`, where it is, how wide and how strong: the picture's bent where they are, as it is by hot glass.
fn ripples(s: &mut Stage, cam: &Cam, way: V3, rings: &[(V3, f32, f32)]) {
    let (w, h, scale) = (s.w, s.h, s.k);
    let across = norm(cross(way, [0.0, 1.0, 0.0]));
    let up = cross(across, way);
    // How much it's an edge and how much what's inside one, by how far out from its middle: from FROM out to FAR, in hundredths.
    const FROM: f32 = 0.52;
    const FAR: f32 = 1.24;
    let made: [(f32, f32); 73] = std::array::from_fn(|i| {
        let far = FROM + i as f32 / 100.0;
        ((-((far - 1.0) / 0.085).powi(2)).exp(), (-((far - 0.80) / 0.12).powi(2)).exp())
    });
    let mut was: Vec<u8> = Vec::new();
    for (at, r, k) in rings {
        let on = |p: V3| live::onto(cam, s, p).map(|(p, _)| (p.0 * scale, p.1 * scale));
        let (Some(o), Some(a), Some(b)) = (on(*at), on(add(*at, mul(across, *r))), on(add(*at, mul(up, *r)))) else { continue };
        let (ax, ay, bx, by) = (a.0 - o.0, a.1 - o.1, b.0 - o.0, b.1 - o.1);
        let det = ax * by - ay * bx;
        // Edge on, it's a line; and one that's all of the picture's nobody's to see.
        let big = ax.hypot(ay).max(bx.hypot(by));
        if *k < 0.10 || det.abs() < big * 0.8 || !(2.0..300.0).contains(&big) {
            continue;
        }
        let reach = (ax.abs() + bx.abs()) * 1.35;
        let tall = (ay.abs() + by.abs()) * 1.35;
        let clip = |v: f32, most: usize| v.clamp(0.0, most as f32) as usize;
        let (x0, x1, y0, y1) = (clip(o.0 - reach, w), clip(o.0 + reach + 1.0, w), clip(o.1 - tall, h), clip(o.1 + tall + 1.0, h));
        if x0 >= x1 || y0 >= y1 {
            continue;
        }
        // What's there now, of as much of it as there's a ring on, and a little more.
        const MORE: usize = 12;
        let (l, r, top, low) = (x0.saturating_sub(MORE), (x1 + MORE).min(w), y0.saturating_sub(MORE), (y1 + MORE).min(h));
        was.clear();
        for row in s.pixels().chunks_exact(w * 4).take(low).skip(top) {
            was.extend_from_slice(&row[l * 4..r * 4]);
        }
        let across = r - l;
        let px = s.pixels_mut();
        for y in y0..y1 {
            let dy = y as f32 + 0.5 - o.1;
            for x in x0..x1 {
                let dx = x as f32 + 0.5 - o.0;
                let (u, v) = ((dx * by - dy * bx) / det, (dy * ax - dx * ay) / det);
                let far = u * u + v * v;
                if !(FROM * FROM..FAR * FAR).contains(&far) {
                    continue;
                }
                let far = far.sqrt();
                let (edge, inner) = made[(((far - FROM) * 100.0) as usize).min(made.len() - 1)];
                let bent = (edge - 0.7 * inner) * k * 9.0;
                let long = (dx * dx + dy * dy).sqrt().max(0.5);
                let (sx, sy) = ((x as f32 - dx / long * bent).round().clamp(l as f32, r as f32 - 1.0) as usize - l, (y as f32 - dy / long * bent).round().clamp(top as f32, low as f32 - 1.0) as usize - top);
                // Lit along its upper edge, and dark along its lower.
                let light = k * (34.0 * edge * (0.55 - 0.9 * v / far.max(0.1)) - 14.0 * inner);
                for c in 0..3 {
                    px[(y * w + x) * 4 + c] = (f32::from(was[(sy * across + sx) * 4 + c]) + light).clamp(0.0, 255.0) as u8;
                }
            }
        }
    }
}

fn lerp3(a: V3, b: V3, k: f32) -> V3 {
    std::array::from_fn(|i| lerp(a[i], b[i], k))
}
