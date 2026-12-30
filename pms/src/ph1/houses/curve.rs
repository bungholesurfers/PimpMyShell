//! Bottom of the Curve: Nell Ockwell's house, acid and mercury on night. Acid climbs whatever holds it, so its edge turns up at both ends;
//! mercury won't wet glass, so its edge turns down. Acid's the channel, and mercury's its name.
//!
//! - Two things are wet: acid is ink, one flat color to its edge, and mercury's the only thing that shines;
//! - acid's there in nine frames and never goes past. Mercury's three late for everything, goes a sixteenth too far, and is still by fourteen;
//! - an edge of acid's never level, and it never waves. A kick deepens it by a fifth;
//! - what isn't wet is line film: lines of one width, as far apart as each other, on night. Two sheets of it creep over each other, half a
//!   pixel a frame, and that's all the texture there is;
//! - a face is a mouth and two drops, and that's all it ever is;
//! - big words are 140 percent wide. Small ones are a printer's.
//!
//! A video stands in acid from the foot of the picture up, and what's under it's printed again in lines that turn up as its edge does. A hard
//! kick throws two drops up, and for five seconds the picture has a face.

use std::cell::Cell;
use std::f32::consts::{PI, TAU};
use std::rc::Rc;

use super::super::house::{Air, House, Lines, Mark, Span};
use super::super::look::{DROP, Kept, WIDE, cast_for, fitted, logo, wrapped};
use crate::feed::fonts::{Cast, Cut, NORMAL};
use crate::feed::motion::ease::{chance, frames, lerp, off, out, past, rung, smooth, span};
use crate::feed::motion::ink::{Path, put};
use crate::feed::motion::letters::{Word, word};
use crate::feed::motion::sheet::cloud;
use crate::feed::motion::{How, Stage, Stops, along};
use crate::feed::pic::{Rect, Rgb, mix};
use crate::feed::safe;
use crate::feed::shape::{Map, P};
use crate::lang::ph1 as t;

/// What everything's on; paper with a lamp behind it; and her inks.
const NIGHT: Rgb = [0x0a, 0x07, 0x14];
const PAPER: Rgb = [0xb9, 0xb4, 0xff];
const ACID: Rgb = [0xd8, 0xff, 0x00];
const PINK: Rgb = [0xff, 0x2e, 0x93];
const ORANGE: Rgb = [0xff, 0x5a, 0x00];
const INKS: [Rgb; 3] = [ACID, PINK, ORANGE];
const ON_ACID: usize = 0;
const ON_WALL: usize = 3;

static LOUD: Cast = Cast { role: "Bottom of the Curve's big words", cuts: &[Cut::new("Segoe UI", 900, NORMAL), Cut::new("Segoe UI Black", 900, NORMAL), Cut::new("Arial", 900, NORMAL), Cut::new("Arial", 700, NORMAL)], track: 0.0 };
static SMALL: Cast = Cast { role: "Bottom of the Curve's small words", cuts: &[Cut::new("Lucida Console", 400, 4), Cut::new("Lucida Console", 400, NORMAL), Cut::new("Consolas", 700, NORMAL), Cut::new("Courier New", 700, NORMAL)], track: 0.0 };

/// How far her big words are pulled out.
const PULLED: f32 = 1.4;
/// Nothing's as dry as this.
const DRY: f32 = -1.0e6;
/// Where a TV's sure to show what there is to see.
const ACTION: Rect = safe::action(640, 480);

/// A color as a pixel is, blue first; and `k` of 256 of the way from one to another, two of its colors at a time.
const fn pixel([r, g, b]: Rgb) -> u32 {
    0xff00_0000 | (r as u32) << 16 | (g as u32) << 8 | b as u32
}

#[inline(always)]
fn blend(a: u32, b: u32, k: u32) -> u32 {
    let j = 256 - k;
    let two = (((a & 0xff_00ff) * j + (b & 0xff_00ff) * k) >> 8) & 0xff_00ff;
    let one = (((a >> 8 & 0xff) * j + (b >> 8 & 0xff) * k) & 0xff00) | 0xff00_0000;
    two | one
}

/// How much of a pixel is this side of an edge that's `far` pixels off, of 256.
#[inline(always)]
fn part(far: f32) -> u32 {
    ((far + 0.5).clamp(0.0, 1.0) * 256.0) as u32
}

/// The picture's pixels, a row at a time.
fn rows(s: &mut Stage) -> impl Iterator<Item = &mut [[u8; 4]]> {
    let w = s.w;
    s.pixels_mut().as_chunks_mut::<4>().0.chunks_exact_mut(w)
}

#[inline(always)]
fn over(p: &mut [u8; 4], c: u32, k: u32) {
    *p = blend(u32::from_le_bytes(*p), c, k).to_le_bytes();
}

// --- An edge ----------------------------------------------------------------------------------------------------------------------------------

/// Where the top of a liquid is, from one side of what holds it to the other: how low it is in the middle, and how far up the sides it goes
/// from there (less than 0 for one that sulks).
#[derive(Clone, Copy, Debug)]
struct Edge {
    left: f32,
    wide: f32,
    mid: f32,
    rise: f32,
}

impl Edge {
    fn at(&self, x: f32) -> f32 {
        let u = ((x - self.left) / self.wide * 2.0 - 1.0).abs().min(1.2);
        // An arc, and the last of it up the glass itself.
        let arc = u * u * (0.86 + 0.14 * u * u);
        let glass = (-(1.0 - u).max(0.0) * self.wide / 18.0).exp() * 0.16;
        self.mid - self.rise * (arc + glass)
    }

    /// The same for each column of a picture, in pixels.
    fn tops(&self, s: &Stage) -> Vec<f32> {
        (0..s.w).map(|x| self.at((x as f32 + 0.5) / s.k) * s.k).collect()
    }

    /// How steep it is there: down to the right is more than 0.
    fn slope(&self, x: f32) -> f32 {
        (self.at(x + 1.0) - self.at(x - 1.0)) / 2.0
    }

    /// Along it, from `a` to `b`.
    fn along(&self, a: f32, b: f32, n: usize) -> impl DoubleEndedIterator<Item = P> + '_ {
        (0..=n).map(move |i| lerp(a, b, i as f32 / n as f32)).map(|x| (x, self.at(x)))
    }

    /// What's between it, `up` of it, and `down` below it: thinner toward its ends.
    fn lip(&self, up: f32, down: f32) -> Path {
        let (a, b) = (self.left - 2.0, self.left + self.wide + 2.0);
        let k = |x: f32| 1.0 - 0.45 * ((x - self.left) / self.wide * 2.0 - 1.0).powi(2);
        Path::of(self.along(a, b, 64).map(|(x, y)| (x, y - up)).chain(self.along(a, b, 64).rev().map(|(x, y)| (x, y + down * k(x)))).collect())
    }
}

// --- What's wet -------------------------------------------------------------------------------------------------------------------------------

/// How deep a liquid is, on a net of knots over part of the picture: the square of how high it stands, which for a ball is r² - d²; less than 0
/// where it's dry; and which way that goes, right and down. What meets runs together.
#[derive(Default)]
struct Wet {
    /// The first knot's pixel, how many pixels it is from each to the next, how many there are, and how many units a pixel is.
    x: usize,
    y: usize,
    each: usize,
    w: usize,
    h: usize,
    unit: f32,
    v: Vec<[f32; 3]>,
    /// The middle of what's seen in it, and how much further along and down what's seen is for each unit a place is from there.
    horizon: (P, P),
    /// Room for which way each knot faces.
    ways: Vec<P>,
}

impl Wet {
    /// A dry net over the box from (`l`, `t`) to (`r`, `b`), a knot at every `each` pixels.
    fn over(&mut self, s: &Stage, [l, t, r, b]: [f32; 4], each: usize) {
        let px = |v: f32, most: usize| (v * s.k).clamp(0.0, most as f32) as usize;
        (self.x, self.y, self.each, self.unit) = (px(l, s.w), px(t, s.h), each, 1.0 / s.k);
        (self.w, self.h) = ((px(r, s.w) + 1).saturating_sub(self.x).div_ceil(each) + 1, (px(b, s.h) + 1).saturating_sub(self.y).div_ceil(each) + 1);
        self.v.clear();
        self.v.resize(self.w * self.h, [DRY, 0.0, 0.0]);
        self.horizon = ((0.0, 0.0), (0.0, 0.0));
    }

    /// What's within a box, each knot with where it is.
    fn knots(&mut self, [l, t, r, b]: [f32; 4], mut f: impl FnMut(f32, f32, &mut [f32; 3])) {
        let step = self.each as f32 * self.unit;
        let (x, y) = (self.x as f32 * self.unit, self.y as f32 * self.unit);
        let from = |v: f32, o: f32| (((v - o) / step).floor().max(0.0)) as usize;
        let to = |v: f32, o: f32, n: usize| ((((v - o) / step).ceil() + 1.0).max(0.0) as usize).min(n);
        for j in from(t, y)..to(b, y, self.h) {
            let row = &mut self.v[j * self.w..][..self.w];
            let (a, z) = (from(l, x), to(r, x, self.w));
            for (i, v) in row.iter_mut().enumerate().take(z).skip(a) {
                f(x + i as f32 * step, y + j as f32 * step, v);
            }
        }
    }

    /// All that's under `edge`.
    fn tide(&mut self, edge: &Edge, join: f32) {
        // As steep at its edge as a ball of twenty is, to run together with one as another would.
        const STEEP: f32 = 40.0;
        let step = self.each as f32 * self.unit;
        let cols: Vec<(f32, f32)> = (0..self.w).map(|i| self.x as f32 * self.unit + i as f32 * step).map(|x| (edge.at(x), edge.slope(x))).collect();
        for j in 0..self.h {
            let y = self.y as f32 * self.unit + j as f32 * step;
            for (v, (top, slope)) in self.v[j * self.w..][..self.w].iter_mut().zip(&cols) {
                join_in(v, [(y - top) * STEEP, -slope * STEEP, STEEP], join);
            }
        }
    }

    /// A drop of it `r` across from its middle, pulled out `long` times that way (`turn`, clockwise from the right) and so much thinner the other.
    fn drop(&mut self, (x, y): P, r: f32, (long, turn): (f32, f32), join: f32) {
        if r <= 0.2 || !(x + y + r).is_finite() {
            return;
        }
        let reach = (r * r + join + 60.0).sqrt() * long.max(1.0 / long) + 2.0 * self.each as f32 * self.unit;
        let (sin, cos) = turn.sin_cos();
        let (a, b) = (1.0 / (long * long), long * long);
        self.knots([x - reach, y - reach, x + reach, y + reach], |px, py, v| {
            let (dx, dy) = (px - x, py - y);
            let (p, q) = (dx * cos + dy * sin, dy * cos - dx * sin);
            let (gp, gq) = (-2.0 * p * a, -2.0 * q * b);
            join_in(v, [r * r - p * p * a - q * q * b, gp * cos - gq * sin, gp * sin + gq * cos], join);
        });
    }

    /// A drop hanging on glass, `r` across from the middle of the round of it and drawn up to a point; `open` of its height.
    fn tear(&mut self, (x, y): P, r: f32, open: f32, join: f32) {
        // How far up its point is, and how blunt; and which way its shoulders face, that go straight there from the round of it.
        const POINT: f32 = 1.62;
        const BLUNT: f32 = 0.05;
        const LEAN: f32 = (1.0 - BLUNT) / POINT;
        let up = (1.0 - LEAN * LEAN).sqrt();
        let high = open.max(0.05);
        self.knots([x - r - 14.0, y - r * high * (POINT + BLUNT) - 14.0, x + r + 14.0, y + r * high + 14.0], |px, py, v| {
            let (dx, dy) = ((px - x) / r, (y - py) / (r * high));
            let (side, along) = (dx.abs(), dy * up - dx.abs() * LEAN);
            let (far, gx, gy) = if along < 0.0 {
                let l = side.hypot(dy).max(1e-3);
                (l - 1.0, side / l, dy / l)
            } else if along > up * POINT {
                let l = side.hypot(dy - POINT).max(1e-3);
                (l - BLUNT, side / l, (dy - POINT) / l)
            } else {
                (side * up + dy * LEAN - 1.0, up, LEAN)
            };
            let steep = 2.0 * r * r;
            join_in(v, [-far * steep, -gx * dx.signum() * steep / r, gy * steep / (r * high)], join);
        });
    }

    /// A plate of it, its corners round, its foot bowed down in the middle by `sag`.
    fn slab(&mut self, [l, t, r, b]: [f32; 4], round: f32, sag: f32, join: f32) {
        const STEEP: f32 = 40.0;
        let (mx, my, hw, hh) = ((l + r) / 2.0, (t + b) / 2.0, (r - l) / 2.0, (b - t) / 2.0);
        if hw <= 1.0 || hh <= 1.0 {
            return;
        }
        let round = round.min(hw).min(hh);
        self.knots([l - 30.0, t - 30.0, r + 30.0, b + sag + 30.0], |x, y, v| {
            let u = ((x - mx) / hw).clamp(-1.0, 1.0);
            let low = ((y - t) / (hh * 2.0)).clamp(0.0, 1.2);
            let (dx, dy) = (x - mx, y - my - sag * (1.0 - u * u) * low);
            let (qx, qy) = (dx.abs() - hw + round, dy.abs() - hh + round);
            let (ox, oy) = (qx.max(0.0), qy.max(0.0));
            let l = ox.hypot(oy);
            let far = l + qx.max(qy).min(0.0) - round;
            let (gx, gy) = if l > 1e-3 { (ox / l, oy / l) } else if qx > qy { (1.0, 0.0) } else { (0.0, 1.0) };
            join_in(v, [-far * STEEP, -gx * dx.signum() * STEEP, -gy * dy.signum() * STEEP], join);
        });
    }

    /// What a round flask holds, `r` across inside: the part of it that's under `edge`, which is as it is where the flask's `turn`ed to. It's as
    /// high as it gets `bend` in from there.
    fn held(&mut self, (x, y): P, r: f32, edge: &Edge, turn: f32, bend: f32) {
        let (sin, cos) = turn.sin_cos();
        self.knots([x - r - 9.0, y - r - 9.0, x + r + 9.0, y + r + 9.0], |px, py, v| {
            let (dx, dy) = (px - x, py - y);
            let (p, q) = (dx * cos + dy * sin, dy * cos - dx * sin);
            let glass = [r * r - dx * dx - dy * dy, -2.0 * dx, -2.0 * dy];
            let (deep, slope) = ((q - edge.at(p)).min(bend), edge.slope(p));
            let steep = 2.0 * (bend - deep.max(0.0));
            let under = [deep * (2.0 * bend - deep.max(0.0)), (-slope * cos - sin) * steep, (-slope * sin + cos) * steep];
            // Where it's both: the shallower of the two, and rounded where they're near as shallow.
            let join = r * bend * 0.30;
            let h = (0.5 + 0.5 * (glass[0] - under[0]) / join).clamp(0.0, 1.0);
            let both: [f32; 3] = std::array::from_fn(|i| glass[i] + (under[i] - glass[i]) * h);
            join_in(v, [both[0] - join * h * (1.0 - h), both[1], both[2]], 1.0);
        });
    }

    /// Every pixel within `past` units of what's wet: `of` is told which it is, how far in from the edge it is (in pixels, about), and what the
    /// net says there, and says a color and how much of it. What's further in than any edge comes to is asked of `deep`, a run of pixels at a
    /// time, with which cell of the net it's in, how far down and along that it begins.
    fn seen(&self, s: &mut Stage, past: f32, of: impl Fn((usize, usize), f32, [f32; 3]) -> (u32, u32), deep: impl Fn(&mut [[u8; 4]], (usize, usize), usize, (usize, usize))) {
        if self.w < 2 || self.h < 2 {
            return;
        }
        let (n, k) = (self.each, s.k);
        let part = 1.0 / n as f32;
        let (sw, sh, unit) = (s.w, s.h, self.unit);
        let px = s.pixels_mut().as_chunks_mut::<4>().0;
        for j in 0..self.h - 1 {
            let (a, b) = (&self.v[j * self.w..][..self.w], &self.v[(j + 1) * self.w..][..self.w]);
            let top = self.y + j * n;
            for i in 0..self.w - 1 {
                let four = [a[i], a[i + 1], b[i], b[i + 1]];
                let (least, most) = four.iter().fold((f32::MAX, f32::MIN), |(l, m), v| (l.min(v[0]), m.max(v[0])));
                let steep = four.iter().map(|v| v[1].abs() + v[2].abs()).fold(1.0, f32::max);
                if most < -steep * (past + unit) {
                    continue;
                }
                let left = self.x + i * n;
                let across = left.min(sw)..(left + n).min(sw);
                if least > steep * unit {
                    for y in top.min(sh)..(top + n).min(sh) {
                        deep(&mut px[y * sw..][across.clone()], (i, j), y - top, (left, y));
                    }
                    continue;
                }
                for y in top.min(sh)..(top + n).min(sh) {
                    let fy = ((y - top) as f32 + 0.5) * part;
                    let side = |v: &[f32; 3], w: &[f32; 3]| -> [f32; 3] { std::array::from_fn(|c| v[c] + (w[c] - v[c]) * fy) };
                    let (l, r) = (side(&four[0], &four[2]), side(&four[1], &four[3]));
                    for x in across.clone() {
                        let fx = ((x - left) as f32 + 0.5) * part;
                        let v: [f32; 3] = std::array::from_fn(|c| l[c] + (r[c] - l[c]) * fx);
                        let (c, much) = of((x, y), v[0] / (v[1] * v[1] + v[2] * v[2]).sqrt().max(1.0) * k, v);
                        if much > 0 {
                            over(&mut px[y * sw + x], c, much);
                        }
                    }
                }
            }
        }
    }

