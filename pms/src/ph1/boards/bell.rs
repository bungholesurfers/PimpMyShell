//! THIS BELL IS RINGING: a school's science film. An alarm clock rings in a bell jar while a gloved hand pumps the air out.
//!
//! Its rules: everything in it was stood on a bench and photographed, twenty-four times a second, on film that's been through a lot of
//! projectors. The words are plaster letters pinned to the wall, and the name's in brass on the jar's block. Only the sound is drawn, in
//! cream ink on top, and it shakes all there is as far as it gets; when it's gone, only the clock shakes. Nothing's cut but once, with tape.
//!
//! The things are solid, and lit once for each of the two places the camera stands, a few at a time, beginning while there's only light on
//! the roll. A picture is those moved about, printed when the film gets to it and shown again until the next.

use std::f32::consts::{PI, TAU};
use std::ops::Range;
use std::rc::Rc;

use super::super::live::Camera;
use super::super::look::{WIDE, logo, pulled, wrapped};
use super::super::show::{Board, Today};
use crate::feed::fonts::{Cast, Cut, NORMAL};
use crate::feed::motion::ease::{chance, lerp, out, rung, smooth};
use crate::feed::motion::ink::{Eye, Path, V3, put, unit};
use crate::feed::motion::letters::{Letter, Set, Word, word};
use crate::feed::motion::relief::{Finish, Relief};
use crate::feed::motion::sheet::{Sheet, cloud};
use crate::feed::motion::{How, Paint, Stage, faint};
use crate::feed::pic::{Rect, Rgb, mix};
use crate::feed::safe;
use crate::feed::shape::{Map, P};
use crate::lang::ph1 as t;

const WALL: Rgb = [125, 154, 134];
const BENCH: Rgb = [138, 90, 53];
const CREAM: Rgb = [241, 227, 189];
const RED: Rgb = [200, 69, 47];
const INK: Rgb = [30, 24, 22];

static GOTHIC: Cast = Cast { role: "the bell jar film's letters", cuts: &[Cut::new("Franklin Gothic", 400, NORMAL), Cut::new("Franklin Gothic Medium", 400, NORMAL), Cut::new("Arial", 700, NORMAL)], track: 0.0 };

static PLAIN: Cast = Cast { role: "the bell jar film's label", cuts: &[Cut::new("Franklin Gothic", 400, NORMAL), Cut::new("Franklin Gothic Medium", 400, NORMAL), Cut::new("Arial", 400, NORMAL)], track: 0.0 };

/// Film's pictures a second.
const RATE: f32 = 24.0;

// --- Places ----------------------------------------------------------------------------------------------------------------------------------

fn add(a: V3, b: V3) -> V3 {
    std::array::from_fn(|i| a[i] + b[i])
}

fn sub(a: V3, b: V3) -> V3 {
    std::array::from_fn(|i| a[i] - b[i])
}

fn by(a: V3, k: f32) -> V3 {
    a.map(|v| v * k)
}

fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// The camera: right, up and towards us are how things are placed, a unit is a pixel where it's pointed, and the bench's top is at no height.
#[derive(Clone, Copy)]
struct Shot {
    from: V3,
    up: V3,
    ahead: V3,
    zoom: f32,
    middle: P,
}

impl Shot {
    fn new(to: V3, close: f32, middle: P) -> Shot {
        let (s, c) = 0.16f32.sin_cos();
        let ahead = [0.0, -s, -c];
        let far = 1500.0;
        Shot { from: sub(to, by(ahead, far)), up: [0.0, c, -s], ahead, zoom: far * close, middle }
    }

    /// Where a place is in the picture, and how near it is.
    fn sees(&self, p: V3) -> [f32; 3] {
        let d = sub(p, self.from);
        let near = 1.0 / dot(d, self.ahead).max(1.0);
        [self.middle.0 + d[0] * self.zoom * near, self.middle.1 - dot(d, self.up) * self.zoom * near, near]
    }

    fn at(&self, p: V3) -> P {
        let [x, y, _] = self.sees(p);
        (x, y)
    }

    fn ray(&self, x: f32, y: f32) -> V3 {
        let (r, u) = (x - self.middle.0, self.middle.1 - y);
        [r, self.ahead[1] * self.zoom + self.up[1] * u, self.ahead[2] * self.zoom + self.up[2] * u]
    }
}

/// How something stands: where its own middle is, and its own right, up and towards us.
#[derive(Clone, Copy)]
struct Pose {
    at: V3,
    axes: [V3; 3],
}

impl Pose {
    const fn at(at: V3) -> Pose {
        Pose { at, axes: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]] }
    }

    /// Turned about its up, then leant over to its side.
    fn turned(at: V3, yaw: f32, roll: f32) -> Pose {
        let ((s, c), (rs, rc)) = (yaw.sin_cos(), roll.sin_cos());
        let turn = |[x, y, z]: V3| {
            let (x, z) = (x * c + z * s, z * c - x * s);
            [x * rc - y * rs, x * rs + y * rc, z]
        };
        Pose { at, axes: [turn([1.0, 0.0, 0.0]), turn([0.0, 1.0, 0.0]), turn([0.0, 0.0, 1.0])] }
    }

    fn way(&self, d: V3) -> V3 {
        std::array::from_fn(|i| self.axes[0][i] * d[0] + self.axes[1][i] * d[1] + self.axes[2][i] * d[2])
    }

    fn place(&self, p: V3) -> V3 {
        add(self.at, self.way(p))
    }

    /// Something on it: its foot at `at`, its up along `up`.
    fn on(&self, at: V3, up: V3) -> Pose {
        let up = unit(up);
        let side = if up[2].abs() > 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 0.0, 1.0] };
        let right = unit(cross(up, side));
        let near = cross(right, up);
        Pose { at: self.place(at), axes: [self.way(right), self.way(up), self.way(near)] }
    }
}

// --- Light -----------------------------------------------------------------------------------------------------------------------------------

/// One lamp on a stand, up and to the left behind the camera, and what it's pointed at.
const LAMP: V3 = [-520.0, 520.0, 860.0];
const POOL: V3 = [60.0, 150.0, -60.0];

fn color(c: Rgb) -> V3 {
    c.map(|v| (f32::from(v) / 255.0).powi(2))
}

/// Light, as film has it: straight to begin with, and then ever less for more; and printed hard, its darks darker and its lights lighter.
fn film(c: V3) -> V3 {
    c.map(|v| if v < 0.68 { v.max(0.0) } else { 0.68 + 0.32 * (1.0 - (-(v - 0.68) / 0.32).exp()) }.sqrt()).map(|v| lerp(v, smooth(v), 0.42))
}

/// How much of the lamp's light gets to `at`, if nothing's in the way.
fn lamp(at: V3) -> f32 {
    let axis = unit(sub(POOL, LAMP));
    let d = sub(at, LAMP);
    let along = dot(d, axis);
    let off = dot(d, d).max(along * along) - along * along;
    0.06 + 1.12 * smooth(1.32 - off.sqrt() / 450.0)
}

/// A light as what shines has it: which way it is, its own right and up, half its width and height, its color, and whether it's a window.
struct Glare {
    to: V3,
    right: V3,
    up: V3,
    half: P,
    color: V3,
    bars: bool,
}

/// The lamp's screen; a window, off to the right; and a strip of light from behind on the left, which is what gives metal its edge.
const GLARES: [Glare; 3] = [
    Glare { to: [-0.532, 0.601, 0.596], right: [0.746, 0.0, 0.666], up: [0.400, 0.799, -0.448], half: (0.38, 0.28), color: [3.4, 3.1, 2.6], bars: false },
    Glare { to: [0.822, 0.297, 0.485], right: [0.508, 0.0, -0.861], up: [-0.256, 0.955, -0.151], half: (0.24, 0.42), color: [0.95, 1.12, 1.2], bars: true },
    Glare { to: [-0.905, 0.100, -0.414], right: [-0.416, 0.0, 0.909], up: [0.091, 0.995, 0.042], half: (0.10, 1.2), color: [0.75, 0.9, 0.85], bars: false },
];

/// What's round everything, for what shines to have in it: a dim room, the wall's green, the bench's brown, and the lights.
fn round(d: V3) -> V3 {
    let y = d[1];
    let (sky, to) = if y > 0.0 { (smooth(y * 1.3), [0.05, 0.065, 0.06]) } else { (smooth(-y * 3.4), [0.20, 0.095, 0.035]) };
    let dim = 1.0 - 0.62 * smooth(d[2] * 1.3);
    let mut out: V3 = std::array::from_fn(|i| lerp([0.23, 0.31, 0.26][i], to[i], sky) * dim);
    for g in &GLARES {
        let ahead = dot(d, g.to);
        if ahead <= 0.05 {
            continue;
        }
        let (u, v) = (dot(d, g.right) / ahead, dot(d, g.up) / ahead);
        if u.abs() > g.half.0 + 0.04 || v.abs() > g.half.1 + 0.04 {
            continue;
        }
        let edge = |v: f32, w: f32| smooth((w - v.abs()) / 0.05 + 0.5);
        let mut much = edge(u, g.half.0) * edge(v, g.half.1);
        if g.bars {
            much *= smooth(u.abs() / 0.03 - 0.6) * smooth((v - 0.05).abs() / 0.03 - 0.6);
        }
        (0..3).for_each(|i| out[i] += g.color[i] * much);
    }
    out
}

/// A place on something, for its skin to say the color of: where it is, which way it faces, and the way to the eye.
struct Hit {
    at: V3,
    n: V3,
    eye: V3,
}

impl Hit {
    /// What it's lit by, before its own color: the lamp, and what comes off the wall and the bench.
    fn light(&self) -> V3 {
        let to = unit(sub(LAMP, self.at));
        let k = (dot(self.n, to) * 0.94 + 0.06).max(0.0) * lamp(self.at) * 1.15;
        let y = self.n[1];
        let low = smooth(-y * 0.5 + 0.5);
        let round = [lerp(0.15, 0.17, low), lerp(0.19, 0.11, low), lerp(0.17, 0.065, low)];
        [k + round[0], k * 0.95 + round[1], k * 0.86 + round[2]]
    }

    fn mirror(&self) -> V3 {
        sub(by(self.n, 2.0 * dot(self.n, self.eye)), self.eye)
    }

    /// Paint, `gloss` of it shining.
    fn paint(&self, c: V3, gloss: f32) -> V3 {
        let light = self.light();
        let edge = 0.05 + 0.75 * (1.0 - dot(self.n, self.eye).clamp(0.0, 1.0)).powi(4);
        let shine = round(self.mirror());
        std::array::from_fn(|i| c[i] * light[i] + shine[i] * edge * gloss)
    }

    /// Metal: nothing but what's round it, in its own color.
    fn metal(&self, c: V3) -> V3 {
        let (shine, light) = (round(self.mirror()), self.light());
        let edge = (1.0 - dot(self.n, self.eye).clamp(0.0, 1.0)).powi(4) * 0.5;
        std::array::from_fn(|i| lerp(c[i], 1.0, edge) * shine[i] * 0.95 + c[i] * light[i] * 0.22)
    }
}

const BRASS: V3 = [0.86, 0.56, 0.20];
const STEEL: V3 = [0.72, 0.75, 0.74];

// --- What's photographed ---------------------------------------------------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct Corner {
    at: V3,
    n: V3,
}

/// The most points each way there are to a pixel.
const FINE: usize = 2;

/// A part of the picture being taken: how near what's at each point is, and its color and how much of it's there.
struct Plate {
    /// Where its corner is, in units, and points a unit; and how many points each way there are to a pixel.
    left: f32,
    top: f32,
    k: f32,
    fine: usize,
    w: usize,
    h: usize,
    /// Which rows of points are being drawn: some at a time, where all of them would take long.
    rows: Range<usize>,
    near: Vec<f32>,
    px: Vec<[f32; 4]>,
}

impl Plate {
    /// Over the box (`l`, `t`, `r`, `b`) of a picture `k` pixels a unit.
    fn new([l, t, r, b]: [f32; 4], k: f32, fine: usize) -> Plate {
        let fine = fine.clamp(1, FINE);
        let snap = |v: f32| (v * k).round() / k;
        let (l, t) = (snap(l), snap(t));
        let long = |v: f32| (v * k).ceil().clamp(4.0, 2000.0) as usize * fine;
        let (w, h) = (long(r - l), long(b - t));
        Plate { left: l, top: t, k: k * fine as f32, fine, w, h, rows: 0..h, near: vec![0.0; w * h], px: vec![[0.0; 4]; w * h] }
    }

    /// Only its `go`th part of `goes` from here on.
    fn part(&mut self, go: usize, goes: usize) {
        let row = |go: usize| self.h / self.fine * go / goes.max(1) * self.fine;
        self.rows = row(go)..row(go + 1);
    }

    /// Three corners, and all between them: only seen from the side they go round clockwise from, if that's `way`; 0 is either.
    fn three(&mut self, shot: &Shot, corners: [&Corner; 3], way: f32, skin: &impl Fn(&Hit) -> [f32; 4]) {
        let s = corners.map(|c| {
            let [x, y, near] = shot.sees(c.at);
            [(x - self.left) * self.k, (y - self.top) * self.k, near]
        });
        let area = (s[1][0] - s[0][0]) * (s[2][1] - s[0][1]) - (s[2][0] - s[0][0]) * (s[1][1] - s[0][1]);
        if area.is_nan() || area.abs() <= 1e-4 || area * way < 0.0 {
            return;
        }
        let over = |i: usize| (s[0][i].min(s[1][i]).min(s[2][i]), s[0][i].max(s[1][i]).max(s[2][i]));
        let (x, y) = (over(0), over(1));
        let (x0, x1) = ((x.0 - 0.5).ceil().max(0.0) as usize, ((x.1 + 0.5).floor().max(0.0) as usize).min(self.w));
        let (y0, y1) = (((y.0 - 0.5).ceil().max(0.0) as usize).max(self.rows.start), ((y.1 + 0.5).floor().max(0.0) as usize).min(self.rows.end));
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let k = 1.0 / area;
        // How much of the second and third corners each point is, for every one to the right and every one down.
        let (bx, bv) = ((s[2][1] - s[0][1]) * k, (s[0][0] - s[2][0]) * k);
        let (cx, cy) = ((s[0][1] - s[1][1]) * k, (s[1][0] - s[0][0]) * k);
        // Each of a pixel's points says for itself whether it's there; they've one color between them, which is what takes the time.
        let fine = self.fine;
        for (down, across) in (y0 / fine..y1.div_ceil(fine)).flat_map(|down| (x0 / fine..x1.div_ceil(fine)).map(move |across| (down, across))) {
            let (mut there, mut n, mut sum) = ([0usize; FINE * FINE], 0, (0.0, 0.0));
            for py in (down * fine).max(y0)..((down + 1) * fine).min(y1) {
                let v = py as f32 + 0.5 - s[0][1];
                for px in (across * fine).max(x0)..((across + 1) * fine).min(x1) {
                    let u = px as f32 + 0.5 - s[0][0];
                    let (b, c) = (u * bx + v * bv, u * cx + v * cy);
                    let a = 1.0 - b - c;
                    if a < -1e-5 || b < -1e-5 || c < -1e-5 {
                        continue;
                    }
                    let near = a * s[0][2] + b * s[1][2] + c * s[2][2];
                    let at = py * self.w + px;
                    if near > self.near[at] {
                        self.near[at] = near;
                        there[n] = at;
                        n += 1;
                        sum = (sum.0 + b, sum.1 + c);
                    }
                }
            }
            if n == 0 {
                continue;
            }
            // What's further off goes by faster, so the nearer a corner is the more of it there is than the picture says.
            let (b, c) = (sum.0 / n as f32 * s[1][2], sum.1 / n as f32 * s[2][2]);
            let a = (1.0 - (sum.0 + sum.1) / n as f32) * s[0][2];
            let [a, b, c] = [a, b, c].map(|v| v / (a + b + c));
            let of = |f: fn(&Corner) -> V3| -> V3 { std::array::from_fn(|i| f(corners[0])[i] * a + f(corners[1])[i] * b + f(corners[2])[i] * c) };
            let place = of(|c| c.at);
            let color = skin(&Hit { at: place, n: unit(of(|c| c.n)), eye: unit(sub(shot.from, place)) });
            there[..n].iter().for_each(|at| self.px[*at] = color);
        }
    }

