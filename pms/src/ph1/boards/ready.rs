//! WHENEVER YOU'RE READY: an orchestra of thirty-four, and somebody to conduct them, all holding the breath before the first note. They can't
//! start until there's a song.
//!
//! It's a paper theater. Everything in it is colored paper, cut with scissors, creased down the middle to stand up, and lit by one lamp, low on
//! the left: whatever faces it is light, whatever's past the crease isn't, and a white edge shows wherever the lamp finds the cut. The only
//! things that are truly round are the eyes, which are what a hole punch leaves. It's filmed a picture at a time, twelve a second, each piece
//! pushed along by hand, so nothing's ever quite still, and nothing's blurred.
//!
//! What each of them is, is in `FOLK`: no two have the same head, but for the twins on the flutes, and nobody's there to make up the number.
//! The one to watch is the one with the tuba, who took his breath when he was told to, and is no good at this.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use super::super::live::Camera;
use super::super::look;
use super::super::show::{Board, Today};
use crate::feed::fonts::{CONDENSED, Cast, Cut, NORMAL};
use crate::feed::motion::ease::{chance, lerp, rung, smooth, span, wiggle};
use crate::feed::motion::ink::{Path, put};
use crate::feed::motion::letters::word;
use crate::feed::motion::sheet::{Sheet, clouds};
use crate::feed::motion::{How, Paint, Stage, faint, lit};
use crate::feed::pic::{Rect, Rgb, mix};
use crate::feed::safe;
use crate::feed::shape::{Map, P};
use crate::lang::ph1 as t;

const MIDNIGHT: Rgb = [31, 44, 77];
const RED: Rgb = [228, 80, 47];
const OCHRE: Rgb = [233, 167, 43];
const SAGE: Rgb = [126, 165, 138];
const CREAM: Rgb = [246, 238, 218];
/// What eyes are punched out of.
const WHITE: Rgb = [252, 250, 242];
/// The same papers' darker sheets, and the two there are for wood.
const PINE: Rgb = [62, 104, 94];
const RUST: Rgb = [163, 52, 36];
const DENIM: Rgb = [84, 116, 166];
const NIGHT: Rgb = [17, 24, 46];
const WOOD: Rgb = [190, 98, 38];
const COCOA: Rgb = [104, 52, 36];
/// What faces are cut from.
const PINK: Rgb = [243, 166, 160];
const PEACH: Rgb = [247, 206, 168];
const TAN: Rgb = [214, 152, 98];
const NUT: Rgb = [150, 92, 60];
const DARK: Rgb = [102, 62, 48];

/// How many pictures a second it's filmed at.
const RATE: f32 = 12.0;
/// How many of a piece's own pixels there are to one of the picture's, for it to stay sharp when it's turned.
const FINE: f32 = 1.3;
/// Which way a shadow falls, for each unit something's off what's behind it.
const FALLS: P = (0.94, 0.52);

// --- Paper --------------------------------------------------------------------------------------------------------------------------------

/// How a piece takes the light.
#[derive(Clone, Copy)]
enum Shade {
    /// Bent a little about its middle: its left's lighter than its right, by this.
    Bent(f32),
    /// Creased along a line through a place, at an angle (0 is straight down), so that one side faces the lamp and the other doesn't.
    Creased(P, f32, f32),
}

/// Something cut out: what it's shaped like, of which paper, how far off what's under it, and how it's lit.
#[derive(Clone)]
struct Piece {
    path: Path,
    color: Rgb,
    lift: f32,
    shade: Shade,
}

fn cut(path: Path, color: Rgb, lift: f32) -> Piece {
    Piece { path, color, lift, shade: Shade::Bent(0.10) }
}

impl Piece {
    fn creased(self, at: P, angle: f32, much: f32) -> Piece {
        Piece { shade: Shade::Creased(at, angle, much), ..self }
    }

    fn bent(self, much: f32) -> Piece {
        Piece { shade: Shade::Bent(much), ..self }
    }
}

/// Pieces, glued one on another: a picture of them and of the shadow they throw together, over this box of their own plane.
struct Glued {
    at: [f32; 4],
    /// How many of its own pixels a unit is.
    k: f32,
    made: Made,
}

/// Where a row of pixels begins and ends, and where the first of them is among all there are; and from where to where there's nothing to be seen
/// through it.
#[derive(Clone, Copy)]
struct Row {
    from: usize,
    to: usize,
    at: usize,
    solid: (usize, usize),
}

enum Made {
    /// What's only ever pushed along or folded down: its rows, and each pixel's color, as much as there is of it. Nearly everything is, and it's
    /// laid for a tenth of what it takes to turn it.
    Flat(Vec<Row>, Vec<[u8; 4]>),
    /// What's turned as well, and where there's any of it: most of a box round an arm and a bow is nothing, and that takes as long to lay.
    Turns(Sheet, Path),
}

impl Glued {
    fn lay(&self, s: &mut Stage, m: &Map) {
        self.faint(s, m, 1.0);
    }

    fn faint(&self, s: &mut Stage, m: &Map, much: f32) {
        let (rows, px) = match &self.made {
            Made::Flat(rows, px) => (rows, px),
            Made::Turns(sheet, hull) => return s.cut(hull, sheet, self.at, m, How::Over, much),
        };
        let Map([a, _, x, _, d, y]) = *m;
        let (sx, sy) = (a * s.k / self.k, d * s.k / self.k);
        let (x, y) = ((x + self.at[0] * a) * s.k, (y + self.at[1] * d) * s.k);
        if !(sx > 0.01 && sy > 0.01 && (x + y).is_finite()) {
            return;
        }
        let (wide, much) = (s.w, (much.clamp(0.0, 1.0) * 256.0) as u16);
        let same = (sx - 1.0).abs() < 0.01 && much == 256;
        let (left, first) = (x.round() as i32, y.round() as i32);
        let last = first + (rows.len() as f32 * sy).round() as i32;
        for (n, row) in s.pixels_mut().as_chunks_mut::<4>().0.chunks_exact_mut(wide).enumerate().take(last.max(0) as usize).skip(first.max(0) as usize) {
            // Folded down, a paper's only so many of its rows.
            let own = ((n as i32 - first) as f32 + 0.5) / sy;
            let Some(&Row { from, to, at, solid }) = rows.get(own as usize) else { break };
            if same {
                let (a, b) = (from.max((-left).max(0) as usize), to.min((wide as i32 - left).max(0) as usize));
                // Most of it's only to be copied.
                let (c, d) = (solid.0.clamp(a, b.max(a)), solid.1.clamp(a, b.max(a)));
                for (a, b, whole) in [(a, c, false), (c, d, true), (d, b, false)] {
                    if a >= b {
                        continue;
                    }
                    let (to, of) = (&mut row[(left + a as i32) as usize..(left + b as i32) as usize], &px[at + a - from..at + b - from]);
                    if whole {
                        to.copy_from_slice(of);
                    } else {
                        to.iter_mut().zip(of).filter(|(_, c)| c[3] > 0).for_each(|(p, c)| over(p, *c));
                    }
                }
                continue;
            }
            let ends = |v: usize| ((left as f32 + v as f32 * sx) as i32).clamp(0, wide as i32) as usize;
            for (x, p) in row.iter_mut().enumerate().take(ends(to)).skip(ends(from)) {
                let own = (((x as i32 - left) as f32 + 0.5) / sx) as usize;
                if (from..to).contains(&own) {
                    let c = px[at + own - from];
                    over(p, if much == 256 { c } else { c.map(|v| ((u16::from(v) * much) >> 8) as u8) });
                }
            }
        }
    }
}

/// `c`, which is already as much of its color as there is of it, over `p`.
#[inline(always)]
fn over(p: &mut [u8; 4], c: [u8; 4]) {
    let k = 255 - u16::from(c[3]);
    *p = std::array::from_fn(|i| c[i] + ((u16::from(p[i]) * k + 128) >> 8) as u8);
}

/// Where pieces are cut and glued: somewhere to draw each one's shape, and the paper's grain.
struct Bench {
    stage: Stage,
    grain: Vec<f32>,
    /// How far back what's being cut out will stand, 0 to 1: the lamp's down at the front, so the further the darker, and the bluer.
    back: f32,
}

/// How big a piece there's room for on it: what goes right across the picture hangs over on both sides.
const ROOM: (usize, usize) = (704, 480);

impl Bench {
    fn new() -> Bench {
        let mut stage = Stage::new(ROOM.0, ROOM.1);
        stage.ground([0; 3]);
        // Sugar paper: rough all over, with short hairs in it, some light and some dark.
        let mut grain: Vec<f32> = (0..65536u32).map(|i| (chance(i, 5) - 0.5) * 0.055 + (clouds()[i as usize] - 0.5) * 0.10).collect();
        for n in 0..900u32 {
            let of = |k: u32| chance(n + 61, k);
            let (mut x, mut y, turn) = (of(1) * 256.0, of(2) * 256.0, of(3) * TAU);
            let light = if of(4) < 0.45 { -0.07 } else { 0.085 } * (0.4 + of(5));
            for _ in 0..3 + (of(6) * 7.0) as usize {
                grain[(y.rem_euclid(256.0) as usize & 255) * 256 + (x.rem_euclid(256.0) as usize & 255)] += light;
                (x, y) = (x + turn.cos(), y + turn.sin());
            }
        }
        Bench { stage, grain, back: 0.0 }
    }

    /// How much of each pixel in the box (from `x0`, `y0`, `w` by `h`) `path` covers, `m` having put it there.
    fn covers(&mut self, path: &Path, m: &Map, [x0, y0, w, h]: [usize; 4]) -> Vec<f32> {
        self.stage.fill(path, m, [255; 3]);
        let mut out = Vec::with_capacity(w * h);
        for row in self.stage.pixels_mut().as_chunks_mut::<{ ROOM.0 * 4 }>().0.iter_mut().skip(y0).take(h) {
            out.extend(row.as_chunks::<4>().0.iter().skip(x0).take(w).map(|p| f32::from(p[0]) / 255.0));
            // The whole row's wiped, not only the box: a piece wider than its box would leave the rest of itself for the next one.
            row.as_chunks_mut::<4>().0.fill([0, 0, 0, 255]);
        }
        out
    }

    /// `pieces`, the first of them at the back, at `k` pixels a unit, `off` in front of what's behind them all, for their origin to be at
    /// `home` in the picture.
    fn glue(&mut self, pieces: &[Piece], k: f32, off: f32, home: P, who: u32) -> Glued {
        self.glued(pieces, k, off, home, who, false)
    }

    /// The same, for what's to be turned about too: finer, to stay sharp.
    fn loose(&mut self, pieces: &[Piece], k: f32, off: f32, who: u32) -> Glued {
        self.glued(pieces, k * FINE, off, (0.0, 0.0), who, true)
    }

    fn glued(&mut self, pieces: &[Piece], k: f32, off: f32, home: P, who: u32, turns: bool) -> Glued {
        let b = pieces.iter().map(|p| p.path.bounds()).fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]);
        if !(b[2] > b[0] && b[3] > b[1]) {
            return Glued { at: [0.0, 0.0, 1.0, 1.0], k, made: Made::Flat(Vec::new(), Vec::new()) };
        }
        let room = off * 1.5 + 2.0;
        // Its own pixels are the picture's, where it stands: so it's as sharp as it was cut.
        let on = |v: f32, home: f32| ((v * k + home).floor() - home) / k;
        let (l, top) = (on(b[0] - 2.0 - off * 0.3, home.0), on(b[1] - 2.0 - off * 0.3, home.1));
        let (w, h) = ((((b[2] + room - l) * k).ceil() as usize).clamp(8, ROOM.0), (((b[3] + room - top) * k).ceil() as usize).clamp(8, ROOM.1));
        let (color, alpha) = self.lay(pieces, k, (l, top), (w, h), who, None);
        // What's behind has their shadow on it.
        let (dx, dy, r) = ((off * FALLS.0 * k) as usize, (off * FALLS.1 * k) as usize, (off * k * 0.33) as usize);
        let mut dark = alpha.clone();
        blur(&mut dark, w, h, r);
        let of = |x: usize, y: usize| {
            let i = y * w + x;
            let a = alpha[i];
            let s = if off > 0.0 && x >= dx && y >= dy { dark[(y - dy) * w + x - dx] * 0.52 } else { 0.0 };
            let all = a + (1.0 - a) * s;
            let c = std::array::from_fn(|n| ((color[i][n] * a + [8.0, 12.0, 28.0][n] * (1.0 - a) * s) / all.max(1e-4)).clamp(0.0, 255.0) as u8);
            (c, all)
        };
        let at = [l, top, w as f32 / k, h as f32 / k];
        if !turns {
            let (mut rows, mut px) = (Vec::with_capacity(h), Vec::with_capacity(w * h / 2));
            let mut row = Vec::with_capacity(w);
            for y in 0..h {
                row.clear();
                row.extend((0..w).map(|x| of(x, y)).map(|([r, g, b], a)| {
                    let a = (a.clamp(0.0, 1.0) * 255.0 + 0.5) as u32;
                    [(u32::from(b) * a / 255) as u8, (u32::from(g) * a / 255) as u8, (u32::from(r) * a / 255) as u8, a as u8]
                }));
                let from = row.iter().position(|p| p[3] > 1).unwrap_or(w);
                let to = row.iter().rposition(|p| p[3] > 1).map_or(from, |x| x + 1);
                // The longest there is without a hole in it.
                let (mut solid, mut run) = ((to, to), from);
                for (x, a) in row.iter().map(|p| p[3]).chain([0]).enumerate().take(to + 1).skip(from) {
                    if x == to || a < 255 {
                        if x - run > solid.1 - solid.0 {
                            solid = (run, x);
                        }
                        run = x + 1;
                    }
                }
                rows.push(Row { from, to, at: px.len(), solid });
                px.extend_from_slice(&row[from..to]);
            }
            px.shrink_to_fit();
            return Glued { at, k, made: Made::Flat(rows, px) };
        }
        let sheet = Sheet::new(w, h, of);
        // From the first to the last of each few rows.
        let (mut left, mut right) = (Vec::new(), Vec::new());
        for y in (0..h).step_by(8) {
            let to = (y + 8).min(h);
            let ends = sheet.px[y * w..to * w].iter().enumerate().filter(|(_, p)| p[3] > 1).map(|(i, _)| i % w).fold((w, 0), |a, x| (a.0.min(x), a.1.max(x + 1)));
            if ends.0 < ends.1 {
                for v in [y, to] {
                    left.push((l + ends.0 as f32 / k, top + v as f32 / k));
                    right.push((l + ends.1 as f32 / k, top + v as f32 / k));
                }
            }
        }
        left.extend(right.into_iter().rev());
        Glued { at, k, made: Made::Turns(sheet, Path::of(left)) }
    }

    /// The same, as the colors there are and how much of each: on top of `under`, if there's something there already.
    fn lay(&mut self, pieces: &[Piece], k: f32, (l, top): P, (w, h): (usize, usize), who: u32, under: Option<Vec<[f32; 3]>>) -> (Vec<[f32; 3]>, Vec<f32>) {
        // The hall's own edges are too far off to catch much.
        let rims = if under.is_some() { 0.08 } else { 0.74 };
        let mut alpha = vec![if under.is_some() { 1.0f32 } else { 0.0 }; w * h];
        let mut color = under.unwrap_or_else(|| vec![[0.0; 3]; w * h]);
        let m = Map([k, 0.0, -l * k, 0.0, k, -top * k]);
        let thick = (1.05 * k).round().max(1.0) as usize;
        for (n, piece) in pieces.iter().enumerate() {
            let b = piece.path.bounds();
            let (r, dx, dy) = ((piece.lift * k * 0.4) as usize, (piece.lift * FALLS.0 * k) as usize, (piece.lift * FALLS.1 * k) as usize);
            // The box it's in, and room round it for its edges and its shadow.
            let room = r * 2 + thick + 1;
            let from = |v: f32, o: f32, most: usize| (((v - o) * k) as i32 - room as i32).clamp(0, most as i32) as usize;
            let to = |v: f32, o: f32, d: usize, most: usize| (((v - o) * k).ceil() as i32 + (room + d) as i32).clamp(0, most as i32) as usize;
            let (x0, x1, y0, y1) = (from(b[0], l, w), to(b[2], l, dx, w), from(b[1], top, h), to(b[3], top, dy, h));
            if x1 <= x0 + 1 || y1 <= y0 + 1 {
                continue;
            }
            let (bw, bh) = (x1 - x0, y1 - y0);
            let here = self.covers(&piece.path, &m, [x0, y0, bw, bh]);
            if piece.lift > 0.0 {
                let mut dark = here.clone();
                blur(&mut dark, bw, bh, r);
                for y in dy..bh {
                    for x in dx..bw {
                        let s = dark[(y - dy) * bw + x - dx] * 0.58;
                        if s > 0.004 {
                            let c = &mut color[(y + y0) * w + x + x0];
                            *c = [c[0] * (1.0 - s), c[1] * (1.0 - s * 0.94), c[2] * (1.0 - s * 0.74)];
                        }
                    }
                }
            }
            let grain = (who.wrapping_mul(7919).wrapping_add(n as u32 * 4271) % 65536) as usize;
            // The whites of their eyes are seen from anywhere.
            let back = if piece.color == WHITE { self.back * 0.3 } else { self.back };
            let paper: [f32; 3] = std::array::from_fn(|c| f32::from(piece.color[c]) * (1.0 - back * [0.52, 0.47, 0.32][c]));
            let (mid, half) = ((b[0] + b[2]) / 2.0, ((b[2] - b[0]) / 2.0).max(1.0));
            for y in 0..bh {
                for x in 0..bw {
                    let i = y * bw + x;
                    let a = here[i];
                    if a < 0.004 {
                        continue;
                    }
                    let (u, v) = (l + ((x + x0) as f32 + 0.5) / k, top + ((y + y0) as f32 + 0.5) / k);
                    let light = match piece.shade {
                        Shade::Bent(much) => {
                            let s = (u - mid) / half;
                            1.0 - much * s - much * 0.6 * s.max(0.0) * s
                        }
                        Shade::Creased(at, angle, much) => {
                            let (sin, cos) = angle.sin_cos();
                            let d = (u - at.0) * cos + (v - at.1) * sin;
                            // Flat on both sides, a hair of light along the crease itself, and the far side a little lighter as it goes.
                            let side = (d * k * 0.8 + 0.5).clamp(0.0, 1.0);
                            let far = (d.abs() / half).min(1.0);
                            lerp(1.0 + much * (0.42 - 0.22 * far), 1.0 - much * (1.0 - 0.28 * far), side) + 0.10 * (1.0 - (d * k * 0.9).abs()).max(0.0)
                        }
                    };
                    let light = light + self.grain[(((y + y0) << 8) + x + x0 + grain) & 65535];
                    let left = here[i - thick.min(x)];
                    let right = here[(y + 1).min(bh - 1) * bw + (x + 1).min(bw - 1)];
                    let (rim, edge) = ((a - left).max(0.0) * rims, (a - right).max(0.0) * 0.24);
                    let to = &mut color[(y + y0) * w + x + x0];
                    for c in 0..3 {
                        // In the dark, paper goes blue: what light there is there comes off the hall.
                        let v = if light < 1.0 { paper[c] * (1.0 - (1.0 - light) * [1.08, 1.0, 0.78][c]) } else { paper[c] + (255.0 - paper[c]) * (light - 1.0) * 0.9 };
                        let v = v + (253.0 - v) * rim;
                        let v = v * (1.0 - edge);
                        to[c] += (v - to[c]) * a;
                    }
                    let all = &mut alpha[(y + y0) * w + x + x0];
                    *all += (1.0 - *all) * a;
                }
            }
        }
        (color, alpha)
    }
}

/// `v`, `w` by `h`, spread out by `r` each way.
fn blur(v: &mut [f32], w: usize, h: usize, r: usize) {
    if r == 0 {
        return;
    }
    let share = 1.0 / (2 * r + 1) as f32;
    let mut next = vec![0.0f32; v.len()];
    for _ in 0..2 {
        for (from, to) in v.chunks_exact(w).zip(next.chunks_exact_mut(w)) {
            let mut sum: f32 = from.iter().take(r).sum();
            for x in 0..w {
                sum += if x + r < w { from[x + r] } else { 0.0 };
                to[x] = sum * share;
                sum -= if x >= r { from[x - r] } else { 0.0 };
            }
        }
        let mut sums = vec![0.0f32; w];
        for row in next.chunks_exact(w).take(r) {
            sums.iter_mut().zip(row).for_each(|(s, p)| *s += p);
        }
        for y in 0..h {
            if y + r < h {
                sums.iter_mut().zip(&next[(y + r) * w..][..w]).for_each(|(s, p)| *s += p);
            }
            v[y * w..][..w].iter_mut().zip(&sums).for_each(|(p, s)| *p = s * share);
            if y >= r {
                sums.iter_mut().zip(&next[(y - r) * w..][..w]).for_each(|(s, p)| *s = (*s - p).max(0.0));
            }
        }
    }
}

// --- Scissors -----------------------------------------------------------------------------------------------------------------------------

fn flat(points: &[P]) -> Path {
    Path::of(points.to_vec())
}

