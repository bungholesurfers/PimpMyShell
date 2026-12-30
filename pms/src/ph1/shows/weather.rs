//! The weather: the song that's on, as an island. The island, the sea and the sky are painted, lit from the left, and they're the song's: its
//! lowest band's in the west and its highest in the east, and the land's as high and as broad as each has been loud. The forecast on it is
//! plastic, in four colors: the L over the bass, the H over the treble, a counter with a figure on it for each town. A town's named for its
//! pitch, and its degrees are the decibels it's above what counts as quiet there, so that it's never warmer than 34.
//!
//! What's plastic has weight. The isobars are a cloth, laid out over the island: the L's too heavy for it, which makes a low, and the H is held
//! up, which makes a high; and at the end it's whipped away.

use std::f32::consts::{PI, TAU};

use pms_ears::BANDS;

use super::super::house::Span;
use super::super::live::Camera;
use super::super::look;
use super::super::show::{News, Show};
use crate::feed::fonts::{Cast, Cut, NORMAL};
use crate::feed::motion::ease::{chance, hop, lerp, off, out, past, rung, smooth, span, sprung};
use crate::feed::motion::ink::{Card, Eye, Path, Place, turned};
use crate::feed::motion::letters::{Word, word};
use crate::feed::motion::relief::{Finish, Relief};
use crate::feed::motion::sheet::{Sheet, clouds};
use crate::feed::motion::{How, Paint, Stage, along, faint, lit};
use crate::feed::pic::{Rect, Rgb, mix};
use crate::feed::safe;
use crate::feed::shape::{Map, P};
use crate::lang::ph1 as t;

/// The plastic there is.
const RED: Rgb = [238, 48, 42];
const BLUE: Rgb = [30, 96, 216];
const YELLOW: Rgb = [250, 196, 30];
const GREEN: Rgb = [52, 176, 74];

/// Where whatever's to be read is, on the channel's own picture.
const SAFE: Rect = safe::title(640, 480);

// --- The land --------------------------------------------------------------------------------------------------------------------------------

/// How much of the world there's land in, in units: across it, west to east, and away, south to north; and where its south west corner is. One
/// unit's one of the picture's at the far side of a video.
const ACROSS: f32 = 768.0;
const AWAY: f32 = 512.0;
const WEST: f32 = -384.0;
const SOUTH: f32 = -10.0;
/// The deepest the sea's drawn, and the highest a hill can be.
const DEEP: f32 = -60.0;
const TOP: f32 = 128.0;
/// The bands the towns are named for, and where along the island each is, from its west end to its east.
const TOWNS: [(usize, u32); 8] = [(1, 60), (3, 120), (6, 280), (8, 510), (11, 1200), (13, 2300), (16, 5600), (18, 10000)];

/// How far from its middle the first and the last of them are.
const EAST: f32 = 238.0;

/// The land, being made: a column of it at a time, from the south to the north of each, the westernmost first.
struct Land {
    /// How many columns there are, how many places in each, and how many units one is.
    wide: usize,
    far: usize,
    unit: f32,
    high: Vec<f32>,
    /// How high whatever's shading each place of the column last lit is.
    shade: Vec<f32>,
    /// What color each place is, in the light; and, where how solid it is would be, how much of a letter's shadow falls on it.
    paint: Vec<[u8; 4]>,
    /// For the sea: how high the ground is, in 64ths, with that same shadow over it; the same places, but a row at a time from west to east.
    floor: Vec<u32>,
    /// The nearest and the furthest of its places that's out of the water.
    shores: (usize, usize),
    /// How high the ground is that each of the letters stands on.
    stands: [f32; 2],
    /// How much of the work's done: every column's shape is made first, and then every column's painted.
    done: usize,
    dice: Vec<f32>,
    /// How loud it is along it, and how high its peaks go.
    loud: [f32; BANDS],
}

/// Which way the light is, from anywhere: east, up and north.
const SUN: [f32; 3] = [-0.77, 0.52, 0.37];

/// The whole number under it.
#[inline(always)]
fn under(v: f32) -> i32 {
    let i = v as i32;
    i - i32::from(i as f32 > v)
}

/// Rough ground's: a number, and how steeply it changes each way.
#[inline]
fn rough(dice: &[f32], x: f32, z: f32) -> (f32, f32, f32) {
    let (ix, iz) = (under(x), under(z));
    let (fx, fz) = (x - ix as f32, z - iz as f32);
    let (i, j) = (ix as usize & 63, iz as usize & 63);
    let at = |i: usize, j: usize| dice[((j & 63) << 6) | (i & 63)];
    let (a, b, c, d) = (at(i, j), at(i + 1, j), at(i, j + 1), at(i + 1, j + 1));
    let (u, w) = (fx * fx * (3.0 - 2.0 * fx), fz * fz * (3.0 - 2.0 * fz));
    let (du, dw) = (6.0 * fx * (1.0 - fx), 6.0 * fz * (1.0 - fz));
    let k = a - b - c + d;
    (a + (b - a) * u + (c - a) * w + k * u * w, du * (b - a + k * w), dw * (c - a + k * u))
}

/// Hills as rain leaves them: the steeper the ground is already, the less there is of what's finer.
fn worn(dice: &[f32], mut x: f32, mut z: f32, times: usize) -> f32 {
    let (mut sum, mut share, mut dx, mut dz) = (0.0, 1.0, 0.0, 0.0);
    for _ in 0..times {
        let (v, gx, gz) = rough(dice, x, z);
        dx += gx * share;
        dz += gz * share;
        sum += share * v / (1.0 + 1.6 * (dx * dx + dz * dz));
        share *= 0.5;
        (x, z) = (x * 1.6 - z * 1.2 + 7.3, x * 1.2 + z * 1.6 + 3.1);
    }
    sum
}

impl Land {
    /// The open sea, on its floor.
    const OPEN: u32 = (DEEP * 64.0) as i16 as u16 as u32;

    fn new(small: bool, seed: u32, bands: &[f32; BANDS]) -> Land {
        let unit = if small { 4.0 } else { 1.0 };
        let (wide, far) = ((ACROSS / unit) as usize, (AWAY / unit) as usize);
        // As different as the bands are, and more so: each is only said against the loudest it's been itself.
        let bands = bands.map(|b| if b.is_finite() { b.clamp(0.0, 1.0) } else { 0.0 });
        let (low, top) = bands.iter().fold((1.0f32, 0.0f32), |(l, t), b| (l.min(*b), t.max(*b)));
        let loud = bands.map(|b| (b * 0.45 + 0.55 * (b - low) / (top - low).max(0.12)).clamp(0.0, 1.0));
        let dice = (0..4096).map(|i| chance(seed ^ 0x15_1a4d, i)).collect();
        Land { wide, far, unit, high: vec![DEEP; wide * far], shade: vec![DEEP; far + 1], paint: vec![[0; 4]; wide * far], floor: vec![Land::OPEN; wide * far], shores: (far, 0), stands: [0.0; 2], done: 0, dice, loud }
    }

    /// How loud it is `u` of the way along it.
    fn loud(&self, u: f32) -> f32 {
        // The first town's where the first of the bands it's named for is, and so on: run smoothly from one to the next.
        let at = u.clamp(0.0, 1.0) * (TOWNS.len() - 1) as f32;
        let i = (at as usize).min(TOWNS.len() - 2);
        let of = |i: usize| self.loud[TOWNS[i].0];
        lerp(of(i), of(i + 1), smooth(at - i as f32))
    }

    /// As much of it made as `k` of the way there.
    fn make(&mut self, k: f32) {
        let all = self.wide * 2;
        let due = ((k.clamp(0.0, 1.0) * all as f32).ceil() as usize).min(all);
        while self.done < due {
            if self.done < self.wide { self.shape(self.done) } else { self.light(self.done - self.wide) }
            if self.done + 1 == self.wide {
                // Each on the middling height of what's under it.
                self.stands = STANDS.map(|(x, z, tall)| (0..9).map(|i| self.at(x + (i as f32 / 8.0 - 0.5) * tall * 0.8, z).max(0.0)).sum::<f32>() / 9.0);
            }
            self.done += 1;
        }
    }

    /// How high it is, all along column `i`.
    fn shape(&mut self, i: usize) {
        let x = WEST + (i as f32 + 0.5) * self.unit;
        let u = (x + EAST) / (EAST * 2.0);
        let loud = self.loud(u);
        let ends = smooth((x + 292.0) / 80.0) * smooth((292.0 - x) / 80.0);
        let broad = (26.0 + 104.0 * loud) * ends;
        let peak = 16.0 + 104.0 * loud.powf(1.35);
        let spine = 236.0 + 26.0 * (x * 0.011 + self.dice[3] * TAU).sin() + 14.0 * (x * 0.027 + self.dice[4] * TAU).sin();
        let times = if self.unit > 1.0 { 3 } else { 6 };
        for j in 0..self.far {
            let z = SOUTH + (j as f32 + 0.5) * self.unit;
            // How far in from the coast it is, that being as crooked as coasts are.
            let away = (z - spine).abs();
            let mut inland = broad - away;
            if inland < -164.0 {
                self.high[i * self.far + j] = DEEP;
                continue;
            }
            let (a, ..) = rough(&self.dice, x * 0.016 + 11.0, z * 0.016 + 5.0);
            let (b, ..) = rough(&self.dice, x * 0.041 + 3.0, z * 0.041 + 25.0);
            // No reefs far out: they'd only be a smudge there.
            inland += ((a - 0.5) * 92.0 + (b - 0.5) * 38.0) * smooth((inland + 130.0) / 90.0);
            if inland > -14.0 {
                let (c, ..) = rough(&self.dice, x * 0.11, z * 0.11);
                let (d, ..) = rough(&self.dice, x * 0.29 + 9.0, z * 0.29);
                inland += (c - 0.5) * 13.0 + (d - 0.5) * 5.0;
            }
            self.high[i * self.far + j] = if inland <= 0.0 {
                (inland * 0.62).max(DEEP)
            } else {
                let rise = smooth(inland / (30.0 + 70.0 * loud));
                let hills = worn(&self.dice, x * 0.0125 + 40.0, z * 0.0125 + 17.0, times);
                let high = rise * peak * (hills * 0.98 - 0.16).max(0.0) * 1.24;
                // The higher, the harder for it to go on up: a mountain, and never a thorn.
                (inland * 0.10).min(4.0) + if high > 46.0 { 46.0 + 74.0 * (1.0 - (-(high - 46.0) / 74.0).exp()) } else { high }
            }
            .min(TOP);
            if self.high[i * self.far + j] > 0.0 {
                self.shores = (self.shores.0.min(j), self.shores.1.max(j));
            }
        }
    }

    /// Column `i`, painted: what grows there, and the light on it, which comes low over the sea from the west, and a little from behind.
    fn light(&mut self, i: usize) {
        let (n, unit) = (self.far, self.unit);
        let west = i.saturating_sub(1) * n;
        let east = (i + 1).min(self.wide - 1) * n;
        let here = i * n;
        let x = WEST + (i as f32 + 0.5) * unit;
        // A place's shaded by what shaded the one to the west of it and a little north, less what the light's come down by.
        let drop = unit * SUN[1] / -SUN[0];
        let slip = SUN[2] / -SUN[0];
        for j in 0..n {
            let h = self.high[here + j];
            let over = lerp(self.shade[j], self.shade[j + 1], slip) - drop;
            self.shade[j] = h.max(over).max(0.0);
            let z = SOUTH + (j as f32 + 0.5) * unit;
            let dark = (self.shadow(x, h.max(0.0), z) * 255.0) as u8;
            self.floor[j * self.wide + i] = u32::from((h.max(DEEP) * 64.0) as i16 as u16) | u32::from(dark) << 16;
            if h <= DEEP * 0.5 {
                self.paint[here + j] = [120, 160, 160, dark];
                continue;
            }
            let (gx, gz) = ((self.high[east + j] - self.high[west + j]) / (2.0 * unit), (self.high[here + (j + 1).min(n - 1)] - self.high[here + j.saturating_sub(1)]) / (2.0 * unit));
            let up = 1.0 / (1.0 + gx * gx + gz * gz).sqrt();
            let sun = ((-gx * SUN[0] + SUN[1] - gz * SUN[2]) * up).max(0.0) * smooth(1.0 - (over - h) / 5.0);
            let (a, ..) = rough(&self.dice, x * 0.045 + 20.0, z * 0.045);
            let (b, ..) = rough(&self.dice, x * 0.21, z * 0.21 + 30.0);
            let mottle = a * 0.6 + b * 0.4;
            // Meadow, woods, heath, rock and snow; and sand where the sea's just been.
            let steep = 1.0 - up;
            let mut c = mix([122, 164, 80], [178, 186, 98], (mottle * 1.6 - 0.3).clamp(0.0, 1.0));
            c = mix(c, [50, 108, 70], smooth((mottle - 0.50 + steep * 0.5) * 9.0) * smooth((60.0 - h) / 22.0) * smooth((h - 3.0) / 5.0));
            c = mix(c, [196, 164, 96], smooth((h - 38.0 + (b - 0.5) * 24.0) / 24.0));
            c = mix(c, [176, 146, 128], smooth((h - 56.0 + (a - 0.5) * 24.0) / 20.0).max(smooth((steep - 0.34) * 6.0) * 0.85));
            c = mix(c, [255, 252, 248], smooth((h - 78.0 + (mottle - 0.5) * 34.0 - steep * 26.0) / 6.0));
            c = mix([246, 226, 176], c, smooth((h - 0.9) / 1.5));
            let sky = 0.5 + 0.5 * up;
            // Warm where the sun is, and as blue as the sky where only that is.
            let lamp = [1.62 * sun + 0.27 * sky, 1.36 * sun + 0.36 * sky, 0.86 * sun + 0.66 * sky];
            let [r, g, b]: [u8; 3] = std::array::from_fn(|i| {
                let v = f32::from(c[i]) / 255.0;
                ((v * v * lamp[i]).min(1.0).sqrt() * 255.0) as u8
            });
            self.paint[here + j] = [b, g, r, dark];
        }
        self.shade[n] = self.shade[n - 1];
    }

