//! LONG INTRO: the picture on a karaoke disc, and whoever's up next, standing in front of it.
//!
//! The disc's lettering cuts, on the frame. The lake drifts, through a star filter and a soft one. The singer, whose back's to us, eases: nothing
//! of theirs starts or stops at once, the fringe least of all. Four dots count them in, and four more follow. For a moment all that moves is an
//! eye; then the hand that was up there goes on to their hair.
//!
//! The name's on the pedal boat, where a hire boat's number goes. It's a silhouette with an edge to it, never a portrait: whose turn it is
//! changes with the hair.

use std::f32::consts::{PI, TAU};

use super::super::live::Camera;
use super::super::look::{self, logo};
use super::super::show::{Board, Today, UP};
use crate::feed::fonts::{Cast, Cut, NORMAL};
use crate::feed::motion::ease::{chance, lerp, past, smooth, span, wiggle};
use crate::feed::motion::ink::{Path, put};
use crate::feed::motion::sheet::{Sheet, clouds};
use crate::feed::motion::{How, Paint, Stage, TALL, along, faint, light};
use crate::feed::pic::{Rgb, mix};
use crate::feed::safe;
use crate::feed::shape::{Map, P};
use crate::lang::ph1 as t;

/// The lettering's edge, and what it's sung over in.
const EDGE: Rgb = [26, 63, 176];
const SUNG: Rgb = [55, 208, 255];
const LETTER: Rgb = [255, 255, 255];

/// Where the water ends, and where the sun is.
const SHORE: f32 = 236.0;
const SUN: P = (224.0, 170.0);
const SUN_R: f32 = 40.0;
/// How big it is on a set.
const SUN_SMALL: f32 = 62.0;

/// From the far shore up to the top.
const SKY: &[(f32, Rgb)] = &[(0.0, [255, 214, 130]), (0.09, [255, 178, 82]), (0.24, [247, 141, 58]), (0.42, [234, 94, 96]), (0.62, [186, 62, 122]), (0.82, [122, 42, 106]), (1.0, [66, 28, 92])];

static LYRIC: Cast = Cast { role: "the karaoke disc's words", cuts: &[Cut::new("Arial", 900, NORMAL), Cut::new("Segoe UI", 900, NORMAL), Cut::new("Arial", 700, NORMAL)], track: 0.0 };

// --- The lake --------------------------------------------------------------------------------------------------------------------------------

/// The clouds' tile at a place, run together between its points.
fn fog(x: f32, y: f32) -> f32 {
    let tile = clouds();
    let (iu, iv) = (x.floor(), y.floor());
    let (fu, fv) = (x - iu, y - iv);
    let (iu, iv) = (iu as i32 as usize, iv as i32 as usize);
    let at = |i: usize, j: usize| tile[(iv.wrapping_add(j) & 255) * 256 + (iu.wrapping_add(i) & 255)];
    lerp(lerp(at(0, 0), at(1, 0), fu), lerp(at(0, 1), at(1, 1), fu), fv)
}

fn blend(a: [f32; 3], b: [f32; 3], k: f32) -> [f32; 3] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k)
}

/// How high the hills on the far shore are at `x`, the furthest of them first.
fn hills(x: f32) -> [f32; 3] {
    let n = |f: f32, o: f32| (x * f + o).sin();
    // They part where the sun goes down.
    let gap = 1.0 - (-((x - SUN.0) / 96.0).powi(2)).exp();
    [
        15.0 + 33.0 * gap + (7.0 * n(0.021, 0.4) + 4.0 * n(0.047, 2.0) + 1.5 * n(0.13, 1.0)) * (0.3 + 0.7 * gap),
        8.0 + 25.0 * (1.0 - (-((x - SUN.0 - 26.0) / 150.0).powi(2)).exp()) + 5.0 * n(0.033, 4.1) * gap + 2.0 * n(0.083, 0.3),
        5.0 + 13.0 * (1.0 - (-((x - SUN.0 + 34.0) / 210.0).powi(2)).exp()) + 1.6 * n(0.31, 0.0) + 1.3 * n(0.77, 1.0) + 0.9 * n(1.63, 2.0),
    ]
}

/// The sky and what's on the far shore, down to the water, `who` for its clouds: blue first. A set's sun is bigger, and hasn't a lens in front of
/// it.
fn sky(w: usize, k: f32, small: bool, who: u32) -> Vec<[u8; 4]> {
    let sun = if small { SUN_SMALL } else { SUN_R };
    let rows = (SHORE * k).round() as usize;
    let (ox, oy) = (chance(who, 3) * 256.0, chance(who, 4) * 256.0);
    // What has no edges, at every other place.
    let (few, wide) = (rows.div_ceil(2) + 1, w.div_ceil(2) + 1);
    let mut air = Vec::with_capacity(few * wide);
    for j in 0..few {
        let y = (j as f32 * 2.0 + 0.5) / k;
        let up = ((SHORE - y) / SHORE).clamp(0.0, 1.0);
        for i in 0..wide {
            let x = (i as f32 * 2.0 + 0.5) / k;
            let (dx, dy) = (x - SUN.0, y - SUN.1);
            let base = along(SKY, (up + 0.035 * (dx / 320.0).powi(2)).min(1.0)).map(f32::from);
            // It's lighter all round the sun, and further along than up.
            let near = (-(dx / 210.0).powi(2) - (dy / 110.0).powi(2)).exp();
            let mut c = blend(base, [255.0, 196.0, 104.0], near * 0.55);
            // Long clouds, flatter and closer together the lower they are, lit from under where they're near the sun.
            let v = 130.0 / (up + 0.42);
            let u = (x - 320.0) * (0.10 + 0.13 / (up + 0.35)) + ox;
            let warp = fog(u * 0.9 + 40.0, v * 1.3 + oy) - 0.5;
            let thick = |v: f32| smooth((fog(u * 0.62 + warp * 16.0, v * 1.55 + oy + warp * 10.0) * 0.72 + fog(u * 1.9 + 90.0, v * 4.1 + oy) * 0.28 - 0.47) * 3.4);
            let (here, under) = (thick(v), thick(v + 3.2));
            if here > 0.0 {
                let heat = (-(dx / 260.0).powi(2) - (dy / 150.0).powi(2)).exp();
                c = blend(c, blend([112.0, 44.0, 112.0], [226.0, 92.0, 88.0], heat), here * (0.62 - 0.25 * near));
                c = blend(c, blend([244.0, 120.0, 140.0], [255.0, 226.0, 150.0], heat), ((here - under).max(0.0) * 1.5).min(0.85));
            }
            air.push((c, near));
        }
    }
    let shore: Vec<[f32; 3]> = (0..w).map(|i| hills((i as f32 + 0.5) / k)).collect();
    let mut out = Vec::with_capacity(w * rows);
    for j in 0..rows {
        let y = (j as f32 + 0.5) / k;
        let (top, low, fy) = (&air[j / 2 * wide..][..wide], &air[(j / 2 + 1) * wide..][..wide], (j % 2) as f32 * 0.5);
        for (i, shore) in shore.iter().enumerate() {
            let x = (i as f32 + 0.5) / k;
            let (n, fx) = (i / 2, (i % 2) as f32 * 0.5);
            let mut c = blend(blend(top[n].0, top[n + 1].0, fx), blend(low[n].0, low[n + 1].0, fx), fy);
            // The sun itself: no edge to speak of at the bottom of it, where there's most air in the way.
            let (dx, dy) = (x - SUN.0, y - SUN.1);
            let far = dx.hypot(dy);
            if far < sun + 130.0 {
                let disc = smooth((sun - far) * k.min(1.0) / 2.2 + 0.5);
                let low = ((dy / sun) * 0.5 + 0.5).clamp(0.0, 1.0);
                c = blend(c, blend([255.0, 252.0, 226.0], [255.0, 226.0, 140.0], low), disc);
                let halo = (-((far - sun).max(0.0) / 26.0)).exp() * (1.0 - disc);
                c = blend(c, [255.0, 232.0, 158.0], halo * 0.62);
            }
            // The hills, each paler for the air before it.
            let high = SHORE - y;
            for (n, hill) in shore.iter().enumerate() {
                let there = smooth((hill - high) * k + 0.5);
                if there > 0.0 {
                    let own = [[214.0, 92.0, 104.0], [146.0, 54.0, 104.0], [74.0, 28.0, 74.0]][n];
                    let mist = [0.62, 0.42, 0.20][n] * top[i / 2].1 + (1.0 - high / 60.0).clamp(0.0, 1.0) * [0.30, 0.22, 0.06][n];
                    c = blend(c, blend(own, [255.0, 176.0, 98.0], mist.min(0.9)), there);
                }
            }
            // The lens spreads it over everything round it.
            let k = (1.0 - (far / 165.0).powi(2)).max(0.0).powi(2) * if small { 0.0 } else { 0.36 };
            c = std::array::from_fn(|i| 255.0 - (255.0 - c[i]) * (-k * [1.25, 0.55, 0.16][i]).exp());
            // A step of a gradient's roughened, so that it doesn't show.
            let speck = chance(i as u32, j as u32 + 9000) - 0.5;
            out.push([2, 1, 0, 3].map(|n| if n == 3 { 255 } else { (c[n] + 0.5 + speck).clamp(0.0, 255.0) as u8 }));
        }
    }
    out
}

/// How many times as fine the ripples are along as they are down.
const FINER: usize = 4;

/// How a patch of water tilts, along and away, in 1024ths: 256 rows of it, and the same past its edges.
fn ripples() -> Vec<[i16; 2]> {
    let mut slopes = vec![[0.0f32; 2]; 65536];
    for i in 0..44u32 {
        let long = 3.0 + 60.0 * (i as f32 / 43.0).powf(1.5);
        // Most of them come towards us.
        let a = PI / 2.0 + (chance(i, 61) - 0.5) * 1.7;
        let (kx, ky) = ((long * a.cos()).round(), (long * a.sin()).round());
        let (l, much) = (kx.hypot(ky).max(1.0), 64.0 / (1.0 + long * 0.07));
        let (x_much, y_much) = (kx / l * much, ky / l * much);
        // A wave of what's along and what's away together is the one's by the other's.
        let round = |by: f32, at: f32| -> Vec<(f32, f32)> { (0..256).map(|n| (n as f32 / 256.0 * TAU * by + at).sin_cos()).collect() };
        let (xs, ys) = (round(kx, chance(i, 62) * TAU), round(ky, 0.0));
        for (row, (sy, cy)) in slopes.as_chunks_mut::<256>().0.iter_mut().zip(ys) {
            for (o, (sx, cx)) in row.iter_mut().zip(&xs) {
                let c = cx * cy - sx * sy;
                o[0] += c * x_much;
                o[1] += c * y_much;
            }
        }
    }
    let mut out = Vec::with_capacity(65536 * FINER);
    for row in slopes.as_chunks::<256>().0 {
        for (i, a) in row.iter().enumerate() {
            let b = row[(i + 1) & 255];
            out.extend((0..FINER).map(|n| [0, 1].map(|c| (lerp(a[c], b[c], n as f32 / FINER as f32) * 16.0).clamp(-8000.0, 8000.0) as i16)));
        }
    }
    out
}