/// Every corner of `path` up to `by` from where it was meant to be: nobody cuts straight along a line.
fn snipped(mut path: Path, who: u32, by: f32) -> Path {
    for (r, run) in path.runs.iter_mut().enumerate() {
        for (i, p) in run.iter_mut().enumerate() {
            let of = |k: u32| (chance(who.wrapping_mul(97).wrapping_add(r as u32 * 31 + k), i as u32) - 0.5) * 2.0 * by;
            *p = (p.0 + of(1), p.1 + of(2));
        }
    }
    path
}

/// `path` as scissors go round it: straight for as long as that's within `near` of the curve, and then a turn.
fn scissored(path: &Path, near: f32) -> Path {
    let runs = path.runs.iter().map(|run| {
        let mut out: Vec<P> = Vec::new();
        let mut i = 0;
        while i < run.len() {
            out.push(run[i]);
            let mut j = i + 1;
            // As far ahead as one straight cut does.
            while j < run.len() && j - i < 40 {
                let (a, b) = (run[i], run[(j + 1) % run.len()]);
                let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                let long = dx.hypot(dy).max(1e-6);
                if (i + 1..=j).any(|n| { let p = run[n % run.len()]; ((p.0 - a.0) * dy - (p.1 - a.1) * dx).abs() / long > near }) {
                    break;
                }
                j += 1;
            }
            i = j;
        }
        out
    });
    Path { runs: runs.filter(|r| r.len() > 2).collect() }
}

/// Something roundish about a place, `w` and `h` from its middle to its sides, as wide at the top as `top` and at the bottom as `low`, and as
/// square as `square` (1 is an ellipse, less is squarer).
fn lump((x, y): P, w: f32, h: f32, top: f32, low: f32, square: f32, n: usize) -> Path {
    Path::of((0..n).map(|i| {
        let (sin, cos) = ((i as f32 + 0.5) / n as f32 * TAU).sin_cos();
        let of = |v: f32| v.signum() * v.abs().powf(square);
        (x + of(cos) * w * lerp(top, low, sin * 0.5 + 0.5), y + of(sin) * h)
    }).collect())
}

/// A strip along `points`, `a` across where it begins and `b` where it ends.
fn strip(points: &[P], a: f32, b: f32) -> Path {
    Path::ribbon(points, |k| lerp(a, b, k))
}

/// From `a` to `c` with an elbow at `b`: not a sharp one.
fn bent(a: P, b: P, c: P) -> [P; 7] {
    let of = |p: P, q: P, k: f32| (lerp(p.0, q.0, k), lerp(p.1, q.1, k));
    let (p, q) = (of(a, b, 0.62), of(b, c, 0.38));
    let round = |k: f32| of(of(p, b, k), of(b, q, k), k);
    [a, p, round(0.25), round(0.5), round(0.75), q, c]
}

fn at(path: Path, x: f32, y: f32, scale: f32, turn: f32) -> Path {
    path.moved(&put(x, y, scale, turn))
}