    /// How much of a letter's shadow falls on a place: whether the way from there to the light goes through one.
    fn shadow(&self, x: f32, high: f32, z: f32) -> f32 {
        let mut most = 0.0f32;
        for ((boxes, (lx, lz, tall)), (stand, wide)) in [L, H].iter().zip(STANDS).zip(self.stands.iter().zip([L_WIDE, H_WIDE])) {
            let far = (lz - z) / SUN[2];
            let (u, v) = ((x + SUN[0] * far - lx) / tall + wide / 2.0, 1.0 - (high + SUN[1] * far - stand) / tall);
            if far <= 0.0 || !(-0.1..1.1).contains(&u) || !(-0.1..1.1).contains(&v) {
                continue;
            }
            // Softer, the further it's come.
            let soft = 0.012 + far * 0.00016;
            for b in *boxes {
                let inside = (u - b[0]).min(b[2] - u).min(v - b[1]).min(b[3] - v);
                most = most.max(smooth(0.5 + inside / soft));
            }
        }
        most
    }

    /// How high the ground is at a place in the world.
    fn at(&self, x: f32, z: f32) -> f32 {
        let (i, j) = (((x - WEST) / self.unit - 0.5).max(0.0) as usize, ((z - SOUTH) / self.unit - 0.5).max(0.0) as usize);
        self.high.get(i.min(self.wide - 1) * self.far + j.min(self.far - 1)).copied().unwrap_or(0.0)
    }
}

// --- The sea and the sky ---------------------------------------------------------------------------------------------------------------------

/// Waves, 256 by 256 and the same past its edges: how steep the water is towards the light, about 128. They lie across more than they go
/// away, as brush strokes do.
fn ripples() -> Vec<u8> {
    let waves: Vec<[f32; 4]> = (0..30u32)
        .map(|i| {
            // Going more or less one way, and the finer the fainter.
            let big = 4.0 + i as f32 * 1.5;
            let way = PI / 2.0 + (chance(i, 91) - 0.5) * 1.9;
            [(big * way.cos()).round(), (big * way.sin()).round(), chance(i, 92) * TAU, 1.0 / (2.6 + i as f32 * 0.13)]
        })
        .collect();
    let line = |n: f32, turn: f32| -> Vec<(f32, f32)> { (0..256).map(|i| (i as f32 / 256.0 * TAU * n + turn).sin_cos()).collect() };
    let lines: Vec<_> = waves.iter().map(|[a, b, turn, much]| (line(*a, *turn), line(*b, 0.0), *much)).collect();
    let mut out = vec![0.0f32; 65536];
    for (x, y, much) in &lines {
        for (row, (sin, cos)) in out.as_chunks_mut::<256>().0.iter_mut().zip(y) {
            for (v, (s, c)) in row.iter_mut().zip(x) {
                *v += (s * cos + c * sin) * much;
            }
        }
    }
    out.iter().map(|v| (128.0 + v * 40.0).clamp(0.0, 255.0) as u8).collect()
}

/// How much of a cloud's shadow is over a place, of 256: they go over as the clouds do, and there are few of them.
fn clouded(clouds: &[f32], x: f32, z: f32, t: f32) -> f32 {
    let (u, v) = ((x + 900.0 - t * 34.0) * 0.125, (z + 260.0 - t * 9.0) * 0.17);
    let (i, j) = (under(u), under(v));
    let (fu, fv) = (u - i as f32, v - j as f32);
    let at = |i: i32, j: i32| clouds.get(((j & 255) << 8 | (i & 255)) as usize).copied().unwrap_or(0.0);
    let thick = lerp(lerp(at(i, j), at(i + 1, j), fu), lerp(at(i, j + 1), at(i + 1, j + 1), fu), fv);
    smooth((thick - 0.56) * 7.0) * 256.0
}

/// How far up from the horizon the sky's painted, in units; and how much wider than the picture it is, for the clouds to go somewhere.
const SKY: f32 = 430.0;
const SPARE: f32 = 48.0;
const BLUES: [(f32, Rgb); 7] = [(0.0, [255, 232, 200]), (0.05, [250, 236, 214]), (0.16, [196, 226, 234]), (0.34, [104, 176, 222]), (0.54, [34, 104, 186]), (0.74, [16, 70, 152]), (1.0, [10, 48, 116])];

/// How a cloud goes from its own shade to the light, for whoever has it on a brush.
const CLOUD: [(f32, Rgb); 5] = [(0.0, [128, 150, 194]), (0.26, [164, 182, 214]), (0.52, [222, 226, 236]), (0.72, [252, 246, 236]), (1.0, [255, 254, 248])];

/// Rows of fair weather clouds, the furthest off first: how many, how far up over the horizon their feet are, how wide and how high they're
/// heaped, and how much of the air's before them.
const HEAPS: [(u32, P, P, P, f32); 4] = [(15, (3.0, 6.0), (34.0, 80.0), (6.0, 13.0), 0.58), (7, (11.0, 17.0), (90.0, 170.0), (20.0, 38.0), 0.34), (3, (150.0, 206.0), (70.0, 130.0), (12.0, 19.0), 0.25), (4, (24.0, 36.0), (190.0, 300.0), (60.0, 112.0), 0.05)];

/// A cloud: a heap of balls on a flat foot. Where the middle of that is, how wide and how high it's heaped, how much air's before it, and
/// where its edges' roughness is from; and its balls: how far the middle of each is from that place, across, up and towards us, and how big
/// it is.
struct Heap {
    middle: f32,
    foot: f32,
    wide: f32,
    tall: f32,
    air: f32,
    rough: P,
    balls: Vec<[f32; 4]>,
}

/// A painted sky, wider than the picture and down to the horizon: the blue going to cream there, a few mares' tails high up in it, and under
/// them the fair weather clouds with the light on their left. It's painted a row at a time, in the order the rows are first seen in.
struct Sky {
    wide: usize,
    rows: usize,
    k: f32,
    dice: Vec<f32>,
    heaps: Vec<Heap>,
    px: Vec<[u8; 4]>,
    done: usize,
}

/// How far up it's seen before the camera's been over the island and come down again.
const FIRST_SEEN: f32 = 216.0;

impl Sky {
    fn new(wide: usize, k: f32, seed: u32) -> Sky {
        let mut heaps = Vec::new();
        for (many, foot, wide, tall, air) in HEAPS {
            for n in 0..many {
                let who = heaps.len() as u32 + 1;
                let c = |i: u32| chance(seed ^ 0xc10d, who * 64 + i);
                let (foot, wide, tall) = (lerp(foot.0, foot.1, c(0)), lerp(wide.0, wide.1, c(1)), lerp(tall.0, tall.1, c(2)));
                let middle = (n as f32 + 0.15 + c(3) * 0.7) / many as f32 * (640.0 + SPARE + wide) - wide / 2.0;
                let balls = (0..46u32)
                    .map(|i| {
                        let c = |n: u32| chance(seed ^ (who * 977 + i), 600 + n);
                        let x = (c(0) + c(1)) - 1.0;
                        let most = (1.0 - x * x).powf(0.8) * (0.55 + 0.45 * (x * 5.0 + c(9) * 0.6 + who as f32).sin().abs());
                        let y = c(2).powf(0.8) * most;
                        let r = tall * lerp(0.30, 0.19, y) * (0.75 + 0.6 * c(3)) * (1.0 - 0.45 * x.abs());
                        [x * wide * 0.46, (y * tall - r * 0.5).max(r * 0.25), (c(4) - 0.5) * tall * 0.5 - y * tall * 0.3, r]
                    })
                    .collect();
                heaps.push(Heap { middle, foot, wide, tall, air, rough: (c(5) * 60.0, c(6) * 60.0), balls });
            }
        }
        let rows = (SKY * k) as usize;
        // Until a row's painted it's only the blue there is that far up.
        let px = (0..rows).flat_map(|y| std::iter::repeat_n(bgr(along(&BLUES, 1.0 - y as f32 / rows as f32)).to_le_bytes(), wide)).collect();
        Sky { wide, rows, k, dice: (0..4096).map(|i| chance(0x5c1e5, i)).collect(), heaps, px, done: 0 }
    }

    /// As many of its rows painted as have to have been by `t`: those that are seen first while the video's hardly begun to go over before
    /// them, and the rest while the camera's over the island.
    fn paint(&mut self, t: f32) {
        let low = ((FIRST_SEEN * self.k) as usize).min(self.rows);
        // The nearer the horizon the more clouds there are, and so the fewer rows at a time.
        let first = 1.0 - (1.0 - span(t, -BEFORE, 0.16)).powf(1.5);
        let due = (first * low as f32).ceil() as usize + (span(t, 0.1, 3.0) * (self.rows - low) as f32).ceil() as usize;
        while self.done < due.min(self.rows) {
            // Down to the horizon, and then on up from where that began.
            self.row(if self.done < low { self.rows - low + self.done } else { self.rows - 1 - self.done });
            self.done += 1;
        }
    }

    fn row(&mut self, y: usize) {
        let (k, dice) = (self.k, &self.dice);
        let up = SKY - (y as f32 + 0.5) / k;
        let blue = along(&BLUES, up / SKY).map(f32::from);
        let mut row: Vec<[f32; 3]> = (0..self.wide)
            .map(|x| {
                let x = (x as f32 + 0.5) / k;
                // The sun's out of the picture, on the left, and it's paler there.
                let near = (1.0 - x / 520.0).max(0.0) * (1.0 - up / 300.0).max(0.0) * 0.62;
                let mut tail = 0.0;
                if up > 200.0 {
                    let (a, ..) = rough(dice, x * 0.007 + up * 0.013 + 9.0, up * 0.021 - x * 0.004);
                    let hair = |fine: f32| rough(dice, (x * 0.011 + up * 0.030) * fine, (up * 0.11 - x * 0.030 + a * 2.6) * fine + 7.0).0;
                    tail = smooth((a - 0.46) * 3.4) * (hair(1.0) * 0.5 + hair(2.3) * 0.3 + hair(4.9) * 0.2 - 0.30).max(0.0) * 1.9 * smooth((up - 200.0) / 90.0);
                }
                std::array::from_fn(|i| lerp(lerp(blue[i], [255.0, 240.0, 212.0][i], near), 252.0, tail))
            })
            .collect();
        let (mut near, mut laid): (Vec<&[f32; 4]>, Vec<[f32; 4]>) = (Vec::new(), Vec::new());
        for heap in &self.heaps {
            let Heap { middle, foot, wide, tall, air, rough: (ra, rb), balls } = heap;
            let py = up - foot;
            if !(-4.0..tall * 1.5).contains(&py) {
                continue;
            }
            // Its edges are as rough as a brush leaves them: how fine that is, and how far they're pushed.
            let (fine, push) = (5.0 / tall.sqrt(), tall * 0.15);
            near.clear();
            near.extend(balls.iter().filter(|b| (py - b[1]).abs() < b[3] + push));
            if near.is_empty() {
                continue;
            }
            let (from, to) = [middle - wide * 0.62, middle + wide * 0.62].map(|x| ((x * k).max(0.0) as usize).min(self.wide)).into();
            // What it is at every other place across; what's between two of those is some of each.
            laid.clear();
            laid.extend((from..=to).step_by(2).map(|x| {
                let px = (x as f32 + 0.5) / k - middle;
                let (a, ..) = rough(dice, px * 0.10 * fine + ra, py * 0.10 * fine);
                let (b, ..) = rough(dice, px * 0.27 * fine + 20.0, py * 0.27 * fine + rb);
                let (qx, qy) = (px + ((a - 0.5) + (b - 0.5) * 0.6) * push, py + ((b - 0.5) + (a - 0.5) * 0.6) * push);
                let (mut sum, mut face, mut deep) = (0.0f32, [0.0f32; 3], 0.0f32);
                for [bx, by, bz, r] in &near {
                    let (dx, dy) = ((qx - bx) / r, (qy - by) / r);
                    let left = 1.0 - dx * dx - dy * dy;
                    if left > 0.0 {
                        // The nearer it is to us the more of it's seen: they run together, as what's soft does.
                        let z = left.sqrt();
                        deep = deep.max(z);
                        let much = left * left * (1.0 + (z * r + bz) / tall).max(0.05).powi(5);
                        sum += much;
                        face = [face[0] + dx * much, face[1] + dy * much, face[2] + z * much];
                    }
                }
                let much = smooth((deep - 0.14) / 0.36) * smooth((py + (a - 0.5) * 3.0) / 2.6);
                if much <= 0.0 {
                    return [0.0; 4];
                }
                let [fx, fy, fz] = face.map(|v| v / sum.max(1e-6));
                // Lit from the left and above, each ball of it and all of it; and dark along its foot.
                let (ball, all) = (fy * 0.60 - fx * 0.60 + fz * 0.30, 0.5 - px / wide * 0.75 + (py / tall - 0.45) * 0.9);
                let bright = (0.10 + ball * 0.46 + all * 0.62 + (b - 0.5) * 0.16) * (0.5 + 0.5 * smooth(py / (tall * 0.42)));
                let [r, g, b] = along(&CLOUD, bright).map(f32::from);
                [r * much, g * much, b * much, much]
            }));
            for (i, was) in row[from..to].iter_mut().enumerate() {
                let (Some(p), Some(q)) = (laid.get(i / 2), laid.get(i / 2 + i % 2)) else { continue };
                let much = (p[3] + q[3]) / 2.0;
                if much > 0.0 {
                    *was = std::array::from_fn(|i| was[i] * (1.0 - much) + lerp((p[i] + q[i]) / 2.0, blue[i] * much, *air));
                }
            }
        }
        for (x, (p, c)) in self.px[y * self.wide..].iter_mut().zip(row).enumerate() {
            let [r, g, b] = c.map(|v| (v + chance(x as u32, y as u32) * 1.6).clamp(0.0, 255.0) as u8);
            *p = [b, g, r, 255];
        }
    }
}

/// What the sea is, by how deep; and the air, by how much of it there is.
const WATER: [(f32, Rgb); 6] = [(0.0, [206, 240, 208]), (0.05, [118, 218, 200]), (0.16, [40, 172, 184]), (0.36, [14, 122, 172]), (0.66, [12, 88, 150]), (1.0, [14, 70, 130])];
const HAZE: Rgb = [170, 206, 224];
/// A wave with the sun in it, and the light there is round about those.
const GLINT: Rgb = [255, 250, 226];
const SHEEN: Rgb = [168, 208, 208];
/// The sea under a cloud.
const GLOOM: Rgb = [6, 40, 88];