    /// It as ink: one color to its edge, and round that a line `key` units wide of the dark it's printed on; only where it's `within`.
    fn ink(&self, s: &mut Stage, c: Rgb, key: f32, within: impl Fn((usize, usize)) -> bool) {
        let (line, dark, c) = (key * s.k, pixel(NIGHT), pixel(c));
        let edge = |at, far: f32, _| {
            let all = part(far + line);
            if all == 0 || !within(at) { (dark, 0) } else { (blend(dark, c, (part(far) * 256 / all).min(256)), all) }
        };
        self.seen(s, key, edge, |run, _, _, (x, y)| {
            for (i, p) in run.iter_mut().enumerate() {
                if within((x + i, y)) {
                    *p = c.to_le_bytes();
                }
            }
        });
    }
}

/// Two liquids where they meet: the deeper of them, and more than that where they're near as deep.
#[inline(always)]
fn join_in(v: &mut [f32; 3], w: [f32; 3], join: f32) {
    let h = (0.5 + 0.5 * (w[0] - v[0]) / join.max(1e-3)).clamp(0.0, 1.0);
    *v = [v[0] + (w[0] - v[0]) * h + join * h * (1.0 - h), v[1] + (w[1] - v[1]) * h, v[2] + (w[2] - v[2]) * h];
}

// --- The name ---------------------------------------------------------------------------------------------------------------------------------

/// The channel's name as something wet: how deep it is all over, as it stands when it's run together and been left. It's worked out as a film
/// of soap over a hole that shape is: so it's round from edge to edge, and it's nowhere flat. A capital's 1 tall.
struct Name {
    w: usize,
    h: usize,
    v: Vec<[f32; 3]>,
    /// Where drops of it lie that come to nearly all of it, and how big each is: the biggest first.
    beads: Vec<(P, f32)>,
    /// How far each place round about is from it, on a coarser net: `FAR`.
    far: Vec<f32>,
}

/// Where that net begins, how many knots there are to it across and down, and how far apart they are.
const FAR: (P, usize, usize, f32) = ((-0.9, -0.9), 70, 53, 0.0625);

/// How many places a capital's worked out at, and how far past the name.
const FINE: f32 = 80.0;
const PAST: f32 = 0.08;
/// How much is taken off its edge, so that a corner's round; and how much was put on first.
const ROUND: f32 = 0.028;
const BEADS: usize = 48;

/// The name while it's being worked out, a step at a time: it'd take a whole picture's time, and more, all at once.
#[derive(Default)]
struct Naming {
    step: usize,
    /// Its outline, each edge of it from where, how far along and down, and what divides by its length squared.
    edges: Vec<[f32; 5]>,
    /// How far in from its edge each place is; how high the film is there; and which of them are in it, with what share of its neighbors' heights
    /// each comes to.
    deep: Vec<f32>,
    film: Vec<f32>,
    inside: Vec<(usize, f32)>,
    far: Vec<f32>,
}

/// How many places there are to it across and down.
const NET: (usize, usize) = (((WIDE + 2.0 * PAST) * FINE) as usize + 1, ((1.36 + 2.0 * PAST) * FINE) as usize + 1);
/// How many steps its distances are worked out in, and its film.
const MEASURED: usize = 8;
const SETTLED: usize = 3;

impl Naming {
    /// How far a place is from its outline, and whether it's in it: by how many of its edges are to the left.
    fn near(&self, (x, y): P) -> (f32, bool) {
        let near = self.edges.iter().fold(f32::MAX, |near, [ax, ay, dx, dy, over]| {
            let (px, py) = (x - ax, y - ay);
            let k = ((px * dx + py * dy) * over).clamp(0.0, 1.0);
            near.min((px - dx * k).powi(2) + (py - dy * k).powi(2))
        });
        let left = self.edges.iter().filter(|e| (e[1] > y) != (e[1] + e[3] > y) && e[0] + e[2] * (y - e[1]) / e[3] < x).count();
        (near.sqrt(), left % 2 == 1)
    }

    /// The next step of it, and the name if that was the last.
    fn more(&mut self) -> Option<Name> {
        let (w, h) = NET;
        let at = |v: usize| v as f32 / FINE - PAST;
        let step = self.step;
        self.step += 1;
        if step == 0 {
            let runs = &logo().all.runs;
            self.edges = runs
                .iter()
                .flat_map(|run| (0..run.len()).map(|i| (run[i], run[(i + 1) % run.len()])))
                .map(|((ax, ay), (bx, by))| [ax, ay, bx - ax, by - ay, 1.0 / ((bx - ax).powi(2) + (by - ay).powi(2)).max(1e-9)])
                .collect();
            return None;
        }
        if step <= MEASURED {
            let rows = (step - 1) * h / MEASURED..step * h / MEASURED;
            for i in rows.start * w..rows.end * w {
                let (near, within) = self.near((at(i % w), at(i / w)));
                self.deep.push(ROUND + if within { near } else { -near });
            }
            return None;
        }
        if step <= MEASURED + SETTLED {
            // What a film comes to when each place is as high as those round it, and a bit: gone over until it is. Where one of those is past the
            // edge, it's nothing at the edge, which is this side of it.
            if self.inside.is_empty() {
                let deep = &self.deep;
                let share = |i: usize| 1.0 / [i - 1, i + 1, i - w, i + w].into_iter().map(|o| if deep[o] > 0.0 { 1.0 } else { 1.0 / (deep[i] / (deep[i] - deep[o])).clamp(0.08, 1.0) }).sum::<f32>();
                self.inside = (w..w * h - w).filter(|i| deep[*i] > 0.0).map(|i| (i, share(i))).collect();
                self.film = vec![0.0; w * h];
            }
            let u = &mut self.film;
            for _ in 0..15 {
                for &(i, share) in &self.inside {
                    let on = (4.0 / (FINE * FINE) + u[i - 1] + u[i + 1] + u[i - w] + u[i + w]) * share;
                    u[i] += (on - u[i]) * 1.78;
                }
            }
            return None;
        }
        if step == MEASURED + SETTLED + 1 {
            // Outside it goes on down as it was going.
            const SLOPE: f32 = 0.30;
            for (u, deep) in self.film.iter_mut().zip(&self.deep) {
                *u = if *deep > 0.0 { *u } else { *deep * SLOPE } - ROUND * SLOPE;
            }
            // And how far off everything round it is.
            let ((fx, fy), across, down, step) = FAR;
            self.far = (0..across * down).map(|i| self.near((fx + (i % across) as f32 * step, fy + (i / across) as f32 * step))).map(|(near, within)| if within { 0.0 } else { near }).collect();
            return None;
        }
        let u = &self.film;
        let get = |x: usize, y: usize| u[y.min(h - 1) * w + x.min(w - 1)];
        let v = (0..w * h)
            .map(|i| {
                let (x, y) = (i % w, i / w);
                [u[i], (get(x + 1, y) - get(x.saturating_sub(1), y)) * FINE / 2.0, (get(x, y + 1) - get(x, y.saturating_sub(1))) * FINE / 2.0]
            })
            .collect();
        // Drops, each where there's most room left for one.
        let mut room: Vec<(f32, f32, f32)> = self.inside.iter().map(|&(i, _)| (at(i % w), at(i / w), (self.deep[i] - ROUND).max(0.0))).collect();
        let mut beads = Vec::with_capacity(BEADS);
        while beads.len() < BEADS {
            let (x, y, r) = room.iter().copied().fold((0.0, 0.0, 0.0), |a, b| if b.2 > a.2 { b } else { a });
            if r <= 0.02 {
                break;
            }
            beads.push(((x, y), r));
            for o in &mut room {
                o.2 = o.2.min((((o.0 - x).powi(2) + (o.1 - y).powi(2)).sqrt() - r * 0.55).max(0.0));
            }
        }
        Some(Name { w, h, v, beads, far: std::mem::take(&mut self.far) })
    }
}

/// The name, or as much of it as there is yet.
#[derive(Default)]
struct Names {
    done: Option<Name>,
    making: Naming,
}

impl Names {
    /// It: all that's left to do of it done now, if anything is.
    fn get(&mut self) -> &Name {
        self.done.get_or_insert_with(|| {
            let mut making = std::mem::take(&mut self.making);
            loop {
                if let Some(name) = making.more() {
                    return name;
                }
            }
        })
    }

    /// A step more of it; and whether there was one to do.
    fn more(&mut self) -> bool {
        if self.done.is_some() {
            return false;
        }
        self.done = self.making.more();
        if self.done.is_some() {
            self.making = Naming::default();
        }
        true
    }
}

impl Name {
    /// How far a place is from it: nothing where it's in it.
    fn off(&self, x: f32, y: f32) -> f32 {
        let ((fx, fy), across, down, step) = FAR;
        let (u, v) = ((x - fx) / step, (y - fy) / step);
        let (cu, cv) = (u.clamp(0.0, (across - 1) as f32 - 0.01), v.clamp(0.0, (down - 1) as f32 - 0.01));
        let (i, j) = (cu as usize, cv as usize);
        let get = |i: usize, j: usize| self.far.get(j * across + i).copied().unwrap_or(9.0);
        let (ku, kv) = (cu.fract(), cv.fract());
        let past = (u - cu).hypot(v - cv) * step;
        lerp(lerp(get(i, j), get(i + 1, j), ku), lerp(get(i, j + 1), get(i + 1, j + 1), ku), kv) + past
    }

    fn at(&self, x: f32, y: f32) -> [f32; 3] {
        let (x, y) = ((x + PAST) * FINE, (y + PAST) * FINE);
        if !(x >= 0.0 && y >= 0.0 && x < (self.w - 1) as f32 && y < (self.h - 1) as f32) {
            return [-0.1, 0.0, 0.0];
        }
        let (i, j) = (x as usize, y as usize);
        let (fx, fy) = (x - i as f32, y - j as f32);
        let (a, b) = (&self.v[j * self.w + i..][..2], &self.v[(j + 1) * self.w + i..][..2]);
        std::array::from_fn(|c| {
            let top = a[0][c] + (a[1][c] - a[0][c]) * fx;
            top + (b[0][c] + (b[1][c] - b[0][c]) * fx - top) * fy
        })
    }
}

impl Wet {
    /// The name, its capitals `cap` tall with their tops at `y`, all of it `less` lower than it stands (0 is as it is, and 1 is none).
    fn name(&mut self, name: &Name, (x, y): P, (cap, high): (f32, f32), less: f32, join: f32) {
        let less = less * 0.05;
        let k = cap * high;
        self.horizon = horizon((x, y), cap, high);
        self.knots([x - PAST * cap, y - PAST * high, x + (WIDE + PAST) * cap, y + (1.36 + PAST) * high], |px, py, v| {
            let [d, gx, gy] = name.at((px - x) / cap, (py - y) / high);
            join_in(v, [(d - less) * k, gx * high, gy * cap], join);
        });
    }

    /// All there is of it round about where the name will be, `more` capitals further out than the name is every way: it's round at its edge and
    /// flat past that, and when `more`'s nothing it's the name.
    fn drawn_in(&mut self, name: &Name, (x, y): P, cap: f32, more: f32) {
        let (step, w, h) = (self.each as f32 * self.unit, self.w, self.h);
        // How far in from its edge it's as high as it gets.
        let round = cap * lerp(0.17, 0.42, smooth(more / 0.5));
        let own = 1.0 - smooth(more / 0.16);
        for j in 0..h {
            let v = (self.y as f32 * self.unit + j as f32 * step - y) / cap;
            for i in 0..w {
                let u = (self.x as f32 * self.unit + i as f32 * step - x) / cap;
                let [d, ..] = name.at(u, v);
                let deep = if d > 0.0 { more + d.sqrt() * 0.42 } else { more - name.off(u, v) } * cap / round;
                let puffed = round * round * if deep < 1.0 { deep * (2.0 - deep.max(-1.0)) } else { 1.0 };
                self.v[j * w + i][0] = lerp(puffed, d * cap * cap, own);
            }
        }
        // What's pinched between two letters is drawn out of it, as it'd be if it were wet.
        let reach = ((more * cap * 0.16 / step) as usize).min(8);
        let mut line = Vec::new();
        for _ in 0..if reach > 0 { 2 } else { 0 } {
            for j in 0..h {
                evened(&mut self.v, &mut line, j * w, 1, w, reach);
            }
            for i in 0..w {
                evened(&mut self.v, &mut line, i, w, h, reach);
            }
        }
        for j in 0..h {
            for i in 0..w {
                let at = |i: usize, j: usize| self.v[j * w + i][0];
                let (l, r, t, b) = (i.saturating_sub(1), (i + 1).min(w - 1), j.saturating_sub(1), (j + 1).min(h - 1));
                let (gx, gy) = ((at(r, j) - at(l, j)) / ((r - l).max(1) as f32 * step), (at(i, b) - at(i, t)) / ((b - t).max(1) as f32 * step));
                let v = &mut self.v[j * w + i];
                (v[1], v[2]) = (gx, gy);
            }
        }
        self.horizon = horizon((x, y), cap, cap);
    }

    /// It as mercury: round, and nothing on it but what's round it.
    fn metal(&mut self, s: &mut Stage, shine: &Shine) {
        self.metal_where(s, shine, |_, _, much| much);
    }

    /// The same, as much of it at each pixel as `of` says, which is told where that is, its color, and how much there'd be, of 256.
    fn metal_where(&mut self, s: &mut Stage, shine: &Shine, of: impl Fn((usize, usize), u32, u32) -> u32) {
        // Which way it faces at every knot, as places in what's seen in it: between those that are well in, it's between what they are.
        const HALF: f32 = (WAYS - 1) as f32 * 0.5;
        let ((mx, my), (more_x, more_y)) = self.horizon;
        let faces = |[v, gx, gy]: [f32; 3], x: f32, y: f32| {
            let all = gx * gx * 0.25 + gy * gy * 0.25 + v.max(0.0);
            let l = 0.5 / all.sqrt().max(1e-3);
            // What's low on it sees more of what's below, and less the more it's turned away as it is.
            let flat = v.max(0.0) / all.max(1e-6);
            let (x, y) = (((x - mx) * more_x).clamp(-0.5, 0.5), ((y - my) * more_y).clamp(-0.5, 0.5));
            (HALF + (x * flat - gx * l) * HALF, HALF + (y * flat - gy * l) * HALF)
        };
        let (left, first, step) = (self.x as f32 * self.unit, self.y as f32 * self.unit, self.each as f32 * self.unit);
        let mut ways = std::mem::take(&mut self.ways);
        ways.clear();
        for (j, row) in self.v.chunks_exact(self.w.max(1)).enumerate() {
            let y = first + j as f32 * step;
            ways.extend(row.iter().enumerate().map(|(i, v)| if v[0] > 0.0 { faces(*v, left + i as f32 * step, y) } else { (0.0, 0.0) }));
        }
        let part_of = 1.0 / self.each as f32;
        let unit = self.unit;
        self.seen(
            s,
            0.0,
            |at, far, v| {
                let (x, y) = faces(v, at.0 as f32 * unit, at.1 as f32 * unit);
                let c = shine.at(x, y);
                (c, of(at, c, part(far)))
            },
            |run, (i, j), down, (x, y)| {
                let fy = (down as f32 + 0.5) * part_of;
                let (a, b) = (&ways[j * self.w + i..][..2], &ways[(j + 1) * self.w + i..][..2]);
                let l = (a[0].0 + (b[0].0 - a[0].0) * fy, a[0].1 + (b[0].1 - a[0].1) * fy);
                let r = (a[1].0 + (b[1].0 - a[1].0) * fy, a[1].1 + (b[1].1 - a[1].1) * fy);
                // In 65536ths, for it to add up to no more than a hair.
                let step = ((r.0 - l.0) * part_of, (r.1 - l.1) * part_of);
                let whole = |v: f32| (v * 65536.0) as i32;
                let (mut u, mut v) = (whole(l.0 + step.0 * 0.5), whole(l.1 + step.1 * 0.5));
                let (across, along) = (whole(step.0), whole(step.1));
                for (n, p) in run.iter_mut().enumerate() {
                    let c = shine.fixed(u >> 8, v >> 8);
                    over(p, c, of((x + n, y), c, 256));
                    (u, v) = (u.wrapping_add(across), v.wrapping_add(along));
                }
            },
        );
        self.ways = ways;
    }
}