/// What's kept for a size of picture.
struct Shot {
    w: usize,
    h: usize,
    who: u32,
    sky: Vec<[u8; 4]>,
    /// How many pixels at a time water's worked out for, and the sky as it has it, as much smaller each way: how wide that is, and all of it.
    each: usize,
    mirror: (usize, Vec<[u8; 4]>),
}

/// `sky` as it's seen in water that's never quite flat: softer, up and down. And `each` times smaller each way, which is as fine as the water's
/// going to be, and that much less to fetch it from.
fn mirrored(sky: &[[u8; 4]], w: usize, k: f32, each: usize) -> (usize, Vec<[u8; 4]>) {
    let (wide, rows) = (w.div_ceil(each), (sky.len() / w.max(1)).div_ceil(each));
    let sum = |i: usize| {
        let (x, y) = (i % wide * each, i / wide * each);
        let mut all = [0i32; 3];
        for n in 0..each * each {
            let p = sky.get((y + n / each) * w + (x + n % each).min(w - 1)).or(sky.last()).copied().unwrap_or_default();
            (0..3).for_each(|c| all[c] += i32::from(p[c]));
        }
        all
    };
    let small: Vec<[i32; 3]> = (0..rows * wide).map(sum).collect();
    // A row of sums, moved down a row at a time.
    let r = (4.0 * k / each as f32).round() as usize;
    let row = |y: usize| small[y.min(rows.saturating_sub(1)) * wide..].iter().take(wide);
    let mut sums = vec![[0i32; 3]; wide];
    for y in 0..=2 * r {
        sums.iter_mut().zip(row(y.saturating_sub(r))).for_each(|(s, p)| (0..3).for_each(|i| s[i] += p[i]));
    }
    let mut out = Vec::with_capacity(small.len());
    for y in 0..rows {
        let all = ((2 * r + 1) * each * each) as i32;
        out.extend(sums.iter().map(|s| [(s[0] / all) as u8, (s[1] / all) as u8, (s[2] / all) as u8, 255]));
        for ((s, gone), come) in sums.iter_mut().zip(row(y.saturating_sub(r))).zip(row(y + r + 1)) {
            (0..3).for_each(|i| s[i] += come[i] - gone[i]);
        }
    }
    (wide, out)
}

/// The karaoke disc's board.
pub(in super::super) struct Intro {
    shot: Option<Shot>,
    /// The boat, once there's been one.
    swan: Option<Sheet>,
    /// Whoever's next, before there's any light on them.
    figure: Stage,
    /// Room for what was where a shadow's going.
    under: Vec<[u8; 4]>,
    ripples: Vec<[i16; 2]>,
    /// How a row of the water's tilted, and what color it is, for as long as it's being drawn.
    tilts: Vec<[i16; 2]>,
    row: Vec<[u8; 4]>,
    /// How far in from its edges what's in a row of the figure is, and in the one before it, on the sun's side and on the other.
    far: [Vec<f32>; 4],
    /// The words, as set last.
    lyric: Option<Lyric>,
}

pub(in super::super) fn new(_small: bool) -> Intro {
    Intro { shot: None, swan: None, figure: Stage::new(1, 1), under: Vec::new(), ripples: ripples(), tilts: Vec::new(), row: Vec::new(), far: Default::default(), lyric: None }
}

/// Which way the water's tilted along one row of it, along and away, every `apart` units: `d` under the shore.
fn tilts(ripples: &[[i16; 2]], out: &mut [[i16; 2]], d: f32, t: f32, apart: f32) {
    // How many of the ripples' points a unit is here, along and away: more the further off it is, as far as it can be told.
    let along = 0.34 + 62.0 / (d + 74.0);
    let line = if d < 120.0 { d * 2.3 } else { 276.0 + 58880.0 * (1.0 / 160.0 - 1.0 / (d + 40.0)) };
    let (step, from) = (along * apart, -SUN.0 * along);
    const WIDE: usize = 256 * FINER;
    let at = |s: f32| (s * 256.0 * FINER as f32) as i64 as i32;
    let (mut u1, v1, du1) = (at(from + 20.0 + t * 2.0), (line - t * 9.0).rem_euclid(256.0) as usize, at(step));
    let (mut u2, v2, du2) = (at(from * 0.43 + 77.0 - t * 5.0), (line * 0.56 + 31.0 - t * 14.0).rem_euclid(256.0) as usize, at(step * 0.43));
    let row = |v: usize| ripples.get((v & 255) * WIDE..).and_then(|r| r.first_chunk::<WIDE>());
    let (Some(r1), Some(r2)) = (row(v1), row(v2)) else { return };
    for o in out {
        let (a, b) = (r1[(u1 >> 8) as usize & (WIDE - 1)], r2[(u2 >> 8) as usize & (WIDE - 1)]);
        (u1, u2) = (u1.wrapping_add(du1), u2.wrapping_add(du2));
        *o = [a[0] + b[0], a[1] + b[1]];
    }
}

impl Intro {
    /// The lake at `t`: the sky, and the sky again in the water, and the boat's under it, where it is.
    fn lake(&mut self, s: &mut Stage, t: f32, boat: Option<P>) {
        let Some(shot) = &self.shot else { return };
        let (w, h, k) = (s.w, s.h, s.k);
        let (rows, each) = (shot.sky.len() / w.max(1), shot.each);
        let (across, mirror) = (shot.mirror.0, shot.mirror.1.as_slice());
        let px = s.pixels_mut().as_chunks_mut::<4>().0;
        px[..shot.sky.len()].copy_from_slice(&shot.sky);
        self.tilts.resize(w.div_ceil(each) + 1, [0; 2]);
        self.row.resize(w.div_ceil(each) + 1, [0; 4]);
        for j in rows..h {
            let y = (j as f32 + 0.5) / k;
            let d = y - SHORE;
            // Nearer than this its ripples are taller than a row: every other one's halfway from the one before it to the one after.
            let skips = |j: usize| each > 1 && (j as f32 + 0.5) / k - SHORE > 30.0 && (j - rows) % 2 == 1 && j + 1 < h;
            if skips(j) {
                continue;
            }
            let Some((above, row)) = px.get_mut(..(j + 1) * w).map(|px| px.split_at_mut(j * w)) else { return };
            tilts(&self.ripples, &mut self.tilts, d, t, each as f32 / k);
            // What it throws back is from as far up as this is down, give or take how it tilts, and more so the nearer it is: in the mirror's
            // own pixels, and 65536ths of one for each step it's tilted.
            let less = k / each as f32;
            let by = [3.0 + d * 0.13, 3.0 + d.min(40.0) * 0.40 + d * 0.30].map(|v| (v * TILT * less * 16.0 * 65536.0) as i32);
            let middle = ((SHORE - d * 0.80 - 2.0 - d.min(14.0)) * less * 65536.0) as i32;
            // Only what's by the shore has the trees in it.
            let lowest = (((SHORE - d.min(17.0)) * k) as i32 / each as i32 - 1).clamp(0, rows as i32);
            let depth = (d / 250.0).clamp(0.0, 1.0);
            let keep = ((0.95 - 0.40 * depth) * 256.0) as u32;
            let deep = [78.0, 22.0, 52.0].map(|c: f32| (c * (0.30 + 0.35 * depth) * (0.42 * depth + 0.07) * 256.0) as u32);
            // Two of its colors at a time, eight bits of room over each.
            let (deep_two, deep_one) = (deep[0] | deep[2] << 16, deep[1]);
            for ((p, tilt), x) in self.row.iter_mut().zip(&self.tilts).zip(0i32..) {
                let x = (x + ((i32::from(tilt[0]) * by[0]) >> 16)).clamp(0, across as i32 - 1);
                let y = ((middle - i32::from(tilt[1]) * by[1]) >> 16).clamp(0, lowest);
                let c = mirror.get(y as usize * across + x as usize).map_or(0, |c| u32::from_le_bytes(*c));
                let two = (((c & 0xff_00ff) * keep + deep_two) >> 8) & 0xff_00ff;
                let one = (((c >> 8) & 0xff) * keep + deep_one) & 0xff00;
                *p = (two | one | 0xff00_0000).to_le_bytes();
            }
            if each == 2 {
                // And halfway from each to the next.
                for (two, (a, b)) in row.chunks_mut(2).zip(self.row.iter().zip(self.row.iter().skip(1))) {
                    for (p, by) in two.iter_mut().zip([0, 1]) {
                        *p = std::array::from_fn(|i| ((u16::from(a[i]) * (2 - by) + u16::from(b[i]) * by) >> 1) as u8);
                    }
                }
            } else {
                row.iter_mut().zip(&self.row).for_each(|(p, c)| *p = *c);
            }
            if let (Some(at), Some(swan)) = (boat, &self.swan) {
                upside_down(row, swan, at, &self.tilts, each, y, k);
            }
            if j > rows && skips(j - 1) && above.len() >= 2 * w {
                let (before, skipped) = above[(j - 2) * w..].split_at_mut(w);
                for ((p, a), b) in skipped.as_flattened_mut().iter_mut().zip(before.as_flattened()).zip(row.as_flattened()) {
                    *p = (u16::from(*a) + u16::from(*b)).div_ceil(2) as u8;
                }
            }
        }
    }
}

/// How far off what's in the water is for each step it's tilted, a unit up from it.
const TILT: f32 = 1.0 / 64.0 / 2.6 / 256.0;

/// The boat upside down in a row of the water, `y` down the picture: going to pieces the further down it is.
fn upside_down(row: &mut [[u8; 4]], swan: &Sheet, (bx, by): P, tilts: &[[i16; 2]], each: usize, y: f32, k: f32) {
    let (w, under) = (row.len(), y - by);
    if !(0.0..SWAN[3] * 0.9).contains(&under) {
        return;
    }
    let (from, to) = (((bx + SWAN[0] - 14.0) * k).max(0.0) as usize, (((bx + SWAN[0] + SWAN[2] + 14.0) * k).max(0.0) as usize).min(w));
    // In 65536ths of a point of its picture, and of what shows, in 256ths.
    let much = ((0.80 - 0.45 * under / (SWAN[3] * 0.9)) * 256.0) as i32;
    let fine = |v: f32| (v * FINE * 65536.0) as i32;
    let (left, step) = (fine((from as f32 + 0.5) / k - bx - SWAN[0]), fine(1.0 / k));
    let (down, by) = (fine(-under / 0.86 - 1.0 - SWAN[1]), [0.16, 0.24].map(|v| fine((2.0 + under * v) * TILT * 16.0)));
    for (n, p) in (0i32..).zip(row.get_mut(from..to).unwrap_or_default()) {
        let at = from + n as usize;
        let (Some(a), Some(b)) = (tilts.get(at / each), tilts.get(at.div_ceil(each))) else { continue };
        let tilt = [0, 1].map(|i| (i32::from(a[i]) + i32::from(b[i])) >> 1);
        let x = (left + step * n + tilt[0] * by[0]) >> 16;
        let y = (down - tilt[1] * by[1]) >> 16;
        if x < 0 || y < 0 || x as usize >= swan.w {
            continue;
        }
        let Some(c) = swan.px.get(y as usize * swan.w + x as usize) else { continue };
        let there = i32::from(c[3]) * much / 255;
        for n in 0..3 {
            let was = i32::from(p[n]);
            p[n] = (was + (i32::from(c[n]) * 220 / 256 - was) * there / 256) as u8;
        }
    }
}