fn depths() -> [u32; DEPTHS] {
    std::array::from_fn(|i| {
        let c = along(&WATER, (i as f32 - 40.0) / 255.0);
        let past = (i as f32 - 295.0).max(0.0) / 65.0;
        bgr(mix(c, [6, 36, 86], past))
    })
}

/// Between two pixels, `k` of 256.
#[inline(always)]
fn two(a: u32, b: u32, k: u32) -> u32 {
    let low = ((a & 0x00ff_00ff) * (256 - k) + (b & 0x00ff_00ff) * k) >> 8;
    let high = ((a >> 8) & 0x00ff_00ff) * (256 - k) + ((b >> 8) & 0x00ff_00ff) * k;
    (low & 0x00ff_00ff) | (high & 0xff00_ff00)
}

const fn bgr([r, g, b]: Rgb) -> u32 {
    0xff00_0000 | (r as u32) << 16 | (g as u32) << 8 | b as u32
}

// --- The world, as it's seen -----------------------------------------------------------------------------------------------------------------

/// From where: how far east and north, how high, which way it looks (east of north), and where in the picture the horizon is. The camera's
/// never tipped: like a painter's of tall buildings, it's kept level and its plate slid down, so that what's upright stays upright.
#[derive(Clone, Copy, Debug)]
struct View {
    x: f32,
    z: f32,
    high: f32,
    look: f32,
    level: f32,
}

const ZOOM: f32 = 640.0;

impl View {
    fn eye(&self, middle: f32) -> Eye {
        let (s, c) = self.look.sin_cos();
        Eye::new([self.x, -self.high, self.z], [self.x + s, -self.high, self.z + c], 0.0, ZOOM, (middle, self.level))
    }

    fn to(self, b: View, k: f32) -> View {
        View { x: lerp(self.x, b.x, k), z: lerp(self.z, b.z, k), high: lerp(self.high, b.high, k), look: lerp(self.look, b.look, k), level: lerp(self.level, b.level, k) }
    }
}

const DEPTHS: usize = 360;
/// How fast the clouds go over, to the right, in units a second.
const WIND: f32 = 3.2;

/// What the world's painted with that isn't the song's.
struct Paints {
    ripples: Vec<u8>,
    /// The sea's colors, by how deep it is; with some that are lighter than its shallowest before them, and some darker than its deepest after.
    depths: [u32; DEPTHS],
}

impl Paints {
    fn new() -> Paints {
        // The clouds there are to have shadows are made with the rest.
        clouds();
        Paints { ripples: ripples(), depths: depths() }
    }
}

/// How much more of the world's drawn than there's picture, over it and under it, in units: what it's shaken by.
const SHAKES: f32 = 16.0;

/// The world as it was last seen: while the camera's hardly moving only every fourth column of it is drawn again, by turns, or every other;
/// and while it's moving fast enough for nobody to see it, all of it half as fine across.
#[derive(Default)]
struct Seen {
    px: Vec<[u8; 4]>,
    /// From where, how high the sea was, which of the columns were drawn, and when.
    last: Option<(View, f32, usize, f32)>,
}

/// The picture the world's drawn in, and which of its columns are to be: from which, and every how many.
struct Picture<'a> {
    w: usize,
    h: usize,
    k: f32,
    px: &'a mut [[u8; 4]],
    from: usize,
    each: usize,
}

/// Where a picture's rows are on the sea: how far away each is, and how much of the air's between, of 256; and, at every eighth place along
/// each, how much of a cloud's shadow is there.
struct Rows {
    far: Vec<(f32, u32)>,
    shade: Vec<u8>,
    eighths: usize,
}

impl Rows {
    fn shaded(&self, r: usize) -> &[u8] {
        self.shade.get(r * self.eighths..(r + 1) * self.eighths).unwrap_or(&[])
    }
}

/// Between two of a row's eighths.
#[inline(always)]
fn between(shade: &[u8], c: usize) -> i32 {
    let at = |i: usize| i32::from(shade.get(i).copied().unwrap_or(0));
    let (a, b) = (at(c >> 3), at((c >> 3) + 1));
    a + (((b - a) * (c as i32 & 7)) >> 3)
}

/// How it is, for a picture: how much higher the sea is than in the end, how much of the shadow of each of the two letters there is, and when.
#[derive(Clone, Copy)]
struct State {
    sea: f32,
    shadows: [u32; 2],
    t: f32,
}

impl Seen {
    /// The world from `view`, on the stage, shaken down by so much; the camera goes up with the sea.
    fn show(&mut self, s: &mut Stage, (land, sky, paints): (&Land, &Sky, &Paints), view: &View, shaken: f32, now: State) {
        let (w, spare) = (s.w, (SHAKES * s.k).ceil() as usize);
        let h = s.h + spare * 2;
        let view = &View { level: view.level + spare as f32 / s.k, ..*view };
        if self.px.len() != w * h {
            (self.px, self.last) = (vec![[0, 0, 0, 255]; w * h], None);
        }
        let (from, each, double) = match self.last {
            Some((was, sea, turn, t)) if !s.small() && (0.0..0.2).contains(&(now.t - t)) => {
                // How far anything's moved in the picture since, more or less.
                let far = (200.0 - view.z).max(300.0) / ZOOM;
                let moved = ((view.x - was.x).abs() + (view.high - was.high).abs() + (view.z - was.z).abs()) / far + (view.look - was.look).abs() * ZOOM + (view.level - was.level).abs() + (now.sea - sea).abs();
                match moved {
                    ..0.25 => ((turn + 1) % 4, 4, false),
                    ..0.7 => ((turn + 1) % 2, 2, false),
                    _ => (0, 2, true),
                }
            }
            _ => (0, 1, false),
        };
        self.last = Some((*view, now.sea, from, now.t));
        let up = View { high: view.high + now.sea, ..*view };
        let mut world = Picture { w, h, k: s.k, px: &mut self.px, from, each };
        let rows = world.rows(&up, now);
        world.water(land, paints, &rows, &up, now);
        world.ground(land, &rows, &up, now);
        if double {
            // Between two that are drawn, some of each.
            for x in (1..w * h).step_by(2) {
                let (a, b) = (u32::from_le_bytes(self.px[x - 1]), u32::from_le_bytes(self.px[(x + 1).min(w * h - 1)]));
                self.px[x] = (((a ^ b) >> 1 & 0x7f7f_7f7f) + (a & b)).to_le_bytes();
            }
        }
        // The sky's only slid behind it: up and down with the camera, and along by itself. Both, a part of a pixel at a time.
        let k = s.k;
        let from = (spare as f32 - shaken * k).clamp(0.0, spare as f32 * 2.0 - 1.0);
        let (down, part) = (from as usize, (from.fract() * 256.0) as u32);
        let first = ((view.level * k).max(0.0).ceil() as usize).min(h);
        let wide = sky.wide;
        let blown = ((SPARE * 0.5 - now.t * WIND) * k).clamp(0.0, wide.saturating_sub(w + 1) as f32);
        let (left, aside) = (blown as usize, (blown.fract() * 256.0) as u32);
        let mix_in = |to: &mut [[u8; 4]], a: &[[u8; 4]], b: &[[u8; 4]], part: u32| {
            for ((p, a), b) in to.iter_mut().zip(a).zip(b) {
                *p = two(u32::from_le_bytes(*a), u32::from_le_bytes(*b), part).to_le_bytes();
            }
        };
        for (y, to) in s.pixels_mut().as_chunks_mut::<4>().0.chunks_exact_mut(w).enumerate() {
            let y = y + down;
            if y >= first {
                let (a, b) = (&self.px[y * w..][..w], &self.px[(y + 1).min(h - 1) * w..][..w]);
                if part == 0 { to.copy_from_slice(a) } else { mix_in(to, a, b, part) }
            } else if let Some(sky) = sky.px.get(sky.rows.saturating_sub(first - y) * wide + left..).and_then(|sky| sky.get(..w + 1)) {
                mix_in(to, sky, &sky[1..], aside);
            }
        }
    }
}

/// The shadow's color, and how much of it there is at its darkest, of 256.
const SHADE: Rgb = [22, 32, 66];
const DARKEST: u32 = 158;