/// How deep it is along a row of a net or down it, `n` knots from `from` on and each `step` from the last, evened out over `reach` either side.
fn evened(v: &mut [[f32; 3]], line: &mut Vec<f32>, from: usize, step: usize, n: usize, reach: usize) {
    line.clear();
    line.extend(v.iter().skip(from).step_by(step).take(n).map(|v| v[0]));
    let Some(last) = line.len().checked_sub(1) else { return };
    let get = |i: isize| line[(i.max(0) as usize).min(last)];
    let r = reach as isize;
    let mut sum: f32 = (-r..=r).map(get).sum();
    let share = 1.0 / (2 * reach + 1) as f32;
    for (i, v) in v.iter_mut().skip(from).step_by(step).take(n).enumerate() {
        v[0] = sum * share;
        sum += get(i as isize + r + 1) - get(i as isize - r);
    }
}

/// The middle of what's seen in the name: as low as the middle of its capitals, and further the further from there.
fn horizon((x, y): P, cap: f32, high: f32) -> (P, P) {
    ((x + 0.5 * WIDE * cap, y + 0.52 * high), (0.16 / cap, 0.50 / cap))
}

/// What's seen in mercury, by which way it faces: right and down, from -1 to 1, and as many rows of that as are made yet. Each color's bytes
/// are two apart in it, to be mixed all at once.
#[derive(Default)]
struct Shine(Vec<u64>);

const WAYS: usize = 320;

impl Shine {
    /// So many `rows` more of it: in a dark room, with one long lamp over it, and `round` it whatever that is, by which way that is.
    fn more(&mut self, rows: usize, round: impl Fn(f32, f32) -> Rgb) {
        let made = self.0.len()..(self.0.len() + rows * WAYS).min(WAYS * WAYS);
        if made.is_empty() {
            return;
        }
        const SEEN: Stops = &[(0.0, [0xf4, 0xf5, 0xff]), (0.42, [0xa7, 0xab, 0xc0]), (0.507, [0x86, 0x8a, 0xa4]), (0.513, [0x14, 0x10, 0x1c]), (0.60, [0x2a, 0x28, 0x3c]), (0.80, [0x5a, 0x5e, 0x78]), (1.0, [0xd4, 0xd7, 0xe6])];
        let table: Vec<u32> = (0..1024).map(|i| pixel(along(SEEN, i as f32 / 1023.0))).collect();
        let much = |k: f32| (k.clamp(0.0, 1.0) * 256.0) as u32;
        let of = |x: f32, y: f32| -> u32 {
            let far = (x * x + y * y).sqrt();
            // The table's edge isn't level in it: it's bent down at both ends.
            let c = table[((y * 0.5 + 0.5 - x * x * 0.10).clamp(0.0, 1.0) * 1023.0) as usize];
            // What it's on comes up its sides, with an edge to it that smiles; there's the lamp, bent round it; and it's dark at its very edge.
            let c = blend(c, pixel(round(x, y)), much(smooth((far - 0.87 - 0.05 * y) / 0.04) * smooth((y + 0.46) / 0.20)));
            const LAMP: (P, f32) = ((0.30, 0.04), 0.06);
            let lamp = ((x + 0.08).abs() - LAMP.0.0).max(0.0).hypot(((y + 0.56 - 0.35 * x * x).abs() - LAMP.0.1).max(0.0)) - LAMP.1;
            let c = blend(c, pixel([255, 255, 255]), much(0.5 - lamp / 0.014));
            blend(c, pixel(NIGHT), much(smooth((far - 0.955) / 0.045) * 0.8))
        };
        let way = |i: usize| i as f32 / (WAYS - 1) as f32 * 2.0 - 1.0;
        let apart = |c: u32| c.to_le_bytes().iter().rev().fold(0u64, |all, b| all << 16 | u64::from(*b));
        self.0.extend(made.map(|i| apart(of(way(i % WAYS), way(i / WAYS)))));
    }

    /// At a place in it, from nothing to `WAYS` across and down.
    #[inline(always)]
    fn at(&self, x: f32, y: f32) -> u32 {
        self.fixed((x * 256.0) as i32, (y * 256.0) as i32)
    }

    /// The same, in 256ths.
    #[inline(always)]
    fn fixed(&self, x: i32, y: i32) -> u32 {
        const MOST: i32 = (WAYS as i32 - 1) * 256 - 1;
        const ALL: u64 = 0x00ff_00ff_00ff_00ff;
        let (x, y) = (x.clamp(0, MOST) as usize, y.clamp(0, MOST) as usize);
        let i = (y >> 8) * WAYS + (x >> 8);
        let Some(four) = self.0.get(i..i + WAYS + 2) else { return 0 };
        let (kx, ky) = (x as u64 & 255, y as u64 & 255);
        let a = (four[0] * (256 - kx) + four[1] * kx) >> 8 & ALL;
        let b = (four[WAYS] * (256 - kx) + four[WAYS + 1] * kx) >> 8 & ALL;
        let c = (a * (256 - ky) + b * ky) >> 8 & ALL;
        let c = c | c >> 8;
        (c & 0xffff | c >> 16 & 0xffff_0000) as u32
    }
}

/// Mercury as it is over each of her inks, and before a wall of all of them: all of it made by the time it's wanted.
#[derive(Default)]
struct Shines([Shine; 4]);

impl Shines {
    fn over(&mut self, ink: usize) -> &Shine {
        let i = ink.min(ON_WALL);
        self.make(i, WAYS);
        &self.0[i]
    }

    /// So many rows more of one.
    fn make(&mut self, i: usize, rows: usize) {
        match INKS.get(i) {
            Some(c) => self.0[i].more(rows, |_, _| *c),
            None => self.0[i].more(rows, |x, y| if y > x.abs() * 0.8 { ORANGE } else if x < 0.0 { PINK } else { PAPER }),
        }
    }

    /// A little more of the first that isn't all there.
    fn more(&mut self) {
        if let Some(i) = self.0.iter().position(|s| s.0.len() < WAYS * WAYS) {
            self.make(i, WAYS / 4);
        }
    }
}

// --- The tide ---------------------------------------------------------------------------------------------------------------------------------

/// How far apart the lines are that a video's printed again in.
const PITCH: f32 = 7.0;

/// How long a face is there for, and how long after a cut before there may be one.
const FACE: f32 = 5.0;
const FIRST: f32 = 3.0;

/// Two drops on the glass: since when, how high they were thrown, and how far either side of the middle, by how wide the picture is.
#[derive(Clone, Copy)]
struct Eyes {
    at: f64,
    high: f32,
    apart: f32,
}

/// How big a drop is, for an eye; and how far each usually is from the middle.
const EYE: f32 = 31.0;
const APART: f32 = 1.0 / 6.0;

impl Eyes {
    /// Thrown now, over an edge as low as `mid`, and their tips no higher than `top`: where they're in the way of the fewest faces, and as they
    /// usually are if it's all one.
    fn thrown(at: f64, (mid, top): (f32, f32), wide: f32, heads: &[(P, f32)]) -> Eyes {
        let hides = |(apart, up): (f32, f32)| -> f32 {
            let y = (mid - up).max(EYE * 1.7 + top);
            let over = |x: f32| heads.iter().map(|((hx, hy), big)| (big / 2.0 + EYE - (hx - x).hypot(hy - y + EYE * 0.3)).max(0.0)).sum::<f32>();
            over(wide * (0.5 - apart)) + over(wide * (0.5 + apart))
        };
        let mut best = ((APART, 190.0), f32::MAX);
        for up in [190.0, 226.0, 158.0] {
            for apart in [APART, 0.215, 0.13, 0.255] {
                let much = hides((apart, up));
                if much < best.1 - 1.0 {
                    best = ((apart, up), much);
                }
            }
        }
        Eyes { at, high: (mid - best.0.1).max(EYE * 1.7 + top), apart: best.0.0 }
    }
}

/// The acid in the picture, and what it's been doing.
#[derive(Default)]
struct Tide {
    /// When it was last told the time; when the video began that's in it; and when the next one does, if that's been said.
    last: Option<f64>,
    cut: f64,
    coming: Option<f64>,
    /// How far up the sides it is now, how loud that's for, and how deep the kick's made it.
    rise: f32,
    deep: f32,
    eyes: Option<Eyes>,
    /// Not before this is there another face.
    again: f64,
    kicks: u32,
    /// Since when it's been paused, and when it last was; and when it was let go on.
    paused: Option<(f64, f64)>,
    let_go: Option<f64>,
    /// How loud it is, for what shows that.
    loud: f32,
}

impl Tide {
    /// What's happened since it was last asked.
    fn hear(&mut self, air: &Air, s: &Stage) {
        let (now, wide) = (air.cue.t, s.wide());
        let before = self.last.unwrap_or(f64::MIN);
        let since = now - before;
        if since == 0.0 {
            return;
        }
        if !(-0.5..3.0).contains(&since) {
            // It's just been switched on, or the clock's gone somewhere else.
            *self = Tide { cut: now - 2.0, coming: self.coming.filter(|c| (now - 0.1..now + 3.0).contains(c)), kicks: air.cue.kicks, ..Tide::default() };
            self.rise = wants(air.heat, 0.0);
        }
        self.last = Some(now);
        if let Some(c) = self.coming
            && now >= c
        {
            (self.cut, self.coming, self.eyes, self.again) = (c, None, None, c + f64::from(FIRST));
        }
        // There's been a picture since with no word that it's paused, so it isn't: however long it is from each picture to the next.
        if let Some((_, last)) = self.paused
            && last < before
        {
            (self.paused, self.let_go) = (None, Some(before));
            // What it was looking with goes back in.
            self.eyes = Some(Eyes { at: now - f64::from(FACE - 0.06), high: 112.0, apart: APART });
        }
        let dt = since.clamp(0.0, 0.1) as f32;
        let to = |rate: f32| 1.0 - (-dt * rate).exp();
        self.rise += (wants(air.heat, self.face(now)) - self.rise) * to(9.0);
        self.loud += (air.cue.loud - self.loud) * to(7.0);
        self.deep += (air.cue.kick * 0.2 - self.deep) * to(if air.cue.kick * 0.2 > self.deep { 40.0 } else { 7.0 });
        let hit = std::mem::replace(&mut self.kicks, air.cue.kicks) != air.cue.kicks && air.cue.kick > 0.5;
        if self.eyes.is_some_and(|e| now - e.at > f64::from(FACE) + 0.7 || now < e.at) {
            self.eyes = None;
        }
        // For the picture the video's all for there's no face in the way of it.
        if air.bare > 0.05
            && let Some(e) = &mut self.eyes
        {
            e.at = e.at.min(now - f64::from(FACE));
        }
        // The first hard kick after a while throws two up. If there isn't one, it does it by itself in the end.
        let waited = now - (self.cut + f64::from(FIRST)).max(self.again);
        if self.eyes.is_none() && self.paused.is_none() && self.coming.is_none() && air.bare <= 0.05 && waited >= 0.0 && (hit || waited > 3.5) {
            // A set's seen whole, so they can go right up it.
            let top = if s.small() { 8.0 } else { ACTION.y as f32 + 2.0 };
            self.eyes = Some(Eyes::thrown(now, (self.edge(wide, now).mid, top), wide, air.heads));
            self.again = now + 9.0;
        }
    }

    /// How much of a face there is, 0 to 1.
    fn face(&self, now: f64) -> f32 {
        self.eyes.map_or(0.0, |e| (now - e.at) as f32).clamp(0.0, 1.0)
    }

    /// Where its top is.
    fn edge(&self, wide: f32, now: f64) -> Edge {
        let t = (now - self.cut).max(0.0) as f32;
        // Up a good way at first, and then half a pixel a frame and less.
        let mid = lerp(404.0, 352.0, out(span(t, 0.9, 2.4))) - 92.0 * out(span(t, 3.0, 21.0) * 0.8) / out(0.8);
        let edge = Edge { left: 0.0, wide, mid, rise: self.rise * (1.0 + self.deep) };
        let k = self.solid(now);
        Edge { mid: lerp(edge.mid, edge.mid.min(296.0), k), rise: lerp(edge.rise, 26.0, k), ..edge }
    }

    /// How much of it's solid acid, as it is while nothing's playing, with its face let down; and nine frames after, it's grinning again.
    fn solid(&self, now: f64) -> f32 {
        let since = |at: f64| out(span((now - at) as f32, 0.0, frames(9.0)));
        match (self.paused, self.let_go) {
            (Some((at, _)), _) => since(at),
            (None, Some(at)) if now >= at => 1.0 - since(at),
            _ => 0.0,
        }
    }
}

/// How far up the sides it goes, by how loud it is and how much of a face there is. Never flat.
fn wants(heat: f32, face: f32) -> f32 {
    34.0 + 34.0 * heat.clamp(0.0, 1.0) + 40.0 * face
}

/// How much of a line there is, for how light the video is there and how far across the line it is; and what four inks come to.
struct Plate {
    /// By how many lines down from the edge, to four; how light it is, in 32nds; and how far across the line, in 32nds: of 15.
    acid: Vec<u8>,
    pink: [u8; 32],
    inks: [[u8; 4]; 256],
    /// How light the video is under the edge, in 32nds, and evened out a little along each row; and room for a row of it.
    lights: Vec<u8>,
    row: Vec<u16>,
}

/// Room for five lines' worth of that, and as many again as it takes for no place in it to be past its end.
const LINES: usize = 8192;

impl Plate {
    fn new() -> Plate {
        // How much of a pixel at `at` (across a line and its gap, 0 to 1) is in a line `wide` of that.
        let cover = |at: f32, wide: f32, pitch: f32| (((wide / 2.0 - (at - 0.5).abs()) * pitch) + 0.5).clamp(0.0, 1.0);
        let mut acid = Vec::with_capacity(LINES);
        for down in 0..5 {
            for l in 0..32 {
                let light = l as f32 / 31.0;
                let wide = lerp(0.0, 0.94, smooth((light - 0.08) / 0.84)).max([1.2, 0.84, 0.50, 0.0, 0.0][down]);
                acid.extend((0..32).map(|i| (cover((i as f32 + 0.5) / 32.0, wide, PITCH) * 15.0 + 0.5) as u8));
            }
        }
        acid.resize(LINES, 0);
        let inks = std::array::from_fn(|i| {
            let (a, p) = ((i / 16) as f32 / 15.0, (i % 16) as f32 / 15.0);
            let [r, g, b] = mix(mix(NIGHT, PINK, p), ACID, a);
            [b, g, r, 255]
        });
        Plate { acid, pink: std::array::from_fn(|i| (cover((i as f32 + 0.5) / 32.0, 0.42, PITCH) * 15.0 + 0.5) as u8), inks, lights: Vec::new(), row: Vec::new() }
    }