// --- The boat ------------------------------------------------------------------------------------------------------------------------------

/// The boat's box about the middle of where it meets the water: left, top, how wide and how tall.
const SWAN: [f32; 4] = [-104.0, -136.0, 212.0, 150.0];
/// And no more of that than it's in.
const ROUND_IT: [P; 16] = [(-104.0, -62.0), (-90.0, -64.0), (-60.0, -50.0), (-48.0, -74.0), (30.0, -74.0), (44.0, -58.0), (46.0, -112.0), (58.0, -130.0), (90.0, -130.0), (108.0, -108.0), (108.0, -98.0), (84.0, -98.0), (92.0, -50.0), (88.0, 6.0), (-84.0, 6.0), (-98.0, -30.0)];
/// How many points of its picture a unit is.
const FINE: f32 = 2.0;

/// What `draw` draws in the top left `w` by `h` of a picture `fine` pixels a unit, to be laid over others.
fn kept(w: usize, h: usize, fine: f32, draw: impl Fn(&mut Stage)) -> Sheet {
    // On black and on white: what's the same on both is all there, and how far apart they are is how much shows through.
    let two = [[0; 3], [255; 3]].map(|under| {
        let mut s = Stage::new(w, ((TALL * fine) as usize).max(h));
        s.ground(under);
        draw(&mut s);
        s
    });
    let [black, white] = [0, 1].map(|i| two[i].pixels().as_chunks::<4>().0);
    Sheet::new(w, h, |x, y| {
        let (b, w) = (black[y * w + x], white[y * w + x]);
        let there = 255 - u32::from(w[1].saturating_sub(b[1]));
        ([2, 1, 0].map(|c| (u32::from(b[c]) * 255 / there.max(1)).min(255) as u8), there as f32 / 255.0)
    })
}

/// A swan, for two, with pedals: hired by the half hour, white once. It's drawn once, with the sun behind it.
fn hired() -> Sheet {
    kept((SWAN[2] * FINE) as usize, (SWAN[3] * FINE) as usize, 1.0, |s| swan(s, &put(-SWAN[0] * FINE, -SWAN[1] * FINE, FINE, 0.0)))
}

fn swan(s: &mut Stage, m: &Map) {
    const LIT: Rgb = [255, 240, 214];
    let side: &[(f32, Rgb)] = &[(0.0, [255, 226, 200]), (0.45, [238, 178, 178]), (1.0, [160, 92, 146])];
    let at = |p: P| m.at(p);
    // Its seats, and the wheel there's nobody at.
    for x in [-38.0, -4.0] {
        let seat = blob(&[(x + 6.0, -30.0), (x - 1.0, -48.0), (x - 6.0, -62.0), (x + 1.0, -68.0), (x + 12.0, -66.0), (x + 18.0, -52.0), (x + 30.0, -44.0), (x + 32.0, -30.0)]);
        s.fill(&seat, m, Paint::Along(at((x - 4.0, -60.0)), at((x + 26.0, -44.0)), &[(0.0, [255, 196, 150]), (0.12, [196, 84, 104]), (1.0, [96, 34, 88])]));
    }
    s.fill(&Path::ribbon(&[(46.0, -30.0), (40.0, -47.0)], |_| 2.6), m, [70, 28, 70]);
    s.fill(&Path::ribbon(&[(34.0, -42.0), (45.0, -53.0)], |_| 3.4), m, [70, 28, 70]);
    // The neck's behind the breast, and the head's on it.
    let line = curve(&[(60.0, -8.0), (75.0, -30.0), (71.0, -56.0), (57.0, -80.0), (55.0, -101.0), (67.0, -115.0), (81.0, -112.0)], false);
    let neck = Path::ribbon(&line, |k| lerp(34.0, 13.5, smooth(k * 1.8)) + 5.0 * smooth((k - 0.72) * 5.0));
    s.fill(&neck, m, Paint::Along(at((44.0, -80.0)), at((84.0, -76.0)), &[(0.0, LIT), (0.28, [250, 200, 186]), (1.0, [190, 118, 156])]));
    let head = blob(&[(58.0, -112.0), (62.0, -122.0), (74.0, -126.0), (85.0, -121.0), (88.0, -112.0), (81.0, -104.0), (68.0, -103.0)]);
    s.fill(&head, m, Paint::Along(at((66.0, -126.0)), at((76.0, -102.0)), &[(0.0, LIT), (0.35, [250, 202, 190]), (1.0, [200, 126, 160])]));
    s.fill(&blob(&[(84.0, -120.0), (92.0, -116.0), (106.0, -106.0), (104.0, -102.5), (90.0, -104.0), (83.0, -107.0)]), m, Paint::Along(at((90.0, -118.0)), at((94.0, -102.0)), &[(0.0, [255, 176, 60]), (1.0, [214, 74, 30])]));
    s.fill(&blob(&[(81.0, -121.0), (86.5, -120.0), (88.0, -112.0), (84.0, -106.5), (81.0, -111.0)]), m, [46, 18, 50]);
    s.fill(&Path::circle((76.0, -115.5), 2.7), m, [40, 14, 46]);
    s.fill(&Path::ribbon(&curve(&[(72.0, -120.0), (76.0, -121.5), (80.0, -119.0)], false), |_| 1.4), m, [40, 14, 46]);
    // The tub, its tail up, and a wing down the side of it.
    let tub = curve(&[(-76.0, 0.0), (-86.0, -16.0), (-98.0, -52.0), (-92.0, -58.0), (-74.0, -46.0), (-52.0, -42.0), (-20.0, -37.0), (18.0, -34.0), (44.0, -37.0), (66.0, -36.0), (80.0, -22.0), (77.0, 0.0), (40.0, 3.0), (-40.0, 3.0)], true);
    let tub = Path::of(tub);
    s.fill(&tub, m, Paint::Along(at((0.0, -54.0)), at((0.0, 8.0)), side));
    for (i, (x, y)) in [(-88.0, -47.0), (-80.0, -40.0), (-70.0, -34.0)].into_iter().enumerate() {
        let o = i as f32 * 5.0;
        let feather = blob(&[(x, y), (x + 14.0, y - 1.0), (x + 34.0 + o, y + 6.0), (x + 46.0 + o, y + 16.0), (x + 30.0, y + 17.0), (x + 10.0, y + 11.0)]);
        s.fill(&feather.moved(&Map::shift(0.0, 2.2)), m, faint([120, 56, 120], 0.55));
        s.fill(&feather, m, Paint::Along(at((x, y - 2.0)), at((x + 8.0, y + 20.0)), &[(0.0, LIT), (0.4, [250, 204, 196]), (1.0, [206, 136, 168])]));
    }
    // The sun along its top edge.
    s.fill(&Path::ribbon(&curve(&[(-52.0, -41.0), (-20.0, -36.2), (18.0, -33.2), (44.0, -36.2), (60.0, -36.5)], false), |_| 2.4), m, [255, 250, 232]);
    // Its name, where its number would be.
    let cap = 25.0;
    s.fill(&logo().all, &Map::scale(cap, cap).then(Map::shift(-8.0, -27.5)).then(*m), EDGE);
}

// --- Whoever's next ------------------------------------------------------------------------------------------------------------------------

/// How somebody stands: all of it from 0 to 1 or thereabouts, but where it says.
#[derive(Clone, Copy, Debug, Default)]
struct Pose {
    /// Where the weight is: -1 on the left foot, 1 on the right.
    sway: f32,
    /// How full of air: less than 0 with all of it gone.
    breath: f32,
    /// How far the head's tipped back, in radians: less than 0 is down.
    nod: f32,
    mouth: f32,
    /// How far shut the eye is.
    lids: f32,
    /// The microphone: at the chest, or at the mouth.
    mic: f32,
    /// The other arm's shoulder to elbow and elbow to wrist, each a way (radians, clockwise from the right) and how long; how far the hand's bent
    /// from the way that goes; and how open it is.
    arm: [f32; 5],
    open: f32,
    /// Whether that hand's in its pocket.
    pocket: f32,
}

/// A smooth line through `points`, and back to the first if it's closed.
fn curve(points: &[P], closed: bool) -> Vec<P> {
    const EACH: usize = 6;
    let n = points.len();
    if n < 3 {
        return points.to_vec();
    }
    let at = |i: isize| if closed { points[i.rem_euclid(n as isize) as usize] } else { points[i.clamp(0, n as isize - 1) as usize] };
    let mut out = Vec::with_capacity(n * EACH + 1);
    for i in 0..if closed { n } else { n - 1 } as isize {
        let (a, b, c, d) = (at(i - 1), at(i), at(i + 1), at(i + 2));
        for j in 0..EACH {
            let k = j as f32 / EACH as f32;
            let of = |a: f32, b: f32, c: f32, d: f32| 0.5 * (2.0 * b + (c - a) * k + (2.0 * a - 5.0 * b + 4.0 * c - d) * k * k + (3.0 * b - a - 3.0 * c + d) * k * k * k);
            out.push((of(a.0, b.0, c.0, d.0), of(a.1, b.1, c.1, d.1)));
        }
    }
    if !closed {
        out.push(points[n - 1]);
    }
    out
}

fn blob(points: &[P]) -> Path {
    Path::of(curve(points, true))
}

/// The line round `path`, `wide` across.
fn around(path: &Path, wide: f32) -> Path {
    let mut out = Path::default();
    for run in &path.runs {
        let mut run = run.clone();
        if let Some(first) = run.first().copied() {
            run.push(first);
        }
        out = out.and(Path::ribbon(&run, |_| wide));
    }
    out
}

/// A round end for a ribbon, which goes round the other way from a circle.
fn knob(at: P, r: f32) -> Path {
    let mut p = Path::sided(at, r, ((r * 2.0) as usize).clamp(10, 60), 0.0);
    p.runs.iter_mut().for_each(|run| run.reverse());
    p
}

fn toward((x, y): P, way: f32, far: f32) -> P {
    (x + way.cos() * far, y + way.sin() * far)
}

fn between(a: P, b: P, k: f32) -> P {
    (lerp(a.0, b.0, k), lerp(a.1, b.1, k))
}

/// A sleeve from the shoulder to the wrist, round at its elbow however far that's bent.
fn sleeve([shoulder, elbow, wrist]: [P; 3], [a, b, c]: [f32; 3]) -> Path {
    Path::ribbon(&[shoulder, between(shoulder, elbow, 0.5), elbow], |k| lerp(a, b, k)).and(Path::ribbon(&[elbow, between(elbow, wrist, 0.5), wrist], |k| lerp(b, c, k))).and(knob(elbow, b * 0.5))
}

/// What the figure's laid down as, before there's any light on it: green says it's there, red that it goes on from what's next to it (none of
/// that along a crease, or where one thing's in front of another), and blue how much it shines, and which of the sequinned things it is.
const CLOTH: Rgb = [255, 255, 40];
const JACKET: Rgb = [255, 255, 48];
const NEAR: Rgb = [255, 255, 49];
const FAR: Rgb = [255, 255, 50];
const SKIN: Rgb = [255, 255, 110];
const HAIR: Rgb = [255, 255, 200];
const STEEL: Rgb = [255, 255, 170];
const CREASE: Rgb = [0, 255, 40];
const WIRE: Rgb = [255, 255, 0];
/// The dark round something that's in front of something else: a crease in whatever's there, and nothing where nothing is.
const SHADE: Rgb = [0; 3];