    /// What's turned on a lathe: `parts` of its outline, each how far out and how far up it is, smooth along each and sharp between them.
    fn lathe(&mut self, shot: &Shot, pose: &Pose, parts: &[&[P]], sides: usize, skin: impl Fn(&Hit) -> [f32; 4]) {
        self.turned(shot, pose, parts, sides, 1.0, skin);
    }

    /// The same, seen from outside (`side` 1), or the far side of it from inside (-1).
    fn turned(&mut self, shot: &Shot, pose: &Pose, parts: &[&[P]], sides: usize, side: f32, skin: impl Fn(&Hit) -> [f32; 4]) {
        for part in parts {
            let way = |a: P, b: P| {
                let l = (b.0 - a.0).hypot(b.1 - a.1).max(1e-6);
                ((b.1 - a.1) / l, (a.0 - b.0) / l)
            };
            let mut before: Vec<Corner> = Vec::new();
            for (i, p) in part.iter().enumerate() {
                let a = if i > 0 { way(part[i - 1], *p) } else { way(*p, part[1.min(part.len() - 1)]) };
                let b = if i + 1 < part.len() { way(*p, part[i + 1]) } else { a };
                let n = (a.0 + b.0, a.1 + b.1);
                let ring: Vec<Corner> = (0..=sides)
                    .map(|j| {
                        let turn = j as f32 / sides as f32 * TAU;
                        let (s, c) = turn.sin_cos();
                        Corner { at: pose.place([s * p.0, p.1, c * p.0]), n: pose.way([s * n.0, n.1, c * n.0]) }
                    })
                    .collect();
                for j in 0..sides.min(before.len()) {
                    self.three(shot, [&before[j], &ring[j], &before[j + 1]], side, &skin);
                    self.three(shot, [&before[j + 1], &ring[j], &ring[j + 1]], side, &skin);
                }
                before = ring;
            }
        }
    }

    fn ball(&mut self, shot: &Shot, at: V3, r: f32, skin: impl Fn(&Hit) -> [f32; 4]) {
        let arc: Vec<P> = (0..=14).map(|i| (i as f32 / 14.0 - 0.5) * PI).map(|a| (a.cos() * r, a.sin() * r)).collect();
        self.lathe(shot, &Pose::at(at), &[&arc], 28, skin);
    }

    /// A pipe through `points`, `r` thick.
    fn pipe(&mut self, shot: &Shot, points: &[V3], r: f32, skin: impl Fn(&Hit) -> [f32; 4]) {
        let mut before: Vec<Corner> = Vec::new();
        for i in 0..points.len() {
            let along = unit(sub(points[(i + 1).min(points.len() - 1)], points[i.saturating_sub(1)]));
            let right = unit(cross(along, if along[1].abs() > 0.9 { [0.0, 0.0, 1.0] } else { [0.0, 1.0, 0.0] }));
            let up = cross(right, along);
            let ring: Vec<Corner> = (0..=18)
                .map(|j| (j as f32 / 18.0 * TAU).sin_cos())
                .map(|(s, c)| {
                    let n: V3 = std::array::from_fn(|k| right[k] * c + up[k] * s);
                    Corner { at: add(points[i], by(n, r)), n }
                })
                .collect();
            for j in 0..18.min(before.len()) {
                self.three(shot, [&before[j], &before[j + 1], &ring[j]], 0.0, &skin);
                self.three(shot, [&before[j + 1], &ring[j + 1], &ring[j]], 0.0, &skin);
            }
            before = ring;
        }
    }

    /// A flat side: its corners, and which way each faces.
    fn side(&mut self, shot: &Shot, corners: [(V3, V3); 4], skin: impl Fn(&Hit) -> [f32; 4]) {
        let c = corners.map(|(at, n)| Corner { at, n });
        self.three(shot, [&c[0], &c[1], &c[2]], 0.0, &skin);
        self.three(shot, [&c[0], &c[2], &c[3]], 0.0, &skin);
    }

    /// Each pixel of it: its color, 0 to 1, and how much of it's there.
    fn pixel(&self, x: usize, y: usize) -> (V3, f32) {
        let mut all = [0.0f32; 4];
        for v in y * self.fine..(y + 1) * self.fine {
            for p in &self.px[v * self.w + x * self.fine..][..self.fine] {
                (0..4).for_each(|i| all[i] += p[i]);
            }
        }
        let a = all[3];
        if a < 0.01 { ([0.0; 3], 0.0) } else { ([all[0] / a, all[1] / a, all[2] / a], a / (self.fine * self.fine) as f32) }
    }

    /// How many pixels it is each way.
    fn size(&self) -> (usize, usize) {
        (self.w / self.fine, self.h / self.fine)
    }

    /// As a picture to be moved about.
    fn cel(&self) -> Cel {
        // Only as big as what's on it, and a pixel round that.
        let (across, down) = self.size();
        let fine = self.fine;
        let any = |x: Range<usize>, y: Range<usize>| y.into_iter().any(|y| self.px[y * self.w + x.start..y * self.w + x.end].iter().any(|p| p[3] > 0.0));
        let row = |y: &usize| any(0..self.w, y * fine..(y + 1) * fine);
        let (y0, y1) = ((0..down).find(row).unwrap_or(0).saturating_sub(1), ((0..down).rfind(row).unwrap_or(0) + 2).min(down));
        let column = |x: &usize| any(x * fine..(x + 1) * fine, y0 * fine..y1 * fine);
        let (x0, x1) = ((0..across).find(column).unwrap_or(0).saturating_sub(1), ((0..across).rfind(column).unwrap_or(0) + 2).min(across));
        let sheet = Sheet::new(x1 - x0, y1 - y0, |x, y| {
            let (c, a) = self.pixel(x + x0, y + y0);
            (bytes(c), a)
        });
        let k = self.k / fine as f32;
        Cel { sheet, at: [self.left + x0 as f32 / k, self.top + y0 as f32 / k, (x1 - x0) as f32 / k, (y1 - y0) as f32 / k] }
    }

    /// As a pane over a picture `w` by `h`, `k` pixels a unit: as much of it as is in the picture.
    fn pane(&self, w: usize, h: usize) -> Pane {
        let k = self.k / self.fine as f32;
        let (x0, y0) = ((self.left * k).round() as i32, (self.top * k).round() as i32);
        let (across, down) = self.size();
        let (l, t) = (x0.max(0), y0.max(0));
        let (r, b) = ((x0 + across as i32).min(w as i32).max(l + 1), (y0 + down as i32).min(h as i32).max(t + 1));
        let (mut colors, mut left) = (Vec::new(), Vec::new());
        for y in t..b {
            for x in l..r {
                let (c, a) = self.pixel((x - x0) as usize, (y - y0) as usize);
                let [r, g, b] = bytes(by(c, a));
                colors.extend([b, g, r, 0]);
                left.extend([((1.0 - a) * 255.0) as u8; 4]);
            }
        }
        Pane { x: l as usize, y: t as usize, w: (r - l) as usize, colors, left }
    }

    /// Over a picture of `w` pixels a row.
    fn over(&self, px: &mut [[u8; 4]], w: usize) {
        let k = self.k / self.fine as f32;
        let (x0, y0) = ((self.left * k).round() as i32, (self.top * k).round() as i32);
        let h = px.len() / w;
        let (across, down) = self.size();
        for y in 0..down {
            for x in 0..across {
                let (u, v) = (x as i32 + x0, y as i32 + y0);
                if u < 0 || v < 0 || u as usize >= w || v as usize >= h {
                    continue;
                }
                let (c, a) = self.pixel(x, y);
                if a > 0.0 {
                    let p = &mut px[v as usize * w + u as usize];
                    let was = [p[2], p[1], p[0]];
                    let [r, g, b] = mix(was, bytes(c), a);
                    *p = [b, g, r, 255];
                }
            }
        }
    }
}

fn bytes(c: V3) -> Rgb {
    c.map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8)
}

/// What's laid over the same place in every picture: its colors, as much as there is of each, and how much of what's under it is left.
struct Pane {
    x: usize,
    y: usize,
    w: usize,
    colors: Vec<u8>,
    left: Vec<u8>,
}

impl Pane {
    fn lay(&self, s: &mut Stage, (dx, dy): (i32, i32)) {
        let (w, h) = (s.w, s.h);
        let (x, y) = ((self.x as i32 + dx).max(0) as usize, (self.y as i32 + dy).max(0) as usize);
        let n = self.w.min(w.saturating_sub(x)) * 4;
        let px = s.pixels_mut();
        for (i, (c, left)) in self.colors.chunks_exact(self.w * 4).zip(self.left.chunks_exact(self.w * 4)).enumerate().take(h.saturating_sub(y)) {
            for ((p, c), left) in px[((y + i) * w + x) * 4..][..n].iter_mut().zip(&c[..n]).zip(&left[..n]) {
                *p = c.saturating_add(((u16::from(*p) * u16::from(*left) + 255) >> 8) as u8);
            }
        }
    }
}

/// Something that's all there.
fn solid(c: V3) -> [f32; 4] {
    let [r, g, b] = film(c);
    [r, g, b, 1.0]
}

/// A picture of something, and the box it's in, in units.
struct Cel {
    sheet: Sheet,
    at: [f32; 4],
}

impl Cel {
    fn lay(&self, s: &mut Stage, m: &Map, much: f32) {
        s.sheet(&self.sheet, self.at, m, How::Over, much);
    }

    /// As much of it as is above `foot` in the picture.
    fn above(&self, s: &mut Stage, m: &Map, foot: f32, much: f32) {
        let [x, y, w, h] = self.at;
        let left = higher(&[(x, y), (x + w, y), (x + w, y + h), (x, y + h)].map(|p| m.at(p)), foot);
        if left.len() > 2 {
            s.cut(&Path::of(left).moved(&m.inverse()), &self.sheet, self.at, m, How::Over, much);
        }
    }
}

/// As much of what's inside `corners` as is above `foot`: those that are, and where its edges go through that.
fn higher(corners: &[P], foot: f32) -> Vec<P> {
    let mut left = Vec::new();
    for (a, b) in corners.iter().zip(corners.iter().cycle().skip(1)) {
        if a.1 <= foot {
            left.push(*a);
        }
        if (a.1 <= foot) != (b.1 <= foot) {
            left.push((a.0 + (b.0 - a.0) * (foot - a.1) / (b.1 - a.1), foot));
        }
    }
    left
}

// --- The bench -------------------------------------------------------------------------------------------------------------------------------

/// Where the wall is, and the bench's front edge.
const BACK: f32 = -190.0;
const FRONT: f32 = 168.0;
/// The jar's middle; how big its block is, and how high its plate is.
const JAR: f32 = 132.0;
const BLOCK: V3 = [134.0, 46.0, 134.0];
const PLATE: f32 = 56.0;
/// The jar: how far out it is, and how high.
const WIDTH: f32 = 114.0;
const HEIGHT: f32 = 300.0;
/// The pump: where it stands, and how high its barrel is.
const PUMP: V3 = [-182.0, 0.0, -10.0];
const BARREL: f32 = 104.0;
/// Its gauge's face.
const GAUGE: V3 = [-82.0, 66.0, 22.0];

/// The jar's outline, from its foot up; and its knob's.
fn jar_outline() -> Vec<Vec<P>> {
    let shoulder = HEIGHT * 0.60;
    let mut wall = vec![(WIDTH + 9.0, 0.0), (WIDTH + 10.0, 5.0), (WIDTH + 6.0, 9.0), (WIDTH + 1.0, 13.0), (WIDTH, 20.0), (WIDTH, shoulder * 0.5), (WIDTH, shoulder)];
    wall.extend((1..=16).map(|i| i as f32 / 16.0 * 1.45).map(|a| (WIDTH * a.cos().powf(0.86), shoulder + (HEIGHT - shoulder - 26.0) * a.sin())));
    wall.push((11.0, HEIGHT - 24.0));
    let knob: Vec<P> = (0..=12).map(|i| (i as f32 / 12.0 - 0.38) * PI / 1.24).map(|a| (15.0 * a.cos().max(0.0), HEIGHT - 9.0 + 14.0 * a.sin())).collect();
    vec![wall, knob]
}

/// How far `p` is outside a box about `at`.
fn boxed(p: P, at: P, half: P) -> f32 {
    let (x, y) = ((p.0 - at.0).abs() - half.0, (p.1 - at.1).abs() - half.1);
    x.max(0.0).hypot(y.max(0.0)) + x.max(y).min(0.0)
}

/// How much of the lamp's light is left at `p` by what stands on the bench: all but the clock, whose shadow moves.
fn shade(p: V3, pumped: bool) -> f32 {
    // Where the way to the lamp goes through the plane something stands in, and how soft its edge is from here.
    let through = |z: f32| {
        let k = (z - p[2]) / (LAMP[2] - p[2]);
        let q = add(p, by(sub(LAMP, p), k));
        (k > 0.0).then_some(((q[0], q[1]), 2.5 + k * 46.0))
    };
    let dark = |d: f32, soft: f32| smooth(0.5 - d / soft * 0.5);
    let mut left = 1.0f32;
    if let Some((q, soft)) = through(0.0) {
        // Glass: hardly any but at its edges, and a bright line down its middle where it gathers the light.
        let foot = (JAR, PLATE);
        let (x, y) = (q.0 - foot.0, q.1 - foot.1);
        let round = |inset: f32| {
            let r = WIDTH - inset;
            let up = y - HEIGHT * 0.60;
            if up > 0.0 { x.hypot(up * r / (HEIGHT * 0.40 - inset)) - r } else { (x.abs() - r).max(-y) }
        };
        let d = round(0.0);
        left *= 1.0 - 0.20 * dark(d, soft * 0.6) - 0.24 * (1.0 - (d + 6.0).abs() / 9.0).max(0.0);
        left += 0.16 * (1.0 - ((x - 38.0) / 13.0).abs()).max(0.0) * dark(d, 30.0) * dark(-(y - 20.0), 30.0);
        left *= 1.0 - 0.72 * dark(boxed(q, (JAR, BLOCK[1] / 2.0), (BLOCK[0], BLOCK[1] / 2.0)), soft);
    }
    if !pumped && let Some((q, soft)) = through(PUMP[2]) {
        let d = boxed(q, (PUMP[0], BARREL / 2.0), (25.0, BARREL / 2.0)).min(boxed(q, (PUMP[0], BARREL + 24.0), (5.0, 30.0))).min(boxed(q, (PUMP[0], 7.0), (46.0, 7.0)));
        left *= 1.0 - 0.72 * dark(d, soft);
        left *= 1.0 - 0.66 * dark((q.0 - GAUGE[0]).hypot(q.1 - GAUGE[1]) - 24.0, soft) * dark(-q.1, 8.0);
    }
    // On the bench beside the block, and under what's round.
    let edge = JAR + BLOCK[0];
    if p[0] > edge {
        let k = (edge - p[0]) / (LAMP[0] - p[0]);
        let q = add(p, by(sub(LAMP, p), k));
        left *= 1.0 - 0.75 * dark(q[1] - BLOCK[1], 4.0 + k * 60.0) * dark(q[2].abs() - BLOCK[2], 8.0);
    }
    left
}