    /// The picture under `edge`, printed again: lines that go as its edge does, as thick as it's light there, and a sheet of pink ones over them,
    /// `creep` units along, at an angle.
    fn print(&mut self, s: &mut Stage, edge: &Edge, creep: f32) {
        let (w, h, unit, s_small, s_k) = (s.w, s.h, 1.0 / s.k, s.small(), s.k);
        let fixed = 65536.0 / PITCH;
        let top: Vec<i32> = (0..w).map(|x| (edge.at((x as f32 + 0.5) * unit) * fixed) as i32).collect();
        let highest = top.iter().copied().min().unwrap_or(0) as f32 / fixed;
        let first = ((highest * s.k).max(0.0) as usize).min(h);
        // How light it is on the whole, for a dark one to be printed as well as a bright one.
        let px = s.pixels_mut().as_chunks_mut::<4>().0;
        let light_of = |p: &[u8; 4]| (u32::from(p[2]) * 77 + u32::from(p[1]) * 150 + u32::from(p[0]) * 29) >> 8;
        let (sum, n) = px[first * w..].iter().step_by(97).fold((0, 1), |(s, n), p| (s + light_of(p), n + 1));
        let gain = (105.0 / (sum as f32 / n as f32).max(1.0)).clamp(0.85, 2.4);
        let lights: [u8; 256] = std::array::from_fn(|i| ((i as f32 * gain).min(255.0) / 8.0) as u8 & 31);
        if s_small {
            // Too few pixels for a line to be one: what's light's acid, and what's dark is the night it's on.
            for (y, row) in px.chunks_exact_mut(w).enumerate().skip(first) {
                for (p, top) in row.iter_mut().zip(&top) {
                    if ((y as f32 + 0.5) * unit * fixed) as i32 >= *top {
                        let k = f32::from(lights[light_of(p) as usize & 255]) / 31.0;
                        let [r, g, b] = mix(mix(NIGHT, PINK, 0.80), ACID, smooth((k - 0.26) / 0.16));
                        *p = [b, g, r, 255];
                    }
                }
            }
            return;
        }
        // How thick a line is goes by how light it is toward the middle of it, so that it's a line, whatever's in the video.
        self.lights.resize((h - first) * w, 0);
        self.row.resize(w + 2, 0);
        let gain = (gain * 256.0) as u32;
        for (row, out) in px[first * w..].chunks_exact(w).zip(self.lights.chunks_exact_mut(w)) {
            for (to, p) in self.row[1..].iter_mut().zip(row) {
                *to = light_of(p) as u16;
            }
            (self.row[0], self.row[w + 1]) = (self.row[1], self.row[w]);
            for (o, three) in out.iter_mut().zip(self.row.windows(3)) {
                let light = u32::from(three[0]) + 2 * u32::from(three[1]) + u32::from(three[2]);
                *o = ((light * gain) >> 13).min(31) as u8;
            }
        }
        let middle: [isize; 32] = std::array::from_fn(|i| ((0.5 - (i as f32 + 0.5) / 32.0) * PITCH * s_k * 0.55).round() as isize);
        let last = (h - first).saturating_sub(1) as isize;
        let (sin, cos) = (4.0f32.to_radians().sin(), 4.0f32.to_radians().cos());
        let acid: &[u8; LINES] = self.acid.first_chunk().unwrap_or(&[0; LINES]);
        for (y, row) in px.chunks_exact_mut(w).enumerate().skip(first) {
            let rows: [&[u8]; 32] = middle.map(|m| &self.lights[((y - first) as isize + m).clamp(0, last) as usize * w..][..w]);
            let v = (y as f32 + 0.5) * unit;
            let at = (v * fixed) as i32;
            let mut film = ((v * cos + creep) * fixed) as i32;
            let step = (sin * unit * fixed) as i32;
            for (x, (p, top)) in row.iter_mut().zip(&top).enumerate() {
                film = film.wrapping_add(step);
                let deep = at - top;
                if deep < 0 {
                    continue;
                }
                let (line, across) = (((deep >> 16) as usize).min(4), ((deep >> 11) & 31) as usize);
                let light = usize::from(rows[across][x]);
                let a = acid[(line * 1024 + light * 32 + across) & (LINES - 1)];
                let b = self.pink[((film >> 11) & 31) as usize];
                *p = self.inks[usize::from((a << 4) | b)];
            }
        }
    }
}

impl Plate {
    /// Solid acid under `edge`, to the foot of the picture; or as it comes apart into the lines it's printed in, `wide` of each still there.
    fn acid(s: &mut Stage, edge: &Edge, wide: f32) {
        // A set has no lines to come apart into: it's there or it isn't.
        let wide = if s.small() { wide.round() } else { wide };
        if wide >= 1.0 {
            let (l, r) = (edge.left - 2.0, edge.left + edge.wide + 2.0);
            s.fill(&Path::of(edge.along(l, r, 64).chain([(r, 486.0), (l, 486.0)]).collect()), &Map::ID, ACID);
        } else if wide > 0.0 {
            let (k, acid) = (s.k, pixel(ACID));
            let cover: [u32; 64] = std::array::from_fn(|i| part((wide * (PITCH / 2.0 + 1.25) - 0.5 - ((i as f32 + 0.5) / 64.0 - 0.5).abs() * PITCH) * k));
            let fixed = 65536.0 / (PITCH * k);
            let top: Vec<i32> = edge.tops(s).into_iter().map(|t| (t * fixed) as i32).collect();
            for (y, row) in rows(s).enumerate() {
                let at = ((y as f32 + 0.5) * fixed) as i32;
                for (p, top) in row.iter_mut().zip(&top) {
                    if at > *top {
                        over(p, acid, cover[(((at - top) >> 10) & 63) as usize]);
                    }
                }
            }
        }
    }
}

/// How far the eyes' lids are up, `t` seconds since they were thrown: one of them winks, in some.
fn lids(t: f32, winks: bool) -> [f32; 2] {
    let shut = |from: f32| 1.0 - (span(t, from, frames(2.0)) - span(t, from + frames(4.0), frames(3.0)));
    [if winks { 1.0 } else { shut(2.3) }, shut(2.3)]
}

/// A drop on glass, for an eye: `r` across, `open` of it, and the wet it left above it. `glad` of the way it shuts, and is bent up into an arch,
/// as eyes go that are pleased with themselves.
fn eye(wet: &mut Wet, (x, y): P, r: f32, open: f32, glad: f32, join: f32) {
    let bent = smooth(glad * 2.0 - 1.0);
    if glad > 0.5 {
        // Thickest at the top of it.
        for i in -6..=6 {
            let i = i as f32 / 6.0;
            let a = i * lerp(0.05, 1.16, bent);
            let across = lerp(i * r * 1.12, a.sin() * r * 1.02, bent);
            wet.drop((x + across, y + r * lerp(0.0, 0.62 - a.cos() * 1.02, bent)), r * lerp(0.20, 0.36 - 0.12 * i * i, bent), (1.0, 0.0), 60.0);
        }
        return;
    }
    let open = open.clamp(0.0, 1.0) * (1.0 - smooth(glad * 2.0));
    wet.tear((x, y), r * lerp(1.12, 1.0, open), lerp(0.16, 1.0, open), join);
}

/// What a drop for an eye throws on what's round it, `much` of it: laid before the drop is.
fn halo(s: &mut Stage, (x, y): P, r: f32, much: f32) {
    let (cx, cy, far) = (x * s.k, (y - r * 0.30) * s.k, r * 2.1 * s.k);
    if much <= 0.0 || !(cx + cy).is_finite() {
        return;
    }
    let (acid, w) = (pixel(ACID), s.w);
    let across = ((cx - far).max(0.0) as usize).min(w)..((cx + far).max(0.0) as usize).min(w);
    for (j, row) in rows(s).enumerate().take((cy + far).max(0.0) as usize).skip((cy - far).max(0.0) as usize) {
        let dy = (j as f32 + 0.5 - cy) / far;
        for (i, p) in across.clone().zip(&mut row[across.clone()]) {
            let dx = (i as f32 + 0.5 - cx) / far;
            let near = (1.0 - dx * dx - dy * dy * 0.86).max(0.0);
            over(p, acid, (near * near * much * 150.0) as u32);
        }
    }
}

// --- What's laid over a video -----------------------------------------------------------------------------------------------------------------

/// How tall the capitals are of who a song's by, and of the rest that's said of it; and a strip of film, for as many of its capitals.
const WHO: f32 = 13.0;
const LITTLE: f32 = 9.8;
const STRIP: f32 = 2.0;

/// A strip of film with a line on it, its capitals `cap` tall if there's `room`, and `k` of it there: uncovered from its left, and never moved.
fn strip(s: &mut Stage, text: &str, (x, y): P, cap: f32, room: f32, k: f32, ink: Rgb) {
    if text.trim().is_empty() || k <= 0.0 {
        return;
    }
    let (tall, side) = (cap * STRIP, cap * 0.85);
    let (w, cap) = fitted(&SMALL, text, cap, 7.4, room - side * 2.0, 0.0);
    let wide = (w.wide * cap + side * 2.0) * k.min(1.0);
    s.fill(&Path::rect(x, y, wide, tall), &Map::ID, NIGHT);
    let mut line = Path::default();
    for l in w.letters.iter().filter(|l| side + (l.x + l.wide) * cap <= wide) {
        line = line.and(l.path.moved(&put(x + side + l.x * cap, y + (tall - cap) / 2.0, cap, 0.0)));
    }
    s.fill(&line, &Map::ID, ink);
}

/// A song's name for a room of that size, its capitals no more than `cap` tall, and how far it's pulled out: on one line, or if that'd make it
/// small on two.
fn named(title: &str, cap: f32, room: P) -> (Vec<Rc<Word>>, f32, f32) {
    thread_local! {
        static NAMES: Kept<(Vec<Rc<Word>>, f32, f32)> = const { Kept::new() };
    }
    NAMES.with(|k| k.of(title, [cap, room.0, room.1], || name_for(title, cap, room)))
}

fn name_for(title: &str, cap: f32, (wide, tall): P) -> (Vec<Rc<Word>>, f32, f32) {
    let long = word(cast_for(title, &LOUD), title, 0.0).wide.max(0.1);
    let pulled = (wide / (long * cap)).clamp(1.0, PULLED);
    let one = wide / (long * pulled);
    let least = cap * 0.66;
    if one < least {
        let most = (tall / 2.9).min(cap);
        for i in 0..10 {
            let size = most * (1.0 - 0.055 * i as f32);
            let two = wrapped(&LOUD, title, wide / size, 0.0);
            if two.len() == 2 && two.iter().all(|w| w.wide * size <= wide) {
                let long = two.iter().map(|w| w.wide).fold(0.1, f32::max);
                return (two, size, (wide / (long * size)).clamp(1.0, PULLED));
            }
        }
    }
    let (w, size) = fitted(&LOUD, title, cap, 11.0, wide / pulled, 0.0);
    (vec![w], size, pulled)
}

impl Curve {
    /// The song's name in a sealed tube, under the acid it floats in: it comes up with a little in it, halfway through it's filled past the name,
    /// and when it's full it goes down.
    fn tube(&mut self, s: &mut Stage, l: &Lines, t: f32, left: f32, air: &Air) {
        let tide = self.tide.edge(s.wide(), air.cue.t);
        let (from, to, cap, r) = if l.closing { (54.0, 586.0, 32.0, 42.0) } else { (48.0, 471.0, 24.0, 31.0) };
        let mid = (from + to) / 2.0;
        // Up it comes; and when it's full it's heavier than what it's in.
        let up = past(span(t, 0.0, frames(14.0)), 1.05);
        let down = span(left, 0.0, 0.42);
        let sunk = (1.0 - down).powi(2);
        let (who, rest) = (WHO * STRIP + 3.0, LITTLE * STRIP + 3.0);
        // However low the acid is, it's no lower than has what's to be read in title safe: the last line under it as a song ends, and else its name.
        let place = if l.closing { (tide.mid + r + 24.0).min(438.0 - who - rest * 2.0 - 8.0 - r) } else { (tide.mid + r + 47.0).min(435.0 - r) };
        // Both sways come round in this.
        let clock = (air.cue.t % (10.0 * std::f64::consts::TAU)) as f32;
        let y = lerp(520.0 + r, place, up) + sunk * (560.0 - place) + 1.6 * (clock * 1.7).sin();
        let turn = 0.018 * (clock * 1.1 + 0.6).sin() + (1.0 - up) * 0.10 + sunk * 0.14;
        let m = put(mid, y, 1.0, turn);
        let half = (to - from) / 2.0;
        // It's at the name's feet and then it's over its head, and isn't long on the way: it's there to be read.
        let gone = t.max(0.0) / (t.max(0.0) + left.max(0.0)).max(0.1);
        let full = lerp(0.20, 0.25, gone) * out(span(t, 0.25, frames(12.0))) + 0.57 * smooth(span(gone, 0.44, 0.18)) + 0.40 * smooth(1.0 - span(left, 0.36, 0.34));
        // Its glass; what's in it, level whichever way the glass lies, and up at both its ends.
        s.fill(&Path::round(-half - 5.0, -r - 5.0, half * 2.0 + 10.0, r * 2.0 + 10.0, r + 5.0), &m, NIGHT);
        s.fill(&Path::round(-half - 2.0, -r - 2.0, half * 2.0 + 4.0, r * 2.0 + 4.0, r + 2.0), &m, PAPER);
        let inside = Path::round(-half, -r, half * 2.0, r * 2.0, r);
        s.fill(&inside, &m, NIGHT);
        // It leans a little one way and the other, as what's carried does.
        let level = Edge { left: mid - half, wide: half * 2.0, mid: y + r * (1.0 - 2.0 * full) + 3.0 - 18.0 * self.tide.deep, rise: if full < 0.02 { 0.0 } else { 9.0 } };
        let shrunk = Path::round(-half + 4.0, -r + 4.0, half * 2.0 - 8.0, r * 2.0 - 8.0, r - 4.0);
        poured(s, &shrunk, &m, &level, None);
        // What's of the name in it and what's out of it are each whichever of the two what's behind them isn't.
        let (lines, size, pulled) = named(l.title, cap, (half * 2.0 - r * 1.5, r * 2.0 - 8.0));
        let mut title = Path::default();
        for (i, w) in lines.iter().enumerate() {
            let (wide, top) = (w.wide * size * pulled, (i as f32 - (lines.len() - 1) as f32 / 2.0) * size * 1.55 - size / 2.0);
            for l in &w.letters {
                title = title.and(l.path.moved(&Map([size * pulled, 0.0, l.x * size * pulled - wide / 2.0, 0.0, size, top])));
            }
        }
        poured(s, &title, &m, &level, Some((ACID, NIGHT)));
        // Who by and what from are on film, over the tube while it's low and under it when it's high.
        let film = |n: f32| out(span(t, 0.35 + n * 0.10, frames(9.0))) * (1.0 - off(1.0 - span(left, 0.10 + n * 0.05, 0.22)));
        let x = from + 8.0;
        if l.closing {
            let y = place + r + 8.0;
            strip(s, l.artist, (x, y), WHO, 390.0, film(0.0), ACID);
            strip(s, l.source, (x, y + who), LITTLE, 390.0, film(1.0), PAPER);
            strip(s, l.by, (x, y + who + rest), LITTLE, 390.0, film(2.0), PAPER);
        } else {
            let y = place - r - 6.0 - rest;
            strip(s, l.artist, (x, y - who), WHO, 408.0, film(0.0), ACID);
            strip(s, l.source, (x, y), LITTLE, 408.0, film(1.0), PAPER);
        }
    }