/// Where the back of its collar is when it stands straight, and how tall it is next to how it's drawn; and the same on a set.
const STANDS: (P, f32) = ((493.0, 227.0), 0.94);
const STANDS_SMALL: (P, f32) = ((464.0, 214.0), 1.12);
/// Its hips, under that.
const HIPS: f32 = 186.0;

/// Where what's over the hips goes with the weight at `sway`, and what's under them: it all leans the way they've gone.
fn leaning(sway: f32, ((x, y), size): (P, f32)) -> (Map, Map) {
    let below = put(x + 9.0 * sway * size, y, size, 0.0);
    (Map::shift(0.0, -HIPS).then(Map::turn(0.066 * sway)).then(Map::shift(0.0, HIPS)).then(below), below)
}

/// How long and how wide a sleeve is at its shoulder, its elbow and its cuff.
const SLEEVE: [f32; 3] = [36.0, 27.0, 21.5];

/// Where everything somebody bends at is, in units of their own: `above` puts what's over the hips in the picture, `below` the rest.
struct Joints {
    above: Map,
    below: Map,
    head: Map,
    /// How far up the shoulders are: less than 0 is up.
    up: f32,
    /// The arm with the microphone, and the other: shoulder, elbow and wrist.
    far: [P; 3],
    near: [P; 3],
    /// The microphone: its middle, where it's held, and the way it points; and the head of it.
    hold: P,
    way: f32,
    ball: P,
}

fn joints(pose: &Pose, stands: (P, f32)) -> Joints {
    let Pose { sway, breath, nod, mic, arm, .. } = *pose;
    let (above, below) = leaning(sway, stands);
    let up = -9.0 * breath;
    let head = Map::turn(nod - 0.05 * sway).then(Map::shift(1.0, -24.0 + up));
    // The microphone goes to wherever the mouth is, out and round.
    let lips = head.at((-34.0, -11.0));
    let way = lerp(-1.25, -0.52, mic);
    let ball = between((-104.0, 4.0 + up * 0.5), (lips.0 - 19.0, lips.1 + 10.0), mic);
    let ball = (ball.0 - 15.0 * hop_over(mic), ball.1);
    let hold = toward(ball, way, -27.0);
    let elbow = between((-85.0, 106.0), (-114.0, 54.0 + up), mic);
    let elbow = (elbow.0 - 8.0 * hop_over(mic), elbow.1);
    let far = [(-52.0, 26.0 + up), elbow, toward(hold, (hold.1 - elbow.1).atan2(hold.0 - elbow.0), -10.0)];
    let shoulder = (57.0, 30.0 + up);
    let elbow = toward(shoulder, arm[0], arm[1]);
    Joints { above, below, head, up, far, near: [shoulder, elbow, toward(elbow, arm[2], arm[3])], hold, way, ball }
}

/// Strands `long`, one from each of the first of `tops`: they trail after where those were a moment before, and a moment before that.
fn strands(tops: &[Vec<P>; 3], long: f32, wide: f32) -> Path {
    // However it's pulled, it's as long as it is.
    let on = |from: P, to: P, far: f32| {
        let (x, y) = (to.0 - from.0, to.1 - from.1);
        let k = far / x.hypot(y).max(1e-3);
        (from.0 + x * k, from.1 + y * k)
    };
    let mut all = Path::default();
    for (i, ((now, was), first)) in (0u32..).zip(tops[0].iter().zip(&tops[1]).zip(&tops[2])) {
        // No two were cut the same.
        let half = long * (0.40 + 0.16 * chance(i, 81));
        let middle = on(*now, (was.0, was.1 + long), half);
        let end = on(middle, (first.0, first.1 + long * 1.6), half);
        all = all.and(Path::ribbon(&[*now, middle, end], |k| lerp(wide, wide * 0.62, k)));
    }
    all
}

/// How long ago it is that the middle of a strand's behind, and the end of it.
const TRAILS: [f32; 2] = [0.09, 0.20];

/// Where a sleeve's fringe starts from: along the seam under it, `side` 1 where that's on the right of an arm that hangs.
fn seam(j: &Joints, [a, b, c]: [P; 3], side: f32) -> Vec<P> {
    let along = |a: P, b: P, k: f32| {
        let (x, y) = (b.0 - a.0, b.1 - a.1);
        let out = side * 10.0 / x.hypot(y).max(1e-3);
        j.above.at((lerp(a.0, b.0, k) + y * out, lerp(a.1, b.1, k) - x * out))
    };
    (0..9).map(|i| along(a, b, 0.24 + 0.088 * i as f32)).chain((0..8).map(|i| along(b, c, 0.03 + 0.118 * i as f32))).collect()
}

/// Across the back, where the other fringe hangs from.
fn yoke(j: &Joints, n: usize, sides: f32) -> Vec<P> {
    (0..n).map(|i| i as f32 / (n - 1) as f32 * 2.0 - 1.0).map(|x| j.above.at((-1.0 + x * sides, 78.0 - 28.0 * x * x + j.up * 0.5))).collect()
}