/// Wood, its grain along `u`: how much lighter or darker.
fn grain(u: f32, v: f32) -> f32 {
    let wave = cloud(u * 0.10 + 31.0, v * 1.1, 150.0);
    let line = cloud(u * 0.05, v * 3.1 + wave * 26.0, 60.0);
    let pore = cloud(u * 0.35 + 9.0, v * 9.0, 90.0);
    0.62 + 0.42 * line + 0.22 * (wave - 0.5) + 0.26 * (pore - 0.4)
}

/// The wall and the bench, as they are in the picture `px`, `w` wide, from its row `from` down to `to`.
fn ground(px: &mut [[u8; 4]], shot: &Shot, (w, k): (usize, f32), (from, to): (usize, usize), pumped: bool) {
    let h = px.len() / w;
    let (wall, bench) = (color(WALL), color(BENCH));
    let place = |x: usize, y: usize, half: f32| {
        let ray = shot.ray((x as f32 + half) / k, (y as f32 + half) / k);
        let at = |far: f32| add(shot.from, by(ray, far));
        let on_wall = at((BACK - shot.from[2]) / ray[2]);
        if on_wall[1] >= 0.0 {
            return (on_wall, [0.0, 0.0, 1.0]);
        }
        let on_top = at(-shot.from[1] / ray[1]);
        if on_top[2] < FRONT { (on_top, [0.0, 1.0, 0.0]) } else { (at((FRONT - shot.from[2]) / ray[2]), [0.0, 0.0, 1.0]) }
    };
    // Light changes slowly, and is worked out for four pixels at once; what it falls on doesn't.
    for y in (from..to.min(h)).step_by(2) {
        for x in (0..w).step_by(2) {
            let (at, n) = place(x, y, 1.0);
            let light = Hit { at, n, eye: n }.light();
            let s = if at[2] < FRONT - 0.5 { shade(at, pumped) } else { 0.62 };
            if at[2] < BACK + 0.5 && at[1] > 4.0 {
                // The wall's paint is as slow to change as the light on it.
                let corner = 1.0 - 0.34 * (-at[1] / 26.0).exp();
                let paint = 0.95 + 0.10 * cloud(at[0], at[1], 260.0) + 0.03 * cloud(at[0] * 1.3, at[1], 31.0);
                let [r, g, b] = bytes(film(std::array::from_fn(|i| wall[i] * ((light[i] - 0.17) * s + 0.17) * corner * paint * 0.98)));
                for row in [y, y + 1].into_iter().filter(|y| *y < h) {
                    px[row * w + x..row * w + (x + 2).min(w)].fill([b, g, r, 255]);
                }
                continue;
            }
            for (across, down) in [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)] {
                if across >= w || down >= h {
                    continue;
                }
                let (hit, n) = place(across, down, 0.5);
                let c: V3 = if n[1] > 0.5 {
                    let g = grain(hit[0], hit[2]);
                    let edge = 0.55 * smooth(1.0 - (FRONT - hit[2]) / 5.0);
                    let corner = 1.0 - 0.45 * (-(hit[2] - BACK) / 22.0).exp();
                    // Varnish has the wall in it, more of it the further off.
                    let shine = 0.085 * smooth(1.0 - (hit[2] - BACK) / 300.0);
                    std::array::from_fn(|i| bench[i] * g * ((light[i] - 0.13) * s + 0.13 + edge) * corner + wall[i] * shine * s)
                } else if hit[2] > 0.0 {
                    let g = grain(hit[0] + 77.0, hit[1] * 1.7);
                    let edge = 0.1 - 0.4 * smooth(hit[1] / 30.0 + 1.0);
                    std::array::from_fn(|i| bench[i] * g * ((light[i] - 0.13) * s + 0.13 + edge).max(0.03) * 0.8)
                } else {
                    // Dim down in the corner, where wall and bench keep the light from each other.
                    let corner = 1.0 - 0.34 * (-hit[1] / 26.0).exp();
                    let paint = 0.95 + 0.10 * cloud(hit[0], hit[1], 260.0) + 0.03 * cloud(hit[0] * 1.3, hit[1], 31.0);
                    std::array::from_fn(|i| wall[i] * ((light[i] - 0.17) * s + 0.17) * corner * paint * 0.98)
                };
                let [r, g, b] = bytes(film(c));
                px[down * w + across] = [b, g, r, 255];
            }
        }
    }
}

/// What stands on it and never moves: the block, the brass plate on that, and the pump and what goes with it.
#[derive(Clone, Copy, PartialEq)]
enum Standing {
    /// The block's left half, and its right.
    Left,
    Right,
    Plate,
    Pump,
}

/// The `go`th part of `goes` of one of them, in the picture; the block goes down to `low`.
fn standing(px: &mut [[u8; 4]], shot: &Shot, (w, k): (usize, f32), what: Standing, low: f32, (go, goes): (usize, usize)) {
    let h = px.len() / w;
    let part = |from: V3, to: V3| {
        let ((l, t), (r, b)) = (shot.at(from), shot.at(to));
        Plate::new([l.max(0.0), t.max(0.0), r.min(w as f32 / k), b.min(h as f32 / k)], k, 2)
    };
    let mut plate = match what {
        Standing::Left | Standing::Right => {
            let ((l, t), (r, b), (half, _)) = (shot.at([JAR - BLOCK[0] - 6.0, BLOCK[1] + 3.0, -BLOCK[2] - 6.0]), shot.at([JAR + BLOCK[0] + 6.0, low - 4.0, BLOCK[2] + 6.0]), shot.at([JAR, 0.0, 0.0]));
            let (l, r) = if what == Standing::Left { (l, half) } else { (half, r.min(w as f32 / k)) };
            Plate::new([l.max(0.0), t, r, b.min(h as f32 / k)], k, 2)
        }
        Standing::Plate => part([JAR - BLOCK[0] - 6.0, PLATE + 3.0, -BLOCK[2] - 6.0], [JAR + BLOCK[0] + 6.0, BLOCK[1] - 3.0, BLOCK[2] + 6.0]),
        Standing::Pump => part([PUMP[0] - 56.0, BARREL + 12.0, -30.0], [JAR - BLOCK[0] + 6.0, -8.0, 60.0]),
    };
    plate.part(go, goes);
    match what {
        Standing::Left | Standing::Right => block(&mut plate, shot, low),
        Standing::Plate => brass_plate(&mut plate, shot),
        Standing::Pump => pump(&mut plate, shot),
    }
    plate.over(px, w);
}

/// The name, in brass letters on the front of the block; and the box that's in.
fn name(px: &mut [[u8; 4]], shot: &Shot, w: usize, low: f32) -> [f32; 4] {
    let mut s = Stage::new(w, px.len() / w);
    s.pixels_mut().copy_from_slice(px.as_flattened());
    let (l, y) = shot.at([JAR, lerp(low, BLOCK[1], 0.88), BLOCK[2]]);
    let (_, foot) = shot.at([JAR, lerp(low, BLOCK[1], 0.20), BLOCK[2]]);
    let cap = (foot - y) / 1.36;
    let eye = Eye::new([320.0, 200.0, -1500.0], [320.0, 200.0, 0.0], 0.0, 1500.0, (320.0, 200.0));
    let brass = Finish::new(|x, y| {
        let n = unit([x, -y, (1.0 - x * x - y * y).max(0.0).sqrt()]);
        bytes(film(Hit { at: [JAR, 30.0, BLOCK[2]], n, eye: [0.0, 0.0, 1.0] }.metal([1.0, 0.70, 0.30])))
    });
    for letter in &logo().letters {
        let r = Relief::new(letter.clone(), 0.10, cap * s.k * 2.0);
        let at = [l - WIDE * cap / 2.0, y, -2.5];
        for i in 0..5 {
            s.fill(letter, &put(at[0] + 0.8 + i as f32 * 0.7, y + 0.6 + i as f32 * 0.5, cap, 0.0), faint([16, 6, 4], 0.32));
        }
        s.stand(&r, &eye, (at, [0.0; 3], cap), 2.5 / cap, &brass, |spot| {
            // Its flat's brushed, so the lamp's all over it.
            let c = brass.facing(spot.n[0] * 0.95, spot.n[1] * 0.95);
            mix(c, [226, 178, 92], spot.deep * spot.deep * (0.72 - 0.35 * spot.v))
        });
    }
    px.as_flattened_mut().copy_from_slice(s.pixels());
    [l - WIDE * cap / 2.0, y, l + WIDE * cap / 2.0, foot]
}