    /// Something true: a flask comes up with it, tips, and pours it out; and when it's been read it's drunk again.
    fn pour(&mut self, s: &mut Stage, text: &str, t: f32, left: f32, air: &Air) {
        let now = air.cue.t;
        self.tide.again = self.tide.again.max(now + 1.5);
        // Where there's nobody's face, for as long as it's there.
        if t < 0.1 || self.poured.is_none_or(|(_, at)| !(-0.2..1.0).contains(&(now - at))) {
            let laps = |(right, y): (bool, f32)| -> f32 {
                let (l, r) = if right { (40.0, 606.0) } else { (34.0, 600.0) };
                air.heads.iter().map(|((x, hy), big)| ((x + big / 2.0).min(r) - (x - big / 2.0).max(l)).max(0.0) * ((hy + big / 2.0).min(y + 62.0) - (hy - big / 2.0).max(y - 66.0)).max(0.0)).sum()
            };
            let best = [(false, 88.0), (true, 88.0), (false, 214.0), (true, 214.0)].into_iter().min_by(|a, b| laps(*a).total_cmp(&laps(*b))).unwrap_or((false, 88.0));
            self.poured = Some((best, now));
        }
        let Some((best, seen)) = &mut self.poured else { return };
        *seen = now;
        let (right, y) = *best;
        let side = if right { -1.0 } else { 1.0 };
        let wide = s.wide();
        let across = |x: f32| if right { wide - x } else { x };
        // Out of the acid in nine, over in six, out in twelve; and back.
        let up = out(span(t, 0.0, frames(9.0))) * (1.0 - off(1.0 - span(left, 0.0, 0.24)));
        let tip = smooth(span(t, 0.28, frames(6.0))) * smooth(span(left, 0.22, frames(6.0)));
        let run = out(span(t, 0.44, frames(12.0))) * smooth(span(left, 0.38, frames(9.0)));
        let turn = side * 70.0f32.to_radians() * tip + side * 0.05 * rung(t - 0.48, 2.6, 6.0) * f32::from(u8::from(t > 0.48));
        let tide = self.tide.edge(wide, now);
        let mid = (across(84.0), lerp(tide.at(across(84.0)) + 90.0, y + 8.0, up));
        let size = 1.12;
        let m = put(mid.0, mid.1, size, turn);
        // The plate's behind it, and what's running into it comes out of its neck.
        const ROOM: f32 = 358.0;
        let (lines, cap) = [15.0, 14.0, 13.0, 12.0, 11.0].into_iter().map(|cap| (wrapped(&SMALL, text, ROOM / cap, 0.0), cap)).find(|(l, _)| l.len() <= 3).unwrap_or_else(|| (wrapped(&SMALL, text, ROOM / 10.0, 0.0), 10.0));
        let widest = lines.iter().map(|w| w.wide).fold(0.1, f32::max);
        let cap = cap.min(ROOM / widest);
        let step = cap * 2.0;
        let tall = lines.len() as f32 * step + 32.0;
        let (l, r) = (188.0, 188.0 + (widest * cap + 54.0).max(150.0));
        let edge = lerp(l + 26.0, r, run);
        let mouth = m.at((0.0, -62.0));
        if run > 0.0 {
            self.wet.over(s, [0.0, y - tall / 2.0 - 40.0, wide, y + tall / 2.0 + 60.0], 4);
            let box_at = |a: f32, b: f32| if right { [wide - b, y - tall / 2.0, wide - a, y + tall / 2.0 - 8.0] } else { [a, y - tall / 2.0, b, y + tall / 2.0 - 8.0] };
            let grown = smooth(run * 2.2);
            let [bl, bt, br, bb] = box_at(l, edge);
            let cy = lerp(mouth.1 + 14.0, y - 4.0, grown);
            self.wet.slab([bl, lerp(cy - 12.0, bt, grown), br, lerp(cy + 12.0, bb, grown)], 22.0, 13.0 * grown, 1.0);
            // The front of it's always the thickest, till it stops.
            let head = 1.0 - run;
            self.wet.drop((across(edge - 14.0), y), (tall * 0.42) * head.min(0.4) * 2.2, (1.0, 0.0), 700.0);
            for i in 0..5 {
                let k = i as f32 / 4.0;
                self.wet.drop((lerp(mouth.0, across(l + 22.0), k), lerp(mouth.1, y - tall * 0.12, k * k)), lerp(13.0, 17.0, k), (1.0, 0.0), 500.0);
            }
            self.wet.ink(s, ACID, 4.0, |_| true);
            let x = if right { wide - r + 24.0 } else { l + 28.0 };
            let top = y - 4.0 - (lines.len() as f32 * step - (step - cap)) / 2.0 + 1.0;
            for (i, w) in lines.iter().enumerate() {
                let y = top + i as f32 * step;
                let mut line = Path::default();
                for l in &w.letters {
                    let at = x + (l.x + l.wide) * cap;
                    if if right { at > wide - edge + 20.0 } else { at < edge - 14.0 } {
                        line = line.and(l.path.moved(&put(x + l.x * cap, y, cap, 0.0)));
                    }
                }
                s.fill(&line, &Map::ID, NIGHT);
            }
        }
        // Itself: what's left in it is level, however it lies; and it's looking at you.
        s.fill(&flask(1.0), &m, NIGHT);
        let full = lerp(0.5, 0.20, run);
        let level = Edge { left: -BULB, wide: BULB * 2.0, mid: BULB * (1.0 - 2.0 * full) + 6.0, rise: 15.0 * lerp(1.0, 0.75, tip) };
        s.fill(&pool(BULB, &level, -turn * 0.72), &m, ACID);
        let shut = 1.0 - (span(t, 2.6, frames(2.0)) - span(t, 2.6 + frames(4.0), frames(3.0)));
        for eye in [-1.0, 1.0] {
            s.fill(&Path::ellipse((eye * 15.5, -13.0), 6.6, 10.0 * lerp(0.16, 1.0, shut)), &m, ACID);
        }
    }

    /// The eyes it waits with, `t` seconds in: half shut, and every four seconds all the way shut for a moment.
    fn dozes(s: &mut Stage, edge: &Edge, t: f32) {
        let (wide, small) = (s.wide(), s.small());
        let up = out(span(t, 0.10, frames(5.0)));
        if up <= 0.0 {
            return;
        }
        let blink = (t - 1.6).rem_euclid(4.0);
        let shut = if t < 1.6 { 0.0 } else { span(blink, 0.0, frames(2.0)) - span(blink, frames(4.0), frames(3.0)) };
        let (r, key) = if small { (54.0, 10.0) } else { (42.0, 3.5) };
        let y = lerp(edge.mid + 60.0, 170.0, up);
        for x in [wide / 3.0, wide * 2.0 / 3.0] {
            // All of a drop in the dark, and what isn't under its lid lit. The lid hangs down in the middle.
            let lid = Edge { left: x - r, wide: r * 2.0, mid: y + r * lerp(0.02, 0.98, shut), rise: r * 0.20 };
            s.fill(&bead(r + key), &put(x, y, 1.0, 0.0), NIGHT);
            poured(s, &bead(r), &put(x, y, 1.0, 0.0), &lid, None);
        }
    }

    /// Nothing's playing, so it waits: patient, and a good deal less pleased.
    fn waits(&mut self, s: &mut Stage, text: &str, air: &Air) {
        let now = air.cue.t;
        let since = match self.tide.paused {
            Some((since, _)) if now >= since => since,
            _ => now,
        };
        self.tide.paused = Some((since, now));
        self.tide.eyes = None;
        let (t, wide, small) = ((now - since) as f32, s.wide(), s.small());
        let edge = self.tide.edge(wide, now);
        let (key, lip) = if small { (10.0, 24.0) } else { (3.5, 9.0) };
        Curve::dozes(s, &edge, t);
        s.fill(&edge.lip(key, 0.0), &Map::ID, NIGHT);
        Plate::acid(s, &edge, self.tide.solid(now));
        s.fill(&edge.lip(0.0, lip), &Map::ID, ACID);
        if small || text.is_empty() {
            return;
        }
        // The word's as big as there's room for, and stands along its mouth.
        let w = word(cast_for(text, &LOUD), text, 0.0);
        let cap = (504.0 / (w.wide.max(0.5) * PULLED)).min(74.0);
        let left = (wide - w.wide * cap * PULLED) / 2.0;
        for (i, l) in w.letters.iter().enumerate() {
            let x = left + (l.x + l.wide / 2.0) * cap * PULLED;
            let k = out(span(t, 0.16 + i as f32 * frames(1.0), frames(6.0)));
            let y = edge.at(x) + 46.0 + (1.0 - k) * 200.0;
            let turn = edge.slope(x).atan();
            s.fill(&l.path, &Map([cap * PULLED, 0.0, -l.wide / 2.0 * cap * PULLED, 0.0, cap, 0.0]).then(put(x, y, 1.0, turn)), NIGHT);
        }
    }
}

// --- The house --------------------------------------------------------------------------------------------------------------------------------

#[derive(Default)]
pub(in super::super) struct Curve {
    tide: Tide,
    wet: Wet,
    plate: Option<Plate>,
    name: Names,
    shine: Shines,
    set: Set,
    dents: Dents,
    bite: Option<Bite>,
    /// When an ident was last laid.
    laid: Option<f64>,
    /// Where a fact was poured, and when it was last seen.
    poured: Option<((bool, f32), f64)>,
}

pub(in super::super) fn new() -> Curve {
    Curve::default()
}

impl Curve {
    /// What takes a while to make is made before it's wanted, a bit of it a picture.
    fn ready(&mut self) {
        if !self.name.more() {
            self.shine.more();
        }
    }

    /// The two drops, up the glass and down again: where each is, how big, how open, and how fast it's going.
    fn looks(&self, wide: f32, now: f64, winks: bool) -> Option<[(P, f32, f32); 2]> {
        let e = self.tide.eyes?;
        let t = (now - e.at) as f32;
        let edge = self.tide.edge(wide, now);
        let open = lids(t, winks);
        Some(std::array::from_fn(|i| {
            let x = wide * [0.5 - e.apart, 0.5 + e.apart][i];
            let up = out(span(t, 0.0, frames(6.0)));
            // It holds a second, creeps, and then it lets go.
            let creep = 15.0 * (t - 1.0).clamp(0.0, FACE - 1.0) + 1500.0 * (t - FACE - i as f32 * 0.07).max(0.0).powi(2);
            let y = lerp(edge.at(x) + 14.0, e.high, up) + creep;
            // A kick sits it down on its foot a little.
            let hit = self.tide.deep * 5.0;
            ((x, y + 2.0 * hit), EYE * (1.0 + 0.05 * hit), open[i] * (1.0 - 0.10 * hit))
        }))
    }
}

/// `path` where `m` puts it, with acid in it up to `edge`; and what's over that in `dry`, if it's anything.
fn poured(s: &mut Stage, path: &Path, m: &Map, edge: &Edge, dry: Option<(Rgb, Rgb)>) {
    let (tops, k) = (edge.tops(s), s.k);
    s.each(path, m, How::Over, |x, y| {
        let under = (y * k - tops.get((x * k) as usize).copied().unwrap_or(0.0) + 0.5).clamp(0.0, 1.0);
        match dry {
            None => (ACID, under),
            Some((up, down)) => (if under >= 1.0 { down } else if under <= 0.0 { up } else { mix(up, down, under) }, 1.0),
        }
    });
}

/// A drop hanging on glass, `r` across and a bit of a point to it.
fn bead(r: f32) -> Path {
    const POINT: f32 = 1.62;
    // From where its shoulders leave the round of it, up to the point, and down again.
    let from = -(1.0 / POINT).asin();
    let round = (0..=40).map(|i| lerp(from, PI - from, i as f32 / 40.0)).map(|a| (a.cos() * r, a.sin() * r));
    let (hx, hy) = (from.cos() * r, from.sin() * r);
    let up = |way: f32| (1..8).map(move |i| i as f32 / 8.0).map(move |k| (way * hx * (1.0 - k) * (1.0 - 0.25 * k), lerp(hy, -POINT * 0.86 * r, k)));
    Path::of(round.chain(up(-1.0)).chain([(0.0, -POINT * 0.88 * r)]).chain(up(1.0).collect::<Vec<_>>().into_iter().rev()).collect())
}

// --- Swallow ----------------------------------------------------------------------------------------------------------------------------------

/// Where the name is, and how tall its capitals are: always there.
fn home(small: bool) -> (P, f32) {
    if small { ((94.0, 116.0), 204.0) } else { ((119.0, 131.0), 188.0) }
}

impl Curve {
    /// The name as it stands, in mercury, `high` of its height, standing on the same line whatever that is. The eye of its p has acid in it,
    /// `full` of the way up.
    fn stands(&mut self, s: &mut Stage, ink: usize, high: f32, full: f32) {
        let ((x, y), cap) = home(s.small());
        let y = y + cap * (1.0 - high);
        self.acid_eye(s, (x, y), (cap, cap * high), full);
        let name = self.name.get();
        if high == 1.0 {
            self.cast(s, ink);
            self.set.laid(s, |_| 256);
            return;
        }
        self.wet.over(s, [x - 8.0, y - 8.0, x + WIDE * cap + 8.0, y + 1.36 * cap * high + 8.0], if s.small() { 1 } else { 2 });
        self.wet.name(name, (x, y), (cap, cap * high), 0.0, 1.0);
        self.wet.metal(s, self.shine.over(ink));
    }

    /// It cast where it stands, once, for as long as it's as it was.
    fn cast(&mut self, s: &mut Stage, ink: usize) {
        if self.set.of == (s.w, s.h, ink) {
            return;
        }
        let ((x, y), cap) = home(s.small());
        self.wet.over(s, [x - 8.0, y - 8.0, x + WIDE * cap + 8.0, y + 1.36 * cap + 8.0], if s.small() { 1 } else { 2 });
        self.wet.name(self.name.get(), (x, y), (cap, cap), 0.0, 1.0);
        let (left, top, wide, tall) = (self.wet.x, self.wet.y, (self.wet.w - 1) * self.wet.each, (self.wet.h - 1) * self.wet.each);
        let mut px = vec![0u32; wide * tall];
        let all = Cell::from_mut(&mut px[..]).as_slice_of_cells();
        self.wet.metal_where(s, self.shine.over(ink), |(x, y), c, much| {
            if let Some(p) = all.get((y - top) * wide + x - left) {
                p.set(c & 0xff_ffff | much.min(255) << 24);
            }
            0
        });
        self.set = Set { of: (s.w, s.h, ink), left, top, wide, px };
    }

    /// What's in the eye of its p: acid, and it smiles in there as well.
    fn acid_eye(&self, s: &mut Stage, (x, y): P, (cap, high): (f32, f32), full: f32) {
        if full <= 0.0 {
            return;
        }
        let edge = Edge { left: x + 0.30 * cap, wide: 0.32 * cap, mid: y + lerp(0.86, 0.36, full) * high, rise: 0.045 * high };
        let grown = Map([cap * 1.12, 0.0, x - DROP.0 * cap * 0.12, 0.0, high * 1.10, y - DROP.1 * high * 0.10]);
        poured(s, &logo().drop, &grown, &edge, None);
    }

    /// The motto, on a strip of film under the name: out from its left in nine frames, and off the same way.
    fn motto(s: &mut Stage, at: f32, from: f32, to: f32) {
        // Its letters are worked out well before they're wanted, while there's little else to do.
        let w = word(cast_for(t::MOTTO.t(), &LOUD), t::MOTTO.t(), 0.06);
        let k = out(span(at, from, frames(9.0))) - off(span(at, to - frames(7.0), frames(7.0)));
        if s.small() || k <= 0.0 {
            return;
        }
        // From the left of the H to the right of the 1, however long it is.
        let ((x, y), size) = home(false);
        let (left, wide) = (x + 0.86 * size, (WIDE - 0.86) * size);
        let cap = ((wide - 26.0) / (w.wide * PULLED).max(1.0)).min(17.0);
        let (top, tall) = (y + size + 14.0, 32.0);
        s.fill(&Path::rect(left, top, wide * k, tall), &Map::ID, NIGHT);
        // It's uncovered as it comes, not moved.
        let from = left + (wide - w.wide * cap * PULLED) / 2.0;
        for l in w.letters.iter().filter(|l| from + (l.x + l.wide) * cap * PULLED <= left + wide * k - 6.0) {
            s.fill(&l.path, &Map([cap * PULLED, 0.0, from + l.x * cap * PULLED, 0.0, cap, top + (tall - cap) / 2.0]), ACID);
        }
    }