/// Somebody with their back to us, turned a little to the left, from the knees up, `t` seconds in: `lay` gets each piece in turn, the furthest
/// first. A set's too small for what hangs on them.
fn somebody(t: f32, stands: (P, f32), who: u32, small: bool, lay: &mut dyn FnMut(&Path, Rgb)) {
    let pose = pose(t, small);
    let Pose { sway, mouth, arm, open, pocket, .. } = pose;
    let j = joints(&pose, stands);
    let before = TRAILS.map(|ago| joints(&self::pose(t - ago, small), stands));
    let hung = |of: &dyn Fn(&Joints) -> Vec<P>| [of(&j), of(&before[0]), of(&before[1])];
    let (above, below, up) = (j.above, j.below, j.up);
    let size = stands.1;

    // The lead, down and round behind them; and the arm with the microphone, beyond them.
    let (hold, way) = (j.hold, j.way);
    let tail = toward(hold, way, -21.0);
    let loose = 10.0 * wiggle(5, t, 0.4) - 14.0 * sway;
    let lead = curve(&[tail, toward(tail, way + PI, 9.0), (tail.0 - 9.0 + loose * 0.3, lerp(tail.1, 120.0, 0.55)), (-93.0 + loose * 0.8, 124.0), (-70.0 + loose * 0.4, 140.0), (-30.0, 132.0)], false);
    lay(&Path::ribbon(&lead, |_| 3.4).moved(&above), WIRE);
    if !small {
        lay(&strands(&hung(&|j| seam(j, j.far, 1.0)), 30.0 * size, 3.4), CLOTH);
    }
    lay(&Path::ribbon(&[between(j.far[2], j.far[1], 0.1), toward(j.far[2], (hold.1 - j.far[1].1).atan2(hold.0 - j.far[1].0), 5.0)], |_| 20.0).moved(&above), STEEL);
    lay(&sleeve(j.far, SLEEVE).moved(&above), FAR);
    lay(&Path::ribbon(&[tail, toward(hold, way, 18.0)], |k| lerp(8.5, 12.0, k)).moved(&above), CLOTH);
    lay(&Path::circle(j.ball, 11.5).moved(&above), STEEL);
    lay(&Path::ribbon(&[toward(hold, way, 15.0), toward(hold, way, 18.5)], |_| 17.0).moved(&above), CREASE);
    let mut fist = blob(&[toward(hold, way, 11.0), toward(hold, way + 0.9, 12.0), toward(hold, way + PI / 2.0, 11.0), toward(hold, way + PI - 0.7, 13.0), toward(hold, way + PI, 11.0), toward(hold, way + PI + 0.8, 12.5), toward(hold, way - PI / 2.0, 11.5), toward(hold, way - 0.8, 12.5)]);
    for i in 0..4 {
        fist = fist.and(Path::circle(toward(toward(hold, way, 7.5 - 5.0 * i as f32), way - PI / 2.0, 9.0), 4.4));
    }
    lay(&fist.moved(&above), SKIN);
    if !small {
        // Between one finger and the next.
        for i in 0..3 {
            let from = toward(hold, way, 5.0 - 5.0 * i as f32);
            lay(&Path::ribbon(&[toward(from, way - PI / 2.0, 14.0), toward(from, way + PI / 2.0, 1.0)], |k| 1.9 - 1.2 * k).moved(&above), CREASE);
        }
    }

    // Legs, and what they stand with the weight on; a pocket on the back of them.
    let slack = |side: f32| 5.0 * (sway * side).max(0.0);
    let legs = Path::of(vec![(-46.0, 130.0), (-52.0, 160.0), (-55.0, 206.0), (-52.0 - slack(1.0) * 1.6, 310.0), (-7.0 - slack(1.0), 310.0), (0.0, 226.0), (8.0 + slack(-1.0), 310.0), (55.0 + slack(-1.0) * 1.6, 310.0), (58.0, 206.0), (55.0, 160.0), (48.0, 130.0)]);
    lay(&legs.moved(&below), CLOTH);
    lay(&Path::ribbon(&[(2.0, 160.0), (1.0, 206.0), (0.0, 230.0)], |k| 1.5 + k).moved(&below), CREASE);

    // The neck, and the head on it. The jaw goes down about its hinge, by the ear.
    let neck = blob(&[(-24.0, 8.0 + up * 0.8), (-13.0, -4.0 + up), (-11.0, -14.0 + up), (-13.0, -32.0 + up), (2.0, -40.0 + up), (18.0, -32.0 + up), (15.0, -14.0 + up), (18.0, -4.0 + up), (28.0, 8.0 + up * 0.8), (2.0, 12.0)]);
    lay(&neck.moved(&above), SKIN);
    let on = j.head.then(above);
    let jaw = |p: P| Map::turn(-0.50 * mouth).about((9.0, -21.0)).at(p);
    let corner = between((-24.0, -13.5), (-13.0, -15.5), mouth);
    let face = [(17.0, 4.0), (29.0, -18.0), (31.0, -38.0), (22.0, -56.0), (4.0, -64.0), (-14.0, -60.0), (-25.0, -50.0), (-28.5, -42.0), (-26.5, -36.5), (-30.5, -31.0), (-37.0, -24.5), (-34.5, -21.0), (-29.5, -20.0), (-32.5, -16.5), (-29.5, -14.4), corner, jaw((-28.5, -12.0)), jaw((-30.5, -9.0)), jaw((-26.5, -6.0)), jaw((-29.5, 0.0)), jaw((-23.0, 4.5)), jaw((-9.0, 1.0)), (4.0, 2.0)];
    lay(&blob(&face).moved(&on), SKIN);

    // The jacket over that, no longer than the waist: its shoulders, its collar turned down, and a fringe across the back of it. The one
    // shoulder goes up with the arm, and what was over it when it hung goes in.
    let raised = ((1.1 - arm[0]) / 1.6).clamp(0.0, 1.0);
    let cut = [
        (-15.0, -4.0 + up * 0.8), (-30.0, 1.0 + up * 0.9), (-52.0, 9.0 + up), (-67.0, 18.0 + up), (-71.0, 34.0 + up), (-63.0, 62.0 + up * 0.6), (-54.0, 90.0), (-48.0, 116.0), (-49.0, 136.0), (-52.0, 149.0),
        (-26.0, 155.0), (2.0, 157.0), (30.0, 155.0), (54.0, 149.0), (51.0, 136.0), (49.0, 116.0), (55.0 + 3.0 * raised, 88.0), (66.0 - 5.0 * raised, 58.0 + up * 0.6), (74.0 - 13.0 * raised, 34.0 + up), (70.0 - 8.0 * raised, 18.0 + up - 5.0 * raised), (55.0, 8.0 + up - 4.0 * raised), (33.0, 0.0 + up * 0.9), (17.0, -5.0 + up * 0.8), (0.0, -4.0 + up * 0.8),
    ];
    let jacket = blob(&cut).moved(&above);
    // It's dark where it's over the arm beyond it.
    lay(&Path::ribbon(&curve(&cut[1..10], false), |_| 3.4).moved(&above), SHADE);
    lay(&jacket, JACKET);
    let crease = |lay: &mut dyn FnMut(&Path, Rgb), points: &[P], wide: f32| lay(&Path::ribbon(&curve(points, false), |k| wide * (1.0 - (2.0 * k - 1.0).powi(4)) + 0.3).moved(&above), CREASE);
    crease(lay, &[(-47.0, 120.0), (-30.0, 126.0), (-12.0, 125.0)], 2.0);
    crease(lay, &[(48.0, 116.0), (32.0, 125.0), (14.0, 126.0)], 2.0);
    lay(&Path::ribbon(&curve(&[(-51.0, 142.0), (-26.0, 148.0), (2.0, 150.0), (30.0, 148.0), (53.0, 142.0)], false), |_| 1.8).moved(&above), CREASE);
    if !small {
        let tops = hung(&|j| yoke(j, 25, 59.0));
        lay(&strands(&tops, 47.0 * size, 5.4), SHADE);
        lay(&strands(&tops, 46.0 * size, 3.2), CLOTH);
        lay(&Path::ribbon(&yoke(&j, 21, 62.0), |_| 3.4), STEEL);
    }
    let collar = blob(&[(-29.0, 7.0 + up * 0.8), (-23.0, -4.0 + up), (-16.0, -9.0 + up), (-7.0, -4.5 + up), (3.0, -3.0 + up), (12.0, -5.0 + up), (21.0, -10.0 + up), (28.0, -4.0 + up), (34.0, 7.0 + up * 0.8), (20.0, 5.0 + up * 0.8), (3.0, 11.0 + up * 0.8), (-14.0, 5.5 + up * 0.8)]).moved(&above);
    lay(&around(&collar, 3.0), SHADE);
    lay(&collar, JACKET);

    // An ear, and whatever's on their head.
    let ear = blob(&[(5.0, -31.0), (10.0, -34.0), (15.0, -30.0), (14.0, -23.0), (10.0, -17.0), (6.0, -18.0), (6.0, -25.0)]);
    let swung = |ago: &Joints| ago.head.then(ago.above).at((20.0, 20.0));
    let late = ((swung(&before[1]).0 - swung(&j).0) / size).clamp(-26.0, 26.0);
    match who % 3 {
        // A perm.
        0 => {
            let mut all = Path::circle((5.0, -42.0), 31.0);
            for i in 0..10 {
                let a = -2.85 + i as f32 * 0.42;
                let at = toward((6.0, -39.0), a, 30.0 + 4.0 * chance(i, 31));
                all = all.and(Path::circle((at.0 + late * 0.12, at.1), 12.0 + 4.0 * chance(i, 32)));
            }
            lay(&all.moved(&on), HAIR);
            for i in 0..11 {
                let a = -2.6 + (i % 7) as f32 * 0.55;
                let at = toward((6.0 + late * 0.1, -39.0), a, if i < 7 { 27.0 } else { 11.0 } + 5.0 * chance(i, 33));
                lay(&Path::ring(at, 8.0, 1.7, a - 1.3, a + 1.3).moved(&on), [80, 255, 200]);
            }
        }
        // Short at the front, and long at the back.
        1 => {
            lay(&ear.moved(&on), STEEL);
            lay(&Path::ring((9.5, -25.0), 5.0, 1.4, 1.4, 5.0).moved(&on), CREASE);
            let cut = [
                (-24.5, -45.0), (-32.0, -50.0), (-33.0, -61.0), (-25.0, -72.0), (-10.0, -79.0), (8.0, -78.0), (23.0, -71.0), (33.0, -58.0), (36.0, -40.0), (35.0, -20.0),
                (38.0 + late * 0.2, -4.0), (45.0 + late * 0.5, 9.0), (59.0 + late, 18.0), (46.0 + late * 0.9, 25.0), (34.0 + late * 0.8, 24.0), (27.0 + late * 0.8, 31.0), (18.0 + late * 0.8, 25.0), (8.0 + late * 0.7, 28.0), (9.0 + late * 0.4, 12.0), (15.0 + late * 0.1, -4.0),
                (18.0, -18.0), (17.0, -33.0), (8.0, -38.0), (3.5, -34.0), (2.0, -22.0), (-2.5, -22.0), (-3.0, -40.0), (-13.0, -45.0),
            ];
            lay(&Path::ribbon(&curve(&cut[10..], false), |_| 2.4).moved(&on), SHADE);
            lay(&blob(&cut).moved(&on), HAIR);
            for (from, by, to, wide) in [((-29.0, -52.0), (-20.0, -66.0), (2.0, -72.0), 1.4), ((-17.0, -47.0), (-8.0, -61.0), (10.0, -68.0), 1.6), ((10.0, -70.0), (27.5, -34.0), (41.0 + late * 0.8, 16.0), 1.8), ((8.0, -66.0), (23.5, -34.0), (30.0 + late * 0.8, 21.0), 1.8), ((5.0, -60.0), (19.5, -34.0), (18.0 + late * 0.7, 19.0), 1.8)] {
                lay(&Path::ribbon(&curve(&[from, by, to], false), |k| wide * (0.4 + 0.6 * hop_over(k))).moved(&on), [80, 255, 200]);
            }
        }
        // Tied up at the back, and the end of it a little after the rest.
        _ => {
            lay(&ear.moved(&on), STEEL);
            lay(&Path::ring((9.5, -25.0), 5.0, 1.4, 1.4, 5.0).moved(&on), CREASE);
            let tie = curve(&[(20.0, -60.0), (40.0, -73.0), (57.0 + late * 0.3, -54.0), (57.0 + late * 0.8, -22.0), (47.0 + late * 1.2, 12.0)], false);
            lay(&Path::ribbon(&tie, |k| lerp(9.0, 25.0, (k * 2.4).min(1.0)) * (1.0 - (k - 0.55).max(0.0) * 1.7)).moved(&on), HAIR);
            let hair = blob(&[(-25.0, -44.0), (-27.0, -58.0), (-10.0, -70.0), (10.0, -70.0), (28.0, -59.0), (34.0, -38.0), (28.0, -16.0), (17.0, -8.0), (16.0, -20.0), (14.0, -36.0), (4.0, -39.0), (1.0, -28.0), (-3.0, -29.0), (-3.0, -43.0), (-14.0, -47.0)]);
            lay(&hair.moved(&on), HAIR);
            for (from, by) in [((-22.0, -56.0), -4.0), ((-10.0, -46.0), -1.0), ((22.0, -34.0), 3.0), ((23.0, -14.0), 6.0)] {
                let line = curve(&[from, ((from.0 + 22.0) / 2.0 + by, (from.1 - 59.0) / 2.0 - 3.0), (22.0, -59.0)], false);
                lay(&Path::ribbon(&line, |_| 1.8).moved(&on), [70, 255, 200]);
            }
            lay(&Path::ribbon(&[(18.0, -67.0), (29.0, -52.0)], |_| 4.4).moved(&on), [0, 255, 200]);
        }
    }

    // The near arm, and the hand that belongs in the pocket.
    let near = sleeve(j.near, SLEEVE).moved(&above);
    if !small {
        let tops = hung(&|j| seam(j, j.near, -1.0));
        lay(&strands(&tops, 39.0 * size, 5.2), SHADE);
        lay(&strands(&tops, 38.0 * size, 3.4), CLOTH);
    }
    let hand = hand(j.near[2], arm[2] + arm[4], open).moved(&above);
    let cuff = Path::ribbon(&[between(j.near[2], j.near[1], 0.1), toward(j.near[2], arm[2], 5.0)], |_| 20.0).moved(&above);
    if j.near[2].0 < 84.0 {
        lay(&around(&hand, 3.0), SHADE);
    }
    lay(&hand, SKIN);
    let slit = [(16.0, 172.0), (33.0, 171.0), (50.0, 166.0)];
    if pocket > 0.0 {
        lay(&blob(&[slit[0], slit[1], slit[2], (57.0, 172.0), (58.0, 200.0), (50.0, 216.0), (26.0, 220.0), (13.0, 206.0)]).moved(&below), CLOTH);
        // What's in it shows through the back of it.
        for (a, b) in [((22.0, 184.0), (20.0, 204.0)), ((31.0, 186.0), (30.0, 209.0)), ((41.0, 184.0), (41.0, 207.0))] {
            lay(&Path::ribbon(&curve(&[a, between(a, b, 0.5), b], false), |k| 2.6 * pocket * hop_over(k)).moved(&below), CREASE);
        }
    }
    lay(&Path::ribbon(&curve(&slit, false), |_| 2.6).moved(&below), CREASE);
    lay(&Path::ribbon(&[(15.0, 176.0), (16.0, 206.0), (33.0, 216.0), (51.0, 204.0), (52.0, 170.0)], |_| 1.1).moved(&below), [120, 255, 40]);
    lay(&around(&near, 5.0), SHADE);
    lay(&cuff, STEEL);
    lay(&near, NEAR);
    // It's set into the shoulder, not stuck on it.
    lay(&Path::circle((56.0, 28.5 + up), 20.0).moved(&above), NEAR);
    if raised < 1.0 {
        crease(lay, &[toward(j.near[0], 2.4, 21.0), toward(j.near[0], 1.9, 34.0), toward(j.near[0], arm[0] + 0.32, 52.0)], 2.6 * (1.0 - raised));
    }
    crease(lay, &[toward(j.near[1], arm[0] + PI - 0.5, 16.0), toward(j.near[1], arm[2] + 0.2, 4.0), toward(j.near[1], arm[2] + 0.6, 17.0)], 2.0 * (arm[2] - arm[0]).sin().abs());
}

/// A hand at the end of a sleeve, `way` it points, from loosely shut to wide open: the right one, from behind.
fn hand(wrist: P, way: f32, open: f32) -> Path {
    let mut hand = blob(&[(-5.0, -7.0), (6.0, -8.0), (15.0, -11.0), (25.0, -11.0), (28.0, 0.0), (25.0, 10.5), (13.0, 10.0), (5.0, 7.0), (-5.0, 7.0)]);
    hand.runs.iter_mut().for_each(|run| run.reverse());
    for (i, long) in [20.0, 24.5, 23.5, 18.5].into_iter().enumerate() {
        let side = i as f32 - 1.5;
        let from = (22.0 - side.abs() * 1.2, side * 5.6);
        let long = lerp(9.0, long, open);
        let a = side * lerp(0.02, 0.23, open) + 0.45 * (1.0 - open);
        let middle = toward(from, a, long * 0.55);
        let tip = toward(middle, a - 0.16 * open + 0.9 * (1.0 - open), long * 0.5);
        hand = hand.and(Path::ribbon(&[from, middle, tip], |k| lerp(7.4, 5.4, k))).and(knob(tip, 2.7));
    }
    let thumb = [(6.0, -5.0), between((13.0, -11.0), (14.0, -16.0), open), between((21.0, -13.0), (24.0, -27.0), open)];
    hand.and(Path::ribbon(&thumb, |k| lerp(9.0, 5.8, k))).and(knob(thumb[2], 2.9)).moved(&put(wrist.0, wrist.1, 1.0, way))
}