/// The wood the jar stands on.
fn block(plate: &mut Plate, shot: &Shot, low: f32) {
    let [w, h, d] = BLOCK;
    let dark = color([92, 40, 24]);
    let wood = |hit: &Hit| {
        // Most of its top's under the brass.
        if hit.n[1] > 0.99 && (hit.at[0] - JAR).hypot(hit.at[2]) < WIDTH + 12.0 {
            return [0.0, 0.0, 0.0, 1.0];
        }
        let (u, v) = if hit.n[1] > 0.7 { (hit.at[0], hit.at[2]) } else { (hit.at[0] + 40.0, hit.at[1] * 1.4 + 300.0) };
        let g = grain(u, v) * 1.1;
        let s = if hit.n[1] > 0.7 { shade(hit.at, true).max(0.35) } else { 1.0 };
        solid(hit.paint(by(dark, g * s), 0.9))
    };
    let (l, r) = (JAR - w, JAR + w);
    let c = 5.0;
    let (up, out, left) = ([0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [-1.0, 0.0, 0.0]);
    // Its top, its front, and the edge between them rounded off; and its left, which is as much of its side as there is to see.
    plate.side(shot, [([l + c, h, -d], up), ([r - c, h, -d], up), ([r - c, h, d - c], up), ([l + c, h, d - c], up)], wood);
    plate.side(shot, [([l + c, h, d - c], up), ([r - c, h, d - c], up), ([r - c, h - c, d], out), ([l + c, h - c, d], out)], wood);
    plate.side(shot, [([l + c, h - c, d], out), ([r - c, h - c, d], out), ([r - c, low, d], out), ([l + c, low, d], out)], wood);
    let right = [1.0, 0.0, 0.0];
    plate.side(shot, [([l + c, h - c, d], out), ([l + c, low, d], out), ([l, low, d - c], left), ([l, h - c, d - c], left)], wood);
    plate.side(shot, [([r - c, h - c, d], out), ([r - c, low, d], out), ([r, low, d - c], right), ([r, h - c, d - c], right)], wood);
    plate.side(shot, [([l, h - c, -d], left), ([l, low, -d], left), ([l, low, d - c], left), ([l, h - c, d - c], left)], wood);
    plate.side(shot, [([l + c, h, -d], up), ([l + c, h, d - c], up), ([l, h - c, d - c], left), ([l, h - c, -d], left)], wood);
}

/// The plate on that, which the jar's ground to fit.
fn brass_plate(plate: &mut Plate, shot: &Shot) {
    // Turned on a lathe: its rings catch the light in a line each way from its middle.
    let turned = |hit: &Hit| {
        let from = sub(hit.at, [JAR, hit.at[1], 0.0]);
        let r = from[0].hypot(from[2]).max(1e-3);
        let flat = hit.n[1] > 0.9;
        let mut c = hit.metal(BRASS);
        if flat {
            let half = unit(add(unit(sub(LAMP, hit.at)), hit.eye));
            let along = [-from[2] / r, 0.0, from[0] / r];
            let line = (1.0 - dot(half, along).powi(2)).max(0.0).powi(26);
            let ring = 0.8 + 0.2 * (r * 1.9).sin();
            c = std::array::from_fn(|i| c[i] * 0.55 + BRASS[i] * (0.14 + line * 1.25 * ring));
        }
        solid(c)
    };
    let (h, foot) = (BLOCK[1], PLATE - BLOCK[1]);
    plate.lathe(shot, &Pose::at([JAR, h, 0.0]), &[&[(WIDTH + 17.0, 0.0), (WIDTH + 17.0, foot - 3.0)], &[(WIDTH + 17.0, foot - 3.0), (WIDTH + 14.0, foot)], &[(WIDTH + 14.0, foot), (0.0, foot)]], 72, turned);
}

/// The pump, its hose and its gauge, but not what moves of them.
fn pump(plate: &mut Plate, shot: &Shot) {
    let iron = |hit: &Hit| solid(hit.paint(color([38, 66, 58]), 1.3));
    let brass = |hit: &Hit| solid(hit.metal(BRASS));
    let rubber = |hit: &Hit| solid(hit.paint(color([150, 52, 34]), 0.5));
    let at = Pose::at(PUMP);
    // What the two of them breathe through, with its unions; it goes behind the gauge.
    let hose: Vec<V3> = (0..=26).map(|i| i as f32 / 26.0).map(|k| [lerp(PUMP[0] + 20.0, JAR - BLOCK[0] + 2.0, k), 24.0 - 13.0 * (k * PI).sin().powf(0.7), lerp(PUMP[2] + 6.0, 20.0, k)]).collect();
    plate.pipe(shot, &hose, 8.0, rubber);
    for (x, z) in [(PUMP[0] + 34.0, PUMP[2] + 8.0), (JAR - BLOCK[0] - 10.0, 20.0)] {
        plate.lathe(shot, &Pose::at([x - 9.0, 22.0, z]).on([0.0; 3], [1.0, 0.0, 0.0]), &[&[(0.0, 0.0), (11.5, 0.0)], &[(11.5, 0.0), (11.5, 18.0)], &[(11.5, 18.0), (0.0, 18.0)]], 6, brass);
    }
    // The gauge, on its own stalk; its needle's drawn as it goes.
    let stalk = Pose::at([GAUGE[0], 14.0, GAUGE[2] - 6.0]);
    plate.lathe(shot, &stalk, &[&[(14.0, -14.0), (13.0, -8.0), (6.0, -5.0), (5.0, 34.0)]], 24, brass);
    let case = Pose::at(GAUGE).on([0.0; 3], [0.0, 0.0, 1.0]);
    plate.lathe(shot, &case, &[&[(24.0, -8.0), (25.0, 4.0), (24.0, 8.0), (21.0, 8.5), (19.5, 5.0)]], 40, brass);
    plate.lathe(shot, &case, &[&[(20.0, 5.0), (0.0, 5.0)]], 40, |hit| {
        let d = sub(hit.at, GAUGE);
        let (r, a) = (d[0].hypot(d[1]), d[0].atan2(d[1]));
        // Its marks: one every so often round it, but for a gap at the bottom.
        let mark = a.abs() < 2.3 && r > 13.0 && ((a / 0.55 + 100.5).fract() - 0.5).abs() * 0.55 * r < 0.9;
        solid(hit.paint(by(color(if mark { INK } else { CREAM }), 1.0), 0.0))
    });
    plate.lathe(shot, &at, &[&[(50.0, 0.0), (50.0, 7.0), (46.0, 11.0), (34.0, 14.0), (30.0, 22.0)]], 48, iron);
    plate.lathe(shot, &at, &[&[(24.0, 14.0), (24.0, BARREL - 14.0)]], 40, brass);
    plate.lathe(shot, &at, &[&[(24.0, 26.0), (28.0, 28.0), (28.0, 35.0), (24.0, 37.0)]], 40, brass);
    plate.lathe(shot, &at, &[&[(24.0, BARREL - 16.0), (29.0, BARREL - 14.0), (29.0, BARREL - 2.0), (27.0, BARREL)], &[(27.0, BARREL), (0.0, BARREL + 1.0)]], 40, brass);
    plate.lathe(shot, &at, &[&[(11.0, BARREL), (11.0, BARREL + 6.0), (9.0, BARREL + 8.0)], &[(9.0, BARREL + 8.0), (0.0, BARREL + 8.0)]], 24, iron);
}

/// Room in the picture for the jar.
fn glass_room(shot: &Shot, k: f32) -> Plate {
    let (l, t) = shot.at([JAR - WIDTH - 14.0, PLATE + HEIGHT + 12.0, 0.0]);
    let (r, b) = shot.at([JAR + WIDTH + 14.0, PLATE - 4.0, WIDTH + 12.0]);
    Plate::new([l - 4.0, t - 4.0, r + 4.0, b + 4.0], k, 1)
}

/// The jar's near side or its far one, as what it does to what's behind it: light in it, and dark where it's seen along its own thickness.
fn glass(plate: &mut Plate, shot: &Shot, near: bool) {
    let outline = jar_outline();
    let parts: Vec<&[P]> = outline.iter().map(|p| p.as_slice()).collect();
    plate.turned(shot, &Pose::at([JAR, PLATE, 0.0]), &parts, 72, if near { 1.0 } else { -1.0 }, |hit| {
        let hit = if near { hit } else { &Hit { n: by(hit.n, -1.0), ..*hit } };
        let out = dot(hit.n, hit.eye).clamp(0.0, 1.0);
        let along = 1.0 - out;
        // The lamp's in it well up on the left, clear of what's inside.
        let aside = if near { smooth(-hit.n[0] * 3.0) } else { 0.0 };
        let shine = round(Hit { n: unit(add(hit.n, [0.21 * aside, -0.12 * aside, 0.0])), ..*hit }.mirror());
        let much = if near { 0.17 + 1.5 * along.powi(4) } else { 0.07 + 0.5 * along.powi(4) };
        // As much as it adds to what's behind it, taking that for the wall.
        let c: V3 = std::array::from_fn(|i| ((0.24 + shine[i] * much).sqrt() - 0.49).max(0.0));
        let dim = (along.powi(3) * 0.60 + along.powi(12) * 0.35) * if near { 1.0 } else { 0.5 };
        let bright = c[0].max(c[1]).max(c[2]);
        // Its very edge is a pixel's worth of nothing, so that it isn't jagged.
        let edge = smooth(out / 0.13);
        let all = (dim + bright - dim * bright * 0.5).clamp(0.0, 1.0);
        let green = [0.10, 0.17, 0.14];
        [c[0].max(green[0] * dim) * edge, c[1].max(green[1] * dim) * edge, c[2].max(green[2] * dim) * edge, all * edge]
    });
}

// --- The clock -------------------------------------------------------------------------------------------------------------------------------

/// How big its drum is, and how high its middle.
const DRUM: f32 = 70.0;
const HIGH: f32 = 89.0;
const FACE: f32 = 57.0;

/// What's on its face: `turn` sets the hands.
fn dial(turn: u32, set: bool) -> Stage {
    let mut s = Stage::new(320, 320);
    s.ground([240, 230, 202]);
    let c = (240.0, 240.0);
    s.fill(&Path::ring(c, 236.0, 12.0, 0.0, TAU), &Map::ID, [70, 60, 50]);
    let way = |n: f32, r: f32| {
        let (sin, cos) = (n / 60.0 * TAU).sin_cos();
        (c.0 + sin * r, c.1 - cos * r)
    };
    for i in (0..60).filter(|i| !set || i % 15 == 0) {
        let long = i % 5 == 0;
        s.fill(&Path::ribbon(&[way(i as f32, if long { 200.0 } else { 211.0 }), way(i as f32, 224.0)], |_| if set { 34.0 } else if long { 11.0 } else { 4.5 }), &Map::ID, INK);
    }
    for i in (1..=12).filter(|_| !set) {
        let w = word(&GOTHIC, &i.to_string(), 0.0);
        let (x, y) = way(i as f32 * 5.0, 163.0);
        s.say(&w, (x, y - 21.0), 42.0, Set::Middle, INK);
    }
    // It's always a few minutes past when it was set for.
    let hour = 5 + turn % 4;
    let past = 4.0 + (turn % 11 * 7 % 11) as f32;
    let hand = |s: &mut Stage, n: f32, long: f32, wide: f32, c: Rgb| {
        let wide = if set { wide * 2.2 } else { wide };
        s.fill(&Path::ribbon(&[way(n + 30.0, long * 0.2), way(n, long * 0.7), way(n, long)], |k| wide * if k < 0.6 { 1.0 } else { 0.35 }), &Map::shift(3.0, 5.0), faint(INK, 0.3));
        s.fill(&Path::ribbon(&[way(n + 30.0, long * 0.2), way(n, long * 0.7), way(n, long)], |k| wide * if k < 0.6 { 1.0 } else { 0.35 }), &Map::ID, c);
    };
    if !set {
        hand(&mut s, hour as f32 * 5.0, 96.0, 8.0, RED);
    }
    hand(&mut s, hour as f32 * 5.0 + past / 12.0, 128.0, 20.0, INK);
    hand(&mut s, past, 188.0, 15.0, INK);
    s.fill(&Path::circle(c, 17.0), &Map::ID, INK);
    s.fill(&Path::circle(c, 7.0), &Map::ID, [190, 160, 90]);
    s
}

/// How far the bells on it lean out.
const LEAN: f32 = 0.60;

/// Room in the picture for the clock.
fn clock_room(shot: &Shot, k: f32, pose: &Pose) -> Plate {
    let corners = [(-90.0, -8.0), (90.0, -8.0), (90.0, 214.0), (-90.0, 214.0)].map(|(x, y)| [-34.0, 40.0].map(|z| shot.at(pose.place([x, y, z]))));
    let of = |f: fn(f32, f32) -> f32, i: usize| corners.as_flattened().iter().map(|p| [p.0, p.1][i]).reduce(f).unwrap_or(0.0);
    Plate::new([of(f32::min, 0), of(f32::min, 1), of(f32::max, 0), of(f32::max, 1)], k, 2)
}

/// The clock's body, with `face` on it.
fn clock_body(plate: &mut Plate, shot: &Shot, pose: &Pose, face: &Stage) {
    let red = color(RED);
    let enamel = |hit: &Hit| solid(hit.paint(red, 1.25));
    let nickel = |hit: &Hit| solid(hit.metal(STEEL));
    let drum = pose.on([0.0, HIGH, 0.0], [0.0, 0.0, 1.0]);
    plate.lathe(shot, &drum, &[&[(0.0, -32.0), (52.0, -32.0), (64.0, -28.0), (DRUM, -18.0), (DRUM, 16.0), (DRUM + 3.0, 20.0), (DRUM + 3.0, 27.0), (DRUM - 1.0, 34.0), (DRUM - 7.0, 35.0), (FACE + 3.0, 31.0)]], 72, enamel);
    plate.lathe(shot, &drum, &[&[(FACE + 3.5, 30.0), (FACE + 2.0, 33.0), (FACE, 33.0), (FACE - 1.0, 28.0)]], 72, nickel);
    // Its face, a little in from the rim, whose shadow's on it.
    let px = face.pixels();
    let side = face.w;
    let pixel = plate.fine as f32 / plate.k / FACE;
    plate.lathe(shot, &drum, &[&[(FACE, 28.0), (0.0, 28.0)]], 72, |hit| {
        let d = sub(hit.at, pose.place([0.0, HIGH, 28.0]));
        let (u, v) = (dot(d, pose.axes[0]) / FACE, -dot(d, pose.axes[1]) / FACE);
        // What's printed on it is finer than a pixel: four places in each.
        let at = |v: f32| (((v * 0.5 + 0.5) * side as f32) as usize).min(side - 1);
        let mut c = [0.0f32; 3];
        for (du, dv) in [(-0.25, -0.25), (0.25, -0.25), (-0.25, 0.25), (0.25, 0.25)] {
            let i = (at(v + dv * pixel) * side + at(u + du * pixel)) * 4;
            (0..3).for_each(|j| c[j] += f32::from(px[i + 2 - j]) / 1020.0);
        }
        let rim = smooth(1.15 - (u + 0.10).hypot(v + 0.13)) * 0.75 + 0.25;
        let mut c = hit.paint(by(c.map(|v| v * v), 0.98 * rim.max(0.45)), 0.0);
        // The glass over it.
        let shine = smooth((0.34 - (u * 0.55 + v * 0.83 + 0.42).abs()) * 6.0) * smooth((0.9 - u.hypot(v)) * 8.0);
        (0..3).for_each(|i| c[i] += 0.055 * shine);
        solid(c)
    });
}

/// Its bells and its legs; its hammer's drawn as it goes.
fn clock_bells(plate: &mut Plate, shot: &Shot, pose: &Pose) {
    let nickel = |hit: &Hit| solid(hit.metal(STEEL));
    let brass = |hit: &Hit| solid(hit.metal([0.92, 0.66, 0.28]));
    let middle = [0.0, HIGH, 0.0];
    for s in [-1.0f32, 1.0] {
        let way = [s * LEAN.sin(), LEAN.cos(), 0.0];
        let stem = pose.on(add(middle, by(way, DRUM - 3.0)), way);
        plate.lathe(shot, &stem, &[&[(5.0, 0.0), (5.0, 22.0)]], 14, nickel);
        let bell = pose.on(add(middle, by(way, DRUM + 13.0)), way);
        let mut cup: Vec<P> = vec![(33.0, 0.0), (35.0, 1.5), (34.0, 4.0)];
        cup.extend((1..=10).map(|i| i as f32 / 10.0 * 1.5).map(|a| (33.0 * a.cos().powf(0.8), 4.0 + 25.0 * a.sin())));
        plate.lathe(shot, &bell, &[&[(0.0, 1.0), (33.0, 0.0)]], 40, |_| solid([0.05, 0.03, 0.015]));
        plate.lathe(shot, &bell, &[&cup], 48, brass);
        plate.lathe(shot, &bell, &[&[(6.0, 28.0), (7.0, 31.0), (5.0, 36.0), (0.0, 37.0)]], 16, nickel);
        let leg = pose.on(middle, [s * 0.54, -0.84, 0.18]);
        let long = (HIGH - 7.0) / 0.84 * (0.54f32 * 0.54 + 0.84 * 0.84 + 0.18 * 0.18).sqrt();
        plate.lathe(shot, &leg, &[&[(8.0, DRUM - 8.0), (5.0, long - 6.0)]], 16, nickel);
        plate.ball(shot, pose.place(add(middle, by(unit([s * 0.54, -0.84, 0.18]), long))), 7.0, nickel);
    }
    let back = pose.on([0.0, HIGH, -10.0], [0.0, -0.9, -0.42]);
    plate.lathe(shot, &back, &[&[(6.0, DRUM - 12.0), (4.0, 92.0)]], 12, nickel);
}

// --- Letters ---------------------------------------------------------------------------------------------------------------------------------

/// How deep a letter is, of its own height; and where its shadow falls to.
const DEEP: f32 = 0.26;
const FALLS: P = (0.27, 0.19);

/// What letters are cast with: the same letter on black and on white says how much of it's there. And plaster, as its sides are.
struct Mold {
    grounds: [Stage; 2],
    side: Finish,
}

/// The light on plaster that faces `n` (right, down, and away), its own color in it.
fn cast_light(n: V3) -> V3 {
    let k = dot(n, [-0.521, -0.421, -0.742]).max(0.0) * 1.42;
    let low = n[1] * 0.5 + 0.5;
    let c = color(CREAM);
    [c[0] * (k + lerp(0.20, 0.17, low)), c[1] * (k * 0.96 + lerp(0.24, 0.13, low)), c[2] * (k * 0.88 + lerp(0.22, 0.08, low))]
}

/// A plaster letter, pinned on the wall at (`x`, `y`), `cap` tall, with its shadow.
fn plaster(mold: &mut Mold, letter: &Path, (x, y): P, cap: f32) -> Option<Cel> {
    let (w, h) = (mold.grounds[0].w, mold.grounds[0].h);
    let k = h as f32 / 480.0;
    let wide = w as f32 / k;
    let eye = Eye::new([wide / 2.0, 250.0, -1000.0], [wide / 2.0, 250.0, 0.0], 0.0, 1000.0, (wide / 2.0, 250.0));
    let r = Relief::new(letter.clone(), 0.07, (cap * k * 1.4).max(8.0));
    let at = [x, y, -DEEP * cap];
    let shadow = letter.moved(&put(x, y, cap, 0.0));
    let [l, t, right, b] = shadow.bounds();
    let edge = |v: f32, far: f32, most: usize| ((v + far) * k).clamp(0.0, most as f32) as usize;
    let (x0, x1, y0, y1) = (edge(l, -8.0, w), edge(right, cap * FALLS.0 + 12.0, w), edge(t, -8.0, h), edge(b, cap * FALLS.1 + 12.0, h));
    if x1 <= x0 + 1 || y1 <= y0 + 1 {
        return None;
    }
    for (s, ground) in mold.grounds.iter_mut().zip([0u8, 255]) {
        s.ground([ground; 3]);
        // Its shadow's from its foot on the wall out to where its front's falls, and softer the further.
        for i in 0..14 {
            let ((sin, cos), r) = ((i as f32 * 2.4).sin_cos(), (i as f32 / 14.0).sqrt() * 3.4);
            s.fill(&pulled(&shadow, cap * FALLS.0 + sin * r, cap * FALLS.1 + cos * r), &Map::ID, faint([14, 26, 22], 0.062));
        }
        s.stand(&r, &eye, (at, [0.0; 3], cap), DEEP, &mold.side, |spot| {
            let rough = 0.93 + 0.12 * cloud(at[0] + spot.u * cap * 1.7, spot.v * cap * 1.7, 90.0);
            bytes(film(by(cast_light(spot.n), rough)))
        });
    }
    let (dark, bright) = (mold.grounds[0].pixels(), mold.grounds[1].pixels());
    let sheet = Sheet::new(x1 - x0, y1 - y0, |px, py| {
        let i = ((py + y0) * w + px + x0) * 4;
        // What's behind it shows as much as white's lighter than black there.
        let clear: f32 = (0..3).map(|c| f32::from(bright[i + c]) - f32::from(dark[i + c])).sum::<f32>() / 765.0;
        let a = (1.0 - clear).clamp(0.0, 1.0);
        let c = |n: usize| if a > 0.004 { (f32::from(dark[i + n]) / a).min(255.0) as u8 } else { 0 };
        ([c(2), c(1), c(0)], a)
    });
    Some(Cel { sheet, at: [x0 as f32 / k, y0 as f32 / k, (x1 - x0) as f32 / k, (y1 - y0) as f32 / k] })
}

// --- The hand --------------------------------------------------------------------------------------------------------------------------------

/// How far `p` is from the way `a` to `b`.
fn off(p: V3, a: V3, b: V3) -> f32 {
    let (d, e) = (sub(p, a), sub(b, a));
    let k = (dot(d, e) / dot(e, e).max(1e-6)).clamp(0.0, 1.0);
    let q = sub(d, by(e, k));
    dot(q, q).sqrt()
}

/// Two things run together, `k` of them.
fn melt(a: f32, b: f32, k: f32) -> f32 {
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}

/// How far `p` is outside a hand in a rubber glove, on a knob whose middle's at nothing; and whether that's the glove or the coat's sleeve.
fn hand(p: V3) -> (f32, bool) {
    // It's somebody's who stands behind the bench: the arm comes from there, and the knuckles are towards us.
    let (s, c) = (0.485, 0.875);
    let p = [p[0] * c + p[2] * s, p[1], p[2] * c - p[0] * s];
    let sleeve = {
        let k = ((-74.0 - p[0]) / 180.0).clamp(0.0, 1.0);
        let r = 23.0 + 5.0 * k;
        let crease = 1.1 * (p[0] * 0.16 + p[1] * 0.10).sin() * (p[0] * 0.047).sin();
        ((p[1] - 9.0 + 26.0 * k).hypot(p[2]) - r - crease).max(p[0] + 74.0)
    };
    // What's far off along the arm is no nearer than that, and needn't be asked how near exactly.
    if p[0] < -104.0 {
        return (sleeve.min(-94.0 - p[0]), false);
    }
    let wrist = off(p, [-26.0, 11.0, 0.0], [-60.0, 9.0, 0.0]) - 15.0;
    // The cuff, wider and wider, with a rolled edge.
    let cuff = if p[0] > -32.0 {
        p[0] + 40.0
    } else {
        let k = ((-46.0 - p[0]) / 44.0).clamp(0.0, 1.0);
        let r = (p[1] - 9.0).hypot(p[2]);
        let rim = (p[0] + 90.0).hypot(r - 28.5) - 3.0;
        (r - 16.5 - 12.0 * k * k.sqrt()).max(p[0] + 46.0).max(-90.0 - p[0]).min(rim)
    };
    let glove = if p[0] < -52.0 {
        wrist.min(-40.0 - p[0])
    } else {
        // Four fingers, side by side, over the knob and down its far side.
        let z = ((p[2] / 11.5 - 0.5).round().clamp(-2.0, 1.0) + 0.5) * 11.5;
        let bent = 1.5 * (z / 11.5).abs();
        let chain = [([4.0, 16.0], [22.0 - bent, 12.5]), ([22.0 - bent, 12.5], [25.0 - bent, -4.0]), ([25.0 - bent, -4.0], [15.0, -14.0])];
        let fingers = chain.iter().map(|([ax, ay], [bx, by])| off(p, [*ax, *ay, z], [*bx, *by, z])).fold(f32::MAX, f32::min) - 7.0;
        let q = [(p[0] + 11.0).abs() - 11.0, (p[1] - 11.0 - p[0] * 0.05).abs() - 2.0, p[2].abs() - 13.0];
        let out = q.map(|v| v.max(0.0));
        let palm = dot(out, out).sqrt() + q[0].max(q[1]).max(q[2]).min(0.0) - 10.0;
        let thumb = (off(p, [-24.0, 6.0, 15.0], [-7.0, -3.0, 25.0]) - 8.0).min(off(p, [-7.0, -3.0, 25.0], [6.0, -5.0, 23.0]) - 7.0);
        melt(melt(palm, fingers, 5.0), melt(melt(palm, wrist, 12.0), thumb, 7.0), 3.0)
    };
    let glove = melt(glove, cuff, 6.0);
    if sleeve < glove { (sleeve, false) } else { (glove, true) }
}

/// The middle of the pump's knob, when it's down.
const KNOB: V3 = [PUMP[0], PUMP[1] + BARREL + 34.0, PUMP[2]];

/// The pump's rod and its knob, as a thing to be moved up and down.
fn handle(shot: &Shot, k: f32) -> Cel {
    let ((l, t), (r, b)) = (shot.at(add(KNOB, [-24.0, 24.0, 0.0])), shot.at(add(KNOB, [40.0, -126.0, 0.0])));
    let mut plate = Plate::new([l, t, r, b], k, 2);
    plate.lathe(shot, &Pose::at(add(KNOB, [0.0, -124.0, 0.0])), &[&[(4.6, 0.0), (4.6, 112.0)], &[(8.0, 108.0), (9.0, 111.0), (8.0, 114.0)]], 16, |hit| solid(hit.metal(STEEL)));
    plate.ball(shot, KNOB, 15.0, |hit| solid(hit.paint(color([70, 36, 22]), 1.4)));
    plate.cel()
}

/// The hand on it, taken a few rows at a time: it's looked for along the way each pixel looks, and each is a step or thirty.
struct Arm {
    plate: Plate,
    row: usize,
}

impl Arm {
    fn new(shot: &Shot, k: f32) -> Arm {
        let ((l, t), (r, b)) = (shot.at(add(KNOB, [-250.0, 46.0, 0.0])), shot.at(add(KNOB, [40.0, -58.0, 0.0])));
        Arm { plate: Plate::new([l, t, r, b], k, 1), row: 0 }
    }

    /// So many more rows of eight pixels; whether there were any left.
    fn step(&mut self, shot: &Shot, rows: usize) -> bool {
        let Arm { plate, row } = self;
        if *row >= plate.h {
            return false;
        }
        let from = sub(shot.from, KNOB);
        let (rubber, cloth) = (color([112, 40, 30]), color([232, 228, 214]));
        for y in (*row..(*row + rows * 8).min(plate.h)).step_by(8) {
            for x in (0..plate.w).step_by(8) {
                // Where there's nothing of it for four pixels round isn't looked at closer.
                let way = unit(shot.ray(plate.left + (x as f32 + 4.0) / plate.k, plate.top + (y as f32 + 4.0) / plate.k));
                let (mut far, end) = (-dot(from, way) - 60.0, -dot(from, way) + 210.0);
                let any = loop {
                    let d = hand(add(from, by(way, far))).0 - 6.5 / plate.k;
                    if d < 0.0 {
                        break true;
                    }
                    far += d.max(1.0);
                    if far > end {
                        break false;
                    }
                };
                if !any {
                    continue;
                }
                for (u, v) in (y..(y + 8).min(plate.h)).flat_map(|v| (x..(x + 8).min(plate.w)).map(move |u| (u, v))) {
                    let way = unit(shot.ray(plate.left + (u as f32 + 0.5) / plate.k, plate.top + (v as f32 + 0.5) / plate.k));
                    let mut far = -dot(from, way) - 60.0;
                    // How near the way there comes to it says how much of its edge is there.
                    let (mut least, mut near, mut hit) = (f32::MAX, from, None);
                    for _ in 0..34 {
                        let p = add(from, by(way, far));
                        let (d, glove) = hand(p);
                        if d < 0.12 {
                            hit = Some((p, glove));
                            break;
                        }
                        if d < least {
                            (least, near) = (d, p);
                        }
                        far += d * 0.92;
                        if far > -dot(from, way) + 210.0 {
                            break;
                        }
                    }
                    let edge = (0.75 - least * plate.k).clamp(0.0, 1.0);
                    let much = if hit.is_some() { 1.0 } else { edge };
                    let Some((p, glove)) = hit.or_else(|| (edge > 0.02).then(|| (near, hand(near).1))) else { continue };
                    let d = hand(p).0;
                    let n = unit(std::array::from_fn(|i| hand(add(p, std::array::from_fn(|j| if i == j { 0.6 } else { 0.0 }))).0 - d));
                    let at = Hit { at: add(p, KNOB), n, eye: by(way, -1.0) };
                    // Creases are dark: what's near something else gets less of what's round.
                    let open = (0.45 + 0.55 * smooth(hand(add(p, by(n, 7.0))).0 / 7.0)).min(1.0);
                    let c = film(by(if glove { at.paint(rubber, 1.1) } else { at.paint(cloth, 0.0) }, open));
                    plate.px[v * plate.w + u] = [c[0] * much, c[1] * much, c[2] * much, much];
                }
            }
        }
        *row += rows * 8;
        true
    }
}

/// The hand, and its shadow.
struct Hand {
    held: Cel,
    dark: Option<Cel>,
}

/// What thin air has in it.
fn mist() -> Sheet {
    Sheet::new(128, 128, |x, y| ([214, 228, 216], (cloud(x as f32, y as f32, 128.0) * 1.7 - 0.55).clamp(0.0, 1.0)))
}

/// A picture's shadow: how much of it there is, spread out by `r` pixels, and dark.
fn shadow_of(cel: &Cel, r: usize) -> Cel {
    let (w, h) = (cel.sheet.w + 4 * r, cel.sheet.h + 4 * r);
    let mut a = vec![0.0f32; w * h];
    for y in 0..cel.sheet.h {
        for x in 0..cel.sheet.w {
            a[(y + 2 * r) * w + x + 2 * r] = f32::from(cel.sheet.px[y * cel.sheet.w + x][3]) / 255.0;
        }
    }
    let share = 1.0 / (2 * r + 1) as f32;
    for _ in 0..2 {
        for across in [true, false] {
            let was = a.clone();
            let (n, m, step, next) = if across { (h, w, 1, w) } else { (w, h, w, 1) };
            for i in 0..n {
                let mut sum = 0.0;
                for j in 0..m + r {
                    if j < m {
                        sum += was[i * next + j * step];
                    }
                    if j > 2 * r {
                        sum -= was[i * next + (j - 2 * r - 1) * step];
                    }
                    if j >= r {
                        a[i * next + (j - r) * step] = sum * share;
                    }
                }
            }
        }
    }
    let k = cel.at[2] / cel.sheet.w as f32;
    let sheet = Sheet::new(w, h, |x, y| ([18, 30, 25], a[y * w + x]));
    let out = 2.0 * r as f32 * k;
    Cel { sheet, at: [cel.at[0] - out, cel.at[1] - out, w as f32 * k, h as f32 * k] }
}

// --- The film --------------------------------------------------------------------------------------------------------------------------------

/// When things are, in the film's own pictures: the first of the words, the splice, and the label.
const WORDS: u32 = 11;
const SPLICE: u32 = 108;
const LABEL: u32 = 123;
/// How many of them the beginning of the roll is, where there's only light on it.
const LEADER: u32 = 9;
/// And in seconds: the hand comes; and it pumps, four times, each this long.
const HAND: f32 = 0.80;
const STROKES: f32 = 1.2;
const STROKE: f32 = 0.80;
/// How many times a second the clock's on each foot; when it sets off, and when it goes over.
const STAMPS: f32 = 5.3;
const OFF: f32 = 4.7;
const OVER: f32 = 6.65;
/// How long after that it's on its side.
const DOWN: f32 = 1.35;
/// When a pin goes.
const SLIPS: f32 = 1.05;

/// How far up the pump's handle is, and how much air's left in the jar, `t` seconds in.
fn pumping(t: f32) -> (f32, f32) {
    let at = (t - STROKES) / STROKE;
    if at < 0.0 {
        return (0.0, 1.0);
    }
    let i = at.floor().min(3.0);
    let k = (at - i).clamp(0.0, 1.0);
    let up = smooth(k / 0.52);
    (up - smooth((k - 0.60) / 0.30), 1.0 - (i + up) / 4.0)
}

/// How the label is in the `i`th picture since it came in: how far to the left of its place, and how crooked; and how far to the left of its
/// end the hand is that brings it, lets go of it, and comes back to put it straight.
fn brought(i: u32) -> (f32, f32, f32) {
    let part = |from: f32, long: f32| ((i as f32 - from) / long).clamp(0.0, 1.0);
    let straight = out(part(23.0, 3.0));
    let aside = 306.0 * (1.0 - part(0.0, 10.0)).powi(2) + 7.0 * (1.0 - straight);
    let back = 128.0 * smooth(part(12.0, 5.0)) - 112.0 * smooth(part(18.0, 5.0)) + 190.0 * smooth(part(29.0, 8.0)) - 44.0;
    (aside, 0.06 * (1.0 - straight), back)
}

/// Where the camera is until the splice.
fn far_off() -> Shot {
    Shot::new([0.0, 150.0, 0.0], 1.0, (320.0, 256.0))
}

/// One of the times the camera's been set up, and what's made for it, a step at a time.
struct Take {
    shot: Shot,
    w: usize,
    h: usize,
    k: f32,
    close: bool,
    set: bool,
    /// Which of `JOBS` it's at, and which go of that.
    job: usize,
    go: usize,
    room: Vec<[u8; 4]>,
    /// The box the name's in.
    name: [f32; 4],
    glass: Option<Pane>,
    /// The jar, as a shape in the picture; and as much of the block and its plate as there is of them in front of the wall.
    jar: Path,
    stood: [Path; 2],
    /// The clock, as it stands in each of `STANDS`, each with the way back from there to how it stands straight; and its shadow.
    clocks: [Option<(Cel, Map)>; STANDS.len()],
    shadow: Option<Cel>,
    /// Which side it goes over to: 1 is the right.
    side: f32,
    /// How far down the block goes: further on a set, for the name on it to be as big as can be read there.
    low: f32,
    /// What's half done.
    half: Option<Plate>,
}

/// Something there is to make for a take.
#[derive(Clone, Copy)]
enum Job {
    Ground,
    Stand(Standing),
    Name,
    /// The jar's far side, and its near one.
    Far,
    Near,
    /// The clock as it is in one of `STANDS`.
    Clock(usize),
}

/// All there is, what's wanted first first, and in how many goes, from afar and from close to, for none to take long. One of the clocks does
/// for all of them until they're there; and there's a picture once the first `ENOUGH` jobs are done.
const JOBS: [(Job, [usize; 2]); 13] = [
    (Job::Ground, [5, 6]),
    (Job::Stand(Standing::Left), [1, 2]),
    (Job::Stand(Standing::Right), [1, 2]),
    (Job::Stand(Standing::Plate), [1, 3]),
    (Job::Stand(Standing::Pump), [1, 1]),
    (Job::Name, [1, 1]),
    (Job::Far, [2, 4]),
    (Job::Near, [3, 5]),
    (Job::Clock(1), [4, 6]),
    (Job::Clock(0), [4, 6]),
    (Job::Clock(2), [4, 6]),
    (Job::Clock(3), [4, 6]),
    (Job::Clock(4), [4, 6]),
];
const ENOUGH: usize = 9;

/// How the clock stands in each picture there is of it: how far round it's turned, and how far over it leans. Shaken, it's one of the first
/// `SHAKEN`; the rest are how it's lit as it slides down the glass, and on its side.
const STANDS: [(f32, f32); 5] = [(-0.19, 0.0), (-0.06, 0.0), (0.09, 0.0), (-0.10, 0.50), (-0.17, FLAT)];
const SHAKEN: usize = 3;

impl Take {
    fn new(w: usize, h: usize, close: bool, set: bool, side: f32) -> Take {
        let shot = if set {
            Shot::new([JAR, 150.0, 0.0], 1.16, (478.0, 238.0))
        } else if close {
            Shot::new([JAR, 150.0, 0.0], 1.22, (470.0, 218.0))
        } else {
            far_off()
        };
        let outline = jar_outline().concat();
        let edge = |s: f32| outline.iter().map(move |p| shot.at([JAR + p.0 * s, PLATE + p.1, 0.0]));
        let jar = Path::of(edge(1.0).chain(edge(-1.0).collect::<Vec<_>>().into_iter().rev()).collect());
        let floor = shot.at([0.0, 0.0, BACK]).1;
        let top = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, z)| shot.at([JAR + x * (BLOCK[0] - 6.0), BLOCK[1], z * (BLOCK[2] - 1.0)]));
        let rim: Vec<P> = (0..72).map(|i| (i as f32 / 72.0 * TAU).sin_cos()).map(|(x, z)| shot.at([JAR + x * (WIDTH + 15.0), PLATE - 1.0, z * (WIDTH + 15.0)])).collect();
        let stood = [Path::of(higher(&top, floor)), Path::of(higher(&rim, floor))];
        Take { shot, w, h, k: h as f32 / 480.0, close, set, job: 0, go: 0, room: vec![[0, 0, 0, 255]; w * h], name: [0.0; 4], glass: None, jar, stood, clocks: [const { None }; STANDS.len()], shadow: None, side, low: if set { -50.0 } else { 0.0 }, half: None }
    }

    /// Whether there's enough of it for a picture.
    fn enough(&self) -> bool {
        self.job >= ENOUGH
    }

    /// The next go at it, if there's any left.
    fn step(&mut self, face: &Stage) -> bool {
        let Take { w, h, k, close, side, low, .. } = *self;
        // The pump's gone after the splice, and nobody sees the clock lean before that.
        while matches!(JOBS.get(self.job), Some((Job::Stand(Standing::Pump), _)) if close) || matches!(JOBS.get(self.job), Some((Job::Clock(SHAKEN..), _)) if !close) {
            self.job += 1;
        }
        let Some(&(job, goes)) = JOBS.get(self.job) else { return false };
        let goes = goes[usize::from(close && !self.set)];
        let go = self.go;
        (self.job, self.go) = if go + 1 < goes { (self.job, go + 1) } else { (self.job + 1, 0) };
        let shot = &self.shot;
        match job {
            Job::Ground => {
                // The bench is dearer than the wall: less of it at a time.
                let parts: &[usize] = if goes > 5 { &[0, 26, 52, 76, 84, 92] } else { &[0, 28, 56, 80, 90] };
                let row = |go: usize| parts.get(go).map_or(h, |part| part * h / 200 * 2);
                ground(&mut self.room, shot, (w, k), (row(go), row(go + 1)), close);
            }
            Job::Stand(what) => standing(&mut self.room, shot, (w, k), what, low, (go, goes)),
            Job::Name => self.name = name(&mut self.room, shot, w, low),
            Job::Far | Job::Near => {
                let near = matches!(job, Job::Near);
                let mut plate = self.half.take().unwrap_or_else(|| glass_room(shot, k));
                plate.part(go, goes);
                glass(&mut plate, shot, near);
                if go + 1 < goes {
                    self.half = Some(plate);
                } else if near {
                    self.glass = Some(plate.pane(w, h));
                } else {
                    plate.over(&mut self.room, w);
                }
            }
            Job::Clock(which) => {
                let (yaw, lean) = STANDS[which.min(STANDS.len() - 1)];
                let stance = Stance::leant(lean, -WALK);
                let (yaw, roll) = if lean > 0.0 { (yaw * side, -lean * side) } else { (yaw, 0.0) };
                let middle = add([JAR, PLATE + HIGH, 4.0], [stance.x * side, stance.y, 0.0]);
                let straight = Pose::turned([0.0; 3], yaw, roll);
                let pose = Pose { at: sub(middle, straight.way([0.0, HIGH, 0.0])), ..straight };
                let mut plate = self.half.take().unwrap_or_else(|| clock_room(shot, k, &pose));
                if go + 1 < goes {
                    plate.part(go, goes - 1);
                    clock_body(&mut plate, shot, &pose, face);
                    clock_bells(&mut plate, shot, &pose);
                    self.half = Some(plate);
                } else {
                    let clock = plate.cel();
                    self.shadow.get_or_insert_with(|| shadow_of(&clock, (5.0 * k).ceil() as usize));
                    self.clocks[which] = Some((clock, stance.map(shot, side).inverse()));
                }
            }
        }
        true
    }

    /// The clock standing as in the `i`th of `STANDS`, or as near to that as there is.
    fn clock(&self, i: usize) -> Option<&(Cel, Map)> {
        self.clocks.get(i).and_then(Option::as_ref).or(self.clocks[1].as_ref())
    }
}