    /// 1. The picture grins, and then it's swallowed by its own mouth.
    fn swallow(&mut self, s: &mut Stage, at: f32, air: &Air) {
        let (wide, now) = (s.wide(), air.cue.t);
        let tide = self.tide.edge(wide, now);
        if at < 0.80 + 0.24 {
            let from = if air.still.is_some() { Edge { mid: 600.0, ..tide } } else { tide };
            let depth = lerp(76.0, 122.0, air.chance(11));
            // It's got there in nine frames; it's pleased; and then it's over its own eyes.
            let there = out(span(at, 0.0, frames(9.0)));
            let glee = smooth(span(at, 0.60, frames(4.0)));
            let over = span(at, 0.80, 0.22);
            let over = over * over * (2.0 - over);
            let edge = Edge { left: 0.0, wide, mid: lerp(lerp(from.mid, from.mid.min(330.0), there), -40.0, over), rise: lerp(lerp(from.rise, depth, there) * (1.0 + 0.16 * glee), 60.0, over) };
            s.fill(&edge.lip(if s.small() { 10.0 } else { 3.5 }, 0.0), &Map::ID, NIGHT);
            Plate::acid(s, &edge, if air.still.is_some() { 1.0 } else { span(at, 0.0, frames(5.0)) });
            s.fill(&edge.lip(0.0, 12.0), &Map::ID, ACID);
            // Its eyes: one of them's five frames behind.
            self.wet.over(s, [wide * 0.2, 0.0, wide * 0.8, (edge.mid + 20.0).max(20.0)], if s.small() { 1 } else { 4 });
            self.wet.tide(&edge, 1.0);
            let slow = usize::from(air.chance(12) < 0.5);
            for i in 0..2 {
                let from = 0.34 + if i == slow { frames(5.0) } else { 0.0 };
                let up = out(span(at, from, frames(4.0)));
                if up <= 0.0 {
                    continue;
                }
                let x = wide * [1.0 / 3.0, 2.0 / 3.0][i];
                // One play in twelve the late one doesn't stick.
                let slips = if i == slow && air.chance(13) < 0.083 { 1500.0 * (at - 0.60).max(0.0).powi(2) } else { 0.0 };
                let y = lerp(edge.at(x) + 34.0, 138.0, up) + slips;
                let r = if s.small() { 44.0 } else { 36.0 };
                eye(&mut self.wet, (x, y), r, 1.0, glee, 2200.0);
                halo(s, (x, y), r, span(edge.at(x) - y, 10.0, 50.0));
            }
            let tops = edge.tops(s);
            self.wet.ink(s, ACID, if s.small() { 10.0 } else { 3.5 }, |(x, y)| (y as f32) < tops[x] + 2.0);
            return;
        }
        // Then there's nothing but acid; and when the name's together, it goes, and it's still smiling.
        let gone = span(at, 1.60, 0.35);
        let gone = gone * gone * (3.0 - 2.0 * gone);
        if gone <= 0.0 {
            s.ground(ACID);
        } else if at < 1.95 + frames(5.0) {
            let edge = Edge { left: 0.0, wide, mid: lerp(-40.0, tide.mid, gone), rise: lerp(118.0, tide.rise, gone) };
            s.fill(&edge.lip(if s.small() { 10.0 } else { 3.5 }, 0.0), &Map::ID, NIGHT);
            Plate::acid(s, &edge, 1.0 - span(at, 1.95, frames(5.0)));
            s.fill(&edge.lip(0.0, 12.0), &Map::ID, ACID);
        }
        Curve::motto(s, at, 1.95, 2.75);
        let ((x, y), cap) = home(s.small());
        let run = at - 2.75;
        let set = span(at, 1.36, 0.20);
        if set >= 1.0 && run < 0.0 {
            // Three late, a sixteenth too far, and still by fourteen.
            let high = 1.0 - 0.06 * rung(at - 1.56, 3.2, 9.0) * f32::from(u8::from(at < 2.05));
            self.stands(s, ON_ACID, high, lerp(1.0, 0.5, gone));
            return;
        }
        let name = self.name.get();
        self.wet.over(s, [x - 40.0, 0.0, x + WIDE * cap + 40.0, 480.0], if s.small() { 1 } else { 3 });
        if run >= 0.0 {
            // Its feet let go first, and the rest of it's drawn out after them.
            let (down, long) = (6200.0 * run * run, 1.0 + 5.0 * run + 14.0 * run * run);
            self.wet.name(name, (x, y + down), (cap, cap * long), span(run, 0.05, 0.2) * 0.8, 1.0);
            for (i, (fx, fy)) in [(0.15, 1.30), (1.01, 0.94), (1.50, 0.94), (2.07, 0.94)].into_iter().enumerate() {
                let lead = 500.0 * run * (0.7 + 0.6 * chance(air.seed, 60 + i as u32));
                self.wet.drop((x + fx * cap, y + down + fy * cap * long + lead), 0.13 * cap, (1.0 + run * 5.0, PI / 2.0), 900.0);
            }
        } else {
            for (i, ((hx, hy), r)) in name.beads.iter().enumerate() {
                let n = i as u32;
                let late = 0.96 + 0.32 * chance(air.seed ^ 0x51, n);
                let k = span(at, late, 0.26 + 0.06 * (1.0 - r / 0.2).clamp(0.0, 1.0));
                if k <= 0.0 {
                    continue;
                }
                let go = past(k, 0.9);
                let speed = 1.0 + 0.9 * (1.0 - k) * f32::from(u8::from(k < 1.0));
                let from = (x + hx * cap + 170.0 * (chance(air.seed ^ 0x52, n) - 0.5), -50.0 - 60.0 * chance(air.seed ^ 0x53, n));
                let to = (x + hx * cap, y + hy * cap);
                let turn = (to.1 - from.1).atan2(to.0 - from.0);
                self.wet.drop((lerp(from.0, to.0, go), lerp(from.1, to.1, go)), r * cap * lerp(1.12, 0.86, set), (speed, turn), 260.0);
            }
            if set > 0.0 {
                self.wet.name(name, (x, y), (cap, cap), 1.0 - set, 260.0 * (1.0 - set) + 1.0);
            }
        }
        self.wet.metal(s, self.shine.over(ON_ACID));
    }
}

// --- Dent -------------------------------------------------------------------------------------------------------------------------------------

/// A sheet of line film: what its rings are the shape of, where the middle of them is, and how far apart they are.
#[derive(Clone, Copy)]
struct Film {
    shape: usize,
    at: P,
    pitch: f32,
}

impl Film {
    /// How far out each pixel of a row is, as its rings go, in pixels: round, or as a drop is, or with seven sides.
    fn outs(&self, k: f32, y: usize, out: &mut [f32]) {
        let (cx, dy) = (self.at.0 * k - 0.5, y as f32 + 0.5 - self.at.1 * k);
        match self.shape {
            0 => {
                for (x, o) in out.iter_mut().enumerate() {
                    let dx = x as f32 - cx;
                    *o = (dx * dx + dy * dy).sqrt();
                }
            }
            1 => {
                // Straight up its shoulders to a point, from where those touch the round of it.
                const LEAN: P = (0.866, -0.5);
                for (x, o) in out.iter_mut().enumerate() {
                    let dx = (x as f32 - cx).abs();
                    let (on, past) = (dx * LEAN.0 + dy * LEAN.1, dy * LEAN.0 - dx * LEAN.1);
                    let round = (dx * dx + dy * dy).sqrt();
                    *o = if past < 0.0 { on } else { round };
                }
            }
            _ => {
                const WAYS: [P; 4] = [(0.0, -1.0), (0.7818, -0.6235), (0.9749, 0.2225), (0.4339, 0.9010)];
                let [a, b, c, d] = WAYS.map(|w| (w.0, w.1 * dy));
                let most = |a: f32, b: f32| if a > b { a } else { b };
                for (x, o) in out.iter_mut().enumerate() {
                    let dx = (x as f32 - cx).abs();
                    *o = most(most(a.1, dx * b.0 + b.1), most(dx * c.0 + c.1, dx * d.0 + d.1));
                }
            }
        }
    }

    /// How much of a line there is where, of lines `wide` of the way from each to the next, in 64ths of that; of 256.
    fn lines(&self, wide: f32, k: f32) -> [u32; 64] {
        std::array::from_fn(|i| part((wide * (self.pitch / 2.0 + 0.5) - 0.5 - ((i as f32 + 0.5) / 64.0 - 0.5).abs() * self.pitch) * k))
    }

    /// Which of those 64 it is, `far` pixels out, times this.
    fn each(&self, k: f32) -> f32 {
        64.0 / (self.pitch * k)
    }
}

/// Which 64th of the way from a line to the next it is, so many of them out: a whole number's lowest bits are the last ones of this one's.
#[inline(always)]
fn sixty_fourth(far: f32) -> u32 {
    (far + 12_582_911.5).to_bits() & 63
}

/// The name in mercury when it's still: which picture's and before which ink, and each pixel of a box round it, its color, and above that how
/// much of it there is, of 255.
#[derive(Default)]
struct Set {
    of: (usize, usize, usize),
    left: usize,
    top: usize,
    wide: usize,
    px: Vec<u32>,
}

impl Set {
    /// It where it stands, as much of it at each pixel as `of` says, of 256.
    fn laid(&self, s: &mut Stage, of: impl Fn((usize, usize)) -> u32) {
        for ((y, row), cast) in rows(s).enumerate().skip(self.top).zip(self.px.chunks_exact(self.wide.max(1))) {
            for ((x, p), c) in row.iter_mut().enumerate().skip(self.left).zip(cast) {
                let much = c >> 24;
                if much > 0 {
                    over(p, *c, ((much + (much >> 7)) * of((x, y))) >> 8);
                }
            }
        }
    }
}

impl Curve {
    /// 2. Film over film; and something under them wants to be read.
    fn dent(&mut self, s: &mut Stage, at: f32, air: &Air) {
        let small = s.small();
        let pick = |what: u32, n: usize| ((air.chance(what) * n as f32) as usize).min(n - 1);
        let nine = pick(21, 9);
        let pitch = if small { 46.0 } else { 8.0 };
        let one = Film { shape: pick(22, 3), at: (s.wide() * (0.25 + 0.25 * (nine % 3) as f32), 110.0 + 130.0 * (nine / 3) as f32), pitch };
        let ink = INKS[pick(24, 3)];
        // The second sheet's slid on in nine frames, and creeps from then on.
        let way = pick(23, 16) as f32 / 16.0 * TAU;
        let laid = span(at, 0.42, frames(12.0));
        let off_by = 26.0 + 190.0 * (1.0 - out(laid)) + 15.0 * (at - 0.8).max(0.0);
        let two = Film { at: (one.at.0 + way.cos() * off_by, one.at.1 + way.sin() * off_by), pitch: pitch * 1.05, ..one };
        // Mercury's timing, for it's mercury that's pushing.
        let push = span(at, 0.98, frames(11.0));
        let push = if push >= 1.0 { 1.0 } else { past(push, 1.05) } * (1.0 + self.tide.deep);
        // There aren't the pixels on a set to read a dent by, so it's inked as it comes.
        let inked = span(at, if small { 1.04 } else { 1.36 }, frames(2.0));
        let ((nx, ny), cap) = home(small);
        let most = {
            let mut ends = vec![0.0f32; s.w];
            [0, s.h.saturating_sub(1)].into_iter().map(|y| (one.outs(s.k, y, &mut ends), ends[0].max(ends[s.w - 1])).1).fold(0.0, f32::max) / s.k
        };
        let grown = most * smooth(span(at, 0.0, 0.5)) + 8.0;
        if at < 1.60 + 0.36 {
            // How far each place on the name's pushed out, worked out the once: a bit of it at a time, before it's pushed.
            let (w, k, unit) = (s.w, s.k, 1.0 / s.k);
            let (dw, dh) = (((WIDE + 0.04) * cap * k) as usize + 1, (1.40 * cap * k) as usize + 1);
            let (left, top) = (((nx - 0.02 * cap) * k) as usize, ((ny - 0.02 * cap) * k) as usize);
            if self.dents.of != (w, s.h) {
                self.dents = Dents { of: (w, s.h), left, top, wide: dw, high: Vec::new() };
            }
            let made = self.dents.high.len()..dw * (dh as f32 * span(at, 0.60, 0.34)).ceil() as usize;
            if !made.is_empty() {
                let name = self.name.get();
                let high = |i: usize| {
                    let (x, y) = (((left + i % dw) as f32 + 0.5) * unit, ((top + i / dw) as f32 + 0.5) * unit);
                    let v = name.at((x - nx) / cap, (y - ny) / cap)[0];
                    // Where there's no room for a line to bend, it's a whole line further out as soon as it's on it.
                    (if small { (v * 60.0).clamp(0.0, 1.0) } else { v.max(0.0).sqrt() / 0.17 }, part(v * cap / 0.30 * k))
                };
                self.dents.high.extend(made.map(high));
            }
            let dents = &self.dents;
            let far = if small { pitch * 0.5 } else { 17.0 } * push * k;
            let (mut outs, mut under, mut at_both) = (vec![0.0f32; w], vec![0.0f32; w], vec![0u32; w]);
            let (first, second) = (one.lines(0.5, k), two.lines(0.5, k));
            let (each, other) = (one.each(k), two.each(k));
            let on = (inked * 256.0) as u32;
            let two_laid = if small { 0 } else { (laid.min(1.0) * 256.0) as u32 };
            // What a line is on night, by where it is on the one sheet, 64 times that, and where on the other.
            let shade = |c: Rgb| -> Vec<u32> {
                let line = |i: usize| (first[i / 64] * (256 - ((second[i % 64] * two_laid) >> 8))) >> 8;
                (0..64 * 64).map(|i| blend(pixel(NIGHT), pixel(c), line(i))).collect()
            };
            let (paper, inky) = (shade(PAPER), shade(ink));
            let (paper, inky): (&[u32; 4096], &[u32; 4096]) = (paper.first_chunk().unwrap_or(&[0; 4096]), inky.first_chunk().unwrap_or(&[0; 4096]));
            let going: Vec<[u32; 64]> = (0..if at < 1.60 { 0 } else { (most / one.pitch) as usize + 2 })
                .map(|ring| {
                    let gone = span(at, 1.60 + 0.20 * (1.0 - ring as f32 * one.pitch / most).max(0.0), 0.15);
                    if gone >= 1.0 { [0; 64] } else if gone <= 0.0 { [256; 64] } else { one.lines(1.0 - smooth(gone), k) }
                })
                .collect();
            for (y, row) in rows(s).enumerate() {
                one.outs(k, y, &mut outs);
                let pushed = y.checked_sub(dents.top).and_then(|j| dents.high.get(j * dents.wide..(j + 1) * dents.wide)).unwrap_or(&[]);
                if push > 0.0 {
                    for (o, (h, _)) in outs[dents.left.min(w)..].iter_mut().zip(pushed) {
                        *o += h * far;
                    }
                }
                if two_laid > 0 {
                    two.outs(k, y, &mut under);
                }
                for ((i, far), u) in at_both.iter_mut().zip(&outs).zip(&under) {
                    *i = sixty_fourth(far * each) << 6 | sixty_fourth(u * other);
                }
                if at < 0.50 {
                    // It's still spreading.
                    for ((p, far), i) in row.iter_mut().zip(&outs).zip(&at_both) {
                        if *far < grown * k + 1.0 {
                            over(p, paper[*i as usize & 4095], part(grown * k - far));
                        }
                    }
                } else if at < 1.60 {
                    for (p, i) in row.iter_mut().zip(&at_both) {
                        *p = paper[*i as usize & 4095].to_le_bytes();
                    }
                    if on > 0 {
                        for ((p, i), (_, there)) in row.iter_mut().zip(&at_both).skip(dents.left).zip(pushed) {
                            over(p, inky[*i as usize & 4095], (there * on) >> 8);
                        }
                    }
                } else {
                    // It's slit between the lines, and the slits get wider till there's no line left: the furthest out first.
                    for ((p, far), i) in row.iter_mut().zip(&outs).zip(&at_both) {
                        let at = (far * each) as u32 as usize;
                        let left = going.get(at >> 6).map_or(0, |lines| lines[at & 63]);
                        if left > 0 {
                            over(p, paper[*i as usize & 4095], left);
                        }
                    }
                }
            }
        }
        // The lines that are on it get wider till they touch, and that's mercury; and at the end they go as they came.
        let wide = lerp(0.5, 1.0, smooth(span(at, 1.62, 0.26))) * (1.0 - span(at, 2.75, 0.25));
        if at > 1.20 {
            self.cast(s, pick(24, 3));
        }
        if at < 1.60 || wide <= 0.0 {
            return;
        }
        let k = s.k;
        let film = if at < 2.3 { one } else { Film { pitch: if small { 46.0 } else { 16.0 }, ..one } };
        if wide >= 1.0 {
            self.set.laid(s, |_| 256);
        } else {
            let (w, lines, each, top) = (s.w, film.lines(wide, k), film.each(k), self.set.top);
            let mut outs = vec![0.0f32; self.set.px.len() / self.set.wide.max(1) * w];
            for (j, row) in outs.chunks_exact_mut(w).enumerate() {
                film.outs(k, top + j, row);
            }
            self.set.laid(s, |(x, y)| lines[(outs.get((y - top) * w + x).copied().unwrap_or(0.0) * each) as u32 as usize & 63]);
        }
        self.acid_eye(s, (nx, ny), (cap, cap), 0.5 * span(at, 1.75, frames(9.0)) * (1.0 - span(at, 2.7, 0.15)));
    }
}

// --- Nineteen and one -------------------------------------------------------------------------------------------------------------------------

/// How big a tile is, how many there are in the picture, and how big a flask is on one: inside its glass, and where the middle of it is.
const TILE: P = (128.0, 120.0);
const ACROSS: i32 = 5;
const DOWN: i32 = 4;
const BULB: f32 = 41.0;
const MIDDLE: P = (64.0, 71.0);

/// A round-bottomed flask, its middle at nothing: dark, as it is with a lamp behind it. `big` is how big it's seen, for it to be round.
fn flask(big: f32) -> Path {
    Path::sided((0.0, 0.0), BULB + 5.0, (48.0 * big.max(1.0).sqrt()).min(160.0) as usize, 0.0).and(Path::rect(-14.0, -59.0, 28.0, 26.0)).and(Path::round(-19.0, -65.0, 38.0, 9.0, 4.0))
}

/// The part of a round flask `r` across that's under `edge`, as it goes where it's `turn`ed to.
fn pool(r: f32, edge: &Edge, turn: f32) -> Path {
    // Where it meets the glass, on either side.
    let meets = |way: f32| {
        let (mut near, mut far) = (0.0f32, r);
        for _ in 0..12 {
            let x = (near + far) / 2.0;
            if x.hypot(edge.at(way * x)) < r { near = x } else { far = x }
        }
        way * near
    };
    let (a, b) = (meets(-1.0), meets(1.0));
    let (from, to) = (edge.at(b).atan2(b), edge.at(a).atan2(a));
    let to = if to < from { to + TAU } else { to };
    Path::of(edge.along(a, b, 18).chain((1..32).map(|i| lerp(from, to, i as f32 / 32.0)).map(|w| (w.cos() * r, w.sin() * r))).collect()).moved(&Map::turn(turn))
}