/// How far a thing on its way from 0 to 1 is off the straight line there.
fn hop_over(k: f32) -> f32 {
    4.0 * k * (1.0 - k)
}

/// The near arm's places. In the pocket, and out of it; hanging; up, and a little down again, to be flung up as far as it goes and past that;
/// smoothing down hair there's nothing the matter with; and round behind them into the pocket.
const POCKETED: [f32; 5] = [1.19, 84.0, 2.29, 62.0, -0.30];
const PULLED: [f32; 5] = [0.92, 80.0, 2.52, 58.0, -0.50];
const HANGING: [f32; 5] = [1.38, 84.0, 1.50, 70.0, 0.10];
const READY: [f32; 5] = [1.40, 80.0, -0.80, 56.0, 0.30];
const LOW: [f32; 5] = [1.56, 80.0, -0.62, 54.0, 0.55];
const FLUNG: [f32; 5] = [-0.96, 82.0, -1.31, 68.0, 0.02];
const PAST_IT: [f32; 5] = [-1.10, 83.0, -1.51, 70.0, -0.22];
/// The same two on a set, which has all of its picture to show: there it's flung out to the side as well.
const FLUNG_SMALL: [f32; 5] = [-0.84, 82.0, -1.18, 68.0, 0.02];
const PAST_IT_SMALL: [f32; 5] = [-0.98, 83.0, -1.38, 70.0, -0.22];
const PATTING: [f32; 5] = [-0.62, 74.0, -2.66, 66.0, -0.24];
const LIFTED: [f32; 5] = [-0.68, 75.0, -2.50, 64.0, -0.04];
const BACK_IN: [f32; 5] = [1.19, 84.0, 2.29 - TAU, 62.0, -0.30];

/// The way there from one place to the next, each with when it's there: slow, quick, slow, and it stops at every one.
fn through<const N: usize>(t: f32, keys: &[(f32, [f32; N])]) -> [f32; N] {
    let Some(first) = keys.first() else { return [0.0; N] };
    if t <= first.0 {
        return first.1;
    }
    for two in keys.windows(2) {
        if t < two[1].0 {
            let k = smooth(span(t, two[0].0, two[1].0 - two[0].0));
            return std::array::from_fn(|i| lerp(two[0].1[i], two[1].1[i], k));
        }
    }
    keys[keys.len() - 1].1
}

/// How they stand at `t`. They sway a dot each way, and lean on the last of them, which is where the song would have been.
fn pose(t: f32, small: bool) -> Pose {
    let last = GOES[3];
    let rest = AGAIN + 1.1;
    let sway = if t < last { -((t - last) / 2.4 * TAU).cos() } else if t < rest { -1.0 } else { -((t - rest) / 2.4 * TAU).cos() };
    let [breath, nod] = through(t, &[(4.35, [0.0, 0.0]), (5.12, [0.8, -0.05]), (5.28, [0.45, -0.09]), (5.62, [1.15, 0.36]), (5.85, [1.0, 0.30]), (6.86, [1.0, 0.30]), (7.36, [-1.0, -0.27]), (7.9, [-0.9, -0.24]), (8.8, [-0.1, -0.03])]);
    // A nod for each dot, and another for the first of the next four.
    let counted = [GOES[0], GOES[1], GOES[2], AGAIN + GOES[0]].iter().map(|at| hop_over(span(t, at - 0.06, 0.42))).fold(0.0, f32::max);
    // For as long as there's a note there's a wobble on it.
    let note = smooth(span(t, 5.62, 0.16)) * if t < AGAIN { 1.0 } else { 0.0 };
    let wobble = note * (t * 6.4 * TAU).sin();
    let [mouth] = through(t, &[(4.4, [0.0]), (4.7, [0.20]), (5.34, [0.20]), (5.60, [1.0]), (6.60, [1.0]), (6.74, [0.0])]);
    let [mic] = through(t, &[(4.50, [0.0]), (5.32, [1.05]), (5.52, [1.0]), (6.92, [1.0]), (7.50, [-0.04]), (7.7, [0.0])]);
    let (flung, past_it) = if small { (FLUNG_SMALL, PAST_IT_SMALL) } else { (FLUNG, PAST_IT) };
    let keys = [(3.22, POCKETED), (3.50, PULLED), (3.96, HANGING), (4.45, HANGING), (5.06, READY), (5.26, LOW), (5.62, past_it), (5.86, flung), (6.92, flung), (7.26, PATTING), (7.38, LIFTED), (7.50, PATTING), (7.62, PATTING), (8.12, BACK_IN)];
    let (mut upper, mut fore) = (through(t, &keys), through(t - 0.06, &keys));
    // On its way up it comes towards us, both times, rather than go out of the picture.
    if t < 5.26 {
        fore[3] *= 1.0 - 0.34 * hop_over(((HANGING[2] - fore[2]) / (HANGING[2] - READY[2])).clamp(0.0, 1.0));
    }
    let nearer = 1.0 - 0.30 * hop_over(span(t, 5.26, 0.38));
    (upper[1], fore[3]) = (upper[1] * nearer, fore[3] * nearer);
    let [open] = through(t, &[(3.3, [0.0]), (3.8, [0.35]), (4.7, [0.10]), (5.10, [0.45]), (5.30, [0.25]), (5.66, [1.0]), (6.92, [1.0]), (7.2, [0.6]), (7.6, [0.6]), (8.0, [0.1])]);
    let pocket = 1.0 - span(t, 3.28, 0.14) * (1.0 - span(t, 7.98, 0.14));
    let [lids] = through(t, &[(1.42, [0.3]), (1.50, [1.0]), (1.60, [0.3]), (3.60, [0.3]), (3.68, [1.0]), (3.78, [0.3]), (5.22, [0.3]), (5.44, [1.0]), (6.34, [1.0]), (6.40, [0.0]), (6.94, [0.0]), (7.04, [1.0]), (7.62, [1.0]), (7.74, [0.3])]);
    Pose { sway, breath: breath + 0.07 * (t * 2.1).sin(), nod: nod - 0.075 * counted + 0.012 * wobble, mouth: mouth - 0.10 * note + 0.10 * wobble, lids, mic, arm: [upper[0], upper[1], fore[2] + 0.02 * wobble, fore[3], fore[4] + 0.05 * wobble], open, pocket }
}

/// Where the figure's kept from, across: nothing of it's left of this.
const FROM: f32 = 320.0;

impl Intro {
    /// Whoever's next, `t` seconds in, with the sun along one side of them and what's left of the sky along the other.
    fn singer(&mut self, s: &mut Stage, who: u32, t: f32) {
        let k = s.k;
        let wide = (((s.wide() - FROM) * k).ceil().max(1.0)) as usize;
        if (self.figure.w, self.figure.h) != (wide, s.h) {
            self.figure = Stage::new(wide, s.h);
        }
        let (fig, under) = (&mut self.figure, &mut self.under);
        fig.ground([0; 3]);
        let m = Map::shift(-FROM, 0.0);
        somebody(t, STANDS, who, false, &mut |path, what| if what == SHADE { shade(fig, path, &m, under) } else { fig.fill(path, &m, what) });
        // How far each place is from the edge that's towards the sun, and from the one that's towards the dark: added up along the way the light
        // comes, a pixel at a time.
        let (w, all, one) = (wide, s.w, 1.0 / k);
        let from = (FROM * k) as usize;
        let mask = fig.pixels_mut().as_chunks_mut::<4>().0;
        let px = s.pixels_mut().as_chunks_mut::<4>().0;
        let [warm, warm_was, cool, cool_was] = &mut self.far;
        for far in [&mut *warm, &mut *warm_was, &mut *cool, &mut *cool_was] {
            far.clear();
            far.resize(w + 2, 0.0);
        }
        let mut was = [(0, 0); 2];
        let shades = &*SHADES;
        for (y, (line, row)) in mask.chunks_exact_mut(w).zip(px.chunks_exact_mut(all)).enumerate() {
            std::mem::swap(warm, warm_was);
            std::mem::swap(cool, cool_was);
            // What was there two rows ago isn't any more.
            let old = was[0].0..was[0].1 + 2;
            warm[old.clone()].fill(0.0);
            cool[old].fill(0.0);
            let end = line.iter().rposition(|m| m[1] != 0).map_or(0, |i| i + 1);
            let first = line.iter().position(|m| m[1] != 0).unwrap_or(0);
            was = [was[1], (first, end)];
            // Past a crease it's as if the edge were a little way back.
            let next = |m: &[u8; 4], was: f32| match m[1] {
                0 => 0.0,
                255 if m[2] == 255 => (one + was).min(FURTHEST),
                there => {
                    let on = f32::from(m[2]) / f32::from(there);
                    (on * (one + was) + (1.0 - on) * was.min(5.0)).min(FURTHEST)
                }
            };
            let (line, row) = (&mut line[first..end], row.get_mut(from + first..).unwrap_or_default());
            // From both ends at once: neither has to wait for the other.
            let (n, warmth, warmth_was, cold, cold_was) = (line.len(), &mut warm[first..end + 2], &warm_was[first..end + 2], &mut cool[first..end + 2], &cool_was[first..end + 2]);
            for (i, back) in (0..n).zip((0..n).rev()) {
                let far = next(&line[i], warmth[i] * 0.72 + warmth_was[i] * 0.28);
                warmth[i + 1] = far;
                cold[back + 1] = next(&line[back], cold[back + 2] * 0.55 + cold_was[back + 2] * 0.45);
                // For the sequins, afterwards.
                line[i][3] = (far * 4.0) as i32 as u8;
            }
            let line = &*line;
            let v = (y as f32 + 0.5) / k;
            // Less of it the lower down.
            let sun = 1.08 - 0.45 * ((v - 170.0) / 310.0).clamp(0.0, 1.0);
            let [red, green, blue] = blend([34.0, 13.0, 36.0], [15.0, 6.0, 20.0], ((v - 130.0) / 350.0).clamp(0.0, 1.0));
            let base = [blue, green, red, 255.0];
            for ((p, m), (a, b)) in row.iter_mut().zip(line).zip(warm[first + 1..].iter().zip(&cool[first + 1..])) {
                if m[1] == 0 {
                    continue;
                }
                let shine = f32::from(m[0]) / 255.0;
                // It's dark in a crease, and a wire's too thin to be anything else.
                let open = if m[2] == m[1] { 1.0 } else { 0.25 + 0.75 * f32::from(m[2]) / f32::from(m[1]) } * if m[0] == 0 { 0.4 } else { 1.0 };
                let (a, b) = (&shades.0[(a * 4.0) as i32 as usize & 255], &shades.1[(b * 4.0) as i32 as usize & 255]);
                let (sun, sky, dark) = (open * sun, open * (0.62 + 0.4 * shine), 0.5 + 0.5 * open);
                // SAFETY: SSE2 is every 64-bit PC's, and all of these are four long.
                let lit = unsafe {
                    use std::arch::x86_64::*;
                    let (four, by) = (|v: &[f32; 4]| _mm_loadu_ps(v.as_ptr()), |v: __m128, k: f32| _mm_mul_ps(v, _mm_set1_ps(k)));
                    let warm = by(_mm_add_ps(four(&a.0), by(four(&a.1), shine)), sun);
                    let v = _mm_cvttps_epi32(_mm_add_ps(_mm_add_ps(by(four(&base), dark), warm), by(four(b), sky)));
                    let v = _mm_packs_epi32(v, v);
                    _mm_cvtsi128_si32(_mm_packus_epi16(v, v)).to_le_bytes()
                };
                if m[1] == 255 {
                    *p = lit;
                } else {
                    let there = i32::from(m[1]);
                    *p = std::array::from_fn(|i| (i32::from(p[i]) + (i32::from(lit[i]) - i32::from(p[i])) * there / 255) as u8);
                }
            }
        }
    }
}