/// How the clock is in one of the film's pictures: which of `STANDS` it's nearest to, how much of the way over it is, and what's happened to
/// it since it stood straight in the middle of the plate.
#[derive(Clone, Copy)]
struct Shake {
    stand: usize,
    over: f32,
    /// How far off the plate it is.
    up: f32,
    m: Map,
}

/// How far to one side the clock walks before it goes over to the other; and how far over it is once it's flat on its side, on its drum
/// and its lower bell.
const WALK: f32 = 26.0;
const FLAT: f32 = 1.466;

/// Where the clock's middle is, from where that is when it stands in the middle of the plate, in units; and how far over it leans, all of it
/// towards the side it goes over to.
#[derive(Clone, Copy)]
struct Stance {
    x: f32,
    y: f32,
    lean: f32,
    /// How far off the plate it's jumped.
    up: f32,
}

impl Stance {
    /// Leaning so far on one foot, the middle of the two at `x`: as low as that lets it be, and no further over than the glass is, which it
    /// slides down with its feet going out from under it.
    fn leant(lean: f32, x: f32) -> Stance {
        let (s, c) = lean.abs().sin_cos();
        let foot = 54.0;
        let way = lean.signum();
        // How far to the side it reaches: its drum, the rim, the shoulder and the knob of its bell, and its hammer.
        let reach = [(74.0, 50.0), (80.0, 64.0), (68.0, 99.0), (16.0, 116.0)].iter().map(|(right, up)| right * c + up * s).fold(DRUM + 3.0, f32::max);
        let free = x + way * (foot * (1.0 - c) + HIGH * s);
        Stance { x: if lean > 0.0 { free.min(WIDTH - reach) } else { free.max(reach - WIDTH) }, y: (foot * s + HIGH * c).max(DRUM + 3.0) - HIGH, lean, up: 0.0 }
    }