impl Curve {
    /// 3. Nineteen of them are delighted.
    fn nineteen(&mut self, s: &mut Stage, at: f32, air: &Air) {
        let small = s.small();
        let pick = |what: u32, n: i32| ((air.chance(what) * n as f32) as i32).min(n - 1);
        let (sx, sy) = if small { (1 + pick(31, 3), 1 + pick(32, 2)) } else { (pick(31, ACROSS), pick(32, DOWN)) };
        let sulks = |i: i32, j: i32| (i, j) == (sx, sy);
        let middle = |i: i32, j: i32| (i as f32 * TILE.0 + MIDDLE.0, j as f32 * TILE.1 + MIDDLE.1);
        if at < 1.75 {
            // The wall's tipped one way, back past level, and put straight. What's in it's a little behind.
            let first = if air.chance(33) < 0.5 { 1.0 } else { -1.0 };
            let lean = |at: f32| first * (14.0 * smooth(span(at, 0.50, 0.20)) - 24.0 * smooth(span(at, 0.74, 0.22)) + 10.0 * smooth(span(at, 0.98, 0.18))).to_radians();
            let turn = lean(at);
            let slosh = (lean(at - 0.10) - turn) * 0.9 - turn;
            // It's straight at the sulking one that the camera goes, nine times as near in six frames.
            let near = span(at, 1.50, 0.22);
            let near = near * near * (1.6 - 0.6 * near);
            let (from, to) = (if small { 1.75 } else { 1.0 }, 10.5f32);
            let zoom = from * (to / from).powf(near);
            let there = middle(sx, sy);
            let here = if small { (there.0 + if sx > 1 { -56.0 } else { 56.0 }, there.1 + if sy > 1 { -46.0 } else { 46.0 }) } else { (320.0, 240.0) };
            let left = (to / zoom - 1.0) / (to / from - 1.0);
            let eye_at = (lerp(there.0, here.0, left), lerp(there.1, here.1, left));
            if at >= 0.50 {
                s.ground(NIGHT);
            }
            let wall = Map::shift(-eye_at.0, -eye_at.1).then(Map::scale(zoom, zoom)).then(Map::turn(turn)).then(Map::shift(s.wide() / 2.0, 240.0));
            let glass = flask(zoom);
            let look_at = smooth(span(at, 1.19, frames(4.0)));
            // One play in twelve they've got the wrong one, for a moment.
            let wrong = (air.chance(34) < 0.085).then_some(((sx + 2) % ACROSS, (sy + 1) % DOWN));
            let odd = pick(35, 19);
            // It fills to its neck as we get there; and once there's nothing to see but what's in it, that's all that's drawn.
            let full = smooth(span(at, 1.52, 0.18));
            let (px, py) = wall.at(there);
            let all = full >= 1.0 && BULB * zoom > (px.abs().max((s.wide() - px).abs())).hypot(py.abs().max((480.0 - py).abs())) + 12.0;
            let mut sulking = None;
            for j in -1..=DOWN {
                for i in -1..=ACROSS {
                    if all && !sulks(i, j) {
                        continue;
                    }
                    let mid = middle(i, j);
                    // From the middle out, each in six frames.
                    let far = ((i as f32 - 2.0).abs() + (j as f32 - 1.5).abs() * 0.8 + chance(air.seed, (i + 9 * j + 40) as u32) * 0.8) / 4.6;
                    let k = out(span(at, far.min(1.0) * (0.50 - frames(6.0)), frames(6.0)));
                    let m = Map::scale(k, k).then(Map::shift(mid.0, mid.1)).then(wall);
                    let (cx, cy) = m.at((0.0, 0.0));
                    let reach = 100.0 * zoom;
                    if k <= 0.0 || cx < -reach || cy < -reach || cx > s.wide() + reach || cy > 480.0 + reach {
                        continue;
                    }
                    if sulks(i, j) {
                        sulking = Some((m, k));
                    }
                    if all {
                        continue;
                    }
                    let ground = [PINK, ORANGE, PAPER][(i + 2 * j + 12 + pick(36, 3)).rem_euclid(3) as usize];
                    s.fill(&Path::rect(-MIDDLE.0 - 0.3, -MIDDLE.1 - 0.3, TILE.0 + 0.6, TILE.1 + 0.6), &m, ground);
                    s.fill(&glass, &m, NIGHT);
                    if sulks(i, j) {
                        continue;
                    }
                    let edge = Edge { left: -BULB, wide: BULB * 2.0, mid: 11.0, rise: 15.0 };
                    s.fill(&pool(BULB, &edge, slosh), &m, ACID);
                    // They all look at it, but for one that looks the other way.
                    let to = match wrong {
                        Some(w) if at < 1.34 => middle(w.0, w.1),
                        _ => there,
                    };
                    let (dx, dy) = (to.0 - mid.0, to.1 - mid.1);
                    let way = if i + j * ACROSS == odd { -11.0 } else { 11.0 } * look_at / dx.hypot(dy).max(1.0);
                    for side in [-1.0, 1.0] {
                        s.fill(&Path::ellipse((side * 15.5 + dx * way, -14.0 + dy * way), 6.4, 9.6), &m, ACID);
                    }
                }
            }
            if let Some((m, k)) = sulking {
                let (at_mid, size) = (m.at((0.0, 0.0)), zoom * k);
                let edge = Edge { left: -BULB * size, wide: BULB * 2.0 * size, mid: lerp(-1.0, -62.0, full) * size, rise: -17.0 * (1.0 - full) * size };
                let r = BULB * size;
                self.wet.over(s, [at_mid.0 - r - 8.0, at_mid.1 - r - 8.0, at_mid.0 + r + 8.0, at_mid.1 + r + 8.0], if small { 1 } else if zoom > 5.0 { 8 } else if zoom > 2.0 { 4 } else { 2 });
                self.wet.held(at_mid, r, &edge, turn + slosh, lerp(0.34, 1.2, full) * r);
                // While there's little of it, only the bend of its top is light: it's that which sulks.
                self.wet.horizon = ((at_mid.0, at_mid.1 - lerp(0.75, 0.0, full) * r), (0.0, lerp(0.32, 0.10, full) / r));
                // It shuts its eyes at them.
                let shut = smooth(span(at, 1.32, frames(3.0)));
                for side in [-1.0, 1.0] {
                    let e = m.at((side * 15.5, -17.0));
                    self.wet.drop(e, 8.6 * size * lerp(1.0, 0.66, shut), (lerp(1.16, 0.45, shut), PI / 2.0 + turn), 1.0);
                }
                self.wet.metal(s, self.shine.over(ON_WALL));
            }
            return;
        }
        // Nothing but metal: and it draws in, and it's the name. At the end it goes under.
        let ((x, y), cap) = home(small);
        let k = span(at, 1.75, 0.22);
        if k >= 1.0 {
            let sink = (at - 2.75).max(0.0);
            let tide = self.tide.edge(s.wide(), air.cue.t);
            let high = 1.0 - 0.06 * rung(at - 1.97, 3.2, 9.0) * f32::from(u8::from(at < 2.5));
            if sink <= 0.0 {
                self.stands(s, ON_WALL, high, 0.5 * out(span(at, 2.0, frames(9.0))));
                return;
            }
            let y = y + 5200.0 * sink * sink;
            let name = self.name.get();
            self.wet.over(s, [x - 8.0, y - 8.0, x + WIDE * cap + 8.0, 480.0], if small { 1 } else { 2 });
            self.wet.name(name, (x, y), (cap, cap), 0.0, 1.0);
            let tops = tide.tops(s);
            self.wet.metal_where(s, self.shine.over(ON_WALL), |(x, y), _, much| if (y as f32) < tops[x] + 1.0 { much } else { 0 });
            return;
        }
        let more = 1.35 * (1.0 - smooth(k.powf(0.8)));
        // It's worked out more coarsely while there's hardly a bend in it.
        self.wet.over(s, [0.0, 0.0, s.wide(), 480.0], if s.h <= 90 { 1 } else if s.h <= 200 { 2 } else if more > 0.24 { 8 } else { 4 });
        self.wet.drawn_in(self.name.get(), (x, y), cap, more);
        self.wet.metal(s, self.shine.over(ON_WALL));
    }
}

// --- Bite -------------------------------------------------------------------------------------------------------------------------------------

/// Zinc, as it's scratched; the wax she paints on it with, and what a brush leaves of it; and what acid does to the rest.
const ZINC: Rgb = [0x8a, 0x8e, 0x9c];
const ZINC_LIT: Rgb = [0xc9, 0xcd, 0xd8];
/// How far round the name wax is worked out.
const MARGIN: f32 = 12.0;

/// A plate, and what's going to happen to it: each part of it worked out as it's first wanted.
#[derive(Default)]
struct Bite {
    seed: u32,
    /// Its pixels, how many of them there are to a row, and from which row down they've been made.
    w: usize,
    plate: Vec<u32>,
    made: usize,
    /// The wax, for each pixel of a box round the name: where that begins, how wide it is, and what's at each.
    left: usize,
    top: usize,
    wide: usize,
    wax: Vec<Dab>,
    /// Where it's eaten through, on a net of every fourth pixel or so: how much of its strength the acid needs for it, in units.
    bw: usize,
    each: usize,
    bitten: Vec<f32>,
}

/// A pixel of the wax: how far in from its ragged edge it is, how far into the zinc that's kept round it, when the brush first gets to it, 0 to
/// 1, and which of its colors it is then: 0 dark, 2 light; and when it's last there (more than 1 if that's the same), and its color from then on.
#[derive(Clone, Copy)]
struct Dab {
    deep: f32,
    kept: f32,
    when: f32,
    thick: u8,
    again: f32,
    then: u8,
}

/// The strokes she paints it in: from where to where, and from when till when. The second goes out, round a half circle and back, for the bowl
/// of the p: `BOWL` is the middle of that and how big it is.
const STROKES: [(P, P, f32, f32); 7] = [
    ((0.15, 0.24), (0.15, 1.36), 0.00, 0.17),
    ((0.15, 0.38), (0.15, 0.86), 0.17, 0.34),
    ((1.01, 0.00), (1.01, 1.00), 0.38, 0.50),
    ((1.50, 0.00), (1.50, 1.00), 0.52, 0.64),
    ((1.01, 0.49), (1.50, 0.49), 0.66, 0.72),
    ((1.72, 0.34), (2.04, 0.02), 0.76, 0.84),
    ((2.07, 0.00), (2.07, 1.00), 0.86, 1.00),
];
const BOWL: (P, f32) = ((0.42, 0.62), 0.24);

/// Where a place is by a stroke: how far off the middle of it, how far along it, and how long all of it is.
fn along_stroke(n: usize, (x, y): P) -> (f32, f32, f32) {
    let (a, b, ..) = STROKES[n % STROKES.len()];
    if n == 1 {
        let ((cx, cy), r) = BOWL;
        let (out, round) = (cx - a.0, PI * r);
        return if x > cx {
            let (dx, dy) = (x - cx, y - cy);
            (dx.hypot(dy) - r, out + (dx.atan2(-dy)).clamp(0.0, PI) * r, out * 2.0 + round)
        } else if y < cy {
            (cy - r - y, x - a.0, out * 2.0 + round)
        } else {
            (y - cy - r, out * 2.0 + round - (x - a.0), out * 2.0 + round)
        };
    }
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let long = dx.hypot(dy);
    (((x - a.0) * dy - (y - a.1) * dx) / long, ((x - a.0) * dx + (y - a.1) * dy) / long, long)
}

impl Bite {
    /// The zinc, from row `from` down: rolled one way, and scratched every way since.
    fn plate(&mut self, s: &Stage, from: usize) {
        let (w, h, unit, seed) = (s.w, s.h, 1.0 / s.k, self.seed);
        self.plate.resize(w * h, 0);
        let band = from..self.made.min(h);
        if band.is_empty() {
            return;
        }
        self.made = from;
        let metal: Vec<u32> = (0..256).map(|i| pixel(mix(ZINC, ZINC_LIT, i as f32 / 255.0))).collect();
        const RUN: usize = 8;
        for (y, row) in self.plate.chunks_exact_mut(w).enumerate().take(band.end).skip(band.start) {
            let v = y as f32 * unit;
            let sheen = |x: usize| {
                let u = x as f32 * unit;
                let rolled = cloud(u * 0.06 + 13.0, v * 1.9, 90.0) * 0.6 + cloud(u * 0.02, v * 5.3, 60.0) * 0.4;
                (0.5 + 0.5 * ((u * 0.7 + v) * 0.0085).sin()) * 0.62 + (rolled - 0.5) * 0.7 + 0.12
            };
            let mut here = sheen(0);
            for (i, run) in row.chunks_mut(RUN).enumerate() {
                let next = sheen((i + 1) * RUN);
                for (n, p) in run.iter_mut().enumerate() {
                    *p = metal[((here + (next - here) * n as f32 / RUN as f32).clamp(0.0, 1.0) * 255.0) as usize];
                }
                here = next;
            }
        }
        for n in 0..if s.small() { 0 } else { 130u32 } {
            let c = |what: u32| chance(seed ^ (n * 131), what);
            let (x, y, turn, long) = (c(1) * w as f32, c(2) * h as f32, (c(3) - 0.5) * 2.6, 14.0 + 150.0 * c(4) * c(4));
            let (ink, much) = (if c(5) < 0.4 { pixel([0x4a, 0x4c, 0x5c]) } else { pixel([255, 255, 255]) }, 60.0 + 130.0 * c(6));
            for i in 0..long as u32 {
                let (px, py) = ((x + turn.cos() * i as f32) as usize, (y + turn.sin() * i as f32) as usize);
                if px < w && band.contains(&py) && let Some(p) = self.plate.get_mut(py * w + px) {
                    *p = blend(*p, ink, (much * (1.0 - i as f32 / long)) as u32);
                }
            }
        }
    }

    /// How many pixels of wax there are to work out, in all.
    fn wax_all(&self, s: &Stage) -> usize {
        let cap = home(s.small()).1;
        ((((WIDE * cap + MARGIN * 2.0) * s.k) as usize + 1) * (((1.36 * cap + MARGIN * 2.0) * s.k) as usize + 1)).max(1)
    }

    /// The wax, down to `much` of the way. Each place on the name's painted when the brush's middle is nearest to it, and its bristles don't all
    /// get there together.
    fn wax(&mut self, s: &Stage, name: &Name, much: f32) {
        let ((nx, ny), cap) = home(s.small());
        let (k, unit) = (s.k, 1.0 / s.k);
        (self.left, self.top) = (((nx - MARGIN) * k) as usize, ((ny - MARGIN) * k) as usize);
        self.wide = ((WIDE * cap + MARGIN * 2.0) * k) as usize + 1;
        let tall = ((1.36 * cap + MARGIN * 2.0) * k) as usize + 1;
        let made = self.wax.len()..self.wide * (tall as f32 * much).ceil() as usize;
        let more = made
            .map(|i| {
                let (u, v) = (((self.left + i % self.wide) as f32 + 0.5) * unit, ((self.top + i / self.wide) as f32 + 0.5) * unit);
                let (x, y) = ((u - nx) / cap, (v - ny) / cap);
                let [d, gx, gy] = name.at(x, y);
                let deep = d * cap / 0.30;
                if deep < -MARGIN {
                    return Dab { deep: -99.0, kept: -99.0, when: 9.0, thick: 1, again: 9.0, then: 1 };
                }
                // Each bristle leaves its own line, and some run dry before the end and show what's under. So each place keeps when, and by
                // which bristle, it's first and last painted; what none covers takes the last one near it.
                let mut times: Option<[(f32, f32); 2]> = None;
                let (mut near, mut late, mut least) = (f32::MAX, 0.0f32, 9.0f32);
                // Which letter it's in, by the gaps between them; and each stroke's.
                let letter = |x: f32| usize::from(x > 0.83) + usize::from(x > 1.69);
                for (n, (.., from, to)) in STROKES.into_iter().enumerate().filter(|(_, (at, ..))| letter(at.0) == letter(x)) {
                    let (across, along, long) = along_stroke(n, (x, y));
                    let off = (across.abs() - 0.155).max(-along - 0.04).max(along - long - 0.04).max(0.0);
                    let when = lerp(from, to, (along / long).clamp(0.0, 1.0));
                    if off < near || off < 0.10 {
                        (near, late) = (near.min(off), if near < 0.10 { late.max(when) } else { when });
                    }
                    if off <= 0.0 {
                        let bristle = |fine: f32| cloud(across * 188.0 * fine + n as f32 * 37.0, along * 5.0 + n as f32 * 11.0, 74.0);
                        let (own, left) = (bristle(1.5), (long - along) * 188.0);
                        let dry = smooth((46.0 - left) / 46.0) * 0.55;
                        let there = ((1.0 - dry - bristle(1.7)) * 40.0).min(left + 3.0 - 9.0 * own);
                        if there > 0.0 || least > 8.0 {
                            let now = (when + (own - 0.5) * 0.05, own);
                            (times, least) = (Some([times.map_or(now, |t| t[0]), now]), there.min(8.0));
                        }
                    }
                }
                // Its edge stands up off the plate, and the light's from the left and above.
                let lit = (gx * 0.55 + gy * 0.85) / gx.hypot(gy).max(1e-3);
                let thick = |hair: f32| if deep < 4.2 && lit > 0.35 { 2 } else if deep < 5.0 && lit < -0.35 || hair < 0.36 { 0 } else if hair > 0.65 { 2 } else { 1 };
                let [first, last] = times.unwrap_or([(late, 0.5); 2]);
                let ragged = (cloud(u, v, 34.0) - 0.5) * 3.0 + 1.0;
                Dab { deep: (deep + ragged).min(least), kept: deep / (0.7 + 0.6 * cloud(u, v, 40.0)), when: first.0, thick: thick(first.1), again: if last.0 > first.0 { last.0 } else { 9.0 }, then: thick(last.1) }
            })
            .collect::<Vec<_>>();
        self.wax.extend(more);
    }