impl Picture<'_> {
    /// Its rows, and more under it, as a hill that's nearer than the picture's bottom can still be seen over that.
    fn rows(&self, view: &View, now: State) -> Rows {
        let (w, h, k) = (self.w, self.h, self.k);
        let middle = w as f32 / k / 2.0;
        let (sin, cos) = view.look.sin_cos();
        let up = (view.high - now.sea).max(2.0);
        let far: Vec<(f32, u32)> = (0..h + (150.0 * k) as usize)
            .map(|r| {
                let y = (r as f32 + 0.5) / k - view.level;
                if y <= 0.0 {
                    return (f32::MAX, 0);
                }
                let z = ZOOM * up / y;
                (z, ((1.0 - (-(z - 620.0).max(0.0) / 2300.0).exp()) * 190.0) as u32)
            })
            .collect();
        // A shadow has no edges to speak of: it's worked out at every fourth row, and run together between them.
        let (clouds, eighths) = (clouds(), w / 8 + 2);
        let few: Vec<Vec<f32>> = (0..far.len().div_ceil(4) + 1)
            .map(|n| {
                let (z, haze) = far[(n * 4).min(far.len() - 1)];
                if z > 9000.0 {
                    return vec![0.0; eighths];
                }
                let less = 1.0 - haze as f32 / 190.0;
                (0..eighths).map(|i| ((i * 8) as f32 / k - middle) / ZOOM * z).map(|side| clouded(clouds, view.x + sin * z + cos * side, view.z + cos * z - sin * side, now.t) * less).collect()
            })
            .collect();
        let mut shade = Vec::with_capacity(far.len() * eighths);
        for r in 0..far.len() {
            let part = (r % 4) as f32 / 4.0;
            shade.extend(few[r / 4].iter().zip(&few[r / 4 + 1]).map(|(a, b)| lerp(*a, *b, part) as u8));
        }
        Rows { far, shade, eighths }
    }

    /// The sea: all of the picture that's under the horizon.
    fn water(&mut self, land: &Land, paints: &Paints, rows: &Rows, view: &View, now: State) {
        let (w, h, k) = (self.w, self.h, self.k);
        let middle = w as f32 / k / 2.0;
        let (sin, cos) = view.look.sin_cos();
        let Some(ripples) = paints.ripples.first_chunk::<65536>() else { return };
        // Two lots of waves, going two ways: how far each has gone, and how big it is.
        let drift = [(now.t * 7.0, now.t * 13.0, 0.92), (now.t * -9.0 + 40.0, now.t * 17.0 + 90.0, 0.57)];
        // How much of the sun there is, by how far to the side of the middle of its path: 64 places to a width of that.
        let suns: [i32; 256] = std::array::from_fn(|i| (i as f32 / 64.0).powi(2)).map(|v| (256.0 / (1.0 + v * (1.0 + v))) as i32);
        let per = 1.0 / land.unit;
        let surf = now.t * 0.55 + 90.0;
        let (mut colors, mut hazed) = ([0u32; DEPTHS], 0);
        let sea = (now.sea * 64.0) as i32;
        let first = ((view.level * k).max(0.0).ceil() as usize).min(h);
        for r in first..h {
            let ((z, haze), shade) = (rows.far[r], rows.shaded(r));
            let line = &mut self.px[r * w..][..w];
            let left = ((self.from as f32 + 0.5) / k - middle) / ZOOM * z;
            let step = z / (ZOOM * k) * self.each as f32;
            let (x0, y0) = (view.x + sin * z + cos * left, view.z + cos * z - sin * left);
            let (dx, dy) = (cos * step, -sin * step);
            // The further off, the finer the ripples are, down to only a shimmer.
            let calm = (256.0 * (620.0 / z.max(1.0)).clamp(0.2, 1.0)) as i32;
            // The sun's own path on it: narrow and far to the left at the horizon, and the nearer the wider.
            let near = (900.0 / z.max(1.0)).min(1.35);
            let (path, half) = ((104.0 - 52.0 * near) * k, 64.0 / ((70.0 + 96.0 * near) * k));
            // From near to, one's looked down into, and there's less of the sun in it.
            let much = (256.0 * smooth((z - 260.0) / 620.0)) as i32;
            // The sea's colors as they are from so far off: the same for a few rows, where there's no telling.
            if r == first || haze.abs_diff(hazed) > 1 {
                hazed = haze;
                colors.iter_mut().zip(&paints.depths).for_each(|(c, d)| *c = two(*d, bgr(HAZE), haze));
            }
            let fixed = |v: f32| (f64::from(v) * 65536.0) as i64 as i32;
            // Far off they're drawn no finer across than strokes of a few pixels.
            let fine = (0.9 / (step / self.each as f32)).min(1.0);
            let mut at = drift.map(|(ox, oy, size)| [fixed((x0 + ox) * size * fine), fixed((y0 + oy) * size)]);
            if z > 800.0 {
                // So far off that the ripples would be seen to be the same ones over and over, each row's have a place of their own.
                at.iter_mut().zip(0..).for_each(|(at, n)| at[0] = at[0].wrapping_add(((chance(r as u32, 300 + n) * 256.0) as i32) << 16));
            }
            let by = drift.map(|(.., size)| [fixed(dx * size * fine), fixed(dy * size)]);
            // Where it is on the map, in 65536ths of its places.
            let (mut i, mut j) = (fixed((x0 - WEST) * per), fixed((y0 - SOUTH) * per));
            let (di, dj) = (fixed(dx * per), fixed(dy * per));
            for c in (self.from..w).step_by(self.each) {
                let p = &mut line[c];
                let sun = suns[(((c as f32 - path) * half) as i32).unsigned_abs().min(255) as usize];
                let mut wave = -256;
                for (at, by) in at.iter_mut().zip(&by) {
                    wave += i32::from(ripples[(at[1] >> 8 & 0xff00 | at[0] >> 16 & 255) as usize]);
                    *at = [at[0].wrapping_add(by[0]), at[1].wrapping_add(by[1])];
                }
                let (mi, mj) = ((i >> 16) as usize, (j >> 16) as usize);
                (i, j) = (i.wrapping_add(di), j.wrapping_add(dj));
                let mut high = (DEEP * 64.0) as i32;
                let mut bright = 256;
                if mi < land.wide && mj < land.far {
                    let floor = land.floor[mj * land.wide + mi];
                    high = i32::from(floor as u16 as i16) - sea;
                    bright = 256 - (((floor >> 16) * now.shadows[usize::from(mi * 8 > land.wide * 5)]) >> 8) as i32;
                }
                let cloud = between(shade, c);
                // A wave's front is seen into as if it were shallower there, and its back as if it were deeper.
                let swell = (wave * calm) >> 10;
                let mut c = colors[(((-high * 17) >> 8).clamp(0, 255) + 40 - swell).clamp(0, DEPTHS as i32 - 1) as usize];
                if high > -576 && high < 64 {
                    // Surf: lines of it on their way in, and what's always there at the edge.
                    let high = high as f32 / 64.0;
                    let line = high * 0.21 + surf + wave as f32 * 0.003;
                    let line = line - under(line) as f32;
                    let white = smooth(1.0 + high / 1.6).max(smooth(1.0 - (line - 0.5).abs() * 6.0) * (1.0 + high / 9.0) * 0.75);
                    c = two(c, bgr([250, 252, 248]), (white * 235.0) as u32);
                }
                if bright < 256 {
                    c = two(c, bgr(SHADE), ((256 - bright as u32) * DARKEST) >> 8);
                }
                if cloud > 0 {
                    c = two(c, bgr(GLOOM), ((cloud * 116) >> 8) as u32);
                }
                // The nearer to the middle of the sun's path, the less steep a wave has to be to have it in it.
                let light = (bright * (256 - ((cloud * 200) >> 8))) >> 8;
                if sun > 4 {
                    c = two(c, bgr(SHEEN), ((sun * light * 124) >> 16) as u32);
                }
                let steep = 186 + ((256 - much) >> 1) - ((sun * much) >> 8) * 178 / 256;
                if wave > steep {
                    c = two(c, bgr(GLINT), ((((wave - steep) * 7).min(240) * light) >> 8) as u32);
                }
                *p = c.to_le_bytes();
            }
        }
    }

    /// As much of the land as is out of the sea, over it. A column of the picture at a time, from its bottom up, which is away from us:
    /// whatever comes up over all there's been so far is seen.
    fn ground(&mut self, land: &Land, rows: &Rows, view: &View, now: State) {
        let (w, h, k) = (self.w, self.h, self.k);
        let middle = w as f32 / k / 2.0;
        let (sin, cos) = view.look.sin_cos();
        let up = (view.high - now.sea).max(2.0);
        let (per, last_i, last_j) = (1.0 / land.unit, land.wide as f32 - 1.001, land.far as f32 - 1.001);
        let first = ((view.level * k).max(0.0).ceil() as usize).min(h);
        // From the row the land's nearest shore could be in.
        let nearest = land.shores.0 as f32 * land.unit + SOUTH;
        let begin = rows.far.iter().rposition(|(z, _)| view.z + (cos + sin.abs() * 0.6) * z >= nearest).map_or(first, |r| r + 1);
        let furthest = land.shores.1 as f32;
        let shaded = (land.wide * 5 / 8) as f32;
        let of = |i: usize, j: usize| u32::from_le_bytes(land.paint[i * land.far + j]);
        let px = &mut *self.px;
        for c in (self.from..w).step_by(self.each) {
            let side = ((c as f32 + 0.5) / k - middle) / ZOOM;
            let (dx, dz) = (sin + cos * side, cos - sin * side);
            // The lowest place there's nothing in yet, in pixels down the picture; the last place on land; and what was last laid.
            let mut filled = h as f32;
            let mut was: Option<(f32, f32, f32)> = None;
            let mut last = 0u32;
            let mut brow = false;
            // Where it's an edge, the pixel that's in is some of each.
            let edge = |px: &mut [[u8; 4]], filled: f32, last: u32| {
                if let Some(at) = px.get_mut(filled as usize * w + c) {
                    *at = two(u32::from_le_bytes(*at), last, ((1.0 - filled.fract()) * 256.0) as u32).to_le_bytes();
                }
            };
            for r in (first..begin).rev() {
                let (z, haze) = rows.far[r];
                let (fi, fj) = ((view.x + dx * z - WEST) * per - 0.5, (view.z + dz * z - SOUTH) * per - 0.5);
                if fj < 0.0 {
                    continue;
                }
                if fj >= last_j || fj > furthest {
                    break;
                }
                let mut high = 0.0;
                if fi >= 0.0 && fi < last_i {
                    let (i, j) = (fi as usize, fj as usize);
                    let at = i * land.far + j;
                    // Not worth asking the four round it of the open sea.
                    if land.high[at] > now.sea - 6.0 {
                        let (u, v) = (fi - i as f32, fj - j as f32);
                        let (a, b) = (&land.high[at..at + 2], &land.high[at + land.far..at + land.far + 2]);
                        let (a, b) = (a[0] + (a[1] - a[0]) * v, b[0] + (b[1] - b[0]) * v);
                        high = a + (b - a) * u - now.sea;
                    }
                }
                if high <= 0.0 {
                    if brow {
                        edge(px, filled, last);
                        brow = false;
                    }
                    filled = filled.min(r as f32);
                    was = None;
                    continue;
                }
                if was.is_none() {
                    filled = filled.min(r as f32 + 1.0);
                }
                let top = (view.level + ZOOM * (up - high) / z) * k;
                let from = was.unwrap_or((filled.max(top), fi, fj));
                was = Some((top, fi, fj));
                if top >= filled {
                    continue;
                }
                let step = 1.0 / (from.0 - top).max(1e-3);
                let strong = now.shadows[usize::from(fi > shaded)];
                let cloud = ((between(rows.shaded(r), c) * 104) >> 8) as u32;
                let pick = |p: usize| {
                    let f = ((from.0 - (p as f32 + 0.5)) * step).clamp(0.0, 1.0);
                    let (fi, fj) = ((from.1 + (fi - from.1) * f).clamp(0.0, last_i), (from.2 + (fj - from.2) * f).clamp(0.0, last_j));
                    let (i, j) = (fi as usize, fj as usize);
                    let (u, v) = (((fi - i as f32) * 256.0) as u32, ((fj - j as f32) * 256.0) as u32);
                    let c = two(two(of(i, j), of(i, j + 1), v), two(of(i + 1, j), of(i + 1, j + 1), v), u);
                    // How much of a letter's shadow it's in is where how solid it is would be.
                    let c = if c >> 24 > 2 { two(c, bgr(SHADE), ((((c >> 24) * strong) >> 8) * DARKEST) >> 8) } else { c };
                    two(two(c, bgr(SHADE), cloud), bgr(HAZE), haze) | 0xff00_0000
                };
                let (begin, end) = (filled.max(0.0) as usize, -under(-top.max(0.0)) as usize);
                if begin < h && (end <= begin || last == 0) {
                    last = if brow && from.0 > filled + 0.01 {
                        // Over the brow of something nearer, it's some of that.
                        two(pick(begin), last, ((begin as f32 + 1.0 - filled) * 256.0) as u32)
                    } else {
                        pick(begin)
                    };
                    if end <= begin {
                        px[begin * w + c] = last.to_le_bytes();
                    }
                }
                for p in (end..begin.min(h)).rev() {
                    last = pick(p);
                    px[p * w + c] = last.to_le_bytes();
                }
                (filled, brow) = (top.max(0.0), true);
            }
            if brow {
                edge(px, filled, last);
            }
        }
    }
}

// --- The plastic -----------------------------------------------------------------------------------------------------------------------------

/// `path` with its corners rounded off by `r`, as anything's are that a child's to have.
fn softened(path: &Path, r: f32) -> Path {
    let runs = path
        .runs
        .iter()
        .map(|run| {
            let n = run.len();
            let mut out = Vec::with_capacity(n * 3);
            for i in 0..n {
                let (a, b, c) = (run[(i + n - 1) % n], run[i], run[(i + 1) % n]);
                let (ab, bc) = ((b.0 - a.0, b.1 - a.1), (c.0 - b.0, c.1 - b.1));
                let (la, lc) = (ab.0.hypot(ab.1), bc.0.hypot(bc.1));
                let turn = (ab.0 * bc.1 - ab.1 * bc.0).atan2(ab.0 * bc.0 + ab.1 * bc.1).abs();
                if la < 1e-4 || lc < 1e-4 || turn < 0.45 {
                    out.push(b);
                    continue;
                }
                let d = (r * (turn / 2.0).tan().min(1.6)).min(la * 0.48).min(lc * 0.48);
                let (from, to) = ((b.0 - ab.0 / la * d, b.1 - ab.1 / la * d), (b.0 + bc.0 / lc * d, b.1 + bc.1 / lc * d));
                for i in 0..=5 {
                    let k = i as f32 / 5.0;
                    let (p, q, s) = ((1.0 - k) * (1.0 - k), 2.0 * k * (1.0 - k), k * k);
                    out.push((from.0 * p + b.0 * q + to.0 * s, from.1 * p + b.1 * q + to.1 * s));
                }
            }
            out
        })
        .collect();
    Path { runs }
}

/// Plastic out of a mold: one color right through, a broad soft light on its shoulder, and a dull shine.
fn plastic(c: Rgb) -> Finish {
    // A yellow one's shade is orange, not brown.
    let shade = if c[1] > 130 && c[0] > 200 { [216, c[1] / 2 + 14, 6] } else { lit(c, -0.55) };
    Finish::new(move |x, y| {
        let up = (1.0 - x * x - y * y).max(0.0).sqrt();
        let lamp = (-x * 0.52 - y * 0.60 + up * 0.61).clamp(0.0, 1.0);
        let base = mix(shade, lit(c, 0.13), smooth(0.14 + lamp * 1.0));
        let shine = smooth(1.0 - ((x + 0.38).hypot(y + 0.44)) / 0.42);
        mix(base, [255, 255, 255], shine * 0.62)
    })
}

/// The two letters, as they're molded: a capital's 1 tall, and each is made of boxes, for its shadow.
const L: &[[f32; 4]] = &[[0.0, 0.0, 0.36, 1.0], [0.0, 0.70, 0.80, 1.0]];
const H: &[[f32; 4]] = &[[0.0, 0.0, 0.34, 1.0], [0.60, 0.0, 0.94, 1.0], [0.30, 0.35, 0.64, 0.65]];
const L_WIDE: f32 = 0.80;
const H_WIDE: f32 = 0.94;

/// A disc, about its middle, as round as one can be told to be at a hundred across.
fn round(r: f32) -> Path {
    Path::sided((0.0, 0.0), r, 44, 0.0)
}

fn letter(high: bool) -> Path {
    // About the middle of its foot, which is what it stands on.
    let (d, wide) = if high { ("M0 0H.34V.35H.60V0H.94V1H.60V.65H.34V1H0Z", H_WIDE) } else { ("M0 0H.36V.70H.80V1H0Z", L_WIDE) };
    softened(&Path::svg(d), 0.085).moved(&Map::shift(-wide / 2.0, -1.0))
}

/// Where the letters stand: how far east and north, and how tall each is, in units.
const STANDS: [(f32, f32, f32); 2] = [(-196.0, 262.0, 124.0), (206.0, 236.0, 116.0)];

// --- The isobars -----------------------------------------------------------------------------------------------------------------------------

/// The air over the island is asked about from a place south west of it, at so many places, east and north, this far apart: as far as a set
/// shows of it, and as far as the channel's own picture does, from further back. It's this high up that its lines are strung, which is a net
/// for whatever's thrown at them.
type Air = (P, (usize, usize));
const SET_AIR: Air = ((-600.0, -190.0), (49, 46));
const AIR: Air = ((-875.0, -190.0), (71, 54));
const APART: f32 = 25.0;
const ALOFT: f32 = 112.0;

/// Where `of`, asked at every place of the air, is just so much, every `step`: lines, each from one place on the grid's edges to the next,
/// whether it comes back to where it began, and which of the steps it is.
fn lines(of: impl Fn(f32, f32) -> f32, step: f32, (from, (nx, nz)): Air) -> Vec<(Vec<P>, bool, i32)> {
    const NONE: u32 = u32::MAX;
    /// They're not for round amounts, by so little, as a place that had just that much would have a line through a corner.
    const OFF: f32 = 1e-3;
    let spot = |x: f32, z: f32| (from.0 + x * APART, from.1 + z * APART);
    let air: Vec<f32> = (0..nx * nz).map(|n| spot((n % nx) as f32, (n / nx) as f32)).map(|(x, z)| of(x, z)).collect();
    // Which of the lines go through each square of the grid.
    let through: Vec<(i32, i32)> = (0..nx * nz)
        .map(|n| {
            if n % nx + 1 == nx || n / nx + 1 == nz {
                return (0, -1);
            }
            let four = [air[n], air[n + 1], air[n + nx], air[n + nx + 1]];
            let (low, top) = four.iter().fold((f32::MAX, f32::MIN), |(l, t), v| (l.min(*v), t.max(*v)));
            (under(low / step - OFF) + 1, under(top / step - OFF))
        })
        .collect();
    let first = through.iter().filter(|(a, b)| a <= b).map(|(a, _)| *a).min().unwrap_or(0);
    let last = through.iter().map(|(_, b)| *b).max().unwrap_or(0).min(first + 40);
    // Every side of a square has a number: the one going east from its corner, and the one going north. Each is crossed by one line at most,
    // which goes on to two others.
    let mut next = vec![[NONE; 2]; nx * nz * 2];
    let mut crossed: Vec<usize> = Vec::new();
    let mut out = Vec::new();
    for which in first..=last {
        let level = (which as f32 + OFF) * step;
        crossed.clear();
        for (n, (from, to)) in through.iter().enumerate() {
            if !(*from..=*to).contains(&which) {
                continue;
            }
            let four = [air[n], air[n + 1], air[n + nx + 1], air[n + nx]].map(|v| v > level);
            let sides = [n * 2, (n + 1) * 2 + 1, (n + nx) * 2, n * 2 + 1];
            let mut one = None;
            for i in 0..4 {
                if four[i] == four[(i + 1) % 4] {
                    continue;
                }
                let Some(a) = one.take() else {
                    one = Some(sides[i]);
                    continue;
                };
                for (a, b) in [(a, sides[i]), (sides[i], a)] {
                    let to: &mut [u32; 2] = &mut next[a];
                    if to[0] == NONE {
                        crossed.push(a);
                    }
                    to[usize::from(to[0] != NONE)] = b as u32;
                }
            }
        }
        let place = |side: usize| {
            let (n, north) = (side / 2, side % 2 == 1);
            let (a, b) = (air[n] - level, air[if north { n + nx } else { n + 1 }] - level);
            let (x, z) = ((n % nx) as f32, (n / nx) as f32);
            let at = |k: f32| if north { spot(x, z + k) } else { spot(x + k, z) };
            // Where it'd be if the air changed evenly from the one to the other; and then nearer, by what it is there.
            let k = (a / (a - b)).clamp(0.0, 1.0);
            let (x, z) = at(k);
            let c = of(x, z) - level;
            at(if (c > 0.0) == (a > 0.0) { k + (1.0 - k) * (c / (c - b)).clamp(0.0, 1.0) } else { k * (a / (a - c)).clamp(0.0, 1.0) })
        };
        // Those that run off the edge first, from an end; then those that go round.
        for ends in [true, false] {
            for from in &crossed {
                if next[*from][0] == NONE || (ends && next[*from][1] != NONE) {
                    continue;
                }
                let mut line = vec![place(*from)];
                let (mut here, mut before) = (*from, NONE as usize);
                loop {
                    let [a, b] = std::mem::replace(&mut next[here], [NONE; 2]);
                    let go = if a as usize == before || a == NONE { b } else { a };
                    if go == NONE || go as usize == *from {
                        break;
                    }
                    (before, here) = (here, go as usize);
                    line.push(place(here));
                }
                if line.len() > 2 {
                    out.push((line, !ends, which));
                }
            }
        }
    }
    out
}