    fn map(&self, shot: &Shot, side: f32) -> Map {
        let [x, y, near] = shot.sees([JAR, PLATE + HIGH, 4.0]);
        let k = shot.zoom * near;
        Map::turn(self.lean * side).about((x, y)).then(Map::shift(self.x * side * k, -(self.y + self.up) * k))
    }
}

/// Jumping from one foot to the other: leaning so far each way, and so high in between, the middle of the two at `x`.
fn jumping(t: f32, lean: f32, up: f32, x: f32) -> Stance {
    let (stamp, between) = (t * STAMPS * TAU).sin_cos();
    Stance { up: up * between * between, ..Stance::leant(stamp * lean, x) }
}

/// How the clock stands `t` seconds in, once it can't be heard: it jumps higher and higher, walks, goes over against the glass, slides down
/// that, and is on its side.
fn tantrum(t: f32) -> Stance {
    let fury = smooth((t - OFF) / (OVER - OFF));
    let since = t - OVER;
    if since < 0.0 {
        return jumping(t, lerp(0.028, 0.125, fury), lerp(2.5, 13.0, fury), -WALK * smooth((t - OFF) / (OVER - OFF - 0.2)));
    }
    let (stamp, between) = (t * STAMPS * TAU).sin_cos();
    let part = |from: f32, long: f32| ((since - from) / long).clamp(0.0, 1.0);
    // It hangs on one foot, and over it goes; down the glass a jerk at a time; and then all the way.
    let mut lean = 0.125 + 0.035 * smooth(part(0.0, 0.18)) + 0.26 * part(0.15, 0.25).powi(2) - 0.05 * (part(0.40, 0.16) * PI).sin();
    lean += [0.52, 0.70, 0.86].iter().map(|from| 0.055 * smooth(part(*from, 0.07))).sum::<f32>();
    lean += (FLAT - 0.585) * part(DOWN - 0.32, 0.32).powi(2);
    // It lands, and once more; and rocks on its side for as long as it's at it.
    let on = part(DOWN + 0.28, 0.1);
    lean -= 0.13 * (part(DOWN, 0.17) * PI).sin() + 0.035 * (part(DOWN + 0.17, 0.11) * PI).sin() + on * 0.10 * stamp.abs();
    Stance { up: on * 5.0 * between * between, ..Stance::leant(lean, -WALK) }
}

/// A letter of the words, up on the wall: its picture, and where the pin at its top right is.
struct Pinned {
    cel: Cel,
    pin: P,
}

/// The two halves of what the words are, each letter its own; and the label.
struct Words {
    /// What's still to be cast, the last first: which half it's in, its letter, and where it goes. And what they're cast with, until they all are.
    left: Vec<(usize, Letter, P)>,
    /// How many there are, and how many of them are the first half's.
    all: usize,
    before: usize,
    mold: Option<Mold>,
    cap: f32,
    halves: [Vec<Pinned>; 2],
    /// Which of the first half's letters are the last of their lines.
    ends: Vec<usize>,
    /// The box the first half's in.
    first: [f32; 4],
    label: Vec<Rc<Word>>,
}

/// What's to be read is where every TV shows it.
const TITLE: Rect = safe::title(640, 480);
/// Where the words begin, with room for the projector to shake them; and how much room there is for them, beside the jar and over the pump.
const FROM: P = (TITLE.x as f32 + 3.0, TITLE.y as f32 + 4.0);
const ROOM: P = (243.0, 236.0);

impl Words {
    fn new(w: usize, h: usize) -> Words {
        let halves = [t::BELL_1.t(), t::BELL_2.t()];
        // As big as they go, in as many lines as that takes.
        let mut cap = 46.0f32;
        let lines = loop {
            let lines = halves.map(|half| wrapped(&GOTHIC, half, ROOM.0 / cap, 0.035));
            let many = lines.iter().map(Vec::len).sum::<usize>() as f32;
            let widest = lines.iter().flatten().map(|l| l.wide * cap).fold(0.0, f32::max);
            if (widest <= ROOM.0 && many * cap * 1.34 <= ROOM.1 + cap * 0.34) || cap < 9.0 {
                break lines;
            }
            cap -= 1.0;
        };
        let (x, mut y) = FROM;
        let wide = lines[0].iter().map(|l| l.wide * cap).fold(0.0, f32::max);
        let first = [x, y, x + wide + cap * FALLS.0, y + lines[0].len() as f32 * cap * 1.34 - cap * 0.2];
        let (mut left, mut ends) = (Vec::new(), Vec::new());
        for (half, lines) in lines.iter().enumerate() {
            for line in lines {
                left.extend(line.letters.iter().map(|l| (half, l.clone(), (x + l.x * cap, y))));
                y += cap * 1.34;
                if half == 0 && !left.is_empty() {
                    ends.push(left.len() - 1);
                }
            }
        }
        left.reverse();
        let (all, before) = (left.len(), left.iter().filter(|l| l.0 == 0).count());
        let side = Finish::new(|x, y| bytes(film(by(cast_light([x, y, -(1.0 - x * x - y * y).max(0.0).sqrt()]), 0.8))));
        let mold = Some(Mold { grounds: [Stage::new(w, h), Stage::new(w, h)], side });
        Words { left, all, before, mold, cap, halves: [Vec::new(), Vec::new()], ends, first, label: wrapped(&PLAIN, t::BELL_UNDER.t(), 18.5, 0.02) }
    }

    /// One more letter, if there's one left of the first `many`; whether there was.
    fn step(&mut self, many: usize) -> bool {
        let Some(mold) = &mut self.mold else { return false };
        if self.all - self.left.len() >= many {
            return false;
        }
        if let Some((half, letter, at)) = self.left.pop() {
            if let Some(cel) = plaster(mold, &letter.path, at, self.cap) {
                let [_, top, right, _] = letter.path.bounds();
                self.halves[half].push(Pinned { cel, pin: (at.0 + (right - 0.10) * self.cap, at.1 + (top + 0.10) * self.cap) });
            }
            return true;
        }
        self.mold = None;
        false
    }

    /// One of the letters where it is in the film's `n`th picture, `t` seconds in, with `air` for it to be shaken by.
    fn letter(&self, s: &mut Stage, (half, i): (usize, usize), l: &Pinned, (n, t): (u32, f32), air: f32, turn: u32) {
        let of = |what: u32| (chance(n * 31 + i as u32, what) * 2.0 - 1.0) * air;
        let [x, y, w, h] = l.cel.at;
        // Each is put up a little too high, and is where it goes a picture later.
        let late = if half == 0 && n == WORDS + i as u32 { -7.0 } else { 0.0 };
        let mut m = Map::turn(of(3) * 0.035).about((x + w / 2.0, y + h / 2.0)).then(Map::shift(of(1) * 1.7, of(2) * 1.7 + late));
        // One of them loses a pin to the noise, and hangs by the other from then on.
        if half == 0 && !self.ends.is_empty() && self.ends[turn as usize % self.ends.len()] == i && t > SLIPS {
            m = m.then(Map::turn(-0.27 * (1.0 - rung(t - SLIPS, 2.3, 2.6))).about(l.pin));
        }
        l.cel.lay(s, &m, 1.0);
    }
}

/// The film: what's in front of the camera, and the last picture taken of it.
struct Reel {
    w: usize,
    h: usize,
    /// Whether it's a set's: the jar and the sound of it, and nothing else.
    set: bool,
    turn: u32,
    /// What's on the clock's face.
    face: Option<Stage>,
    takes: [Option<Take>; 2],
    words: Option<Words>,
    /// The pump's rod and knob; the hand, and as much of it as there is until it's done.
    rod: Option<Cel>,
    arm: Option<Arm>,
    hand: Option<Hand>,
    /// What there is in the jar while its air gets thinner.
    mist: Option<Sheet>,
    /// The picture as it was taken, and as it's projected.
    neg: Stage,
    print: Vec<u8>,
    /// Which of the film's pictures is begun on the negative, which is all there, and which is printed.
    begun: Option<u32>,
    taken: Option<u32>,
    frame: Option<u32>,
    /// Whether there's been time to spare since that was printed.
    spare: bool,
}

impl Reel {
    fn new(w: usize, h: usize, set: bool, turn: u32) -> Reel {
        Reel { w, h, set, turn, face: None, takes: [None, None], words: None, rod: None, arm: None, hand: None, mist: None, neg: Stage::new(w, h), print: Vec::new(), begun: None, taken: None, frame: None, spare: false }
    }

    /// Between one of the film's pictures and the next there's time for one more of the things that'll be needed, and for some of the next
    /// picture; until the hand's come, all of it goes to the things.
    fn ahead(&mut self, n: u32) {
        let first = !std::mem::replace(&mut self.spare, true);
        if (first || self.taken == Some(n + 1) || (n as f32) < HAND * RATE) && self.more(n) {
            return;
        }
        if self.begun != Some(n + 1) {
            self.begin(n + 1);
        } else if self.taken != Some(n + 1) {
            self.finish(n + 1);
        }
    }

    /// One more of the things that'll be needed after the film's `n`th picture; whether there was one.
    fn more(&mut self, n: u32) -> bool {
        // Who comes in after the splice has no need of what was before it.
        if self.set || n < SPLICE { !self.made() } else { self.takes[1].as_mut().zip(self.face.as_ref()).is_some_and(|(take, face)| take.step(face)) }
    }

    /// Makes one more of them, the first wanted first, and says whether there was nothing left to.
    fn made(&mut self) -> bool {
        let (w, h, side) = (self.w, self.h, self.side());
        let Some(face) = &self.face else {
            self.face = Some(dial(self.turn, self.set));
            return false;
        };
        if self.set {
            let take = self.takes[1].get_or_insert_with(|| Take::new(w, h, true, true, side));
            return take.enough() || !take.step(face);
        }
        if self.mist.is_none() {
            self.mist = Some(mist());
            return false;
        }
        let first = self.takes[0].get_or_insert_with(|| Take::new(w, h, false, false, side));
        if !first.enough() {
            return !first.step(face);
        }
        if self.rod.is_none() {
            self.rod = Some(handle(&first.shot, first.k));
            return false;
        }
        let words = self.words.get_or_insert_with(|| Words::new(w, h));
        // The hand's wanted before the last of the letters is.
        if words.step(5) {
            return false;
        }
        if Reel::reach(&mut self.arm, &mut self.hand, first) {
            return false;
        }
        !(words.step(words.before) || first.step(face) || words.step(usize::MAX) || self.takes[1].get_or_insert_with(|| Take::new(w, h, true, false, side)).step(face))
    }