/// A star, as a filter on the lens makes of anything small and bright, and the light round it.
fn star(s: &mut Stage, at: P, r: f32, much: f32) {
    let much = much.clamp(0.0, 1.0);
    s.fill(&Path::star(at, r, r * 0.07, 4, 0.42), &Map::ID, Paint::Round(at, r, &[(0.0, [255, 246, 214]), (0.3, [255, 220, 160]), (1.0, [0; 3])]).how(How::Add).much(much));
    let round = r * 0.45;
    s.fill(&Path::circle(at, round), &Map::ID, Paint::Round(at, round, &[(0.0, [255, 226, 160]), (0.35, [120, 84, 44]), (0.7, [26, 16, 8]), (1.0, [0; 3])]).how(How::Add).much(much * 0.8));
}

/// `path` as a crease in what `fig` has already, and as nothing where it has nothing. `was` is only room to work in.
fn shade(fig: &mut Stage, path: &Path, m: &Map, was: &mut Vec<[u8; 4]>) {
    let (w, h, k) = (fig.w, fig.h, fig.k);
    let [left, top, right, low] = path.moved(m).bounds();
    let at = |v: f32, most: usize| (v * k).clamp(0.0, most as f32) as usize;
    let (left, right, top, low) = (at(left - 1.0 / k, w), at(right + 2.0 / k, w), at(top - 1.0 / k, h), at(low + 2.0 / k, h));
    if left >= right || top >= low {
        return;
    }
    was.clear();
    was.extend(fig.pixels().as_chunks::<4>().0.chunks_exact(w).take(low).skip(top).flat_map(|row| &row[left..right]));
    fig.fill(path, m, CREASE);
    for (row, was) in fig.pixels_mut().as_chunks_mut::<4>().0.chunks_exact_mut(w).skip(top).zip(was.chunks_exact(right - left)) {
        for (p, was) in row[left..right].as_flattened_mut().iter_mut().zip(was.as_flattened()) {
            *p = (*p).min(*was);
        }
    }
}

impl Intro {
    /// The sequins, each catching the sun at an angle of its own; and an eye.
    fn sequins(&self, s: &mut Stage, t: f32) {
        let pose = pose(t, false);
        let j = joints(&pose, STANDS);
        let (fig, k) = (&self.figure, s.k);
        let mask = fig.pixels().as_chunks::<4>().0;
        // One that's smaller than a pixel is that much less of one.
        let small = (k * k).min(1.0);
        let along = |a: P, b: P| {
            let way = (b.1 - a.1).atan2(b.0 - a.0);
            (put(a.0, a.1, 1.0, way).then(j.above), way * 2.2)
        };
        let ([a, b, c], [d, e, f]) = (j.near, j.far);
        let (upper, fore, far_upper, far_fore) = (along(a, b), along(b, c), along(d, e), along(e, f));
        // What each lot's sewn to: which of the things it is, where that is and how it's turned, and how much of it there is.
        let lots = [(JACKET, (j.above, pose.sway * 1.3), [-75.0, 75.0, -2.0, 150.0]), (NEAR, upper, [-18.0, 86.0, -20.0, 20.0]), (NEAR, fore, [4.0, 78.0, -18.0, 18.0]), (FAR, far_upper, [-18.0, 86.0, -20.0, 20.0]), (FAR, far_fore, [4.0, 72.0, -18.0, 18.0])];
        let mut stars = Vec::new();
        for (lot, (what, (m, turn), [left, right, top, low])) in lots.into_iter().enumerate() {
            let (across, down) = (((right - left) / 6.0) as u32, ((low - top) / 4.6) as u32);
            for n in 0..across * down {
                let (i, row) = (n % across, n / across);
                let who = n + 4096 * lot as u32;
                // They turn to it as what they're on does, and only then.
                let turned = (chance(who, 71) * TAU + turn * (1.0 + chance(who, 72)) + pose.breath * 1.1).cos();
                let at = m.at((left + (i as f32 + 0.5 * (row % 2) as f32) * 6.0, top + row as f32 * 4.6));
                let (x, y) = ((at.0 - FROM) * k, at.1 * k);
                if x < 0.0 || y < 0.0 || x as usize + 1 >= fig.w || y as usize + 1 >= fig.h || (FROM * k) as usize + x as usize + 1 >= s.w {
                    continue;
                }
                let (x, y) = (x as usize, y as usize);
                let Some(&[own, _, 255, far]) = mask.get(y * fig.w + x) else { continue };
                if own != what[2] {
                    continue;
                }
                let sun = (1.0 - f32::from(far) / 4.0 / 26.0).max(0.0).powi(2);
                let caught = ((turned - 0.84) / 0.16).max(0.0).powi(2);
                let much = small * (0.12 + 0.55 * sun + 1.2 * caught);
                let c = [[255.0, 206.0, 140.0], [255.0, 150.0, 130.0], [226.0, 160.0, 255.0]][who as usize % 3];
                let at_px = y * s.w + (FROM * k) as usize + x;
                let wide = s.w;
                let px = s.pixels_mut().as_chunks_mut::<4>().0;
                let mut add = |at: usize, much: f32| {
                    if let Some(p) = px.get_mut(at) {
                        *p = std::array::from_fn(|n| if n == 3 { 255 } else { (f32::from(p[n]) + c[2 - n] * much).min(255.0) as u8 });
                    }
                };
                add(at_px, much);
                add(at_px + 1, much * 0.45);
                add(at_px + wide, much * 0.45);
                if turned > 0.985 && chance(who, 73) > 0.92 {
                    stars.push((at, (turned - 0.985) / 0.015));
                }
            }
        }
        for (at, much) in stars {
            star(s, at, 6.0 + 9.0 * much, much);
        }
        let open = 1.0 - pose.lids;
        if open > 0.05 {
            let on = j.head.then(j.above);
            // Its lid comes down from the top.
            let (y, tall) = (-31.2 - 3.2 * open, 3.3 * open);
            s.fill(&Path::ellipse((-20.4, y), 4.0, tall), &on, [248, 214, 200]);
            s.fill(&Path::ellipse((-22.2, y + 0.3), 1.9, tall * 0.70), &on, [24, 8, 28]);
        }
    }
}

/// What the sun does to somebody so far in from the edge that's towards it, by the quarter of a unit: what everything has of it, and what's
/// only for what shines; and what's left of the sky does, from the other side.
static SHADES: std::sync::LazyLock<Shades> = std::sync::LazyLock::new(|| {
    let warm = |a: f32| {
        let edge = 1.0 / (1.0 + (a * 0.36).powi(4));
        let near = 1.0 / (1.0 + (a * 0.17).powi(3));
        let body = 1.0 / (1.0 + a * a * 0.004);
        let all = std::array::from_fn(|i| edge * [90.0, 150.0, 120.0, 0.0][i] + near * [40.0, 66.0, 140.0, 0.0][i] + body * [6.0, 3.0, 12.0, 0.0][i]);
        (all, [38.0, 20.0, 79.0, 0.0].map(|c| c * body))
    };
    let cool = |b: f32| [176.0, 58.0, 96.0, 0.0].map(|c| c / (1.0 + b * b * 0.07));
    (std::array::from_fn(|i| warm(i as f32 / 4.0)), std::array::from_fn(|i| cool(i as f32 / 4.0)))
});

/// Any further in than this is all the same.
const FURTHEST: f32 = 63.0;

/// The one, and the other: blue first, as all that's here is.
type Shades = ([([f32; 4], [f32; 4]); 256], [[f32; 4]; 256]);

// --- The lettering ---------------------------------------------------------------------------------------------------------------------------