/// A line with its corners cut off; twice, if it's short enough for them to show.
fn eased(mut line: Vec<P>, round: bool) -> Vec<P> {
    // First each of its places is drawn in between the two next to it, as where it crosses the grid's sides they come in twos.
    let n = line.len();
    let was = line.clone();
    for (i, p) in line.iter_mut().enumerate().filter(|(i, _)| round || (*i > 0 && i + 1 < n)) {
        let (a, b) = (was[(i + n - 1) % n], was[(i + 1) % n]);
        *p = ((a.0 + b.0) * 0.25 + p.0 * 0.5, (a.1 + b.1) * 0.25 + p.1 * 0.5);
    }
    for _ in 0..if line.len() < 16 { 2 } else { 1 } {
        let n = line.len();
        let mut out = Vec::with_capacity(n * 2 + 2);
        for i in 0..if round { n } else { n - 1 } {
            let (a, b) = (line[i], line[(i + 1) % n]);
            out.push((lerp(a.0, b.0, 0.25), lerp(a.1, b.1, 0.25)));
            out.push((lerp(a.0, b.0, 0.75), lerp(a.1, b.1, 0.75)));
        }
        if !round {
            out.insert(0, line[0]);
            out.push(line[n - 1]);
        }
        line = out;
    }
    if round {
        line.push(line[0]);
        line.push(line[1]);
    }
    line
}

// --- The videos ------------------------------------------------------------------------------------------------------------------------------

/// The video that's on, as a thing to be pushed over, or turned to: what was on the stage, and the same at half the size.
#[derive(Default)]
struct Video {
    w: usize,
    h: usize,
    px: Vec<[u8; 4]>,
    half: Vec<[u8; 4]>,
}

impl Video {
    fn take(&mut self, s: &Stage) {
        (self.w, self.h) = (s.w, s.h);
        self.px.clear();
        self.px.extend_from_slice(s.pixels().as_chunks::<4>().0);
        self.half.clear();
        for two in self.px.chunks_exact(self.w * 2) {
            let (top, low) = two.split_at(self.w);
            for (a, b) in top.as_chunks::<2>().0.iter().zip(low.as_chunks::<2>().0) {
                self.half.push(std::array::from_fn(|i| ((u16::from(a[0][i]) + u16::from(a[1][i]) + u16::from(b[0][i]) + u16::from(b[1][i])) >> 2) as u8));
            }
        }
    }

    /// It, `wide` by `tall` of `card`'s own units about its middle, the card being turned about no way but head over heels; as much of the sea
    /// come over it as `under` says.
    fn lay(&self, s: &mut Stage, card: &Card, (wide, tall): P, under: f32) {
        let b = card.back();
        let (w, h, k) = (s.w, s.h, s.k);
        if self.px.len() != w * h {
            return;
        }
        let to = s.pixels_mut().as_chunks_mut::<4>().0;
        for (y, row) in to.chunks_exact_mut(w).enumerate() {
            let v = (y as f32 + 0.5) / k;
            let d = 1.0 / (b[7] * v + b[8]);
            let (step, left, down) = (b[0] / k * d, (b[1] * v + b[2]) * d + wide / 2.0, (b[4] * v + b[5]) * d + tall / 2.0);
            // How much further down it the next row is: its first and its last rows are as much of one as there is.
            let next = (b[4] * (v + 1.0 / k) + b[5]) / (b[7] * (v + 1.0 / k) + b[8]) + tall / 2.0 - down;
            let much = ((down.min(tall - down)) / next.abs().max(1e-4) + 0.5).clamp(0.0, 1.0);
            if !much.is_finite() || much <= 0.0 || !step.is_finite() || step <= 1e-6 {
                continue;
            }
            let (from, end) = ((-left / step).max(0.0), ((wide - left) / step).min(w as f32));
            if from >= end {
                continue;
            }
            let small = step * k * self.w as f32 / (wide * k) > 1.5 && w > 2;
            let (px, pw, ph) = if small { (&self.half, self.w / 2, self.h / 2) } else { (&self.px, self.w, self.h) };
            let across = pw as f32 / wide;
            let fy = (down.clamp(0.0, tall) * ph as f32 / tall - 0.5).clamp(0.0, ph as f32 - 1.0);
            let (j, fy) = (fy as usize, (fy.fract() * 256.0) as u32);
            let (top, low) = (&px[j * pw..][..pw], &px[(j + 1).min(ph - 1) * pw..][..pw]);
            let (first, last) = (from as usize, (end.ceil() as usize).min(w));
            let mut u = ((((first as f32 + 0.5) * step + left) * across - 0.5) * 65536.0) as i32;
            let du = (step * across * 65536.0) as i32;
            for (x, p) in row.iter_mut().enumerate().take(last).skip(first) {
                let at = u.clamp(0, ((pw - 1) << 16) as i32) as usize;
                u += du;
                let (i, fx) = (at >> 16, (at >> 8 & 255) as u32);
                let n = (i + 1).min(pw - 1);
                let of = u32::from_le_bytes;
                let c = two(two(of(top[i]), of(top[n]), fx), two(of(low[i]), of(low[n]), fx), fy);
                if under <= 0.0 && much >= 1.0 && x > first && x + 2 < last {
                    *p = c.to_le_bytes();
                    continue;
                }
                let side = ((x + 1) as f32 - from).min(end - x as f32).clamp(0.0, 1.0);
                let mut a = side * much;
                let was = u32::from_le_bytes(*p);
                let mut c = c;
                if under > 0.0 {
                    // The water's over it where it's brightest first.
                    let bright = f32::from(p[1]) / 255.0;
                    c = two(c, bgr([40, 130, 160]), ((under * 1.5).min(1.0) * 190.0) as u32);
                    a *= 1.0 - smooth(under * 1.9 - 0.9 + (bright - 0.4) * 0.8);
                }
                *p = two(was, c, (a * 256.0) as u32).to_le_bytes();
            }
        }
    }
}

// --- The show --------------------------------------------------------------------------------------------------------------------------------

/// The plastic letters: the forecast's heading, what's on its days, and the figures.
static MAGNET: Cast = Cast { role: "the weather's magnets", cuts: &[Cut::new("Arial", 900, NORMAL), Cut::new("Segoe UI", 900, NORMAL), Cut::new("Arial", 700, NORMAL)], track: 0.0 };
/// What's lettered on the island, by whoever painted it.
static LETTERED: Cast = Cast { role: "the weather's towns", cuts: &[Cut::new("Cambria", 700, NORMAL), Cut::new("Constantia", 700, NORMAL), Cut::new("Georgia", 700, NORMAL)], track: 0.0 };

/// When what happens does, in seconds from the cut. The video that's been on goes over backwards, and slaps down on the sea.
const BEFORE: f32 = 1.15;
const DOWN: f32 = -0.52;
/// The sea's over it by then, and the island's on its way up through that.
const GONE: f32 = -0.06;
const RISES: f32 = -0.12;
const COUNTERS: f32 = 0.72;
/// The isobars go, and what they held up goes down, each of the letters taking so long to; and with them the camera, which looks up.
const LETS_GO: f32 = 3.24;
const PULLED: f32 = 0.34;
const DOWN_AT: [f32; 2] = [3.80, 3.92];
const DROP: f32 = 0.24;
const LEAVES: f32 = 3.55;
const HEADING: f32 = 4.0;
const CARDS: f32 = 4.12;
/// The last of the cards turns over, is edge on, and is the next video.
const TURNS: f32 = 5.80;
const EDGE: f32 = 6.12;
const AFTER: f32 = 6.75;

/// The camera's always on its way east a little, in units a second.
const DRIFTS: f32 = 5.0;
/// Before the video that's on, with its foot on the sea, and just as far off as it's as big as the picture from; over the island; and before
/// it, low over the water. How far east each is, is at a second and a half, and for the last at four and a half.
const START: View = View { x: (1.5 + BEFORE) * DRIFTS, z: -640.0, high: 280.0, look: 0.0, level: 200.0 };
const MAP: View = View { x: 6.0, z: -430.0, high: 486.0, look: 0.0, level: -182.0 };
const FAR: View = View { x: 0.0, z: -720.0, high: 122.0, look: 0.0, level: 352.0 };

/// How far to the side of the middle of the picture, and how far down it, a counter can be for it to be in title safe; and how much further down
/// than its middle its name goes, over the island.
const ASIDE: f32 = SAFE.w as f32 / 2.0 - 20.0;
const LOWEST: f32 = SAFE.bottom() as f32 - 17.0;
const NAMED: f32 = 41.0;

/// What it found out before it began, and keeps to: a forecast isn't changed while it's read.
struct Found {
    seed: u32,
    /// Each town's degrees.
    warm: [u32; 8],
    tempo: u32,
    /// When each letter lands: on a beat.
    slaps: [f32; 2],
    land: Land,
    sky: Sky,
    /// Each town's counter and its name, as far as they've been made; with how wide that is, and how much of it's over its line.
    plates: Vec<(Sheet, Sheet, f32)>,
}

/// The things the plastic's in, and its colors, RED, BLUE, YELLOW and GREEN.
struct Tin {
    letters: [Relief; 2],
    sun: [Relief; 2],
    colors: [Finish; 4],
    amber: Finish,
    /// The sun as it's seen from right in front, which it nearly always is; and its outline.
    shone: Option<Sheet>,
    rays: Path,
}

pub(in super::super) struct Weather {
    paints: Paints,
    tin: Tin,
    /// The heading its letters were made for; and them, each about its own middle, and where along the line and down it that is.
    heading: String,
    capitals: Vec<(Relief, P)>,
    found: Option<Found>,
    seen: Seen,
    video: Video,
    /// How many of the pictures there've been in which there was time to spare for the letters that come later.
    warmed: usize,
    last: f32,
}

pub(in super::super) fn new(small: bool) -> Weather {
    let k = if small { 24.0 } else { 110.0 };
    let rays = softened(&Path::star((0.0, 0.0), 1.0, 0.64, 11, 0.1), 0.10);
    let mut tin = Tin {
        letters: [false, true].map(|high| Relief::new(letter(high), 0.085, k)),
        sun: [Relief::new(rays.clone(), 0.09, k * 0.4), Relief::new(round(0.60), 0.20, k * 0.4)],
        colors: [RED, BLUE, YELLOW, GREEN].map(plastic),
        amber: plastic([246, 146, 24]),
        shone: None,
        rays,
    };
    if !small {
        let mut s = Stage::new(168, 168);
        s.ground([214, 110, 12]);
        let eye = Eye::new([0.0, 0.0, -4000.0], [0.0; 3], 0.0, 4000.0, s.middle());
        tin.shine(&mut s, &eye, [0.0; 3], [0.0; 3], 236.0);
        let px = s.pixels().as_chunks::<4>().0;
        tin.shone = Some(Sheet::new(168, 168, |x, y| ([px[y * 168 + x][2], px[y * 168 + x][1], px[y * 168 + x][0]], 1.0)));
    }
    Weather { paints: Paints::new(), tin, heading: String::new(), capitals: Vec::new(), found: None, seen: Seen::default(), video: Video::default(), warmed: 0, last: 0.0 }
}

impl Tin {
    /// A sun, standing out from what it's on by its own thickness.
    fn shine(&self, s: &mut Stage, eye: &Eye, at: [f32; 3], turn: [f32; 3], size: f32) {
        for (r, finish, up) in [(&self.sun[0], &self.amber, 0.13), (&self.sun[1], &self.colors[2], 0.24)] {
            let n = turned([0.0, 0.0, -up * size], turn);
            s.stand(r, eye, (std::array::from_fn(|i| at[i] + n[i]), turn, size), 0.12, finish, |p| finish.at(p));
        }
    }
}

impl Weather {
    fn find(&mut self, small: bool, t: f32, news: &News) {
        if self.found.as_ref().is_some_and(|f| f.seed == news.seed) && t >= self.last - 1.0 {
            return;
        }
        let tempo = news.tempo.filter(|t| t.is_finite()).unwrap_or(60.0 / news.beat.max(0.01)).clamp(1.0, 999.0);
        let beat = if news.beat.is_finite() { news.beat.clamp(0.2, 2.0) } else { 0.5 };
        // The first beat there is from a moment on, or that moment itself where it'd be too long a wait.
        let on = |from: f32| {
            let last = t - news.cue.far * beat;
            let next = last + ((from - last) / beat).ceil() * beat;
            if next.is_finite() && next < from + 0.5 { next } else { from }
        };
        let l = on(1.32);
        let warm = TOWNS.map(|(band, _)| (news.bands[band].clamp(0.0, 1.0) * 34.0).round() as u32);
        self.found = Some(Found { seed: news.seed, warm, tempo: tempo.round() as u32, slaps: [l, on(l + 0.42)], land: Land::new(small, news.seed, &news.bands), sky: Sky::new(0, 0.0, 0), plates: Vec::new() });
        self.seen.last = None;
    }
}