    /// Nine faces, about its edge and one of them the wrong way up; and from those it goes on, as unevenly as it likes.
    fn faces(&mut self, s: &Stage) {
        let unit = 1.0 / s.k;
        let c = |n: u32, what: u32| chance(self.seed ^ 0xb17e, n * 16 + what);
        const PLACES: [P; 9] = [(92.0, 62.0), (318.0, 58.0), (540.0, 64.0), (588.0, 238.0), (548.0, 404.0), (402.0, 424.0), (262.0, 428.0), (60.0, 412.0), (56.0, 250.0)];
        let wrong = (c(9, 9) * 9.0) as usize;
        let faces: [(P, f32, P); 9] = std::array::from_fn(|i| {
            let n = i as u32;
            let turn = if i == wrong { PI } else { (c(n, 4) - 0.5) * 0.7 };
            let (mut x, mut y) = (PLACES[i].0 + (c(n, 1) - 0.5) * 30.0, PLACES[i].1 + (c(n, 2) - 0.5) * 26.0);
            let mut r = lerp(44.0, 64.0, c(n, 3));
            // All of each is in action safe: but on a set, which is seen whole, they're where they come.
            if !s.small() {
                r *= 0.88;
                let (up, down) = if i == wrong { (0.95, 0.72) } else { (0.72, 0.95) };
                x = x.clamp(ACTION.x as f32 + r * 0.95, ACTION.right() as f32 - r * 0.95);
                y = y.clamp(ACTION.y as f32 + r * up, ACTION.bottom() as f32 - r * down);
            }
            ((x, y), r, turn.sin_cos())
        });
        self.each = if s.h > 200 { 4 } else { 1 };
        self.bw = s.w / self.each + 2;
        self.bitten = (0..self.bw * (s.h / self.each + 2))
            .map(|i| {
                let (x, y) = ((i % self.bw * self.each) as f32 * unit, (i / self.bw * self.each) as f32 * unit);
                let mut near = 9999.0f32;
                for ((fx, fy), r, (sin, cos)) in faces {
                    let (dx, dy) = ((x - fx) * cos + (y - fy) * sin, (y - fy) * cos - (x - fx) * sin);
                    if dx * dx + dy * dy > (near + r * 1.2).powi(2) {
                        continue;
                    }
                    // Its eyes are first, two drops, and its grin's a little after them: half a glass of it, as full as it is of acid.
                    let (ex, ey) = ((dx.abs() - r * 0.37).abs(), -(dy + r * 0.32));
                    let eye = if ey * 0.79 > ex * 0.61 { ex * 0.79 + ey * 0.61 } else { ex.hypot(ey) } - r * 0.18;
                    let u = dx / (r * 0.90);
                    let grin = (dx.hypot(dy) - r * 0.94).max((r * (0.44 - 0.38 * u * u) - dy) * 0.86);
                    near = near.min(eye).min(grin + 2.5);
                }
                // It's clean at first, and then it goes on as it likes.
                if near > 0.0 { near * lerp(1.0, 0.40 + 1.2 * cloud(x * 1.7, y * 1.7, 190.0), smooth((near - 3.0) / 16.0)) } else { near }
            })
            .collect();
    }
}

impl Curve {
    /// 4. Wax on zinc, and acid over it: what isn't painted's eaten.
    fn bites(&mut self, s: &mut Stage, at: f32, air: &Air) {
        if self.bite.as_ref().is_none_or(|b| b.seed != air.seed || b.w != s.w || b.plate.len() != s.w * s.h && !b.plate.is_empty()) {
            self.bite = Some(Bite { seed: air.seed, w: s.w, made: s.h, ..Bite::default() });
        }
        let Some(b) = &mut self.bite else { return };
        // As much of it as there is to see, and a bit: what it takes to make is spread over the pictures it's falling in.
        let fallen = span(at, 0.0, 0.20);
        b.plate(s, ((1.0 - (fallen * fallen + 0.05).min(1.0)) * s.h as f32) as usize);
        // The wax too, and a bit at a time still if the name's only just there: it's ahead of the brush all the same.
        if at > 0.24 || at > 0.05 && self.name.done.is_some() {
            let made = b.wax.len() as f32 / b.wax_all(s) as f32;
            b.wax(s, self.name.get(), span(at, 0.05, 0.20).min(made + 0.15).max(span(at, 0.24, 0.12)));
        }
        if at > 0.5 && b.bitten.is_empty() {
            b.faces(s);
        }
        let b = &*b;
        let (w, h, k, unit) = (s.w, s.h, s.k, 1.0 / s.k);
        let wax = [PINK, PINK, ORANGE, PAPER][((air.chance(41) * 4.0) as usize).min(3)];
        let waxes = [mix(wax, NIGHT, 0.24), wax, mix(wax, [255, 255, 255], 0.34)].map(pixel);
        // It's dropped in, and it rings.
        let fall = span(at, 0.0, 0.20);
        let drop = ((-486.0 * (1.0 - fall * fall) + if at > 0.20 { 2.5 * rung(at - 0.20, 15.0, 16.0) } else { 0.0 }) * k).round() as i32;
        let painted = span(at, 0.27, 0.53) * 1.08;
        // From one of its corners to the other, and off.
        let corner = ((air.chance(42) * 4.0) as usize).min(3);
        let way: P = [(0.8, 0.6), (-0.8, 0.6), (0.8, -0.6), (-0.8, -0.6)][corner];
        let from = ((if way.0 > 0.0 { 0.0 } else { s.wide() }), if way.1 > 0.0 { 0.0 } else { 480.0 });
        let (front, back) = (out(span(at, 0.78, 0.30)) * 1180.0 - 120.0, smooth(span(at, 1.03, 0.22)) * 1180.0 - 260.0);
        let strength = if at < 1.22 { -1.0 } else { 4.0 * span(at, 1.22, 0.13) + 250.0 * span(at, 1.50, 0.42).powf(1.8) };
        // At the end the rim goes, and then the wax, in the order it was put on.
        let rim = 6.5 * (1.0 - span(at, 2.72, 0.10));
        let off = span(at, 2.76, 0.22) * 1.08 - 0.04;
        let (acid, night, orange, etched) = (pixel(ACID), pixel(NIGHT), pixel(ORANGE), pixel([0x2c, 0x28, 0x38]));
        let dark = at > 0.95 && !b.bitten.is_empty();
        let running = (0.78..1.30).contains(&at);
        for (y, row) in rows(s).enumerate() {
            // Once it's down it's a little bigger than the picture, for nothing to show past it as it rings.
            let plate_y = (y as i32 - drop).rem_euclid(h as i32) as usize;
            if at < 0.20 && y as i32 - drop >= h as i32 {
                continue;
            }
            let steel = &b.plate[plate_y * w..][..w];
            let dabs = y.checked_sub(b.top).filter(|_| at > 0.27).and_then(|j| b.wax.get(j * b.wide..(j + 1) * b.wide)).unwrap_or(&[]);
            if !dark {
                for (p, c) in row.iter_mut().zip(steel) {
                    *p = c.to_le_bytes();
                }
            } else {
                // By the net's cells: most are all there or all gone.
                let (n, fy) = (b.each, ((y % b.each) as f32 + 0.5) / b.each as f32);
                let net = &b.bitten[y / n * b.bw..][..2 * b.bw];
                for (i, (row, steel)) in row.chunks_mut(n).zip(steel.chunks(n)).enumerate() {
                    let side = |i: usize| net[i] + (net[b.bw + i] - net[i]) * fy;
                    let (l, r) = (side(i), side(i + 1));
                    let near = (i * n + n > b.left && i * n < b.left + dabs.len()) && !dabs.is_empty();
                    let (least, most) = (l.min(r), l.max(r));
                    if least > strength.max(0.0) + 6.0 + unit {
                        for (p, c) in row.iter_mut().zip(steel) {
                            *p = c.to_le_bytes();
                        }
                        continue;
                    }
                    if most < strength - unit && !near && at > 1.22 {
                        continue;
                    }
                    for (x, (p, c)) in row.iter_mut().zip(steel).enumerate() {
                        let need = l + (r - l) * (x as f32 + 0.5) / n as f32;
                        // What acid's been at is dark; what it's through is gone, with a burned edge to it.
                        let mut c = blend(*c, etched, (part(-need * k) * 220) >> 8);
                        let mut much = 256;
                        if at > 1.22 {
                            let dab = (i * n + x).checked_sub(b.left).and_then(|i| dabs.get(i));
                            let left = (need - strength).max(dab.map_or(-99.0, |d| if d.when < off { -99.0 } else { d.kept + rim })) * k;
                            much = part(left);
                            if left < 6.0 * k + 1.0 {
                                c = blend(orange, blend(night, c, part(left - 5.0 * k)), part(left - 3.2 * k));
                            }
                        }
                        over(p, c, much);
                    }
                }
            }
            // The acid that's running over it: past here, and not yet past there.
            if running {
                let dy = (y as f32 + 0.5) * unit - from.1;
                for (x, p) in row.iter_mut().enumerate() {
                    let dx = (x as f32 + 0.5) * unit - from.0;
                    let across = dy * way.0 - dx * way.1;
                    let along = dx * way.0 + dy * way.1 - across * across * (74.0 / (420.0 * 420.0));
                    let on = (front - along).min(along - back) * k;
                    if on > 1.0 {
                        *p = acid.to_le_bytes();
                    } else if on > -5.0 * k - 1.0 {
                        over(p, blend(night, acid, part(on)), part(on + 4.0 * k));
                    }
                }
            }
            for (p, d) in row[b.left.min(w)..].iter_mut().zip(dabs) {
                if d.deep > -1.0 && d.when < painted + 0.01 && d.when > off - 0.01 {
                    let much = part(d.deep * k) as f32 * ((painted - d.when) * 90.0).clamp(0.0, 1.0) * ((d.when - off) * 90.0).clamp(0.0, 1.0);
                    over(p, waxes[usize::from(if d.again < painted { d.then } else { d.thick }).min(2)], much as u32);
                }
            }
        }
    }
}

/// How far each pixel of the name's pushed out, 0 to 1, and how much of it the name has, for a picture of that size.
#[derive(Default)]
struct Dents {
    of: (usize, usize),
    left: usize,
    top: usize,
    wide: usize,
    high: Vec<(f32, u32)>,
}

impl House for Curve {
    fn ident(&self, n: usize) -> Span {
        let covers = match n {
            0 => (-0.1, 0.5),
            1 => (-0.6, 0.5),
            2 => (-0.6, 0.65),
            _ => (-0.83, 0.12),
        };
        Span { before: 1.1, after: 1.9, covers }
    }

    fn lay(&mut self, s: &mut Stage, n: usize, t: f32, air: &Air) {
        let span = self.ident(n);
        if !(-span.before..span.after).contains(&t) {
            return;
        }
        self.tide.coming = (t < 0.0).then_some(air.cue.t - f64::from(t)).or(self.tide.coming);
        if t >= 0.0 && self.tide.coming.is_none() && (self.tide.cut - (air.cue.t - f64::from(t))).abs() > 0.2 {
            self.tide.coming = Some(air.cue.t - f64::from(t));
        }
        // Two pairs of eyes is a spider: what it's looking with lets go as soon as something's coming.
        if let Some(e) = &mut self.tide.eyes
            && t < 0.0
        {
            e.at = e.at.min(air.cue.t - f64::from(FACE));
        }
        let at = t + span.before;
        self.laid = Some(air.cue.t);
        if self.tide.last.is_none_or(|l| (air.cue.t - l).abs() > 0.1) && (0.01..0.9).contains(&at) {
            self.ready();
            self.ready();
        }
        match n {
            0 => self.swallow(s, at, air),
            1 => self.dent(s, at, air),
            2 => self.nineteen(s, at, air),
            _ => self.bites(s, at, air),
        }
    }

    fn treat(&mut self, s: &mut Stage, air: &Air) {
        self.tide.hear(air, s);
        let (now, wide) = (air.cue.t, s.wide());
        self.ready();
        // What only an ident needs is let go of when there hasn't been one for a while.
        if self.laid.is_some_and(|l| !(0.0..3.0).contains(&(now - l))) {
            (self.laid, self.bite, self.set) = (None, None, Set::default());
        }
        let mut edge = self.tide.edge(wide, now);
        // For the picture the video's all for, it goes down the way it came.
        edge.mid += off(air.bare) * (560.0 - edge.mid);
        if edge.at(wide / 2.0) - edge.rise * 1.2 > 484.0 {
            return;
        }
        let solid = self.tide.solid(now);
        if solid < 1.0 {
            self.plate.get_or_insert_with(Plate::new).print(s, &edge, (now * 7.0 % 4096.0) as f32);
        }
        if let Some((at, _)) = self.tide.paused {
            Curve::dozes(s, &edge, (now - at) as f32);
        }
        Plate::acid(s, &edge, solid);
        let (key, lip) = if s.small() { (10.0, 24.0) } else { (3.5, 19.0) };
        s.fill(&edge.lip(key, 0.0), &Map::ID, NIGHT);
        s.fill(&edge.lip(0.0, lip), &Map::ID, ACID);
        if let Some(two) = self.looks(wide, now, air.chance(41) < 0.4) {
            let low = two.iter().map(|((x, _), ..)| edge.at(*x)).fold(0.0, f32::max);
            let high = two.iter().map(|((_, y), r, _)| y - r * 3.0).fold(480.0, f32::min);
            let [(left, _), (right, _)] = two.map(|(at, ..)| at);
            self.wet.over(s, [left - 100.0, high, right + 100.0, low + 24.0], if s.small() { 1 } else { 4 });
            self.wet.tide(&edge, 1.0);
            for (at, r, open) in two {
                eye(&mut self.wet, at, if s.small() { r * 1.3 } else { r }, open, 0.0, 1100.0);
                halo(s, at, r, span(edge.at(at.0) - at.1, 10.0, 50.0));
            }
            let tops = edge.tops(s);
            self.wet.ink(s, ACID, key, |(x, y)| (y as f32) < tops[x] + 2.0);
        }
    }

    fn credits(&mut self, s: &mut Stage, l: &Lines, t: f32, left: f32, air: &Air) {
        self.tide.hear(air, s);
        self.tube(s, l, t, left, air);
    }

    fn fact(&mut self, s: &mut Stage, text: &str, t: f32, left: f32, air: &Air) {
        self.tide.hear(air, s);
        self.pour(s, text, t, left, air);
    }

    /// Mercury's thirteen times as heavy as what it's in, so it never floats. How loud it is is in the eye of its p.
    fn bug(&mut self, s: &mut Stage, much: f32, air: &Air) {
        self.tide.hear(air, s);
        if much <= 0.0 {
            return;
        }
        let cap = 37.0;
        // Its outline's in the corner of title safe, when a kick has it down as well.
        let (right, foot) = (573.0, 425.0);
        let (x, y) = (right - WIDE * cap, foot - 1.36 * cap + 4.0 * (self.tide.deep * 5.0).min(1.0));
        let name = self.name.get();
        self.wet.over(s, [x - 8.0, y - 8.0, right + 8.0, y + 1.36 * cap + 8.0], 1);
        self.wet.name(name, (x, y), (cap, cap), 1.0 - smooth(much), 1.0);
        self.wet.ink(s, NIGHT, 5.5, |_| true);
        self.acid_eye(s, (x, y), (cap, cap), self.tide.loud.clamp(0.12, 1.0) * much);
        self.wet.metal(s, self.shine.over(ON_ACID));
    }

    fn paused(&mut self, s: &mut Stage, text: &str, air: &Air) {
        self.tide.hear(air, s);
        self.waits(s, text, air);
    }

    fn mark(&self) -> Mark {
        Mark { ink: NIGHT, paper: ACID, cast: &LOUD }
    }
}