    /// A little more of the arm; once there's all of it, the hand; and then its shadow. Whether there was any of that left to do.
    fn reach(arm: &mut Option<Arm>, hand: &mut Option<Hand>, take: &Take) -> bool {
        if let Some(hand) = hand {
            let left = hand.dark.is_none();
            hand.dark.get_or_insert_with(|| shadow_of(&hand.held, (4.0 * take.k).ceil() as usize));
            return left;
        }
        let now = arm.get_or_insert_with(|| Arm::new(&take.shot, take.k));
        if !now.step(&take.shot, 2) {
            *hand = Some(Hand { held: now.plate.cel(), dark: None });
            *arm = None;
        }
        true
    }

    /// The clock in the film's `n`th picture, `open` of the time the shutter is: half as long as there is between one picture and the next.
    fn shake(&self, shot: &Shot, n: u32, open: f32) -> Shake {
        let t = (n as f32 + open * 0.5) / RATE;
        let k = shot.zoom / 1500.0;
        let who = self.turn.wrapping_mul(97) ^ (n * 2);
        let of = |what: u32| chance(who, what) * 2.0 - 1.0;
        // Its ringing's faster than the film: there and back while the shutter's open.
        let buzz = |what: u32| lerp(chance(who, what), chance(who + 1, what), open) * 2.0 - 1.0;
        let hop = of(3).max(0.0) * 5.0;
        let stance = if n >= SPLICE && !self.set { tantrum(t) } else { jumping(t, 0.028, 2.5, 0.0) };
        let over = (stance.lean / FLAT).clamp(0.0, 1.0);
        let still = 1.0 - 0.2 * over;
        let m = Map::turn(of(4) * 0.030 * still + buzz(6) * 0.014)
            .about(shot.at([JAR, PLATE + HIGH * (1.0 - smooth(over * 3.0)), 20.0]))
            .then(Map::shift((of(1) * 1.6 + buzz(7) * 1.4) * k, (of(2) - hop * still + buzz(8)) * k))
            .then(stance.map(shot, self.side()));
        let stand = if stance.lean > 0.95 { 4 } else if stance.lean > 0.26 { 3 } else { (chance(who, 5) * SHAKEN as f32) as usize % SHAKEN };
        Shake { stand, over, up: stance.up, m }
    }

    /// How far up the pump's handle is in the film's `n`th picture, and how much air's left in the jar.
    fn pumped(&self, n: u32) -> (f32, f32) {
        if self.set { (0.0, 1.0) } else if n >= SPLICE { (0.0, 0.0) } else { pumping(n as f32 / RATE) }
    }

    /// Which side the clock goes over to.
    fn side(&self) -> f32 {
        if self.turn.is_multiple_of(2) { -1.0 } else { 1.0 }
    }

    /// The film's `n`th picture, printed.
    fn show(&mut self, n: u32) {
        // Nothing but light takes no time to draw; and where there's none between the film's pictures, as few as there are has to do.
        let more = if self.frame.is_none() { 0 } else if !std::mem::replace(&mut self.spare, false) { if n < LEADER { 3 } else { 2 } } else { u32::from(n < LEADER) };
        for _ in 0..more {
            self.more(n);
        }
        if self.begun != Some(n) {
            self.begin(n);
        }
        if self.taken != Some(n) {
            self.finish(n);
        }
        self.print(n, self.pumped(n).1);
        self.frame = Some(n);
    }

    /// All that the film's `n`th picture needs, if it isn't made yet; and what of it there is.
    fn ready(&mut self, n: u32) -> &Take {
        let (w, h, side) = (self.w, self.h, self.side());
        let set = self.set;
        let close = n >= SPLICE || set;
        let take = self.takes[usize::from(close)].get_or_insert_with(|| Take::new(w, h, close, set, side));
        let face = self.face.get_or_insert_with(|| dial(self.turn, set));
        while !take.enough() && take.step(face) {}
        if !self.set && n >= WORDS {
            let words = self.words.get_or_insert_with(|| Words::new(w, h));
            let many = if close { usize::MAX } else { (n - WORDS + 1) as usize };
            while words.step(many) {}
        }
        if !close {
            self.rod.get_or_insert_with(|| handle(&take.shot, take.k));
        }
        while !close && n as f32 >= HAND * RATE && Reel::reach(&mut self.arm, &mut self.hand, take) {}
        take
    }

    /// Where the clock is in the film's `n`th picture as the shutter opens, as it closes, and in between, as often as leaves no more than a
    /// few pixels from one to the next.
    fn shakes(&self, shot: &Shot, n: u32) -> Vec<Shake> {
        let ends = [0.0, 1.0].map(|open| self.shake(shot, n, open).m);
        let far = [(-70.0, 20.0), (70.0, 20.0), (0.0, 190.0)].map(|(x, y)| shot.at([JAR + x, PLATE + y, 0.0])).map(|p| (ends[0].at(p), ends[1].at(p))).map(|(a, b)| (a.0 - b.0).hypot(a.1 - b.1)).into_iter().fold(0.0, f32::max);
        let many = ((far / 3.0).ceil() as usize).clamp(2, 6);
        (0..many).map(|i| self.shake(shot, n, i as f32 / (many - 1) as f32)).collect()
    }

    /// Takes the film's `n`th picture, as far as what's behind the clock and the sound it makes.
    fn begin(&mut self, n: u32) {
        (self.begun, self.taken) = (Some(n), None);
        if n < LEADER {
            leader(&mut self.neg, n, self.turn);
            return;
        }
        let t = n as f32 / RATE;
        let close = n >= SPLICE || self.set;
        let shot = self.ready(n).shot;
        let now = self.shake(&shot, n, 0.0);
        let Some(take) = &self.takes[usize::from(close)] else { return };
        let (_, air) = self.pumped(n);
        let zoom = shot.zoom / 1500.0;
        let s = &mut self.neg;
        s.pixels_mut().copy_from_slice(take.room.as_flattened());

        // The clock's shadow on the wall, as far down as the wall goes, and the dark under it.
        let floor = shot.at([0.0, 0.0, BACK]).1;
        if let Some(shadow) = &take.shadow {
            let c = [JAR, PLATE + HIGH, 0.0];
            let (from, to) = (shot.at(c), shot.at(add(c, by(sub(c, LAMP), -BACK / LAMP[2]))));
            shadow.above(s, &now.m.then(Map::shift(to.0 - from.0, to.1 - from.1)), floor, 0.55);
            // The jar's plate and the block are in front of the wall, and have none of it.
            for path in &take.stood {
                s.each(path, &Map::ID, How::Over, |x, y| {
                    let at = (y * take.k) as usize * take.w + (x * take.k) as usize;
                    let [b, g, r, _] = take.room.get(at).copied().unwrap_or_default();
                    ([r, g, b], 1.0)
                });
            }
        }
        let under = now.m.at(shot.at([JAR, PLATE + HIGH, -4.0]));
        let under = (under.0 + 8.0 * zoom, shot.at([JAR, PLATE, -4.0]).1);
        let (rx, ry) = (lerp(84.0, 116.0, now.over) * zoom, 21.0 * zoom);
        let dark = 0.80 - now.up * 0.03;
        s.each(&Path::ellipse(under, rx, ry), &Map::ID, How::Over, |x, y| {
            let r = ((x - under.0) / rx).hypot((y - under.1) / ry);
            ([34, 18, 8], dark * smooth(1.25 - 1.25 * r))
        });

        // Sound, as it's drawn: by hand, over the picture, a new drawing for every two of the film's.
        let bells = now.m.at(shot.at([JAR, PLATE + HIGH + DRUM + 22.0, 0.0]));
        let words = self.words.as_ref().filter(|_| n + 2 >= WORDS).map_or(take.name, |w| w.first);
        rings(s, bells, n / 2, air, self.turn, &[words, take.name], self.set);

        for (words, half) in self.words.iter().flat_map(|w| [(w, 0), (w, 1)]) {
            for (i, l) in words.halves[half].iter().enumerate().filter(|(i, _)| if half == 0 { n >= WORDS + *i as u32 } else { close }) {
                words.letter(s, (half, i), l, (n, t), air, self.turn);
            }
        }
    }

    /// And the rest of it: the hand, the clock, and what's in front of them.
    fn finish(&mut self, n: u32) {
        self.taken = Some(n);
        if n < LEADER {
            return;
        }
        let t = n as f32 / RATE;
        let close = n >= SPLICE || self.set;
        let shot = self.ready(n).shot;
        let shakes = self.shakes(&shot, n);
        let Some(take) = &self.takes[usize::from(close)] else { return };
        let (up, air) = self.pumped(n);
        let zoom = shot.zoom / 1500.0;
        let floor = shot.at([0.0, 0.0, BACK]).1;
        let s = &mut self.neg;
        if !close {
            needle(s, &shot, air, n);
        }
        if !close {
            let come = 1.0 - smooth((t - HAND) / 0.34);
            let knob = shot.at(KNOB);
            // It pulls no higher than leaves the words to be read.
            let rise = up * self.words.as_ref().map_or(70.0, |w| (knob.1 - 50.0 - w.first[3]).clamp(24.0, 70.0));
            let hole = shot.at(add(PUMP, [0.0, BARREL + 9.0, 0.0])).1;
            let arm = Map::turn(0.10 * (up - 0.4) + come * 0.12).about(knob).then(Map::shift(-come * 190.0, -rise - come * 26.0));
            if let Some(dark) = self.hand.as_ref().and_then(|h| h.dark.as_ref()) {
                dark.above(s, &Map::shift(112.0 - come * 190.0, 52.0 - rise), floor, 0.42);
            }
            if let Some(rod) = &self.rod {
                rod.above(s, &Map::shift(0.0, -rise), hole, 1.0);
            }
            if let Some(hand) = &self.hand {
                hand.held.lay(s, &arm, 1.0);
            }
        }

        // The clock's there a few times over, as anything is that shakes faster than the film goes, and its hammer's a fan, thickest where it turns
        // round.
        let hub = shot.at([JAR, PLATE + HIGH + DRUM - 4.0, 0.0]);
        for (i, shake) in shakes.iter().enumerate() {
            if i == 0 {
                for j in 0..7 {
                    let turn = Map::turn((j as f32 / 6.0 * PI).cos() * 0.50).about(hub).then(shake.m);
                    let much = if j == 0 || j == 6 { 0.66 } else { 0.26 };
                    s.fill(&Path::ribbon(&[hub, (hub.0, hub.1 - 38.0 * zoom)], |_| 4.0 * zoom), &turn, faint([196, 200, 196], much));
                    let head = (hub.0, hub.1 - 42.0 * zoom);
                    let glint = turn.at((head.0 - 3.0 * zoom, head.1 - 3.0 * zoom));
                    let paint = Paint::Round(glint, 13.0 * zoom, &[(0.0, [255, 238, 190]), (0.35, [214, 168, 84]), (1.0, [84, 48, 20])]);
                    s.fill(&Path::ellipse(head, 10.0 * zoom, 8.5 * zoom), &turn, paint.much(much));
                }
            }
            if let Some((clock, back)) = take.clock(shake.stand) {
                clock.lay(s, &back.then(shake.m), 1.0 / (i + 1) as f32);
            }
        }
        // Air that's thinned all at once has a mist in it, for as long as that takes.
        let fog = if close { 0.0 } else { smooth(up * 1.4) * (1.0 - 0.6 * smooth((up - 0.7) / 0.3)) * 0.34 };
        if fog > 0.01 {
            let [l, top, r, foot] = take.jar.bounds();
            let slide = t * 26.0;
            s.cut(&take.jar, self.mist.get_or_insert_with(mist), [l - 40.0, top - 60.0 + slide % 40.0, r - l + 80.0, foot - top + 90.0], &Map::ID, How::Over, fog);
        }
        // Glass rattles too, where there's sound to rattle it.
        let of = |what: u32| if air > 0.3 { (chance(n, what) * 3.0) as i32 - 1 } else { 0 };
        if let Some(glass) = &take.glass {
            glass.lay(s, if self.set { (0, 0) } else { (of(80), of(81)) });
        }
        if let (Some(words), Some(i)) = (self.words.as_ref().filter(|w| w.label.iter().any(|l| l.wide > 0.0)), n.checked_sub(LABEL)) {
            let (aside, crooked, back) = brought(i);
            let (left, middle) = label(s, &words.label, aside, crooked);
            // As much bigger than it was at the pump as the camera's nearer now.
            if let Some(Hand { held, dark }) = self.hand.as_ref().filter(|_| back < 160.0) {
                let (from, closer) = (far_off().at(KNOB), 1.20);
                let there = |dx: f32, dy: f32| Map::shift(-from.0 - 31.0, -from.1 + 1.0).then(Map::scale(closer, closer)).then(Map::turn(0.05)).then(Map::shift(left - back + dx, middle + dy));
                if let Some(dark) = dark {
                    dark.lay(s, &there(16.0, 22.0), 0.5);
                }
                held.lay(s, &there(0.0, 0.0), 1.0);
            }
        }
        struck(s, n);
        if !self.set {
            dirt(s, n, self.turn);
        }
    }

    /// The negative printed: never quite where the last was, its light uneven, and with its grain.
    fn print(&mut self, n: u32, loud: f32) {
        let (w, h) = (self.w, self.h);
        self.print.resize(w * h * 4, 255);
        let of = |what: u32| chance(n ^ 0x5bd1, what) * 2.0 - 1.0;
        let k = h as f32 / 480.0;
        let (dx, dy) = ((of(1) * 0.45 + of(2) * loud * 1.1) * k, (of(3) * 0.55 + of(4) * loud * 1.4) * k);
        // How far the splice has thrown it, for the three pictures that takes, and how much light comes round it.
        let (jump, light) = match n.checked_sub(SPLICE).filter(|_| !self.set) {
            Some(0) => (-0.36, 1.35),
            Some(1) => (0.12, 1.10),
            Some(2) => (-0.03, 1.0),
            _ => (0.0, 1.0),
        };
        let jump = (jump * h as f32) as i32;
        let light = light * (1.0 + of(5) * 0.012);
        let (gx, gy) = ((chance(n, 8) * 256.0) as usize, (chance(n, 9) * 256.0) as usize);
        let tile = grains();
        let (ix, iy) = (dx.floor() as i32, dy.floor() as i32);
        let across: Vec<u16> = (0..w).map(|x| (x as f32 + 0.5) / w as f32 * 2.0 - 1.0).flat_map(|v| [((1.0 - 0.16 * v.powi(4)) * light * 125.0) as u16; 4]).collect();
        // How much of each of the four pixels round a place there is in it, of 256.
        let part = |a: f32, b: f32| (a * b * 256.0) as u16;
        let (fx, fy) = (dx - dx.floor(), dy - dy.floor());
        let rest = [part(fx, 1.0 - fy), part(1.0 - fx, fy), part(fx, fy)];
        let shares = [256 - rest.iter().sum::<u16>(), rest[0], rest[1], rest[2]];
        // The dark between one picture and the next.
        let gap = h as i32 / 18;
        let from = self.neg.pixels();
        const PAD: usize = 4;
        let mut two = [vec![10u8; (w + 2 * PAD) * 4], vec![10u8; (w + 2 * PAD) * 4]];
        for (y, out) in self.print.chunks_exact_mut(w * 4).enumerate() {
            for (i, wide) in two.iter_mut().enumerate() {
                let y = y as i32 + iy + i as i32;
                let y = if jump == 0 { y.clamp(0, h as i32 - 1) } else { (y + jump).rem_euclid(h as i32 + gap) };
                if y >= h as i32 {
                    wide.fill(10);
                    continue;
                }
                let row = &from[y as usize * w * 4..][..w * 4];
                wide[PAD * 4..][..w * 4].copy_from_slice(row);
                for x in 0..PAD {
                    wide[x * 4..][..4].copy_from_slice(&row[..4]);
                    wide[(PAD + w + x) * 4..][..4].copy_from_slice(&row[(w - 1) * 4..]);
                }
            }
            let at = ((PAD as i32 + ix).clamp(0, 2 * PAD as i32 - 1) * 4) as usize;
            let v = (y as f32 + 0.5) / h as f32 * 2.0 - 1.0;
            let down = ((1.0 - 0.12 * v.powi(4)) * 256.0) as u16;
            let grain = &tile[(((y + gy) & 255) * 512 + gx) * 4..][..256 * 4];
            for (i, out) in out.chunks_mut(256 * 4).enumerate() {
                let (n, at) = (out.len(), at + i * 256 * 4);
                let (a, b) = (&two[0][at..][..n + 4], &two[1][at..][..n + 4]);
                let (across, grain) = (&across[i * 256 * 4..][..n], &grain[..n]);
                let (a, a1, b, b1) = (&a[..n], &a[4..][..n], &b[..n], &b[4..][..n]);
                for j in 0..n {
                    let v = (u16::from(a[j]) * shares[0] + u16::from(a1[j]) * shares[1] + u16::from(b[j]) * shares[2] + u16::from(b1[j]) * shares[3]) >> 8;
                    let v = (v * ((across[j] * down) >> 8)) >> 7;
                    out[j] = (v as i16 + i16::from(grain[j])).clamp(0, 255) as u8;
                }
            }
        }
        self.print.iter_mut().skip(3).step_by(4).for_each(|a| *a = 255);
    }
}