impl Found {
    /// Where a town's counter is: on the shore that's nearest us, there, or as near to there as there's land at all.
    fn town(&self, i: usize) -> [f32; 3] {
        let x = lerp(-EAST, EAST, i as f32 / 7.0);
        let land = &self.land;
        let at = (((x - WEST) / land.unit) as usize).min(land.wide - 1);
        let shore = |at: usize| Some((at, land.high.get(at * land.far..(at + 1) * land.far)?.iter().position(|h| *h > 1.0)?));
        let found = (0..(34.0 / land.unit) as usize).find_map(|n| shore(at + n).or_else(|| shore(at.checked_sub(n)?)));
        let (x, z) = found.map_or((x, 236.0), |(i, j)| (WEST + (i as f32 + 0.5) * land.unit, SOUTH + j as f32 * land.unit));
        [x, -3.0, z + 3.0]
    }

    /// From where the camera has it as a map: as far back from `MAP`, and as much higher, as it takes for every town and its name, and the H held
    /// up over them, to be in title safe. How near to us the towns' shores are is the song's.
    fn over(&self) -> View {
        let towns: [[f32; 3]; TOWNS.len()] = std::array::from_fn(|i| self.town(i));
        let (_, far, tall) = STANDS[1];
        let mut view = MAP;
        let (mut top, mut low) = (0.0, 0.0);
        for back in 0..20u8 {
            let back = f32::from(back) * 10.0;
            view = View { z: MAP.z - back, high: MAP.high * (1.0 + back / 700.0), ..MAP };
            let down = |y: f32, z: f32| view.level + ZOOM * (view.high + y) / (z - view.z);
            top = down(-(ALOFT + 22.0 + tall), far);
            low = towns.iter().map(|[_, y, z]| down(*y, *z)).fold(0.0, f32::max) + NAMED;
            if low - top <= SAFE.h as f32 && towns.iter().all(|[x, _, z]| x.abs() * ZOOM <= ASIDE * (z - view.z)) {
                break;
            }
        }
        view.level += (SAFE.y as f32 - top).max(0.0) - (low - SAFE.bottom() as f32).max(0.0);
        view
    }

    /// How far down the picture the lowest of the counters is, from low over the water.
    fn foot(&self) -> f32 {
        (0..TOWNS.len()).map(|i| self.town(i)).map(|[_, y, z]| FAR.level + ZOOM * (FAR.high + y) / (z - FAR.z)).fold(0.0, f32::max)
    }

    /// How high up the isobars are over a place, at a moment: the L's heavy, and they give under it, which makes it a low; and the H is held up
    /// by them, which makes it a high. Each has sent rings out through them as it landed, and gives with the drum that's its own.
    fn net(&self, t: f32, news: &News) -> impl Fn(f32, f32) -> f32 {
        let since = self.slaps.map(|at| t - at);
        // However high the ground is there, it's held clear of that: it has some way to go yet.
        let sags = (ALOFT - self.land.stands[0] - 34.0).clamp(12.0, 44.0);
        let gives = [sprung(since[0], 2.0, 3.6) * -(sags + news.cue.kick * 9.0), sprung(since[1], 2.3, 5.0) * 22.0 - news.cue.snap * 6.0 * f32::from(since[1] > 0.0)];
        let sent = since.map(|t| if t <= 0.0 { 0.0 } else { 27.0 * (-t * 2.3).exp() });
        move |x, z| {
            let mut high = ALOFT + 3.5 * (x * 0.012 + t * 1.6).sin() * (z * 0.010 - t * 1.1).cos();
            for (i, (sx, sz, _)) in STANDS.iter().enumerate() {
                if since[i] <= 0.0 {
                    continue;
                }
                let (dx, dz) = (x - sx, z - sz);
                let far = dx * dx + dz * dz;
                high += gives[i] * (far * (-1.0 / 14000.0)).exp();
                if sent[i] > 0.1 {
                    let far = far.sqrt();
                    let behind = since[i] * 520.0 - far;
                    if behind > 0.0 {
                        high += (behind * 0.044).sin() * sent[i] * (far * (-1.0 / 300.0)).exp() * (behind * 0.02).min(1.0);
                    }
                }
            }
            high
        }
    }

    /// The lines of equal pressure, over all of it: closer, the louder it is, and drawn in round the L and out round the H as those land. The
    /// air goes from the high to the low, as it does.
    fn isobars(&self, s: &mut Stage, eye: &Eye, view: &View, much: f32, t: f32, news: &News) {
        if much <= 0.0 || t >= LETS_GO + PULLED {
            return;
        }
        let since = self.slaps.map(|at| t - at);
        let grown = since.map(|t| if t <= 0.0 { 0.0 } else { sprung(t, 1.7, 4.2) * (1.0 + news.cue.kick * 0.06) * 2.1 });
        let air = |x: f32, z: f32| {
            let near = 1.0 - smooth((z - 150.0) / 560.0);
            let mut v = x * 0.0022 + z * 0.0006 + t * 0.085 + near * 0.22 * (x * 0.0071 + t * 0.42).sin() * (z * 0.0062 - t * 0.31).cos();
            for (i, way) in [(0, -1.0), (1, 1.0)] {
                if grown[i] != 0.0 {
                    let (dx, dz) = (x - STANDS[i].0, (z - STANDS[i].1) * 1.2);
                    v += way * grown[i] * ((dx * dx + dz * dz) * (-1.0 / 22500.0)).exp();
                }
            }
            v
        };
        let net = self.net(t, news);
        // They go as a cloth's pulled from under what's on a table.
        let pulled = span(t, LETS_GO, PULLED);
        let (aside, much) = (pulled.powf(2.2) * 1500.0, much * (1.0 - smooth(pulled * 2.0 - 1.0)));
        let step = 0.44 / (0.45 + news.heat.clamp(0.0, 1.0)) * if s.small() { 2.4 } else { 1.0 };
        // Their shadows are only drawn on the land, where they'd be seen.
        let middle = s.wide() / 2.0;
        let (sin, cos) = view.look.sin_cos();
        let ashore = |(x, y): P| {
            let z = ZOOM * view.high / (y + 16.0 - view.level).max(1.0);
            let side = (x - middle) / ZOOM * z;
            self.land.at(view.x + sin * z + cos * side, view.z + cos * z - sin * side) > -4.0
        };
        let shadowed = |to: &mut Path, part: &[P], wide: f32| {
            if part.len() > 1 {
                to.runs.extend(Path::ribbon(part, |_| wide).runs);
            }
        };
        let (mut all, mut shadows) = (Path::default(), Path::default());
        for (line, round, which) in lines(air, step, if s.small() { SET_AIR } else { AIR }) {
            let line = eased(line, round);
            let seen: Vec<(P, f32)> = line.iter().filter_map(|(x, z)| eye.point([*x + aside, -net(*x, *z), *z])).collect();
            if seen.len() < 3 {
                continue;
            }
            // Every fourth's a heavier line, as on any chart.
            let wide = if s.small() { 9.0 } else if which.rem_euclid(4) == 0 { 4.0 } else { 2.1 };
            let n = seen.len() - 1;
            let points: Vec<P> = seen.iter().map(|(p, _)| *p).collect();
            if !s.small() {
                let mut part: Vec<P> = Vec::new();
                for p in &points {
                    if ashore(*p) {
                        part.push(*p);
                    } else {
                        shadowed(&mut shadows, &part, wide);
                        part.clear();
                    }
                }
                shadowed(&mut shadows, &part, wide);
            }
            all.runs.extend(Path::ribbon(&points, |k| wide * seen[((k * n as f32) as usize).min(n)].1).runs);
        }
        s.fill(&shadows, &Map::shift(3.0, 7.0), faint([10, 26, 60], 0.32 * much));
        s.fill(&all, &Map::ID, faint([255, 255, 255], 0.94 * much));
    }

    /// The two letters: thrown on the isobars, and held by them; and dropped on the island when those go.
    fn stood(&self, s: &mut Stage, eye: &Eye, t: f32, near: f32, tin: &Tin, news: &News) {
        let net = self.net(t, news);
        for (i, (x, z, tall)) in STANDS.into_iter().enumerate() {
            let since = t - self.slaps[i];
            const FALL: f32 = 0.20;
            if since < -FALL {
                continue;
            }
            let k = off(1.0 + since.min(0.0) / FALL);
            let way = if i == 0 { 1.0 } else { -1.0 };
            let askew = (news.chance(40 + i as u32) - 0.5) * 0.10;
            let down = t - DOWN_AT[i];
            let rattle = if down > 0.0 { rung(down, 7.0, 9.0) } else if since > 0.0 { rung(since, 3.4, 5.0) * 1.5 } else { 0.0 };
            // It comes from beside us, and ends up standing, leaning back a little and not quite straight.
            let ground = self.land.stands[i];
            let fallen = span(t, DOWN_AT[i] - DROP, DROP).powi(2);
            let stand = lerp(net(x, z).max(ground), ground, fallen) + hop(span(down, 0.0, 0.16)) * 9.0;
            // On a set they're what's to be told of it, and as big as they have to be for that.
            let tall = if s.small() { tall * lerp(1.0, 1.16, near) } else { tall };
            let at = [lerp(x - way * 60.0, x, k), -lerp(stand + 260.0, stand, k), lerp(z - 330.0, z, k)];
            let turn = [lerp(-1.3, -0.10, k) + rattle * 0.10, way * 0.30 + askew + rattle * 0.05, lerp(way * 0.7, askew, k) - rattle * 0.07 * way];
            let finish = &tin.colors[i];
            // What was under it: dust, and whoever lived there.
            let startled = !s.small() && (0.0..2.4).contains(&down);
            if startled {
                self.startled(s, eye, [x, -ground, z - 8.0], down, i as u32, false);
            }
            s.stand(&tin.letters[i], eye, (at, turn, tall), 0.30, finish, |p| finish.at(p));
            if startled {
                self.startled(s, eye, [x, -ground, z - 8.0], down, i as u32, true);
            }
        }
    }

    /// What gets up from where a letter's come down, `t` seconds since: dust, from under it; and gulls, `before` it or behind it.
    fn startled(&self, s: &mut Stage, eye: &Eye, at: [f32; 3], t: f32, who: u32, before: bool) {
        let mut dust = [Path::default(), Path::default(), Path::default()];
        let mut gulls = Path::default();
        for i in (0..34u32).filter(|i| (i % 2 == 0) == before) {
            let c = |n: u32| chance(self.seed ^ i, 400 + who * 20 + n);
            let (sin, cos) = (c(0) * TAU).sin_cos();
            let sin = if before { -sin.abs() } else { sin.abs() };
            if i < 24 {
                let far = 30.0 + out(t / 0.5) * (26.0 + c(1) * 44.0);
                if t < 0.5
                    && let Some((p, near)) = eye.point([at[0] + cos * far, at[1] - 6.0 - c(2) * 22.0 * out(t / 0.5), at[2] + sin * far * 0.5])
                {
                    let r = (7.0 + c(3) * 11.0 + t * 26.0) * near;
                    dust.iter_mut().zip([1.0, 0.74, 0.46]).for_each(|(dust, k)| dust.runs.extend(Path::sided((p.0, p.1 + r * (k - 1.0) * 0.3), r * k, 14, 0.0).runs));
                }
                continue;
            }
            // Up and away, each its own way, flapping for all it's worth.
            let t = (t - c(1) * 0.12).max(0.0);
            let far = 14.0 + t * (70.0 + c(2) * 60.0);
            let Some((p, near)) = eye.point([at[0] + cos * far * 1.4, at[1] - 8.0 - t * (62.0 + c(3) * 44.0), at[2] + sin * far]) else { continue };
            let (wide, flap) = ((7.5 + c(4) * 3.5) * near * (1.0 - (t / 2.4).powi(3)), (t * (9.0 + c(5) * 3.0) * TAU / 2.0 + c(6) * TAU).sin());
            let wing = |way: f32| (p.0 + way * wide, p.1 - wide * 0.75 * flap);
            let elbow = |way: f32| (p.0 + way * wide * 0.45, p.1 - wide * (0.18 + 0.42 * flap));
            gulls = gulls.and(Path::ribbon(&[wing(-1.0), elbow(-1.0), p, elbow(1.0), wing(1.0)], |k| 0.7 + 1.9 * (1.0 - (k * 2.0 - 1.0).abs())));
        }
        // It has no edges, and is thickest in the middle.
        for dust in &dust {
            s.fill(dust, &Map::ID, faint([240, 230, 208], 0.34 * (1.0 - t / 0.5).max(0.0).powf(0.8)));
        }
        s.fill(&gulls, &Map::ID, faint([255, 255, 255], 1.0));
    }