/// The words, as the disc's own lettering has them, white and sung.
struct Lyric {
    of: [&'static str; 2],
    k: f32,
    /// How wide the box is, in pixels, and what's in it, the one way and the other: each color as much as there is of it, and how much isn't.
    wide: usize,
    sheets: [Vec<[u8; 4]>; 2],
    /// Where the first line ends.
    to: f32,
}

/// The box they're in.
const WORDS: [f32; 4] = [LEFT - 6.0, 342.0, 356.0, 94.0];

/// `path` made `r` fatter all round, its corners round.
fn fat(path: &Path, r: f32) -> Path {
    let mut out = around(path, r * 2.0);
    for run in &path.runs {
        for (i, at) in run.iter().enumerate() {
            let (before, after) = (run[(i + run.len() - 1) % run.len()], run[(i + 1) % run.len()]);
            let turn = (at.1 - before.1).atan2(at.0 - before.0) - (after.1 - at.1).atan2(after.0 - at.0);
            // Where a curve's as good as smooth the line round it is too.
            if i == 0 || turn.sin().abs() > 0.3 || turn.cos() < 0.0 {
                out = out.and(knob(*at, r));
            }
        }
    }
    out
}

impl Lyric {
    fn new(of: [&'static str; 2], k: f32) -> Lyric {
        let mut lines = Vec::new();
        for (text, most, least, x, y, edge) in [(of[0], 38.0, 16.0, LEFT, 350.0, 5.0), (of[1], 18.5, 14.0, LEFT + 3.0, 403.0, 3.4)] {
            let (word, cap) = look::fitted(&LYRIC, text, most, least, 334.0, 0.0);
            // One that had to be smaller stays in the middle of its line.
            let path = word.path().moved(&put(x, y + (most - cap) / 2.0, cap, 0.0));
            lines.push((fat(&path, edge), path, x + word.wide * cap));
        }
        // All of it at once: red is how much there is, green and blue how much of that is the first line's letters and the second's.
        let m = Map::shift(-WORDS[0], -WORDS[1]);
        let (wide, tall) = ((WORDS[2] * k).ceil().max(1.0) as usize, (WORDS[3] * k).ceil() as usize);
        let mut s = Stage::new(wide, ((TALL * k) as usize).max(tall));
        s.ground([0; 3]);
        for ((edge, path, _), letters) in lines.iter().zip([[255, 255, 0], [255, 0, 255]]) {
            s.fill(edge, &m, [255, 0, 0]);
            s.fill(path, &m, letters);
        }
        let sheets = [LETTER, SUNG].map(|c| {
            let of = |p: &[u8; 4]| {
                let [second, first, all, _] = p.map(u32::from);
                let edge = all.saturating_sub(first + second);
                std::array::from_fn(|i| if i == 3 { 255 - p[2] } else { ((u32::from(EDGE[2 - i]) * edge + u32::from(c[2 - i]) * first + u32::from(LETTER[2 - i]) * second) / 255).min(all) as u8 })
            };
            s.pixels().as_chunks::<4>().0.iter().take(wide * tall).map(of).collect()
        });
        Lyric { of, k, wide, sheets, to: lines.first().map_or(LEFT, |l| l.2) }
    }

    /// Sung as far as `upto`.
    fn draw(&self, s: &mut Stage, upto: f32) {
        let [white, sung] = &self.sheets;
        let [x, y] = [WORDS[0], WORDS[1]].map(|v| (v * self.k).round() as usize);
        // They're pixel for pixel, but for the one the singing's got halfway across.
        let upto = (upto * self.k - x as f32).clamp(0.0, self.wide as f32);
        let (whole, part) = (upto as usize, ((upto - upto.floor()) * 255.0) as u32);
        let all = s.w;
        let rows = s.pixels_mut().as_chunks_mut::<4>().0.chunks_exact_mut(all).skip(y);
        for ((row, white), sung) in rows.zip(white.chunks_exact(self.wide)).zip(sung.chunks_exact(self.wide)) {
            let Some(row) = row.get_mut(x..) else { return };
            let lay = |row: &mut [[u8; 4]], words: &[[u8; 4]]| {
                for (p, c) in row.iter_mut().zip(words).filter(|(_, c)| c[3] < 255) {
                    let left = u32::from(c[3]) + 1;
                    let was = u32::from_le_bytes(*p);
                    let two = (((was & 0xff_00ff) * left) >> 8) & 0xff_00ff;
                    let one = (((was >> 8) & 0xff) * left) & 0xff00;
                    *p = (((two | one) + (u32::from_le_bytes(*c) & 0xff_ffff)) | 0xff00_0000).to_le_bytes();
                }
            };
            let whole = whole.min(row.len());
            let (before, after) = row.split_at_mut(whole);
            lay(before, sung);
            if let (Some(p), Some(w), Some(c)) = (after.first_mut(), white.get(whole), sung.get(whole)) {
                lay(std::slice::from_mut(p), &[std::array::from_fn(|i| ((u32::from(w[i]) * (255 - part) + u32::from(c[i]) * part) / 255) as u8)]);
            }
            lay(after.get_mut(1..).unwrap_or_default(), white.get(whole + 1..).unwrap_or_default());
        }
    }
}

/// Where the words begin: inside title safe, and their edge with them.
const LEFT: f32 = safe::title(640, 480).x as f32 + 6.0;
/// When each of the dots goes, and when all four of them are back.
const GOES: [f32; 4] = [2.0, 3.2, 4.4, 5.6];
const AGAIN: f32 = 6.1;

/// How many dots there are at `t`: it's as if it had never counted.
fn dots(t: f32) -> usize {
    let t = if t >= AGAIN { t - AGAIN } else { t };
    GOES.iter().filter(|at| t < **at).count()
}

/// The dots there are, each `r` from its middle to its edge and `apart` from the next, from `at` on.
fn count(s: &mut Stage, n: usize, at: P, r: f32, apart: f32, edge: f32) {
    for i in 0..n {
        let at = (at.0 + apart * i as f32, at.1);
        s.fill(&Path::circle(at, r + edge), &Map::ID, EDGE);
        s.fill(&Path::circle(at, r), &Map::ID, LETTER);
    }
}

/// What `Stage::glint` draws, for one that's as long as the picture: a ray at a time, so that nothing's laid between them.
fn rays(s: &mut Stage, at: P, long: f32, turn: f32, light: [f32; 3]) {
    let c = light.map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8);
    for i in 0..4 {
        let way = turn + i as f32 * PI / 2.0;
        let ray = Path::of(vec![at, toward(at, way - PI / 4.0, long * 0.045), toward(at, way, long), toward(at, way + PI / 4.0, long * 0.045)]);
        s.fill(&ray, &Map::ID, Paint::Round(at, long, &[(0.0, c), (0.25, c), (1.0, [0; 3])]).how(How::Add));
    }
    s.glow.spot(at, long * 0.5, light);
    s.glow.spot(at, long * 0.16, light.map(|v| v * 1.6));
}

impl Intro {
    /// What the sun does to a lens with a star filter on it: rays.
    fn sun(&self, s: &mut Stage, t: f32, out: f32) {
        let breath = 1.0 + 0.04 * wiggle(3, t, 0.7);
        s.glow.spot(SUN, 84.0, light([255, 214, 140], 0.10 + 0.34 * out));
        for (long, turn, much) in [(205.0 * breath * (0.4 + 0.6 * out), 0.42, 0.42 * out), (120.0 * (0.4 + 0.6 * out), 0.42 + PI / 4.0, 0.22 * out)] {
            rays(s, SUN, long, turn, [much, much * 0.72, much * 0.42]);
        }
    }

    /// And in front of everything: a string of its own ghosts, and a star wherever the water's bright enough.
    fn lights(&self, s: &mut Stage, t: f32, out: f32) {
        let to = (320.0 - SUN.0, 240.0 - SUN.1);
        for (far, r, c, much) in [(-0.62, 13.0, [120, 200, 255], 0.13), (0.62, 9.0, [255, 220, 150], 0.16), (1.02, 24.0, [255, 130, 90], 0.09), (1.30, 12.0, [150, 255, 200], 0.10)] {
            let at = (SUN.0 + to.0 * far, SUN.1 + to.1 * far);
            s.fill(&Path::sided(at, r, 6, 0.4), &Map::ID, Paint::Round(at, r, &[(0.0, mix([0; 3], c, 0.45)), (0.8, c), (1.0, mix([0; 3], c, 0.6))]).how(How::Add).much(much * (0.3 + 0.7 * out)));
        }
        // Each of them has a while, and then it's another, somewhere else down the sun's path.
        for i in 0..STARS {
            let at = t * 1.6 + i as f32 / STARS as f32;
            let (n, k) = (at.floor() as i32 as u32, at.rem_euclid(1.0));
            let what = n.wrapping_mul(31).wrapping_add(i * 7);
            let d = 7.0 + 118.0 * chance(what, 51).powf(1.4);
            let place = (SUN.0 + (chance(what, 52) - 0.5) * (74.0 + d * 0.5), SHORE + d);
            let px = s.pixels().as_chunks::<4>().0;
            let there = px.get((place.1 * s.k) as usize * s.w + (place.0 * s.k) as usize).map_or(0.0, |p| f32::from(p[1]) / 255.0);
            let much = smooth((there - 0.50) * 3.4) * hop_over(k);
            if much > 0.05 {
                star(s, place, (15.0 + 0.12 * d) * (0.5 + 0.5 * much), much);
            }
        }
    }
}

/// How many stars there are on the water at once, at the most.
const STARS: u32 = 16;

/// The picture's lines, only just.
fn lines(s: &mut Stage) {
    let w = s.w;
    for row in s.pixels_mut().as_chunks_mut::<4>().0.chunks_exact_mut(w).skip(1).step_by(2) {
        for p in row {
            let c = u32::from_le_bytes(*p);
            *p = (c - ((c >> 4) & 0x0f_0f0f)).to_le_bytes();
        }
    }
}

/// A set has only the end of it: how far in it starts, for four dots to be back by the time it stops.
const SET_FROM: f32 = 4.72;

impl Intro {
    /// What a set's big enough for: the sun, the dots, and somebody with their arm up.
    fn on_a_set(&mut self, s: &mut Stage, t: f32, who: u32) {
        self.lake(s, t, None);
        let t = t + SET_FROM;
        let mut all = Vec::new();
        somebody(t, STANDS_SMALL, who, true, &mut |path, what| {
            if what[0] == 255 && what != WIRE {
                all.push((path.clone(), what));
            }
        });
        // The sun's on the edge that's towards it, a pixel of it at the least.
        let edge = 3.0 + 0.6 / s.k;
        for (path, _) in &all {
            s.fill(path, &Map::shift(-edge, -edge / 3.0), [255, 196, 124]);
        }
        for (path, what) in &all {
            s.fill(path, &Map::ID, if *what == STEEL { [70, 22, 60] } else { [32, 10, 36] });
        }
        count(s, dots(t), (46.0, 268.0), 20.0, 64.0, 10.0);
    }
}

impl Board for Intro {
    fn draw(&mut self, s: &mut Stage, _camera: &mut Camera, t: f32, today: &Today) {
        let who = today.turn;
        if self.shot.as_ref().is_none_or(|k| (k.w, k.h, k.who) != (s.w, s.h, who)) {
            let (sky, each) = (sky(s.w, s.k, s.small(), who), if s.small() { 1 } else { 2 });
            self.shot = Some(Shot { w: s.w, h: s.h, who, each, mirror: mirrored(&sky, s.w, s.k, each), sky });
        }
        if s.small() {
            return self.on_a_set(s, t, who);
        }
        // It crosses in front of the sun, and the sun's out from behind its head as the last dot goes.
        let boat = (SUN.0 - 58.0 + 12.0 * (t - GOES[3] + 0.1), 290.0 + 0.9 * (t * 1.7).sin());
        let past_it = boat.0 + 58.0 - SUN.0;
        let out = 1.0 - 0.8 * smooth(span(past_it, -50.0, 12.0)) + 0.8 * past(span(past_it, -3.0, 5.0), 3.0);
        // It was all for the note, and it goes out of it when it goes out of them.
        let out = out * lerp(1.0, 0.34, smooth(span(t, AGAIN + 0.72, 0.70)));
        self.swan.get_or_insert_with(hired);
        self.lake(s, t, Some(boat));
        self.sun(s, t, out);
        if let Some(swan) = &self.swan {
            let m = put(boat.0, boat.1, 1.0, 0.012 * (t * 1.25 + 0.6).sin());
            s.cut(&Path::of(ROUND_IT.to_vec()), swan, SWAN, &m, How::Over, 1.0);
        }
        self.lights(s, t, out);
        let said = [t::LONG_INTRO.t(), t::LONG_INTRO_UNDER.t()];
        if self.lyric.as_ref().is_none_or(|l| l.of != said || l.k != s.k) {
            self.lyric = Some(Lyric::new(said, s.k));
        }
        if let Some(lyric) = &self.lyric {
            lyric.draw(s, lerp(LEFT - 2.0, lyric.to, 0.25 * (t / UP).clamp(0.0, 1.0)));
        }
        count(s, dots(t), (LEFT + 15.0, 321.0), 12.0, 35.0, 4.0);
        lines(s);
        self.singer(s, who, t);
        self.sequins(s, t);
        // The microphone catches the sun on its way up.
        let much = hop_over(span(t, 5.02, 0.62));
        if much > 0.0 {
            let j = joints(&pose(t, false), STANDS);
            let ball = j.above.at(j.ball);
            s.glint((ball.0 - 5.0, ball.1 - 5.0), 34.0 * much, 4, 0.42, [much, 0.88 * much, 0.66 * much]);
        }
        s.develop();
    }
}