// --- Who they are -------------------------------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Debug)]
enum Hair {
    /// None but at the sides.
    Bald,
    Parted,
    Fringe,
    Bob,
    Bun,
    Beehive,
    Afro,
    Curls,
    Quiff,
    Spikes,
    Long,
    Pigtails,
    Flat,
    /// Four hairs, taken all the way across.
    Over,
    Crop,
    Beret,
    /// None to be seen, under a scarf that's tied beneath the chin.
    Scarf,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Nose {
    Wedge,
    Button,
    Long,
    Hook,
    Broad,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Lip {
    Bare,
    Handlebar,
    Walrus,
    Pencil,
    Goat,
    Beard,
    Chops,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Specs {
    None,
    Round,
    Square,
    Cat,
    Half,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Mouth {
    Shut,
    Oh,
    Grit,
    Tongue,
    Smile,
    Wobble,
    Down,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Coat {
    Tails,
    Jacket,
    Dots,
    Stripes,
    Polo,
    Buttons,
    Braces,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Plays {
    Violin,
    Viola,
    Cello,
    Bass,
    Flute,
    Oboe,
    Clarinet,
    Bassoon,
    Horn,
    Trumpet,
    Trombone,
    Tuba,
    Timpani,
    Drum,
    Gong,
    Cymbals,
    Triangle,
    Snare,
    Harp,
}

/// Something about somebody that nobody else has.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Also {
    Nothing,
    Hoops,
    Pearls,
    Flower,
    Plaster,
    Freckles,
    Pencil,
}

#[derive(Clone, Copy)]
struct Player {
    /// Where the middle of the head is, and how big all of it is.
    at: P,
    size: f32,
    plays: Plays,
    skin: Rgb,
    /// The head: from its middle to its sides, to its top, and how wide its top and its jaw are.
    head: [f32; 4],
    hair: Hair,
    dyed: Rgb,
    nose: Nose,
    lip: Lip,
    specs: Specs,
    mouth: Mouth,
    coat: Coat,
    cloth: Rgb,
    trim: Rgb,
    /// How big the eyes are, how far apart, and how far the lids are down.
    eyes: [f32; 3],
    /// How steep the brows are: up in the middle for the worried, down for the cross.
    brow: f32,
    also: Also,
}

const NOBODY: Player = Player { at: (0.0, 0.0), size: 1.0, plays: Plays::Violin, skin: PEACH, head: [17.0, 21.0, 1.0, 0.9], hair: Hair::Crop, dyed: COCOA, nose: Nose::Wedge, lip: Lip::Bare, specs: Specs::None, mouth: Mouth::Shut, coat: Coat::Jacket, cloth: SAGE, trim: CREAM, eyes: [5.0, 7.6, 0.0], brow: 0.0, also: Also::Nothing };

/// All of them, the furthest back first. The one with the tuba is `TUBA`.
const FOLK: [Player; 34] = [
    // At the very back, standing up: the gong, and the drum with the name on it.
    Player { at: (124.0, 143.0), size: 0.94, plays: Plays::Gong, skin: PEACH, head: [15.0, 22.0, 0.9, 0.98], hair: Hair::Spikes, dyed: RUST, nose: Nose::Long, specs: Specs::Square, cloth: DENIM, coat: Coat::Polo, eyes: [4.8, 7.6, 0.0], brow: 0.0, ..NOBODY },
    Player { at: (316.0, 140.0), size: 0.98, plays: Plays::Drum, skin: PEACH, head: [16.0, 20.0, 1.0, 0.92], hair: Hair::Bald, dyed: RED, nose: Nose::Broad, lip: Lip::Beard, cloth: OCHRE, coat: Coat::Stripes, trim: RUST, eyes: [5.0, 7.4, 0.0], brow: 0.35, ..NOBODY },
    // What else is hit, and brass.
    Player { at: (42.0, 183.0), size: 1.04, plays: Plays::Timpani, skin: NUT, head: [17.0, 22.0, 0.94, 0.98], hair: Hair::Flat, dyed: NIGHT, nose: Nose::Broad, mouth: Mouth::Grit, cloth: OCHRE, coat: Coat::Braces, trim: RED, eyes: [5.2, 7.8, 0.0], brow: 0.25, ..NOBODY },
    Player { at: (96.0, 189.0), size: 0.96, plays: Plays::Trombone, skin: PEACH, head: [15.0, 24.0, 0.96, 0.84], hair: Hair::Over, dyed: COCOA, nose: Nose::Hook, lip: Lip::Pencil, cloth: PINE, coat: Coat::Tails, eyes: [4.8, 6.8, 0.0], brow: -0.3, ..NOBODY },
    Player { at: (150.0, 174.0), size: 1.0, plays: Plays::Trombone, skin: DARK, head: [18.0, 20.0, 0.96, 1.0], hair: Hair::Afro, dyed: NIGHT, nose: Nose::Button, cloth: CREAM, coat: Coat::Dots, trim: RED, eyes: [5.6, 8.0, 0.0], brow: 0.0, also: Also::Hoops, ..NOBODY },
    Player { at: (197.0, 189.0), size: 0.92, plays: Plays::Trumpet, skin: PINK, head: [18.0, 19.0, 0.92, 1.06], hair: Hair::Quiff, dyed: COCOA, nose: Nose::Button, cloth: RED, coat: Coat::Tails, eyes: [5.0, 7.6, 0.0], brow: 0.2, ..NOBODY },
    Player { at: (251.0, 172.0), size: 1.0, plays: Plays::Trumpet, skin: TAN, head: [16.0, 21.0, 1.0, 0.86], hair: Hair::Bob, dyed: NIGHT, nose: Nose::Wedge, cloth: SAGE, coat: Coat::Jacket, eyes: [4.8, 7.0, 0.0], brow: -0.2, ..NOBODY },
    Player { at: (394.0, 181.0), size: 0.92, plays: Plays::Snare, skin: TAN, head: [17.0, 20.0, 1.0, 0.94], hair: Hair::Pigtails, dyed: RUST, nose: Nose::Button, mouth: Mouth::Tongue, cloth: RED, coat: Coat::Stripes, trim: CREAM, eyes: [5.2, 7.8, 0.0], brow: 0.2, also: Also::Freckles, ..NOBODY },
    Player { at: (453.0, 194.0), size: 0.74, plays: Plays::Triangle, skin: PINK, head: [18.0, 18.0, 1.0, 0.94], hair: Hair::Bun, dyed: CREAM, nose: Nose::Button, specs: Specs::Round, mouth: Mouth::Shut, cloth: PINE, coat: Coat::Buttons, eyes: [5.2, 7.8, 0.0], brow: -0.4, also: Also::Pearls, ..NOBODY },
    Player { at: (523.0, 182.0), size: 1.26, plays: Plays::Tuba, skin: PINK, head: [19.0, 19.0, 0.82, 1.08], hair: Hair::Crop, dyed: COCOA, nose: Nose::Button, cloth: SAGE, coat: Coat::Braces, trim: COCOA, eyes: [5.4, 7.2, 0.0], brow: 0.4, ..NOBODY },
    Player { at: (591.0, 172.0), size: 0.98, plays: Plays::Cymbals, skin: PEACH, head: [15.0, 23.0, 1.04, 0.8], hair: Hair::Parted, dyed: NIGHT, nose: Nose::Long, mouth: Mouth::Oh, cloth: CREAM, coat: Coat::Tails, trim: NIGHT, eyes: [5.4, 7.0, 0.0], brow: 0.5, ..NOBODY },
    // The harp, the horns, the woodwind, and a double bass at the end of it.
    Player { at: (52.0, 274.0), plays: Plays::Harp, skin: PEACH, head: [15.0, 22.0, 1.0, 0.82], hair: Hair::Long, dyed: OCHRE, nose: Nose::Long, mouth: Mouth::Smile, cloth: RED, coat: Coat::Dots, trim: CREAM, eyes: [5.0, 7.0, 0.35], brow: 0.1, ..NOBODY },
    Player { at: (110.0, 275.0), size: 0.94, plays: Plays::Horn, skin: PINK, head: [19.0, 20.0, 0.9, 1.08], hair: Hair::Bald, dyed: CREAM, nose: Nose::Broad, lip: Lip::Walrus, cloth: DENIM, coat: Coat::Buttons, trim: OCHRE, eyes: [4.6, 7.0, 0.0], brow: 0.0, ..NOBODY },
    Player { at: (161.0, 262.0), plays: Plays::Horn, skin: NUT, head: [16.0, 21.0, 1.0, 0.9], hair: Hair::Beehive, dyed: NIGHT, nose: Nose::Wedge, cloth: OCHRE, coat: Coat::Dots, trim: RED, eyes: [5.2, 7.4, 0.0], brow: -0.2, also: Also::Hoops, ..NOBODY },
    Player { at: (212.0, 250.0), size: 1.04, plays: Plays::Clarinet, skin: PEACH, head: [14.0, 24.0, 1.0, 0.94], hair: Hair::Parted, dyed: RUST, nose: Nose::Long, specs: Specs::Round, cloth: CREAM, coat: Coat::Polo, eyes: [5.0, 7.0, 0.0], brow: 0.3, ..NOBODY },
    Player { at: (296.0, 255.0), size: 0.98, plays: Plays::Flute, skin: TAN, head: [16.0, 20.0, 1.0, 0.9], hair: Hair::Fringe, dyed: NIGHT, nose: Nose::Button, cloth: PINE, coat: Coat::Polo, eyes: [5.0, 7.4, 0.0], brow: 0.0, ..NOBODY },
    Player { at: (347.0, 255.0), size: 0.98, plays: Plays::Flute, skin: TAN, head: [16.0, 20.0, 1.0, 0.9], hair: Hair::Fringe, dyed: NIGHT, nose: Nose::Button, cloth: PINE, coat: Coat::Polo, eyes: [5.0, 7.4, 0.0], brow: 0.0, ..NOBODY },
    Player { at: (426.0, 266.0), size: 0.94, plays: Plays::Oboe, skin: PEACH, head: [16.0, 21.0, 0.9, 0.96], hair: Hair::Curls, dyed: RED, nose: Nose::Wedge, cloth: OCHRE, coat: Coat::Jacket, eyes: [5.6, 7.2, 0.0], brow: 0.5, also: Also::Freckles, ..NOBODY },
    Player { at: (470.0, 253.0), size: 1.02, plays: Plays::Clarinet, skin: DARK, head: [17.0, 21.0, 1.0, 0.96], hair: Hair::Crop, dyed: NIGHT, nose: Nose::Broad, lip: Lip::Goat, specs: Specs::Square, cloth: CREAM, coat: Coat::Jacket, eyes: [5.0, 8.0, 0.0], brow: -0.1, ..NOBODY },
    Player { at: (513.0, 269.0), plays: Plays::Bassoon, skin: PINK, head: [14.0, 23.0, 0.9, 0.9], hair: Hair::Bun, dyed: COCOA, nose: Nose::Hook, specs: Specs::Cat, cloth: RED, coat: Coat::Buttons, trim: OCHRE, eyes: [4.8, 7.0, 0.0], brow: 0.0, ..NOBODY },
    Player { at: (557.0, 282.0), size: 0.86, plays: Plays::Oboe, skin: PEACH, head: [18.0, 19.0, 0.96, 1.0], hair: Hair::Scarf, dyed: OCHRE, nose: Nose::Button, cloth: DENIM, coat: Coat::Jacket, eyes: [5.0, 7.4, 0.0], brow: 0.2, ..NOBODY },
    Player { at: (598.0, 248.0), size: 1.16, plays: Plays::Bass, skin: TAN, head: [17.0, 23.0, 0.9, 1.0], hair: Hair::Flat, dyed: CREAM, nose: Nose::Broad, lip: Lip::Handlebar, cloth: PINE, coat: Coat::Tails, eyes: [4.8, 7.6, 0.0], brow: -0.3, ..NOBODY },
    // Strings, in two rows, on either side of whoever's conducting.
    Player { at: (62.0, 356.0), size: 1.02, plays: Plays::Violin, skin: NUT, head: [16.0, 21.0, 1.0, 0.88], hair: Hair::Bun, dyed: NIGHT, nose: Nose::Wedge, mouth: Mouth::Shut, cloth: CREAM, coat: Coat::Dots, trim: SAGE, eyes: [5.0, 7.4, 0.0], brow: -0.2, also: Also::Pearls, ..NOBODY },
    Player { at: (140.0, 337.0), size: 1.16, plays: Plays::Violin, skin: PEACH, head: [16.0, 22.0, 0.96, 0.9], hair: Hair::Parted, dyed: OCHRE, nose: Nose::Hook, lip: Lip::Handlebar, cloth: RED, coat: Coat::Tails, eyes: [5.0, 7.2, 0.0], brow: -0.4, ..NOBODY },
    Player { at: (203.0, 350.0), size: 1.0, plays: Plays::Violin, skin: PINK, head: [18.0, 19.0, 0.94, 1.02], hair: Hair::Curls, dyed: CREAM, nose: Nose::Button, specs: Specs::Half, mouth: Mouth::Smile, cloth: DENIM, coat: Coat::Buttons, trim: CREAM, eyes: [5.0, 7.6, 0.0], brow: 0.2, ..NOBODY },
    Player { at: (440.0, 337.0), size: 1.12, plays: Plays::Viola, skin: PEACH, head: [16.0, 23.0, 0.9, 0.98], hair: Hair::Quiff, dyed: PINE, nose: Nose::Wedge, specs: Specs::Round, mouth: Mouth::Wobble, cloth: SAGE, coat: Coat::Jacket, eyes: [5.4, 7.4, 0.0], brow: 0.6, ..NOBODY },
    Player { at: (502.0, 352.0), size: 1.02, plays: Plays::Viola, skin: NUT, head: [18.0, 20.0, 0.96, 1.0], hair: Hair::Afro, dyed: RUST, nose: Nose::Button, mouth: Mouth::Oh, cloth: OCHRE, coat: Coat::Buttons, trim: RED, eyes: [5.4, 8.0, 0.0], brow: 0.2, ..NOBODY },
    Player { at: (576.0, 338.0), size: 1.14, plays: Plays::Viola, skin: PINK, head: [15.0, 24.0, 1.0, 0.9], hair: Hair::Over, dyed: NIGHT, nose: Nose::Long, lip: Lip::Chops, mouth: Mouth::Down, cloth: CREAM, coat: Coat::Tails, trim: NIGHT, eyes: [4.6, 7.0, 0.35], brow: 0.0, ..NOBODY },
    Player { at: (42.0, 424.0), size: 1.12, plays: Plays::Violin, skin: PEACH, head: [15.0, 21.0, 1.06, 0.8], hair: Hair::Bob, dyed: RED, nose: Nose::Button, mouth: Mouth::Tongue, cloth: PINE, coat: Coat::Dots, trim: OCHRE, eyes: [5.6, 7.4, 0.0], brow: 0.1, ..NOBODY },
    Player { at: (106.0, 403.0), size: 1.26, plays: Plays::Violin, skin: TAN, head: [18.0, 21.0, 0.9, 1.04], hair: Hair::Bald, dyed: NIGHT, nose: Nose::Broad, lip: Lip::Pencil, mouth: Mouth::Grit, cloth: OCHRE, coat: Coat::Tails, eyes: [5.0, 7.6, 0.0], brow: 0.4, ..NOBODY },
    Player { at: (184.0, 417.0), size: 1.14, plays: Plays::Violin, skin: DARK, head: [15.0, 22.0, 1.0, 0.84], hair: Hair::Long, dyed: NIGHT, nose: Nose::Wedge, cloth: SAGE, coat: Coat::Polo, eyes: [5.2, 7.2, 0.35], brow: -0.1, also: Also::Flower, ..NOBODY },
    Player { at: (458.0, 401.0), size: 1.24, plays: Plays::Cello, skin: TAN, head: [16.0, 21.0, 1.0, 0.86], hair: Hair::Quiff, dyed: NIGHT, nose: Nose::Hook, mouth: Mouth::Shut, cloth: RED, coat: Coat::Jacket, eyes: [5.0, 7.4, 0.0], brow: -0.5, also: Also::Plaster, ..NOBODY },
    Player { at: (536.0, 419.0), size: 1.10, plays: Plays::Cello, skin: PEACH, head: [17.0, 20.0, 1.0, 0.92], hair: Hair::Beret, dyed: PINE, nose: Nose::Wedge, mouth: Mouth::Smile, cloth: DENIM, coat: Coat::Stripes, trim: CREAM, eyes: [5.0, 7.4, 0.35], brow: 0.0, ..NOBODY },
    Player { at: (599.0, 405.0), size: 1.24, plays: Plays::Cello, skin: DARK, head: [16.0, 22.0, 0.94, 0.94], hair: Hair::Beehive, dyed: COCOA, nose: Nose::Broad, mouth: Mouth::Shut, cloth: OCHRE, coat: Coat::Dots, trim: RUST, eyes: [5.2, 7.6, 0.0], brow: 0.1, also: Also::Pencil, ..NOBODY },
];
const TUBA: usize = 9;
/// The rows they're in: where each ends, and which tier it's on.
const ROWS: [(usize, usize); 5] = [(2, 0), (11, 0), (22, 1), (28, 2), (34, 2)];
/// How far out of the lamp's reach each tier is.
const BACK: [f32; 3] = [0.46, 0.22, 0.0];

impl Player {
    /// How far the face is to one side of the head: they're all turned to whoever's conducting.
    fn turned(&self) -> f32 {
        ((320.0 - self.at.0) / 300.0).clamp(-1.0, 1.0) * 3.4
    }

    fn who(&self) -> u32 {
        (self.at.0 * 3.0 + self.at.1 * 41.0) as u32
    }

    fn eye(&self, right: bool) -> P {
        (self.turned() + if right { self.eyes[1] } else { -self.eyes[1] }, -3.0)
    }

    /// Where a mouthpiece goes.
    fn lips(&self) -> P {
        (self.turned() * 1.1, self.head[1] * 0.60)
    }

    fn bows(&self) -> bool {
        matches!(self.plays, Plays::Violin | Plays::Viola | Plays::Cello | Plays::Bass)
    }

    fn blows(&self) -> bool {
        use Plays::*;
        matches!(self.plays, Flute | Oboe | Clarinet | Bassoon | Horn | Trumpet | Trombone | Tuba)
    }

    /// The head's outline at an angle, `by` further out.
    fn round(&self, a: f32, by: f32) -> P {
        let [w, h, top, low] = self.head;
        let (sin, cos) = a.sin_cos();
        let of = |v: f32| v.signum() * v.abs().powf(0.86);
        ((of(cos) * w * lerp(top, low, sin * 0.5 + 0.5)) * (w + by) / w, of(sin) * (h + by))
    }

    /// Hair over the top of the head, from one temple round to the other `by` further out than it, and back along `line`, which is in heads.
    fn crown(&self, by: f32, from: f32, to: f32, line: &[P]) -> Path {
        let [w, h, ..] = self.head;
        let mut run: Vec<P> = (0..=9).map(|i| self.round(lerp(from, to, i as f32 / 9.0), by)).collect();
        run.extend(line.iter().map(|p| (p.0 * w, p.1 * h)));
        Path::of(run)
    }

    fn head(&self) -> Vec<Piece> {
        let [w, h, _, low] = self.head;
        let (f, who, hair) = (self.turned(), self.who(), self.dyed);
        let snip = |p: Path, n: u32| snipped(p, who + n, 0.5);
        let mut out = Vec::with_capacity(24);
        // Behind it: what hair hangs down there.
        match self.hair {
            Hair::Bob => out.push(cut(snip(flat(&[(-w - 5.0, -h * 0.3), (-w * 0.6, -h - 4.0), (w * 0.6, -h - 4.0), (w + 5.0, -h * 0.3), (w + 8.0, h * 0.72), (w * 0.4, h * 0.60), (-w * 0.4, h * 0.60), (-w - 8.0, h * 0.72)]), 1), lit(hair, -0.12), 1.0)),
            Hair::Long => out.push(cut(snip(flat(&[(-w - 4.0, -h * 0.4), (-w * 0.5, -h - 4.0), (w * 0.5, -h - 4.0), (w + 4.0, -h * 0.4), (w + 7.0, h * 0.7), (w + 4.0, h * 1.75), (w * 0.3, h * 1.6), (-w * 0.3, h * 1.6), (-w - 5.0, h * 1.75), (-w - 7.0, h * 0.7)]), 1), lit(hair, -0.12), 1.0)),
            Hair::Afro => out.push(cut(snip(lump((0.0, -h * 0.30), w + 13.0, h + 7.0, 1.0, 0.94, 0.95, 17), 1), hair, 1.0).bent(0.20)),
            Hair::Beehive => out.push(cut(snip(flat(&[(-w - 4.0, h * 0.05), (-w - 7.0, -h * 0.6), (-w - 1.0, -h * 1.25), (-w * 0.55, -h * 1.75), (w * 0.05, -h * 1.92), (w * 0.62, -h * 1.72), (w + 1.0, -h * 1.2), (w + 6.0, -h * 0.55), (w + 4.0, h * 0.05)]), 1), hair, 1.0).bent(0.18)),
            Hair::Bun => out.push(cut(snip(lump((f * 0.5, -h - 5.0), 9.5, 8.5, 1.0, 1.0, 1.0, 10), 1), hair, 1.0).bent(0.2)),
            Hair::Pigtails => {
                for side in [-1.0f32, 1.0] {
                    out.push(cut(snip(flat(&[(side * (w - 1.0), -4.0), (side * (w + 7.0), -11.0), (side * (w + 15.0), -4.0), (side * (w + 14.0), 10.0), (side * (w + 9.0), 22.0), (side * (w + 5.0), 9.0)]), if side < 0.0 { 1 } else { 2 }), hair, 1.0));
                }
            }
            Hair::Curls => {
                for i in 0..9u32 {
                    let a = PI * 0.92 + i as f32 / 8.0 * PI * 1.16;
                    let (x, y) = self.round(a, 1.5);
                    out.push(cut(snip(lump((x, y), 8.0, 7.6, 1.0, 1.0, 1.0, 9), 10 + i), lit(hair, if i % 2 == 0 { 0.0 } else { -0.10 }), 1.0).bent(0.16));
                }
            }
            Hair::Scarf => {
                out.push(cut(snip(flat(&[(-w - 6.0, h * 0.2), (-w - 5.0, -h * 0.6), (-w * 0.5, -h - 7.0), (w * 0.4, -h - 7.5), (w + 5.0, -h * 0.6), (w + 6.0, h * 0.2), (w * 0.7, h + 5.0), (-w * 0.7, h + 5.0)]), 1), lit(hair, -0.14), 1.0));
            }
            _ => {}
        }
        // Ears, and the head on them, creased down where the nose is.
        for side in [-1.0f32, 1.0] {
            let x = side * (w * 0.98) - f * 0.35;
            out.push(cut(snip(lump((x, 0.5), 4.6, 6.4, 1.0, 0.8, 1.0, 8), 3), lit(self.skin, -0.06), 0.8));
        }
        let skull = Path::of((0..18).map(|i| self.round((i as f32 + 0.5) / 18.0 * TAU, 0.0)).collect());
        out.push(cut(snip(skull, 5), self.skin, 1.6).creased((f, 0.0), 0.0, 0.17));
        let shade = lit(self.skin, -0.22);
        if self.also == Also::Freckles {
            for (i, (x, y)) in [(-10.0, 4.0), (-7.0, 6.5), (-11.5, 7.5), (8.0, 5.0), (11.0, 6.5), (7.5, 8.5)].into_iter().enumerate() {
                out.push(cut(at(Path::sided((0.0, 0.0), 1.0, 5, i as f32), x + f, y, 1.0, 0.0), mix(self.skin, RUST, 0.7), 0.0));
            }
        }
        // Full cheeks, for whoever's about to blow; the one with the tuba's are done as they fill.
        if self.blows() && self.plays != Plays::Tuba {
            for side in [-1.0f32, 1.0] {
                out.push(cut(snip(lump((side * (w * low * 0.62) + f, h * 0.44), 7.4, 6.8, 1.0, 1.0, 1.0, 11), if side < 0.0 { 40 } else { 41 }), mix(self.skin, RED, 0.24), 1.0).bent(0.2));
            }
        }
        // The mouth, where there's nothing at it.
        let y = h * 0.60;
        let dark = COCOA;
        if !self.blows() {
            match self.mouth {
                Mouth::Shut => out.push(cut(snip(flat(&[(f - 5.0, y - 1.0), (f + 5.5, y - 1.6), (f + 5.0, y + 0.8), (f - 4.6, y + 1.2)]), 50), dark, 0.0)),
                Mouth::Oh => out.push(cut(snip(lump((f, y + 0.5), 3.6, 4.4, 1.0, 1.0, 1.0, 9), 50), dark, 0.0)),
                Mouth::Grit => {
                    out.push(cut(snip(flat(&[(f - 8.0, y - 3.0), (f + 8.0, y - 3.0), (f + 7.0, y + 3.0), (f - 7.0, y + 3.0)]), 50), dark, 0.0));
                    out.push(cut(flat(&[(f - 6.8, y - 2.0), (f + 6.8, y - 2.0), (f + 6.0, y + 2.0), (f - 6.0, y + 2.0)]), CREAM, 0.0));
                    for x in [-3.4, 0.0, 3.4] {
                        out.push(cut(Path::rect(f + x - 0.4, y - 2.0, 0.8, 4.0), dark, 0.0));
                    }
                }
                Mouth::Tongue => {
                    out.push(cut(snip(flat(&[(f - 6.0, y - 1.4), (f + 6.0, y - 1.4), (f + 5.0, y + 0.9), (f - 5.0, y + 0.9)]), 50), dark, 0.0));
                    out.push(cut(snip(flat(&[(f + 1.4, y - 0.4), (f + 6.4, y - 1.0), (f + 7.0, y + 4.4), (f + 4.4, y + 6.0), (f + 1.8, y + 4.4)]), 51), RED, 0.6));
                }
                Mouth::Smile => out.push(cut(snip(flat(&[(f - 7.0, y - 3.4), (f - 3.0, y - 0.2), (f + 3.0, y - 0.2), (f + 7.0, y - 3.4), (f + 4.0, y + 2.6), (f - 4.0, y + 2.6)]), 50), dark, 0.0)),
                Mouth::Wobble => out.push(cut(strip(&[(f - 7.0, y + 1.0), (f - 4.0, y - 1.6), (f - 1.0, y + 1.4), (f + 2.0, y - 1.6), (f + 5.0, y + 1.4), (f + 7.0, y - 0.4)], 2.0, 2.0), dark, 0.0)),
                Mouth::Down => out.push(cut(strip(&[(f - 6.5, y + 2.6), (f - 3.0, y - 0.6), (f + 3.0, y - 0.6), (f + 6.5, y + 2.6)], 2.2, 2.2), dark, 0.0)),
            }
        }
        // What's round the mouth, or over it.
        match self.lip {
            Lip::Bare => {}
            Lip::Handlebar => {
                for side in [-1.0f32, 1.0] {
                    out.push(cut(snip(flat(&[(f, y - 6.4), (f + side * 7.0, y - 5.6), (f + side * 12.5, y - 9.6), (f + side * 14.5, y - 13.0), (f + side * 15.4, y - 7.0), (f + side * 10.0, y - 1.2), (f + side * 2.0, y - 2.4)]), if side < 0.0 { 60 } else { 61 }), mix(hair, COCOA, 0.15), 1.0));
                }
            }
            Lip::Walrus => out.push(cut(snip(flat(&[(f - 3.0, y - 7.0), (f + 3.0, y - 7.0), (f + 12.0, y - 2.4), (f + 14.0, y + 6.0), (f + 6.0, y + 2.0), (f, y + 1.0), (f - 6.0, y + 2.0), (f - 14.0, y + 6.0), (f - 12.0, y - 2.4)]), 60), hair, 1.2).creased((f, y), 0.0, 0.14)),
            Lip::Pencil => {
                for side in [-1.0f32, 1.0] {
                    out.push(cut(flat(&[(f + side * 1.0, y - 4.6), (f + side * 7.5, y - 2.6), (f + side * 8.4, y - 1.2), (f + side * 1.0, y - 3.0)]), NIGHT, 0.0));
                }
            }
            Lip::Goat => out.push(cut(snip(flat(&[(f - 4.6, y + 4.0), (f + 4.6, y + 4.0), (f + 4.0, y + 12.0), (f + 0.4, y + 18.0), (f - 4.0, y + 12.0)]), 60), hair, 1.0).creased((f, y), 0.0, 0.16)),
            Lip::Beard => {
                let mut run: Vec<P> = (0..=10).map(|i| self.round(lerp(-0.12, PI + 0.12, i as f32 / 10.0), if i % 2 == 0 { 3.0 } else { 8.0 })).collect();
                run.extend([(-w * 0.62, h * 0.24), (f - 6.0, y - 6.0), (f, y - 4.6), (f + 6.0, y - 6.0), (w * 0.62, h * 0.24)]);
                let hole = lump((f, y + 1.0), 4.4, 2.4, 1.0, 1.0, 1.0, 8);
                let mut beard = snip(Path::of(run), 60);
                beard.runs.extend(hole.runs.iter().map(|r| r.iter().rev().copied().collect::<Vec<P>>()));
                out.push(cut(beard, hair, 1.4).creased((f, y), 0.0, 0.15));
            }
            Lip::Chops => {
                for side in [-1.0f32, 1.0] {
                    out.push(cut(snip(flat(&[(side * w * 0.98, -h * 0.30), (side * (w * 0.98 + 1.0), h * 0.3), (side * w * 0.72, h * 0.72), (side * w * 0.40, h * 0.50), (side * w * 0.66, h * 0.16), (side * w * 0.72, -h * 0.26)]), if side < 0.0 { 60 } else { 61 }), hair, 0.8));
                }
            }
        }
        // Eyes: the only things here that scissors had nothing to do with.
        let r = self.eyes[0];
        for right in [false, true] {
            let e = self.eye(right);
            out.push(cut(Path::sided(e, r, 24, 0.0), WHITE, 0.7).bent(0.05));
            if self.eyes[2] > 0.0 {
                let low = lerp(-r, r, self.eyes[2]);
                let half = (r * r - low * low).max(0.0).sqrt();
                let a = (low / r).asin();
                let mut run: Vec<P> = (0..=8).map(|i| lerp(PI - a, TAU + a, i as f32 / 8.0)).map(|a| (e.0 + a.cos() * (r + 0.7), e.1 + a.sin() * (r + 0.7))).collect();
                run.push((e.0 + half, e.1 + low));
                out.push(cut(Path::of(run), lit(self.skin, -0.10), 0.7));
            }
        }
        // The nose's folded out of the crease: the side the lamp's on, and the side it isn't.
        let (long, wide, tip): (f32, f32, f32) = match self.nose {
            Nose::Wedge => (8.0, 5.4, 0.0),
            Nose::Button => (4.6, 4.4, -0.6),
            Nose::Long => (12.0, 4.6, 0.6),
            Nose::Hook => (10.0, 6.4, 2.8),
            Nose::Broad => (6.6, 7.4, -0.4),
        };
        let (top, foot) = (-4.0, long - 1.0);
        out.push(cut(snip(flat(&[(f, top), (f + 0.6, foot + tip.max(0.0)), (f - wide, foot - 1.2 - tip.max(0.0))]), 70), lit(self.skin, 0.34), 0.0).bent(0.02));
        out.push(cut(snip(flat(&[(f, top), (f + wide * 0.86, foot - 1.6 - tip.max(0.0)), (f + 0.4, foot + tip.max(0.0))]), 71), shade, 1.5).bent(0.02));
        // Glasses.
        let e = [self.eye(false), self.eye(true)];
        let frame = if self.skin == DARK || self.skin == NUT { OCHRE } else { NIGHT };
        let ring = |o: Path, i: Path| Path { runs: o.runs.into_iter().chain(i.runs.into_iter().map(|r| r.into_iter().rev().collect())).collect() };
        match self.specs {
            Specs::None => {}
            Specs::Round => {
                for e in e {
                    out.push(cut(Path::ring(e, r + 1.4, 1.7, 0.0, TAU), frame, 0.8));
                }
                out.push(cut(strip(&[(e[0].0 + r + 1.6, e[0].1), (e[1].0 - r - 1.6, e[1].1)], 1.6, 1.6), frame, 0.0));
            }
            Specs::Square => {
                for e in e {
                    let (a, b) = (r + 2.4, r + 0.5);
                    out.push(cut(ring(snip(Path::rect(e.0 - a, e.1 - a + 0.6, a * 2.0, a * 2.0 - 1.2), 80), Path::rect(e.0 - b, e.1 - b + 0.6, b * 2.0, b * 2.0 - 1.2)), frame, 0.8));
                }
                out.push(cut(strip(&[(e[0].0 + r + 1.4, e[0].1 - 1.0), (e[1].0 - r - 1.4, e[1].1 - 1.0)], 1.8, 1.8), frame, 0.0));
            }
            Specs::Cat => {
                for (e, side) in [(e[0], -1.0f32), (e[1], 1.0)] {
                    let outer = flat(&[(e.0 - side * (r + 1.8), e.1 - r + 0.4), (e.0 + side * (r + 5.6), e.1 - r - 3.6), (e.0 + side * (r + 2.4), e.1 + r * 0.7), (e.0 + side * r * 0.2, e.1 + r + 1.8), (e.0 - side * (r + 0.8), e.1 + r * 0.8)]);
                    let outer = if side < 0.0 { Path { runs: outer.runs.into_iter().map(|r| r.into_iter().rev().collect()).collect() } } else { outer };
                    out.push(cut(ring(outer, Path::sided(e, r + 0.2, 20, 0.0)), OCHRE, 0.8));
                }
            }
            Specs::Half => {
                for e in e {
                    out.push(cut(Path::ring((e.0, e.1 + r + 0.6), r, 1.6, 0.0, PI), frame, 0.8));
                    out.push(cut(strip(&[(e.0 - r - 0.8, e.1 + r + 0.6), (e.0 + r + 0.8, e.1 + r + 0.6)], 1.5, 1.5), frame, 0.0));
                }
            }
        }
        // Brows.
        for (e, side) in [(e[0], -1.0f32), (e[1], 1.0)] {
            let (y, tilt) = (e.1 - r - 3.6 - self.brow.max(0.0) * 1.6, self.brow * 4.0);
            let color = if self.hair == Hair::Bald && self.lip == Lip::Bare { COCOA } else { mix(hair, COCOA, 0.2) };
            out.push(cut(snip(flat(&[(e.0 - side * 5.0, y - tilt * 0.8 + 1.0), (e.0 - side * 4.6, y - tilt * 0.8 - 1.6), (e.0 + side * 5.0, y + tilt * 0.6 - 1.2), (e.0 + side * 5.6, y + tilt * 0.6 + 0.8)]), if side < 0.0 { 90 } else { 91 }), color, 0.6));
        }
        // And what hair's in front.
        let (l, r) = (PI * 0.98, PI * 2.02);
        match self.hair {
            Hair::Bald => {
                for side in [-1.0f32, 1.0] {
                    out.push(cut(snip(flat(&[(side * (w + 2.0), -h * 0.46), (side * (w + 6.0), -h * 0.2), (side * (w + 5.0), h * 0.14), (side * (w - 0.6), h * 0.2), (side * (w - 2.4), -h * 0.2)]), if side < 0.0 { 30 } else { 31 }), hair, 0.9));
                }
            }
            Hair::Parted => out.push(cut(snip(self.crown(3.4, l, r, &[(0.88, -0.36), (0.40, -0.66), (-0.42, -0.72), (-0.74, -0.40), (-0.94, -0.10)]), 30), hair, 1.2).creased((-w * 0.42, -h), 0.5, 0.16)),
            Hair::Fringe => out.push(cut(snip(self.crown(4.0, PI * 0.90, PI * 2.10, &[(0.80, 0.20), (0.78, -0.42), (0.3, -0.36), (-0.3, -0.42), (-0.78, -0.36), (-0.82, 0.22)]), 30), hair, 1.4).bent(0.2)),
            Hair::Bob => out.push(cut(snip(self.crown(4.6, PI * 0.88, PI * 2.12, &[(0.84, 0.30), (0.80, -0.30), (0.20, -0.62), (-0.30, -0.50), (-0.80, -0.16), (-0.84, 0.32)]), 30), hair, 1.4).creased((w * 0.2, -h), 0.25, 0.16)),
            Hair::Long => out.push(cut(snip(self.crown(3.6, PI * 0.92, PI * 2.08, &[(0.88, 0.16), (0.70, -0.42), (0.04, -0.84), (-0.70, -0.42), (-0.88, 0.16)]), 30), hair, 1.4).creased((0.0, -h), 0.0, 0.14)),
            Hair::Afro => out.push(cut(snip(self.crown(4.0, l, r, &[(0.90, -0.30), (0.46, -0.62), (-0.46, -0.62), (-0.90, -0.30)]), 30), lit(hair, 0.06), 0.0).bent(0.16)),
            Hair::Beehive => out.push(cut(snip(self.crown(4.0, l, r, &[(0.90, -0.20), (0.62, -0.62), (0.0, -0.74), (-0.60, -0.56), (-0.92, -0.18)]), 30), lit(hair, 0.05), 1.0).creased((w * 0.1, -h), -0.3, 0.16)),
            Hair::Bun => out.push(cut(snip(self.crown(2.6, l, r, &[(0.92, -0.24), (0.56, -0.66), (0.0, -0.80), (-0.56, -0.66), (-0.92, -0.24)]), 30), hair, 1.2).creased((0.0, -h), 0.0, 0.14)),
            Hair::Pigtails => out.push(cut(snip(self.crown(3.0, l, r, &[(0.92, -0.20), (0.60, -0.46), (0.0, -0.80), (-0.60, -0.46), (-0.92, -0.20)]), 30), hair, 1.2).creased((0.0, -h), 0.0, 0.16)),
            Hair::Curls => {
                for i in 0..5u32 {
                    let x = lerp(-0.72, 0.72, i as f32 / 4.0) * w;
                    out.push(cut(snip(lump((x, -h * 0.82 + (i % 2) as f32 * 3.0), 7.0, 6.4, 1.0, 1.0, 1.0, 9), 30 + i), lit(hair, if i % 2 == 0 { 0.06 } else { -0.05 }), 1.0).bent(0.18));
                }
            }
            Hair::Quiff => {
                out.push(cut(snip(self.crown(2.4, l, r, &[(0.92, -0.20), (0.74, -0.62), (-0.74, -0.62), (-0.92, -0.20)]), 30), lit(hair, -0.1), 1.0));
                out.push(cut(snip(flat(&[(-w * 0.86, -h * 0.60), (-w * 1.02, -h * 1.02), (-w * 0.50, -h * 1.40), (w * 0.35, -h * 1.52), (w * 1.12, -h * 1.34), (w * 1.24, -h * 1.02), (w * 0.86, -h * 0.98), (w * 0.60, -h * 0.66)]), 32), hair, 1.6).creased((0.0, -h * 1.05), 1.25, 0.18));
            }
            Hair::Spikes => {
                let mut run = Vec::new();
                for i in 0..=14 {
                    run.push(self.round(lerp(PI * 1.0, PI * 2.0, i as f32 / 14.0), if i % 2 == 0 { 1.5 } else { 10.5 }));
                }
                run.extend([(0.88 * w, -0.34 * h), (0.5 * w, -0.52 * h), (0.24 * w, -0.70 * h), (-0.1 * w, -0.52 * h), (-0.44 * w, -0.70 * h), (-0.88 * w, -0.34 * h)]);
                out.push(cut(snip(Path::of(run), 30), hair, 1.2).bent(0.18));
            }
            Hair::Flat => out.push(cut(snip(flat(&[(-w - 1.4, -h * 0.10), (-w * 1.06, -h * 0.72), (-w * 1.10, -h * 1.36), (w * 1.12, -h * 1.40), (w * 1.05, -h * 0.72), (w + 1.4, -h * 0.10), (w * 0.86, -h * 0.30), (w * 0.72, -h * 0.66), (-w * 0.72, -h * 0.66), (-w * 0.86, -h * 0.30)]), 30), hair, 1.3).creased((f, 0.0), 0.0, 0.16)),
            Hair::Over => {
                for side in [-1.0f32, 1.0] {
                    out.push(cut(snip(flat(&[(side * (w + 0.6), -h * 0.52), (side * (w + 3.4), -h * 0.2), (side * (w + 2.4), h * 0.12), (side * (w - 1.8), h * 0.10), (side * (w - 2.4), -h * 0.3)]), if side < 0.0 { 30 } else { 31 }), hair, 0.9));
                }
                for i in 0..4 {
                    let y = -h * (0.62 + i as f32 * 0.115);
                    let half = w * (1.02 - i as f32 * 0.09);
                    out.push(cut(strip(&[(-half, y + 5.0), (-half * 0.5, y - 1.4), (half * 0.2, y - 3.0), (half * 0.86, y + 0.6)], 2.0, 0.9), hair, 0.6));
                }
            }
            Hair::Crop => out.push(cut(snip(self.crown(1.8, l, r, &[(0.90, -0.30), (0.76, -0.60), (0.3, -0.70), (-0.3, -0.70), (-0.76, -0.60), (-0.90, -0.30)]), 30), hair, 0.9).bent(0.16)),
            Hair::Scarf => {
                out.push(cut(snip(self.crown(5.0, PI * 0.80, PI * 2.20, &[(0.72, 0.62), (0.84, 0.10), (0.62, -0.46), (0.0, -0.70), (-0.62, -0.46), (-0.84, 0.10), (-0.72, 0.62)]), 30), hair, 1.4).creased((f, -h), 0.0, 0.16));
                for (i, (x, y)) in [(-0.86, -0.42), (-0.42, -0.86), (0.12, -0.98), (0.62, -0.74), (0.96, -0.24), (-0.98, 0.16)].into_iter().enumerate() {
                    out.push(cut(at(Path::sided((0.0, 0.0), 1.9, 7, i as f32), x * w, y * h, 1.0, 0.0), RED, 0.0));
                }
                for side in [-1.0f32, 1.0] {
                    out.push(cut(snip(flat(&[(f, h + 1.0), (f + side * 9.0, h + 1.5), (f + side * 11.0, h + 8.0), (f, h + 5.0)]), if side < 0.0 { 32 } else { 33 }), lit(hair, 0.05), 1.0));
                }
            }
            Hair::Beret => {
                out.push(cut(snip(flat(&[(-w - 2.4, h * 0.1), (-w - 3.0, -h * 0.4), (-w + 1.0, -h * 0.5), (-w + 2.0, h * 0.1)]), 30), COCOA, 0.8));
                out.push(cut(snip(flat(&[(w + 2.4, h * 0.1), (w + 3.0, -h * 0.4), (w - 1.0, -h * 0.5), (w - 2.0, h * 0.1)]), 31), COCOA, 0.8));
                out.push(cut(snip(flat(&[(-w - 2.0, -h * 0.46), (-w - 8.0, -h * 0.84), (-w * 0.8, -h * 1.30), (w * 0.2, -h * 1.44), (w + 8.0, -h * 1.12), (w + 13.0, -h * 0.66), (w + 1.0, -h * 0.44), (0.0, -h * 0.60)]), 32), hair, 1.8).creased((w * 0.3, -h), 0.5, 0.16));
                out.push(cut(strip(&[(w * 0.1, -h * 1.40), (w * 0.2, -h * 1.66)], 2.6, 2.0), hair, 0.0));
            }
        }
        match self.also {
            Also::Hoops => {
                for side in [-1.0f32, 1.0] {
                    out.push(cut(Path::ring((side * (w + 1.2) - f * 0.35, 11.5), 4.0, 1.8, 0.0, TAU), if self.cloth == OCHRE { RED } else { OCHRE }, 0.8));
                }
            }
            Also::Flower => {
                let (x, y) = (w * 0.86, -h * 0.52);
                for i in 0..5 {
                    let a = i as f32 / 5.0 * TAU;
                    out.push(cut(snip(lump((x + a.cos() * 5.0, y + a.sin() * 5.0), 4.2, 4.2, 1.0, 1.0, 1.0, 7), 95 + i), RED, 0.6));
                }
                out.push(cut(Path::sided((x, y), 3.0, 8, 0.0), OCHRE, 0.6));
            }
            Also::Plaster => {
                out.push(cut(at(Path::rect(-6.0, -2.2, 12.0, 4.4), w * 0.46, -h * 0.60 + 3.0, 1.0, 0.5), CREAM, 0.6));
                out.push(cut(at(Path::rect(-1.8, -1.4, 3.6, 2.8), w * 0.46, -h * 0.60 + 3.0, 1.0, 0.5), PINK, 0.0));
            }
            Also::Pencil => {
                out.push(cut(strip(&[(-w - 4.0, 6.0), (-w + 6.0, -h * 0.72)], 2.8, 2.8), RED, 1.0));
                out.push(cut(strip(&[(-w - 4.0, 6.0), (-w - 5.4, 9.0)], 2.8, 0.6), CREAM, 0.0));
            }
            _ => {}
        }
        out
    }

    /// What's under the head: neck, clothes, and what stands on the floor in front.
    fn body(&self) -> Vec<Piece> {
        let (w, h, who) = (self.head[0], self.head[1], self.who() + 500);
        let snip = |p: Path, n: u32| snipped(p, who + n, 0.6);
        let (cloth, trim) = (self.cloth, self.trim);
        let (y, wide) = (h + 7.0, w + 11.0);
        let mut out = Vec::with_capacity(24);
        out.push(cut(snip(flat(&[(-6.5, h * 0.5), (6.5, h * 0.5), (8.0, y + 8.0), (-8.0, y + 8.0)]), 0), lit(self.skin, -0.16), 0.6));
        let trunk = flat(&[(-8.0, y - 3.0), (8.0, y - 3.0), (wide - 6.0, y + 1.0), (wide, y + 10.0), (wide - 3.0, y + 40.0), (wide + 2.0, y + 78.0), (-wide - 2.0, y + 78.0), (-wide + 3.0, y + 40.0), (-wide, y + 10.0), (-wide + 6.0, y + 1.0)]);
        out.push(cut(snip(trunk, 1), cloth, 1.4).creased((0.0, y), 0.0, 0.17));
        match self.coat {
            Coat::Tails => {
                let shirt = if trim == cloth { NIGHT } else { trim };
                out.push(cut(snip(flat(&[(-7.0, y - 3.0), (7.0, y - 3.0), (5.0, y + 20.0), (0.0, y + 36.0), (-5.0, y + 20.0)]), 2), shirt, 0.0).creased((0.0, y), 0.0, 0.10));
                for side in [-1.0f32, 1.0] {
                    out.push(cut(snip(flat(&[(side * 6.0, y - 4.0), (side * 12.0, y + 0.0), (side * 13.0, y + 14.0), (side * 1.0, y + 38.0), (side * 5.0, y + 18.0)]), if side < 0.0 { 3 } else { 4 }), lit(cloth, if side < 0.0 { -0.10 } else { -0.32 }), 0.8));
                    out.push(cut(snip(flat(&[(side * 0.8, y + 0.4), (side * 8.6, y - 4.0), (side * 8.0, y + 5.4)]), if side < 0.0 { 5 } else { 6 }), if shirt == NIGHT { CREAM } else { NIGHT }, 0.6));
                }
            }
            Coat::Jacket => {
                out.push(cut(snip(flat(&[(-7.0, y - 3.0), (7.0, y - 3.0), (0.0, y + 22.0)]), 2), trim, 0.0).creased((0.0, y), 0.0, 0.10));
                out.push(cut(snip(flat(&[(-2.0, y + 0.6), (2.0, y + 0.6), (3.4, y + 16.0), (0.0, y + 21.0), (-3.4, y + 16.0)]), 7), if cloth == RED { NIGHT } else { RED }, 0.4));
                for side in [-1.0f32, 1.0] {
                    out.push(cut(snip(flat(&[(side * 6.0, y - 4.0), (side * 13.0, y - 1.0), (side * 11.0, y + 9.0), (side * 13.5, y + 11.0), (side * 0.6, y + 25.0)]), if side < 0.0 { 3 } else { 4 }), lit(cloth, if side < 0.0 { 0.14 } else { -0.26 }), 0.8));
                }
            }
            Coat::Dots => {
                out.push(cut(snip(lump((0.0, y - 1.0), 12.0, 7.0, 1.0, 1.0, 1.0, 12), 2), trim, 0.8).creased((0.0, y), 0.0, 0.12));
                for i in 0..16 {
                    let (x, v) = ((i % 4) as f32 * 13.0 - 19.5 + (i / 4 % 2) as f32 * 6.0 - 3.0, y + 12.0 + (i / 4) as f32 * 11.0);
                    if x.abs() < wide - 5.0 {
                        out.push(cut(Path::sided((x, v), 2.5, 9, 0.3), lit(trim, if x > 0.0 { -0.16 } else { 0.0 }), 0.0));
                    }
                }
            }
            Coat::Stripes => {
                for i in 0..5 {
                    let v = y + 8.0 + i as f32 * 12.0;
                    out.push(cut(snip(flat(&[(-wide + 1.4, v), (0.0, v + 3.0), (wide - 1.4, v), (wide - 1.4, v + 5.4), (0.0, v + 8.6), (-wide + 1.4, v + 5.4)]), 10 + i), trim, 0.0).creased((0.0, y), 0.0, 0.17));
                }
                out.push(cut(snip(lump((0.0, y - 2.0), 9.5, 4.4, 1.0, 1.0, 1.0, 10), 2), trim, 0.6));
            }
            Coat::Polo => out.push(cut(snip(flat(&[(-9.0, y - 9.0), (9.0, y - 9.0), (10.4, y + 1.4), (0.0, y + 4.0), (-10.4, y + 1.4)]), 2), lit(cloth, 0.12), 0.9).creased((0.0, y), 0.0, 0.17)),
            Coat::Buttons => {
                for side in [-1.0f32, 1.0] {
                    out.push(cut(snip(flat(&[(side * 0.4, y), (side * 8.0, y - 6.0), (side * 14.0, y + 1.0), (side * 7.0, y + 8.0)]), if side < 0.0 { 3 } else { 4 }), trim, 0.8));
                }
                for i in 0..4 {
                    out.push(cut(Path::sided((0.0, y + 15.0 + i as f32 * 12.0), 2.6, 9, 0.0), trim, 0.6));
                }
            }
            Coat::Braces => {
                out.push(cut(snip(flat(&[(-8.0, y - 4.0), (8.0, y - 4.0), (9.0, y + 3.0), (0.0, y + 8.0), (-9.0, y + 3.0)]), 2), CREAM, 0.6));
                for side in [-1.0f32, 1.0] {
                    out.push(cut(snip(flat(&[(side * 10.0, y - 1.0), (side * 15.0, y), (side * 14.0, y + 78.0), (side * 9.0, y + 78.0)]), if side < 0.0 { 3 } else { 4 }), trim, 0.5));
                }
            }
        }
        if self.also == Also::Pearls {
            for i in 0..7 {
                let a = lerp(0.12, PI - 0.12, i as f32 / 6.0);
                out.push(cut(Path::sided((a.cos() * 11.0, y - 4.0 + a.sin() * 9.0), 2.2, 9, 0.0), CREAM, 0.6));
            }
        }
        match self.plays {
            Plays::Cello => fiddle(&mut out, (0.0, y + 23.0), 0.16, 1.22, WOOD, who),
            Plays::Bass => fiddle(&mut out, (-16.0, y + 42.0), 0.12, 1.9, RUST, who),
            Plays::Timpani => {
                for (x, r) in [(-15.0, 25.0), (27.0, 21.0)] {
                    let top = y + 26.0;
                    out.push(cut(snip(flat(&[(x - r, top), (x + r, top), (x + r * 0.92, top + r * 0.6), (x + r * 0.5, top + r * 1.05), (x - r * 0.5, top + r * 1.05), (x - r * 0.92, top + r * 0.6)]), 200), WOOD, 2.0).creased((x + 2.0, top), 0.0, 0.2));
                    out.push(cut(snip(lump((x, top), r + 1.6, 5.4, 1.0, 1.0, 1.0, 18), 201), CREAM, 1.0));
                }
            }
            Plays::Snare => {
                let top = y + 24.0;
                out.push(cut(snip(flat(&[(-24.0, top), (24.0, top), (23.0, top + 24.0), (-23.0, top + 24.0)]), 200), CREAM, 2.0).bent(0.24));
                for i in 0..5 {
                    let x = -20.0 + i as f32 * 10.0;
                    out.push(cut(strip(&[(x, top), (x + 5.0, top + 23.0)], 1.6, 1.6), RED, 0.0));
                }
                out.push(cut(snip(lump((0.0, top), 26.0, 5.0, 1.0, 1.0, 1.0, 18), 201), OCHRE, 1.0));
                out.push(cut(snip(lump((0.0, top - 0.6), 23.0, 3.6, 1.0, 1.0, 1.0, 18), 202), CREAM, 0.0));
            }
            Plays::Drum => drum(&mut out, (0.0, y + 41.0), 46.0, who),
            Plays::Harp => harp(&mut out, who),
            Plays::Gong => {
                let c = (57.0, 14.0);
                out.push(cut(strip(&[(c.0 - 13.0, c.1 - 40.0), (c.0 - 9.0, c.1 - 22.0)], 1.4, 1.4), CREAM, 0.0));
                out.push(cut(strip(&[(c.0 + 13.0, c.1 - 40.0), (c.0 + 9.0, c.1 - 22.0)], 1.4, 1.4), CREAM, 0.0));
                out.push(cut(snip(strip(&[(c.0 - 42.0, c.1 - 42.0), (c.0 + 42.0, c.1 - 42.0)], 7.0, 7.0), 203), RUST, 1.6));
                out.push(cut(snip(strip(&[(c.0 - 38.0, c.1 - 44.0), (c.0 - 38.0, c.1 + 90.0)], 7.0, 7.0), 204), RUST, 1.6));
                out.push(cut(snip(strip(&[(c.0 + 38.0, c.1 - 44.0), (c.0 + 38.0, c.1 + 90.0)], 7.0, 7.0), 205), RUST, 1.6));
                out.push(cut(snip(Path::sided(c, 33.0, 22, 0.1), 200), OCHRE, 3.4).creased((c.0 + 3.0, c.1), 0.3, 0.2));
                out.push(cut(snip(Path::sided(c, 23.0, 18, 0.2), 201), lit(OCHRE, -0.12), 0.0).creased((c.0 + 3.0, c.1), 0.3, 0.2));
                out.push(cut(snip(Path::sided(c, 9.0, 12, 0.1), 202), lit(OCHRE, 0.16), 1.4).bent(0.24));
            }
            _ => {}
        }
        out
    }

    /// What's brought up to be played but goes under the chin, if there is any of it; and what goes over everything, bows and all.
    fn raised(&self) -> (Vec<Piece>, Vec<Piece>) {
        let (w, h, who) = (self.head[0], self.head[1], self.who() + 900);
        let (y, wide) = (h + 7.0, w + 11.0);
        let snip = |p: Path, n: u32| snipped(p, who + n, 0.5);
        let mouth = self.lips();
        let (mut under, mut over) = (Vec::new(), Vec::new());
        let l = (-wide + 5.0, y + 9.0);
        let r = (wide - 5.0, y + 9.0);
        // A bow, held up at the same slant as everybody else's.
        let bow = |out: &mut Vec<Piece>, hand: P, long: f32| {
            let (dx, dy) = (0.30f32, -0.954);
            let on = |k: f32, off: f32| (hand.0 + dx * k * long - dy * off, hand.1 + dy * k * long + dx * off);
            out.push(cut(strip(&[on(-0.12, 0.0), on(0.5, -2.6), on(1.0, 0.0)], 3.0, 2.0), COCOA, 2.0));
            out.push(cut(strip(&[on(-0.06, 2.6), on(1.0, 1.6)], 1.8, 1.4), [255, 252, 240], 0.0));
        };
        match self.plays {
            Plays::Violin | Plays::Viola => {
                let big = if self.plays == Plays::Viola { 0.86 } else { 0.76 };
                let wood = if self.plays == Plays::Viola { RUST } else if self.cloth == OCHRE { COCOA } else { WOOD };
                self.sleeve(&mut under, r, (wide + 15.0, y + 30.0), (wide + 13.0, y + 8.0), 1);
                fiddle(&mut under, (5.0, y + 9.0), 1.42, big, wood, who);
                self.fist(&mut under, (wide + 13.0, y + 4.0), 2);
                let hand = (-wide - 3.0, 4.0);
                self.sleeve(&mut over, l, (-wide - 13.0, y + 14.0), hand, 3);
                bow(&mut over, hand, 58.0);
                self.fist(&mut over, hand, 4);
            }
            Plays::Cello | Plays::Bass => {
                let (hold, hand) = if self.plays == Plays::Cello { ((14.0, 12.0), (-wide - 6.0, 10.0)) } else { ((-6.0, -4.0), (wide + 0.0, 2.0)) };
                if self.plays == Plays::Cello {
                    self.sleeve(&mut over, r, (wide + 12.0, y + 14.0), hold, 1);
                    self.fist(&mut over, hold, 2);
                    self.sleeve(&mut over, l, (-wide - 15.0, y + 18.0), hand, 3);
                } else {
                    self.sleeve(&mut over, l, (-wide - 12.0, y + 6.0), (-wide - 1.0, -6.0), 1);
                    self.fist(&mut over, (-wide - 1.0, -8.0), 2);
                    self.sleeve(&mut over, r, (wide + 13.0, y + 16.0), hand, 3);
                }
                bow(&mut over, hand, 54.0);
                self.fist(&mut over, hand, 4);
            }
            Plays::Flute => {
                let (a, b) = ((mouth.0 + 11.0, mouth.1 - 0.5), (mouth.0 - 47.0, mouth.1 + 6.0));
                self.sleeve(&mut over, l, (-wide - 13.0, y + 12.0), (-wide - 4.0, mouth.1 + 7.0), 3);
                self.sleeve(&mut over, r, (6.0, y + 16.0), (-9.0, mouth.1 + 6.0), 1);
                over.push(cut(snip(strip(&[a, b], 5.0, 4.6), 10), CREAM, 1.8).bent(0.05));
                for k in [0.36, 0.45, 0.54, 0.70, 0.78, 0.86] {
                    over.push(cut(Path::sided((lerp(a.0, b.0, k), lerp(a.1, b.1, k) - 1.0), 1.7, 8, 0.0), NIGHT, 0.0));
                }
                self.fist(&mut over, (-10.0, mouth.1 + 6.0), 2);
                self.fist(&mut over, (-wide - 4.0, mouth.1 + 8.0), 4);
            }
            Plays::Oboe | Plays::Clarinet => {
                let big = self.plays == Plays::Clarinet;
                let foot = (mouth.0 - 3.0, mouth.1 + 52.0);
                let on = |k: f32| (lerp(mouth.0, foot.0, k), lerp(mouth.1, foot.1, k));
                self.sleeve(&mut over, l, (-wide - 6.0, y + 24.0), (on(0.72).0 - 5.0, on(0.72).1), 3);
                self.sleeve(&mut over, r, (wide + 6.0, y + 20.0), (on(0.42).0 + 5.0, on(0.42).1), 1);
                let color = if big { NIGHT } else { COCOA };
                let (a, b) = if big { (3.6, 6.2) } else { (2.2, 5.0) };
                over.push(cut(snip(strip(&[mouth, on(0.1), on(0.12), on(0.86)], a, b), 10), color, 1.8));
                let bell = if big { 8.5 } else { 6.0 };
                over.push(cut(snip(flat(&[(on(0.84).0 - 2.6, on(0.84).1), (on(0.84).0 + 2.6, on(0.84).1), (foot.0 + bell, foot.1 + 4.0), (foot.0 - bell, foot.1 + 4.0)]), 11), color, 0.0));
                for k in [0.26, 0.36, 0.52, 0.60, 0.80] {
                    over.push(cut(Path::sided(on(k), 1.7, 8, 0.0), CREAM, 0.0));
                }
                self.fist(&mut over, (on(0.42).0 + 5.0, on(0.42).1), 2);
                self.fist(&mut over, (on(0.72).0 - 5.0, on(0.72).1), 4);
            }
            Plays::Bassoon => {
                let (foot, top) = ((-20.0, y + 58.0), (wide - 1.0, -h - 15.0));
                let on = |k: f32| (lerp(foot.0, top.0, k), lerp(foot.1, top.1, k));
                self.sleeve(&mut over, r, (wide + 9.0, y + 22.0), on(0.58), 1);
                over.push(cut(snip(strip(&[foot, top], 9.0, 6.4), 10), RUST, 2.2).bent(0.2));
                for k in [0.06, 0.36, 0.64, 0.97] {
                    let (p, q) = (on(k - 0.018), on(k + 0.018));
                    over.push(cut(strip(&[p, q], 10.6 - 2.6 * k, 10.4 - 2.6 * k), OCHRE, 0.5));
                }
                over.push(cut(strip(&[mouth, (mouth.0 + 6.0, mouth.1 + 6.0), on(0.63)], 1.6, 2.6), OCHRE, 1.0));
                self.fist(&mut over, on(0.55), 2);
                self.sleeve(&mut over, l, (-wide - 6.0, y + 28.0), on(0.24), 3);
                self.fist(&mut over, on(0.24), 4);
            }
            Plays::Horn => {
                let c = (13.0, y + 17.0);
                self.sleeve(&mut over, l, (-wide - 3.0, y + 22.0), (c.0 - 16.0, c.1 - 4.0), 3);
                over.push(cut(snip(lump((c.0 + 16.0, c.1 + 13.0), 17.0, 16.0, 1.0, 1.0, 1.0, 16), 10), OCHRE, 2.0).creased((c.0 + 17.0, c.1), 0.35, 0.16));
                over.push(cut(snip(lump((c.0 + 17.0, c.1 + 14.0), 11.5, 10.5, 1.0, 1.0, 1.0, 13), 11), lit(OCHRE, -0.42), 0.0));
                over.push(cut(scissored(&Path::ring(c, 15.0, 5.0, 0.0, TAU), 0.3), OCHRE, 1.8).bent(0.2));
                over.push(cut(scissored(&Path::ring((c.0 + 1.0, c.1 + 1.0), 7.0, 3.4, 0.0, TAU), 0.3), lit(OCHRE, 0.2), 1.0).bent(0.2));
                over.push(cut(strip(&[mouth, (mouth.0 - 3.0, mouth.1 + 8.0), (c.0 - 13.0, c.1 - 7.0)], 2.4, 4.0), OCHRE, 1.4));
                over.push(cut(snip(lump((mouth.0, mouth.1), 3.6, 3.2, 1.0, 1.0, 1.0, 8), 12), lit(OCHRE, 0.3), 1.0));
                self.fist(&mut over, (c.0 - 16.0, c.1 - 2.0), 4);
            }
            Plays::Trumpet => {
                let a = -0.20f32;
                let on = |k: f32, off: f32| (mouth.0 - a.cos() * k + a.sin() * off, mouth.1 + a.sin() * k + a.cos() * off);
                self.sleeve(&mut over, l, (-wide - 14.0, y + 14.0), on(22.0, 9.0), 3);
                self.sleeve(&mut over, r, (6.0, y + 18.0), on(15.0, 10.0), 1);
                over.push(cut(snip(Path { runs: vec![vec![on(13.0, -1.0), on(33.0, -1.0), on(35.0, 4.0), on(33.0, 9.0), on(13.0, 9.0), on(11.0, 4.0)], vec![on(14.0, 2.0), on(14.0, 6.4), on(32.0, 6.4), on(32.0, 2.0)]] }, 10), lit(OCHRE, -0.1), 1.4));
                for k in [17.5, 22.0, 26.5] {
                    over.push(cut(strip(&[on(k, -8.0), on(k, 10.0)], 3.2, 3.2), lit(OCHRE, 0.25), 0.6));
                    over.push(cut(strip(&[on(k, -10.0), on(k, -7.6)], 4.4, 4.4), CREAM, 0.0));
                }
                over.push(cut(snip(flat(&[on(0.0, -2.6), on(3.0, -1.4), on(38.0, -1.8), on(47.0, -4.6), on(54.0, -12.0), on(55.0, 10.0), on(47.0, 4.0), on(38.0, 1.6), on(3.0, 1.4), on(0.0, 2.6)]), 11), OCHRE, 1.6).bent(0.12));
                self.fist(&mut over, on(22.0, 9.0), 4);
            }
            Plays::Trombone => {
                let a = -0.40f32;
                let on = |k: f32, off: f32| (mouth.0 - a.cos() * k + a.sin() * off, mouth.1 + a.sin() * k + a.cos() * off);
                self.sleeve(&mut over, l, (-wide - 8.0, y + 12.0), on(35.0, 6.0), 3);
                self.sleeve(&mut over, r, (4.0, y + 16.0), on(8.0, 6.0), 1);
                over.push(cut(snip(flat(&[on(-10.0, -9.0), on(14.0, -9.4), on(27.0, -11.6), on(36.0, -19.0), on(37.0, 1.0), on(28.0, -4.4), on(14.0, -6.4), on(-10.0, -6.0), on(-14.0, -3.0), on(-12.0, 2.0), on(-15.0, 2.0), on(-18.0, -4.0)]), 10), OCHRE, 1.6).bent(0.12));
                over.push(cut(Path { runs: vec![vec![on(0.0, -1.6), on(62.0, -1.6), on(65.0, 3.4), on(62.0, 8.4), on(4.0, 8.4), on(4.0, 5.8), on(61.0, 5.8), on(62.4, 3.4), on(61.0, 1.0), on(0.0, 1.0)]] }, lit(OCHRE, 0.22), 1.6));
                self.fist(&mut over, on(8.0, 5.0), 2);
                self.fist(&mut over, on(35.0, 6.0), 4);
            }
            Plays::Tuba => {
                let c = (-8.0, y + 28.0);
                let b = c.0 - 28.0;
                // The bell, up beside his head; the tube, round and round; and the valves.
                over.push(cut(snip(flat(&[(b - 8.0, c.1 - 10.0), (b - 9.0, -14.0), (b - 16.0, -29.0), (b - 30.0, -46.0), (b + 30.0, -46.0), (b + 16.0, -30.0), (b + 8.0, -14.0), (b + 7.0, c.1 - 14.0)]), 10), OCHRE, 2.4).creased((b, 0.0), 0.0, 0.2));
                over.push(cut(snip(lump((b, -46.0), 31.0, 9.0, 1.0, 1.0, 1.0, 20), 11), lit(OCHRE, 0.18), 1.0));
                over.push(cut(snip(lump((b + 0.5, -45.4), 25.0, 5.6, 1.0, 1.0, 1.0, 18), 12), lit(OCHRE, -0.52), 0.0));
                over.push(cut(scissored(&Path::ring(c, 28.0, 12.0, 0.0, TAU), 0.4), OCHRE, 2.4).creased((c.0, c.1), 0.35, 0.2));
                over.push(cut(scissored(&Path::ring((c.0 + 1.0, c.1), 14.0, 6.0, 0.0, TAU), 0.3), lit(OCHRE, 0.12), 1.4).bent(0.2));
                for i in 0..3 {
                    let x = c.0 - 7.0 + i as f32 * 8.0;
                    over.push(cut(strip(&[(x, c.1 - 14.0), (x, c.1 + 10.0)], 5.0, 5.0), lit(OCHRE, 0.3), 0.9));
                    over.push(cut(strip(&[(x, c.1 - 17.6), (x, c.1 - 14.0)], 6.4, 6.4), CREAM, 0.0));
                }
                over.push(cut(strip(&[mouth, (mouth.0 + 6.0, mouth.1 + 9.0), (c.0 + 19.0, c.1 - 18.0)], 3.6, 5.6), OCHRE, 1.4));
                over.push(cut(snip(lump((mouth.0, mouth.1 + 0.5), 5.4, 4.0, 1.0, 1.0, 1.0, 9), 13), lit(OCHRE, 0.3), 1.2));
                self.sleeve(&mut over, l, (-wide - 12.0, y + 28.0), (c.0 - 24.0, c.1 + 10.0), 3);
                self.fist(&mut over, (c.0 - 24.0, c.1 + 9.0), 4);
                self.sleeve(&mut over, r, (wide + 9.0, y + 28.0), (c.0 + 13.0, c.1 - 14.0), 1);
                self.fist(&mut over, (c.0 + 11.0, c.1 - 16.0), 2);
            }
            Plays::Timpani | Plays::Snare => {
                for (side, from) in [(-1.0f32, l), (1.0, r)] {
                    let hand = (side * (wide + 5.0), 2.0);
                    self.sleeve(&mut over, from, (side * (wide + 13.0), y + 12.0), hand, if side < 0.0 { 3 } else { 1 });
                    let end = (hand.0 - side * 9.0, hand.1 - 40.0);
                    over.push(cut(strip(&[(hand.0 + side * 2.0, hand.1 + 8.0), end], 2.4, 2.0), if self.plays == Plays::Snare { CREAM } else { WOOD }, 1.6));
                    let (a, b) = if self.plays == Plays::Snare { (2.4, 3.0) } else { (6.0, 6.0) };
                    over.push(cut(snip(lump(end, a, b, 1.0, 1.0, 1.0, 9), 10), CREAM, 1.2).bent(0.2));
                    self.fist(&mut over, hand, if side < 0.0 { 4 } else { 2 });
                }
            }
            Plays::Gong => {
                let hand = (-wide - 7.0, 2.0);
                self.sleeve(&mut over, l, (-wide - 14.0, y + 10.0), hand, 3);
                let end = (hand.0 + 1.0, hand.1 - 30.0);
                over.push(cut(strip(&[(hand.0, hand.1 + 9.0), end], 3.0, 3.0), COCOA, 1.6));
                over.push(cut(snip(lump(end, 8.6, 9.6, 1.0, 1.0, 0.8, 12), 10), RED, 1.6).bent(0.2));
                self.fist(&mut over, hand, 4);
                self.sleeve(&mut over, r, (wide + 8.0, y + 8.0), (wide + 12.0, -10.0), 1);
                self.fist(&mut over, (wide + 13.0, -12.0), 2);
            }
            Plays::Drum => {
                let hand = (-wide - 9.0, 0.0);
                self.sleeve(&mut over, l, (-wide - 14.0, y + 6.0), hand, 3);
                let end = (hand.0 - 9.0, hand.1 - 25.0);
                over.push(cut(strip(&[(hand.0 + 2.0, hand.1 + 8.0), end], 3.4, 3.0), WOOD, 1.6));
                over.push(cut(snip(lump(end, 10.0, 9.0, 1.0, 1.0, 1.0, 12), 10), CREAM, 1.6).bent(0.2));
                self.fist(&mut over, hand, 4);
                let hold = (wide + 6.0, y + 12.0);
                self.sleeve(&mut over, r, (wide + 10.0, y + 4.0), hold, 1);
                self.fist(&mut over, hold, 2);
            }
            Plays::Cymbals => {
                for (side, from) in [(-1.0f32, l), (1.0, r)] {
                    let hand = (side * (wide + 5.0), -2.0);
                    let c = (hand.0 - side * 4.0, hand.1 - 4.0);
                    over.push(cut(snip(at(lump((0.0, 0.0), 7.6, 23.0, 1.0, 1.0, 1.0, 18), c.0, c.1, 1.0, side * 0.16), 10), OCHRE, 2.0).creased(c, side * 0.16, 0.2));
                    self.sleeve(&mut over, from, (side * (wide + 17.0), y + 12.0), (hand.0 + side * 3.0, hand.1 + 3.0), if side < 0.0 { 3 } else { 1 });
                    self.fist(&mut over, (hand.0 + side * 3.0, hand.1 + 1.0), if side < 0.0 { 4 } else { 2 });
                }
            }
            Plays::Triangle => {
                let (hand, c) = ((wide - 3.0, -8.0), (wide - 1.0, 14.0));
                over.push(cut(strip(&[hand, (c.0, c.1 - 12.0)], 1.0, 1.0), CREAM, 0.0));
                let three = |r: f32| Path::sided((c.0, c.1 + 2.0), r, 3, -FRAC_PI_2);
                let mut ring = three(17.0);
                ring.runs.extend(three(10.4).runs.into_iter().map(|r| r.into_iter().rev().collect::<Vec<P>>()));
                self.sleeve(&mut over, r, (wide + 10.0, y + 4.0), (hand.0 + 2.0, hand.1 + 3.0), 1);
                over.push(cut(ring, CREAM, 2.0));
                self.fist(&mut over, hand, 2);
                let beat = (-wide - 3.0, -2.0);
                self.sleeve(&mut over, l, (-wide - 10.0, y + 10.0), beat, 3);
                over.push(cut(strip(&[(beat.0 - 1.0, beat.1 + 5.0), (beat.0 + 9.0, beat.1 - 24.0)], 2.2, 2.2), CREAM, 1.4));
                self.fist(&mut over, beat, 4);
            }
            Plays::Harp => {
                self.sleeve(&mut over, r, (wide + 9.0, y + 18.0), (20.0, y + 2.0), 1);
                self.fist(&mut over, (18.0, y), 2);
                self.sleeve(&mut over, l, (-wide - 6.0, y + 22.0), (-20.0, y - 12.0), 3);
                self.fist(&mut over, (-20.0, y - 14.0), 4);
            }
        }
        (under, over)
    }

    /// An arm, from the shoulder to the wrist, with its cuff.
    fn sleeve(&self, out: &mut Vec<Piece>, a: P, b: P, c: P, n: u32) {
        let cloth = lit(self.cloth, if a.0 > 0.0 { -0.14 } else { 0.05 });
        out.push(cut(snipped(Path::ribbon(&bent(a, b, c), |k| lerp(13.5, 9.0, k)), self.who() + 300 + n, 0.5), cloth, 1.6).bent(0.14));
        let (dx, dy) = (c.0 - b.0, c.1 - b.1);
        let long = dx.hypot(dy).max(1.0);
        let k = 1.0 - 4.4 / long;
        let cuff = if self.cloth == CREAM || self.trim == self.cloth { if self.cloth == CREAM { RED } else { CREAM } } else { self.trim };
        out.push(cut(strip(&[(lerp(b.0, c.0, k), lerp(b.1, c.1, k)), c], 11.0, 11.0), cuff, 0.6));
    }

    fn fist(&self, out: &mut Vec<Piece>, at: P, n: u32) {
        out.push(cut(snipped(lump(at, 5.8, 5.4, 1.0, 1.0, 0.9, 9), self.who() + 350 + n, 0.7), self.skin, 1.2).bent(0.16));
        for i in 0..2 {
            let y = at.1 - 1.4 + i as f32 * 2.8;
            out.push(cut(strip(&[(at.0 - 0.6, y), (at.0 + 4.6, y + 0.4)], 0.8, 0.8), lit(self.skin, -0.34), 0.0));
        }
    }
}

/// Anything of the violin's kind: its middle at `c`, its neck up along `turn` from straight up.
fn fiddle(out: &mut Vec<Piece>, c: P, turn: f32, big: f32, wood: Rgb, who: u32) {
    let put = |p: &[P]| flat(p).moved(&Map::scale(big, big).then(Map::turn(turn)).then(Map::shift(c.0, c.1)));
    // It's the neck that's held, so that's what `turn`s; the body's below it.
    let body = [(-7.0, -21.0), (0.0, -22.6), (7.0, -21.0), (12.0, -15.0), (11.0, -7.0), (7.6, -2.0), (8.4, 4.0), (14.0, 9.0), (15.4, 17.0), (10.0, 24.0), (0.0, 26.4), (-10.0, 24.0), (-15.4, 17.0), (-14.0, 9.0), (-8.4, 4.0), (-7.6, -2.0), (-11.0, -7.0), (-12.0, -15.0)];
    let to = |p: P| Map::scale(big, big).then(Map::turn(turn)).then(Map::shift(c.0, c.1)).at(p);
    out.push(cut(snipped(put(&body), who + 210, 0.4), wood, 2.0).creased(to((1.0, 0.0)), turn, 0.18));
    for side in [-1.0f32, 1.0] {
        out.push(cut(put(&[(side * 5.0, -3.0), (side * 6.6, 0.0), (side * 5.6, 8.0), (side * 7.4, 11.0), (side * 5.0, 9.6), (side * 4.6, 1.0)]), lit(wood, -0.62), 0.0));
    }
    let dark = if wood == COCOA { NIGHT } else { COCOA };
    out.push(cut(snipped(put(&[(-2.6, 2.0), (2.6, 2.0), (1.9, -46.0), (3.4, -52.0), (0.0, -56.0), (-3.4, -52.0), (-1.9, -46.0)]), who + 211, 0.3), dark, 1.0));
    out.push(cut(put(&[(-6.0, 9.0), (6.0, 9.0), (5.0, 11.6), (-5.0, 11.6)]), CREAM, 0.6));
    out.push(cut(put(&[(-0.5, -44.0), (0.5, -44.0), (0.7, 18.0), (-0.7, 18.0)]), CREAM, 0.0));
    out.push(cut(put(&[(-3.0, 17.0), (3.0, 17.0), (2.0, 24.0), (-2.0, 24.0)]), dark, 0.0));
}

/// The bass drum, and the channel's name on it: `r` to its hoop.
fn drum(out: &mut Vec<Piece>, c: P, r: f32, who: u32) {
    out.push(cut(snipped(Path::sided(c, r, 26, 0.1), who + 220, 0.5), RED, 2.6).bent(0.2));
    for i in 0..10 {
        let a = (i as f32 + 0.5) / 10.0 * TAU;
        out.push(cut(strip(&[(c.0 + a.cos() * (r - 5.0), c.1 + a.sin() * (r - 5.0)), (c.0 + a.cos() * (r + 3.0), c.1 + a.sin() * (r + 3.0))], 4.4, 4.4), OCHRE, 1.0));
    }
    out.push(cut(snipped(Path::sided(c, r - 5.0, 24, 0.3), who + 221, 0.4), CREAM, 0.0).bent(0.12));
    // The name, each letter cut out of its own sheet and stuck on.
    let cap = r * 0.655;
    for (i, letter) in look::logo().letters.iter().enumerate() {
        let path = scissored(&letter.moved(&put(c.0 - look::WIDE * cap / 2.0, c.1 - cap * 0.62, cap, 0.0)), 0.35);
        out.push(cut(path, [RED, NIGHT, RED][i], 1.0).bent(0.08));
    }
}

/// The harp: it stands to the left of whoever's at it.
fn harp(out: &mut Vec<Piece>, who: u32) {
    let outer = [(-34.0, -46.0), (-27.0, -50.0), (-16.0, -40.0), (0.0, -34.0), (20.0, -36.0), (33.0, -28.0), (34.0, -20.0), (24.0, 22.0), (4.0, 62.0), (-14.0, 86.0), (-34.0, 86.0)];
    let inner = [(-28.0, -38.0), (-28.0, 74.0), (-20.0, 74.0), (-4.0, 52.0), (16.0, 14.0), (25.0, -20.0), (20.0, -28.0), (0.0, -26.0), (-18.0, -32.0)];
    let mv = |p: &[P]| -> Vec<P> { p.iter().map(|(x, y)| (x - 6.0, y + 14.0)).collect() };
    for i in 0..8 {
        let x = -26.0 + i as f32 * 6.0;
        let foot = 74.0 - (i as f32) * 11.5;
        out.push(cut(strip(&[(x - 6.0, -18.0), (x - 6.0, foot + 12.0)], 0.9, 0.9), if i % 3 == 0 { RED } else { CREAM }, 0.0));
    }
    let frame = Path { runs: vec![mv(&outer), mv(&inner)] };
    out.push(cut(snipped(frame, who + 230, 0.5), OCHRE, 2.4).creased((-10.0, 0.0), 0.0, 0.16));
}

// --- Whoever's conducting -----------------------------------------------------------------------------------------------------------------

/// Between the shoulders, and how far above that the middle of the head is.
const LEAD: P = (320.0, 366.0);
/// How much nearer he is than anybody else, and so how much bigger.
const NEAR: f32 = 1.16;
const HEAD: P = (0.0, -42.0);
/// His eyes, from the middle of his head, once he's turned round; and how big they are.
const STARE: [P; 2] = [(-13.0, -4.0), (7.0, -4.0)];
const WIDE_EYED: f32 = 7.4;

/// What there is of him, each cut by itself: his back, an arm and the other one, the head from behind, from the side as it comes round, and as it
/// looks at you, and an eyebrow and the other one.
const PARTS: usize = 8;

fn conductor(bench: &mut Bench, part: usize) -> Glued {
    let snip = |p: Path, n: u32| snipped(p, 7000 + n, 0.7);
    let coat = vec![
        cut(snip(flat(&[(-11.0, -26.0), (11.0, -26.0), (13.0, -4.0), (-13.0, -4.0)]), 0), lit(PEACH, -0.14), 0.0).creased((0.0, 0.0), 0.0, 0.16),
        cut(snip(flat(&[(-15.0, -15.0), (15.0, -15.0), (17.0, -4.0), (-17.0, -4.0)]), 1), CREAM, 1.0).creased((0.0, 0.0), 0.0, 0.16),
        cut(snip(flat(&[(-17.0, -9.0), (17.0, -9.0), (44.0, 1.0), (57.0, 20.0), (50.0, 62.0), (43.0, 92.0), (58.0, 140.0), (-58.0, 140.0), (-43.0, 92.0), (-50.0, 62.0), (-57.0, 20.0), (-44.0, 1.0)]), 2), NIGHT, 2.0).creased((0.0, 0.0), 0.0, 0.34),
        cut(snip(flat(&[(-19.0, -10.0), (19.0, -10.0), (24.0, 1.0), (0.0, 7.0), (-24.0, 1.0)]), 3), lit(NIGHT, 0.10), 1.4).creased((0.0, 0.0), 0.0, 0.3),
        cut(snip(flat(&[(0.0, 88.0), (7.0, 140.0), (-7.0, 140.0)]), 4), [8, 11, 22], 0.0),
        cut(snip(flat(&[(-30.0, 84.0), (30.0, 84.0), (30.0, 90.0), (-30.0, 90.0)]), 5), lit(NIGHT, 0.12), 0.8).creased((0.0, 0.0), 0.0, 0.3),
        cut(Path::sided((-12.0, 87.0), 3.2, 10, 0.0), OCHRE, 0.8),
        cut(Path::sided((12.0, 87.0), 3.2, 10, 0.0), OCHRE, 0.8),
    ];
    let arm = |side: f32| {
        let mut out = Vec::new();
        let (a, b, c) = ((side * 42.0, 15.0), (side * 84.0, 2.0), (side * 76.0, -56.0));
        if side > 0.0 {
            // The baton's under his fingers.
            out.push(cut(snip(strip(&[(c.0 - 3.0, c.1 + 2.0), (c.0 + 21.0, c.1 - 126.0)], 5.2, 3.2), 12), [255, 252, 242], 2.4).bent(0.04));
            out.push(cut(snip(strip(&[(c.0 - 4.6, c.1 + 10.0), (c.0 - 1.0, c.1 - 10.0)], 6.0, 9.0), 13), WOOD, 0.8));
        }
        let cloth = lit(NIGHT, if side < 0.0 { 0.10 } else { 0.03 });
        out.push(cut(snip(Path::ribbon(&[a, (side * 66.0, 11.0), b, (side * 82.0, -20.0), (c.0, c.1 + 8.0)], |k| lerp(27.0, 17.0, k)), if side < 0.0 { 10 } else { 11 }), cloth, 2.4).bent(0.3));
        out.push(cut(snip(strip(&[(side * 78.6, c.1 + 14.0), (c.0 + side * 0.6, c.1 + 3.0)], 20.0, 19.0), 14), CREAM, 0.8).bent(0.2));
        if side < 0.0 {
            // The other hand's flat out: not yet.
            for (i, (x, y, long)) in [(-9.0, -10.0, 15.0), (-3.4, -13.0, 18.0), (2.6, -13.0, 17.0), (8.2, -10.0, 13.0)].into_iter().enumerate() {
                let lean = (i as f32 - 1.5) * 0.17;
                out.push(cut(snip(strip(&[(c.0 + x * 0.8, c.1 + y + 5.0), (c.0 + x + lean * long, c.1 + y - long)], 6.6, 5.2), 20 + i as u32), PEACH, 0.8).bent(0.2));
            }
            out.push(cut(snip(strip(&[(c.0 + 5.0, c.1 - 2.0), (c.0 + 17.0, c.1 - 12.0)], 7.0, 5.0), 25), PEACH, 0.8).bent(0.2));
            out.push(cut(snip(flat(&[(c.0 - 10.0, c.1 + 3.0), (c.0 - 12.0, c.1 - 9.0), (c.0 - 5.0, c.1 - 14.0), (c.0 + 6.0, c.1 - 14.0), (c.0 + 11.0, c.1 - 8.0), (c.0 + 8.0, c.1 + 3.0)]), 26), PEACH, 1.0).creased((c.0, c.1), 0.1, 0.14));
        } else {
            out.push(cut(snip(lump((c.0, c.1 - 4.0), 10.0, 8.6, 1.0, 1.0, 0.9, 11), 26), PEACH, 1.6).bent(0.2));
            for i in 0..3 {
                let y = c.1 - 8.0 + i as f32 * 4.0;
                out.push(cut(strip(&[(c.0 - 9.0, y), (c.0 - 1.0, y + 1.0)], 1.0, 1.0), lit(PEACH, -0.36), 0.0));
            }
        }
        out
    };
    // His hair's in two clouds, one over each ear; on top there's none.
    let gray = lit(CREAM, -0.04);
    let cloud = |out: &mut Vec<Piece>, all: &[(f32, f32, f32)], n: u32| {
        for (i, (x, y, r)) in all.iter().enumerate() {
            out.push(cut(snip(lump((*x, *y), *r, r * 0.94, 1.0, 1.0, 1.0, 11), n + i as u32), if i % 2 == 0 { gray } else { lit(gray, -0.09) }, 1.6).bent(0.2));
        }
    };
    let dome = |n: u32| snip(lump((0.0, 0.0), 25.0, 33.0, 0.98, 0.94, 0.9, 18), n);
    let mut back = vec![cut(dome(31), PEACH, 2.0).creased((0.0, 0.0), 0.0, 0.18)];
    cloud(&mut back, &[(-27.0, 14.0, 10.0), (27.0, 14.0, 10.0), (-31.0, 2.0, 11.0), (31.0, 2.0, 11.0), (-25.0, -9.0, 9.0), (25.0, -9.0, 9.0), (-17.0, 21.0, 9.0), (17.0, 21.0, 9.0), (-7.0, 25.0, 9.0), (7.0, 25.0, 8.6), (-19.0, 9.0, 10.0), (19.0, 9.0, 10.0), (-7.0, 14.0, 9.0), (6.0, 13.0, 9.0)], 32);
    // Coming round: a nose, on the lamp's side.
    let mut side = vec![cut(dome(50), PEACH, 2.0).bent(0.2)];
    side.push(cut(snip(flat(&[(-22.0, -7.0), (-39.0, 7.0), (-36.0, 12.0), (-21.0, 11.0)]), 51), lit(PEACH, 0.2), 1.0));
    side.push(cut(Path::sided((-14.0, -5.0), 5.8, 20, 0.0), WHITE, 0.8));
    side.push(cut(Path::sided((-16.8, -5.0), 2.7, 12, 0.0), NIGHT, 0.0));
    side.push(cut(snip(flat(&[(-24.0, -12.0), (-22.0, -18.0), (-6.0, -15.0), (-8.0, -11.0)]), 52), gray, 1.0));
    side.push(cut(snip(flat(&[(-26.0, 12.0), (-14.0, 10.0), (-4.0, 18.0), (-6.0, 25.0), (-16.0, 20.0), (-27.0, 19.0)]), 53), gray, 1.2));
    cloud(&mut side, &[(27.0, 4.0, 11.0), (24.0, 16.0, 10.0), (14.0, 23.0, 9.6), (22.0, -9.0, 9.0), (14.0, 6.0, 10.0), (9.0, 15.0, 8.0)], 55);
    // And looking at you.
    let f = -3.0;
    let mut face = Vec::new();
    cloud(&mut face, &[(-29.0, 13.0, 10.0), (28.0, 14.0, 10.0), (-33.0, 0.0, 11.0), (32.0, 1.0, 11.0), (-27.0, -11.0, 9.0), (26.0, -11.0, 9.0)], 70);
    for x in [-25.5, 25.0] {
        face.push(cut(snip(lump((x, 3.0), 5.6, 8.6, 1.0, 0.8, 1.0, 9), 80), lit(PEACH, -0.06), 1.0));
    }
    face.push(cut(dome(81), PEACH, 2.0).creased((f, 0.0), 0.0, 0.19));
    // Two lines across his forehead, from thirty years of this.
    for (y, half) in [(-22.0, 9.0), (-17.6, 12.0)] {
        face.push(cut(strip(&[(f - half, y + 1.0), (f - 2.0, y), (f + half, y + 1.4)], 1.0, 0.8), lit(PEACH, -0.30), 0.0));
    }
    for (i, x) in [-15.0f32, 9.6].into_iter().enumerate() {
        face.push(cut(snip(lump((x, 10.0), 6.0, 5.0, 1.0, 1.0, 1.0, 10), 82 + i as u32), mix(PEACH, PINK, 0.8), 0.0).bent(0.1));
    }
    for e in STARE {
        face.push(cut(Path::sided(e, WIDE_EYED, 28, 0.0), WHITE, 1.0).bent(0.05));
    }
    for side in [-1.0f32, 1.0] {
        face.push(cut(snip(flat(&[(f, 13.0), (f + side * 10.0, 12.6), (f + side * 18.0, 20.0), (f + side * 19.0, 30.0), (f + side * 11.0, 26.0), (f + side * 3.0, 22.0), (f, 21.0)]), if side < 0.0 { 88 } else { 89 }), if side < 0.0 { lit(gray, 0.2) } else { lit(gray, -0.16) }, 1.6).bent(0.12));
    }
    face.push(cut(snip(flat(&[(f, -6.0), (f + 0.6, 17.0), (f - 10.0, 12.0)]), 85), lit(PEACH, 0.34), 0.6).bent(0.02));
    face.push(cut(snip(flat(&[(f, -6.0), (f + 8.6, 11.6), (f + 0.4, 17.4)]), 86), lit(PEACH, -0.24), 2.0).bent(0.02));
    let brow = |x: f32, side: f32, n: u32| vec![cut(snip(flat(&[(x - side * 8.0, 1.6), (x - side * 8.6, -3.4), (x + side * 2.0, -6.4), (x + side * 11.0, -4.0), (x + side * 14.0, 1.4), (x + side * 7.0, -0.6), (x + side * 4.0, 2.4), (x, 0.0), (x - side * 4.0, 2.8)]), n), gray, 1.2).bent(0.12)];
    match part {
        0 => bench.glue(&coat, NEAR, 15.0, LEAD, 71),
        1 => bench.loose(&arm(-1.0), NEAR, 14.0, 72),
        2 => bench.loose(&arm(1.0), NEAR, 14.0, 73),
        3 => bench.loose(&back, NEAR, 12.0, 74),
        4 => bench.loose(&side, NEAR, 12.0, 75),
        5 => bench.loose(&face, NEAR, 12.0, 76),
        6 => bench.loose(&brow(STARE[0].0, -1.0, 90), NEAR, 2.0, 77),
        _ => bench.loose(&brow(STARE[1].0, 1.0, 91), NEAR, 2.0, 78),
    }
}

// --- The words ----------------------------------------------------------------------------------------------------------------------------

/// A letter's outside, and then its holes: a hundred tall, from its top left.
type Runs = &'static [&'static [(i8, i8)]];

/// Letters cut without a pencil line: how wide each is, and what's cut.
fn letter(c: char) -> Option<(f32, Runs)> {
    Some(match c {
        'A' => (54.0, &[&[(18, 0), (37, 1), (54, 100), (35, 99), (32, 79), (21, 80), (18, 101), (0, 98)], &[(26, 34), (21, 63), (31, 62)]]),
        'B' => (52.0, &[&[(2, 1), (34, 0), (47, 10), (48, 32), (39, 46), (51, 58), (52, 84), (38, 99), (0, 100)], &[(18, 17), (18, 38), (30, 36), (31, 19)], &[(18, 58), (17, 82), (33, 79), (34, 61)]]),
        'C' => (48.0, &[&[(30, 0), (46, 6), (47, 28), (33, 30), (28, 18), (20, 24), (17, 50), (20, 76), (29, 82), (35, 69), (49, 72), (46, 93), (28, 101), (9, 92), (0, 70), (0, 30), (10, 8)]]),
        'D' => (52.0, &[&[(0, 0), (28, 2), (46, 18), (52, 50), (46, 82), (27, 99), (2, 100)], &[(18, 19), (18, 81), (27, 74), (33, 50), (27, 26)]]),
        'E' => (48.0, &[&[(1, 2), (46, 0), (45, 19), (19, 21), (19, 40), (38, 39), (39, 57), (19, 60), (20, 80), (48, 78), (47, 99), (0, 100)]]),
        'F' => (46.0, &[&[(0, 1), (46, 0), (44, 20), (20, 22), (20, 43), (39, 42), (38, 61), (20, 63), (21, 100), (2, 99)]]),
        'G' => (51.0, &[&[(30, 0), (47, 6), (47, 28), (33, 30), (28, 18), (20, 24), (17, 50), (20, 76), (30, 82), (34, 66), (25, 65), (26, 48), (51, 47), (50, 92), (28, 101), (9, 92), (0, 70), (0, 30), (10, 8)]]),
        'H' => (53.0, &[&[(0, 0), (19, 2), (20, 39), (34, 38), (33, 0), (53, 1), (51, 100), (34, 99), (35, 58), (20, 60), (18, 100), (1, 98)]]),
        'I' => (21.0, &[&[(1, 0), (21, 1), (19, 100), (0, 99)]]),
        'J' => (40.0, &[&[(18, 0), (40, 1), (39, 76), (27, 99), (8, 97), (0, 78), (13, 69), (20, 78)]]),
        'K' => (55.0, &[&[(0, 1), (19, 0), (19, 36), (35, 0), (55, 2), (36, 46), (56, 99), (35, 100), (20, 60), (18, 99), (1, 100)]]),
        'L' => (45.0, &[&[(2, 0), (21, 1), (20, 80), (45, 77), (44, 100), (0, 99)]]),
        'M' => (67.0, &[&[(0, 100), (4, 1), (22, 0), (33, 44), (44, 1), (62, 0), (67, 99), (49, 100), (47, 44), (38, 78), (28, 79), (19, 42), (17, 99)]]),
        'N' => (53.0, &[&[(0, 0), (18, 1), (36, 52), (35, 0), (53, 2), (52, 100), (36, 99), (17, 46), (18, 100), (1, 98)]]),
        'O' => (54.0, &[&[(26, 0), (45, 9), (54, 34), (53, 66), (44, 91), (26, 101), (9, 91), (0, 66), (1, 33), (9, 9)], &[(27, 21), (19, 36), (19, 64), (27, 81), (35, 64), (35, 36)]]),
        'P' => (49.0, &[&[(0, 1), (31, 0), (48, 14), (49, 42), (33, 60), (20, 61), (21, 100), (1, 99)], &[(19, 18), (19, 43), (31, 40), (30, 20)]]),
        'Q' => (57.0, &[&[(26, 0), (45, 9), (54, 34), (53, 66), (48, 82), (58, 98), (44, 108), (34, 98), (26, 101), (9, 91), (0, 66), (1, 33), (9, 9)], &[(27, 21), (19, 36), (19, 64), (27, 81), (35, 64), (35, 36)]]),
        'R' => (53.0, &[&[(0, 1), (31, 0), (48, 13), (48, 38), (37, 54), (53, 98), (33, 100), (21, 64), (19, 99), (1, 100)], &[(19, 17), (19, 42), (30, 38), (30, 19)]]),
        'S' => (50.0, &[&[(28, 0), (46, 6), (45, 27), (31, 28), (24, 19), (19, 27), (45, 56), (50, 76), (40, 96), (20, 101), (2, 92), (1, 71), (16, 69), (22, 81), (30, 76), (5, 47), (0, 26), (10, 6)]]),
        'T' => (50.0, &[&[(0, 0), (50, 2), (49, 21), (34, 22), (35, 100), (15, 99), (17, 21), (1, 20)]]),
        'U' => (53.0, &[&[(0, 0), (19, 1), (20, 70), (27, 81), (34, 70), (33, 0), (53, 2), (52, 74), (42, 95), (26, 101), (10, 95), (1, 74)]]),
        'V' => (56.0, &[&[(0, 1), (20, 0), (29, 58), (37, 1), (56, 0), (38, 100), (19, 99)]]),
        'W' => (77.0, &[&[(0, 0), (18, 1), (24, 56), (32, 14), (46, 14), (53, 56), (59, 0), (77, 2), (64, 100), (48, 99), (39, 56), (30, 100), (13, 99)]]),
        'X' => (57.0, &[&[(0, 0), (21, 1), (29, 30), (37, 0), (57, 1), (41, 49), (58, 100), (37, 99), (28, 68), (20, 100), (0, 98), (17, 49)]]),
        'Y' => (56.0, &[&[(0, 0), (20, 1), (28, 38), (36, 0), (56, 2), (38, 62), (37, 100), (18, 99), (19, 61)]]),
        'Z' => (48.0, &[&[(2, 1), (47, 0), (48, 20), (23, 79), (48, 78), (47, 100), (0, 99), (0, 80), (24, 21), (3, 22)]]),
        '\'' | '’' => (18.0, &[&[(3, 0), (18, 1), (12, 31), (4, 30)]]),
        '.' => (20.0, &[&[(0, 80), (19, 79), (20, 100), (1, 100)]]),
        ',' => (20.0, &[&[(2, 80), (20, 79), (18, 100), (6, 118), (4, 100)]]),
        '!' => (21.0, &[&[(1, 0), (21, 1), (16, 66), (6, 65)], &[(2, 80), (20, 79), (20, 100), (2, 99)]]),
        '?' => (47.0, &[&[(0, 22), (9, 4), (26, 0), (43, 8), (47, 28), (33, 52), (32, 68), (15, 67), (15, 45), (28, 27), (23, 18), (17, 32), (1, 33)], &[(14, 80), (32, 79), (32, 100), (14, 99)]]),
        '-' => (28.0, &[&[(0, 42), (27, 41), (28, 60), (1, 61)]]),
        ' ' => (29.0, &[]),
        _ => return None,
    })
}

/// What they're cut from where there's a letter in them that nobody's cut yet: a face's own outlines, gone round with the scissors.
static OTHERS: Cast = Cast { role: "the paper theater's letters", cuts: &[Cut::new("Franklin Gothic Medium", 400, CONDENSED), Cut::new("Franklin Gothic Medium", 400, NORMAL), Cut::new("Arial", 700, NORMAL)], track: 0.0 };

/// One of the words' letters: what it's cut to, where the middle of its top is, and which half of the line it's in.
struct Hung {
    piece: Piece,
    at: P,
    second: bool,
}

/// They hang where every TV shows them.
const TITLE: Rect = safe::title(640, 480);
/// How tall they are, where their tops are, and how much of the picture's width they may have: as none of them hangs quite straight there's a
/// little to spare.
const CAP: f32 = 48.0;
const TOP: f32 = TITLE.y as f32 + 3.0;
const LINE: f32 = TITLE.w as f32 - 6.0;

/// Both halves of what's said, on one line, each letter on its own thread; or, when they're so long they'd be too small to read, one half over
/// the other.
fn hung(first: &str, second: &str) -> Vec<Hung> {
    let said = [first, second].map(|s| s.trim().to_uppercase());
    let ours = said.iter().all(|s| s.chars().all(|c| letter(c).is_some()));
    // Every letter, a capital 1 tall from 0 down to 1, where it starts, and how wide it is.
    let mut all: Vec<(Path, f32, f32, bool)> = Vec::new();
    let mut pen = 0.0;
    let mut first = 0.0;
    for (i, text) in said.iter().enumerate() {
        if i == 1 && pen > 0.0 {
            first = pen;
            pen += 0.36;
        }
        if ours {
            for c in text.chars() {
                let Some((wide, runs)) = letter(c) else { continue };
                let runs: Vec<Vec<P>> = runs.iter().map(|r| r.iter().map(|(x, y)| (f32::from(*x) / 100.0, f32::from(*y) / 100.0)).collect()).collect();
                if !runs.is_empty() {
                    all.push((Path { runs }, pen, wide / 100.0, i == 1));
                }
                pen += wide / 100.0 + 0.055;
            }
        } else {
            let w = word(look::cast_for(text, &OTHERS), text, 0.05);
            all.extend(w.letters.iter().map(|l| (scissored(&l.path, 0.012), pen + l.x, l.wide, i == 1)));
            pen += w.wide + 0.05;
        }
    }
    let one = LINE / pen.max(0.1) / 0.86;
    let (two, start) = (first > 0.0 && one < 32.0, first + 0.36);
    let wide = if two { first.max(pen - start) } else { pen }.max(0.1);
    // Narrower before they're smaller, but not by much.
    let cap = (LINE / wide / 0.86).min(if two { 24.0 } else { CAP });
    let squeeze = (LINE / wide / cap).min(1.0);
    all.into_iter().enumerate().map(|(i, (path, x, w, second))| {
        // How far along its own line it is, and how wide that is.
        let (x, wide) = if !two { (x, pen) } else if second { (x - start, pen - start) } else { (x, first) };
        let of = |k: u32| chance(i as u32 + 300, k) * 2.0 - 1.0;
        let (tall, turn) = (cap * (1.0 + of(1) * 0.045), of(2) * 0.055);
        let m = Map::shift(-w / 2.0, 0.0).then(Map::scale(tall * squeeze, tall)).then(Map::turn(turn));
        let piece = cut(snipped(path.moved(&m), 400 + i as u32, 0.5), CREAM, 0.0).creased((of(3) * 4.0, tall * 0.5), of(4) * 0.5, 0.07);
        let y = TOP + of(5) * cap / 19.0 + if two && second { cap + 7.0 } else { 0.0 };
        Hung { piece, at: (320.0 + (x + w / 2.0 - wide / 2.0) * cap * squeeze, y), second }
    }).collect()
}

// --- The board ----------------------------------------------------------------------------------------------------------------------------

/// When things happen, in seconds: the words, each tier up, whoever conducts, the breath, the look over his shoulder, everybody else's, what the two
/// beside the tuba are looking at instead, what its player's been holding in, and all of them finding out who that was.
const SAYS: f32 = 0.16;
const TIERS: [f32; 3] = [0.14, 0.38, 0.62];
const COMES: f32 = 0.75;
const BREATH: f32 = 1.08;
const LOOKS: f32 = 4.0;
const ALL_LOOK: f32 = 5.6;
const MINDS: f32 = 6.45;
const BURSTS: f32 = 7.5;
const SLIDE: f32 = 7.82;

/// He looks as if it were somebody else; and then there's a little more of it, and that's too much for whoever's conducting.
const AWAY: f32 = 8.10;
const AGAIN: f32 = 8.41;
const DESPAIRS: f32 = 8.58;

/// How big his cheeks are cut, to be made smaller.
const CHEEK: f32 = 20.0;
/// Where the tuba's bell is, from the middle of its player's head.
const BELL: P = (-36.0, -46.0);

/// Whoever it is: clothes, what's under the chin, the head, and what goes over that.
struct Folk {
    body: Glued,
    under: Option<Glued>,
    head: Glued,
    over: Option<Glued>,
}

/// Something there is to cut out, before it's on.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Job {
    Arch(usize),
    Letter(usize),
    Step(usize),
    Folk(usize),
    Part(usize),
    /// The one with the tuba's head, as red as it gets, and once it's over; and what comes out.
    Red,
    Spent,
    Cheek(usize),
    Puff(usize),
}

pub(in super::super) struct Ready {
    all: Option<Box<Theater>>,
}

/// Everything there is of it, cut out a piece at a time ahead of when it's on: one a picture when there's nothing else to do, two while some are
/// on soon.
struct Theater {
    bench: Bench,
    /// What there is to do, the first of it needed first and when that is, and how much of it's done.
    jobs: Vec<(f32, Job)>,
    done: usize,
    /// The hall as far as it's built, blue first; and as it was before it was rounded off, for the next arch's shadow.
    hall: Vec<[u8; 4]>,
    raw: Vec<[f32; 3]>,
    steps: [Option<Glued>; 3],
    folk: Vec<Option<Folk>>,
    lead: [Option<Glued>; PARTS],
    red: Option<Glued>,
    spent: Option<Glued>,
    /// And a cheek, as it is, at its reddest, and with nothing in it.
    puffed: [Option<Glued>; 3],
    puffs: [Option<Glued>; 4],
    said: Vec<Hung>,
    letters: Vec<Option<Glued>>,
    /// The lamp: how much of each color it leaves each pixel.
    lamp: Vec<u8>,
    /// The picture as it was last filmed, and which that was.
    kept: Option<(i32, u32, Vec<u8>)>,
}

/// How far up something is that springs up, `n` pictures after it's let go.
fn up(n: f32) -> f32 {
    const UP: [f32; 7] = [0.0, 0.42, 0.90, 1.10, 1.03, 0.98, 1.0];
    UP[(n + 0.01).clamp(0.0, 6.0) as usize]
}

/// How many pictures it is since `from`.
fn since(now: f32, from: f32) -> f32 {
    ((now - from) * RATE + 1e-3).floor()
}

/// How full his cheeks are, 0 to 1: it comes up in fits, as he finds room for a little more.
fn full(now: f32) -> f32 {
    let fits = span(now, 2.0, BURSTS - 2.1) * 6.0;
    (fits.floor() + smooth((fits.fract() - 0.55) / 0.3)) / 6.0
}

/// How far to the side whoever sits next to that has moved, at each fit a little more.
fn edges(i: usize, now: f32) -> f32 {
    if i + 1 == TUBA { -8.0 * full(now) } else if i == TUBA + 1 { 9.0 * full(now) } else { 0.0 }
}

/// How many pictures it is since somebody heard it, the nearest first.
fn heard(i: usize, now: f32) -> f32 {
    let (a, b) = (FOLK[i].at, FOLK[TUBA].at);
    since(now, BURSTS + (a.0 - b.0).hypot(a.1 - b.1) / 2600.0)
}

/// How far up that makes them jump.
fn jumps(n: f32) -> f32 {
    if n < 0.0 { 0.0 } else { [7.0, 8.0, 3.0, 0.0][(n as usize).min(3)] }
}

/// Which of the strings is the last to see where all the others are looking: another one each time.
fn late(turn: u32) -> usize {
    ROWS[2].0 + (chance(turn, 47) * (FOLK.len() - ROWS[2].0) as f32) as usize
}

/// Which tier somebody's on.
fn tier(i: usize) -> usize {
    ROWS.iter().find(|r| i < r.0).map_or(0, |r| r.1)
}

/// When they come up: from the middle of it out.
fn comes(i: usize) -> f32 {
    TIERS[tier(i)] + (FOLK[i].at.0 - 320.0).abs() / 320.0 * 0.26
}

/// When a letter's let down: one after another, and quicker where there are many.
fn drops(i: usize, second: bool) -> f32 {
    let from = if second { LOOKS + 0.10 } else { SAYS };
    let i = i as f32;
    from + i * 0.034 / (1.0 + i * 0.012) + chance(i as u32, 71) * 0.10
}

impl Theater {
    fn new() -> Theater {
        let mut bench = Bench::new();
        let said = hung(t::READY_1.t(), t::READY_2.t());
        let (raw, _) = bench.lay(&[cut(wall(), [66, 92, 146], 0.0).bent(0.16)], 1.0, (0.0, 0.0), (640, 480), 11, Some(vec![[0.0; 3]; 640 * 480]));
        let mut lamp = Vec::with_capacity(640 * 480 * 4);
        for y in 0..480 {
            for x in 0..640 {
                let (u, v) = (x as f32 / 640.0, y as f32 / 480.0);
                // It's down on the left, a little warm, and what it doesn't reach is blue; the words, hung in front, get more of it.
                let far = ((u + 0.06) * 0.92).hypot((v - 0.66) * 0.62);
                let k = smooth(span(far, 0.20, 0.92)) * lerp(0.45, 1.0, span(y as f32, 100.0, 46.0));
                lamp.extend([lerp(243.0, 204.0, k) as u8, lerp(251.0, 184.0, k) as u8, lerp(255.0, 178.0, k) as u8, 255]);
            }
        }
        let mut jobs: Vec<(f32, Job)> = Vec::new();
        jobs.extend((0..3).map(|i| ((i + 1) as f32 / RATE, Job::Arch(i))));
        jobs.extend((0..3).map(|i| (TIERS[i], Job::Step(i))));
        jobs.extend((0..FOLK.len()).map(|i| (comes(i), Job::Folk(i))));
        jobs.extend((0..PARTS).map(|i| (if i < 4 { COMES } else { LOOKS }, Job::Part(i))));
        jobs.extend(said.iter().enumerate().map(|(i, l)| (drops(i, l.second), Job::Letter(i))));
        jobs.extend([(comes(TUBA), Job::Cheek(0)), (2.0, Job::Cheek(1)), (2.0, Job::Red), (BURSTS, Job::Cheek(2)), (BURSTS, Job::Spent)]);
        jobs.extend((0..4).map(|i| (BURSTS, Job::Puff(i))));
        jobs.sort_by(|a, b| a.0.total_cmp(&b.0));
        let letters = said.iter().map(|_| None).collect();
        let mut all = Theater { bench, jobs, done: 0, hall: Vec::new(), raw, steps: [None, None, None], folk: FOLK.iter().map(|_| None).collect(), lead: std::array::from_fn(|_| None), red: None, spent: None, puffed: [None, None, None], puffs: [None, None, None, None], said, letters, lamp, kept: None };
        all.rounded();
        all
    }

    fn rounded(&mut self) {
        self.hall.clear();
        self.hall.extend(self.raw.iter().map(|c| [c[2].clamp(0.0, 255.0) as u8, c[1].clamp(0.0, 255.0) as u8, c[0].clamp(0.0, 255.0) as u8, 255]));
    }

    /// The next thing there is to cut out, if it's needed by `now`.
    fn cuts(&mut self, now: f32) -> bool {
        let Some(&(_, job)) = self.jobs.get(self.done).filter(|j| j.0 <= now + 1e-3) else { return false };
        self.done += 1;
        let (tuba, bench) = (FOLK[TUBA], &mut self.bench);
        match job {
            Job::Arch(i) => {
                let (raw, _) = bench.lay(&[arch(i)], 1.0, (0.0, 0.0), (640, 480), 12 + i as u32, Some(std::mem::take(&mut self.raw)));
                self.raw = raw;
                self.rounded();
                if i == 2 {
                    self.raw = Vec::new();
                }
            }
            Job::Letter(i) => self.letters[i] = self.said.get(i).map(|l| bench.loose(std::slice::from_ref(&l.piece), 1.0, 9.0, 300 + i as u32)),
            Job::Step(i) => self.steps[i] = Some(step(bench, i)),
            Job::Folk(i) => {
                let p = &FOLK[i];
                let (under, over) = p.raised();
                // The one it's all about is lit whatever his place is, and so's the name.
                bench.back = if i == TUBA { 0.0 } else if p.plays == Plays::Drum { 0.12 } else { BACK[tier(i)] };
                self.folk[i] = Some(Folk {
                    body: bench.glue(&p.body(), p.size, 7.0, p.at, p.who()),
                    under: (!under.is_empty()).then(|| bench.glue(&under, p.size, 4.0, p.at, p.who() + 2)),
                    head: bench.glue(&p.head(), p.size, 5.0, p.at, p.who() + 1),
                    over: (!over.is_empty()).then(|| if p.bows() { bench.loose(&over, p.size, 6.0, p.who() + 3) } else { bench.glue(&over, p.size, 6.0, p.at, p.who() + 3) }),
                });
                bench.back = 0.0;
            }
            Job::Part(i) => self.lead[i] = Some(conductor(bench, i)),
            Job::Red => self.red = Some(bench.glue(&Player { skin: [226, 74, 66], brow: 0.8, ..tuba }.head(), tuba.size, 5.0, tuba.at, 1)),
            Job::Spent => self.spent = Some(bench.glue(&Player { skin: mix(PINK, CREAM, 0.55), brow: 0.9, hair: Hair::Spikes, ..tuba }.head(), tuba.size, 5.0, tuba.at, 1)),
            Job::Cheek(i) => {
                let skin = [mix(PINK, RED, 0.12), [214, 34, 44], mix(PINK, CREAM, 0.30)][i.min(2)];
                let pieces = if i < 2 {
                    let round = snipped(lump((0.0, 0.0), CHEEK, CHEEK * 0.96, 1.0, 1.0, 1.0, 17), 60, 0.4);
                    // So tight it shines.
                    let shine = strip(&[(-13.0, -1.0), (-11.6, -7.0), (-7.0, -11.6), (-2.4, -13.4)], 1.4, 4.0);
                    vec![cut(round, skin, 0.0).bent(0.24), cut(snipped(shine, 61, 0.4), lit(skin, 0.42), 0.0).bent(0.05)]
                } else {
                    let bag = flat(&[(-5.0, -5.0), (4.0, -5.4), (7.6, 3.0), (9.4, 14.0), (7.0, 22.0), (0.6, 25.0), (-6.4, 22.4), (-9.2, 14.6), (-7.6, 3.0)]);
                    let crease = |x: f32| strip(&[(x, 1.0), (x * 1.5, 8.0), (x * 1.3, 15.0)], 0.7, 1.2);
                    vec![cut(snipped(bag, 60, 0.4), skin, 0.0).creased((0.6, 0.0), 0.0, 0.16), cut(crease(-3.4), lit(skin, -0.28), 0.0), cut(crease(3.6), lit(skin, -0.36), 0.0)]
                };
                self.puffed[i] = Some(bench.loose(&pieces, tuba.size, 2.6, 60));
            }
            Job::Puff(i) => self.puffs[i] = Some(puff(bench, i)),
        }
        true
    }

    /// Where somebody's own plane is, `now` seconds in: it folds up from the floor, moves over if it has to, and jumps.
    fn stands(&self, i: usize, now: f32) -> Option<Map> {
        let p = &FOLK[i];
        let n = since(now, comes(i));
        if n < 1.0 {
            return None;
        }
        let foot = p.at.1 + 96.0 * p.size;
        Some(Map::scale(p.size, p.size).then(Map::shift(p.at.0 + edges(i, now), p.at.1 - jumps(heard(i, now)) * 0.4)).then(Map::scale(1.0, up(n)).about((0.0, foot))))
    }

    fn film(&self, s: &mut Stage, now: f32, turn: u32) {
        let n = (now * RATE).round() as u32;
        let (w, h, k) = (s.w, s.h, s.k);
        // The hall's the picture's own size, if that's what the picture is.
        if (w, h) == (640, 480) {
            s.pixels_mut().copy_from_slice(self.hall.as_flattened());
        } else {
            for (i, p) in s.pixels_mut().as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let (x, y) = (((i % w) as f32 / k) as usize, ((i / w) as f32 / k) as usize);
                *p = self.hall[y.min(479) * 640 + x.min(639)];
            }
        }
        // How hard it is to hold still: harder all the time, until it doesn't matter.
        let strain = if now >= BURSTS { 0.0 } else { 0.35 + 0.85 * span(now, 1.6, BURSTS - 1.6) };
        let shake = |who: u32, k: u32| (chance(who * 17 + k, n) - 0.5) * 2.0 * strain;
        let breath = up(since(now, BREATH));
        // He's shaking all over by the end, one way and the other.
        let throbs = if now < BURSTS { span(now, 4.8, 2.6) * if n.is_multiple_of(2) { 1.5 } else { -1.5 } } else { 0.0 };
        // Where somebody's head is on their own shoulders.
        let head = |i: usize, breath: f32| {
            let who = FOLK[i].who();
            let x = if i == TUBA { throbs } else { edges(i, now) * 0.5 };
            Map::shift(shake(who, 4) * 0.62 + x, (1.0 - breath) * 6.0 + shake(who, 3) * 0.45 - jumps(heard(i, now)) * 0.65)
        };
        let mut from = 0;
        for (row, (to, tier)) in ROWS.into_iter().enumerate() {
            if (row == 0 || ROWS[row - 1].1 != tier)
                && let Some(step) = &self.steps[tier]
                && now >= TIERS[tier] - 1e-3
            {
                step.lay(s, &Map::shift(0.0, (1.0 - up(since(now, TIERS[tier]) + 1.0)) * 26.0));
            }
            // All their backs first, the right one's before the left's, for each one's shadow to fall on the next; then what they hold.
            for i in (from..to).rev() {
                let (Some(m), Some(folk)) = (self.stands(i, now), &self.folk[i]) else { continue };
                self.figure(s, (i, folk), &m, &head(i, breath), (now, breath, turn), &shake);
            }
            for i in from..to {
                let (Some(m), Some(Folk { over: Some(over), .. })) = (self.stands(i, now), &self.folk[i]) else { continue };
                let p = &FOLK[i];
                // Bows waver; the rest only shake.
                let a = shake(p.who(), 5) * 0.018 + sags(i, now, turn) + (1.0 - breath) * 0.5;
                let to = Map::shift(shake(p.who(), 6) * 0.7 + if i == TUBA { throbs * 0.5 } else { 0.0 }, shake(p.who(), 7) * 0.9 + (1.0 - breath) * 46.0 - jumps(heard(i, now)) * 0.5);
                over.lay(s, &if p.bows() { Map::turn(a).about((0.0, p.head[1] + 20.0)).then(to) } else { to }.then(m));
                if i == TUBA {
                    self.cheeks(s, &head(i, breath).then(m), now);
                }
            }
            from = to;
        }
        self.conducts(s, now, n, strain);
        self.words(s, now);
        self.bursts(s, now);
        let dims = |p: &mut u8, l: u8| *p = ((u16::from(*p) * u16::from(l) + 255) >> 8) as u8;
        if (w, h) == (640, 480) {
            s.pixels_mut().iter_mut().zip(&self.lamp).for_each(|(p, l)| dims(p, *l));
        } else {
            for (i, p) in s.pixels_mut().as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let l = ((((i / w) as f32 / k) as usize).min(479) * 640 + (((i % w) as f32 / k) as usize).min(639)) * 4;
                p.iter_mut().zip(&self.lamp[l..]).for_each(|(p, l)| dims(p, *l));
            }
        }
    }

    fn figure(&self, s: &mut Stage, (i, folk): (usize, &Folk), m: &Map, head: &Map, (now, breath, turn): (f32, f32, u32), shake: &impl Fn(u32, u32) -> f32) {
        let p = &FOLK[i];
        let who = p.who();
        folk.body.lay(s, m);
        if let Some(under) = &folk.under {
            under.lay(s, &Map::shift(0.0, (1.0 - breath) * 40.0 + shake(who, 2) * 0.55).then(*m));
        }
        let head = head.then(*m);
        folk.head.lay(s, &head);
        if i == TUBA {
            if now >= BURSTS {
                self.spent.iter().for_each(|h| h.lay(s, &head));
            } else if full(now) > 0.0 {
                self.red.iter().for_each(|h| h.faint(s, &head, full(now)));
            }
        }
        // Where they're looking: at whoever's conducting; at you, all of them at once; and then at whoever did that.
        let lands = if i == TUBA { (470.0, 342.0) } else { (406.0, 274.0) };
        let look = |to: P| {
            let (dx, dy) = (to.0 - p.at.0, to.1 - p.at.1);
            let far = dx.hypot(dy).max(1.0);
            (dx / far, dy / far)
        };
        let slid = smooth(span(now, SLIDE, 0.25));
        let (a, b) = (look(lands), look(FOLK[TUBA].at));
        // Whoever sits beside him has something else to keep an eye on by then.
        let beside = i + 1 == TUBA || i == TUBA + 1;
        let a = if beside && now >= MINDS { b } else if now >= ALL_LOOK + if i == late(turn) { 0.75 } else { 0.0 } { (0.0, 0.06) } else { a };
        let mut gaze = (lerp(a.0, b.0, slid), lerp(a.1, b.1, slid));
        let mut pupil = if heard(i, now) >= 0.0 && now < SLIDE { 0.32 } else { 0.50 };
        if i == TUBA {
            // He's begging, by the end; and then there's something interesting over there.
            let beg = smooth(span(now, 4.7, 0.25));
            gaze = (lerp(a.0, 0.0, beg), lerp(a.1, 0.10, beg));
            pupil = lerp(0.50, 0.32, span(now, 5.0, 2.4));
            if now >= BURSTS {
                let away = smooth(span(now, AWAY, 0.17));
                (gaze, pupil) = ((lerp(0.0, 0.95, away), lerp(0.1, -0.35, away)), 0.50);
            }
        }
        let r = p.eyes[0];
        // Everybody blinks, once in a couple of seconds, when they can't help it.
        let at = now / 2.6 + chance(who, 9);
        let since = at.fract() * 2.6 - chance(who.wrapping_add(turn.wrapping_mul(7)), at as u32) * 2.4;
        let blinks = now > 1.7 && now < BURSTS && (0.0..0.1).contains(&since);
        for right in [false, true] {
            let e = p.eye(right);
            if blinks {
                s.fill(&Path::sided(e, r + 0.5, 18, 0.0), &head, lit(p.skin, -0.10));
                s.fill(&strip(&[(e.0 - r, e.1 + 0.6), (e.0, e.1 + 2.2), (e.0 + r, e.1 + 0.6)], 1.3, 1.3), &head, COCOA);
            } else {
                let far = r * (1.0 - pupil) - 0.3;
                let low = p.eyes[2] * r * 0.7;
                s.fill(&Path::sided((e.0 + gaze.0 * far, (e.1 + gaze.1 * far).max(e.1 - r + r * pupil + low * 1.6)), r * pupil, 16, 0.0), &head, NIGHT);
            }
        }
    }

    /// What the one with the tuba has in his cheeks: more every time you look, until there's nothing in them.
    fn cheeks(&self, s: &mut Stage, head: &Map, now: f32) {
        let p = &FOLK[TUBA];
        let [w, h, ..] = p.head;
        if now >= BURSTS {
            // They flap, and then they hang.
            let flap = rung(now - BURSTS, 2.9, 3.6);
            for side in [-1.0f32, 1.0] {
                let m = Map::scale(1.0, 1.0 + flap * 0.3).then(Map::turn(-side * (0.10 + flap.max(-0.25) * 1.2))).then(Map::shift(side * w * 0.76 + p.turned(), h * 0.38)).then(*head);
                self.puffed[2].iter().for_each(|c| c.lay(s, &m));
            }
            return;
        }
        let full = full(now);
        let r = lerp(9.2, CHEEK, full) + 1.6 * span(now, BURSTS - 0.25, 0.16);
        for side in [-1.0f32, 1.0] {
            let c = (side * (w * lerp(0.66, 0.78, full) + r * 0.46) + p.turned(), h * 0.46 + r * 0.24 * full);
            let m = Map::scale(r / CHEEK, r / CHEEK).then(Map::shift(c.0, c.1)).then(*head);
            for (cheek, much) in self.puffed.iter().zip([1.0, full]).filter(|c| c.1 > 0.0) {
                cheek.iter().for_each(|c| c.faint(s, &m, much));
            }
        }
    }

    fn conducts(&self, s: &mut Stage, now: f32, n: u32, strain: f32) {
        let came = since(now, COMES);
        let [Some(coat), Some(left), Some(right), ..] = &self.lead else { return };
        if came < 1.0 {
            return;
        }
        let shake = |k: u32| (chance(9000 + k, n) - 0.5) * 2.0 * strain;
        let jump = jumps(since(now, BURSTS + 0.08));
        let m = Map::scale(NEAR, NEAR).then(Map::shift(LEAD.0, LEAD.1 + (1.0 - up(came)) * 230.0 - jump * 0.7));
        let raised = up(since(now, BREATH - 0.08));
        for (i, (arm, side)) in [(left, -1.0f32), (right, 1.0)].into_iter().enumerate() {
            arm.lay(s, &Map::turn((1.0 - raised) * 1.9 * side + shake(i as u32) * 0.010).about((side * 42.0, 15.0)).then(m));
        }
        coat.lay(s, &m);
        let shut: f32 = if now < DESPAIRS { 0.0 } else { [0.45, 0.8, 1.0][(since(now, DESPAIRS) as usize).min(2)] };
        // Round he comes, in as many pictures as there are of it.
        let round = since(now, LOOKS);
        let which = if round < 0.0 { 0 } else if round < 2.0 { 1 } else { 2 };
        let tilt = if which == 2 { -0.07 + shake(4) * 0.006 } else { shake(4) * 0.012 };
        let head = Map::turn(tilt).about((0.0, 30.0)).then(Map::shift(HEAD.0 + if which == 0 { 0.0 } else { -3.0 }, HEAD.1 - jump * 0.5 + shut * 4.0)).then(m);
        self.lead[3 + which].iter().for_each(|h| h.lay(s, &head));
        if which < 2 {
            return;
        }
        let slid = smooth(span(now, SLIDE + 0.08, 0.25));
        let blink = (5.25..5.42).contains(&now);
        for (i, e) in STARE.into_iter().enumerate() {
            let r = WIDE_EYED;
            s.fill(&Path::sided((e.0 + slid * 4.0, e.1 + 0.4 - slid * 2.0), 3.2, 18, 0.0), &head, NIGHT);
            let shut = if blink { 1.0 } else { shut.max(0.16) };
            // A lid's as much of the eye's own circle as is above where it's got to.
            let low = lerp(-r, r, shut);
            let a = (low / r).clamp(-1.0, 1.0).asin();
            // Right down, it's a line across, not a point at the bottom.
            let line = low.min(r * 0.45);
            let lid = Path::of((0..=14).map(|i| lerp(PI - a, TAU + a, i as f32 / 14.0)).map(|a| (e.0 + a.cos() * (r + 0.8), e.1 + a.sin() * (r + 0.8))).collect());
            s.fill(&lid, &head, lit(PEACH, if i == 0 { -0.04 } else { -0.20 }));
            let half = (r * r - line * line).max(0.0).sqrt() + 0.8;
            s.fill(&strip(&[(e.0 - half, e.1 + line), (e.0, e.1 + line + 0.6 + shut), (e.0 + half, e.1 + line)], 1.5, 1.5), &head, COCOA);
        }
        // One of his eyebrows asks the question again.
        let asks = up(since(now, 6.1)) * (1.0 - span(now, BURSTS, 0.08));
        for (i, brow) in self.lead[6..].iter().enumerate() {
            let y = STARE[i].1 - WIDE_EYED - 2.0 + shut * 3.0 - jump * 0.5 - if i == 1 { asks * 6.0 } else { -asks * 1.4 };
            brow.iter().for_each(|b| b.lay(s, &Map::shift(0.0, y).then(head)));
        }
    }

    /// What comes out of the tuba, in the end: all of it, up through the words and away, and then the last of it.
    fn bursts(&self, s: &mut Stage, now: f32) {
        let p = &FOLK[TUBA];
        let bell = (p.at.0 + BELL.0 * p.size, p.at.1 + BELL.1 * p.size);
        // When each goes, how far to the side, how fast up, and how big it is.
        const GO: [(f32, f32, f32, f32); 4] = [(BURSTS, 8.0, 186.0, 1.55), (BURSTS + 0.08, -52.0, 168.0, 1.2), (BURSTS + 0.08, 56.0, 150.0, 1.25), (AGAIN, 5.0, 14.0, 1.0)];
        // The first out is in front.
        for (i, (puff, (from, x, fast, size))) in self.puffs.iter().zip(GO).enumerate().rev() {
            let n = since(now, from);
            let Some(puff) = puff.as_ref().filter(|_| n >= 0.0) else { continue };
            let t = n / RATE;
            let big = [0.45, 0.95, 1.12, 1.0][(n as usize).min(3)] * size;
            let y = bell.1 - 4.0 - fast * t - (1.0 - (-9.0 * t).exp()) * if i == 3 { 10.0 } else { 30.0 };
            puff.lay(s, &put(bell.0 + x * (1.0 - (-3.4 * t).exp()), y, big, (chance(i as u32, 3) - 0.5) * 0.4 + t * 0.3));
        }
    }

    /// What's said, a letter to a thread: the first half as the hall goes up, the rest once he's looking at you.
    fn words(&self, s: &mut Stage, now: f32) {
        let bell = FOLK[TUBA].at.0 + BELL.0 * FOLK[TUBA].size;
        for (i, (l, glued)) in self.said.iter().zip(&self.letters).enumerate() {
            let from = drops(i, l.second);
            let k = since(now, from);
            let Some(glued) = glued.as_ref().filter(|_| k >= 0.0) else { continue };
            let drop = [-86.0, -34.0, 7.0, -4.0, 1.5, 0.0][(k as usize).min(5)];
            // They hang, so they swing: less and less, and more if something goes off under them.
            let near = (l.at.0 - bell).abs();
            let blown = now - BURSTS - near / 700.0;
            let (mut a, mut lift) = (0.07 * rung(now - from, 0.9, 1.6) + 0.010 * wiggle(i as u32 / 3 + 50, now, 0.7), 0.0);
            if blown > 0.0 {
                a += 0.24 * rung(blown + 0.12, 1.4, 1.5) * (1.0 - near / 260.0).max(0.0) * if l.at.0 < bell { 1.0 } else { -1.0 };
                lift = 22.0 * rung(blown, 1.3, 2.4) * (1.0 - near / 170.0).max(0.0);
            }
            let m = Map::turn(a).about((0.0, -l.at.1 - 40.0)).then(Map::shift(l.at.0, l.at.1 + drop - lift));
            s.fill(&strip(&[(0.0, -140.0), (0.0, 3.0)], 1.1, 1.1), &m, mix(MIDNIGHT, CREAM, 0.55));
            glued.lay(s, &m);
        }
    }
}

/// How far down somebody's bow has got: some get heavy, and are snatched up again, other ones each time.
fn sags(i: usize, now: f32, turn: u32) -> f32 {
    let (first, all) = (ROWS[2].0, ROWS[4].0 - ROWS[2].0);
    for (n, from) in [(0u32, 2.4f32), (1, 5.3)] {
        if first + (chance(turn, 40 + n) * all as f32) as usize % all == i {
            let caught = from + 1.42;
            return if now >= caught { if now < caught + 0.18 { 0.10 } else { 0.0 } } else { -0.42 * smooth(span(now, from, 1.3)) };
        }
    }
    0.0
}

fn wall() -> Path {
    flat(&[(-20.0, -20.0), (660.0, -20.0), (660.0, 500.0), (-20.0, 500.0)])
}

/// One of the arches the hall's built of, the furthest away and the narrowest first.
fn arch(i: usize) -> Piece {
    let c = (320.0, 356.0);
    let (rx, ry, color, lift) = [(196.0, 226.0, [52, 74, 122], 9.0), (258.0, 272.0, [41, 59, 101], 10.0), (322.0, 316.0, MIDNIGHT, 11.0)][i.min(2)];
    // The opening's a hole: it goes round the other way.
    let hole: Vec<P> = (0..=22).map(|i| PI * i as f32 / 22.0).map(|a| (c.0 + a.cos() * rx, c.1 - a.sin() * ry)).chain([(c.0 - rx, 520.0), (c.0 + rx, 520.0)]).collect();
    let mut path = wall();
    path.runs.extend(snipped(Path::of(hole), 801 + i as u32, 2.2).runs);
    cut(path, color, lift).bent(0.14)
}

/// The front of the `i`th tier from the back: a strip right across, its top a little hollow, as they sit round whoever's conducting.
fn step(bench: &mut Bench, i: usize) -> Glued {
    let (y, tall, color) = [(274.0, 30.0, [36, 52, 92]), (350.0, 44.0, [30, 43, 78]), (436.0, 60.0, [24, 34, 64])][i.min(2)];
    let hollow = |x: f32| 16.0 * ((x - 320.0) / 320.0).powi(2);
    let mut run: Vec<P> = (0..=20).map(|n| -12.0 + n as f32 * 33.2).map(|x| (x, y + hollow(x))).collect();
    run.extend([(652.0, y + tall + 20.0), (-12.0, y + tall + 20.0)]);
    let mut pieces = vec![cut(snipped(Path::of(run), 820 + i as u32, 1.2), color, 0.0).bent(0.12)];
    for n in 0..24 {
        let x = n as f32 * 28.0 - 4.0;
        pieces.push(cut(snipped(lump((x, y + 13.0 + hollow(x)), 5.0, 5.0, 1.0, 1.0, 1.0, 9), 830 + n, 0.5), lit(color, 0.16), 0.0));
    }
    bench.glue(&pieces, 1.0, 6.0, (0.0, 0.0), 820 + i as u32)
}

/// A breath held for six seconds, in paper: lumps of it, some over others. The biggest is first.
fn puff(bench: &mut Bench, i: usize) -> Glued {
    let big = [1.0, 0.72, 0.6, 0.42][i.min(3)];
    let who = 640 + i as u32 * 20;
    let pieces: Vec<Piece> = (0..9u32).map(|n| {
        // Eight round the edge, by turns, and one in the middle of them.
        let of = |k: u32| chance(who + n, k);
        let a = (n * 3 % 8) as f32 / 8.0 * TAU + of(1) * 0.4;
        let (far, r) = if n < 8 { (17.0 + of(2) * 5.0, 9.0 + of(3) * 4.5) } else { (0.0, 16.0) };
        let round = lump((a.cos() * far * 1.15 * big, a.sin() * far * 0.80 * big), r * big, r * 0.92 * big, 1.0, 1.0, 1.0, 11);
        cut(snipped(round, who + n, 0.5), lit([200, 216, 228], if n == 8 { 0.16 } else { -0.09 * (n % 2) as f32 }), 1.8 * big).bent(0.18)
    }).collect();
    bench.loose(&pieces, 1.0, 6.0, who)
}

/// A set's: a few of them, in what a set has for pixels, which is ten units each, and nothing half on one. Three tiers, creased down the middle,
/// with their eyes on whoever's got the baton up.
fn tiny(s: &mut Stage, now: f32) {
    let raised = up(since(now, BREATH));
    let dot = |s: &mut Stage, x: f32, y: f32, w: f32, h: f32, c: Rgb| s.fill(&Path::rect(x * 10.0, y * 10.0, w * 10.0, h * 10.0), &Map::ID, c);
    // The lamp's side of the crease, and the other.
    let fold = |s: &mut Stage, x: f32, y: f32, w: f32, h: f32, c: Rgb| {
        dot(s, x, y, w / 2.0, h, lit(c, 0.10));
        dot(s, x + w / 2.0, y, w / 2.0, h, lit(c, -0.26));
    };
    s.ground(Paint::Along((0.0, 200.0), (640.0, 200.0), &[(0.0, [38, 53, 94]), (1.0, [20, 28, 54])]));
    s.fill(&Path::ellipse((320.0, 340.0), 300.0, 320.0), &Map::ID, [44, 62, 108]);
    s.fill(&Path::ellipse((320.0, 340.0), 236.0, 270.0), &Map::ID, [62, 87, 140]);
    // Where each one's head begins, skin, hair, clothes, and what's held up: a bow, a trumpet, a tuba, two sticks, a horn, a clarinet, a flute,
    // or the drum with the name on it.
    const FEW: [(f32, f32, Rgb, Rgb, Rgb, u8); 14] = [
        (2.0, 11.0, NUT, NIGHT, OCHRE, 3),
        (14.0, 9.0, PEACH, RUST, PINE, 1),
        (56.0, 11.0, PINK, COCOA, SAGE, 2),
        (29.0, 1.0, PEACH, RED, OCHRE, 7),
        (0.0, 21.0, PEACH, OCHRE, RED, 4),
        (10.0, 20.0, NUT, NIGHT, DENIM, 5),
        (20.0, 21.0, TAN, NIGHT, PINE, 6),
        (38.0, 21.0, TAN, NIGHT, PINE, 9),
        (48.0, 20.0, PEACH, RED, OCHRE, 5),
        (58.0, 21.0, TAN, CREAM, RED, 9),
        (1.0, 32.0, PEACH, RED, PINE, 0),
        (10.0, 31.0, TAN, NIGHT, OCHRE, 0),
        (49.0, 31.0, NUT, RUST, RED, 0),
        (58.0, 32.0, PEACH, PINE, DENIM, 0),
    ];
    for (x, y, skin, hair, cloth, holds) in FEW {
        let tier = if y < 15.0 { 0 } else if y < 25.0 { 1 } else { 2 };
        let up = up(since(now, TIERS[tier] + (x - 29.0).abs() / 32.0 * 0.2));
        if up <= 0.0 {
            continue;
        }
        let y = y + ((1.0 - up) * 14.0).round();
        let low = ((1.0 - raised) * 6.0).round();
        // Whoever's further back is further from the lamp; but not the one it's about, or the name.
        let far = if matches!(holds, 2 | 7) { 0.0 } else { [0.26, 0.12, 0.0][tier] };
        let [skin, hair, cloth] = [skin, hair, cloth].map(|c| mix(c, MIDNIGHT, far));
        s.fill(&Path::rect((x - 0.2) * 10.0, (y + 1.0) * 10.0, 80.0, 170.0), &Map::ID, faint(NIGHT, 0.5));
        fold(s, x - 1.0, y + 7.0, 8.0, 13.0, cloth);
        fold(s, x, y, 6.0, 7.0, skin);
        fold(s, x, y - 1.0, 6.0, 2.0, hair);
        // Two punched holes' worth of paper, and which side of them they're looking to.
        dot(s, x + 1.0, y + 2.0, 4.0, 2.0, WHITE);
        for e in [1.0, 3.0] {
            dot(s, x + e + if x < 29.0 { 1.0 } else { 0.0 }, y + 3.0, 1.0, 1.0, NIGHT);
        }
        match holds {
            0 => {
                let (x, y) = (x - 2.0, y + low);
                for i in 0..4 {
                    dot(s, x + i as f32, y + 4.0 - i as f32 * 3.0, 1.0, 3.0, WHITE);
                }
                dot(s, x - 1.0, y + 6.0, 2.0, 2.0, skin);
            }
            1 => {
                dot(s, x - 5.0, y + 5.0 + low, 8.0, 1.0, OCHRE);
                dot(s, x - 6.0, y + 4.0 + low, 1.0, 3.0, lit(OCHRE, 0.3));
            }
            2 => {
                let (l, y) = (x - 9.0, y - 5.0 + low);
                fold(s, l + 2.0, y + 1.0, 4.0, 17.0, OCHRE);
                fold(s, l, y, 8.0, 2.0, OCHRE);
                dot(s, l + 1.0, y, 6.0, 1.0, lit(OCHRE, -0.5));
                // He's got more in there than anybody.
                for x in [x - 2.0, x + 5.0] {
                    dot(s, x, y + 9.0 - low, 3.0, 4.0, [222, 40, 46]);
                    dot(s, x, y + 9.0 - low, 1.0, 1.0, PINK);
                }
            }
            3 => {
                for side in [-2.0, 7.0] {
                    dot(s, x + side, y + 1.0 + low, 1.0, 7.0, CREAM);
                }
            }
            4 => {
                fold(s, x + 1.0, y + 8.0 + low, 4.0, 4.0, OCHRE);
                dot(s, x + 2.0, y + 9.0 + low, 2.0, 2.0, lit(OCHRE, -0.5));
            }
            5 => dot(s, x + 2.0, y + 6.0 + low, 2.0, 7.0, NIGHT),
            6 => dot(s, x - 3.0, y + 5.0 + low, 8.0, 1.0, CREAM),
            7 => {
                let c = (320.0, y * 10.0 + 134.0);
                s.fill(&Path::circle(c, 78.0), &Map::ID, RED);
                s.fill(&Path::circle(c, 67.0), &Map::ID, CREAM);
                s.fill(&look::logo().all, &put(c.0 - look::WIDE * 50.0 / 2.0, c.1 - 31.0, 50.0, 0.0), NIGHT);
            }
            _ => {}
        }
    }
    let came = up(since(now, COMES));
    if came <= 0.0 {
        return;
    }
    // And from behind, two clouds of hair and nothing on top, whoever they're all waiting for.
    let y = ((1.0 - came) * 24.0).round();
    let to = |a: f32, b: f32| lerp(a, b, raised);
    let (left, right) = ((to(14.0, 18.0).round(), to(42.0, 21.0).round() + y), (to(48.0, 44.0).round(), to(42.0, 21.0).round() + y));
    for (elbow, hand, c) in [((17.5, 36.0 + y), left, [40, 50, 88]), ((46.5, 36.0 + y), right, [16, 21, 44])] {
        let shoulder = (32.0 + (elbow.0 - 32.0f32).signum() * 6.0, 40.0 + y);
        let bent = strip(&[(shoulder.0 * 10.0, shoulder.1 * 10.0), (elbow.0 * 10.0, elbow.1 * 10.0), (hand.0 * 10.0 + 20.0, hand.1 * 10.0 + 40.0)], 42.0, 34.0);
        s.fill(&bent, &Map::shift(12.0, 8.0), faint(NIGHT, 0.6));
        s.fill(&bent, &Map::ID, c);
        dot(s, hand.0, hand.1 + 4.0, 4.0, 1.0, CREAM);
        dot(s, hand.0, hand.1, 4.0, 4.0, PEACH);
    }
    // One hand's spread, and the other has the baton.
    for x in [-1.0, 1.0, 3.0] {
        dot(s, left.0 + x, left.1 - 2.0, 1.0, 3.0, PEACH);
    }
    let from = ((right.0 + 1.5) * 10.0, (right.1 + 1.0) * 10.0);
    let tip = (from.0 + to(100.0, 0.0), from.1 - to(10.0, 200.0));
    s.fill(&strip(&[from, tip], 30.0, 30.0), &Map::ID, NIGHT);
    s.fill(&strip(&[from, tip], 12.0, 10.0), &Map::ID, [255, 253, 244]);
    s.fill(&flat(&[(270.0, (36.0 + y) * 10.0), (370.0, (36.0 + y) * 10.0), (430.0, (39.0 + y) * 10.0), (410.0, (50.0 + y) * 10.0), (230.0, (50.0 + y) * 10.0), (210.0, (39.0 + y) * 10.0)]), &Map::ID, Paint::Along((310.0, 0.0), (330.0, 0.0), &[(0.49, [46, 57, 98]), (0.51, [16, 21, 44])]));
    // His head: a dome, and hair in lumps from ear to ear.
    fold(s, 27.0, 25.0 + y, 10.0, 9.0, PEACH);
    fold(s, 28.0, 23.0 + y, 8.0, 2.0, PEACH);
    for (x, v, shade) in [(25.4, 27.6, 0.0), (38.6, 27.6, -0.24), (26.6, 31.4, 0.0), (37.4, 31.4, -0.26), (30.2, 33.4, -0.04), (33.8, 33.4, -0.18)] {
        s.fill(&Path::circle((x * 10.0, (v + y) * 10.0), 27.0), &Map::ID, lit(CREAM, shade));
    }
}

impl Board for Ready {
    fn draw(&mut self, s: &mut Stage, _: &mut Camera, t: f32, today: &Today) {
        let n = (t.clamp(0.0, 600.0) * RATE + 1e-3).floor() as i32;
        let now = n as f32 / RATE;
        if s.small() {
            return tiny(s, now);
        }
        let all = self.all.get_or_insert_with(|| Box::new(Theater::new()));
        let same = s.pixels().len();
        if let Some((was, turn, px)) = &all.kept
            && *was == n
            && *turn == today.turn
            && px.len() == same
        {
            s.pixels_mut().copy_from_slice(px);
            // One thing for later; and another, if it's for soon.
            if all.cuts(f32::MAX) {
                all.cuts(now + 0.3);
            }
            return;
        }
        while all.cuts(now) {}
        all.film(s, now, today.turn);
        let mut px = all.kept.take().map(|k| k.2).unwrap_or_default();
        px.clear();
        px.extend_from_slice(s.pixels());
        all.kept = Some((n, today.turn, px));
    }
}

pub(in super::super) fn new(_small: bool) -> Ready {
    Ready { all: None }
}