    /// The next town's counter and its name made, if there's one that isn't: they're drawn once, larger than they're seen, and then only
    /// moved about.
    fn plate(&mut self) {
        let i = self.plates.len();
        let (Some((_, hertz)), Some(warm)) = (TOWNS.get(i), self.warm.get(i)) else { return };
        let mut s = Stage::new(COIN, COIN);
        coin(&mut s, *warm);
        let px = s.pixels().as_chunks::<4>().0;
        let counter = Sheet::new(COIN, COIN, |x, y| ([px[y * COIN + x][2], px[y * COIN + x][1], px[y * COIN + x][0]], 1.0));
        let mut text = hertz.to_string();
        if i == 0 {
            text = t::WEATHER_HERTZ.with(&[("n", &text)]);
        }
        let (w, cap) = look::fitted(&LETTERED, &text, 12.5, 8.0, 92.0, 0.02);
        // Lettered in white, and the sea run in dark all round it. Three of its own to a unit, and a border for that.
        let (wide, tall) = (w.wide * cap + 10.0, NAME_TALL);
        let (pw, ph) = ((wide * 3.0) as usize, (tall * 3.0) as usize);
        let path = w.path().moved(&Map([cap, 0.0, 5.0, 0.0, cap, (tall - cap) / 2.0]));
        let laid = |shifts: &[P]| -> Vec<u8> {
            let mut s = Stage::new(pw, ph);
            let k = 3.0 / s.k;
            for (dx, dy) in shifts {
                s.fill(&path, &Map([k, 0.0, dx * k, 0.0, k, dy * k]), [255, 255, 255]);
            }
            s.pixels().as_chunks::<4>().0.iter().map(|p| p[0]).collect()
        };
        let round: Vec<P> = (0..12).map(|i| i as f32 / 12.0 * TAU).map(|a| (a.cos() * 2.0, a.sin() * 2.0 + 0.4)).collect();
        let (dark, white) = (laid(&round), laid(&[(0.0, 0.0)]));
        let name = Sheet::new(pw, ph, |x, y| {
            let (d, l) = (f32::from(dark[y * pw + x]) / 255.0 * 0.72, f32::from(white[y * pw + x]) / 255.0);
            (mix([8, 42, 84], [255, 253, 244], l / (l + d * (1.0 - l)).max(1e-3)), l + d * (1.0 - l))
        });
        self.plates.push((counter, name, wide));
    }

    /// A counter for each town, with how warm it is on it, and the town's name.
    fn counters(&self, s: &mut Stage, eye: &Eye, t: f32, named: f32, news: &News) {
        // Now and then one of them doesn't hold.
        let loose = (news.chance(50) < 0.5).then(|| (news.chance(51) * 8.0) as usize);
        for i in 0..TOWNS.len() {
            let since = t - COUNTERS - i as f32 * 0.075;
            if since <= 0.0 {
                continue;
            }
            let Some((at, near)) = eye.point(self.town(i)) else { continue };
            let near = near / 1.06;
            let r = 21.0 * near;
            if named > 0.0
                && let Some((_, name, wide)) = self.plates.get(i)
            {
                // The letters are in title safe, and what's round them can be a little out of it.
                let x = at.0.clamp(SAFE.x as f32 - 5.0 + wide / 2.0, SAFE.right() as f32 + 5.0 - wide / 2.0);
                s.sheet(name, [x - wide / 2.0, at.1 + 34.0 - NAME_TALL / 2.0, *wide, NAME_TALL], &Map::ID, How::Over, named * smooth(since / 0.3));
            }
            let mut place = at;
            let mut flat = 1.0;
            let mut lean = (news.chance(60 + i as u32) - 0.5) * 0.24;
            let land = span(since, 0.0, 0.17);
            if land < 1.0 {
                place.1 -= (1.0 - land * land) * 230.0;
                flat = (land * 7.0).cos();
            } else {
                place.1 -= hop(span(since, 0.17, 0.12)) * 7.0;
            }
            // When the letters come down on the island they all jump, the nearest first.
            for (at, (x, ..)) in DOWN_AT.iter().zip(STANDS) {
                let late = (lerp(-EAST, EAST, i as f32 / 7.0) - x).abs() / 1700.0;
                place.1 -= hop(span(t, at + late, 0.20)) * (9.0 - late * 16.0);
            }
            let slips = t - self.slaps[1] - 0.15;
            if loose == Some(i) && slips > 0.0 {
                // It hangs by its edge, thinks about it, and goes into the sea.
                let falls = (slips - 0.55).max(0.0);
                lean += 0.5 * sprung(slips, 2.4, 4.0) + falls * 5.0;
                place.1 += 7.0 * smooth(slips / 0.25) + falls * falls * 900.0;
                let deep = at.1 + 62.0;
                if place.1 > deep {
                    let wet = falls - (55.0f32 / 900.0).sqrt();
                    for n in 0..3 {
                        let r = (wet - n as f32 * 0.12).max(0.0) * 92.0;
                        if r > 1.0 {
                            let ring = Path::ring((0.0, 0.0), r, 2.6, 0.0, TAU).moved(&Map::scale(1.0, 0.62));
                            s.fill(&ring, &Map::shift(at.0, deep), faint([240, 252, 250], (1.0 - wet * 1.5).max(0.0)));
                        }
                    }
                    continue;
                }
            }
            let (sin, cos) = lean.sin_cos();
            let put = |dx: f32, dy: f32| Map([cos * r, -sin * r * flat, place.0 + dx, sin * r, cos * r * flat, place.1 + dy]);
            let (c, disc) = (degrees(self.warm[i]), round(1.0));
            s.fill(&disc, &put(3.0, 6.0), faint([6, 22, 50], 0.36));
            s.fill(&disc, &put(0.0, 3.2), lit(c, -0.45));
            match self.plates.get(i) {
                Some((sheet, ..)) => s.cut(&disc, sheet, [-COIN_WIDE, -COIN_WIDE, COIN_WIDE * 2.0, COIN_WIDE * 2.0], &put(0.0, 0.0), How::Over, 1.0),
                None => s.fill(&disc, &put(0.0, 0.0), c),
            }
        }
    }
}

/// A counter's color, by how many degrees are on it.
fn degrees(warm: u32) -> Rgb {
    if warm < 9 { BLUE } else if warm < 17 { GREEN } else if warm < 26 { YELLOW } else { RED }
}

/// How big a counter's drawn, in pixels, and how much further than its edge that goes; and how tall the picture of a town's name is, in units.
const COIN: usize = 144;
const COIN_WIDE: f32 = 1.04;
const NAME_TALL: f32 = 22.0;

/// A counter with a figure on it, over all of `s`.
fn coin(s: &mut Stage, warm: u32) {
    let c = degrees(warm);
    let ((x, y), r) = (s.middle(), s.wide() / 2.0 / COIN_WIDE);
    s.ground(Paint::Along((x - r * 0.6, y - r), (x + r * 0.5, y + r), &[(0.0, lit(c, 0.40)), (0.45, lit(c, 0.04)), (1.0, lit(c, -0.22))]));
    let put = |dx: f32, dy: f32| Map([r, 0.0, x + dx * r, 0.0, r, y + dy * r]);
    // A rim that's raised, with its light on the left of it and its shade on the right; and a well inside that.
    let ring = Path { runs: vec![round(0.90).runs.concat(), round(0.81).runs.concat().into_iter().rev().collect()] };
    s.fill(&ring, &put(0.022, 0.028), faint([255, 255, 255], 0.45));
    s.fill(&ring, &put(0.0, 0.0), faint(lit(c, -0.45), 0.62));
    let ink = if c == YELLOW { [44, 28, 16] } else { [255, 253, 246] };
    let w = word(&MAGNET, &t::WEATHER_WARM.with(&[("n", &warm)]), -0.02);
    // The degree sign hangs off the end: the figure's what's in the middle.
    let cap = (0.80f32).min(1.46 / w.wide.max(0.1));
    let figures = w.letters.iter().rev().nth(1).map_or(w.wide, |l| l.x + l.wide);
    let figure = w.path().moved(&Map([cap, 0.0, -(figures * 0.62 + w.wide * 0.38) / 2.0 * cap, 0.0, cap, -cap / 2.0]));
    s.fill(&figure, &put(0.02, 0.035), faint(lit(c, -0.6), 0.5));
    s.fill(&figure, &put(0.0, 0.0), ink);
}

/// What's flat on the picture, and turns before it: from its middle, a unit one of the picture's; and the board that the days are on: how big
/// a unit of its is, and how far up from the picture's middle its own is.
fn before(s: &Stage, (big, up): P) -> Eye {
    let (x, y) = s.middle();
    Eye::new([0.0, 0.0, -1000.0], [0.0; 3], 0.0, 1000.0 * big, (x, y - up))
}

/// On a set, which is seen whole, the board's the size it's made; on the channel's own picture it's as wide as it can be with what's on the
/// first and the last of its cards in title safe.
fn board(small: bool) -> P {
    if small { (1.0, 0.0) } else { (0.915, 11.0) }
}

/// How a sun is, for a moment of the beat: how far up in its hop, how flat it's landed, and which way it's turned.
#[derive(Clone, Copy)]
struct Dance {
    up: f32,
    flat: f32,
    turn: f32,
}

/// A day's card is so big, and there's so much between two.
const CARD: P = (108.0, 150.0);
const GAP: f32 = 9.0;
/// How far down from the middle of the picture their middles are.
const ROW: f32 = -22.0;

impl Weather {
    /// The heading's letters, `n` more of them made.
    fn letters(&mut self, n: usize) {
        let text = t::WEATHER_DAYS.t();
        if self.heading != text {
            (self.heading, self.capitals) = (text.to_string(), Vec::new());
        }
        let word = word(look::cast_for(text, &MAGNET), text, 0.05);
        for l in word.letters.iter().skip(self.capitals.len()).take(n) {
            let [x0, y0, x1, y1] = l.path.bounds();
            let middle = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
            let path = softened(&l.path, 0.07).moved(&Map::shift(-middle.0, -middle.1));
            self.capitals.push((Relief::new(path, 0.075, 34.0), (l.x + middle.0 - word.wide / 2.0, middle.1 - 0.5)));
        }
    }

    /// The heading, a letter at a time and in no order; and, `knocked` seconds since, gone the same way.
    fn heading(&mut self, s: &mut Stage, eye: &Eye, t: f32, knocked: f32, news: &News) {
        if t < HEADING || s.small() || knocked > 0.7 {
            return;
        }
        self.letters(usize::MAX);
        let wide = self.capitals.iter().map(|(_, p)| p.0.abs()).fold(1.0, f32::max) * 2.0 + 1.0;
        let cap = (548.0 / wide).min(34.0);
        for ((r, (x, y)), i) in self.capitals.iter().zip(0u32..) {
            let since = t - HEADING - news.chance(100 + i) * 0.42;
            if since < 0.0 {
                continue;
            }
            let k = out(span(since, 0.0, 0.10));
            let lean = (news.chance(140 + i) - 0.5) * 0.22 + rung(since - 0.10, 7.0, 12.0) * 0.12 * f32::from(since > 0.10);
            let falls = (knocked - news.chance(180 + i) * 0.25).max(0.0);
            let at = [x * cap - falls * 60.0, -156.0 + y * cap + (news.chance(160 + i) - 0.5) * 5.0 + falls * falls * 1500.0, lerp(-420.0, 0.0, k) - 4.0];
            let turn = [0.05, 0.10, lean + falls * 4.0 * (news.chance(190 + i) - 0.5)];
            // Never a blue one, on the sky.
            let finish = &self.tin.colors[[0, 2, 3][(i * 5 + i / 3 + (news.chance(3) * 3.0) as u32) as usize % 3]];
            if k >= 1.0 && falls <= 0.0 {
                s.fill(r.path(), &eye.card([at[0] + 5.0, at[1] + 7.0, 0.0], turn, cap), faint([4, 22, 66], 0.55));
            }
            s.stand(r, eye, (at, turn, cap), 0.26, finish, |p| finish.at(p));
        }
    }