/// The beginning of the roll, that was out in the light: nothing on it but that, and the hole the laboratory punched to know it by.
fn leader(s: &mut Stage, n: u32, turn: u32) {
    let of = |what: u32| chance(turn ^ (n * 13 + 5), what);
    // Brighter and brighter, until there's a picture in it.
    let fade = 1.0 - (n + 1) as f32 / LEADER as f32;
    let slip = 110.0 * (of(1) - 0.5) + fade * 200.0;
    let (a, b, c) = (mix([255, 250, 232], [255, 232, 164], fade), mix([255, 226, 140], [250, 160, 62], fade), mix([244, 150, 56], [178, 62, 24], fade));
    s.ground(Paint::Along((-60.0 - slip * 0.3, 200.0), (660.0 - slip, 330.0), &[(0.0, a), (0.55, b), (1.0, c)]));
    if n == 1 + turn % 2 {
        let at = (452.0 + 30.0 * of(2), 150.0 + 40.0 * of(3));
        s.fill(&Path::circle((at.0 + 1.5, at.1 + 2.0), 37.0), &Map::ID, faint([120, 44, 10], 0.75));
        s.fill(&Path::circle(at, 34.0), &Map::ID, [255, 254, 246]);
    }
    for i in 0..9 {
        let at = (of(20 + i) * 640.0, of(40 + i) * 480.0);
        s.fill(&Path::sided(at, 1.0 + 3.0 * of(60 + i), 7, of(80 + i)), &Map::ID, faint([90, 34, 12], 0.6));
    }
}

/// The last of the light at the beginning of the roll, over the first pictures there are on it.
fn struck(s: &mut Stage, n: u32) {
    let struck = [0.95, 0.66, 0.36, 0.17, 0.07].get((n - n.min(LEADER)) as usize).copied().unwrap_or(0.0);
    if struck > 0.0 {
        let to = 260.0 + 90.0 * struck;
        s.fill(&Path::rect(0.0, 0.0, 640.0, 480.0), &Map::ID, Paint::Along((0.0, 200.0), (to * 1.9, 260.0), &[(0.0, [255, 236, 170]), (0.45, [255, 150, 50]), (1.0, [150, 40, 16])]).how(How::Add).much(struck));
    }
}

/// What's got onto the film: dust, a scratch that comes and goes, and the tape at the splice.
fn dirt(s: &mut Stage, n: u32, turn: u32) {
    for i in 0..2 {
        let who = turn ^ (n * 8 + i);
        if chance(who, 60) > 0.34 {
            continue;
        }
        let at = (chance(who, 61) * 640.0, chance(who, 62) * 480.0);
        let dark = chance(who, 63) < 0.5;
        let c = if dark { [24, 20, 16] } else { [236, 232, 214] };
        if chance(who, 64) < 0.3 {
            let way = chance(who, 65) * TAU;
            let bend = chance(who, 66) * 2.0 - 1.0;
            let hair: Vec<P> = (0..12).map(|j| (j as f32 * 2.4, way + bend * j as f32 * 0.16)).map(|(r, a)| (at.0 + r * a.cos(), at.1 + r * a.sin())).collect();
            s.fill(&Path::ribbon(&hair, |_| 1.1), &Map::ID, faint(c, 0.7));
        } else {
            s.fill(&Path::sided(at, 1.0 + 2.2 * chance(who, 67), 7, chance(who, 68)), &Map::ID, faint(c, 0.75));
        }
    }
    // One long scratch, for a second or so at a time.
    let when = n / 29;
    if chance(turn ^ when, 70) < 0.32 {
        let x = 60.0 + 520.0 * chance(turn ^ when, 71) + (n as f32 * 0.31).sin() * 2.0;
        s.fill(&Path::ribbon(&[(x, 0.0), (x + 1.5, 480.0)], |_| 0.9), &Map::ID, faint([222, 236, 210], 0.34));
    }
    // The tape: a strip of it over the join, yellowed, with what's stuck to it.
    if let Some(i) = n.checked_sub(SPLICE).filter(|i| *i < 2) {
        let y = [0.0, 452.0][i as usize];
        s.fill(&Path::of(vec![(0.0, y - 20.0), (640.0, y - 14.0), (640.0, y + 60.0), (0.0, y + 54.0)]), &Map::ID, faint([232, 206, 140], 0.42));
        for j in 0..26 {
            let who = turn ^ (900 + j + i * 50);
            s.fill(&Path::sided((chance(who, 1) * 640.0, y + chance(who, 2) * 60.0 - 14.0), 0.8 + 2.4 * chance(who, 3), 6, 0.0), &Map::ID, faint([40, 28, 16], 0.6));
        }
    }
}

/// The gauge's needle: all the way over for the air there is, and back to nothing.
fn needle(s: &mut Stage, shot: &Shot, air: f32, n: u32) {
    let c = shot.at([GAUGE[0], GAUGE[1], GAUGE[2] + 8.0]);
    let a = lerp(-2.2, 2.2, air) + (chance(n, 90) - 0.5) * 0.16 * (0.3 + air);
    let way = |r: f32, a: f32| (c.0 + a.sin() * r, c.1 - a.cos() * r);
    for (dx, dy, look) in [(1.2, 1.6, faint(INK, 0.35)), (0.0, 0.0, faint(RED, 1.0))] {
        s.fill(&Path::ribbon(&[way(-6.0, a), way(16.5, a)], |k| lerp(3.6, 1.4, k)), &Map::shift(dx, dy), look);
    }
    s.fill(&Path::circle(c, 3.0), &Map::ID, INK);
}

/// How far in from the label's left end what's on it begins: that's under the words' own beginning.
const INSIDE: f32 = 15.0;

/// A label, folded and stood on the bench, so far to the left of its place and so `crooked`: what's been done. Says where its end is, and how high its middle.
fn label(s: &mut Stage, lines: &[Rc<Word>], aside: f32, crooked: f32) -> P {
    let widest = lines.iter().map(|l| l.wide).fold(1.0, f32::max);
    let cap = (226.0 / widest).min(15.0);
    let tall = lines.len() as f32 * cap * 1.62 + 17.0;
    let l = FROM.0 - INSIDE - aside;
    let (r, foot) = (l + widest * cap + 30.0, 441.0);
    let top = foot - tall;
    let m = Map::turn(-crooked).about((r, foot));
    for i in 0..9 {
        let k = i as f32 / 8.0;
        s.fill(&Path::of(vec![(l + 4.0, foot - 5.0), (l + 24.0 + 20.0 * k, foot - 17.0 - 5.0 * k), (r + 18.0 + 24.0 * k, foot - 17.0 - 5.0 * k), (r + 2.0 * k, foot + 1.0 + k)]), &m, faint([22, 10, 4], 0.13));
    }
    // Its back, seen over its fold; and its front.
    s.fill(&Path::of(vec![(l + 5.0, top), (l + 9.0, top - 2.6), (r - 1.0, top - 2.6), (r - 4.0, top)]), &m, [178, 160, 122]);
    let front = Path::of(vec![(l + 4.0, top), (r - 4.0, top), (r, foot), (l, foot)]);
    s.fill(&front, &m, Paint::Along((l, top), (r, foot), &[(0.0, [250, 240, 210]), (0.6, [240, 226, 188]), (1.0, [216, 198, 156])]));
    s.fill(&Path::rect(l + 4.0, top, r - l - 8.0, 1.4), &m, faint([255, 252, 236], 0.8));
    for (i, line) in lines.iter().enumerate() {
        s.fill(&line.path(), &put(l + INSIDE, top + 11.5 + i as f32 * cap * 1.62, cap, 0.0).then(m), faint(INK, 0.92));
    }
    m.at((l, (top + foot) / 2.0))
}

/// Film's grain, 256 by 256 and that again to its right, for all four of a pixel's bytes: each color's its own, and clumped.
fn grains() -> &'static [i8] {
    static TILE: std::sync::OnceLock<Vec<i8>> = std::sync::OnceLock::new();
    TILE.get_or_init(|| {
        let raw: Vec<[f32; 4]> = (0..1u32 << 16).map(|i| [0, 1, 2, 3].map(|c| chance(i, 40 + c) - 0.5)).collect();
        let soft = |x: usize, y: usize| {
            let at = |x: usize, y: usize| raw[(y & 255) * 256 + (x & 255)];
            let (a, b, c, d) = (at(x, y), at(x + 1, y), at(x, y + 1), at(x + 1, y + 1));
            [0, 1, 2, 3].map(|i| a[i] + 0.6 * (b[i] + c[i]) + 0.4 * d[i])
        };
        let one: Vec<[i8; 4]> = (0..1usize << 16)
            .map(|i| soft(i % 256, i / 256))
            .map(|[all, b, g, r]| [b, g, r, 0.0].map(|c| if c == 0.0 { 0 } else { ((all * 0.75 + c * 0.45) * 11.0) as i8 }))
            .collect();
        one.as_chunks::<256>().0.iter().flat_map(|row| [row, row]).flatten().flatten().copied().collect()
    })
}

/// The sound of it, `loud` of it, from `at`: rings as somebody inked them, three drawings that go round.
/// Whoever inked them left room for what there is to read, in the boxes `round`.
fn rings(s: &mut Stage, at: P, drawing: u32, loud: f32, seed: u32, round: &[[f32; 4]], set: bool) {
    if loud < 0.02 {
        return;
    }
    let (gap, bold) = if set { (84.0, 2.1) } else { (52.0, 1.0) };
    let reach = 64.0 + 580.0 * loud.powf(1.6);
    // None of them's looked for past the corner of the picture that's furthest off.
    let far = (at.0.max(s.wide() - at.0)).hypot(at.1.max(480.0 - at.1)) + 12.0;
    let mut all = Path::default();
    for i in 0..14 {
        let r = (i as f32 + (drawing % 3) as f32 / 3.0) * gap + 36.0;
        if r > reach.min(far) {
            break;
        }
        let who = seed.wrapping_mul(131) ^ (drawing * 64 + i);
        // As a brush leaves them: in a few strokes, each thick in its middle and thin where it's lifted.
        let strokes = 2 + (i / 2).min(3);
        let turn = chance(who, 1) * TAU;
        for j in 0..strokes {
            let from = turn + (j as f32 + chance(who, 10 + j) * 0.12) / strokes as f32 * TAU;
            let long = TAU / strokes as f32 * lerp(0.76, 0.90, chance(who, 30 + j));
            let n = ((r * long / 5.0) as usize).clamp(10, 130);
            let (a1, a2) = (chance(who, 50 + j) * TAU, chance(who, 70 + j) * TAU);
            let points: Vec<P> = (0..=n)
                .map(|k| {
                    let a = from + long * k as f32 / n as f32;
                    let wave = r + ((a * 3.0 + a1).sin() * 2.4 + (a * 7.0 + a2).sin() * 1.1) * (r / 160.0).min(1.4);
                    (at.0 + a.cos() * wave, at.1 + a.sin() * wave)
                })
                .collect();
            let thick = bold * lerp(5.0, 10.0, loud) * (1.0 - 0.5 * (r / 600.0).min(1.0));
            let bump = chance(who, 90 + j) * TAU;
            all = all.and(Path::ribbon(&points, |k| thick * (0.16 + 0.84 * (k * PI).sin().max(0.0).powf(0.5)) * (1.0 + 0.13 * (k * 17.0 + bump).sin())));
        }
    }
    let most = lerp(0.5, 0.95, loud);
    // Most of them's all there: only what isn't has to be asked how much of it is.
    let (whole, near) = ((reach * 0.617).powi(2), 40.0f32);
    s.each(&all, &Map::ID, How::Over, |x, y| {
        let r = (x - at.0) * (x - at.0) + (y - at.1) * (y - at.1);
        let mut much = if r < whole { most } else { most * smooth((reach - r.sqrt()) / (reach * 0.45) + 0.15) };
        for [l, t, r, b] in round {
            let (dx, dy) = ((l - x).max(x - r).max(0.0), (t - y).max(y - b).max(0.0));
            let off = dx * dx + dy * dy;
            if off < near * near * 1.33 {
                much = much.min(most * smooth(off.sqrt() / near - 0.15));
            }
        }
        (CREAM, much)
    });
}

/// The board: its film, for the size it's wanted at.
pub(in super::super) struct Bell {
    reel: Option<Box<Reel>>,
}

pub(in super::super) fn new(_small: bool) -> Bell {
    Bell { reel: None }
}

impl Board for Bell {
    fn draw(&mut self, s: &mut Stage, _camera: &mut Camera, t: f32, today: &Today) {
        // A set's is taken at a few times its size, and made smaller: it's sharper so than anything drawn that small.
        let set = s.small();
        let many = if set { (320 / s.w.max(1)).clamp(1, 6) } else { 1 };
        let (w, h) = (s.w * many, s.h * many);
        if self.reel.as_ref().is_none_or(|r| (r.w, r.h, r.set, r.turn) != (w, h, set, today.turn)) {
            self.reel = Some(Box::new(Reel::new(w, h, set, today.turn)));
        }
        let Some(reel) = &mut self.reel else { return };
        let n = (t.clamp(0.0, 60.0) * RATE) as u32;
        if reel.frame != Some(n) {
            reel.show(n);
        } else {
            reel.ahead(n);
        }
        if many == 1 {
            s.pixels_mut().copy_from_slice(&reel.print);
            return;
        }
        let share = (many * many) as u32;
        let out = s.w;
        for (i, p) in s.pixels_mut().as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let (x, y) = (i % out * many, i / out * many);
            let mut sum = [0u32; 3];
            for v in y..y + many {
                for q in reel.print[(v * w + x) * 4..][..many * 4].as_chunks::<4>().0 {
                    (0..3).for_each(|c| sum[c] += u32::from(q[c]));
                }
            }
            (0..3).for_each(|c| p[c] = (sum[c] / share) as u8);
        }
    }
}