    /// The five days, folded out from the first.
    fn days(&self, s: &mut Stage, eye: &Eye, t: f32, news: &News, found: &Found) {
        if t < CARDS {
            return;
        }
        // All five suns do the same, which is a hop and half a turn to the beat: that's what's forecast.
        let far = news.cue.far.clamp(0.0, 1.0);
        let way = if news.cue.beat.is_multiple_of(2) { 1.0 } else { -1.0 };
        let dance = Dance { up: hop(far / 0.6), flat: (-far * 11.0).exp() * 0.13, turn: way * (past(far / 0.4, 2.2) - 0.5) * 0.34 };
        // The days' names are all one size: the longest's.
        let cap = news.days.iter().map(|d| look::fitted(&MAGNET, d, 13.5, 8.0, CARD.0 - 18.0, 0.0).1).fold(13.5, f32::min);
        for i in 0..5usize {
            let since = t - CARDS - if i == 0 { 0.0 } else { 0.10 + i as f32 * 0.13 };
            if since <= 0.0 || (i == 4 && t >= EDGE) {
                continue;
            }
            let x = (i as f32 - 2.0) * (CARD.0 + GAP);
            let mut at = [x, ROW, 0.0];
            let mut turn = [0.0, 0.0, (news.chance(70 + i as u32) - 0.5) * 0.030];
            let mut big = 1.0;
            if i == 0 {
                let k = out(span(since, 0.0, 0.11));
                at[2] = lerp(-560.0, 0.0, k);
                turn[2] += rung(since - 0.11, 6.0, 10.0) * 0.05 * f32::from(since > 0.11);
            } else {
                // It's hinged on the one before it.
                let k = span(since, 0.0, 0.30);
                let turned = PI * (1.0 - past(smooth(k), 1.1));
                let arm = CARD.0 / 2.0 + GAP / 2.0;
                at[0] = x - arm + turned.cos() * arm;
                at[2] = -turned.sin() * arm - 0.6 * (1.0 - k);
                turn[1] = turned;
            }
            if i == 4 && t > TURNS {
                let k = span(t, TURNS, EDGE - TURNS);
                turn = [-k * k * PI / 2.0, 0.0, turn[2] * (1.0 - k)];
                big = lerp(1.0, 1.9, k * k);
                at = [lerp(x, x * 0.72, k * k), ROW * (1.0 - k), 0.0];
            } else if t > EDGE - 0.10 {
                // The last one going by takes them with it.
                let falls = (t - EDGE + 0.10 - (3 - i.min(3)) as f32 * 0.05).max(0.0);
                at = [at[0] - falls * 120.0, at[1] + falls * falls * 1400.0, falls * 200.0];
                turn[2] -= falls * (1.2 + news.chance(75 + i as u32) * 2.0);
            }
            self.day(s, eye, at, turn, big, (news.days[i], cap), dance, found);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn day(&self, s: &mut Stage, eye: &Eye, at: [f32; 3], turn: [f32; 3], big: f32, (day, cap_of_all): (&str, f32), dance: Dance, found: &Found) {
        let card = eye.card(at, turn, big);
        let (w, h) = CARD;
        let body = Path::round(-w / 2.0, -h / 2.0, w, h, 11.0);
        // On its way over, it's its back that's seen: nothing's on that.
        let (p, q, r) = (card.at((0.0, 0.0)), card.at((1.0, 0.0)), card.at((0.0, 1.0)));
        let front = (q.0 - p.0) * (r.1 - p.1) - (q.1 - p.1) * (r.0 - p.0) > 0.0;
        if turn == [0.0, 0.0, turn[2]] && at[2] == 0.0 {
            s.fill(&body, &eye.card([at[0] + 6.0, at[1] + 9.0, 0.0], turn, big), faint([12, 40, 88], 0.30));
        }
        s.fill(&body.moved(&Map::shift(0.0, 3.5)), &card, [168, 172, 186]);
        if !front {
            s.fill(&body, &card, lit(BLUE, -0.18));
            s.fill(&Path::round(-w / 2.0 + 7.0, -h / 2.0 + 7.0, w - 14.0, h - 14.0, 6.0), &card, BLUE);
            return;
        }
        let (top, low) = (card.at((-30.0, -75.0)), card.at((30.0, 75.0)));
        s.fill(&body, &card, Paint::Along(top, low, &[(0.0, [255, 254, 250]), (0.6, [246, 243, 234]), (1.0, [226, 224, 222])]));
        let head = Path::round(-w / 2.0 + 5.0, -h / 2.0 + 5.0, w - 10.0, 27.0, 7.0);
        s.fill(&head, &card, BLUE);
        if s.small() {
            s.fill(&Path::circle((0.0, 14.0 - dance.up * 20.0), 36.0), &card, YELLOW);
            return;
        }
        let (word, cap) = look::fitted(&MAGNET, day, 13.5, 8.0, w - 18.0, 0.0);
        let cap = cap.min(cap_of_all);
        let say = |s: &mut Stage, w: &Word, y: f32, cap: f32, c: Rgb| s.fill(&w.path().moved(&Map([cap, 0.0, -w.wide * cap / 2.0, 0.0, cap, y - cap / 2.0])), &card, c);
        say(s, &word, -h / 2.0 + 18.5, cap, [255, 253, 246]);
        let (y, size) = (5.0 - dance.up * 8.0, 37.0);
        let (sin, cos) = dance.turn.sin_cos();
        let (wide, tall) = (size * (1.0 + dance.flat * 0.7), size * (1.0 - dance.flat));
        let put = |dx: f32, dy: f32| Map([cos * wide, -sin * wide, dx, sin * tall, cos * tall, dy]);
        match &self.tin.shone {
            // As it goes over, its thickness is seen.
            Some(sheet) if turn[0] == 0.0 => {
                let far = 240.0 / 236.0;
                s.fill(&self.tin.rays.moved(&put(2.5 + dance.up, y + 4.0 + dance.up * 5.0)), &card, faint([60, 40, 60], 0.28 - dance.up * 0.08));
                let spun = eye.card(card.place((0.0, y)), [turn[0], turn[1], turn[2] + dance.turn], big);
                s.cut(&self.tin.rays.moved(&Map::scale(wide, tall)), sheet, [-far * wide, -far * tall, far * wide * 2.0, far * tall * 2.0], &spun, How::Over, 1.0);
            }
            _ => self.tin.shine(s, eye, card.place((0.0, y)), [turn[0], turn[1], turn[2] + dance.turn], size * big),
        }
        let (word, cap) = look::fitted(&MAGNET, &t::WEATHER_TEMPO.with(&[("n", &found.tempo)]), 15.0, 8.0, w - 16.0, 0.0);
        say(s, &word, h / 2.0 - 19.0, cap, RED);
    }
}

impl Show for Weather {
    fn can(&self, news: &News) -> bool {
        news.tempo.is_some_and(|t| t.is_finite() && t >= 1.0) && news.bands.iter().any(|b| *b > 0.1)
    }

    fn span(&self, _: &News) -> Span {
        Span { before: BEFORE, after: AFTER, covers: (GONE, EDGE) }
    }

    fn draw(&mut self, s: &mut Stage, _: &mut Camera, t: f32, news: &News) {
        let covered = self.span(news).covered(t);
        if !(-BEFORE..AFTER).contains(&t) {
            return;
        }
        if !covered {
            self.video.take(s);
        }
        self.find(s.small(), t, news);
        self.last = t;
        // The land's made while the video's going down, a little of it in each picture; and then the letters that are wanted next.
        let begins = -BEFORE + 0.10;
        if let Some(found) = &mut self.found {
            found.land.make(span(t, begins, RISES - begins));
            let wide = s.w + (SPARE * s.k) as usize + 1;
            if found.sky.wide != wide {
                found.sky = Sky::new(wide, s.k, found.seed);
            }
            found.sky.paint(if s.small() { AFTER } else { t });
            // And the counters, one a picture; all there are left, if it's time for them.
            if !s.small() && t > begins + 0.1 {
                (0..if t < COUNTERS { 1 } else { TOWNS.len() }).for_each(|_| found.plate());
            }
        }
        if t > 0.0 && !s.small() {
            match self.warmed {
                n @ 0..5 => drop(word(look::cast_for(news.days[n], &MAGNET), news.days[n], 0.0)),
                _ => self.letters(1),
            }
            self.warmed += 1;
        }
        let slapped = self.found.as_ref().map_or([0.0; 2], |f| f.slaps);
        // Whatever's slapped down, the camera feels it.
        let jolt = |at: f32, much: f32| if t > at { rung(t - at, 9.0, 9.0) * much } else { 0.0 };
        let map = self.found.as_ref().filter(|_| !s.small()).map_or(MAP, Found::over);
        let mut view = START.to(map, smooth(span(t, DOWN - 0.05, 1.45)));
        view.x += (t - 1.5) * DRIFTS;
        view.look = -(view.x) / 640.0 * smooth(span(t, 0.0, 1.0));
        let leaves = smooth(span(t, LEAVES, 0.95));
        // It's seen high enough up for the counters to be in title safe; but the higher the L stands the lower, so that its top's clear of the cards.
        let stands = self.found.as_ref().map_or(0.0, |f| f.land.stands[0]);
        let (_, z, tall) = STANDS[0];
        let top = FAR.level + ZOOM * (FAR.high - stands - tall) / (z - FAR.z);
        let (big, raised) = board(s.small());
        let clear = s.middle().1 - raised + (ROW + CARD.1 / 2.0) * big + 10.0;
        let rises = self.found.as_ref().filter(|_| !s.small()).map_or(0.0, |f| (f.foot() - LOWEST).max(0.0));
        view = view.to(View { x: (t - 4.5) * DRIFTS, level: FAR.level - (top - clear).clamp(-20.0, rises), ..FAR }, leaves);
        let shaken = jolt(slapped[0], 4.0) + jolt(slapped[1], 3.0) + jolt(DOWN, 7.0) + jolt(DOWN_AT[0], 9.0) + jolt(DOWN_AT[1], 7.0);
        let up = 1.0 - past(span(t, RISES, 0.92), 0.9);
        let shadows = DOWN_AT.map(|at| (span(t, at - DROP, DROP) * 256.0) as u32);
        let eye = View { level: view.level + shaken, ..view }.eye(s.wide() / 2.0);
        let front = before(s, (big, raised));
        {
            let Some(found) = &self.found else { return };
            self.seen.show(s, (&found.land, &found.sky, &self.paints), &view, shaken, State { sea: up * (TOP + 6.0), shadows, t });
            if t < GONE {
                // It goes over backwards: slowly, and then not.
                let k = span(t, -BEFORE, DOWN + BEFORE);
                let mut over = PI / 2.0 * k.powf(2.3);
                if t > DOWN {
                    over = PI / 2.0 - (rung(t - DOWN, 3.2, 9.0).abs() * 0.05) * f32::from(t > DOWN + 0.03);
                }
                let (sin, cos) = over.sin_cos();
                let card = eye.card([0.0, -240.0 * cos, 240.0 * sin], [-over, 0.0, 0.0], 1.0);
                self.video.lay(s, &card, (640.0, 480.0), span(t, DOWN + 0.10, GONE - DOWN - 0.10));
                splash(s, &eye, t - DOWN);
            }
            found.isobars(s, &eye, &view, span(t, 0.75, 0.5), t, news);
            // The counters are on the shore, and the letters inland of them.
            found.stood(s, &eye, t, 1.0 - leaves, &self.tin, news);
            found.counters(s, &eye, t, 1.0 - span(t, LEAVES - 0.1, 0.25), news);
        }
        self.heading(s, &front, t, (t - EDGE).max(0.0), news);
        if let Some(found) = &self.found {
            self.days(s, &front, t, news, found);
        }
        if t >= EDGE {
            // The other side of the last card's the video, as big as the picture before it's flat on.
            let k = span(t, EDGE, AFTER - 0.06 - EDGE);
            let grown = past(k, 0.7);
            let x = 2.0 * (CARD.0 + GAP) * 0.72 * big;
            let card = before(s, (1.0, 0.0)).card([lerp(x, 0.0, out(k)), lerp(-raised, 0.0, out(k)), 0.0], [PI / 2.0 * (1.0 - out(k)), 0.0, 0.0], 1.0);
            self.video.lay(s, &card, (lerp(CARD.0 * 1.9 * big, 640.0, grown), lerp(CARD.1 * 1.9 * big, 480.0, grown)), 0.0);
        }
        s.develop();
    }
}

/// What a picture makes of the sea it's come down on, `t` seconds since.
fn splash(s: &mut Stage, eye: &Eye, t: f32) {
    if !(0.0..0.9).contains(&t) {
        return;
    }
    // Froth: its edges are as ragged as it's old, each strand of it further out than the one before.
    let edge = |far: f32, who: u32| -> Vec<[f32; 3]> {
        let (w, h) = (640.0 + far * 2.0, 480.0 + far * 2.0);
        const MANY: u32 = 260;
        (0..MANY)
            .map(|i| {
                let mut along = i as f32 / MANY as f32 * (w + h) * 2.0;
                let (mut x, mut z, mut out) = (0.0, 0.0, (0.0, -1.0));
                for (dx, dz, long) in [(1.0, 0.0, w), (0.0, 1.0, h), (-1.0, 0.0, w), (0.0, -1.0, h)] {
                    let go = along.clamp(0.0, long);
                    (x, z) = (x + dx * go, z + dz * go);
                    if along > 0.0 {
                        out = (dz, -dx);
                    }
                    along -= long;
                }
                // In broad tongues, with finer ones on those.
                let tongue = |each: u32, who: u32| {
                    let (n, k) = (i / each, smooth((i % each) as f32 / each as f32));
                    lerp(chance(n, who), chance((n + 1) % MANY.div_ceil(each), who), k) - 0.5
                };
                let much = (tongue(9, who) * 1.3 + tongue(3, who + 40) * 0.7) * (7.0 + far * 0.8);
                [x - w / 2.0 + out.0 * much, 0.0, z - far + out.1 * much]
            })
            .collect()
    };
    let mut froth = Path::default();
    for n in 0..3u32 {
        let far = out((t - n as f32 * 0.07) / 0.7) * (112.0 - n as f32 * 30.0);
        for (points, back) in [(edge(far, 210 + n), false), (edge(far - 2.0 - 20.0 * (1.0 - t), 220 + n), true)] {
            let mut run = Vec::new();
            eye.run(points.into_iter(), &mut run);
            if back {
                run.reverse();
            }
            froth.runs.push(run);
        }
    }
    let left = 1.0 - t / 0.9;
    s.fill(&froth, &Map::ID, faint([240, 252, 250], 0.85 * left));
    // The mist over that; and what it threw up, in spouts all round it: each a cloud of it, going up and falling back, and its drops.
    if !s.small() {
        s.glow.fill(&froth, &Map::ID, [0.42 * left, 0.48 * left, 0.52 * left]);
    }
    let mut drops = Path::default();
    for n in 0..SPOUTS {
        let c = |i: u32| chance(n, 200 + i);
        // Round it, evenly but for a little: along its far side, its two others, and what's nearest us.
        let at = (n as f32 + c(0)) / SPOUTS as f32 * 4.0;
        let k = at.fract();
        let (x, z, dx, dz) = match at as u32 {
            0 => (k * 640.0 - 320.0, 480.0, 0.0, 1.0),
            1 => (320.0, 480.0 * k, 1.0, 0.0),
            2 => (-320.0, 480.0 * k, -1.0, 0.0),
            _ => (k * 640.0 - 320.0, 0.0, 0.0, -0.6),
        };
        let (fast, high) = (50.0 + c(1) * 90.0, 170.0 + c(2) * c(2) * 430.0);
        if !s.small()
            && let Some((p, near)) = eye.point([x + dx * fast * t * 0.7, -(high * 0.62 * t - 560.0 * t * t).max(0.0) - 6.0, z + dz * fast * t * 0.7])
        {
            let light = 0.62 * smooth(t / 0.05) * (1.0 - t / 0.62).max(0.0);
            s.glow.spot(p, (20.0 + c(3) * 16.0 + t * 90.0) * near, [light * 0.88, light * 0.96, light]);
        }
        for i in 0..11u32 {
            let c = |j: u32| chance(n * 64 + i, 300 + j);
            let high = high * (0.55 + 0.6 * c(0));
            let up = |t: f32| high * t - 900.0 * t * t;
            let (sx, sz) = (dx * fast + (c(1) - 0.5) * 130.0, dz * fast + (c(2) - 0.5) * 130.0);
            let seen = |t: f32| eye.point([x + (c(3) - 0.5) * 14.0 + sx * t, -up(t), z + sz * t]);
            if up(t) <= 0.0 {
                continue;
            }
            // Each as long as it's gone while the shutter was open.
            if let (Some((p, near)), Some((q, _))) = (seen(t), seen((t - 0.012).max(0.0))) {
                let r = (0.55 + c(4).powi(4) * 2.1) * near;
                let (vx, vy) = ((p.0 - q.0) / 2.0, (p.1 - q.1) / 2.0);
                let (mx, my) = (p.0 - vx, p.1 - vy);
                drops.runs.extend(Path::of((0..8).map(|i| i as f32 / 8.0 * TAU).map(|a| a.sin_cos()).map(|(s, c)| (mx + c * r + vx * (c * vx + s * vy).signum(), my + s * r + vy * (c * vx + s * vy).signum())).collect()).runs);
            }
        }
    }
    s.fill(&drops, &Map::ID, faint([250, 254, 252], 0.92));
}

/// How many spouts there are round a picture that's come down.
const SPOUTS: u32 = 84;
