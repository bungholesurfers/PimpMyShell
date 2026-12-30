//! Harrowgate Auto & Apocalypse: Pauline Harrowgate's van murals of the end of the world. Each ident's a part of a van, fittings and all, that
//! shuts on one video and opens on the next.
//!
//! No outlines: an edge is hard on one side and sprayed away to specks on the other. There's one horizon, always as high, always on fire, and
//! the name stands on it. The paint never moves: fire does, light does, and the van. White goes on last. No skulls, only animals.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use super::super::house::{Air, House, Lines, Mark, Span};
use super::super::look::{self, logo};
use crate::feed::fonts::{Cast, Cut, NORMAL};
use crate::feed::motion::ease::{chance, frames, lerp, off, out, past, rung, smooth, span, thrown, wiggle};
use crate::feed::motion::ink::{Eye, Path, put};
use crate::feed::motion::letters::{Set, word};
use crate::feed::motion::relief::{Finish, Relief};
use crate::feed::motion::sheet::{Sheet, clouds};
use crate::feed::motion::{How, Paint, Stage, along, faint, light, lit};
use crate::feed::pic::{Rgb, mix};
use crate::feed::safe;
use crate::feed::shape::{Map, P};
use crate::lang::ph1 as t;

const NIGHT: Rgb = [11, 6, 20];
const BRUISE: Rgb = [42, 15, 74];
const OXBLOOD: Rgb = [90, 12, 18];
const FIRE: Rgb = [212, 38, 10];
const ORANGE: Rgb = [255, 122, 18];
const YELLOW: Rgb = [255, 210, 60];
const HORIZON: Rgb = [255, 246, 208];
const MINT: Rgb = [111, 224, 208];
/// What a van's painted, under all that.
const PAINTS: [Rgb; 4] = [[74, 8, 16], [12, 26, 62], [10, 44, 34], [42, 12, 56]];

/// Where words may be, in units: left, top, right and bottom.
const SAFE: [f32; 4] = {
    let r = safe::title(640, 480);
    [r.x as f32, r.y as f32, r.right() as f32, r.bottom() as f32]
};
/// Where the horizon is, on everything.
const LEVEL: f32 = 308.0;
/// The name, as she stands it on that: how tall its capitals are, and where the first begins.
const CAP: f32 = 170.0;
const LEFT: f32 = 107.0;

static BOLD: Cast = Cast { role: "Harrowgate's capitals", cuts: &[Cut::new("Palatino Linotype", 700, NORMAL), Cut::new("Georgia", 700, NORMAL), Cut::new("Times New Roman", 700, NORMAL)], track: 0.0 };
static SMALL: Cast = Cast { role: "Harrowgate's small words", cuts: &[Cut::new("Palatino Linotype", 700, NORMAL).italic(), Cut::new("Georgia", 700, NORMAL).italic(), Cut::new("Times New Roman", 700, NORMAL).italic()], track: 0.0 };
static PLATE: Cast = Cast { role: "Harrowgate's number plates", cuts: &[Cut::new("Bahnschrift", 700, NORMAL), Cut::new("Arial", 700, NORMAL)], track: 0.0 };
static SIGNED: Cast = Cast { role: "Harrowgate's signature", cuts: &[Cut::new("Segoe Script", 700, NORMAL), Cut::new("Segoe Print", 700, NORMAL), Cut::new("Arial", 700, NORMAL)], track: 0.0 };

// --- Paint -----------------------------------------------------------------------------------------------------------------------------------

/// How thick the cloud is at a place, 0 to 1, a tile of it `wide` by `tall`.
#[inline]
fn fog(x: f32, y: f32, wide: f32, tall: f32) -> f32 {
    let tile = clouds();
    let (u, v) = (x / wide * 256.0, y / tall * 256.0);
    let (iu, iv) = (u.floor(), v.floor());
    let (fu, fv) = (u - iu, v - iv);
    let (iu, iv) = (iu as i32 as usize, iv as i32 as usize);
    let at = |i: usize, j: usize| tile[((iv.wrapping_add(j)) & 255) * 256 + (iu.wrapping_add(i) & 255)];
    let (top, low) = (lerp(at(0, 0), at(1, 0), fu), lerp(at(0, 1), at(1, 1), fu));
    lerp(top, low, fv)
}

fn step(k: f32, from: f32, to: f32) -> f32 {
    smooth((k - from) / (to - from))
}

fn rgb(c: Rgb) -> [f32; 3] {
    c.map(f32::from)
}

fn blend(a: [f32; 3], b: [f32; 3], k: f32) -> [f32; 3] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k)
}

/// A number from 0 to 1 for a place: the same there every time.
fn speck(x: usize, y: usize) -> f32 {
    let mut n = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca6b).rotate_left(13);
    n = (n ^ (n >> 15)).wrapping_mul(0x2c1b_3c6d);
    n = (n ^ (n >> 13)).wrapping_mul(0x297a_2d39);
    (n >> 8) as f32 / (1 << 24) as f32
}

/// Paint with no edge in it, over the box (left, top, right, bottom): each place's color and how much, 0 to 255 and 0 to 1, worked out every few
/// pixels (`EACH`) and run together in between; with the grain that spray dries to, and where it's thin, only specks.
fn wash<const EACH: usize, F: Fn(f32, f32) -> ([f32; 3], f32)>(s: &mut Stage, [x0, y0, x1, y1]: [f32; 4], of: F) {
    let (w, h, k) = (s.w, s.h, s.k);
    let from = ((x0 * k).max(0.0) as usize, (y0 * k).max(0.0).round() as usize);
    let to = (((x1 * k).ceil().max(0.0) as usize).min(w), ((y1 * k).round().max(0.0) as usize).min(h));
    if from.0 >= to.0 || from.1 >= to.1 {
        return;
    }
    let (cols, rows) = ((to.0 - from.0).div_ceil(EACH) + 1, (to.1 - from.1).div_ceil(EACH) + 1);
    let mut grid = Vec::with_capacity(cols * rows);
    for j in 0..rows {
        // The last of them no further than the box's own edge, so that what's past a hard one isn't in it.
        let y = (((from.1 + j * EACH) as f32 + 0.5).min(to.1 as f32 - 0.5)) / k;
        for i in 0..cols {
            let ([r, g, b], a) = of(((from.0 + i * EACH) as f32 + 0.5) / k, y);
            grid.push([r, g, b, a.clamp(0.0, 1.0)]);
        }
    }
    let px = s.pixels_mut().as_chunks_mut::<4>().0;
    let mut line = vec![[0.0f32; 4]; cols];
    for y in from.1..to.1 {
        let (j, fy) = ((y - from.1) / EACH, ((y - from.1) % EACH) as f32 / EACH as f32);
        let (top, low) = (&grid[j * cols..][..cols], &grid[(j + 1).min(rows - 1) * cols..][..cols]);
        for ((o, a), b) in line.iter_mut().zip(top).zip(low) {
            *o = std::array::from_fn(|c| a[c] + (b[c] - a[c]) * fy);
        }
        let row = &mut px[y * w + from.0..y * w + to.0];
        for ((few, ends), i) in row.chunks_mut(EACH).zip(line.windows(2)).zip(0..) {
            let (a, b) = (ends[0], ends[1]);
            if a[3].max(b[3]) <= 0.003 {
                continue;
            }
            let all = a[3].min(b[3]) >= 0.98;
            for (n, p) in few.iter_mut().enumerate() {
                let fx = n as f32 / EACH as f32;
                let c: [f32; 4] = std::array::from_fn(|c| a[c] + (b[c] - a[c]) * fx);
                let grain = speck(from.0 + i * EACH + n, y) - 0.5;
                let (tone, add) = (1.0 + grain * 0.09, grain * 2.0 + 0.5);
                if all {
                    *p = [(c[2] * tone + add) as u8, (c[1] * tone + add) as u8, (c[0] * tone + add) as u8, 255];
                    continue;
                }
                // Half gone, it's half specks.
                let a = if c[3] < 0.98 { (c[3] + grain * 0.5 * (4.0 * c[3] * (1.0 - c[3]))).clamp(0.0, 1.0) } else { c[3] };
                let [b, g, r] = [2, 1, 0].map(|i| c[i] * tone + add);
                let was = [p[0], p[1], p[2]].map(f32::from);
                *p = [(was[0] + (b - was[0]) * a) as u8, (was[1] + (g - was[1]) * a) as u8, (was[2] + (r - was[2]) * a) as u8, 255];
            }
        }
    }
}

/// Paint through a hole cut in film: hard at `path`'s edge, and as much of it anywhere inside as `of` says, in grains where that's thin.
fn sprayed(s: &mut Stage, path: &Path, m: &Map, of: impl Fn(f32, f32) -> (Rgb, f32)) {
    let k = s.k;
    s.each(path, m, How::Over, |x, y| {
        let (c, a) = of(x, y);
        let a = a.clamp(0.0, 1.0);
        let grain = speck((x * k) as i32 as usize, (y * k) as i32 as usize);
        (c, if a < 0.98 { (a + (grain - 0.5) * 0.55 * (4.0 * a * (1.0 - a))).clamp(0.0, 1.0) } else { 1.0 })
    });
}

/// Solid things built up out of balls, for the airbrush to go round: which way what's in front faces, and what it's part of.
struct Solid {
    x: f32,
    y: f32,
    k: f32,
    w: usize,
    h: usize,
    /// How near, the way it faces, how much of the pixel it covers, and which part it is.
    at: Vec<(f32, [f32; 2], f32, u8)>,
}

/// A place on one: which way it faces (right, down, towards us) and what part it is.
struct Facing {
    n: [f32; 3],
    part: u8,
    x: f32,
    y: f32,
}

impl Solid {
    fn new([x, y, right, low]: [f32; 4], k: f32) -> Solid {
        let (w, h) = (((right - x) * k).ceil().max(1.0) as usize, ((low - y) * k).ceil().max(1.0) as usize);
        Solid { x, y, k, w, h, at: vec![(f32::MIN, [0.0; 2], 0.0, 0); w * h] }
    }

    fn ball(&mut self, (cx, cy): P, r: f32, z: f32, part: u8) {
        let (cx, cy, r, z) = ((cx - self.x) * self.k, (cy - self.y) * self.k, (r * self.k).max(0.3), z * self.k);
        let (x0, x1) = ((cx - r - 1.0).max(0.0) as usize, ((cx + r + 2.0).max(0.0) as usize).min(self.w));
        let (y0, y1) = ((cy - r - 1.0).max(0.0) as usize, ((cy + r + 2.0).max(0.0) as usize).min(self.h));
        for py in y0..y1 {
            for px in x0..x1 {
                let (dx, dy) = (px as f32 + 0.5 - cx, py as f32 + 0.5 - cy);
                let far = dx.hypot(dy);
                let cover = (r - far + 0.5).clamp(0.0, 1.0);
                if cover <= 0.0 {
                    continue;
                }
                let up = z + (r * r - far * far).max(0.0).sqrt();
                let was = &mut self.at[py * self.w + px];
                let most = was.2.max(cover);
                if up > was.0 && (cover > 0.5 || was.2 < 0.5) {
                    *was = (up, [dx / r, dy / r], most, part);
                }
                was.2 = most;
            }
        }
    }

    /// Balls all along a line that bends through `points`, each a place, how thick it is there and how near.
    fn limb(&mut self, points: &[(f32, f32, f32, f32)], part: u8) {
        for i in 0..points.len().saturating_sub(1) {
            let (a, b) = (points[i], points[i + 1]);
            let (before, after) = (points[i.saturating_sub(1)], points[(i + 2).min(points.len() - 1)]);
            let long = (b.0 - a.0).hypot(b.1 - a.1);
            let n = (long / (a.2.min(b.2) * 0.09).max(0.4)).ceil().clamp(1.0, 260.0) as usize;
            for j in 0..=n {
                let k = j as f32 / n as f32;
                let (k2, k3) = (k * k, k * k * k);
                let of = |p0: f32, p1: f32, p2: f32, p3: f32| 0.5 * (2.0 * p1 + (p2 - p0) * k + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * k2 + (3.0 * p1 - p0 - 3.0 * p2 + p3) * k3);
                self.ball((of(before.0, a.0, b.0, after.0), of(before.1, a.1, b.1, after.1)), lerp(a.2, b.2, k), lerp(a.3, b.3, k), part);
            }
        }
    }

    fn onto(&self, s: &mut Stage, of: impl Fn(&Facing) -> [f32; 3]) {
        let (w, h) = (s.w, s.h);
        let (ox, oy) = ((self.x * self.k).round() as i32, (self.y * self.k).round() as i32);
        let px = s.pixels_mut().as_chunks_mut::<4>().0;
        for j in 0..self.h {
            for i in 0..self.w {
                let (_, [nx, ny], cover, part) = self.at[j * self.w + i];
                let (x, y) = (i as i32 + ox, j as i32 + oy);
                if cover <= 0.0 || x < 0 || y < 0 || x as usize >= w || y as usize >= h {
                    continue;
                }
                let nz = (1.0 - nx * nx - ny * ny).max(0.0).sqrt();
                let c = of(&Facing { n: [nx, ny, nz], part, x: self.x + i as f32 / self.k, y: self.y + j as f32 / self.k });
                let tone = 1.0 + (speck(x as usize, y as usize) - 0.5) * 0.08;
                let p = &mut px[y as usize * w + x as usize];
                *p = [0, 1, 2, 3].map(|i| if i == 3 { 255 } else { (f32::from(p[i]) + (c[2 - i] * tone - f32::from(p[i])) * cover + 0.5).clamp(0.0, 255.0) as u8 });
            }
        }
    }
}

/// How something's lit on her vans: cold from above and the right, where the bolt comes from, and by the fire from under it. `c` is its own color.
fn lit_by(n: [f32; 3], c: Rgb, shine: f32) -> [f32; 3] {
    let c = rgb(c);
    let sky = (n[0] * 0.46 - n[1] * 0.68 + n[2] * 0.57).max(0.0);
    let fire = (n[1] * 0.80 + n[2] * 0.16 - n[0] * 0.25).max(0.0);
    let hard = (n[0] * 0.27 - n[1] * 0.43 + n[2] * 0.86).max(0.0).powi(26) * shine;
    let edge = (1.0 - n[2]).powi(3);
    std::array::from_fn(|i| {
        let cold = [0.80, 0.92, 1.12][i];
        let warm = [1.30, 0.50, 0.10][i];
        c[i] * (0.055 * [1.2, 0.8, 2.2][i] + sky * cold * 0.98) + (c[i] * 0.65 + 60.0) * fire * warm + 255.0 * hard + edge * fire * [150.0, 60.0, 6.0][i]
    })
}

// --- What she paints ------------------------------------------------------------------------------------------------------------------------

/// The sky, down to the horizon: night, and what's burning lighting the clouds from under them.
fn sky(s: &mut Stage, [x0, y0, x1]: [f32; 3], y1: f32, who: u32, small: bool) {
    const HIGH: &[(f32, Rgb)] = &[(0.0, HORIZON), (0.014, YELLOW), (0.05, ORANGE), (0.13, FIRE), (0.28, [126, 14, 32]), (0.48, [66, 14, 80]), (0.74, [26, 10, 54]), (1.0, NIGHT)];
    let (sx, sy) = (chance(who, 41) * 900.0, chance(who, 42) * 700.0);
    let thick = |x: f32, y: f32| {
        // Flatter and closer together the nearer the horizon they are.
        let up = (LEVEL + 24.0 - y).max(4.0);
        let (u, v) = (320.0 + sx + (x - 320.0) * (1.0 + 90.0 / (up + 30.0)), 210.0 * (up + 16.0).ln() + sy);
        let (wx, wy) = (fog(u, v, 420.0, 420.0) - 0.5, fog(u + 211.0, v + 97.0, 380.0, 380.0) - 0.5);
        let puff = 1.0 - (fog(u + wx * 60.0, v + wy * 60.0, 210.0, 170.0) * 2.0 - 1.0).abs();
        fog(u + wx * 110.0, v + wy * 80.0, 560.0, 330.0) * 0.74 + puff * 0.26
    };
    wash::<2, _>(s, [x0, y0, x1, y1], |x, y| {
        let high = ((LEVEL - y) / LEVEL).clamp(0.0, 1.0);
        let base = rgb(along(HIGH, high));
        if small {
            return (base, 1.0);
        }
        let n = thick(x, y);
        let there = step(n, 0.46, 0.60) * step(high, 0.02, 0.10);
        // Which way it's thinner says which way that part of it faces.
        let (down, side) = (n - thick(x, y + 7.0), n - thick(x + 8.0, y - 5.0));
        // Right down at the horizon there's fire all round it.
        let under = (down * 13.0 + 0.06).clamp(0.0, 1.0).max(0.62 * (1.0 - high * 3.6).clamp(0.0, 1.0));
        let over = (side * 10.0 - down * 5.0).clamp(0.0, 1.0);
        let glow = rgb(along(&[(0.0, YELLOW), (0.12, ORANGE), (0.30, [226, 46, 18]), (0.56, [164, 28, 66]), (1.0, [92, 32, 128])], high));
        let body = blend(rgb([34, 8, 34]), rgb([18, 8, 42]), high);
        let mut c = blend(body, glow, under * (1.0 - high * 0.35));
        c = blend(c, rgb([136, 128, 226]), over * 0.60 * step(high, 0.15, 0.55));
        (blend(base, c, there * 0.96), 1.0)
    });
    // Stars, where there's sky for them.
    for i in 0..if small { 0 } else { ((x1 - x0) / 7.0) as u32 } {
        let (x, y) = (x0 + chance(who ^ i, 51) * (x1 - x0), chance(who ^ i, 52).powf(1.6) * 130.0);
        if (y0..y1).contains(&y) && thick(x, y) < 0.47 {
            let r = 0.35 + 0.75 * chance(who ^ i, 53).powi(4);
            s.fill(&Path::circle((x, y), r), &Map::ID, faint([226, 226, 255], 0.35 + 0.65 * chance(who ^ i, 54)));
        }
    }
}

/// And banks of it cut out of film: hard along the bottom, where the fire gets at them, and sprayed away upward. The furthest off first. None goes
/// past `end`.
fn banks(s: &mut Stage, [x0, x1, end]: [f32; 3], which: std::ops::Range<usize>, who: u32, small: bool) {
    const ALL: [(f32, f32, f32); 5] = [(278.0, 13.0, 26.0), (256.0, 21.0, 40.0), (222.0, 33.0, 60.0), (176.0, 46.0, 84.0), (96.0, 60.0, 100.0)];
    if small {
        return;
    }
    for i in which {
        let (y, big, deep) = ALL[i % ALL.len()];
        let who = who.wrapping_mul(31) ^ (i as u32 * 7 + 900);
        let mut x = x0 - 60.0 + chance(who, 1) * 160.0;
        while x < x1 {
            let wide = (big * (5.0 + 7.0 * chance(who, (x * 3.0) as i32 as u32))).min(end - x);
            if wide < big * 3.0 {
                break;
            }
            bank(s, x, wide, y + (chance(who, (x as i32 + 5) as u32) - 0.5) * big * 0.8, big, deep, who ^ x as i32 as u32);
            x += wide + big * (1.0 + 9.0 * chance(who, (x as i32 + 9) as u32));
        }
    }
}

/// One bank: puffs along a line, `big` the biggest, lit from underneath.
fn bank(s: &mut Stage, x0: f32, wide: f32, y: f32, big: f32, deep: f32, who: u32) {
    let k = s.k;
    let n = (wide * k).ceil().max(2.0) as usize;
    let mut low = vec![f32::MIN; n];
    let puffs = (wide / big * 2.2) as u32 + 3;
    for i in 0..puffs {
        let at = (i as f32 + chance(who, i) * 0.7) / puffs as f32;
        let r = big * (0.30 + 0.70 * chance(who, i + 60)) * (0.25 + 0.75 * (at * PI).sin());
        let (cx, cy) = (x0 + big * 0.4 + at * (wide - big * 0.8), y - r * 0.55 - big * 0.25 * chance(who, i + 90));
        for (j, l) in low.iter_mut().enumerate() {
            let dx = x0 + j as f32 / k - cx;
            if dx.abs() < r {
                *l = l.max(cy + (r * r - dx * dx).sqrt());
            }
        }
    }
    // From where its first puff begins to where its last one ends.
    let begins = low.iter().position(|l| *l > f32::MIN).unwrap_or(0) as f32 / k + x0;
    let ends = low.iter().rposition(|l| *l > f32::MIN).unwrap_or(0) as f32 / k + x0;
    let high = ((LEVEL - y) / LEVEL).clamp(0.0, 1.0);
    let glow = along(&[(0.0, HORIZON), (0.12, YELLOW), (0.30, ORANGE), (0.5, [232, 62, 40]), (0.75, [178, 60, 120]), (1.0, [126, 96, 210])], high);
    let then = along(&[(0.0, ORANGE), (0.15, FIRE), (0.40, [120, 14, 44]), (0.75, [62, 20, 96]), (1.0, [36, 20, 86])], high);
    let path = Path::rect(x0, y - deep * 1.5 - big, wide, deep * 1.5 + big * 2.6);
    let at = |x: f32| low.get(((x - x0) * k).max(0.0) as usize).copied().unwrap_or(f32::MIN);
    sprayed(s, &path, &Map::ID, |x, y| {
        let l = at(x);
        let up = l - y;
        if up <= -0.5 || l == f32::MIN {
            return (then, 0.0);
        }
        // Its own ends go off too, as it's only so wide.
        let ends = smooth((x - begins).min(ends - x) / (big * 2.0));
        let k = up / deep;
        let c = if k < 0.09 { mix(glow, lit(glow, 0.35), 1.0 - k / 0.09) } else { mix(glow, then, smooth((k - 0.09) / 0.42)) };
        (c, (1.0 - k.max(0.0)).max(0.0).powf(1.25) * 0.94 * ends * (up + 0.5).min(1.0))
    });
}

/// What's under it: burnt ground, going away from us in slabs, and still running in the cracks between.
fn ground(s: &mut Stage, [x0, x1]: [f32; 2], [y0, y1]: [f32; 2], who: u32) {
    if y0 < LEVEL + 1.0 {
        let far: &[(f32, Rgb)] = &[(0.0, [255, 214, 96]), (0.014, [246, 96, 14]), (0.07, [150, 24, 12]), (0.24, [66, 9, 26]), (0.6, [30, 8, 34]), (1.0, [15, 6, 28])];
        wash::<3, _>(s, [x0, LEVEL, x1, 480.0], |x, y| (rgb(along(far, (y - LEVEL) / 172.0)).map(|v| v * (0.82 + 0.36 * fog(x + (x - 320.0) * 40.0 / (y - LEVEL + 9.0), (y - LEVEL).ln_1p() * 90.0, 300.0, 200.0))), 1.0));
    }
    let slab = |i: i32, j: i32| (i as f32 + 0.5 + (chance(who ^ i as u32, j as u32) - 0.5) * 0.86, j as f32 + 0.5 + (chance(who ^ j as u32, (i + 7000) as u32) - 0.5) * 0.86);
    // The nine slabs round a place, and the cracks round each: which way each faces, and how far off it is. Kept, as they're the same all round there.
    struct Slabs {
        at: (i32, i32),
        all: [P; 9],
        cracks: [[[f32; 3]; 9]; 9],
    }
    let slabs = |at: (i32, i32)| {
        let all: [P; 9] = std::array::from_fn(|n| slab(at.0 + n as i32 % 3 - 1, at.1 + n as i32 / 3 - 1));
        let cracks = all.map(|mine| {
            all.map(|q| {
                let (dx, dy) = (q.0 - mine.0, q.1 - mine.1);
                let l = dx.hypot(dy);
                if l > 1e-3 { [dx / l, dy / l, ((q.0 + mine.0) * dx + (q.1 + mine.1) * dy) * 0.5 / l] } else { [0.0, 0.0, f32::MAX] }
            })
        });
        Slabs { at, all, cracks }
    };
    let kept = std::cell::RefCell::new([slabs((0, 0)), slabs((0, 0))]);
    // How hot it is at a place, how much it glows, and which slab that's on.
    let at = |n: usize, x: f32, down: f32| {
        let z = 560.0 / (down + 6.5);
        let (u, v) = ((x - 320.0) * z / 720.0 + 60.0, z * 1.55);
        let cell = (u.floor() as i32, v.floor() as i32);
        let mut kept = kept.borrow_mut();
        let here = &mut kept[n];
        if here.at != cell {
            *here = slabs(cell);
        }
        // The slab it's on is the one whose middle's nearest; the crack's where another's as near.
        let mut near = (f32::MAX, 0);
        for (n, q) in here.all.iter().enumerate() {
            let d = (q.0 - u) * (q.0 - u) + (q.1 - v) * (q.1 - v);
            if d < near.0 {
                near = (d, n);
            }
        }
        let mine = here.all[near.1];
        let (mut edge, mut way) = (f32::MAX, (0.0, 0.0));
        for [dx, dy, far] in here.cracks[near.1] {
            let d = far - u * dx - v * dy;
            if d < edge {
                (edge, way) = (d, (dx, dy));
            }
        }
        // As wide as it'd be from here: how far over the ground a pixel goes.
        let px = edge / (z / 720.0 * way.0.abs() + z * 1.55 * z / 560.0 * way.1.abs()).max(1e-4);
        let near = (down / 172.0).clamp(0.0, 1.0);
        let hot = 1.0 - (px / (0.7 + 2.2 * near)).clamp(0.0, 1.0);
        let glow = (1.0 - (px / (4.0 + 17.0 * near)).clamp(0.0, 1.0)).powi(2);
        (hot, glow, chance(who ^ (mine.0 * 91.0) as i32 as u32, (mine.1 * 77.0) as i32 as u32))
    };
    let from = y0.max(LEVEL + 7.0);
    s.each(&Path::rect(x0, from, x1 - x0, y1 - from), &Map::ID, How::Over, |x, y| {
        let down = y - LEVEL;
        let near = (down / 172.0).clamp(0.0, 1.0);
        let (a, b) = (at(0, x - 0.25, down - 0.25), at(1, x + 0.25, down + 0.25));
        let (hot, glow, own) = ((a.0 + b.0) * 0.5, (a.1 + b.1) * 0.5, (a.2 + b.2) * 0.5);
        // The slabs aren't level: each has the fire on it a little differently.
        let rock = mix([24, 7, 26], [98, 24, 38], own * (1.0 - near * 0.62));
        let c = mix(rock, [206, 40, 10], glow * 0.72);
        let c = mix(c, mix([255, 206, 104], [255, 176, 48], near), hot);
        (c, step(down, 7.0, 60.0) * (0.30 + 0.70 * hot.max(glow)))
    });
}

/// The name, as she builds it: the channel's own, but the "p" runs down to a spike and the "1" up to one. A capital's 1 tall.
fn hers() -> Path {
    let mut p = Path::svg("M0 .24H.41A.38 .38 0 0 1 .41 1H.30C.29 1.14 .20 1.46 .045 1.747C.01 1.50 0 1.30 0 1.10Z");
    p.runs.extend(logo().drop.runs.iter().map(|run| run.iter().rev().copied().collect()));
    let one = Path::svg("M1.72 .37V.25L1.93 0C2.04 -.13 2.14 -.40 2.185 -.747C2.215 -.42 2.22 -.16 2.22 0V1H1.92V.37Z");
    p.and(logo().letters[1].clone()).and(one)
}

/// Steel down to a hard line, and what steel is when it's melted under it: how far down its own letter a place is, and which way it faces.
fn steel_and_fire(v: f32, n: [f32; 3], deep: f32) -> Rgb {
    const FACE: [(f32, Rgb); 13] = [
        (0.0, [18, 26, 66]),
        (0.14, [38, 62, 124]),
        (0.30, [96, 136, 190]),
        (0.43, [186, 212, 238]),
        (0.515, [244, 250, 255]),
        (0.535, [255, 255, 255]),
        (0.545, [22, 8, 20]),
        (0.60, [70, 12, 12]),
        (0.70, [168, 34, 8]),
        (0.82, [255, 106, 16]),
        (0.93, [255, 186, 62]),
        (1.0, [255, 238, 160]),
        (1.75, [255, 248, 214]),
    ];
    let c = along(&FACE, v);
    if deep >= 0.985 {
        return c;
    }
    // Its bevel: what faces up has the sky in it, white at the shoulder; what faces down, the fire.
    let up = -n[1] * 0.80 + n[0] * 0.10 - 0.28;
    let edge = if v < 0.54 {
        along(&[(0.0, [10, 10, 34]), (0.28, [30, 38, 86]), (0.5, [110, 146, 200]), (0.72, [226, 240, 255]), (1.0, [255, 255, 255])], up * 0.5 + 0.62)
    } else {
        along(&[(0.0, [255, 244, 190]), (0.22, [255, 190, 60]), (0.45, [220, 70, 10]), (0.62, [96, 12, 10]), (0.8, [150, 30, 14]), (1.0, [255, 150, 60])], up * 0.5 + 0.62)
    };
    mix(edge, c, smooth(deep * 3.0 - 2.0))
}

/// The line in the steel isn't quite straight: there are hills on it.
fn hills(u: f32) -> f32 {
    0.030 * (u * 5.1 + 0.6).sin() + 0.016 * (u * 13.0).sin() + 0.011 * (u * 29.0 + 1.0).sin()
}

/// The dark that's sprayed in behind a name, which is what makes it stand off.
fn shaded(s: &mut Stage, path: &Path, (x, y): P, cap: f32) {
    let path = path.moved(&put(x, y, cap, 0.0));
    let mut shade = Stage::new(s.w / 4, s.h / 4);
    shade.ground([0, 0, 0]);
    shade.glow.fill(&path, &Map::shift(3.0, 4.0), [2.0; 3]);
    shade.glow.blur(13.0);
    shade.develop();
    let (w, h, sw, sh) = (s.w, s.h, shade.w, shade.h);
    let soft: Vec<f32> = shade.pixels().as_chunks::<4>().0.iter().map(|p| f32::from(p[1]) / 255.0).collect();
    // No further off than it goes.
    let [l, t, r, b] = path.bounds();
    let across = (((l - 48.0) * s.k).max(0.0) as usize).min(w)..(((r + 52.0) * s.k).max(0.0) as usize).min(w);
    let down = (((t - 48.0) * s.k).max(0.0) as usize).min(h)..(((b + 52.0) * s.k).max(0.0) as usize).min(h);
    let px = s.pixels_mut().as_chunks_mut::<4>().0;
    for y in down {
        let v = (y as f32 * sh as f32 / h as f32 - 0.375).clamp(0.0, sh as f32 - 1.001);
        let (iy, fy) = (v as usize, v.fract());
        for x in across.clone() {
            let u = (x as f32 * sw as f32 / w as f32 - 0.375).clamp(0.0, sw as f32 - 1.001);
            let (ix, fx) = (u as usize, u.fract());
            let at = |i: usize, j: usize| soft[(iy + j).min(sh - 1) * sw + (ix + i).min(sw - 1)];
            let k = lerp(lerp(at(0, 0), at(1, 0), fx), lerp(at(0, 1), at(1, 1), fx), fy) * 0.9;
            if k > 0.01 {
                for (v, dark) in px[y * w + x].iter_mut().zip([18.0f32, 3.0, 8.0]) {
                    *v = lerp(f32::from(*v), dark.min(f32::from(*v)), k) as u8;
                }
            }
        }
    }
}

/// The name on the wall of the van: steel, and what steel is melted.
fn name(s: &mut Stage, relief: &Relief, (x, y): P, cap: f32) {
    let eye = Eye::new([0.0, 0.0, -4000.0], [0.0, 0.0, 0.0], 0.0, 4000.0, (0.0, 0.0));
    let side = Finish::candy(NIGHT);
    s.stand(relief, &eye, ([x, y, 0.0], [0.0; 3], cap), 0.0, &side, |p| steel_and_fire(p.v + hills(p.u), p.n, p.deep));
}

/// A feather that's a blade: from its quill to its point, ground on both sides of its spine, one of them to the light. `under` is how much of the
/// fire it gets, `pale` how much of it's still a feather.
fn blade(s: &mut Stage, from: P, to: P, wide: f32, side: f32, under: f32, pale: f32) {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let long = dx.hypot(dy).max(1e-3);
    let (ax, ay) = (dx / long, dy / long);
    let (nx, ny) = (-ay * side, ax * side);
    // Bent back a little towards its point, as a scythe is.
    let bend = |k: f32| 0.34 * k * k;
    let at = |k: f32, c: f32| (from.0 + dx * k + nx * (c + bend(k)) * wide, from.1 + dy * k + ny * (c + bend(k)) * wide);
    let mut run: Vec<P> = (0..=14).map(|i| i as f32 / 14.0).map(|k| at(k, -0.40 * (1.0 - k.powi(5)) * (0.75 + 0.25 * smooth(k * 4.0)))).collect();
    run.extend((0..14).rev().map(|i| i as f32 / 14.0).map(|k| at(k, 0.60 * (1.0 - k.powi(3)) * (0.65 + 0.35 * smooth(k * 3.0)))));
    let (fx, fy) = from;
    // What's under it is in its shade.
    s.fill(&Path::of(run.clone()), &Map::shift(nx * wide * 0.36, ny * wide * 0.36 + 1.5), faint([8, 5, 24], 0.5));
    sprayed(s, &Path::of(run), &Map::ID, |x, y| {
        let (x, y) = (x - fx, y - fy);
        let k = (x * ax + y * ay) / long;
        let c = (x * nx + y * ny) / wide - bend(k.clamp(0.0, 1.0));
        let c3 = if c < 0.0 {
            // To the light: white at its edge, blue at its spine.
            along(&[(0.0, [255, 255, 255]), (0.22, [232, 242, 255]), (0.55, [150, 180, 228]), (1.0, [92, 116, 184])], (c + 0.42) / 0.42)
        } else {
            mix(along(&[(0.0, [20, 18, 62]), (0.35, [44, 44, 104]), (0.75, [84, 88, 156]), (1.0, [150, 160, 214])], c / 0.6), [255, 116, 34], (under * (0.3 + 0.7 * k) * (0.3 + c * 1.6)).clamp(0.0, 0.95))
        };
        let c3 = mix(c3, [240, 244, 255], pale * if c < 0.0 { 0.45 } else { 0.30 });
        (mix(c3, [22, 16, 62], ((0.34 - k) * 2.2).clamp(0.0, 0.85)), 1.0)
    });
}

/// The goose, from below, coming over: its chest at `at`.
fn goose_wing(s: &mut Stage, (cx, cy): P, side: f32) {
    {
        let p = |x: f32, y: f32| (cx + side * x, cy + y);
        // Along the arm, out from the shoulder: 0 there, 1 at the wrist, and past it the hand.
        let arm = |j: f32| p(lerp(26.0, 158.0, j), -12.0 - 92.0 * (j * 1.45).min(FRAC_PI_2).sin() + 10.0 * (j - 1.0).max(0.0));
        // The nine, the inside ones first, so that the furthest out's on top.
        for i in (0..9).rev() {
            let k = i as f32 / 8.0;
            let a = lerp(-0.56, 1.72, k.powf(0.80));
            let long = lerp(118.0, 104.0, k) + 30.0 * (k * PI).sin();
            let root = arm(lerp(1.06, 0.18, (k - 0.25).max(0.0) / 0.75));
            blade(s, root, (root.0 + side * a.cos() * long, root.1 + a.sin() * long), 21.0, side, 0.45 + 0.55 * k, 0.0);
        }
        for (rows, long, wide, pale, from) in [(10, 62.0, 18.0, 0.8, -0.52f32), (11, 36.0, 15.0, 1.0, -0.44)] {
            for i in (0..rows).rev() {
                let k = i as f32 / (rows - 1) as f32;
                let a = lerp(from, 1.66, k.powf(0.72));
                let root = arm(lerp(1.10, 0.06, k));
                blade(s, (root.0, root.1 - 3.0), (root.0 + side * a.cos() * long, root.1 + a.sin() * long), wide, side, 0.30 + 0.35 * k, pale);
            }
        }
        let mut bone = Solid::new([cx - 220.0, cy - 140.0, cx + 220.0, cy + 60.0], s.k);
        let q = |j: f32, r: f32| { let p = arm(j); (p.0, p.1 - 1.0, r, 0.0) };
        bone.limb(&[q(-0.1, 17.0), q(0.25, 11.0), q(0.6, 8.0), q(0.95, 6.5), q(1.14, 2.6)], 0);
        bone.onto(s, |f| lit_by(f.n, [236, 240, 250], 0.5));
    }
}

/// And all of it that isn't wings.
fn goose(s: &mut Stage, (cx, cy): P) {
    let k = 1.18;
    let (hx, hy) = (cx - 8.0, cy - 104.0);
    let h = |x: f32, y: f32, r: f32, z: f32| (hx + x * k, hy + y * k, r * k, z);
    let mut body = Solid::new([cx - 120.0, cy - 176.0, cx + 150.0, cy + 130.0], s.k);
    // Its chest, and the neck out of it, bent back to strike.
    body.limb(&[(cx, cy + 92.0, 30.0, -10.0), (cx, cy + 46.0, 50.0, 0.0), (cx, cy + 4.0, 46.0, 6.0), (cx - 3.0, cy - 24.0, 31.0, 14.0)], 0);
    body.limb(&[(cx - 3.0, cy - 14.0, 31.0, 12.0), (cx - 20.0, cy - 50.0, 19.0, 20.0), (cx - 26.0, cy - 82.0, 15.0, 24.0), h(-2.0, -12.0, 12.5, 28.0), h(16.0, -20.0, 14.0, 30.0)], 0);
    body.limb(&[h(14.0, -21.0, 15.5, 31.0), h(25.0, -19.0, 13.5, 31.0), h(33.0, -16.0, 9.5, 30.0)], 0);
    // Its bill, open.
    body.limb(&[h(35.0, -22.0, 9.0, 30.0), h(50.0, -24.0, 6.4, 30.0), h(66.0, -22.0, 3.4, 30.0)], 1);
    body.limb(&[h(33.0, -8.0, 6.4, 28.0), h(46.0, 0.0, 4.6, 28.0), h(58.0, 5.0, 2.6, 28.0)], 1);
    body.onto(s, |f| lit_by(f.n, if f.part == 1 { [255, 138, 22] } else { [238, 242, 252] }, if f.part == 1 { 0.9 } else { 0.45 }));
    // Down its throat; and its eye, which is an ember.
    let q = |x: f32, y: f32| (hx + x * k, hy + y * k);
    let throat = q(32.0, -12.0);
    s.fill(&Path::of(vec![q(31.0, -15.0), q(63.0, -18.5), q(55.0, 0.5), q(35.0, -9.0)]), &Map::ID, Paint::Round(throat, 34.0, &[(0.0, [30, 2, 18]), (0.6, [110, 8, 20]), (1.0, [206, 40, 30])]));
    s.fill(&Path::of(vec![q(33.0, -10.5), q(48.0, -14.0), q(55.0, -10.5), q(47.0, -6.0)]), &Map::ID, [236, 88, 100]);
    // The teeth along its bill, which a goose has.
    for i in 0..5 {
        let (x, y) = (38.0 + i as f32 * 5.0, -16.6 - i as f32 * 0.5);
        s.fill(&Path::of(vec![q(x - 1.7, y), q(x + 1.7, y - 0.2), q(x, y + 3.4)]), &Map::ID, [255, 240, 206]);
    }
    let eye = q(24.0, -24.0);
    s.glow.spot(eye, 22.0, light(ORANGE, 0.55));
    s.fill(&Path::ellipse(eye, 7.0, 6.2), &Map::ID, [34, 6, 14]);
    s.fill(&Path::ellipse(eye, 5.2, 4.8), &Map::ID, Paint::Round((eye.0 + 1.0, eye.1 + 1.0), 6.0, &[(0.0, HORIZON), (0.4, YELLOW), (0.75, ORANGE), (1.0, FIRE)]));
    s.fill(&Path::ellipse((eye.0 + 1.2, eye.1), 1.3, 3.0), &Map::ID, [30, 4, 10]);
    s.fill(&Path::of(vec![q(12.0, -34.0), q(33.0, -26.0), q(31.0, -29.5), q(17.0, -37.0)]), &Map::ID, faint([24, 16, 56], 0.9));
    s.develop();
}

/// The van's own paint, with metal in it: over a box, `c` at its best and going down to the dark along the bottom.
fn coat(s: &mut Stage, [x0, y0, x1, y1]: [f32; 4], c: Rgb) {
    wash::<3, _>(s, [x0, y0, x1, y1], |x, y| {
        let k = y / 480.0;
        let base = along(&[(0.0, lit(c, 0.10)), (0.10, lit(c, 0.24)), (0.34, c), (0.62, lit(c, -0.35)), (0.645, lit(c, 0.10)), (0.72, lit(c, -0.30)), (1.0, lit(c, -0.72))], k);
        (rgb(base).map(|v| v * (0.94 + 0.12 * fog(x, y, 900.0, 240.0))), 1.0)
    });
    let (w, k) = (s.w, s.k);
    let (a, b) = (((x0 * k) as usize).min(w), ((x1 * k) as usize).min(w));
    let px = s.pixels_mut().as_chunks_mut::<4>().0;
    for (y, row) in px.chunks_exact_mut(w).enumerate().take((y1 * k) as usize).skip((y0 * k) as usize) {
        for (x, p) in row.iter_mut().enumerate().take(b).skip(a) {
            // Flakes: most lie flat, and now and then one's turned to the light.
            let n = speck(x + 7, y + 3);
            if n > 0.90 {
                let k = ((n - 0.90) * 10.0).powi(5) * 0.75 + 0.05;
                let c = [c[2], c[1], c[0]];
                (0..3).for_each(|i| p[i] = (f32::from(p[i]) + (f32::from(c[i]) * 1.3 + 90.0 - f32::from(p[i])) * k).clamp(0.0, 255.0) as u8);
            }
        }
    }
}

/// How much of the painting there is on the door at a place: it goes off to nothing before the door's edges do, in specks.
fn masked(x: f32, y: f32, wide: f32) -> f32 {
    let rough = (fog(x, y, 200.0, 200.0) - 0.5) * 26.0;
    let left = (x - 12.0 + rough) / 44.0;
    let right = (wide - 8.0 - x + rough) / 44.0;
    let top = (y + 6.0 + rough * 0.5) / 26.0;
    let low = (474.0 - y + rough) / 52.0;
    smooth(left.min(right).min(top).min(low))
}

/// A line of her mint, and a thinner one beside it, along `points`; `flip` says which side the thin one's on.
fn pinstripe(s: &mut Stage, points: &[P], flip: f32, much: f32) {
    let n = points.len();
    let beside: Vec<P> = (0..n)
        .map(|i| {
            let (a, b) = (points[i.saturating_sub(1)], points[(i + 1).min(n - 1)]);
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let l = dx.hypot(dy).max(1e-4);
            (points[i].0 - dy / l * 5.0 * flip, points[i].1 + dx / l * 5.0 * flip)
        })
        .collect();
    for (at, wide, c) in [(points, 2.0f32, MINT), (&beside[..], 1.0, lit(MINT, -0.12))] {
        // A brush that's lifted at both ends.
        let line = Path::ribbon(at, |k| wide * (k.min(1.0 - k) * 14.0).clamp(0.16, 1.0));
        s.fill(&line, &Map::shift(0.8, 1.2), faint([4, 2, 10], 0.45 * much));
        s.fill(&line, &Map::ID, faint(c, much));
    }
}

/// A curl, as a striper ends a line with: from `at`, going `way` (radians), `big`, curling to `side`.
fn curl(at: P, way: f32, big: f32, side: f32) -> Vec<P> {
    let (mut x, mut y) = at;
    (0..=26)
        .map(|i| {
            let k = i as f32 / 26.0;
            let a = way + side * (k * k * 4.9);
            let p = (x, y);
            let l = big / 26.0 * (1.0 - k * 0.62);
            (x, y) = (x + a.cos() * l, y + a.sin() * l);
            p
        })
        .collect()
}

/// A brushed teardrop, from its round end `at`.
fn teardrop(at: P, way: f32, long: f32, wide: f32) -> Path {
    let (sin, cos) = way.sin_cos();
    Path::ribbon(&(0..=12).map(|i| i as f32 / 12.0).map(|k| (at.0 + cos * k * long - sin * k * k * long * 0.16, at.1 + sin * k * long + cos * k * k * long * 0.16)).collect::<Vec<_>>(), |k| wide * (1.0 - k).powf(0.8) * (k * 9.0).min(1.0).sqrt() + 0.5)
}

/// Her stripes along the bottom of a door, and what they end in.
fn striping(s: &mut Stage, from: f32, to: f32, y: f32) {
    pinstripe(s, &(0..=40).map(|i| lerp(from, to, i as f32 / 40.0)).map(|x| (x, y)).collect::<Vec<_>>(), 1.0, 1.0);
    scroll(s, (from + 6.0, y), PI, 1.0);
}

/// The door's edges, and the crease that's pressed along all of the van.
fn edges(s: &mut Stage, wide: f32, c: Rgb) {
    let line = |s: &mut Stage, x: f32, y: f32, w: f32, h: f32, c: Rgb, much: f32| s.fill(&Path::rect(x, y, w, h), &Map::ID, faint(c, much));
    line(s, 0.0, 361.0, wide, 1.6, [255, 236, 226], 0.30);
    line(s, 0.0, 363.0, wide, 2.6, [0, 0, 6], 0.42);
    line(s, 0.0, 365.6, wide, 3.0, [0, 0, 6], 0.18);
    for (x, way) in [(0.0f32, 1.0f32), (wide, -1.0)] {
        let at = |a: f32, w: f32| if way > 0.0 { x + a } else { x - a - w };
        // Rubber, then where the metal's folded over.
        s.fill(&Path::rect(at(0.0, 6.0), 0.0, 6.0, 480.0), &Map::ID, Paint::Along((x, 0.0), (x + 6.0 * way, 0.0), &[(0.0, [3, 3, 6]), (0.35, [46, 44, 54]), (0.6, [12, 11, 16]), (1.0, [0, 0, 2])]));
        s.fill(&Path::rect(at(6.0, 5.0), 0.0, 5.0, 480.0), &Map::ID, Paint::Along((x + 6.0 * way, 0.0), (x + 11.0 * way, 0.0), &[(0.0, lit(c, 0.10)), (0.35, lit(c, 0.78)), (0.6, lit(c, 0.40)), (1.0, lit(c, -0.1))]));
        s.fill(&Path::rect(at(11.0, 2.0), 0.0, 2.0, 480.0), &Map::ID, faint([0, 0, 4], 0.34));
    }
}

/// How the seven go on a painting: where on the name each touch of white is, in capitals.
const TOUCHES: [(P, f32); 7] = [((0.86, 0.0), 1.0), ((0.004, 0.245), 0.7), ((2.185, -0.735), 1.1), ((1.645, 0.004), 0.62), ((0.05, 1.735), 0.8), ((2.215, 0.995), 0.55), ((0.46, 0.365), 0.6)];

/// A touch of white, `r` to the ends of its points: what every bright place on a van has.
fn touch(s: &mut Stage, at: P, r: f32, k: f32) {
    if r * s.k < 0.8 || k <= 0.01 {
        return;
    }
    let white = |k: f32| [255u8, 252, 244].map(|v| (f32::from(v) * k.clamp(0.0, 1.0)) as u8);
    s.fill(&Path::circle(at, r * 0.34), &Map::ID, Paint::Round(at, r * 0.34, &[(0.0, white(0.85 * k)), (0.35, white(0.34 * k)), (1.0, [0; 3])]).how(How::Add));
    for (turn, r) in [(0.0f32, r), (PI / 4.0, r * 0.42)] {
        s.fill(&Path::star(at, r, (r * 0.040).max(0.5), 4, turn), &Map::ID, Paint::Round(at, r, &[(0.0, white(k)), (0.3, white(0.8 * k)), (1.0, [0; 3])]).how(How::Add));
    }
}

/// Signed, and which van it is: `y` is its top, and it goes on some 17 units below that.
fn signature(s: &mut Stage, (right, y): P, number: u32) {
    let w = word(&SIGNED, &t::HARROWGATE_SIGNED.with(&[("n", &number)]), 0.02);
    let cap = 9.0;
    let m = Map::turn(-0.035).then(Map::shift(right - w.wide * cap, y));
    s.fill(&w.path().moved(&put(0.0, 0.0, cap, 0.0)), &m, HORIZON);
    s.fill(&Path::ribbon(&[(0.0, cap + 6.0), (w.wide * cap * 0.5, cap + 4.0), (w.wide * cap, cap + 4.5)], |k| 1.5 * (1.0 - k) + 0.3), &m, HORIZON);
}

// --- What's on a van ------------------------------------------------------------------------------------------------------------------------

/// A side of the van, or a part of one, as it's painted: the size it's shown at, and opaque.
struct Panel {
    w: usize,
    h: usize,
    px: Vec<[u8; 4]>,
}

impl Panel {
    /// What's been painted in `room`, `times` as big as it's to be shown.
    fn of(room: &Stage, times: usize) -> Panel {
        let from = room.pixels().as_chunks::<4>().0;
        if times <= 1 {
            return Panel { w: room.w, h: room.h, px: from.to_vec() };
        }
        let (w, h) = (room.w / times, room.h / times);
        let all = (times * times) as u32;
        let px = (0..w * h)
            .map(|i| {
                let (x, y) = (i % w * times, i / w * times);
                let mut sum = [0u32; 4];
                for row in from[y * room.w..].chunks(room.w).take(times) {
                    row[x..x + times].iter().for_each(|p| (0..4).for_each(|c| sum[c] += u32::from(p[c])));
                }
                sum.map(|v| ((v + all / 2) / all) as u8)
            })
            .collect();
        Panel { w, h, px }
    }

    /// It, its left edge at `x` (units) and `down` lower than it was painted, over the picture between `from` and `to`; smeared along by `smear`,
    /// as far as it goes while the shutter's open.
    fn onto(&self, s: &mut Stage, x: f32, down: f32, smear: f32, over: [f32; 2]) {
        laid(s, (self.w, self.h, &self.px), x, down, smear, over);
    }
}

/// The same, of what's still being painted: so many pixels across and down, and all of them.
fn laid(s: &mut Stage, (pw, ph, sheet): (usize, usize, &[[u8; 4]]), x: f32, down: f32, smear: f32, [from, to]: [f32; 2]) {
    let (w, h, k) = (s.w, s.h, s.k);
    let x = x * k;
    let (a, b) = ((from * k).max(x).max(0.0).ceil() as usize, ((to * k).max(0.0).ceil() as usize).min(w).min((x + pw as f32).max(0.0) as usize));
    if a >= b || pw < 2 || ph < 2 {
        return;
    }
    // How far into it the first of them is, and how far between two of its pixels.
    let into = a as f32 - x;
    let (i, fx) = (into as usize, ((into.fract()) * 16.0) as u16);
    let up = -down * k;
    let (j, fy) = (up.floor(), ((up - up.floor()) * 16.0) as u16);
    let n = b - a;
    let wide = ((smear * k) as usize).min(120);
    let px = s.pixels_mut().as_chunks_mut::<4>().0;
    for y in 0..h {
        let row = |d: i32| &sheet[((y as i32 + j as i32 + d).clamp(0, ph as i32 - 1)) as usize * pw..][..pw];
        let (top, low) = (row(0), row(1));
        let out = &mut px[y * w + a..][..n];
        if wide >= 2 {
            // A sum that goes along with it.
            let at = |i: i32| &top[i.clamp(0, pw as i32 - 1) as usize];
            let half = wide as i32 / 2;
            let mut sum = [0u32; 3];
            for d in -half..wide as i32 - half {
                (0..3).for_each(|c| sum[c] += u32::from(at(i as i32 + d)[c]));
            }
            let share = 65536 / wide as u32;
            for (n, p) in out.iter_mut().enumerate() {
                *p = [0, 1, 2, 3].map(|c| if c == 3 { 255 } else { ((sum[c] * share) >> 16) as u8 });
                let i = (i + n) as i32;
                let (gone, come) = (at(i - half), at(i + wide as i32 - half));
                (0..3).for_each(|c| sum[c] = sum[c] + u32::from(come[c]) - u32::from(gone[c]));
            }
            continue;
        }
        let last = pw - i;
        let (tl, ll) = (&top[i..], &low[i..]);
        if fx == 0 && fy == 0 {
            let n = n.min(last);
            out[..n].copy_from_slice(&tl[..n]);
            continue;
        }
        let four = [(16 - fx) * (16 - fy), fx * (16 - fy), (16 - fx) * fy, fx * fy];
        let n = n.min(last - 1);
        let (a, b, c, d) = (tl[..n].as_flattened(), tl[1..=n].as_flattened(), ll[..n].as_flattened(), ll[1..=n].as_flattened());
        for ((((o, a), b), c), d) in out[..n].as_flattened_mut().iter_mut().zip(a).zip(b).zip(c).zip(d) {
            *o = ((u16::from(*a) * four[0] + u16::from(*b) * four[1] + u16::from(*c) * four[2] + u16::from(*d) * four[3] + 128) >> 8) as u8;
        }
    }
}

impl Panel {
    /// The first `wide` units of what's in `room`, and nothing where `path` isn't.
    fn shaped(room: &Stage, times: usize, path: &Path, wide: f32) -> Panel {
        let mut there = Stage::new(room.w, room.h);
        there.ground([0, 0, 0]);
        // What's under it's dark too, further back.
        there.fill(&Path::of(vec![(60.0, 400.0), (wide + 20.0, 400.0), (wide + 20.0, 484.0), (96.0, 484.0)]), &Map::ID, [255; 3]);
        there.fill(path, &Map::ID, [255; 3]);
        let (all, much) = (Panel::of(room, times), Panel::of(&there, times));
        let w = ((wide * room.k / times.max(1) as f32).round() as usize).min(all.w);
        let px = (0..w * all.h)
            .map(|i| i / w.max(1) * all.w + i % w.max(1))
            .map(|i| {
                let a = much.px[i][1];
                let p = all.px[i].map(|v| (u32::from(v) * u32::from(a) / 255) as u8);
                [p[0], p[1], p[2], a]
            })
            .collect();
        Panel { w, h: all.h, px }
    }

    /// The same as `onto`, with what's behind it seen where there's nothing of it.
    fn through(&self, s: &mut Stage, x: f32, down: f32, smear: f32, wide: f32) {
        let end = (wide * s.k).round() as i32;
        let (w, h, k) = (s.w as i32, s.h, s.k);
        let x = (x * k).round() as i32;
        let wide = ((smear * k) as i32).clamp(1, 120);
        let half = wide / 2;
        let (a, b) = ((x - half).max(0), (x + end).min(w));
        let up = (-down * k).round() as i32;
        let none = [0u8; 4];
        let share = 65536 / wide as u32;
        let px = s.pixels_mut().as_chunks_mut::<4>().0;
        for y in 0..h as i32 {
            let j = (y + up).clamp(0, self.h as i32 - 1) as usize;
            let row = &self.px[j * self.w..][..self.w];
            // Past its back there's more of the van, as there's nothing before its nose.
            let at = |i: i32| if i < 0 { &none } else { &row[(i as usize).min(self.w - 1)] };
            let mut sum = [0u32; 4];
            for d in -half..wide - half {
                (0..4).for_each(|c| sum[c] += u32::from(at(a - x + d)[c]));
            }
            for px0 in a..b {
                let i = px0 - x;
                {
                    let c = sum.map(|v| (v * share) >> 16);
                    let p = &mut px[(y * w + px0) as usize];
                    if c[3] > 0 {
                        (0..3).for_each(|n| p[n] = (c[n] + u32::from(p[n]) * (255 - c[3].min(255)) / 255).min(255) as u8);
                    }
                }
                let (gone, come) = (at(i - half), at(i + wide - half));
                (0..4).for_each(|c| sum[c] = sum[c] + u32::from(come[c]) - u32::from(gone[c]));
            }
        }
    }
}

/// How dark the picture's made between `from` and `to`, each row by what `of` says is left of its red, green and blue, by how far down it is.
fn dimmed(s: &mut Stage, [from, to]: [f32; 2], of: impl Fn(f32) -> [f32; 3]) {
    let (w, k) = (s.w, s.k);
    let (a, b) = (((from * k).max(0.0) as usize).min(w), ((to * k).max(0.0).ceil() as usize).min(w));
    if a >= b {
        return;
    }
    for (y, row) in s.pixels_mut().as_chunks_mut::<4>().0.chunks_exact_mut(w).enumerate() {
        let [r, g, bl] = of((y as f32 + 0.5) / k).map(|v| (v.clamp(0.0, 1.0) * 256.0) as u16);
        let by = [bl, g, r, 256];
        for p in &mut row[a..b] {
            *p = std::array::from_fn(|c| ((u16::from(p[c]) * by[c]) >> 8) as u8);
        }
    }
}

/// The fire along the horizon, which is the one thing in a painting of hers that moves: over the picture between `from` and `to`, `tall` at its
/// tallest, `x0` being where the painting begins. `clear` says how much of it shows at a place, for what's painted in front of it.
fn fire(s: &mut Stage, [from, to]: [f32; 2], x0: f32, tall: f32, t: f32, much: f32, clear: impl Fn(usize, usize) -> f32) {
    if tall < 2.0 || much <= 0.01 {
        return;
    }
    let (w, h, k) = (s.w, s.h, s.k);
    let each = if s.small() { 1usize } else { 3 };
    let (a, b) = (((from * k).max(0.0) as usize).min(w), ((to * k).max(0.0).ceil() as usize).min(w));
    let (top, low) = ((((LEVEL - tall * 1.25) * k).max(0.0)) as usize, (((LEVEL + 3.0) * k).ceil() as usize).min(h));
    if a >= b || top >= low {
        return;
    }
    let (cols, rows) = ((b - a).div_ceil(each) + 1, (low - top).div_ceil(each) + 1);
    let mut grid = vec![0.0f32; cols * rows];
    let t = t.rem_euclid(600.0);
    for i in 0..cols {
        let x = (a + i * each) as f32 / k - x0;
        // Where it's burning well just now, and where it isn't.
        let reach = tall * (0.22 + 1.05 * fog(x + t * 14.0, t * 26.0, 380.0, 260.0));
        for j in 0..rows {
            let y = LEVEL - (top + j * each) as f32 / k;
            let up = y / reach;
            if up >= 1.0 {
                continue;
            }
            // Tongues: tall and thin, each leaning its own way, and dark where one's over another.
            let lean = (fog(x + 40.0, y * 0.8 + t * 96.0, 190.0, 210.0) - 0.5) * (12.0 + 60.0 * up.max(0.0));
            let lick = fog(x + lean, y * 0.5 + t * 104.0, 118.0, 420.0);
            let fine = fog(x + lean * 1.5 + 99.0, y * 0.7 + t * 170.0, 58.0, 300.0);
            let v = (lick * 0.95 + fine * 0.55 - 0.16 - up * 0.98) * 2.3;
            grid[j * cols + i] = (v * (0.62 + 0.62 * fine)).clamp(0.0, 1.0);
        }
    }
    let colors: [[f32; 4]; 64] = std::array::from_fn(|i| {
        let v = i as f32 / 63.0;
        let [r, g, b] = rgb(along(&[(0.0, [96, 4, 8]), (0.16, [176, 22, 8]), (0.34, FIRE), (0.58, ORANGE), (0.82, YELLOW), (1.0, HORIZON)], v));
        [b, g, r, (v * 3.4).min(1.0) * 0.95]
    });
    let px = s.pixels_mut().as_chunks_mut::<4>().0;
    let mut line = vec![0.0f32; cols];
    for y in top..low {
        let (j, fy) = ((y - top) / each, ((y - top) % each) as f32 / each as f32);
        let (up, down) = (&grid[j * cols..][..cols], &grid[(j + 1).min(rows - 1) * cols..][..cols]);
        for ((o, a), b) in line.iter_mut().zip(up).zip(down) {
            *o = lerp(*a, *b, fy);
        }
        for ((few, ends), i) in px[y * w + a..y * w + b].chunks_mut(each).zip(line.windows(2)).zip(0..) {
            if ends[0].max(ends[1]) <= 0.004 {
                continue;
            }
            for (n, p) in few.iter_mut().enumerate() {
                let v = lerp(ends[0], ends[1], n as f32 / each as f32);
                let c = &colors[((v * 64.0) as usize).min(63)];
                let a = c[3] * much * clear(a + i * each + n, y);
                (0..3).for_each(|i| p[i] = (f32::from(p[i]) + (c[i] - f32::from(p[i])) * a) as u8);
            }
        }
    }
}

/// Bits of it, gone up.
fn embers(s: &mut Stage, [from, to]: [f32; 2], x0: f32, t: f32, much: f32) {
    let n = if s.small() { 5 } else { 26 };
    for i in 0..n as u32 {
        let life = 1.5 + 2.2 * chance(i, 11);
        let at = t / life + chance(i, 12);
        let (turn, k) = (at.floor() as i32 as u32, at.fract());
        let who = i.wrapping_mul(97) ^ turn.wrapping_mul(131);
        let x = x0 + chance(who, 13) * 720.0 + (k * 9.0 + chance(who, 15) * TAU).sin() * 12.0 * k + 26.0 * k;
        let y = LEVEL - 6.0 - k * (70.0 + 190.0 * chance(who, 14));
        if x < from || x > to {
            continue;
        }
        let bright = (1.0 - k) * (k * 12.0).min(1.0) * much;
        let r = (0.8 + 1.5 * chance(who, 16)).max(0.45 / s.k);
        s.fill(&Path::sided((x, y), r, 6, 0.0), &Map::ID, faint(mix(HORIZON, ORANGE, k), bright));
        s.glow.spot((x, y), 9.0, light(ORANGE, 0.5 * bright));
    }
}

/// Every way a bolt goes from one place to another: its points, each as far from straight as `who` says.
fn jagged(from: P, by: P, to: P, who: u32) -> Vec<P> {
    let n = 32usize;
    let mut off = vec![0.0f32; n + 1];
    let mut each = n;
    let mut most = 0.13;
    while each > 1 {
        for i in (each / 2..n).step_by(each) {
            off[i] = (off[i - each / 2] + off[(i + each / 2).min(n)]) / 2.0 + (chance(who, i as u32 + each as u32 * 64) - 0.5) * most * 2.0;
        }
        each /= 2;
        most *= 0.60;
    }
    let long = (to.0 - from.0).hypot(to.1 - from.1);
    (0..=n)
        .map(|i| {
            let k = i as f32 / n as f32;
            let of = |a: f32, b: f32, c: f32| (1.0 - k) * (1.0 - k) * a + 2.0 * k * (1.0 - k) * b + k * k * c;
            let (dx, dy) = ((to.0 - from.0) / long, (to.1 - from.1) / long);
            (of(from.0, by.0, to.0) - dy * off[i] * long, of(from.1, by.1, to.1) + dx * off[i] * long)
        })
        .collect()
}

/// A bolt, from one of the van's fittings to another: struck `since` seconds ago. As light, so `develop` comes after.
fn bolt(s: &mut Stage, from: P, by: P, to: P, since: f32, who: u32) {
    if since < 0.0 {
        return;
    }
    // Drawn in two frames, held for three, and gone in twenty; it jumps to another way there once, as they do.
    let far = span(since, 0.0, frames(2.0));
    let k = 1.0 - out(span(since, frames(5.0), frames(20.0)));
    if k <= 0.01 {
        return;
    }
    let small = s.small();
    let who = if since > frames(3.5) { who ^ 77 } else { who };
    let all = jagged(from, by, to, who);
    let on = &all[..((all.len() as f32 * far).ceil() as usize).clamp(2, all.len())];
    let mut lines = vec![(on.to_vec(), 1.0f32)];
    if !small {
        for i in 0..5u32 {
            let at = 4 + (i as usize * 5) + (chance(who, i + 300) * 4.0) as usize;
            if at + 2 < on.len() {
                let (a, b) = (on[at], on[at + 2]);
                let way = (b.1 - a.1).atan2(b.0 - a.0) + if (i & 1 == 0) == (chance(who, 9) < 0.5) { 0.75 } else { -0.70 };
                let long = 34.0 + 90.0 * chance(who, i + 310);
                let end = (a.0 + way.cos() * long, a.1 + way.sin() * long);
                let line = jagged(a, ((a.0 + end.0) / 2.0, (a.1 + end.1) / 2.0), end, who ^ i);
                lines.push((line.into_iter().step_by(2).collect(), 0.5));
            }
        }
    }
    for (line, much) in &lines {
        let wide = |w: f32, end: f32| move |k: f32| (w * much * lerp(1.0, end, k)).max(0.2);
        s.glow.fill(&Path::ribbon(line, wide(if small { 30.0 } else { 26.0 }, 0.5)), &Map::ID, light([74, 92, 255], 1.5 * k * much));
    }
    s.glow.blur(15.0);
    for (line, much) in &lines {
        let wide = |w: f32| move |k: f32| (w * much * lerp(1.0, 0.5, k * k)).max(0.2);
        s.glow.fill(&Path::ribbon(line, wide(9.0)), &Map::ID, light([159, 208, 255], 1.3 * k * much));
        let look = |c: Rgb, a: f32| faint(c, a.min(1.0));
        s.fill(&Path::ribbon(line, wide(if small { 26.0 } else { 7.0 })), &Map::ID, look([159, 208, 255], k * 0.62));
        s.fill(&Path::ribbon(line, wide(if small { 16.0 } else { 3.2 })), &Map::ID, look([255, 255, 255], k * 1.4));
    }
    for (at, r) in [(from, 64.0), (to, 60.0)] {
        if far >= 1.0 || at == from {
            s.glow.spot(at, r, light([170, 200, 255], 1.6 * k));
        }
    }
}

/// Bits of metal knocked off, `since` seconds ago, from `at`.
fn sparks(s: &mut Stage, at: P, since: f32, n: u32, who: u32, up: f32) {
    if !(0.0..0.8).contains(&since) {
        return;
    }
    let mut all = Path::default();
    for i in 0..n {
        let life = 0.28 + 0.45 * chance(who ^ i, 21);
        if since > life {
            continue;
        }
        let a = chance(who ^ i, 22) * TAU;
        let v = 90.0 + 300.0 * chance(who ^ i, 23);
        let (vx, vy) = (a.cos() * v, a.sin() * v * 0.8 - up);
        let p = |t: f32| (at.0 + vx * t, at.1 + vy * t + 430.0 * t * t);
        let (a, b) = (p(since), p((since - 0.028).max(0.0)));
        all = all.and(Path::ribbon(&[a, b], |k| (2.2 * (1.0 - k)).max(0.3) * (1.0 - since / life).max(0.3)));
        s.glow.spot(a, 10.0, light(ORANGE, 0.8 * (1.0 - since / life)));
    }
    s.fill(&all, &Map::ID, [255, 236, 180]);
}

// --- Chrome ---------------------------------------------------------------------------------------------------------------------------------

/// What chrome shows, `t` from what's over it to what's under it.
const CHROME: [(f32, Rgb); 10] = [(0.0, [30, 34, 54]), (0.14, [96, 110, 148]), (0.30, [232, 240, 252]), (0.42, [255, 255, 255]), (0.50, [176, 190, 214]), (0.54, [14, 12, 22]), (0.66, [52, 40, 52]), (0.80, [150, 112, 104]), (0.92, [252, 226, 196]), (1.0, [110, 84, 84])];

/// A thing in the van's side casts a shade on it: soft, down and to the left, away from where the bolt is.
fn shade(s: &mut Stage, path: &Path, m: &Map, much: f32) {
    for (d, a) in [(3.0f32, 0.26f32), (6.0, 0.20), (10.0, 0.13)] {
        s.fill(path, &m.then(Map::shift(-d * 0.7, d)), faint([4, 0, 12], a * much));
    }
}

/// The fuel cap, `r` to the edge of what it's in, `turn` round: what else would the moon be?
fn cap(s: &mut Stage, at: P, r: f32, turn: f32, named: bool) {
    let m = put(at.0, at.1, r, 0.0);
    let disc = |r: f32| Path::sided((0.0, 0.0), r, 72, 0.0);
    if !s.small() {
        shade(s, &disc(1.0), &m, 1.0);
    }
    // Every ring of it shows the light above it and the dark across it, over and over as it goes round.
    let ring = |x: f32, y: f32, turns: f32, push: f32| {
        let a = (y - at.1).atan2(x - at.0);
        let k = ((a * 2.0 + push).cos() * 0.5 + 0.5) * 0.62 + ((a * turns + push * 2.0).cos() * 0.5 + 0.5) * 0.20 + ((a + 2.2).cos() * 0.5 + 0.5) * 0.18;
        along(&[(0.0, [16, 16, 28]), (0.25, [64, 70, 96]), (0.48, [150, 162, 190]), (0.62, [250, 252, 255]), (0.74, [206, 216, 234]), (1.0, [255, 255, 255])], k)
    };
    s.fill(&disc(1.02), &m, [8, 7, 14]);
    s.each(&disc(0.98), &m, How::Over, |x, y| (mix(ring(x, y, 5.0, 0.7), [120, 126, 146], 0.25), 1.0));
    s.fill(&disc(0.84), &m, [10, 9, 18]);
    if !s.small() {
        for i in 0..6 {
            let a = i as f32 / 6.0 * TAU + 0.4;
            let p = (at.0 + a.cos() * r * 0.915, at.1 + a.sin() * r * 0.915);
            s.fill(&Path::sided(p, r * 0.040, 6, a), &Map::ID, [20, 20, 32]);
            s.fill(&Path::sided((p.0 - 0.3, p.1 - 0.4), r * 0.020, 6, a), &Map::ID, [220, 226, 240]);
        }
    }
    // What's turned: sixteen places for fingers round it.
    let rim = Path::of((0..160).map(|i| i as f32 / 160.0 * TAU).map(|a| (a, 0.785 - 0.058 * ((a - turn) * 16.0).cos().max(-0.2))).map(|(a, r)| (a.cos() * r, a.sin() * r)).collect());
    s.each(&rim, &m, How::Over, |x, y| {
        let a = (y - at.1).atan2(x - at.0);
        let notch = ((a - turn) * 16.0).sin();
        (mix(ring(x, y, 3.0, 1.9), if notch > 0.0 { [255, 255, 255] } else { [14, 13, 26] }, notch.abs() * 0.55), 1.0)
    });
    if named {
        return stamped(s, at, r);
    }
    s.fill(&disc(0.64), &m, [12, 11, 22]);
    s.each(&disc(0.61), &m, How::Over, |x, y| {
        // A dome: the sky at its top, and all that's burning at the bottom.
        let (dx, dy) = ((x - at.0) / r / 0.61, (y - at.1) / r / 0.61);
        let far = (dx * dx + dy * dy).sqrt().min(1.0);
        let c = along(&CHROME, (dy * 0.42 * (0.6 + 0.4 * far) + 0.44 + dx * dx * 0.06 * dy.signum()).clamp(0.0, 1.0));
        let lamp = 1.0 - ((dx - 0.32) / 0.34).hypot((dy + 0.46) / 0.20);
        (mix(mix(c, [18, 18, 40], far.powi(6) * 0.7), [255, 255, 255], (lamp * 2.0).clamp(0.0, 1.0)), 1.0)
    });
}

/// Round the cap that's the channel's mark, as many of sixteen lamps as the song's loud.
fn gauge(s: &mut Stage, at: P, r: f32, turn: f32, loud: f32) {
    let on = loud.clamp(0.0, 1.0) * 16.0;
    for i in 0..16 {
        let k = (on - i as f32).clamp(0.0, 1.0);
        // From the bottom, round by the left, as a gauge goes; the teeth go by under it.
        let a = FRAC_PI_2 + (i as f32 + 0.5) / 16.0 * TAU + turn;
        let p = (at.0 + a.cos() * r * 0.905, at.1 + a.sin() * r * 0.905);
        s.fill(&Path::circle(p, r * 0.062), &Map::ID, [14, 10, 20]);
        if k > 0.0 {
            let c = along(&[(0.0, YELLOW), (0.5, ORANGE), (1.0, FIRE)], i as f32 / 15.0);
            s.fill(&Path::circle(p, r * 0.050), &Map::ID, faint(lit(c, 0.25), k));
            s.glow.spot(p, r * 0.20, light(c, 0.8 * k));
        }
    }
}

/// What's stamped in it.
fn stamped(s: &mut Stage, at: P, r: f32) {
    let m = put(at.0, at.1, r, 0.0);
    let disc = |r: f32| Path::sided((0.0, 0.0), r, 60, 0.0);
    s.fill(&disc(0.745), &m, [12, 11, 22]);
    s.fill(&disc(0.725), &m, Paint::Along((at.0 - r * 0.3, at.1 - r * 0.72), (at.0 + r * 0.3, at.1 + r * 0.72), &[(0.0, [250, 252, 255]), (0.30, [196, 206, 228]), (0.55, [132, 142, 170]), (0.8, [196, 190, 200]), (1.0, [255, 238, 218])]));
    s.fill(&Path::ring((0.0, 0.0), 0.69, 0.025, 0.0, TAU), &m, [90, 96, 124]);
    let cap = r * 0.60;
    let name = put(at.0 - look::WIDE * cap / 2.0, at.1 - cap * 0.62, cap, 0.0);
    s.fill(&logo().all, &name.then(Map::shift(0.7, 0.9)), [255, 255, 255]);
    s.fill(&logo().all, &name, Paint::Along((0.0, at.1 - cap * 0.62), (0.0, at.1 + cap * 0.74), &[(0.0, [8, 7, 18]), (1.0, [58, 52, 84])]));
}

/// The door's handle, on its pivot at `at`, turned `turn` (0 is level): it stands off the paint, as a hand has to get behind it.
fn handle(s: &mut Stage, at: P, turn: f32, size: f32, lit: f32) {
    let m = put(at.0, at.1, size, 0.0);
    let (up, low) = (|y: f32| (at.0 - 2.0 * size, at.1 - y * size), |y: f32| (at.0 + 2.0 * size, at.1 + y * size));
    // The plate it's screwed to.
    let plate = Path::ellipse((0.0, 0.0), 14.5, 23.0);
    if !s.small() {
        shade(s, &plate, &m, 0.9);
    }
    s.fill(&plate, &m, [12, 11, 22]);
    s.fill(&Path::ellipse((0.0, 0.0), 13.4, 22.0), &m, Paint::Along(up(22.0), low(22.0), &CHROME));
    s.fill(&Path::ellipse((0.0, 0.0), 10.6, 19.0), &m, Paint::Along(low(19.0), up(19.0), &CHROME));
    if !s.small() {
        for y in [-15.5f32, 15.5] {
            s.fill(&Path::circle((0.0, y), 2.3), &m, [18, 16, 30]);
            s.fill(&Path::ribbon(&[(-1.6, y - 0.8), (1.6, y + 0.8)], |_| 0.9), &m, [214, 220, 236]);
        }
    }
    // The lever: thick at the pivot, thin in its middle, and a ball of it at the end for the hand.
    let m = Map::turn(turn).then(m);
    let lever = Path::svg("M7 -9.5C-8 -11 -20 -5.5 -34 -6C-44 -6.4 -50 -10.5 -60 -9.5C-69 -8.5 -73 -4 -73 1C-73 6 -69 9.5 -61 9.5C-51 9.5 -46 5.5 -34 5.5C-22 5.5 -10 11 7 10A9.75 9.75 0 0 0 7 -9.5Z");
    if !s.small() {
        for (d, a) in [(8.0f32, 0.40f32), (11.0, 0.28), (15.0, 0.16)] {
            s.fill(&lever, &m.then(Map::shift(-d * 0.55 * size, d * size)), faint([2, 0, 10], a));
        }
    }
    s.fill(&lever.moved(&Map([1.02, 0.0, 0.0, 0.0, 1.11, 0.0])), &m, [10, 9, 20]);
    let (a, b) = (m.at((-30.0, -10.0)), m.at((-30.0, 10.0)));
    s.fill(&lever, &m, Paint::Along(a, b, &CHROME));
    if s.small() {
        return;
    }
    let veil = faint(NIGHT, 0.62 * (1.0 - lit));
    s.fill(&plate, &put(at.0, at.1, size, 0.0), veil);
    s.fill(&lever, &m, veil);
    s.fill(&Path::ribbon(&[(-68.0, -3.6), (-60.0, -6.6), (-50.0, -6.4), (-36.0, -3.6), (-20.0, -4.4), (-4.0, -6.8)], |k| 2.0 * (k * 5.0).min(1.0) * (1.4 - k)), &m, faint([255, 255, 255], 0.95));
    s.fill(&Path::circle((-61.0, -1.0), 3.0), &m, faint([255, 255, 255], 0.55));
    // The lock.
    let c = m.at((1.0, 0.0));
    s.fill(&Path::circle((1.0, 0.0), 8.2), &m, [14, 12, 24]);
    s.fill(&Path::circle((1.0, 0.0), 7.2), &m, Paint::Along((c.0 - 3.0, c.1 + 7.0 * size), (c.0 + 3.0, c.1 - 7.0 * size), &CHROME));
    s.fill(&Path::round(-1.1, -4.2, 2.2, 8.4, 1.0), &Map::shift(1.0, 0.0).then(m), [6, 5, 12]);
}

// --- The door -------------------------------------------------------------------------------------------------------------------------------

/// The side door: how wide it is; and where its fittings are, from its own edge.
const DOOR: f32 = 720.0;
const HANDLE: P = (84.0, 236.0);
const MOON: P = (556.0, 92.0);

/// Where its edge is when it's open: there's always some of it down the right of a video, enough for what's screwed to it to be where any TV shows
/// it. A set's is seen whole, and has less.
fn parked(small: bool) -> f32 {
    if small { 544.0 } else { 504.0 }
}

/// A door being painted, a little at a time, so that no picture waits for all of it.
struct Easel {
    job: Job,
    room: Stage,
    times: usize,
    /// What's still to be done, the next of it last; and how much there was at first.
    goes: Vec<Go>,
    all: usize,
    /// How many of them there've been when each length of the van's done.
    laps: Vec<usize>,
    relief: Option<Relief>,
}

/// What a painting's for: a play of a song, on a set or not, and which it is of all she's done.
#[derive(Clone, Copy)]
struct Job {
    who: u32,
    small: bool,
    number: u32,
}

/// A bit of painting, as much as there's time for between two pictures.
enum Go {
    /// The sky, one bank of cloud, and the ground: so far across, and so far down.
    Sky([f32; 2], [f32; 2]),
    Bank([f32; 2], usize),
    Ground([f32; 2], [f32; 2]),
    /// The van's own paint, over a box, wherever the painting on it (as much at each place as this says) isn't.
    Metal([f32; 4], fn(f32, f32) -> f32),
    /// The name: its bevels worked out, and then it.
    Cut(fn(bool) -> Path),
    Name(Work),
    Do(fn(&mut Stage, &Job)),
}

impl Easel {
    fn new(s: &Stage, which: Work, job: Job) -> Easel {
        let (mut goes, laps) = which.goes(job.small);
        goes.reverse();
        Easel { job, room: room(s, which.wide()), times: times(s), all: goes.len(), goes, laps, relief: None }
    }

    fn done(&self) -> usize {
        self.all - self.goes.len()
    }

    /// How much of the van's to be done `at` seconds into its ident.
    fn due(&self, at: f32) -> f32 {
        let mut from = (0.0, 0);
        for (by, lap) in BY.into_iter().zip(&self.laps) {
            if at < by {
                return (from.1 as f32 + (*lap - from.1) as f32 * span(at, from.0, by - from.0)) / self.all.max(1) as f32;
            }
            from = (by, *lap);
        }
        1.0
    }

    /// Whether there was anything still to do.
    fn go(&mut self, which: Work) -> bool {
        let Some(go) = self.goes.pop() else { return false };
        let (s, job) = (&mut self.room, &self.job);
        let who = which.out_there(job);
        match go {
            Go::Sky(x, y) => sky(s, [x[0], y[0], x[1]], y[1], who, job.small),
            Go::Bank(x, n) => banks(s, [x[0], x[1], if x[1] < which.wide() { x[1] } else { f32::MAX }], n..n + 1, who, job.small),
            Go::Ground(x, y) => ground(s, x, y, who),
            Go::Metal(at, painted) => metal(s, at, paint_of(job.who), painted),
            Go::Cut(path) => self.relief = Some(relief(path(job.small), job.small)),
            Go::Name(on) => if let Some(relief) = self.relief.take() {
                let (at, cap) = place_of(on, job.small);
                name(s, &relief, at, cap);
            },
            Go::Do(it) => it(s, job),
        }
        true
    }
}

/// A set's is painted bigger than it's shown, or there'd be nothing of it but edges: how many times.
fn times(s: &Stage) -> usize {
    if s.small() { 240usize.div_ceil(s.h.max(1)) } else { 1 }
}

fn room(s: &Stage, wide: f32) -> Stage {
    let times = times(s);
    Stage::new((wide * s.k).round() as usize * times, s.h * times)
}

fn paint_of(who: u32) -> Rgb {
    PAINTS[(chance(who, 2) * 4.0) as usize & 3]
}

/// The van's own paint, over what's been painted in a box, wherever that isn't to be: and in between, specks of both.
fn metal(s: &mut Stage, [x0, y0, x1, y1]: [f32; 4], paint: Rgb, painted: fn(f32, f32) -> f32) {
    let (w, k) = (s.w, s.k);
    let across = ((x0 * k) as usize).min(w)..((x1 * k).ceil() as usize).min(w);
    let down = ((y0 * k) as usize).min(s.h)..((y1 * k).ceil() as usize).min(s.h);
    if across.is_empty() || down.is_empty() {
        return;
    }
    let was: Vec<[u8; 4]> = s.pixels().as_chunks::<4>().0.chunks_exact(w).take(down.end).skip(down.start).flat_map(|row| &row[across.clone()]).copied().collect();
    coat(s, [x0, y0, x1, y1], paint);
    let rows = s.pixels_mut().as_chunks_mut::<4>().0.chunks_exact_mut(w).zip(0..).take(down.end).skip(down.start);
    for ((row, y), was) in rows.zip(was.chunks_exact(across.len())) {
        for ((p, was), x) in row[across.clone()].iter_mut().zip(was).zip(across.clone()) {
            let a = painted(x as f32 / k, y as f32 / k);
            if a >= 0.99 {
                *p = *was;
            } else if a > 0.0 {
                let a = (a + (speck(x, y) - 0.5) * 0.9 * (4.0 * a * (1.0 - a))).clamp(0.0, 1.0);
                *p = std::array::from_fn(|c| lerp(f32::from(p[c]), f32::from(was[c]), a) as u8);
            }
        }
    }
}

/// Where the name is on a painting, and how tall it is.
fn place_of(which: Work, small: bool) -> (P, f32) {
    let (left, cap) = match (small, which) {
        (true, Work::Flank) => (MIDDLE - 228.0, 206.0),
        // Its tubes each side of where the doors meet.
        (true, Work::Backs) => (320.0 - 1.255 * 206.0, 206.0),
        (true, _) => (100.0, 206.0),
        (_, Work::Flank) => (MIDDLE - 1.11 * CAP, CAP),
        _ => (LEFT, CAP),
    };
    ((left, LEVEL - cap), cap)
}

fn relief(path: Path, small: bool) -> Relief {
    Relief::new(path, 0.062, if small { 90.0 } else { 200.0 })
}

/// All there is out there, between two places, a bit at a time: from the top of the sky down.
fn out_there(goes: &mut Vec<Go>, x: [f32; 2], low: f32) {
    let y = |i: usize| (i as f32 * LEVEL / 18.0).round() * 3.0;
    goes.extend((0..6).map(|i| Go::Sky(x, [y(i), if i == 5 { LEVEL } else { y(i + 1) }])));
    goes.extend((0..5).map(|n| Go::Bank(x, n)));
    goes.extend((0..6).map(|i| Go::Ground(x, [lerp(LEVEL, low, i as f32 / 6.0), lerp(LEVEL, low, (i + 1) as f32 / 6.0)])));
}

/// Who's behind the name on it: the goose, more often than not; or the ram; or the toad.
fn on_the_door(who: u32) -> usize {
    [0, 0, 1, 2, 0][(chance(who, 24) * 5.0) as usize % 5]
}

/// The side door.
fn door_goes(goes: &mut Vec<Go>, small: bool) {
    out_there(goes, [0.0, DOOR], 480.0);
    let painted: fn(f32, f32) -> f32 = |x, y| if x > 80.0 && x < DOOR - 80.0 && y > 40.0 && y < 400.0 { 1.0 } else { masked(x, y, DOOR) };
    // Only round the outside is there any of the van's own.
    goes.extend([[0.0, 0.0, 81.0, 480.0], [81.0, 0.0, DOOR - 81.0, 42.0], [81.0, 399.0, DOOR - 81.0, 480.0], [DOOR - 81.0, 0.0, DOOR, 480.0]].map(|at| Go::Metal(at, painted)));
    goes.push(Go::Do(|s, job| {
        if !job.small {
            striping(s, 176.0, DOOR + 10.0, 455.0);
            pinstripe(s, &(0..=40).map(|i| (lerp(60.0, DOOR - 20.0, i as f32 / 40.0), 14.0)).collect::<Vec<_>>(), 1.0, 1.0);
        }
        edges(s, DOOR, paint_of(job.who));
    }));
    if !small {
        goes.extend([Go::Do(|s, job| if on_the_door(job.who) == 0 { goose_wing(s, (300.0, 172.0), -1.0) }), Go::Do(|s, job| if on_the_door(job.who) == 0 { goose_wing(s, (300.0, 172.0), 1.0) })]);
        goes.push(Go::Do(|s, job| match on_the_door(job.who) {
            0 => goose(s, (300.0, 172.0)),
            1 => ram(s, (372.0, 158.0), 1.90),
            _ => toad(s, (330.0, 128.0), 1.80),
        }));
    }
    goes.push(Go::Do(|s, job| { let (at, cap) = place_of(Work::Door, job.small); shaded(s, &hers(), at, cap) }));
    goes.extend([Go::Cut(|_| hers()), Go::Name(Work::Door)]);
    if !small {
        goes.push(Go::Do(|s, job| signature(s, (SAFE[2], SAFE[3] - 17.0), job.number)));
    }
}

/// The moth, over the join in a pair of doors: a wing to each, so that when they open it flies. Its middle at `at`.
fn moth_wings(s: &mut Stage, at: P, side: f32) {
    let fore = Path::svg("M8 -12C54 -66 150 -104 268 -92C284 -90 288 -80 279 -68C268 -52 258 -50 250 -34C240 -30 236 -16 224 -12C212 -10 206 4 192 6C178 6 172 18 156 18C140 16 130 28 112 26C72 32 32 22 8 8Z");
    let hind = Path::svg("M6 2C60 10 126 14 178 34C190 44 184 54 190 64C182 74 186 86 172 94C166 106 154 104 146 114C132 116 124 126 110 120C96 124 86 112 74 108C44 78 14 44 6 22Z");
    let m = Map([side, 0.0, at.0, 0.0, 1.0, at.1]);
    for (n, wing) in [&hind, &fore].into_iter().enumerate() {
        s.fill(wing, &m.then(Map::shift(-3.0, 7.0)), faint([4, 1, 12], 0.5));
        let long = if n == 0 { 206.0 } else { 280.0 };
        sprayed(s, wing, &m, |x, y| {
            let (u, v) = ((x - at.0) * side, y - at.1);
            let far = u.hypot(v) / long;
            let a = v.atan2(u.max(1.0));
            // Bands across it, each with a rough hem.
            let hem = far + (fog(u * 2.0, v * 2.0, 110.0, 110.0) - 0.5) * 0.10 + 0.018 * (a * 46.0).sin();
            let c = along(&[(0.0, [52, 24, 78]), (0.18, [92, 34, 92]), (0.36, [150, 44, 74]), (0.46, [206, 74, 46]), (0.50, [252, 196, 120]), (0.535, [60, 14, 44]), (0.66, [120, 26, 56]), (0.80, [214, 88, 40]), (0.87, [255, 206, 130]), (0.90, [44, 12, 44]), (1.0, [96, 30, 66])], hem);
            let vein = (a * 23.0).sin().abs();
            let c = mix(c, [20, 6, 34], ((0.12 - vein) * 6.0).clamp(0.0, 0.5) * (1.0 - far * 0.5));
            // Cold along the top of it, and the fire from underneath.
            let top = if n == 1 { ((-v - 34.0 * (u / 120.0).min(1.0) - u * 0.10) / 34.0).clamp(0.0, 1.0) } else { 0.0 };
            let c = mix(c, [206, 214, 255], top * 0.72);
            let warm = ((v + 10.0) / 120.0).clamp(0.0, 1.0) * if n == 0 { 0.55 } else { 0.35 };
            (mix(mix(c, [255, 120, 30], warm), [16, 6, 36], (0.24 - far).max(0.0) * 3.4), 1.0)
        });
        let (eye, r) = if n == 0 { ((118.0, 68.0), 25.0) } else { ((158.0, -46.0), 23.0) };
        let c = m.at(eye);
        for (k, paint) in [(1.0f32, [20, 6, 26]), (0.86, ORANGE), (0.74, [255, 226, 150]), (0.62, [24, 6, 22])] {
            s.fill(&Path::circle(c, r * k), &Map::ID, paint);
        }
        s.fill(&Path::circle(c, r * 0.54), &Map::ID, Paint::Round((c.0 + 3.0, c.1 + 4.0), r * 0.6, &[(0.0, YELLOW), (0.35, FIRE), (0.7, [70, 8, 30]), (1.0, [16, 4, 22])]));
        s.fill(&Path::ring(c, r * 0.44, r * 0.13, -2.6, -0.9), &Map::ID, faint([190, 214, 255], 0.9));
        s.fill(&Path::circle((c.0 + r * 0.20, c.1 - r * 0.22), r * 0.085), &Map::ID, [255, 255, 255]);
    }
    // What it smells with.
    let feeler: Vec<P> = (0..=20).map(|i| i as f32 / 20.0).map(|k| (at.0 + side * (4.0 + 25.0 * k.powf(1.5)), at.1 - 40.0 - 50.0 * k)).collect();
    let mut comb = Path::ribbon(&feeler, |k| 2.6 - 1.6 * k);
    for (i, p) in feeler.iter().enumerate().skip(2) {
        let k = i as f32 / 20.0;
        let long = 8.0 * (k * PI).sin() + 1.5;
        for (dx, dy) in [(0.55f32, -0.85f32), (0.75, 0.70)] {
            comb = comb.and(Path::ribbon(&[*p, (p.0 + side * dx * long, p.1 + dy * long)], |k| 1.3 - 0.8 * k));
        }
    }
    s.fill(&comb, &Map::shift(-1.0, 2.0), faint([4, 1, 12], 0.6));
    s.fill(&comb, &Map::ID, [240, 206, 170]);
}

/// And what's between them.
fn moth(s: &mut Stage, at: P) {
    let mut body = Solid::new([at.0 - 40.0, at.1 - 60.0, at.0 + 40.0, at.1 + 130.0], s.k);
    body.limb(&[(at.0, at.1 + 20.0, 15.0, 0.0), (at.0, at.1 + 60.0, 13.0, 0.0), (at.0, at.1 + 108.0, 6.0, 0.0)], 1);
    body.limb(&[(at.0, at.1 - 14.0, 19.0, 6.0), (at.0, at.1 + 10.0, 20.0, 6.0)], 0);
    body.ball((at.0, at.1 - 34.0), 12.5, 10.0, 0);
    body.onto(s, |f| {
        let c = if f.part == 1 && ((f.y - at.1) / 9.0).rem_euclid(1.0) < 0.35 { [80, 24, 54] } else if f.part == 1 { [226, 150, 96] } else { [236, 206, 186] };
        lit_by(f.n, c, 0.0)
    });
    // It's all fur.
    for i in 0..220u32 {
        let (a, k) = (chance(i, 71) * TAU, chance(i, 72).sqrt());
        let (x, y) = (at.0 + a.cos() * k * 19.0, at.1 - 6.0 + a.sin() * k * 27.0);
        let (dx, dy) = ((x - at.0) * 0.34 + (chance(i, 73) - 0.5) * 4.0, 5.0 + 5.0 * chance(i, 74));
        let up = ((at.1 + 14.0 - y) / 40.0).clamp(0.0, 1.0);
        s.fill(&Path::ribbon(&[(x, y), (x + dx, y + dy)], |k| 1.5 * (1.0 - k) + 0.3), &Map::ID, faint(mix([196, 86, 50], [246, 236, 250], up * (0.4 + 0.6 * chance(i, 75))), 0.75));
    }
    for side in [-1.0f32, 1.0] {
        let e = (at.0 + side * 8.6, at.1 - 36.0);
        s.fill(&Path::circle(e, 6.0), &Map::ID, [12, 4, 16]);
        s.fill(&Path::circle(e, 4.6), &Map::ID, Paint::Round((e.0 + 0.8, e.1 + 1.6), 5.0, &[(0.0, YELLOW), (0.4, FIRE), (1.0, [40, 4, 20])]));
        s.fill(&Path::circle((e.0 + 1.4, e.1 - 1.9), 1.3), &Map::ID, [255, 255, 255]);
    }
}

/// What's out there, behind the name on a pair of doors.
#[derive(Clone, Copy, PartialEq, Eq)]
enum View {
    Plain,
    Volcanoes,
    Ice,
    CarPark,
}

fn view(who: u32) -> View {
    [View::CarPark, View::Volcanoes, View::Plain, View::Ice][(chance(who, 81) * 4.0) as usize & 3]
}

/// On the horizon, before anything that's nearer: hard-edged, all of it, and sprayed off at the foot.
fn horizon(s: &mut Stage, view: View, who: u32) {
    match view {
        View::Plain => {}
        View::Volcanoes => {
            for (i, (x, wide, tall)) in [(556.0f32, 150.0f32, 152.0f32), (44.0, 128.0, 122.0), (330.0, 80.0, 44.0)].into_iter().enumerate() {
                let y = LEVEL - tall;
                let mouth = wide * 0.15;
                // What it's throwing up, lit from below.
                for j in 0..26u32 {
                    let k = j as f32 / 26.0;
                    let r = lerp(mouth * 0.7, wide * 0.36, k) * (0.7 + 0.6 * chance(who ^ j, 91 + i as u32));
                    let (cx, cy) = (x + (chance(who ^ j, 95) - 0.5) * r + k * k * 40.0, y - k * tall * 1.0 - r * 0.2);
                    let c = mix([255, 110, 24], [54, 16, 70], (k * 1.5).min(1.0));
                    s.fill(&Path::circle((cx, cy), r), &Map::ID, Paint::Round((cx - r * 0.1, cy + r * 0.75), r * 1.9, &[(0.0, c), (0.45, mix(c, [30, 8, 40], 0.65)), (1.0, [18, 6, 34])]).much(0.62));
                }
                let slope: Vec<P> = (0..=8).map(|n| n as f32 / 8.0).map(|k| (x - mouth - (wide - mouth) * k.powf(1.5), y + tall * k)).collect();
                let mut run: Vec<P> = slope.iter().rev().copied().collect();
                run.extend([(x - mouth * 0.4, y + 5.0), (x + mouth * 0.5, y + 4.0)]);
                run.extend(slope.iter().map(|p| (2.0 * x - p.0, p.1)));
                sprayed(s, &Path::of(run), &Map::ID, |px, py| {
                    let k = (py - y) / tall;
                    let crag = fog(px * 2.0 + (py - y) * 0.6, py * 1.3, 90.0, 260.0);
                    let c = mix([26, 8, 34], [104, 40, 96], ((px - x) / wide * 0.8 + crag - 0.30).clamp(0.0, 1.0));
                    (mix(c, [196, 40, 14], k.powi(3) * 0.75), 1.0)
                });
                for j in 0..4u32 {
                    let lean = (chance(who ^ j, 98 + i as u32) - 0.5) * 1.5;
                    let line: Vec<P> = (0..=9).map(|n| n as f32 / 9.0).map(|k| (x + lean * mouth * 0.8 + lean * wide * 0.8 * k.powf(1.4) + (k * 14.0 + j as f32).sin() * 3.0, y + 4.0 + tall * k * (0.55 + 0.42 * chance(who ^ j, 99)))).collect();
                    s.glow.fill(&Path::ribbon(&line, |_| 9.0), &Map::ID, light(FIRE, 0.7));
                    s.fill(&Path::ribbon(&line, |k| 3.8 - 2.6 * k), &Map::ID, ORANGE);
                    s.fill(&Path::ribbon(&line, |k| 1.7 * (1.0 - k)), &Map::ID, HORIZON);
                }
                s.glow.spot((x, y), mouth * 3.4, light(ORANGE, 1.2));
            }
            s.glow.blur(3.0);
            s.develop();
        }
        View::Ice => {
            for (i, (x, wide, tall)) in [(520.0f32, 200.0f32, 150.0f32), (590.0, 130.0, 96.0), (-20.0, 170.0, 132.0), (88.0, 76.0, 54.0), (300.0, 110.0, 40.0)].into_iter().enumerate() {
                let who = who ^ (i as u32 * 57);
                // Facets: each from its top to the next along its foot, lit by which way it leans.
                let top = (x + wide * (0.35 + 0.3 * chance(who, 1)), LEVEL - tall);
                let n = 5;
                let foot: Vec<P> = (0..=n).map(|j| (x + wide * j as f32 / n as f32, LEVEL)).collect();
                let edge = |j: usize| -> P {
                    let k = j as f32 / n as f32;
                    let up = (1.0 - ((k - 0.5).abs() * 2.0).powf(1.4)) * tall * (0.55 + 0.35 * chance(who, 10 + j as u32));
                    (x + wide * k, LEVEL - up)
                };
                for j in 0..n {
                    let (a, b) = (edge(j), edge(j + 1));
                    let cold = mix([40, 52, 126], [224, 240, 255], j as f32 / (n - 1) as f32 * 0.8 + 0.2 * chance(who, 30 + j as u32));
                    for (run, c) in [(vec![top, a, b], lit(cold, 0.10)), (vec![a, foot[j], foot[j + 1], b], lit(cold, -0.28))] {
                        s.fill(&Path::of(run), &Map::ID, Paint::Along((0.0, LEVEL - tall), (0.0, LEVEL), &[(0.0, c), (0.62, mix(c, [90, 40, 120], 0.45)), (1.0, [255, 124, 40])]));
                    }
                }
            }
        }
        View::CarPark => {
            // Its bays, and a lamp to every second row of them.
            let floor = |x: f32, z: f32| (320.0 + (x - 320.0) * z, LEVEL + 172.0 * z);
            let mut lines = Path::default();
            for i in -9..=9 {
                let x = 320.0 + i as f32 * 92.0;
                for (a, b) in [(1.05f32, 0.52f32), (0.40, 0.235), (0.19, 0.12)] {
                    let w = 3.4;
                    lines.runs.push(vec![floor(x - w, a), floor(x + w, a), floor(x + w, b), floor(x - w, b)]);
                }
            }
            for z in [0.52f32, 0.235, 0.12] {
                lines.runs.push(vec![floor(-700.0, z), floor(1400.0, z), floor(1400.0, z * 0.955), floor(-700.0, z * 0.955)]);
            }
            sprayed(s, &lines, &Map::ID, |x, y| ([238, 222, 226], (0.42 + 0.4 * fog(x, y, 60.0, 40.0)) * ((y - LEVEL) / 24.0).clamp(0.2, 1.0)));
            for (x, z) in [(596.0f32, 0.62f32), (38.0, 0.46), (520.0, 0.32), (258.0, 0.24), (420.0, 0.17)] {
                let foot = floor(320.0 + (x - 320.0) / z, z * 0.30);
                let tall = 300.0 * z;
                let (t, w) = ((foot.0, foot.1 - tall), 6.0 * z);
                s.fill(&Path::of(vec![(foot.0 - w, foot.1), (t.0 - w * 0.5, t.1), (t.0 + w * 0.5, t.1), (foot.0 + w, foot.1)]), &Map::ID, Paint::Along((foot.0 - w, 0.0), (foot.0 + w, 0.0), &[(0.0, [22, 8, 34]), (0.6, [70, 40, 86]), (1.0, [236, 206, 226])]));
                for side in [-1.0f32, 1.0] {
                    let end = (t.0 + side * 52.0 * z, t.1 - 9.0 * z);
                    s.fill(&Path::ribbon(&[t, (t.0 + side * 26.0 * z, t.1 - 9.0 * z), end], |_| (4.4 * z).max(0.8)), &Map::ID, [52, 28, 66]);
                    s.fill(&Path::ribbon(&[(end.0 - side * 15.0 * z, end.1 + 1.6 * z), (end.0 + side * 9.0 * z, end.1 + 1.6 * z)], |_| 6.6 * z), &Map::ID, [255, 236, 170]);
                    s.glow.spot((end.0, end.1 + 4.0 * z), 78.0 * z, light([255, 196, 90], 0.95));
                }
            }
            cart(s, (548.0, LEVEL + 46.0), 0.92);
            s.develop();
        }
    }
}

/// Somebody's left a shopping cart. Its near back wheel's at `at`.
fn cart(s: &mut Stage, at: P, size: f32) {
    let m = put(at.0, at.1, size, 0.0);
    s.fill(&Path::ellipse((26.0, 1.0), 44.0, 4.5), &m, faint([4, 0, 10], 0.7));
    let wire = |s: &mut Stage, points: &[P], w: f32, c: Rgb| s.fill(&Path::ribbon(points, |_| w), &m, c);
    let (dark, bright) = ([70, 60, 96], [232, 238, 252]);
    // The basket: from its back, which is up at the handle, to its nose.
    for i in 0..=9 {
        let k = i as f32 / 9.0;
        wire(s, &[(lerp(-10.0, 62.0, k), lerp(-54.0, -47.0, k)), (lerp(-4.0, 56.0, k), lerp(-24.0, -27.0, k))], 0.9, dark);
    }
    for i in 0..=4 {
        let k = i as f32 / 4.0;
        wire(s, &[(lerp(-10.0, -4.0, k), lerp(-54.0, -24.0, k)), (lerp(62.0, 56.0, k), lerp(-47.0, -27.0, k))], if i == 0 || i == 4 { 2.0 } else { 0.9 }, if i == 0 { bright } else { mix(dark, bright, 0.4) });
    }
    wire(s, &[(-4.0, -24.0), (2.0, -8.0), (54.0, -8.0)], 2.2, bright);
    wire(s, &[(56.0, -27.0), (50.0, -9.0)], 2.0, mix(dark, bright, 0.6));
    wire(s, &[(-10.0, -54.0), (-19.0, -59.0)], 2.6, bright);
    wire(s, &[(-24.0, -60.0), (-12.0, -57.0)], 4.2, FIRE);
    for x in [2.0f32, 50.0] {
        s.fill(&Path::circle((x, -3.6), 4.2), &m, [14, 8, 20]);
        s.fill(&Path::circle((x, -3.6), 1.7), &m, [200, 206, 226]);
    }
}

// --- The back doors -------------------------------------------------------------------------------------------------------------------------

/// The "H" on a pair of back doors is what locks them: a tube on each, and nothing between them yet. Where those are across, how wide each is.
const TUBES: [f32; 2] = [LEFT + 1.01 * CAP, LEFT + 1.50 * CAP];
const TUBE: f32 = 0.30 * CAP;
/// Where what goes between them does.
const ACROSS: f32 = LEVEL - CAP + 0.49 * CAP;

/// A steel tube standing up, its middle at `x`: round, and with all that's painted behind it bent into it.
fn tube(s: &mut Stage, x: f32, [top, low]: [f32; 2], wide: f32) {
    let path = Path::round(x - wide / 2.0, top, wide, low - top, 3.0);
    s.each(&path, &Map::ID, How::Over, |u, v| {
        let c = (u - x) / wide * 2.0;
        let k = (v - (LEVEL - CAP)) / CAP;
        let round = along(&[(0.0, [16, 16, 40]), (0.10, [74, 88, 138]), (0.24, [255, 255, 255]), (0.34, [214, 226, 246]), (0.50, [98, 118, 168]), (0.66, [24, 26, 58]), (0.82, [90, 100, 150]), (0.94, [206, 216, 240]), (1.0, [40, 40, 80])], c * 0.5 + 0.5);
        // The fire's in the bottom half of it, with a hard line over it that bows round.
        let line = 0.55 + 0.05 * (1.0 - c * c) + hills(u / CAP) * 0.4;
        if k > line && low - top < 200.0 {
            let hot = along(&[(0.0, [22, 4, 14]), (0.14, [84, 12, 12]), (0.38, [186, 38, 6]), (0.68, [255, 112, 18]), (0.88, [255, 184, 62]), (1.0, [255, 226, 140])], (k - line) / (1.0 - line));
            // As round there as it is above.
            let at = c * 0.5 + 0.5;
            let turned = lerp(0.34, 1.0, smooth(at / 0.18)) * lerp(1.0, 0.40, smooth((at - 0.38) / 0.28)) + 0.42 * smooth((at - 0.76) / 0.12) * (1.0 - smooth((at - 0.95) / 0.05));
            let gleam = (1.0 - ((at - 0.25) / 0.10).abs()).max(0.0);
            return (mix(rgb(hot).map(|v| v * turned).map(|v| v as u8), [255, 240, 196], gleam * 0.72), 1.0);
        }
        (round, 1.0)
    });
}

/// What locks the doors at `x`: a rod from top to bottom, through the tube.
fn rod(s: &mut Stage, x: f32) {
    for (path, d) in [(Path::rect(x - 8.0, -4.0, 16.0, 490.0), 9.0f32), (Path::round(x - TUBE / 2.0, LEVEL - CAP, TUBE, CAP, 3.0), 12.0)] {
        for k in [1.0f32, 0.6] {
            s.fill(&path, &Map::shift(-d * k * 0.7, d * k), faint([3, 0, 10], 0.30));
        }
    }
    tube(s, x, [-6.0, 488.0], 15.0);
    for y in [372.0f32, 462.0] {
        let plate = Path::round(x - 25.0, y - 9.0, 50.0, 18.0, 3.0);
        s.fill(&plate, &Map::shift(-3.0, 5.0), faint([3, 0, 10], 0.5));
        s.fill(&plate, &Map::ID, Paint::Along((0.0, y - 9.0), (0.0, y + 9.0), &CHROME));
        for dx in [-19.0f32, 19.0] {
            s.fill(&Path::sided((x + dx, y), 3.0, 6, 0.4), &Map::ID, [26, 24, 42]);
            s.fill(&Path::sided((x + dx - 0.5, y - 0.6), 1.5, 6, 0.4), &Map::ID, [226, 232, 248]);
        }
    }
    tube(s, x, [LEVEL - CAP, LEVEL], TUBE);
    for y in [LEVEL - CAP, LEVEL - 7.0] {
        s.fill(&Path::round(x - TUBE / 2.0 - 1.5, y, TUBE + 3.0, 7.0, 2.0), &Map::ID, Paint::Along((x - TUBE / 2.0, 0.0), (x + TUBE / 2.0, 0.0), &[(0.0, [30, 30, 62]), (0.22, [255, 255, 255]), (0.5, [120, 136, 180]), (0.72, [30, 30, 62]), (1.0, [190, 200, 226])]));
    }
}

/// The pair of them, 640 across.
fn back_goes(goes: &mut Vec<Go>, small: bool) {
    out_there(goes, [0.0, 640.0], 480.0);
    if !small {
        goes.push(Go::Do(|s, job| { let who = Work::Backs.out_there(job); horizon(s, view(who), who) }));
        goes.extend([Go::Do(|s, _| moth_wings(s, (320.0, 92.0), -1.0)), Go::Do(|s, _| moth_wings(s, (320.0, 92.0), 1.0)), Go::Do(|s, _| moth(s, (320.0, 92.0)))]);
    }
    goes.push(Go::Do(|s, job| { let (at, cap) = place_of(Work::Backs, job.small); shaded(s, &but_the_h(job.small), at, cap) }));
    goes.extend([Go::Cut(but_the_h), Go::Name(Work::Backs)]);
    if !small {
        goes.push(Go::Do(|s, _| TUBES.into_iter().for_each(|x| rod(s, x))));
    }
    goes.push(Go::Do(|s, job| back_fittings(s, paint_of(job.who), job.small)));
    if !small {
        goes.push(Go::Do(|s, job| plate(s, (384.0, 402.0), Work::Backs.out_there(job))));
    }
}

/// All of the name but the "H"; on a set, where there's no room for tubes, it has what stands up of that.
fn but_the_h(small: bool) -> Path {
    let mut path = hers();
    let one = path.runs.pop();
    path.runs.truncate(2);
    path.runs.extend(one);
    if small { path.and(Path::rect(0.86, 0.0, 0.30, 1.0)).and(Path::rect(1.35, 0.0, 0.30, 1.0)) } else { path }
}

/// The rest of what's on the back of a van: hinges, lamps, and where the doors meet.
fn back_fittings(s: &mut Stage, paint: Rgb, small: bool) {
    // The doors' own edges, down the middle: each folded over, and the rubber between.
    for side in [-1.0f32, 1.0] {
        let x = 320.0;
        s.fill(&Path::rect(if side < 0.0 { x - 8.0 } else { x + 2.0 }, 0.0, 6.0, 480.0), &Map::ID, Paint::Along((x + side * 2.0, 0.0), (x + side * 8.0, 0.0), &[(0.0, lit(paint, 0.05)), (0.4, lit(paint, 0.72)), (0.7, lit(paint, 0.30)), (1.0, lit(paint, -0.2))]));
        s.fill(&Path::rect(if side < 0.0 { x - 10.0 } else { x + 8.0 }, 0.0, 2.0, 480.0), &Map::ID, faint([0, 0, 4], 0.4));
    }
    s.fill(&Path::rect(317.6, 0.0, 4.8, 480.0), &Map::ID, [3, 2, 6]);
    if small {
        return;
    }
    let line = |s: &mut Stage, y: f32, h: f32, c: Rgb, much: f32| s.fill(&Path::rect(0.0, y, 640.0, h), &Map::ID, faint(c, much));
    line(s, 361.0, 1.6, [255, 236, 226], 0.26);
    line(s, 363.0, 2.6, [0, 0, 6], 0.40);
    for side in [0.0f32, 1.0] {
        let m = if side == 0.0 { Map::ID } else { Map([-1.0, 0.0, 640.0, 0.0, 1.0, 0.0]) };
        // Two hinges, and the strap of each.
        for y in [84.0f32, 262.0] {
            let strap = Path::svg("M-4 -13H18C44 -12 58 -5 66 0C58 5 44 12 18 13H-4Z");
            let at = Map::shift(0.0, y).then(m);
            for k in [1.0f32, 0.6] {
                s.fill(&strap, &at.then(Map::shift(-4.0 * k, 8.0 * k)), faint([3, 0, 10], 0.30));
            }
            s.fill(&strap, &at, Paint::Along((0.0, y - 13.0), (0.0, y + 13.0), &CHROME));
            for x in [22.0f32, 44.0] {
                s.fill(&Path::circle((x, 0.0), 3.2), &at, [24, 22, 40]);
                s.fill(&Path::circle((x - 0.5, -0.7), 1.6), &at, [230, 236, 250]);
            }
            s.fill(&Path::round(-6.0, -19.0, 14.0, 38.0, 5.0), &at, Paint::Along(m.at((-2.0, 0.0)), m.at((9.0, 0.0)), &[(0.0, [40, 42, 70]), (0.4, [255, 255, 255]), (0.7, [90, 100, 140]), (1.0, [20, 20, 40])]));
        }
        // A tail lamp: ribbed, red over amber.
        let lamp = Path::round(12.0, 384.0, 40.0, 74.0, 9.0);
        s.fill(&Path::round(8.0, 380.0, 48.0, 82.0, 12.0), &m.then(Map::shift(-3.0, 6.0)), faint([3, 0, 10], 0.5));
        s.fill(&Path::round(8.0, 380.0, 48.0, 82.0, 12.0), &m, Paint::Along((0.0, 380.0), (0.0, 462.0), &CHROME));
        sprayed(s, &lamp, &m, |x, y| {
            let x = if side == 0.0 { x } else { 640.0 - x };
            let c = if y < 424.0 { [168, 10, 16] } else { [214, 96, 8] };
            let rib = ((x - 12.0) / 5.0).fract();
            let shine = if y < 424.0 { (y - 384.0) / 40.0 } else { (y - 424.0) / 34.0 };
            (mix(lit(c, 0.30 * (1.0 - shine) - 0.30 * (rib - 0.4).abs()), [255, 230, 210], if (0.12..0.24).contains(&shine) { 0.55 } else { 0.0 }), 1.0)
        });
        s.fill(&Path::rect(12.0, 422.5, 40.0, 3.0), &m, [40, 8, 16]);
    }
}

/// What she's put between the tubes this time.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Pipe {
    Bar,
    Sword,
    Spanner,
    Drumstick,
}

/// It, its near end's tip `x` across: lying along, over both tubes. `hot`: straight out of the fire.
fn pipe(s: &mut Stage, which: Pipe, t: f32, x: impl Fn(f32) -> f32, hot: f32) {
    let at = |t: f32| Map::shift(x(t), ACROSS);
    let still = (at(t).0[2] - at(t - 1.0 / 60.0).0[2]).abs() < 3.0;
    let (shaft, high): (Path, f32) = match which {
        Pipe::Bar => (Path::round(0.0, -23.5, 164.0, 47.0, 7.0), 23.5),
        Pipe::Sword => (Path::of(vec![(-12.0, 0.0), (22.0, -21.0), (150.0, -24.0), (150.0, 24.0), (22.0, 21.0)]), 24.0),
        Pipe::Spanner => (Path::svg("M4 -30C20 -38 38 -30 44 -17H128C134 -30 152 -38 170 -31L160 -13L166 -1L160 11L170 29C152 36 134 30 128 17H44C38 30 20 38 4 30C-10 22 -10 -22 4 -30Z"), 26.0),
        Pipe::Drumstick => (Path::svg("M-6 0C-6 -9 6 -13 16 -10C24 -8 28 -10 36 -12C70 -20 90 -21 184 -21C194 -21 194 21 184 21C90 21 70 20 36 12C28 10 24 8 16 10C6 13 -6 9 -6 0Z"), 21.0),
    };
    if still {
        for k in [1.0f32, 0.6] {
            s.fill(&shaft, &at(t).then(Map::shift(-7.0 * k, 13.0 * k)), faint([3, 0, 10], 0.32));
        }
    }
    let y = ACROSS;
    let wood: [(f32, Rgb); 6] = [(0.0, [120, 70, 34]), (0.2, [226, 172, 104]), (0.34, [255, 236, 196]), (0.5, [222, 164, 96]), (0.8, [132, 74, 38]), (1.0, [230, 130, 60])];
    let stops: &[(f32, Rgb)] = if which == Pipe::Drumstick { &wood } else { &CHROME };
    s.moving(&shaft, t, at, Paint::Along((0.0, y - high), (0.0, y + high), stops));
    if hot > 0.0 {
        s.moving(&shaft, t, at, Paint::Along((0.0, y - high), (0.0, y + high), &[(0.0, FIRE), (0.35, YELLOW), (0.55, HORIZON), (0.75, ORANGE), (1.0, FIRE)]).much(0.85 * hot));
        s.glow.fill(&shaft, &at(t), light(ORANGE, 1.1 * hot));
    }
    let gold: [(f32, Rgb); 6] = [(0.0, [120, 66, 8]), (0.25, [255, 214, 96]), (0.42, [255, 250, 210]), (0.52, [120, 62, 8]), (0.8, [236, 170, 50]), (1.0, [255, 230, 150])];
    match which {
        Pipe::Bar => {
            for x in [0.0f32, 152.0] {
                s.moving(&Path::round(x - 2.0, -27.0, 16.0, 54.0, 4.0), t, at, Paint::Along((0.0, y - 27.0), (0.0, y + 27.0), &CHROME));
            }
            // Its knob, for drawing it by.
            s.moving(&Path::ribbon(&[(148.0, 0.0), (176.0, 26.0)], |_| 11.0), t, at, [120, 130, 164]);
            s.moving(&Path::circle((178.0, 28.0), 12.0), t, at, Paint::Along((0.0, y + 16.0), (0.0, y + 40.0), &CHROME));
        }
        Pipe::Sword => {
            s.moving(&Path::of(vec![(8.0, 0.0), (30.0, -4.5), (150.0, -5.5), (150.0, 5.5), (30.0, 4.5)]), t, at, Paint::Along((0.0, y - 6.0), (0.0, y + 6.0), &[(0.0, [12, 12, 30]), (0.5, [80, 90, 130]), (1.0, [240, 246, 255])]));
            s.moving(&Path::round(160.0, -8.0, 32.0, 16.0, 3.0), t, at, Paint::Along((0.0, y - 8.0), (0.0, y + 8.0), &[(0.0, [60, 10, 20]), (0.4, [190, 50, 50]), (1.0, [40, 4, 14])]));
            s.moving(&Path::svg("M148 -46C156 -48 162 -44 162 -38L160 0L162 38C162 44 156 48 148 46C144 40 150 20 149 0C150 -20 144 -40 148 -46Z"), t, at, Paint::Along((0.0, y - 46.0), (0.0, y + 46.0), &gold));
            s.moving(&Path::circle((197.0, 0.0), 12.0), t, at, Paint::Along((0.0, y - 12.0), (0.0, y + 12.0), &gold));
        }
        Pipe::Spanner => {
            s.moving(&Path::sided((17.0, 0.0), 15.0, 6, 0.0), t, at, [14, 8, 24]);
            s.moving(&Path::round(56.0, -7.5, 62.0, 15.0, 7.0), t, at, Paint::Along((0.0, y - 8.0), (0.0, y + 8.0), &[(0.0, [30, 28, 50]), (0.6, [110, 120, 156]), (1.0, [240, 246, 255])]));
        }
        Pipe::Drumstick => {
            s.moving(&Path::ribbon(&[(62.0, -9.0), (120.0, -11.5), (178.0, -11.0)], |k| 3.4 * (k * 5.0).min(1.0)), t, at, faint([255, 255, 255], 0.75));
        }
    }
    // Held to each tube by a strap over it.
    for x in TUBES {
        let strap = Path::round(x - 9.0, y - 33.0, 18.0, 66.0, 4.0);
        s.fill(&strap, &Map::shift(-3.0, 5.0), faint([3, 0, 10], 0.5));
        s.fill(&strap, &Map::ID, Paint::Along((x - 9.0, 0.0), (x + 9.0, 0.0), &[(0.0, [30, 30, 58]), (0.22, [236, 242, 255]), (0.5, [140, 154, 192]), (0.8, [44, 46, 80]), (1.0, [180, 190, 220])]));
        for dy in [-27.0f32, 27.0] {
            s.fill(&Path::sided((x, y + dy), 3.2, 6, 0.2), &Map::ID, [20, 18, 36]);
            s.fill(&Path::sided((x - 0.5, y + dy - 0.7), 1.6, 6, 0.2), &Map::ID, [236, 242, 255]);
        }
    }
}

/// The number plate, which is the motto's.
fn plate(s: &mut Stage, (x, y): P, who: u32) {
    let (paper, ink): (Rgb, Rgb) = [([255, 208, 44], [16, 10, 20]), ([246, 246, 240], [16, 10, 20]), ([16, 14, 22], [226, 230, 240])][(chance(who, 83) * 3.0) as usize % 3];
    let (w, h) = (170.0, 34.0);
    s.fill(&Path::round(x - 3.0, y - 3.0, w + 6.0, h + 6.0, 5.0), &Map::shift(-4.0, 8.0), faint([3, 0, 10], 0.55));
    s.fill(&Path::round(x - 3.0, y - 3.0, w + 6.0, h + 6.0, 5.0), &Map::ID, [18, 16, 26]);
    s.fill(&Path::round(x, y, w, h, 3.5), &Map::ID, Paint::Along((x, y), (x + 40.0, y + h), &[(0.0, lit(paper, 0.25)), (0.5, paper), (1.0, lit(paper, -0.14))]));
    let (word, cap) = look::fitted(&PLATE, t::MOTTO.t(), 15.0, 8.0, w - 24.0, 0.06);
    s.say(&word, (x + w / 2.0, y + (h - cap) / 2.0), cap, Set::Middle, ink);
    for dx in [7.0f32, w - 7.0] {
        s.fill(&Path::circle((x + dx, y + h / 2.0), 2.4), &Map::ID, lit(paper, -0.5));
        s.fill(&Path::circle((x + dx - 0.4, y + h / 2.0 - 0.5), 1.2), &Map::ID, lit(paper, 0.7));
    }
}

// --- The long van ---------------------------------------------------------------------------------------------------------------------------

/// How long the long van is, and how much of that's its nose, which isn't as tall as the picture.
const LONG: f32 = 2000.0;
const NOSE: f32 = 270.0;
/// Where the name's middle is on it, where somebody's looking out, and how high its sill and the middles of its wheels are.
const MIDDLE: f32 = 900.0;
const PORTHOLE: P = (1190.0, 146.0);
const SILL: f32 = 394.0;
const AXLE: f32 = 438.0;
const WHEEL: f32 = 88.0;

/// Where its wheels are: one at the front, and as many as it needs at the back.
fn axles(who: u32) -> Vec<f32> {
    let n = 2 + (chance(who, 86) * 4.0) as usize;
    std::iter::once(312.0).chain((0..n).map(|i| 1850.0 - i as f32 * 196.0)).collect()
}

/// How much of it's in its own paint before there's a painting on it; the lengths that's done in, from where it begins; and by when, from when its
/// ident begins, there's to be a nose, and each of those.
const FORE: f32 = 640.0;
const LENGTHS: [[f32; 2]; 3] = [[435.0, 768.0], [768.0, 1266.0], [1266.0, LONG]];
const BY: [f32; 4] = [0.04, 0.24, 0.46, 1.50];

/// Its outline, from the roof down its nose.
fn nose() -> Path {
    Path::svg("M290 -6H238C228 -4 222 0 216 8L108 166C102 175 92 180 82 183L44 194C30 199 24 206 22 218L14 330H4C-1 330 -3 334 -3 340V382C-3 389 1 392 7 392H30L36 404H290Z")
}

/// Hot-rod fire, back from the grille: the one kind that's meant to be stripes.
fn licks(s: &mut Stage) {
    // Each a tongue, from the nose back to its tip, over the one below it.
    let tongues: [(f32, f32, f32, f32); 6] = [(206.0, 198.0, 170.0, 15.0), (228.0, 330.0, 214.0, 20.0), (256.0, 408.0, 262.0, 22.0), (284.0, 360.0, 300.0, 20.0), (312.0, 436.0, 330.0, 20.0), (340.0, 250.0, 366.0, 16.0)];
    let mut all = Path::default();
    let mut edges = Vec::new();
    for (i, (y, tip, end, wide)) in tongues.into_iter().enumerate() {
        let line: Vec<P> = (0..=30).map(|j| j as f32 / 30.0).map(|k| (lerp(4.0, tip, k), lerp(y, end, smooth(k)) + (k * 7.6 + i as f32 * 1.7).sin() * 11.0 * k * (1.3 - k))).collect();
        let shape = Path::ribbon(&line, |k| wide * (1.9 * (1.0 - k).powf(0.75) - 0.55 * (k * PI).sin() * (1.0 - k)) + 0.4);
        edges.push(shape.clone());
        all = all.and(shape);
    }
    // All of it at once for its edge, in her mint; and again a little smaller, for what's inside.
    for shape in &edges {
        let mut run = shape.runs[0].clone();
        run.push(run[0]);
        s.fill(&Path::ribbon(&run, |_| 5.0), &Map::ID, MINT);
    }
    sprayed(s, &all, &Map::ID, |x, y| {
        let k = x / 430.0 + (fog(x, y, 120.0, 90.0) - 0.5) * 0.16;
        (along(&[(0.0, HORIZON), (0.14, YELLOW), (0.36, ORANGE), (0.62, FIRE), (0.95, [120, 12, 30])], k), 1.0)
    });
}

/// A rat, driving: in profile, both hands on the wheel, its middle at `at`.
fn driver(s: &mut Stage, (x, y): P) {
    let glow = |f: &Facing, c: Rgb| {
        // The dials light it from below and before, and the street from behind.
        let c = rgb(c);
        let dial = (f.n[1] * 0.62 - f.n[0] * 0.60 + f.n[2] * 0.30).max(0.0);
        let back = (f.n[0] * 0.80 - f.n[1] * 0.45).max(0.0).powi(2);
        let front = (f.n[2] * 0.62 - f.n[1] * 0.45).max(0.0);
        std::array::from_fn(|i| c[i] * (0.10 + front * [0.48, 0.42, 0.60][i] + dial * [0.42, 1.0, 0.90][i]) + 255.0 * back * [0.95, 0.52, 0.20][i] * 0.6)
    };
    let gray = [150, 146, 160];
    let mut far = Solid::new([x - 130.0, y - 90.0, x + 90.0, y + 90.0], s.k);
    far.ball((x + 9.0, y - 45.0), 15.0, 0.0, 0);
    far.ball((x + 8.0, y - 44.0), 10.0, 6.0, 1);
    far.onto(s, |f| glow(f, if f.part == 1 { [226, 140, 150] } else { [104, 100, 116] }));
    let mut body = Solid::new([x - 130.0, y - 90.0, x + 90.0, y + 90.0], s.k);
    body.limb(&[(x + 26.0, y + 86.0, 46.0, 0.0), (x + 20.0, y + 46.0, 40.0, 0.0), (x + 6.0, y + 6.0, 22.0, 4.0)], 0);
    body.limb(&[(x + 2.0, y - 18.0, 27.0, 10.0), (x - 20.0, y - 11.0, 19.0, 12.0), (x - 41.0, y - 5.0, 10.0, 12.0), (x - 50.0, y - 4.0, 7.0, 12.0)], 0);
    body.ball((x - 57.0, y - 6.0), 5.6, 16.0, 2);
    body.ball((x + 22.0, y - 40.0), 17.0, 20.0, 0);
    body.ball((x + 21.0, y - 39.0), 12.0, 28.0, 1);
    body.onto(s, |f| glow(f, match f.part { 1 => [238, 150, 160], 2 => [244, 120, 136], _ => gray }));
    s.fill(&Path::ellipse((x - 14.0, y - 24.0), 4.6, 5.4), &Map::ID, [8, 6, 14]);
    s.fill(&Path::circle((x - 15.8, y - 26.0), 1.6), &Map::ID, [255, 255, 255]);
    // The wheel, edge-on nearly; an arm to it; a hand on each side of it.
    let wheel = |s: &mut Stage, r: f32, w: f32, c: Rgb| {
        let ring: Vec<P> = (0..=40).map(|i| i as f32 / 40.0 * TAU).map(|a| (x - 74.0 + a.cos() * r * 0.36 + a.sin() * r * 0.40, y + 44.0 + a.sin() * r)).collect();
        s.fill(&Path::ribbon(&ring, |_| w), &Map::ID, c);
    };
    wheel(s, 34.0, 7.0, [8, 6, 14]);
    wheel(s, 34.6, 2.0, [120, 210, 206]);
    let mut arms = Solid::new([x - 130.0, y - 30.0, x + 90.0, y + 90.0], s.k);
    arms.limb(&[(x + 12.0, y + 26.0, 13.0, 40.0), (x - 26.0, y + 50.0, 10.0, 46.0), (x - 60.0, y + 26.0, 8.0, 46.0)], 0);
    arms.ball((x - 64.0, y + 20.0), 10.5, 50.0, 3);
    arms.ball((x - 86.0, y + 62.0), 9.0, 30.0, 3);
    arms.onto(s, |f| glow(f, if f.part == 3 { [250, 246, 250] } else { gray }));
}

/// The front of it: its nose, the glass, and who's behind that.
fn cab(s: &mut Stage) {
    // The windscreen, from the side, and the door's window: the dark inside, and the dials.
    let glass = Path::svg("M126 168L214 34C218 27 224 24 232 24H238L170 168Z");
    s.fill(&glass.moved(&Map([1.05, 0.0, -9.0, 0.0, 1.05, -5.0])), &Map::ID, [16, 14, 24]);
    s.fill(&glass, &Map::ID, Paint::Along((120.0, 170.0), (236.0, 30.0), &[(0.0, [44, 70, 104]), (0.4, [150, 176, 220]), (0.55, [30, 26, 60]), (1.0, [96, 60, 120])]));
    let window = Path::svg("M186 172L246 40C250 32 256 28 264 28H398C405 28 410 33 410 40V160C410 167 405 172 398 172Z");
    s.fill(&window.moved(&Map([1.045, 0.0, -13.0, 0.0, 1.07, -7.0])), &Map::ID, Paint::Along((0.0, 24.0), (0.0, 182.0), &CHROME));
    s.fill(&window.moved(&Map([1.02, 0.0, -6.0, 0.0, 1.03, -3.0])), &Map::ID, [6, 5, 12]);
    s.fill(&window, &Map::ID, Paint::Round((214.0, 190.0), 230.0, &[(0.0, [70, 150, 140]), (0.25, [34, 62, 84]), (0.6, [20, 16, 40]), (1.0, [8, 5, 18])]));
    // Whoever's driving is drawn by himself, on what's in there, and only what's in the window's seen of him.
    let wide = s.w.min((430.0 * s.k) as usize + 1);
    let (mut him, mut there) = (Stage::new(wide, s.h), Stage::new(wide, s.h));
    for (to, from) in him.pixels_mut().chunks_exact_mut(wide * 4).zip(s.pixels().chunks_exact(s.w * 4)) {
        to.copy_from_slice(&from[..wide * 4]);
    }
    driver(&mut him, (322.0, 104.0));
    there.ground([0, 0, 0]);
    there.fill(&window, &Map::ID, [255; 3]);
    let w = s.w;
    let rows = s.pixels_mut().as_chunks_mut::<4>().0.chunks_exact_mut(w);
    for (row, (him, there)) in rows.zip(him.pixels().as_chunks::<4>().0.chunks_exact(wide).zip(there.pixels().as_chunks::<4>().0.chunks_exact(wide))) {
        for ((p, him), a) in row.iter_mut().zip(him).zip(there) {
            let a = u16::from(a[1]);
            (0..3).for_each(|i| p[i] = ((u16::from(him[i]) * a + u16::from(p[i]) * (255 - a)) / 255) as u8);
        }
    }
    // The street in the glass.
    s.fill(&Path::of(vec![(268.0, 28.0), (300.0, 28.0), (236.0, 172.0), (204.0, 172.0)]), &Map::ID, faint([190, 206, 255], 0.12));
    s.fill(&Path::of(vec![(310.0, 28.0), (320.0, 28.0), (256.0, 172.0), (246.0, 172.0)]), &Map::ID, faint([190, 206, 255], 0.16));
    // Its door: the gap round it, and its handle.
    let line = |s: &mut Stage, points: &[P]| {
        s.fill(&Path::ribbon(points, |_| 2.4), &Map::ID, faint([0, 0, 6], 0.8));
        s.fill(&Path::ribbon(points, |_| 1.0), &Map::shift(2.0, 1.0), faint([255, 236, 246], 0.4));
    };
    line(s, &[(430.0, -4.0), (430.0, 392.0)]);
    line(s, &[(176.0, 182.0), (170.0, 260.0), (182.0, 330.0)]);
    handle(s, (418.0, 214.0), 0.0, 0.62, 1.0);
    // The mirror, on its arm.
    s.fill(&Path::ribbon(&[(200.0, 176.0), (178.0, 150.0)], |_| 5.0), &Map::ID, [60, 62, 90]);
    s.fill(&Path::round(160.0, 104.0, 24.0, 56.0, 7.0), &Map::ID, Paint::Along((158.0, 0.0), (186.0, 0.0), &CHROME));
    // Its lamp, its grille, and its bumper.
    s.fill(&Path::ellipse((33.0, 250.0), 15.0, 27.0), &Map::ID, Paint::Along((0.0, 222.0), (0.0, 278.0), &CHROME));
    s.fill(&Path::ellipse((31.0, 250.0), 11.0, 22.0), &Map::ID, Paint::Round((26.0, 248.0), 24.0, &[(0.0, [255, 255, 255]), (0.4, HORIZON), (1.0, YELLOW)]));
    for i in 0..5 {
        let y = 290.0 + i as f32 * 8.0;
        s.fill(&Path::round(12.0, y, 26.0 - i as f32, 4.4, 2.0), &Map::ID, Paint::Along((0.0, y), (0.0, y + 4.4), &[(0.0, [255, 255, 255]), (0.5, [130, 140, 176]), (1.0, [20, 18, 34])]));
    }
    let bumper = Path::svg("M4 334H128C136 334 140 339 140 346V376C140 384 136 388 128 388H7C1 388 -2 384 -2 378V342C-2 337 0 334 4 334Z");
    s.fill(&bumper, &Map::shift(3.0, 6.0), faint([0, 0, 6], 0.5));
    s.fill(&bumper, &Map::ID, Paint::Along((0.0, 334.0), (0.0, 388.0), &CHROME));
    s.fill(&Path::circle((26.0, 250.0), 92.0), &Map::ID, Paint::Round((26.0, 250.0), 92.0, &[(0.0, lit(HORIZON, -0.25)), (0.25, lit(HORIZON, -0.55)), (0.6, lit(ORANGE, -0.88)), (1.0, [0; 3])]).how(How::Add));
}

/// Who she's painted running away from it, all going the way it's going. Each about a middle at `at`.
fn ram(s: &mut Stage, (x, y): P, k: f32) {
    let p = |a: f32, b: f32, r: f32, z: f32| (x + a * k, y + b * k, r * k, z * k);
    let q = |a: f32, b: f32| (x + a * k, y + b * k);
    let all = [x - 150.0 * k, y - 100.0 * k, x + 170.0 * k, y + 110.0 * k];
    let dark = [104, 84, 112];
    // The legs on its other side, then those on this: a thigh, a hock, a shin, and its hoof.
    let legs = [
        ([(-40.0, 10.0, 15.0), (-72.0, 22.0, 9.0), (-102.0, 8.0, 5.2), (-119.0, 12.0, 6.0)], 0.0f32),
        ([(46.0, 2.0, 21.0), (82.0, 16.0, 10.0), (118.0, 14.0, 5.4), (140.0, 25.0, 6.0)], 0.0),
        ([(-32.0, 14.0, 17.0), (-62.0, 42.0, 10.0), (-92.0, 40.0, 5.6), (-108.0, 50.0, 6.6)], 1.0),
        ([(40.0, 8.0, 23.0), (70.0, 38.0, 11.0), (104.0, 44.0, 5.8), (124.0, 59.0, 6.6)], 1.0),
    ];
    for near in [0.0, 1.0] {
        let mut it = Solid::new(all, s.k);
        for (l, _) in legs.iter().filter(|l| l.1 == near) {
            it.limb(&l.map(|(a, b, r)| p(a, b, r, 0.0)), 0);
            let ((ax, ay, _), (bx, by, _)) = (l[2], l[3]);
            it.limb(&[p(bx, by, 6.6, 6.0), p(bx + (bx - ax) * 0.36, by + (by - ay) * 0.5 + 2.0, 5.0, 6.0)], 1);
        }
        it.onto(s, |f| { let c = lit_by(f.n, if f.part == 1 { [44, 34, 52] } else { dark }, 0.25); c.map(|v| v * lerp(0.62, 1.0, near)) });
    }
    // Its fleece: what's under it, and over that locks of it, streaming, the hindmost and the lowest under the rest.
    let mut under = Solid::new(all, s.k);
    under.limb(&[p(-48.0, -6.0, 25.0, 0.0), p(0.0, -8.0, 32.0, 0.0), p(50.0, -6.0, 26.0, 0.0), p(70.0, -12.0, 13.0, 0.0)], 0);
    under.onto(s, |f| lit_by(f.n, [150, 136, 170], 0.0).map(|v| v * 0.6));
    let (rows, long) = (8, 15);
    for i in 0..rows {
        let down = 1.0 - i as f32 / (rows - 1) as f32;
        for j in (0..long).rev() {
            let n = i * 31 + j;
            let along = j as f32 / (long - 1) as f32 + (chance(n, 101) - 0.5) * 0.06;
            // Round its back at the top, and its belly underneath.
            let full = (1.0 - (along * 2.0 - 0.94).powi(2) * 0.42).max(0.2);
            let from = q(lerp(-66.0, 58.0, along), -8.0 + lerp(-32.0, 24.0, down) * full);
            let a = lerp(-0.10, 0.62, down) + (chance(n, 102) - 0.5) * 0.5 + (along - 0.3) * 0.26;
            lock(s, from, a, (28.0 + 16.0 * chance(n, 103)) * k, (5.0 + 2.4 * chance(n, 104)) * k, down);
        }
    }
    // Its face, as black as a coal cellar, with its mouth open.
    let mut head = Solid::new(all, s.k);
    head.limb(&[p(-62.0, -20.0, 20.0, 0.0), p(-80.0, -34.0, 17.0, 8.0)], 0);
    head.limb(&[p(-82.0, -24.0, 12.0, 6.0), p(-98.0, -8.0, 7.4, 6.0), p(-108.0, 1.0, 4.6, 6.0)], 0);
    head.limb(&[p(-80.0, -39.0, 17.0, 10.0), p(-97.0, -32.0, 13.0, 12.0), p(-113.0, -20.0, 9.0, 12.0), p(-120.0, -13.0, 6.4, 12.0)], 0);
    head.onto(s, |f| lit_by(f.n, dark, 0.35));
    s.fill(&Path::of(vec![q(-121.0, -7.0), q(-110.0, -11.0), q(-94.0, -20.0), q(-97.0, -12.0), q(-110.0, -2.0)]), &Map::ID, Paint::Round(q(-98.0, -15.0), 26.0 * k, &[(0.0, [255, 150, 40]), (0.45, [206, 40, 20]), (1.0, [90, 6, 20])]));
    s.fill(&Path::ellipse(q(-120.0, -16.5), 2.6 * k, 1.7 * k), &Map::ID, [18, 4, 18]);
    // What's seen of its neck through its horn: more of the same.
    for i in 0..9 {
        lock(s, q(-74.0 + (i % 3) as f32 * 9.0, -52.0 + i as f32 * 4.4), 0.20 + 0.05 * i as f32, 26.0 * k, 5.4 * k, i as f32 / 9.0);
    }
    // Its horn, from its brow back, down, and round to its cheek: thick, with a ring for every year.
    let mut horn = Solid::new(all, s.k);
    let line: Vec<(f32, f32, f32, f32)> = (0..=160)
        .map(|i| i as f32 / 160.0)
        .map(|t| {
            let a = -2.72 + t * 7.35;
            let r = 27.0 + 5.0 * (t * PI).sin() - 17.0 * t * t;
            p(-59.0 + a.cos() * r * 1.05, -37.0 + a.sin() * r, (14.5 * (1.0 - t).powf(0.72) + 1.2) * (1.0 + 0.030 * (t * 150.0).sin() + 0.030 * (t * 47.0).sin()), 20.0 + t * 26.0)
        })
        .collect();
    horn.limb(&line, 0);
    s.fill(&Path::ribbon(&line.iter().map(|p| (p.0 + 3.0 * k, p.1 + 6.0 * k)).collect::<Vec<_>>(), |t| 28.0 * k * (1.0 - t).powf(0.72)), &Map::ID, faint([8, 3, 22], 0.55));
    let hub = q(-59.0, -37.0);
    horn.onto(s, |f| {
        // Darker in each of its rings, and where it's oldest.
        let a = (f.y - hub.1).atan2(f.x - hub.0);
        let groove = ((a * 17.0 + (f.x - hub.0).hypot(f.y - hub.1) / k * 0.22).sin() - 0.35).max(0.0);
        lit_by(f.n, mix([236, 190, 126], [112, 66, 60], groove * 0.8), 0.6)
    });
    ember(s, q(-95.0, -38.0), 5.4 * k, -0.42);
}

/// A lock of its fleece from `at`, going off `way`, `long` and `wide`: a bend one way and then the other, white over and burning under by `low`.
fn lock(s: &mut Stage, at: P, way: f32, long: f32, wide: f32, low: f32) {
    let (sin, cos) = way.sin_cos();
    let bend = |t: f32| (t * 4.4 - 0.5).sin() * wide * 0.62 * t;
    let line: Vec<P> = (0..=12).map(|i| i as f32 / 12.0).map(|t| (at.0 + cos * long * t - sin * bend(t), at.1 + sin * long * t + cos * bend(t))).collect();
    let thick = |t: f32| wide * 2.0 * (0.62 + 0.9 * t - 1.5 * t.powi(3)).max(0.03);
    let path = Path::ribbon(&line, thick);
    s.fill(&path, &Map::shift(-sin * wide * 0.4, cos * wide * 0.5), faint([10, 4, 26], 0.34));
    sprayed(s, &path, &Map::ID, |x, y| {
        let (x, y) = (x - at.0, y - at.1);
        let t = ((x * cos + y * sin) / long).clamp(0.0, 1.0);
        let c = (-x * sin + y * cos - bend(t)) / thick(t).max(1.0) + 0.5;
        let strand = ((c * 15.0 + t * 3.0).sin() * 0.5 + 0.5) * 0.20;
        let top = along(&[(0.0, [255, 255, 255]), (0.30, [226, 226, 250]), (0.62, [140, 128, 186]), (1.0, [60, 40, 96])], c + strand);
        (mix(mix(top, [255, 112, 30], (c * 1.5 - 0.5).clamp(0.0, 1.0) * lerp(0.25, 1.0, low)), [40, 24, 72], (0.45 - t).max(0.0) * 1.3), 1.0)
    });
}

/// An eye with a fire behind it, a slot across it, and a brow that leans over it by `lean`.
fn ember(s: &mut Stage, at: P, r: f32, lean: f32) {
    let m = Map::turn(lean).then(Map::shift(at.0, at.1));
    s.fill(&Path::ellipse((0.0, 0.0), r * 1.34, r * 1.16), &m, [24, 4, 16]);
    s.fill(&Path::ellipse((0.0, 0.0), r * 1.06, r * 0.92), &m, Paint::Round((at.0, at.1 + r * 0.2), r * 1.2, &[(0.0, HORIZON), (0.45, YELLOW), (0.8, ORANGE), (1.0, FIRE)]));
    s.fill(&Path::ellipse((0.0, r * 0.08), r * 0.66, r * 0.21), &m, [30, 4, 10]);
    s.fill(&Path::svg("M-1.55 -0.30C-0.9 -1.5 0.9 -1.5 1.6 -0.35C0.8 -0.62 -0.6 -0.66 -1.55 -0.30Z").moved(&Map([r, 0.0, 0.0, 0.0, r, 0.0])), &m, [30, 14, 42]);
    s.fill(&Path::circle(at, r * 3.4), &Map::ID, Paint::Round(at, r * 3.4, &[(0.0, lit(ORANGE, -0.35)), (0.35, lit(FIRE, -0.70)), (1.0, [0; 3])]).how(How::Add));
}

/// The toad, all of its legs out, and its throat full of fire.
fn toad(s: &mut Stage, (x, y): P, k: f32) {
    let p = |a: f32, b: f32, r: f32, z: f32| (x + a * k, y + b * k, r * k, z * k);
    let q = |a: f32, b: f32| (x + a * k, y + b * k);
    let all = [x - 135.0 * k, y - 80.0 * k, x + 185.0 * k, y + 100.0 * k];
    let skin = [150, 158, 58];
    let toes = |it: &mut Solid, (a, b): P, way: f32| {
        for t in [-0.75f32, -0.25, 0.25, 0.75] {
            let (c, d) = (a + (way + t).cos() * 16.0, b + (way + t).sin() * 16.0);
            it.limb(&[p(a, b, 3.6, 0.0), p(lerp(a, c, 0.6), lerp(b, d, 0.6), 2.1, 0.0), p(c, d, 3.1, 0.0)], 0);
        }
    };
    let mut far = Solid::new(all, s.k);
    far.limb(&[p(-30.0, 12.0, 10.0, 0.0), p(-70.0, 24.0, 7.4, 0.0), p(-100.0, 8.0, 4.6, 0.0)], 0);
    toes(&mut far, (-102.0, 6.0), PI + 0.2);
    far.limb(&[p(36.0, 8.0, 17.0, 0.0), p(88.0, 6.0, 9.6, 0.0), p(122.0, -16.0, 5.4, 0.0), p(150.0, -10.0, 4.0, 0.0)], 0);
    toes(&mut far, (150.0, -10.0), 0.2);
    far.onto(s, |f| lit_by(f.n, skin, 0.4).map(|v| v * 0.66));
    let mut body = Solid::new(all, s.k);
    body.limb(&[p(-54.0, -8.0, 24.0, 0.0), p(-20.0, -8.0, 35.0, 0.0), p(20.0, -2.0, 34.0, 0.0), p(50.0, 6.0, 20.0, 0.0)], 0);
    // Its brows, and what's poisonous, behind them.
    body.limb(&[p(-66.0, -26.0, 10.0, 14.0), p(-54.0, -33.0, 12.0, 16.0), p(-42.0, -33.0, 8.0, 14.0)], 0);
    body.limb(&[p(-36.0, -28.0, 8.0, 18.0), p(-14.0, -28.0, 11.0, 22.0), p(8.0, -20.0, 7.0, 22.0)], 2);
    body.limb(&[p(38.0, 12.0, 21.0, 24.0), p(88.0, 34.0, 12.0, 24.0), p(120.0, 15.0, 6.4, 24.0), p(156.0, 26.0, 4.4, 24.0)], 0);
    toes(&mut body, (157.0, 26.0), 0.12);
    body.limb(&[p(-26.0, 18.0, 13.0, 24.0), p(-66.0, 44.0, 8.6, 24.0), p(-98.0, 34.0, 5.0, 24.0)], 0);
    toes(&mut body, (-100.0, 33.0), PI + 0.1);
    // Warts: small ones, everywhere there's back, and none of them in a row.
    for i in 0..64u32 {
        let (a, b) = (lerp(-30.0, 78.0, chance(i, 111)), lerp(-36.0, 14.0, chance(i, 112).powf(1.3)));
        let r = 1.3 + 3.0 * chance(i, 113).powi(2);
        let up = (1.0 - ((a - 8.0) / 62.0).powi(2) - ((b + 6.0) / 36.0).powi(2)).max(0.0).sqrt();
        if up > 0.1 {
            body.ball((x + a * k, y + b * k), r * k, (34.0 * up - r * 0.45) * k, 2);
        }
    }
    body.onto(s, |f| {
        let blotch = smooth((fog(f.x / k + 40.0, f.y / k + 90.0, 26.0, 22.0) - 0.50) * 7.0);
        let c = if f.n[1] > 0.45 { [226, 200, 150] } else { mix(skin, [78, 74, 44], blotch * 0.8) };
        lit_by(f.n, if f.part == 2 { mix(c, [206, 176, 96], 0.55) } else { c }, 0.55)
    });
    // Its throat, blown up as far as it goes, and lit from inside.
    let sac = q(-62.0, 15.0);
    let r = 25.0 * k;
    sprayed(s, &Path::ellipse(sac, r * 1.08, r), &Map::ID, |u, v| {
        let (a, b) = ((u - sac.0) / r, (v - sac.1) / r);
        let far = a.hypot(b);
        let vein = (1.0 - ((fog(u / k, v / k, 13.0, 13.0) - 0.5) * 9.0).abs()).max(0.0) * 0.45;
        let c = along(&[(0.0, HORIZON), (0.30, YELLOW), (0.62, ORANGE), (0.86, FIRE), (1.08, [96, 14, 26])], far * 0.9 + (0.30 - b * 0.30) * 0.5);
        let hard = (1.0 - ((a - 0.30).hypot(b + 0.44) / 0.24)).clamp(0.0, 1.0);
        (mix(mix(c, [170, 34, 14], vein * far), [255, 255, 255], hard * 0.8), 1.0)
    });
    s.fill(&Path::circle(sac, r * 2.0), &Map::ID, Paint::Round(sac, r * 2.0, &[(0.0, lit(FIRE, -0.72)), (0.5, lit(FIRE, -0.80)), (1.0, [0; 3])]).how(How::Add));
    // A mouth as wide as its head, and the lip over it.
    let mouth: Vec<P> = [(-82.0, -3.0), (-72.0, -1.0), (-58.0, 0.5), (-42.0, -2.0), (-29.0, -8.0), (-24.0, -14.0)].map(|(a, b)| q(a, b)).to_vec();
    s.fill(&Path::ribbon(&mouth, |t| (3.6 - 2.0 * t) * k), &Map::ID, [34, 10, 20]);
    s.fill(&Path::ribbon(&mouth, |t| (1.5 - 0.9 * t) * k), &Map::shift(0.0, -2.6 * k), faint([214, 206, 128], 0.75));
    s.fill(&Path::ellipse(q(-76.0, -14.0), 1.5 * k, 1.0 * k), &Map::ID, [24, 14, 20]);
    ember(s, q(-60.0, -28.0), 7.6 * k, -0.20);
}

/// The goose again, but going.
fn fleeing(s: &mut Stage, (x, y): P, k: f32) {
    let p = |a: f32, b: f32, r: f32, z: f32| (x + a * k, y + b * k, r * k, z * k);
    let wing = |s: &mut Stage, back: bool| {
        let root = (x + if back { 8.0 } else { 0.0 } * k, y - 12.0 * k);
        for (n, long, wide, pale) in [(9, 118.0f32, 20.0f32, 0.0f32), (8, 58.0, 17.0, 0.9)] {
            for i in 0..n {
                let j = i as f32 / (n - 1) as f32;
                let a = lerp(-0.10, -1.92, j) - if back { 0.25 } else { 0.0 };
                let from = (root.0 + lerp(26.0, -16.0, j) * k, root.1 - 10.0 * (j * PI).sin() * k);
                let l = long * (0.72 + 0.34 * j) * k * if back { 0.86 } else { 1.0 };
                blade(s, from, (from.0 + a.cos() * l, from.1 + a.sin() * l), wide * k, 1.0, 0.34, pale);
            }
        }
    };
    wing(s, true);
    let mut body = Solid::new([x - 170.0 * k, y - 80.0 * k, x + 130.0 * k, y + 60.0 * k], s.k);
    body.limb(&[p(-34.0, -2.0, 20.0, 0.0), p(4.0, 2.0, 28.0, 0.0), p(48.0, 0.0, 17.0, 0.0), p(82.0, -8.0, 4.0, 0.0)], 0);
    body.limb(&[p(-36.0, -4.0, 18.0, 0.0), p(-74.0, -16.0, 9.6, 0.0), p(-112.0, -20.0, 8.6, 0.0), p(-124.0, -22.0, 11.0, 4.0), p(-132.0, -20.0, 9.0, 4.0)], 0);
    body.limb(&[p(-138.0, -23.0, 6.0, 4.0), p(-158.0, -25.0, 2.8, 4.0)], 1);
    body.limb(&[p(-136.0, -14.0, 4.6, 2.0), p(-153.0, -8.0, 2.2, 2.0)], 1);
    body.limb(&[p(58.0, 12.0, 5.0, 8.0), p(92.0, 14.0, 3.2, 8.0), p(108.0, 20.0, 5.0, 8.0)], 1);
    body.onto(s, |f| lit_by(f.n, if f.part == 1 { [255, 138, 22] } else { [238, 242, 252] }, 0.5));
    wing(s, false);
    ember(s, (x - 126.0 * k, y - 25.0 * k), 4.6 * k, -0.2);
}

/// All of one side of the van.
fn flank_goes(goes: &mut Vec<Go>, laps: &mut Vec<usize>, small: bool) {
    // What comes into the picture first is painted first: its nose, whoever's driving, and what it goes on.
    goes.push(Go::Do(|s, job| { coat(s, [0.0, 0.0, FORE, 480.0], paint_of(job.who)); licks(s) }));
    goes.push(Go::Do(|s, _| cab(s)));
    goes.push(Go::Do(|s, job| skirts(s, job.who, paint_of(job.who), true)));
    laps.push(goes.len());
    let painted: fn(f32, f32) -> f32 = |x, y| {
        if x > 540.0 && x < 1900.0 && y > 44.0 && y < 310.0 {
            return 1.0;
        }
        let rough = (fog(x, y, 200.0, 200.0) - 0.5) * 30.0;
        smooth(((x - 452.0 + rough) / 60.0).min((1990.0 - x + rough) / 60.0).min((y - 8.0 + rough * 0.4) / 26.0).min((388.0 - y + rough * 0.6) / 44.0))
    };
    // And the rest a length at a time, all of each, the way they come: up to its name, its name, and what's after that.
    for (n, [from, to]) in LENGTHS.into_iter().enumerate() {
        let parts = ((to - from) / 170.0).round().max(1.0) as usize;
        for i in 0..parts {
            let part = |i: usize| (lerp(from, to, i as f32 / parts as f32) / 3.0).round() * 3.0;
            let x = [part(i), part(i + 1)];
            goes.extend([Go::Sky(x, [0.0, LEVEL]), Go::Ground(x, [LEVEL, 352.0]), Go::Ground(x, [352.0, 400.0])]);
        }
        goes.extend((0..5).map(|n| Go::Bank([from, to], n)));
        if n == 0 {
            goes.push(Go::Metal([from, 0.0, 552.0, 393.0], painted));
        }
        let to = if n == 2 { goes.push(Go::Metal([1890.0, 0.0, LONG, 393.0], painted)); 1890.0 } else { to };
        let from = if n == 0 { 552.0 } else { from };
        goes.extend([Go::Metal([from, 0.0, to, 46.0], painted), Go::Metal([from, 309.0, to, 393.0], painted)]);
        // Whoever's running away's in an order of their own; and there's always room.
        match n {
            0 if !small => goes.push(Go::Do(|s, job| running(s, job, 0))),
            1 => {
                goes.push(Go::Do(|s, job| { let (at, cap) = place_of(Work::Flank, job.small); shaded(s, &hers(), at, cap) }));
                goes.extend([Go::Cut(|_| hers()), Go::Name(Work::Flank)]);
            }
            2 if !small => goes.extend([Go::Do(|s, job| running(s, job, 1)), Go::Do(|s, job| running(s, job, 2))]),
            _ => {}
        }
        goes.push(Go::Do(|s, job| skirts(s, job.who, paint_of(job.who), job.small)));
        laps.push(goes.len());
    }
}

fn running(s: &mut Stage, job: &Job, i: usize) {
    let at = [(618.0f32, 240.0f32), (1392.0, 252.0), (1640.0, 224.0)][i % 3];
    let k = if i == 0 { 0.62 } else { 0.92 };
    match ((chance(Work::Flank.out_there(job), 87) * 3.0) as usize + i) % 3 {
        0 => ram(s, (at.0 + 14.0, LEVEL - 40.0 * k), k),
        // It's a low thing beside the other two, so there's more of it.
        1 => toad(s, (at.0 - 12.0, LEVEL - 44.0 * k * 1.28), k * 1.28),
        _ => fleeing(s, (at.0 + 10.0, at.1 - 60.0), k * 0.96),
    }
}

/// What's below: the sill, and her stripes along it; the arches; the dark under all of it, and the road.
fn skirts(s: &mut Stage, who: u32, paint: Rgb, small: bool) {
    if !small {
        pinstripe(s, &(0..=60).map(|i| (lerp(452.0, LONG - 16.0, i as f32 / 60.0), 18.0)).collect::<Vec<_>>(), 1.0, 1.0);
        pinstripe(s, &(0..=60).map(|i| (lerp(470.0, LONG - 16.0, i as f32 / 60.0), 378.0)).collect::<Vec<_>>(), 1.0, 1.0);
        for x in [848.0f32, 1290.0, 1700.0] {
            s.fill(&Path::rect(x, 0.0, 2.2, SILL), &Map::ID, faint([0, 0, 6], 0.7));
            s.fill(&Path::rect(x + 2.2, 0.0, 1.2, SILL), &Map::ID, faint([255, 236, 246], 0.32));
        }
        // Everybody's van has a name.
        let w = word(&SIGNED, t::HARROWGATE_VAN.t(), 0.02);
        let cap = 17.0;
        let m = Map::turn(-0.03).then(Map::shift(MIDDLE - 104.0, 337.0));
        let path = w.path().moved(&put(0.0, 0.0, cap, 0.0));
        s.fill(&path, &m.then(Map::shift(1.0, 1.6)), faint([4, 0, 10], 0.7));
        s.fill(&path, &m, MINT);
        s.fill(&Path::ribbon(&[(-6.0, cap + 9.0), (w.wide * cap * 0.4, cap + 6.0), (w.wide * cap + 26.0, cap + 7.0)], |k| 3.0 * (1.0 - k) * (k * 9.0).min(1.0) + 0.4), &m, MINT);
        s.fill(&Path::rect(NOSE - 40.0, 0.0, LONG, 6.0), &Map::ID, Paint::Along((0.0, 0.0), (0.0, 6.0), &CHROME));
    }
    s.fill(&Path::rect(0.0, SILL + 10.0, LONG, 90.0), &Map::ID, Paint::Along((0.0, SILL + 10.0), (0.0, 480.0), &[(0.0, [0, 0, 2]), (0.55, [5, 3, 10]), (0.75, [30, 16, 34]), (1.0, [52, 24, 38])]));
    s.fill(&Path::rect(136.0, SILL - 4.0, LONG, 15.0), &Map::ID, Paint::Along((0.0, SILL - 4.0), (0.0, SILL + 11.0), &CHROME));
    for x in axles(who) {
        let arch = Path::circle((x, AXLE), WHEEL + 17.0);
        s.fill(&Path::circle((x, AXLE), WHEEL + 25.0), &Map::ID, Paint::Along((0.0, AXLE - 116.0), (0.0, AXLE), &[(0.0, lit(paint, 0.75)), (0.10, lit(paint, 0.25)), (0.6, lit(paint, -0.3)), (1.0, lit(paint, -0.6))]));
        s.fill(&arch, &Map::ID, [2, 1, 5]);
    }
    // Its tail: a lamp and a bumper.
    let end = LONG;
    s.fill(&Path::rect(end - 7.0, 0.0, 7.0, SILL), &Map::ID, Paint::Along((end - 7.0, 0.0), (end, 0.0), &[(0.0, lit(paint, 0.1)), (0.4, lit(paint, 0.7)), (1.0, lit(paint, -0.6))]));
    s.fill(&Path::round(end - 30.0, 268.0, 22.0, 74.0, 7.0), &Map::ID, Paint::Along((0.0, 268.0), (0.0, 342.0), &[(0.0, [255, 90, 70]), (0.2, [236, 20, 24]), (0.58, [150, 6, 14]), (0.62, [255, 160, 40]), (1.0, [190, 80, 6])]));
    s.fill(&Path::round(end - 74.0, 352.0, 74.0, 36.0, 7.0), &Map::ID, Paint::Along((0.0, 352.0), (0.0, 388.0), &CHROME));
}

/// A wheel of its, gone `far` along the road; `quick` is how much of a turn it makes while the shutter's open.
fn wheel(s: &mut Stage, x: f32, far: f32, quick: f32) {
    let at = (x, AXLE);
    let m = Map::shift(x, AXLE);
    let disc = |r: f32| Path::sided((0.0, 0.0), r, 64, 0.0);
    s.fill(&disc(WHEEL), &m, Paint::Round((x - 20.0, AXLE - 40.0), WHEEL * 1.7, &[(0.0, [44, 40, 54]), (0.5, [20, 18, 26]), (1.0, [6, 5, 10])]));
    if s.small() {
        s.fill(&disc(WHEEL * 0.62), &m, [196, 206, 230]);
        s.fill(&disc(WHEEL * 0.26), &m, [40, 36, 56]);
        return;
    }
    s.fill(&Path::ring((0.0, 0.0), WHEEL * 0.79, 2.6, 0.0, TAU), &m, [236, 236, 240]);
    let r = WHEEL * 0.66;
    s.fill(&disc(r + 3.0), &m, [8, 7, 14]);
    s.fill(&disc(r), &m, Paint::Along((x - r * 0.4, AXLE - r), (x + r * 0.4, AXLE + r), &CHROME));
    s.fill(&disc(r * 0.88), &m, Paint::Along((x + r * 0.3, AXLE + r * 0.88), (x - r * 0.3, AXLE - r * 0.88), &CHROME));
    // Five slots, the way they were cast; too quick to count, they're a ring.
    let turn = far / WHEEL;
    let slots = (0..5).fold(Path::default(), |all, i| all.and(Path::ring((0.0, 0.0), r * 0.56, r * 0.34, i as f32 / 5.0 * TAU - 0.40, i as f32 / 5.0 * TAU + 0.40)));
    if quick > 0.5 {
        s.fill(&Path::ring((0.0, 0.0), r * 0.56, r * 0.34, 0.0, TAU), &m, faint([8, 6, 14], 0.64));
    } else {
        let n = ((quick * 40.0) as usize).clamp(1, 6);
        for i in 0..n {
            s.fill(&slots, &Map::turn(-turn + quick * i as f32 / n as f32).then(m), faint([8, 6, 14], if n == 1 { 1.0 } else { 1.6 / n as f32 }));
        }
    }
    s.fill(&disc(r * 0.30), &m, [12, 10, 20]);
    s.fill(&disc(r * 0.27), &m, Paint::Round((at.0 - 4.0, at.1 - 6.0), r * 0.36, &[(0.0, [255, 255, 255]), (0.4, [186, 198, 226]), (0.7, [60, 64, 100]), (1.0, [214, 190, 190])]));
}

/// Who's looking out of it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Inside {
    Rat,
    Crab,
    Two,
    Nobody,
}

/// The porthole, its middle at `at`: a light on, and somebody against it.
fn porthole(s: &mut Stage, at: P, who: Inside, air: &Air) {
    let r = 58.0;
    let m = Map::shift(at.0, at.1);
    let c = air.cue;
    let disc = |r: f32| Path::sided((0.0, 0.0), r, 72, 0.0);
    s.fill(&disc(r), &m, Paint::Round((at.0 + 4.0, at.1 - 26.0), r * 1.9, &[(0.0, [255, 250, 220]), (0.25, [255, 214, 110]), (0.62, [240, 130, 40]), (1.0, [120, 36, 30])]));
    let ink = [20, 8, 22];
    let nod = 8.0 * c.kick;
    let clipped = |s: &mut Stage, path: &Path| {
        // Nothing of it's outside the glass.
        let path = path.moved(&m);
        s.each(&path, &Map::ID, How::Over, |x, y| (ink, (r - (x - at.0).hypot(y - at.1) + 0.5).clamp(0.0, 1.0)));
    };
    // A rat from the side, its nose to the left; `side` turns it round.
    let head = |x: f32, y: f32, tilt: f32, size: f32, side: f32| {
        let mut path = Path::svg("M-40 10C-34 2 -14 -14 4 -19C20 -22 31 -12 31 3C31 17 18 24 2 22C-14 21 -32 18 -40 14Z").and(Path::circle((-40.0, 11.0), 4.6));
        path = path.and(Path::circle((13.0, -23.0), 13.5)).and(Path::circle((29.0, -14.0), 9.0));
        for (a, b) in [(-60.0, 2.0), (-62.0, 14.0), (-56.0, 25.0)] {
            path = path.and(Path::ribbon(&[(-28.0, 12.0), (a, b)], |k| 1.7 - 1.1 * k));
        }
        path.moved(&Map([side * size, 0.0, 0.0, 0.0, size, 0.0])).moved(&Map::turn(tilt).then(Map::shift(x, y))).and(Path::ellipse((x + side * 14.0 * size, y + 52.0 * size), 27.0 * size, 38.0 * size))
    };
    match who {
        Inside::Rat => clipped(s, &head(2.0, 4.0 + nod, -0.18 * c.kick, 1.0, 1.0)),
        Inside::Crab => {
            let y = 24.0 + nod * 0.7;
            let snap = 0.5 * c.snap;
            let mut path = Path::ellipse((0.0, y), 32.0, 20.0);
            for side in [-1.0f32, 1.0] {
                path = path.and(Path::ribbon(&[(side * 11.0, y - 14.0), (side * 13.0, y - 34.0)], |_| 4.0)).and(Path::circle((side * 13.0, y - 37.0), 6.4));
                let claw = Path::ring((0.0, 0.0), 9.0, 10.0, 0.35 + snap, TAU - 0.35 - snap * 0.2);
                path = path.and(Path::ribbon(&[(side * 28.0, y), (side * 44.0, y - 12.0)], |_| 6.0)).and(claw.moved(&Map::turn(-FRAC_PI_2 + side * 0.3).then(Map::shift(side * 44.0, y - 26.0))));
            }
            clipped(s, &path);
        }
        Inside::Two => {
            for (side, on) in [(-1.0f32, c.beat.is_multiple_of(2)), (1.0, !c.beat.is_multiple_of(2))] {
                // Whoever's turn it is leans in, and has its hands up.
                let lean = if on { out(c.far * 4.0) * (1.0 - smooth((c.far - 0.6) * 2.5)) } else { 0.0 };
                let x = side * (31.0 - 5.0 * lean);
                let mut path = head(x, 6.0 - 4.0 * lean, side * 0.12 * lean, 0.66, side);
                path = path.and(Path::ribbon(&[(x + side * 4.0, 36.0), (x - side * 12.0, 40.0 - 14.0 * lean), (x - side * 18.0, 30.0 - 34.0 * lean)], |_| 5.0));
                clipped(s, &path);
            }
        }
        Inside::Nobody => {
            // Only its lamp, swinging with the road; and the ears of whoever's ducked under it, who can't keep still either.
            let up = 27.0 * c.kick;
            let top = Path::ellipse((-4.0, 74.0 - up), 30.0, 26.0).and(Path::circle((-25.0, 52.0 - up), 13.0)).and(Path::circle((17.0, 52.0 - up), 13.0));
            clipped(s, &top);
            let a = 0.3 * ((c.t % std::f64::consts::TAU) as f32 * 5.0).sin();
            let end = (a.sin() * 44.0, -58.0 + a.cos() * 44.0);
            clipped(s, &Path::ribbon(&[(0.0, -60.0), end], |_| 2.0).and(Path::of(vec![(end.0 - 6.0, end.1), (end.0 + 6.0, end.1), (end.0 + 17.0, end.1 + 14.0), (end.0 - 17.0, end.1 + 14.0)])));
            s.glow.spot((at.0 + end.0, at.1 + end.1 + 16.0), 36.0, light(HORIZON, 0.9));
        }
    }
    // Its glass, and its ring.
    s.fill(&Path::of(vec![(-30.0, -48.0), (-14.0, -56.0), (-44.0, 34.0), (-55.0, 14.0)]), &m, faint([255, 255, 255], 0.20));
    s.each(&Path::ring((0.0, 0.0), r + 7.0, 15.0, 0.0, TAU), &m, How::Over, |x, y| {
        let a = (y - at.1).atan2(x - at.0);
        let k = ((a + 2.1).cos() * 0.5 + 0.5) * 0.75 + ((a * 3.0).cos() * 0.5 + 0.5) * 0.25;
        (along(&[(0.0, [20, 18, 36]), (0.3, [84, 92, 128]), (0.55, [186, 196, 222]), (0.75, [255, 255, 255]), (1.0, [226, 234, 250])], k), 1.0)
    });
    for i in 0..8 {
        let a = i as f32 / 8.0 * TAU + 0.2;
        let p = (at.0 + a.cos() * (r + 7.0), at.1 + a.sin() * (r + 7.0));
        s.fill(&Path::circle(p, 2.8), &Map::ID, [22, 20, 38]);
        s.fill(&Path::circle((p.0 - 0.5, p.1 - 0.6), 1.3), &Map::ID, [240, 246, 255]);
    }
    s.glow.spot(at, 96.0, light([255, 150, 60], 0.10 + 0.16 * c.kick));
}

/// The van's times, from when its ident begins; and how fast it goes before it brakes, while its name's up, and as it leaves.
const CUT: f32 = 1.35;
const BRAKES: f32 = 0.62;
const SLOW: f32 = BRAKES + frames(12.0);
const LEAVES: f32 = 2.14;
const FAST: f32 = 1500.0;
const CRAWL: f32 = 104.0;
const AWAY: f32 = 2300.0;

/// Where its nose is.
fn driven(at: f32) -> f32 {
    // Its name's middle is in the picture's, halfway through the crawl.
    let crawls = |t: f32| 320.0 - MIDDLE - CRAWL * (t - (SLOW + LEAVES) * 0.5);
    if at < BRAKES {
        crawls(SLOW) + (FAST + CRAWL) * 0.5 * (SLOW - BRAKES) + FAST * (BRAKES - at)
    } else if at < SLOW {
        let left = SLOW - at;
        crawls(SLOW) + CRAWL * left + (FAST - CRAWL) * left * left / (2.0 * (SLOW - BRAKES))
    } else if at < LEAVES {
        crawls(at)
    } else {
        let t = at - LEAVES;
        let long = 0.50;
        let on = t.min(long);
        crawls(LEAVES) - CRAWL * t - (AWAY - CRAWL) * (on * on / (2.0 * long) + (t - on))
    }
}

// --- Words ----------------------------------------------------------------------------------------------------------------------------------

/// Something painted on its own, with nothing where there's no paint: where its corner is (units), and its colors and how much of each, one to a
/// pixel of the picture.
struct Decal {
    x: f32,
    y: f32,
    w: usize,
    h: usize,
    px: Vec<[u8; 4]>,
}

impl Decal {
    /// What's in `room` within the box, where `there` was painted in the same places in white on black.
    fn cut(room: &Stage, there: &Stage, [x, y, right, low]: [f32; 4]) -> Decal {
        let k = room.k;
        let (x0, y0) = (((x * k).max(0.0) as usize).min(room.w), ((y * k).max(0.0) as usize).min(room.h));
        let (w, h) = (((right * k) as usize).min(room.w).saturating_sub(x0), ((low * k) as usize).min(room.h).saturating_sub(y0));
        let (from, much) = (room.pixels().as_chunks::<4>().0, there.pixels().as_chunks::<4>().0);
        let px = (0..w * h).map(|i| (y0 + i / w.max(1)) * room.w + x0 + i % w.max(1)).map(|i| [from[i][0], from[i][1], from[i][2], much[i][1]]).collect();
        Decal { x: x0 as f32 / k, y: y0 as f32 / k, w, h, px }
    }

    /// What `draw` draws, whatever it's on: drawn on black and on white, and what's the same on both is what it is.
    fn lifted(s: &Stage, [x, y, right, low]: [f32; 4], mut draw: impl FnMut(&mut Stage)) -> Decal {
        let mut on = |c: u8| {
            let mut room = Stage::new(s.w, s.h);
            room.ground([c; 3]);
            draw(&mut room);
            room
        };
        let (black, white) = (on(0), on(255));
        let mut all = Decal::cut(&black, &white, [x, y, right, low]);
        for p in &mut all.px {
            // The green of it on white, less what it is on black, is how much of the white's left.
            let a = 255 - u32::from(p[3].saturating_sub(p[1]));
            *p = [0, 1, 2, 3].map(|c| if c == 3 { a as u8 } else { (u32::from(p[c]) * 255 / a.max(1)).min(255) as u8 });
        }
        all
    }

    /// All of it as it is, and so far from where it was.
    fn over(&self, s: &mut Stage, (dx, dy): P) {
        let (w, h, k) = (s.w, s.h, s.k);
        let (x0, y0) = (((self.x + dx) * k).round() as i32, ((self.y + dy) * k).round() as i32);
        let (a, b) = (x0.clamp(0, w as i32) as usize, (x0 + self.w as i32).clamp(0, w as i32) as usize);
        if a >= b {
            return;
        }
        let from = (a as i32 - x0) as usize;
        let px = s.pixels_mut().as_chunks_mut::<4>().0;
        for (j, row) in self.px.chunks_exact(self.w).enumerate() {
            let y = y0 + j as i32;
            if y < 0 || y >= h as i32 {
                continue;
            }
            let (row, out) = (&row[from..][..b - a], &mut px[y as usize * w..][a..b]);
            // Four at a time, which is as many as are worked out at once; and then what's left over.
            let ((fours, last), (outs, ends)) = (row.as_chunks::<4>(), out.as_chunks_mut::<4>());
            for (p, o) in fours.iter().zip(outs) {
                if p.iter().all(|p| p[3] == 0) {
                    continue;
                }
                let much: [u16; 16] = std::array::from_fn(|i| u16::from(p[i / 4][3]) + u16::from(p[i / 4][3] >> 7));
                let (p, o) = (p.as_flattened(), o.as_flattened_mut());
                for ((o, p), a) in o.iter_mut().zip(p).zip(&much) {
                    *o = ((u16::from(*o) * (256 - a) + u16::from(*p) * a) >> 8) as u8;
                }
                (0..4).for_each(|i| o[i * 4 + 3] = 255);
            }
            for (p, o) in last.iter().zip(ends) {
                let a = u16::from(p[3]) + u16::from(p[3] >> 7);
                *o = std::array::from_fn(|c| if c == 3 { 255 } else { ((u16::from(o[c]) * (256 - a) + u16::from(p[c]) * a) >> 8) as u8 });
            }
        }
    }

    /// It, as much at each place as `much` says.
    fn onto(&self, s: &mut Stage, much: impl Fn(f32, f32) -> f32) {
        let (w, h, k) = (s.w, s.h, s.k);
        let (x0, y0) = ((self.x * k).round() as usize, (self.y * k).round() as usize);
        let px = s.pixels_mut().as_chunks_mut::<4>().0;
        for (j, row) in self.px.chunks_exact(self.w.max(1)).enumerate() {
            let y = y0 + j;
            if y >= h {
                break;
            }
            let v = (y as f32 + 0.5) / k;
            for (i, p) in row.iter().enumerate() {
                if p[3] == 0 || x0 + i >= w {
                    continue;
                }
                let a = (f32::from(p[3]) * much((x0 + i) as f32 / k, v) * (256.0 / 255.0)) as i32;
                if a > 0 {
                    let out = &mut px[y * w + x0 + i];
                    (0..3).for_each(|c| out[c] = ((i32::from(out[c]) * (256 - a) + i32::from(p[c]) * a + 128) >> 8) as u8);
                }
            }
        }
    }
}

impl Decal {
    /// How much of it's on at a place when it's sprayed in three goes, one way and the other, each as far on as `goes` says: each is as wide as a
    /// third of it, and runs into the next.
    fn gone_over(&self, x: f32, y: f32, goes: [f32; 3]) -> f32 {
        let v = (y - self.y) / (480.0 - self.y).max(1.0) * 3.0 - 0.5;
        let of = |n: usize| (1.0 - (v - n as f32).abs()).clamp(0.0, 1.0);
        let (a, b, c) = (if v < 0.0 { 1.0 } else { of(0) }, of(1), if v > 2.0 { 1.0 } else { of(2) });
        a * passing(x, 0.0, 540.0, goes[0]) + b * passing(x, 540.0, 0.0, goes[1]) + c * passing(x, 0.0, 540.0, goes[2])
    }
}

/// How far a pass of the spray gun has got at `x`, on its way from `from` to `to`, `k` of the way: soft in front.
fn passing(x: f32, from: f32, to: f32, k: f32) -> f32 {
    let soft = 70.0;
    let way = (to - from).signum();
    let front = from - way * soft + (to - from + way * soft * 2.0) * k;
    ((front - x) * way / soft + 0.5).clamp(0.0, 1.0)
}

/// Where the paint's to go for a title: every letter as big and as narrow as she has it, the first and the last hanging below the line. In lines,
/// if it's long; the box is `wide` and its capitals no taller than `cap`. How tall the lines are, and how far each goes down from the first.
struct Lettering {
    lines: Vec<(Path, f32, f32)>,
    cap: f32,
    pitch: f32,
}

fn lettering(text: &str, wide: f32, cap: f32, least: f32) -> Lettering {
    let text = text.trim().to_uppercase();
    let cast = look::cast_for(&text, &BOLD);
    // Hers are squeezed; letters she'd have to copy out of a book are left as they are.
    let (thin, big) = if std::ptr::eq(cast, &BOLD) { (0.72, 1.36) } else { (0.92, 1.0) };
    let of = |text: &str| -> (Path, f32) {
        let w = word(cast, text, 0.05);
        let n = w.letters.len();
        let (mut all, mut push) = (Path::default(), 0.0);
        for (i, l) in w.letters.iter().enumerate() {
            let k = if (i == 0 || i + 1 == n) && n > 2 { big } else { 1.0 };
            all = all.and(l.path.moved(&Map([thin * k, 0.0, l.x * thin + push, 0.0, k, 0.0])));
            push += l.wide * thin * (k - 1.0);
        }
        (all, (w.wide * thin + push).max(0.3))
    };
    let (path, w) = of(&text);
    let one = (wide / w).min(cap);
    if one >= least || !text.contains(char::is_whitespace) {
        if one >= least * 0.55 {
            return Lettering { lines: vec![(path, w, 0.0)], cap: one, pitch: one };
        }
        let (cut, _) = look::fitted(cast, &text, least * 0.55, least * 0.55, wide / thin, 0.05);
        return Lettering { lines: vec![(cut.path().moved(&Map::scale(thin, 1.0)), cut.wide * thin, 0.0)], cap: least * 0.55, pitch: least };
    }
    // Two lines, as near one length as they go; and if they're still too long, smaller.
    let words: Vec<&str> = text.split_whitespace().collect();
    let best = (1..words.len()).map(|i| (words[..i].join(" "), words[i..].join(" "))).min_by_key(|(a, b)| a.chars().count().max(b.chars().count()));
    let Some((a, b)) = best else { return Lettering { lines: Vec::new(), cap, pitch: cap } };
    let two = [of(&a), of(&b)];
    let cap = (wide / two[0].1.max(two[1].1)).min(cap * 0.80);
    let pitch = cap * 1.62;
    if cap < least * 0.45 {
        let two = [&a, &b].map(|t| look::fitted(cast, t, least * 0.45, least * 0.45, wide / thin, 0.05).0);
        let lines = two.iter().enumerate().map(|(i, w)| (w.path().moved(&Map::scale(thin, 1.0)), w.wide * thin, i as f32)).collect();
        return Lettering { lines, cap: least * 0.45, pitch: least * 0.8 };
    }
    let [a, b] = two;
    Lettering { lines: vec![(a.0, a.1, 0.0), (b.0, b.1, 1.0)], cap, pitch }
}

/// The song's lines, painted: the cloud they're on, and what's on it.
struct Painted {
    of: String,
    words: Lettering,
    cloud: Decal,
    title: Option<Decal>,
    rest: Option<Decal>,
    /// Where the line in the title's steel is, for the gun to go along above it and then below; and the title's ends.
    levels: Vec<f32>,
    ends: [f32; 2],
    /// Where the white goes.
    touches: Vec<P>,
}

/// Where a song's lines are, from their left; and how far they go, short of the door.
const CREDITS: f32 = SAFE[0] + 2.0;
const CREDITS_WIDE: f32 = 412.0;

/// The night, sprayed on for a song's lines to be read on, from `from` down and as far across as `right`: and nothing at its edges but specks.
fn night(s: &Stage, from: f32, right: f32) -> Decal {
    let (mut room, mut there) = (Stage::new(s.w, s.h), Stage::new(s.w, s.h));
    room.ground([13, 6, 26]);
    there.ground([0, 0, 0]);
    wash::<3, _>(&mut room, [0.0, (from - 30.0).max(0.0), right + 12.0, 480.0], |x, y| {
        let n = fog(x + 50.0, y, 330.0, 170.0);
        (blend(rgb([13, 5, 26]), rgb([66, 20, 84]), ((n - 0.42) * 2.2).clamp(0.0, 1.0) * ((y - from) / 60.0).clamp(0.0, 1.0) * (1.0 - ((y - from - 40.0) / 90.0).clamp(0.0, 1.0) * 0.8)), 1.0)
    });
    let (w, k) = (there.w, there.k);
    for (i, p) in there.pixels_mut().as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (x, y) = ((i % w) as f32 / k, (i / w) as f32 / k);
        if y < from - 30.0 || x > right {
            continue;
        }
        let rough = (fog(x, y, 170.0, 130.0) - 0.5) * 64.0;
        let a = smooth(((y - from + rough * 0.7) / 40.0).min((right - 44.0 - x + rough) / 74.0).min((x + 26.0 + rough) / 30.0).min((488.0 - y + rough * 0.3) / 24.0)) * 0.93;
        let a = if a > 0.01 && a < 0.92 { (a + (speck(i % w, i / w) - 0.5) * 0.85 * (4.0 * a * (1.0 - a))).clamp(0.0, 1.0) } else { a };
        *p = [(a * 255.0) as u8; 4];
    }
    Decal::cut(&room, &there, [0.0, (from - 30.0).max(0.0), right, 480.0])
}

fn painted(s: &Stage, lines: &Lines, key: String) -> Painted {
    let words = lettering(lines.title, CREDITS_WIDE, 38.0, 19.0);
    let two = words.lines.len() > 1;
    let top = FOOT - words.cap - if two { words.pitch } else { 0.0 };
    let (mut touches, mut levels, mut right) = (Vec::new(), Vec::new(), CREDITS);
    let cap = words.cap;
    for (path, wide, n) in &words.lines {
        let y = top + n * words.pitch;
        let [l, _, r, _] = path.moved(&put(CREDITS, y, cap, 0.0)).bounds();
        if l > r {
            continue;
        }
        levels.push(y + cap * 0.55);
        right = right.max(CREDITS + wide * cap);
        touches.extend([(l + cap * 0.05, y + cap * 0.04), (r - cap * 0.10, y + cap * 0.05)]);
    }
    touches.truncate(4);
    if touches.len() > 2 {
        touches.remove(1);
        touches.remove(1);
    }
    Painted { of: key, cloud: night(s, top - 48.0, 516.0), words, title: None, rest: None, levels, ends: [CREDITS, right], touches }
}

impl Painted {
    /// The next of it, once there's the cloud; or `all` that's left. It's a picture's work each, and there's time before it's wanted.
    fn more(&mut self, s: &Stage, lines: &Lines, all: bool) {
        if self.title.is_none() {
            self.title = Some(titled(s, &self.words));
            if !all {
                return;
            }
        }
        if self.rest.is_none() {
            self.rest = Some(by_hand(s, lines));
        }
    }
}

/// How low a song's title is: what's by hand is under it.
const FOOT: f32 = SAFE[3] - 50.0;

/// The title of a song: steel, and what it is melted.
fn titled(s: &Stage, words: &Lettering) -> Decal {
    let (mut room, mut there) = (Stage::new(s.w, s.h), Stage::new(s.w, s.h));
    room.ground([13, 6, 26]);
    there.ground([0, 0, 0]);
    let cap = words.cap;
    let top = FOOT - cap - if words.lines.len() > 1 { words.pitch } else { 0.0 };
    for (path, _, n) in &words.lines {
        let y = top + n * words.pitch;
        let path = path.moved(&put(CREDITS, y, cap, 0.0));
        // Her thin strokes are too thin for a television, so it's fatter than it was cut: and it's that much of it that catches the light.
        let fat = (cap * 0.034).clamp(0.5, 1.2);
        let whole = [(0.0, 0.0), (2.0, 0.0), (1.0, -0.8), (1.0, 0.8)].into_iter().fold(Path::default(), |all, (x, y)| all.and(path.moved(&Map::shift(x * fat, y * fat))));
        let [l, t, r, b] = whole.bounds();
        if l > r {
            continue;
        }
        there.fill(&whole, &Map::shift(-1.2, 1.8), [255; 3]);
        there.fill(&whole, &Map::ID, [255; 3]);
        room.fill(&Path::rect(l - 4.0, t - 4.0, r - l + 8.0, b - t + 10.0), &Map::ID, [6, 2, 12]);
        let down = |x: f32, v: f32| (v - y) / cap + hills((x - CREDITS) / 90.0) * 0.8;
        room.each(&whole, &Map::ID, How::Over, |x, v| (along(&[(0.0, [255, 255, 255]), (0.35, [206, 226, 252]), (0.545, [255, 255, 255]), (0.56, [255, 122, 26]), (0.80, [255, 206, 92]), (1.0, [255, 248, 206])], down(x, v)), 1.0));
        // Its face, a little down and to the right of the middle: so there's more light on its other edges.
        room.each(&path, &Map::shift(fat * 1.25, fat * 0.30), How::Over, |x, v| (along(&[(0.0, [84, 122, 190]), (0.28, [146, 184, 232]), (0.50, [248, 252, 255]), (0.545, [255, 255, 255]), (0.56, [196, 44, 8]), (0.72, [255, 104, 18]), (0.90, [255, 178, 56]), (1.0, [255, 226, 130])], down(x, v)), 1.0));
    }
    Decal::cut(&room, &there, [CREDITS - 8.0, top - 8.0, 530.0, 478.0])
}

/// And what's under it, by hand.
fn by_hand(s: &Stage, lines: &Lines) -> Decal {
    let (mut room, mut there) = (Stage::new(s.w, s.h), Stage::new(s.w, s.h));
    room.ground([13, 6, 26]);
    there.ground([0, 0, 0]);
    let line = |room: &mut Stage, there: &mut Stage, text: &str, cap: f32, y: f32, c: Rgb| {
        if text.trim().is_empty() {
            return;
        }
        let (w, cap) = look::fitted(&SMALL, text.trim(), cap, cap * 0.72, CREDITS_WIDE - 10.0, 0.04);
        for (dx, dy) in [(0.0, 0.0), (-0.9, 1.3)] {
            there.say(&w, (CREDITS + 2.0 + dx, y + dy), cap, Set::Left, [255; 3]);
        }
        room.say(&w, (CREDITS + 2.0, y), cap, Set::Left, c);
    };
    line(&mut room, &mut there, lines.artist, 12.0, FOOT + 16.0, [255, 226, 122]);
    line(&mut room, &mut there, lines.source, 8.6, FOOT + if lines.artist.trim().is_empty() { 18.0 } else { 37.0 }, [230, 242, 255]);
    Decal::cut(&room, &there, [CREDITS - 8.0, FOOT + 10.0, 530.0, 478.0])
}

/// A song's last lines: its title's what's been cut out of the night, and through that there's the evening, and the van going home.
struct Farewell {
    of: String,
    words: Lettering,
    /// Where the first of its lines is, and how much of all this there is: its title's shape, what's seen through that, and what's by hand.
    top: f32,
    made: u8,
    cloud: Decal,
    /// Where the title is in the picture, in pixels: its corner, and how far across and down it goes.
    at: [usize; 4],
    /// How much of the night's cut away at each of its pixels, and how much light's left there by the thickness of what it's cut out of.
    window: Vec<(u8, u8)>,
    evening: Vec<[u8; 4]>,
    night: Vec<[u8; 4]>,
    rim: Decal,
    rest: Decal,
    ends: [f32; 2],
    cap: f32,
    touches: Vec<P>,
    room: Stage,
}

/// A title in as many lines, up to three, as let it be biggest: `wide` at most, and its capitals no taller than `caps` says for so many.
fn stacked(text: &str, wide: f32, caps: [f32; 3]) -> Lettering {
    let words: Vec<&str> = text.split_whitespace().collect();
    let n = words.len();
    let mut ways: Vec<Vec<String>> = vec![vec![text.trim().to_string()]];
    let long = |a: &str| a.chars().count();
    if let Some(two) = (1..n).map(|i| vec![words[..i].join(" "), words[i..].join(" ")]).min_by_key(|w| w.iter().map(|w| long(w)).max()) {
        ways.push(two);
    }
    if let Some(three) = (1..n.min(24)).flat_map(|i| (i + 1..n.min(24)).map(move |j| (i, j))).map(|(i, j)| vec![words[..i].join(" "), words[i..j].join(" "), words[j..].join(" ")]).min_by_key(|w| w.iter().map(|w| long(w)).max()) {
        ways.push(three);
    }
    let mut best: Option<Lettering> = None;
    for way in ways {
        let most = caps[(way.len() - 1).min(2)];
        let lines: Vec<(Path, f32, f32)> = way.iter().enumerate().filter_map(|(i, line)| lettering(line, 1e5, most, 0.0).lines.into_iter().next().map(|(path, w, _)| (path, w, i as f32))).collect();
        let widest = lines.iter().map(|l| l.1).fold(0.3f32, f32::max);
        let cap = (wide / widest).min(most);
        if best.as_ref().is_none_or(|b| cap > b.cap * if way.len() > 2 && b.cap > 40.0 { 1.5 } else { 1.15 }) {
            best = Some(Lettering { lines, cap, pitch: cap * 1.56 });
        }
    }
    best.filter(|b| b.cap > 13.0).unwrap_or_else(|| lettering(text, wide, 40.0, 26.0))
}

fn farewell(s: &Stage, lines: &Lines, key: String) -> Farewell {
    let words = stacked(lines.title, 420.0, [130.0, 96.0, 66.0]);
    let cap = words.cap;
    let last = words.lines.last().map_or(0.0, |l| l.2);
    // The horizon goes through the last of them: low enough down it for there to be room under that for what's by hand.
    let top = LEVEL - cap * (1.36 - 52.0 / cap).max(0.66) - last * words.pitch;
    let cloud = night(s, top - 0.18 * cap - 30.0, 520.0);
    let none = || Decal { x: 0.0, y: 0.0, w: 0, h: 0, px: Vec::new() };
    Farewell { of: key, words, top, made: 0, cloud, at: [0; 4], window: Vec::new(), evening: Vec::new(), night: Vec::new(), rim: none(), rest: none(), ends: [CREDITS, CREDITS_WIDE], cap, touches: Vec::new(), room: Stage::new(s.w, s.h) }
}

impl Farewell {
    /// The next of it, or `all` that's left: a picture's work each, before it's wanted.
    fn more(&mut self, s: &Stage, lines: &Lines, who: u32, all: bool) {
        while self.made < 3 {
            match self.made {
                0 => self.shape(s),
                1 => self.skies(who),
                _ => self.by_hand(s, lines),
            }
            self.made += 1;
            if !all {
                break;
            }
        }
    }

    /// The title, as what's cut out of the night: where it is, how deep, and its edge.
    fn shape(&mut self, s: &Stage) {
        let (w, h, k) = (s.w, s.h, s.k);
        let (words, top, cap) = (&self.words, self.top, self.cap);
        let mut whole = Stage::new(w, h);
        whole.ground([0, 0, 0]);
        let (mut touches, mut right) = (Vec::new(), CREDITS);
        let mut box_ = [640.0f32, 480.0, 0.0, 0.0];
        for (path, wide, n) in &words.lines {
            let y = top + n * words.pitch;
            // Fattened: it's what's seen through them that's to be read, as well as they are.
            let fat = cap * 0.052;
            // A letter that hangs out to the left of its own place is stood further in, for that to be in line with the rest.
            let x = CREDITS + fat - path.bounds()[0].min(0.0) * cap;
            let path = (0..12).map(|i| i as f32 / 12.0 * TAU).fold(Path::default(), |all, a| all.and(path.moved(&put(x + a.cos() * fat, y + a.sin() * fat * 0.8, cap, 0.0))));
            let [l, t, r, b] = path.bounds();
            if l > r {
                continue;
            }
            box_ = [box_[0].min(l), box_[1].min(t), box_[2].max(r), box_[3].max(b)];
            right = right.max(CREDITS + wide * cap);
            touches.extend([(l + cap * 0.04, y + cap * 0.03), (r - cap * 0.06, b - cap * 0.03)]);
            whole.fill(&path, &Map::ID, [255; 3]);
        }
        // One at its beginning, one at its end.
        if touches.len() > 2 {
            touches = vec![touches[0], touches[touches.len() - 1]];
        }
        let x0 = ((box_[0] * k).max(0.0) as usize).min(w);
        let y0 = ((box_[1] * k).max(0.0) as usize).min(h);
        let (bw, bh) = (((box_[2] * k).max(0.0) as usize + 2).min(w).saturating_sub(x0), ((box_[3] * k).max(0.0) as usize + 2).min(h).saturating_sub(y0));
        let much = whole.pixels().as_chunks::<4>().0;
        // The cut edge of it, all round, in steel: where there's none of the title a little way off, some way or other, and it faces that way.
        let thick = (cap * 0.032).clamp(1.5, 3.4) * k;
        let ways: [(f32, f32); 12] = std::array::from_fn(|i| (i as f32 / 12.0 * TAU).sin_cos());
        let edge = (0..bw * bh)
            .map(|i| (x0 + i % bw.max(1), y0 + i / bw.max(1)))
            .map(|(x, y)| {
                let a = f32::from(much[y * w + x][1]) / 255.0;
                if a == 0.0 {
                    return [0; 4];
                }
                let (mut least, mut n) = (1.0f32, (0.0, 0.0));
                for (dx, dy) in ways {
                    let (u, v) = ((x as f32 + dx * thick + 0.5).max(0.0) as usize, (y as f32 + dy * thick + 0.5).max(0.0) as usize);
                    let there = if u < w && v < h { f32::from(much[v * w + u][1]) / 255.0 } else { 0.0 };
                    least = least.min(there);
                    n = (n.0 + dx * (1.0 - there), n.1 + dy * (1.0 - there));
                }
                let far = n.0.hypot(n.1).max(1e-3);
                let v = ((y as f32 / k - top + cap * 0.12) / words.pitch.max(1.0)).fract() * words.pitch / cap - 0.12;
                let c = steel_and_fire(v * 0.8 + 0.02, [n.0 / far * 0.85, n.1 / far * 0.85, 0.5], 0.0);
                [c[2], c[1], c[0], (a * (1.0 - least) * 255.0) as u8]
            })
            .collect();
        let rim = Decal { x: x0 as f32 / k, y: y0 as f32 / k, w: bw, h: bh, px: edge };
        let deep = (cap * 0.05 * k) as usize;
        let window = (0..bw * bh)
            .map(|i| (x0 + i % bw.max(1), y0 + i / bw.max(1)))
            .map(|(x, y)| {
                let shut = |d: usize| 255 - i32::from(much[y.saturating_sub(d) * w + (x + d / 2).min(w - 1)][1]);
                (much[y * w + x][1], (255 - (shut(deep) + shut(deep * 2) + shut(deep * 3) / 2) * 100 / 255 * 6 / 10).clamp(0, 255) as u8)
            })
            .collect();
        self.at = [x0, y0, bw, bh];
        self.ends = [box_[0].min(CREDITS), right];
        (self.window, self.rim, self.touches) = (window, rim, touches);
    }

    /// What's out there, by the last of the light and by none.
    fn skies(&mut self, who: u32) {
        let ([x0, y0, bw, bh], w, k) = (self.at, self.room.w, self.room.k);
        let room = &mut self.room;
        room.ground([0, 0, 0]);
        let box_ = [x0 as f32 / k, y0 as f32 / k, (x0 + bw) as f32 / k, (y0 + bh) as f32 / k];
        let mut out_there = |of: &dyn Fn(f32, f32) -> [f32; 3]| -> Vec<[u8; 4]> {
            wash::<3, _>(room, [box_[0] - 3.0, box_[1] - 3.0, box_[2] + 6.0, box_[3] + 6.0], |x, y| (of(x, y), 1.0));
            let px = room.pixels().as_chunks::<4>().0;
            (0..bw * bh).map(|i| px[(y0 + i / bw.max(1)) * w + x0 + i % bw.max(1)]).collect()
        };
        let up = |y: f32| (LEVEL - y) / 210.0;
        let evening = out_there(&|x, y| {
            if y < LEVEL {
                let sky = along(&[(0.0, HORIZON), (0.08, YELLOW), (0.22, [255, 138, 30]), (0.42, [226, 52, 40]), (0.66, [150, 30, 96]), (1.0, [74, 26, 120])], up(y));
                // Long thin clouds, lit from under.
                let n = fog(x + 300.0 * chance(who, 121), y * 5.0, 520.0, 420.0) - 0.50;
                let c = if n > 0.0 { mix(mix(sky, [92, 16, 70], (n * 9.0).min(0.72)), [255, 226, 140], (0.35 - n * 14.0).max(0.0)) } else { sky };
                rgb(c)
            } else {
                let k = (y - LEVEL) / 90.0;
                let c = along(&[(0.0, [255, 176, 70]), (0.06, [206, 78, 26]), (0.4, [140, 36, 30]), (1.0, [84, 18, 44])], k);
                blend(rgb(c), [40.0, 8.0, 30.0], (fog(x, y * 7.0, 160.0, 160.0) - 0.45).clamp(0.0, 0.25) * 2.6)
            }
        });
        let night = out_there(&|x, y| {
            if y < LEVEL {
                // Light enough yet to be read by.
                let sky = along(&[(0.0, [255, 138, 84]), (0.05, [236, 84, 116]), (0.2, [168, 78, 196]), (0.6, [98, 92, 214]), (1.0, [72, 92, 200])], up(y));
                blend(rgb(sky), [176.0, 160.0, 246.0], (fog(x + y * 0.8, y - x * 0.35, 260.0, 90.0) - 0.52).clamp(0.0, 0.4) * 1.5)
            } else {
                rgb(along(&[(0.0, [255, 128, 76]), (0.05, [178, 56, 92]), (0.5, [128, 48, 122]), (1.0, [104, 44, 124])], (y - LEVEL) / 90.0))
            }
        });
        (self.evening, self.night) = (evening, night);
    }

    /// And what's under it, by hand.
    fn by_hand(&mut self, s: &Stage, lines: &Lines) {
        let (mut room, mut there) = (Stage::new(s.w, s.h), Stage::new(s.w, s.h));
        room.ground([13, 6, 26]);
        there.ground([0, 0, 0]);
        let mut y = (LEVEL + self.cap * 0.72 + 10.0).clamp(360.0, SAFE[3] - 60.0);
        for (text, cap, c, cast) in [(lines.artist, 13.0, [255u8, 226, 122], &SMALL), (lines.source, 8.8, [230, 242, 255], &SMALL), (lines.by, 10.5, MINT, &SIGNED)] {
            if text.trim().is_empty() {
                continue;
            }
            let (text, cap) = look::fitted(cast, text.trim(), cap, cap * 0.7, 420.0, 0.03);
            for (dx, dy) in [(0.0, 0.0), (-0.9, 1.3)] {
                there.say(&text, (CREDITS + 2.0 + dx, y + dy), cap, Set::Left, [255; 3]);
            }
            room.say(&text, (CREDITS + 2.0, y), cap, Set::Left, c);
            y += cap + 11.5;
        }
        self.rest = Decal::cut(&room, &there, [CREDITS - 8.0, 350.0, 544.0, 480.0]);
    }
}

/// The van, a long way off, going to the right: its back wheel's at `x`, its wheels at `y`. `t` for what moves on it.
fn going_home(s: &mut Stage, (x, y): P, size: f32, paint: Rgb, t: f32) {
    let y = y + 0.9 * (t * 21.0).sin().abs() * size;
    let m = put(x, y, size, 0.0);
    let at = |p: P| m.at(p);
    s.fill(&Path::ellipse((66.0, 1.0), 86.0, 3.6), &m, faint([20, 0, 14], 0.7));
    let body = Path::svg("M-26 -60C-26 -65 -22 -68 -17 -68H82C90 -68 95 -66 99 -60L113 -38L132 -33C139 -31 142 -27 142 -21V-9H-28V-54Z");
    s.fill(&body, &m, Paint::Along(at((0.0, -68.0)), at((0.0, -9.0)), &[(0.0, lit(paint, 0.75)), (0.07, lit(paint, 0.40)), (0.6, lit(paint, 0.10)), (1.0, lit(paint, -0.6))]));
    // What's painted on it, as well as you'd see it from here.
    let mural = Path::round(-20.0, -61.0, 94.0, 46.0, 2.0);
    s.fill(&mural, &m, Paint::Along(at((0.0, -61.0)), at((0.0, -15.0)), &[(0.0, [32, 14, 70]), (0.4, [110, 22, 70]), (0.62, FIRE), (0.72, YELLOW), (0.735, [255, 255, 240]), (0.76, OXBLOOD), (1.0, [40, 8, 26])]));
    s.fill(&look::logo().all.moved(&put(0.0, -61.0 + 11.5, 22.0, 0.0)), &m, Paint::Along(at((0.0, -50.0)), at((0.0, -27.0)), &[(0.0, [90, 126, 186]), (0.5, [255, 255, 255]), (0.56, [60, 8, 12]), (1.0, YELLOW)]));
    s.fill(&Path::rect(-26.0, -14.0, 166.0, 1.6), &m, MINT);
    // Whoever's driving has the light on, and an arm out.
    let window = Path::svg("M80 -62H89C92 -62 94 -61 96 -58L107 -40H80Z");
    s.fill(&window, &m, Paint::Along(at((80.0, -62.0)), at((106.0, -40.0)), &[(0.0, [255, 240, 190]), (1.0, [255, 170, 60])]));
    s.fill(&Path::circle((91.0, -48.0), 6.4).and(Path::circle((86.5, -54.5), 3.6)).and(Path::of(vec![(94.0, -53.0), (104.0, -45.5), (94.0, -43.0)])), &m, [26, 10, 26]);
    let wave = (t * 7.0).sin() * 0.42;
    let hand = (84.0 - 22.0 * (0.30 + wave).sin(), -47.0 - 24.0 * (0.30 + wave).cos());
    s.fill(&Path::ribbon(&[(84.0, -44.0), (82.0, -52.0), hand], |k| 4.2 - 1.2 * k).and(Path::circle(hand, 3.0)), &m, [26, 10, 26]);
    for wx in [0.0f32, 112.0] {
        s.fill(&Path::circle((wx, -11.0), 15.0), &m, [10, 4, 14]);
        s.fill(&Path::circle((wx, -10.0), 12.0), &m, [22, 18, 28]);
        s.fill(&Path::circle((wx, -10.0), 6.6), &m, [216, 222, 240]);
        for i in 0..3 {
            let a = x / (12.0 * size) + i as f32 * TAU / 3.0;
            s.fill(&Path::ribbon(&[(wx, -10.0), (wx + a.cos() * 6.4, -10.0 + a.sin() * 6.4)], |_| 1.8), &m, [40, 30, 50]);
        }
    }
    s.fill(&Path::round(124.0, -17.0, 20.0, 7.0, 2.0).and(Path::round(-32.0, -17.0, 14.0, 7.0, 2.0)), &m, Paint::Along(at((0.0, -17.0)), at((0.0, -10.0)), &CHROME));
    s.fill(&Path::round(-29.0, -34.0, 5.0, 14.0, 1.5), &m, [255, 50, 40]);
    s.fill(&Path::ellipse((139.0, -25.0), 3.4, 5.0), &m, [255, 255, 236]);
    // Its lamps, on the road before it and on what's behind.
    let lamp = at((141.0, -25.0));
    s.glow.fill(&Path::of(vec![lamp, (lamp.0 + 190.0 * size, lamp.1 - 16.0 * size), (lamp.0 + 190.0 * size, lamp.1 + 34.0 * size)]), &Map::ID, light(HORIZON, 0.55));
    s.glow.blur(5.0);
    s.glow.spot(lamp, 34.0 * size, light(HORIZON, 1.5));
    s.glow.spot(at((-27.0, -27.0)), 44.0 * size, light([255, 40, 30], 1.5));
}

/// A wiper, on its pivot, `turn` round (0 to the right, a half turn to the left), `long` to its end: the arm, and the blade on the end half of it.
/// `before` is where it was a sixtieth of a second ago.
fn wiper(s: &mut Stage, pivot: P, turn: f32, long: f32, before: f32) {
    let ago = (turn - before) * 0.5;
    let at = |t: f32| Map::turn(-turn - t * 60.0 * ago).then(Map::shift(pivot.0, pivot.1));
    let blade = Path::ribbon(&[(long * 0.14, 0.0), (long * 0.55, 2.0), (long, 0.0)], |_| 8.0);
    s.moving(&blade.moved(&Map::shift(-4.0, 12.0)), 0.0, at, faint([0, 0, 4], 0.42));
    s.moving(&blade, 0.0, at, [10, 9, 14]);
    s.moving(&Path::ribbon(&[(long * 0.15, -4.2), (long * 0.55, -2.2), (long * 0.995, -4.2)], |_| 2.4), 0.0, at, [206, 214, 234]);
    // The arm, sprung down onto the middle of it, and the clip that holds them.
    let arm = Path::of(vec![(-14.0, -11.0), (long * 0.26, -12.0), (long * 0.60, -8.0), (long * 0.60, 1.0), (long * 0.26, 0.0), (-14.0, 9.0)]);
    s.moving(&arm.moved(&Map::shift(-5.0, 15.0)), 0.0, at, faint([0, 0, 4], 0.30));
    s.moving(&arm, 0.0, at, [30, 28, 40]);
    s.moving(&Path::ribbon(&[(-10.0, -7.4), (long * 0.26, -9.0), (long * 0.59, -5.6)], |_| 2.6), 0.0, at, [164, 172, 198]);
    s.moving(&Path::round(long * 0.54, -11.0, long * 0.08, 17.0, 3.0), 0.0, at, [52, 50, 66]);
    s.moving(&Path::rect(long * 0.55, -9.0, long * 0.06, 2.2), 0.0, at, [226, 232, 246]);
}

/// What the blade missed, `turn` round and `since` it went by: smears along its way, thick and thin, and thinner by the moment.
fn missed(s: &mut Stage, pivot: P, turn: f32, long: f32, fade: f32, c: Rgb, who: u32) {
    if fade <= 0.01 {
        return;
    }
    for i in 0..5u32 {
        let r = long * (0.30 + 0.66 * chance(who, i + 700));
        let from = lerp(0.0, turn, 0.05 + 0.4 * chance(who, i + 710));
        if turn > from + 0.05 {
            let wide = 5.0 + 9.0 * chance(who, i + 720);
            let line: Vec<P> = (0..=36).map(|j| lerp(turn, from, j as f32 / 36.0)).map(|a| (pivot.0 + a.cos() * r, pivot.1 - a.sin() * r)).collect();
            s.fill(&Path::ribbon(&line, |k| (wide * (1.0 - k) * (fog(k * 900.0 + i as f32 * 77.0, 5.0, 90.0, 90.0) * 1.9 - 0.5).clamp(0.0, 1.0) * fade).max(0.05)), &Map::ID, faint(c, 0.62 * fade));
        }
    }
}

/// How much of what's at (`x`, `y`) a wiper `turn` round hasn't got to yet, having started from the right.
fn unwiped(x: f32, y: f32, pivot: P, turn: f32) -> f32 {
    let (sin, cos) = turn.sin_cos();
    // Off the blade's line, on the side it's going to.
    let off = -(x - pivot.0) * sin - (y - pivot.1) * cos;
    (off + 0.5).clamp(0.0, 1.0)
}

// --- The windscreen --------------------------------------------------------------------------------------------------------------------------

/// Masking film, and the back of it.
const FILM: Rgb = [196, 220, 234];
const PALE: Rgb = [232, 242, 248];

/// An outline made of what's round along each of `limbs`: (x, y, radius) after (x, y, radius). All its runs go the same way, so that where they're
/// over one another there's still something.
fn outline(limbs: &[&[(f32, f32, f32)]]) -> Path {
    let mut all = Path::default();
    let mut add = |mut run: Vec<P>| {
        let area: f32 = (0..run.len()).map(|i| (run[i], run[(i + 1) % run.len()])).map(|(a, b)| a.0 * b.1 - b.0 * a.1).sum();
        if area < 0.0 {
            run.reverse();
        }
        all.runs.push(run);
    };
    for limb in limbs {
        for (x, y, r) in limb.iter() {
            add((0..28).map(|i| i as f32 / 28.0 * TAU).map(|a| (x + a.cos() * r, y + a.sin() * r)).collect());
        }
        for pair in limb.windows(2) {
            let ((x0, y0, r0), (x1, y1, r1)) = (pair[0], pair[1]);
            let l = (x1 - x0).hypot(y1 - y0).max(1e-3);
            let (nx, ny) = (-(y1 - y0) / l, (x1 - x0) / l);
            add(vec![(x0 + nx * r0, y0 + ny * r0), (x1 + nx * r1, y1 + ny * r1), (x1 - nx * r1, y1 - ny * r1), (x0 - nx * r0, y0 - ny * r0)]);
        }
    }
    all
}

/// One of the four she's met, cut out of film: about its own middle, some 200 units across.
fn cutout(which: usize) -> Path {
    match which {
        0 => {
            // The goose: seven blades a wing, one wing up and the other behind it.
            let mut limbs: Vec<Vec<(f32, f32, f32)>> = vec![
                vec![(-36.0, 14.0, 13.0), (0.0, 18.0, 19.0), (44.0, 16.0, 11.0), (84.0, 8.0, 2.0)],
                vec![(-36.0, 12.0, 12.0), (-70.0, 2.0, 6.0), (-98.0, -2.0, 6.0), (-106.0, -3.0, 8.0), (-124.0, -1.0, 2.0)],
                vec![(48.0, 22.0, 2.6), (84.0, 26.0, 2.0), (96.0, 32.0, 3.0)],
            ];
            for i in 0..7 {
                let j = i as f32 / 6.0;
                let a = lerp(-0.12, -1.75, j);
                let from = (lerp(26.0, -12.0, j), 6.0);
                let long = 92.0 * (0.70 + 0.30 * j);
                limbs.push(vec![(from.0, from.1, 5.0), (from.0 + a.cos() * long * 0.55, from.1 + a.sin() * long * 0.55, 6.6), (from.0 + a.cos() * long, from.1 + a.sin() * long, 0.6)]);
            }
            outline(&limbs.iter().map(Vec::as_slice).collect::<Vec<_>>())
        }
        1 => {
            // The ram, going as hard as it can.
            let horn: Vec<(f32, f32, f32)> = (0..=18).map(|i| i as f32 / 18.0).map(|t| { let a = 1.2 + t * 6.4; let r = 7.0 + 25.0 * t; (-60.0 + a.cos() * r, -46.0 + a.sin() * r, 4.6 - 2.6 * t) }).collect();
            outline(&[
                &[(-34.0, 0.0, 24.0), (0.0, -4.0, 28.0), (40.0, -2.0, 25.0), (62.0, -12.0, 7.0)],
                &[(-40.0, -8.0, 20.0), (-68.0, -24.0, 13.0), (-92.0, -10.0, 8.0), (-100.0, -4.0, 6.0)],
                &horn,
                &[(-34.0, 14.0, 10.0), (-70.0, 34.0, 5.0), (-100.0, 32.0, 4.4)],
                &[(-26.0, 16.0, 10.0), (-54.0, 46.0, 5.0), (-78.0, 58.0, 4.4)],
                &[(44.0, 12.0, 11.0), (76.0, 32.0, 5.6), (108.0, 42.0, 4.4)],
                &[(38.0, 14.0, 11.0), (62.0, 46.0, 5.6), (92.0, 62.0, 4.4)],
            ])
        }
        2 => {
            // The toad, from above, as it's been found on many a road: sat square, its feet turned out, and looking up.
            let mut limbs: Vec<Vec<(f32, f32, f32)>> = vec![vec![(0.0, -24.0, 27.0), (0.0, 4.0, 34.0), (0.0, 26.0, 28.0)], vec![(-14.0, -30.0, 19.0), (14.0, -30.0, 19.0)]];
            for side in [-1.0f32, 1.0] {
                limbs.push(vec![(side * 22.0, -48.0, 10.0)]);
                limbs.push(vec![(side * 24.0, -6.0, 12.0), (side * 60.0, -10.0, 8.0), (side * 66.0, -38.0, 5.4)]);
                limbs.push(vec![(side * 16.0, 34.0, 18.0), (side * 62.0, 20.0, 13.0), (side * 50.0, 47.0, 7.0), (side * 74.0, 53.0, 5.4)]);
                for (x, y, way) in [(66.0f32, -38.0f32, -FRAC_PI_2 + 0.15), (74.0, 53.0, 0.05)] {
                    for t in [-0.80f32, -0.27, 0.27, 0.80] {
                        let (c, d) = ((way + t).cos() * 19.0, (way + t).sin() * 19.0);
                        limbs.push(vec![(side * x, y, 3.8), (side * (x + c * 0.6), y + d * 0.6, 2.2), (side * (x + c), y + d, 3.8)]);
                    }
                }
            }
            let mut all = outline(&limbs.iter().map(Vec::as_slice).collect::<Vec<_>>());
            // Its eyes are out, which is to say they're cut out.
            for x in [-23.6f32, 23.6] {
                all.runs.push((0..16).rev().map(|i| i as f32 / 16.0 * TAU).map(|a| (x + a.cos() * 4.8, -52.0 + a.sin() * 3.8)).collect());
            }
            all
        }
        _ => {
            // The moth.
            let wing = Path::svg("M4 -8C30 -44 74 -66 116 -58C122 -48 110 -34 106 -18C98 -4 84 6 60 12C78 18 86 26 84 40C78 54 62 60 48 56C30 46 12 26 4 12Z");
            let other = Path { runs: wing.runs.iter().map(|run| run.iter().rev().map(|p| (-p.0, p.1)).collect()).collect() };
            let body = outline(&[&[(0.0, -16.0, 8.0), (0.0, 10.0, 9.0), (0.0, 46.0, 3.0)], &[(-3.0, -20.0, 1.6), (-14.0, -40.0, 1.4), (-28.0, -50.0, 1.2)], &[(3.0, -20.0, 1.6), (14.0, -40.0, 1.4), (28.0, -50.0, 1.2)]]);
            // All of one way round, as the body is.
            let same = |p: Path| if p.runs.first().is_some_and(|r| (0..r.len()).map(|i| (r[i], r[(i + 1) % r.len()])).map(|(a, b)| a.0 * b.1 - b.0 * a.1).sum::<f32>() < 0.0) { Path { runs: p.runs.into_iter().map(|mut r| { r.reverse(); r }).collect() } } else { p };
            body.and(same(wing)).and(same(other))
        }
    }
}

/// What's cut out of film and put on the glass: the name's three letters, and an animal.
fn films(small: bool, who: u32) -> [Path; 4] {
    let (left, cap) = if small { (100.0, 206.0) } else { (LEFT, CAP) };
    let all = hers();
    let n = all.runs.len();
    let (p, rest) = all.runs.split_at(2.min(n));
    let (h, one) = rest.split_at(rest.len().saturating_sub(1));
    let of = |runs: &[Vec<P>]| Path { runs: runs.to_vec() }.moved(&put(left, LEVEL - cap, cap, 0.0));
    let animal = cutout((chance(who, 141) * 4.0) as usize & 3).moved(&put(202.0, 77.0, if small { 0.0 } else { 0.78 }, -0.06));
    [of(p), of(h), of(one), animal]
}

/// What's left of `path` on the side of a line that's behind it: the line's all that's `at` along `way`.
fn behind(path: &Path, way: P, at: f32) -> Path {
    let off = |p: P| p.0 * way.0 + p.1 * way.1 - at;
    let runs = path.runs.iter().filter_map(|run| {
        let mut out: Vec<P> = Vec::with_capacity(run.len() + 4);
        for (i, a) in run.iter().enumerate() {
            let b = run[(i + 1) % run.len()];
            let (da, db) = (off(*a), off(b));
            if da <= 0.0 {
                out.push(*a);
            }
            if (da < 0.0 && db > 0.0) || (da > 0.0 && db < 0.0) {
                let k = da / (da - db);
                out.push((lerp(a.0, b.0, k), lerp(a.1, b.1, k)));
            }
        }
        (out.len() > 2).then_some(out)
    });
    Path { runs: runs.collect() }
}

/// A windscreen's film: what's cut out, how far along the way it peels each goes, and which of them is at each of the picture's pixels (1 to 4) and
/// how much of it.
struct Film {
    paths: [Path; 4],
    /// How each looks, once it's stuck.
    stuck: Vec<Decal>,
    way: [P; 4],
    reach: [[f32; 2]; 4],
    at: Vec<(u8, u8)>,
}

impl Film {
    /// How the next of them looks once it's stuck, if there's one that hasn't been seen to.
    fn more(&mut self, s: &Stage) -> bool {
        let n = self.stuck.len();
        let Some(path) = self.paths.get(n).filter(|_| !s.small()) else { return false };
        let [l, t, r, b] = path.bounds();
        self.stuck.push(Decal::lifted(s, [l - 8.0, t - 4.0, r + 4.0, b + 10.0], |s| stick(s, path, n, &Map::ID, 1.0)));
        true
    }
}

fn film(s: &Stage, who: u32) -> Film {
    let paths = films(s.small(), who);
    let mut at = vec![(0u8, 0u8); s.w * s.h];
    for (n, path) in paths.iter().enumerate() {
        let mut room = Stage::new(s.w, s.h);
        room.ground([0, 0, 0]);
        room.fill(path, &Map::ID, [255; 3]);
        for (p, at) in room.pixels().as_chunks::<4>().0.iter().zip(&mut at) {
            if p[1] > at.1 {
                *at = (n as u8 + 1, p[1]);
            }
        }
    }
    let way: [P; 4] = std::array::from_fn(|n| { let a = lerp(0.62, 1.05, chance(who, 143 + n as u32)); (if chance(who, 150 + n as u32) < 0.65 { a.cos() } else { -a.cos() }, -a.sin()) });
    let reach = std::array::from_fn(|n| paths[n].runs.iter().flatten().map(|p| p.0 * way[n].0 + p.1 * way[n].1).fold([1e6f32, -1e6f32], |[a, b], v| [a.min(v), b.max(v)]));
    Film { paths, stuck: Vec::new(), way, reach, at }
}

/// The windscreen, with the film on it and all three goes over that.
fn glass_goes(goes: &mut Vec<Go>, small: bool) {
    out_there(goes, [0.0, 640.0], 480.0);
    goes.extend([Go::Do(closed_in), Go::Do(|s, job| filmed(s, job, 0..3)), Go::Do(|s, job| filmed(s, job, 3..4))]);
    if !small {
        // The film's shiny, even through three coats.
        goes.push(Go::Do(|s, job| {
            for (n, path) in films(false, job.who).iter().enumerate() {
                s.each(path, &Map::ID, How::Over, |x, y| {
                    let u = (x + y * 0.55 + n as f32 * 37.0).rem_euclid(118.0);
                    (FILM, 0.07 + if (20.0..44.0).contains(&u) { 0.13 } else if (52.0..58.0).contains(&u) { 0.18 } else { 0.0 })
                });
            }
        }));
    }
}

/// What's painted round the film on the glass: night, close in.
fn closed_in(s: &mut Stage, job: &Job) {
    let paths = films(job.small, job.who);
    let (w, h) = (s.w, s.h);
    let mut shade = Stage::new((w / 4).max(1), (h / 4).max(1));
    shade.ground([0, 0, 0]);
    for path in &paths {
        shade.glow.fill(path, &Map::shift(3.0, 4.0), [2.4; 3]);
    }
    shade.glow.blur(15.0);
    shade.develop();
    let from = shade.pixels().as_chunks::<4>().0;
    for (i, p) in s.pixels_mut().as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (x, y) = ((i % w) as f32 / w as f32 * shade.w as f32 - 0.5, (i / w) as f32 / h as f32 * shade.h as f32 - 0.5);
        let (x, y) = (x.clamp(0.0, shade.w as f32 - 1.001), y.clamp(0.0, shade.h as f32 - 1.001));
        let at = |i: usize, j: usize| f32::from(from[(y as usize + j).min(shade.h - 1) * shade.w + (x as usize + i).min(shade.w - 1)][1]) / 255.0;
        let k = lerp(lerp(at(0, 0), at(1, 0), x.fract()), lerp(at(0, 1), at(1, 1), x.fract()), y.fract()) * 0.86;
        if k > 0.01 {
            for (v, dark) in p.iter_mut().zip([26.0f32, 6.0, 12.0]) {
                *v = lerp(f32::from(*v), dark.min(f32::from(*v)), k) as u8;
            }
        }
    }
}

/// And round that, by hand, a line of steel that's hot at the bottom.
fn filmed(s: &mut Stage, job: &Job, which: std::ops::Range<usize>) {
    let small = job.small;
    let paths = films(small, job.who);
    let wide = if small { 9.0 } else { 4.6 };
    let (w, h) = (s.w, s.h);
    for (n, path) in paths.iter().enumerate().skip(which.start).take(which.len()) {
        let [_, t, _, b] = path.bounds();
        if n == 3 && small || b - t < 2.0 {
            continue;
        }
        let edge = |s: &mut Stage, wide: f32, dx: f32, dy: f32, look: Paint| {
            let line: Path = path.runs.iter().fold(Path::default(), |all, run| {
                let mut run = run.clone();
                run.extend([run[0], run[1 % run.len()]]);
                all.and(Path::ribbon(&run, |_| wide))
            });
            s.fill(&line, &Map::shift(dx, dy), look);
        };
        let steel: [(f32, Rgb); 7] = [(0.0, [120, 160, 220]), (0.40, [246, 250, 255]), (0.54, [255, 255, 255]), (0.56, [84, 14, 14]), (0.74, [236, 74, 10]), (0.92, [255, 196, 70]), (1.0, [255, 246, 200])];
        let (top, low) = if n == 3 { (t, b + (b - t) * 0.4) } else { (if small { LEVEL - 206.0 } else { LEVEL - CAP }, LEVEL) };
        if n == 3 {
            // Laid from many pieces, so it's its edge that's painted round, and what was in it put back.
            let was = s.pixels().to_vec();
            s.fill(&swollen(path, wide * 1.0 + 1.5), &Map::shift(-1.2, 2.2), [12, 2, 20]);
            s.fill(&swollen(path, wide), &Map::ID, Paint::Along((0.0, top), (0.0, low), &steel));
            s.fill(&swollen(path, wide * 0.5), &Map::shift(0.8, 1.2), Paint::Along((0.0, top), (0.0, low), &[(0.0, [18, 26, 70]), (0.54, [60, 90, 150]), (0.56, [30, 2, 10]), (1.0, [168, 60, 10])]));
            let mut there = Stage::new(w, h);
            there.ground([0, 0, 0]);
            there.fill(path, &Map::ID, [255; 3]);
            for ((p, was), a) in s.pixels_mut().as_chunks_mut::<4>().0.iter_mut().zip(was.as_chunks::<4>().0).zip(there.pixels().as_chunks::<4>().0) {
                let a = u16::from(a[1]);
                (0..3).for_each(|i| p[i] = ((u16::from(p[i]) * (255 - a) + u16::from(was[i]) * a) / 255) as u8);
            }
            continue;
        }
        edge(s, wide * 2.0 + 3.0, -1.2, 2.2, Paint::Flat([12, 2, 20]));
        edge(s, wide * 2.0, 0.0, 0.0, Paint::Along((0.0, top), (0.0, low), &steel));
        edge(s, wide * 1.1, 0.8, 1.2, Paint::Along((0.0, top), (0.0, low), &[(0.0, [18, 26, 70]), (0.54, [60, 90, 150]), (0.56, [30, 2, 10]), (1.0, [168, 60, 10])]));
    }
}

/// A shape, `by` bigger all round.
fn swollen(path: &Path, by: f32) -> Path {
    (0..16).map(|i| i as f32 / 16.0 * TAU).fold(Path::default(), |all, a| all.and(path.moved(&Map::shift(a.cos() * by, a.sin() * by))))
}

/// Film number `n`, going on: `since` it touched the glass.
fn slapped(s: &mut Stage, film: &Film, n: usize, since: f32) {
    let path = &film.paths[n];
    let [l, t, r, b] = path.bounds();
    if since < -frames(4.0) || l >= r {
        return;
    }
    let mid = ((l + r) / 2.0, (t + b) / 2.0);
    // From nearer you, and a bit crooked: flat on it in four frames, and pressed down.
    let at = |since: f32| {
        let k = 1.0 - span(since, -frames(4.0), frames(4.0)).powf(1.6);
        let tip = if n & 1 == 0 { 0.34 } else { -0.30 };
        Map::shift(-mid.0, -mid.1).then(Map::turn(tip * k)).then(Map::scale(1.0 + 1.3 * k + 0.05 * rung(since, 5.0, 9.0), 1.0 + 1.3 * k + 0.05 * rung(since, 5.0, 9.0))).then(Map::shift(mid.0 + 60.0 * k, mid.1 + 130.0 * k))
    };
    let far = (-since / frames(4.0)).clamp(0.0, 1.0);
    if since < 0.02 {
        s.fill(path, &at(since).then(Map::shift(-3.0 - 40.0 * far, 5.0 + 60.0 * far)), faint([4, 2, 16], 0.26 * (1.0 - far * 0.6)));
        s.moving(path, since, at, faint(FILM, 0.55));
    } else if let Some(stuck) = film.stuck.get(n)
        && since > frames(9.0)
    {
        stuck.over(s, (0.0, 0.0));
    } else {
        stick(s, path, n, &at(since), (since / frames(7.0)).min(1.0));
    }
}

/// Film number `n` on the glass, with a squeegee so far over it, 0 to 1: what air's left under it is in the creases.
fn stick(s: &mut Stage, path: &Path, n: usize, m: &Map, pressed: f32) {
    let [l, _, r, _] = path.bounds();
    s.fill(path, &m.then(Map::shift(-3.0, 5.0)), faint([4, 2, 16], 0.26));
    if n == 3 {
        // Laid from many pieces, the animal's edge is what shows round it.
        s.fill(&swollen(path, 1.0), m, faint([255, 255, 255], 0.55));
    }
    s.each(path, m, How::Over, |x, y| {
        let crease = fog(x * 1.4 + 90.0 * n as f32, y * 0.5 + x * 0.4, 66.0, 260.0);
        let lines = ((crease - 0.56) * 11.0).clamp(0.0, 1.0) * (1.0 - ((crease - 0.64) * 11.0).clamp(0.0, 1.0));
        let u = (x + y * 0.55 + n as f32 * 37.0).rem_euclid(118.0);
        let gloss = if (20.0..44.0).contains(&u) { 0.22 } else if (52.0..58.0).contains(&u) { 0.30 } else { 0.0 };
        let wipe = if pressed < 1.0 { 1.0 - ((x - lerp(l - 30.0, r + 30.0, pressed)).abs() / 14.0).min(1.0) } else { 0.0 };
        (mix(FILM, [255, 255, 255], (lines * 0.5 + gloss + wipe).min(1.0)), (0.45 + 0.30 * lines + gloss * 0.6 + 0.4 * wipe).min(1.0))
    });
    // Its cut edge catches the light.
    for run in path.runs.iter().filter(|_| n < 3) {
        let mut run = run.clone();
        run.push(run[0]);
        s.fill(&Path::ribbon(&run, |_| 1.4), m, faint([255, 255, 255], 0.75));
    }
}

/// When the windscreen's ident begins, by the cut; and what's when on it.
const SCREEN: f32 = 1.16;
const COATS: f32 = 0.46;
const FLASHED: f32 = 1.06;
const PEELS: f32 = 1.42;
const SWEEPS: f32 = 2.70;
const SWEPT: f32 = 0.56;

// --- What hangs from the mirror ------------------------------------------------------------------------------------------------------------

/// Which of the animals she's met, on a round of card as wide as `wide` pixels: its head, before a horizon.
fn medal(which: usize, wide: usize) -> Sheet {
    let n = wide.clamp(96, 480);
    let mut s = Stage::new(n, n);
    s.ground(Paint::Along((0.0, 0.0), (0.0, 480.0), &[(0.0, NIGHT), (0.25, BRUISE), (0.50, FIRE), (0.62, YELLOW), (0.638, HORIZON), (0.645, [60, 8, 20]), (1.0, [120, 24, 16])]));
    match which {
        0 => fleeing(&mut s, (780.0, 370.0), 4.0),
        1 => ram(&mut s, (560.0, 400.0), 3.9),
        _ => toad(&mut s, (420.0, 410.0), 4.1),
    }
    let px = s.pixels().as_chunks::<4>().0;
    Sheet::new(n, n, |x, y| {
        let p = px[(y * n + x).min(px.len() - 1)];
        let far = (x as f32 + 0.5 - n as f32 / 2.0).hypot(y as f32 + 0.5 - n as f32 / 2.0);
        ([p[2], p[1], p[0]], (n as f32 / 2.0 - far).clamp(0.0, 1.0))
    })
}

/// The card, from the hole its string's through: its lower edge cut in flames.
fn card() -> Path {
    Path::svg("M-10 -10H10C15 -10 17 -7 17 -2V8H157C163 8 167 12 167 18V78C167 92 162 98 152 108C152 100 148 96 140 94C130 92 124 100 120 118C114 104 106 96 94 96C82 96 76 104 68 114C66 104 60 96 48 95C34 94 26 106 16 124C12 108 2 96 -12 96C-26 96 -32 104 -42 116C-44 104 -52 96 -64 95C-78 94 -86 104 -96 120C-100 106 -108 96 -120 95C-132 94 -144 100 -152 110C-156 100 -167 92 -167 78V18C-167 12 -163 8 -157 8H-17V-2C-17 -7 -15 -10 -10 -10Z")
}

/// The mirror, its middle at `x`: and in it whoever's driving, who looks at what's hanging from it, and at you.
fn mirror(s: &mut Stage, (x, y): P, t: f32) {
    let frame = Path::svg("M-84 -20C-84 -26 -80 -30 -74 -30C-40 -33 40 -33 74 -30C80 -30 84 -26 84 -20L80 8C79 14 75 17 69 17C40 20 -40 20 -69 17C-75 17 -79 14 -80 8Z");
    let m = Map::shift(x, y);
    s.fill(&Path::rect(-7.0, -90.0, 14.0, 70.0), &m, Paint::Along((x - 7.0, 0.0), (x + 7.0, 0.0), &[(0.0, [30, 30, 46]), (0.35, [206, 214, 232]), (0.6, [90, 98, 128]), (1.0, [14, 12, 24])]));
    s.fill(&frame, &Map::shift(x + 5.0, y + 9.0), faint([4, 0, 10], 0.45));
    s.fill(&frame, &m, Paint::Along((0.0, y - 32.0), (0.0, y + 19.0), &CHROME));
    let glass = frame.moved(&Map([0.945, 0.0, 0.0, 0.0, 0.80, -1.3]));
    s.fill(&glass, &m, Paint::Along((0.0, y - 28.0), (0.0, y + 15.0), &[(0.0, [16, 10, 34]), (0.7, [52, 22, 66]), (1.0, [150, 44, 40])]));
    // From the ears down to the top of the nose, as that's all there's room for.
    let at = |p: Path| p.moved(&m);
    let face = Path::svg("M-46 14C-46 -2 -34 -17 0 -17C34 -17 46 -2 46 14Z").and(Path::svg("M-60 -8C-60 -20 -44 -24 -36 -13L-42 4C-54 4 -60 -2 -60 -8Z")).and(Path::svg("M60 -8C60 -20 44 -24 36 -13L42 4C54 4 60 -2 60 -8Z"));
    s.fill(&at(face), &Map::ID, Paint::Along((0.0, y - 20.0), (0.0, y + 15.0), &[(0.0, [96, 88, 118]), (0.6, [142, 128, 142]), (1.0, [196, 128, 110])]));
    s.fill(&at(Path::ellipse((-48.0, -9.0), 6.5, 6.0).and(Path::ellipse((48.0, -9.0), 6.5, 6.0))), &Map::ID, [206, 120, 134]);
    s.fill(&at(Path::svg("M-13 14C-10 4 10 4 13 14Z")), &Map::ID, [222, 176, 162]);
    let blink = [0.62f32, 2.9, 3.12, 5.3].into_iter().map(|b| 1.0 - ((t - b).abs() / 0.07).min(1.0)).fold(0.0f32, f32::max);
    // Down at it, up at you, and down again.
    let you = smooth(span(t, 1.9, 0.10)) * (1.0 - smooth(span(t, 4.1, 0.10)));
    let look = (0.0, lerp(3.0, -0.6, you));
    for side in [-1.0f32, 1.0] {
        let e = (side * 19.0, -2.0);
        let open = (1.0 - blink).max(0.06);
        s.fill(&at(Path::ellipse(e, 11.4, 8.6)), &Map::ID, [74, 60, 84]);
        s.fill(&at(Path::ellipse(e, 9.6, 7.0 * open)), &Map::ID, [250, 244, 236]);
        if open > 0.4 {
            s.fill(&at(Path::circle((e.0 + look.0, e.1 + look.1 * open), 4.3)), &Map::ID, [14, 6, 18]);
            s.fill(&at(Path::circle((e.0 + look.0 - 1.4, e.1 + look.1 * open - 1.6), 1.3)), &Map::ID, [255, 255, 255]);
        }
        // Its lid: half down, but for when it's you.
        let lid = lerp(0.42, 0.20, you);
        s.fill(&at(Path::of((0..=16).map(|i| i as f32 / 16.0 * PI).map(|a| (e.0 - a.cos() * 10.6, e.1 - a.sin() * 8.4)).chain([(e.0 + 10.6, e.1 - 8.4 + 16.0 * lid - 2.6), (e.0 - 10.6, e.1 - 8.4 + 16.0 * lid - 2.6)]).collect())), &Map::ID, [122, 110, 130]);
    }
    s.fill(&Path::of(vec![(-60.0, -24.0), (-44.0, -25.0), (-58.0, 12.0), (-70.0, 11.0)]), &m, faint([220, 226, 255], 0.22));
}

/// What's been hung up: its letters; where its string is, how long that is; and when it was last looked at.
struct Hung {
    of: String,
    lines: Vec<std::rc::Rc<crate::feed::motion::letters::Word>>,
    cap: f32,
    x: f32,
    long: f32,
    seen: f32,
}

/// How far the string's out of the way of every face, and which is the best of the places it could be.
fn out_of_the_way(heads: &[(P, f32)]) -> P {
    let over = |[x0, y0, x1, y1]: [f32; 4]| -> f32 {
        heads.iter().map(|((x, y), wide)| {
            let r = wide * 0.62;
            let (dx, dy) = ((x0 - x).max(x - x1).max(0.0), (y0 - y).max(y - y1).max(0.0));
            (r - dx.hypot(dy)).max(0.0)
        }).sum()
    };
    let mut best = ((216.0, 40.0), f32::MAX);
    for long in [40.0f32, 84.0, 140.0, 204.0, 264.0] {
        for x in [216.0f32, 326.0, 271.0] {
            let top = MIRROR + 17.0 + long;
            let much = over([x - 84.0, 0.0, x + 84.0, MIRROR + 14.0]) + over([x - 172.0, top - 12.0, x + 172.0, top + 126.0]);
            if much < best.1 - 0.5 {
                best = ((x, long), much);
            }
        }
    }
    best.0
}

/// How far down the mirror's middle is: whoever's in it is where any TV shows them, ears and all.
const MIRROR: f32 = 48.0;

// --- Parked ----------------------------------------------------------------------------------------------------------------------------------

/// The windows in the back doors of a van that's parked.
fn panes(grown: f32) -> Path {
    Path::round(92.0 - grown, 40.0 - grown, 206.0 + grown * 2.0, 206.0 + grown * 2.0, 20.0 + grown).and(Path::round(342.0 - grown, 40.0 - grown, 206.0 + grown * 2.0, 206.0 + grown * 2.0, 20.0 + grown))
}

/// The goose, asleep on the ground with its head under a wing: what it's sitting on is at `y`.
fn asleep(s: &mut Stage, (x, y): P, k: f32) {
    let p = |a: f32, b: f32, r: f32, z: f32| (x + a * k, y + (b - 34.0) * k, r * k, z * k);
    s.fill(&Path::ellipse((x + 4.0 * k, y + 1.0), 84.0 * k, 9.0 * k), &Map::ID, faint([10, 0, 8], 0.75));
    let mut body = Solid::new([x - 110.0 * k, y - 130.0 * k, x + 120.0 * k, y + 12.0 * k], s.k);
    body.limb(&[p(-44.0, 4.0, 27.0, 0.0), p(-6.0, 0.0, 34.0, 0.0), p(40.0, 6.0, 24.0, 0.0), p(82.0, -4.0, 6.0, 0.0)], 0);
    body.limb(&[p(-54.0, -8.0, 17.0, 2.0), p(-62.0, -36.0, 12.0, 6.0), p(-48.0, -56.0, 11.0, 12.0), p(-26.0, -54.0, 12.0, 18.0), p(-10.0, -42.0, 14.0, 22.0)], 0);
    body.limb(&[p(4.0, -36.0, 6.0, 26.0), p(20.0, -26.0, 4.0, 26.0)], 1);
    body.onto(s, |f| lit_by(f.n, if f.part == 1 { [255, 138, 22] } else { [226, 230, 246] }, 0.3));
    for (n, long, wide, pale) in [(7, 100.0f32, 19.0f32, 0.2f32), (6, 62.0, 17.0, 0.9)] {
        for i in 0..n {
            let j = i as f32 / (n - 1) as f32;
            let a = lerp(-0.22, 0.26, j);
            let from = (x + lerp(2.0, -22.0, j) * k, y - 34.0 * k + lerp(-26.0, 12.0, j) * k);
            let l = long * (1.0 - 0.16 * (j - 0.4).abs()) * k;
            blade(s, from, (from.0 + a.cos() * l, from.1 + a.sin() * l), wide * k, 1.0, 0.40, pale);
        }
    }
    // An eye that's shut.
    let e = (x - 14.0 * k, y - 80.0 * k);
    s.fill(&Path::ribbon(&(0..=8).map(|i| i as f32 / 8.0 * PI).map(|a| (e.0 - a.cos() * 5.6 * k, e.1 + a.sin() * 3.4 * k)).collect::<Vec<_>>(), |_| 2.2 * k), &Map::ID, [30, 12, 34]);
}

/// The back of it, parked.
fn parked_goes(goes: &mut Vec<Go>, small: bool) {
    out_there(goes, [0.0, 640.0], 480.0);
    goes.push(Go::Do(|s, job| {
        back_fittings(s, paint_of(job.who), job.small);
        // What holds the glass: rubber, and a bright strip let into it.
        for (grown, c) in [(15.0f32, [4u8, 2, 8]), (11.0, [22, 18, 30])] {
            s.fill(&panes(grown), &Map::ID, c);
        }
        s.fill(&panes(8.0), &Map::ID, Paint::Along((0.0, 32.0), (0.0, 254.0), &[(0.0, [255, 255, 255]), (0.1, [150, 162, 196]), (0.5, [70, 74, 106]), (0.9, [120, 90, 100]), (1.0, [255, 190, 130])]));
        s.fill(&panes(5.0), &Map::ID, [6, 4, 10]);
    }));
    if !small {
        goes.push(Go::Do(|s, job| {
            asleep(s, (166.0, 398.0), 0.98);
            handle(s, (350.0, 416.0), 0.0, 0.8, 1.0);
            signature(s, (SAFE[2], SAFE[3] - 17.0), job.number);
        }));
    }
}

/// How a ticket lies under the wiper that's been let down on it.
const TICKET: Map = Map([0.99899, -0.04498, 446.0, 0.04498, 0.99899, 246.0]);

/// What it's been given for stopping, and what for: the song, by hand, on the first of its lines.
fn ticket(s: &mut Stage, text: &str, song: &str) {
    let m = TICKET;
    let sheet = Path::of(vec![(-110.0, 0.0), (110.0, 0.0), (110.0, 122.0), (96.0, 126.0), (-110.0, 124.0)]);
    s.fill(&sheet, &m.then(Map::shift(-6.0, 11.0)), faint([3, 0, 8], 0.55));
    s.fill(&sheet, &m, Paint::Along(m.at((-80.0, 0.0)), m.at((60.0, 124.0)), &[(0.0, [206, 196, 160]), (0.10, [255, 248, 216]), (0.6, HORIZON), (1.0, [226, 212, 170])]));
    // Its corner's come up.
    s.fill(&Path::of(vec![(110.0, 104.0), (96.0, 126.0), (90.0, 108.0)]), &m, Paint::Along(m.at((92.0, 108.0)), m.at((106.0, 118.0)), &[(0.0, [190, 176, 134]), (0.5, [255, 252, 232]), (1.0, [220, 206, 164])]));
    // The band across the top of it, checked as whoever writes them out has their hats.
    let mut dark = Path::default();
    for i in 0..22 {
        for j in 0..2 {
            if (i + j) % 2 == 0 {
                dark = dark.and(Path::rect(-110.0 + i as f32 * 10.0, 14.0 + j as f32 * 7.0, 10.0, 7.0));
            }
        }
    }
    s.fill(&dark, &m, OXBLOOD);
    let (word, cap) = look::fitted(look::cast_for(text, &BOLD), text, 27.0, 13.0, 192.0, 0.05);
    s.fill(&word.path().moved(&put(-word.wide * cap / 2.0, 36.0 + (27.0 - cap) / 2.0, cap, 0.0)), &m, [30, 8, 22]);
    for (y, long) in [(86.0f32, 192.0f32), (111.0, 126.0)] {
        s.fill(&Path::rect(-96.0, y, long, 0.9), &m, faint([90, 30, 40], 0.6));
    }
    if !song.trim().is_empty() {
        let (w, cap) = look::fitted(look::cast_for(song, &SIGNED), song.trim(), 11.0, 7.4, 182.0, 0.05);
        s.fill(&w.path().moved(&put(-91.0, 82.6 - cap, cap, -0.012)), &m, BIRO);
    }
    // Something to be read by a machine.
    let mut bars = Path::default();
    let mut x = 42.0;
    let mut i = 0;
    while x < 96.0 {
        let w = 1.0 + 2.6 * chance(i, 171);
        bars = bars.and(Path::rect(x, 92.0, w, 22.0));
        x += w + 1.2 + 2.2 * chance(i, 172);
        i += 1;
    }
    s.fill(&bars, &m, [26, 10, 22]);
    // The wiper that's been let down on it.
    let (from, to) = ((338.0, 258.0), (560.0, 246.0));
    for (w, dy, c, much) in [(9.0f32, 9.0f32, [3u8, 0, 8], 0.5f32), (7.0, 0.0, [10, 9, 14], 1.0), (1.8, -3.0, [196, 204, 226], 1.0)] {
        s.fill(&Path::ribbon(&[(from.0, from.1 + dy), (to.0, to.1 + dy)], |_| w), &Map::ID, faint(c, much));
    }
    let arm = [(500.0, 247.0), (548.0, 254.0), (580.0, 270.0)];
    s.fill(&Path::ribbon(&arm, |k| 7.0 + 5.0 * k), &Map::shift(-4.0, 9.0), faint([3, 0, 8], 0.45));
    s.fill(&Path::ribbon(&arm, |k| 7.0 + 5.0 * k), &Map::ID, [26, 24, 36]);
    s.fill(&Path::ribbon(&arm, |k| 1.6 + 1.4 * k), &Map::shift(-0.6, -2.4), [176, 184, 210]);
    s.fill(&Path::circle((580.0, 270.0), 12.0), &Map::ID, Paint::Along((0.0, 258.0), (0.0, 282.0), &CHROME));
    s.fill(&Path::circle((580.0, 270.0), 5.0), &Map::ID, [20, 18, 32]);
}

/// How long it's been there, on the ticket's other line.
fn stopped_for(s: &mut Stage, there: f32) {
    if there < 1.0 {
        return;
    }
    let n = there as u64;
    let time = if n < 3600 { format!("{}:{:02}", n / 60, n % 60) } else { format!("{}:{:02}:{:02}", n / 3600, n / 60 % 60, n % 60) };
    let (w, cap) = look::fitted(&SIGNED, &time, 13.0, 8.0, 116.0, 0.06);
    s.fill(&w.path().moved(&put(-89.0, 107.6 - cap, cap, -0.02)), &TICKET, BIRO);
}

const BIRO: Rgb = [34, 44, 150];

// --- The house ------------------------------------------------------------------------------------------------------------------------------

/// How much light there's on the painting: before the bolt, only what's over the horizon.
fn dark(s: &mut Stage, over: [f32; 2], lit: f32) {
    if lit >= 0.995 {
        return;
    }
    dimmed(s, over, |y| {
        let far = (y - LEVEL).abs() / if y < LEVEL { 26.0 } else { 9.0 };
        let glow = (-far * far).exp();
        [lerp(0.11 + 0.66 * glow, 1.0, lit), lerp(0.08 + 0.20 * glow, 1.0, lit), lerp(0.20 - 0.08 * glow, 1.0, lit)]
    });
}

/// Flakes in the paint, turned to the light one after another as the light goes by, or they do.
fn flakes(s: &mut Stage, x0: f32, [from, to]: [f32; 2], light: f32, much: f32, who: u32) {
    if s.small() || much <= 0.01 {
        return;
    }
    let (w, h, k) = (s.w, s.h, s.k);
    let px = s.pixels_mut().as_chunks_mut::<4>().0;
    for i in 0..900u32 {
        let (x, y) = (x0 + chance(i, 61) * DOOR, chance(i, 62) * 480.0);
        if x < from || x >= to {
            continue;
        }
        let bright = (chance(i, 63) * TAU + light).cos().max(0.0).powi(60) * much;
        if bright < 0.03 {
            continue;
        }
        let c = [[255.0f32, 244.0, 226.0], [226.0, 190.0, 255.0], [255.0, 176.0, 140.0]][(chance(i ^ who, 64) * 3.0) as usize % 3];
        let (px0, py0) = ((x * k) as usize, (y * k) as usize);
        for (dx, dy, k) in [(0, 0, 1.0f32), (1, 0, 0.5), (0, 1, 0.5)] {
            if px0 + dx < w && py0 + dy < h {
                let p = &mut px[(py0 + dy) * w + px0 + dx];
                (0..3).for_each(|c2| p[c2] = (f32::from(p[c2]) + c[2 - c2] * bright * k).min(255.0) as u8);
            }
        }
    }
}

/// The street in the lacquer: a lamp's long light, leaning, its middle at `x`.
fn sheen(s: &mut Stage, x: f32, wide: f32, much: f32, clip: [f32; 2]) {
    if much <= 0.01 || clip[0] >= clip[1] {
        return;
    }
    // A wide one, soft on both sides, and a narrower one in it, hard on one: a tube, and what it's in. What it comes to at each pixel across.
    let bands = [(-0.5, 1.0, [(0.0, 0.0), (0.25, 0.10), (0.5, 0.34), (0.75, 0.10), (1.0, 0.0)]), (-0.01, 0.34, [(0.0, 0.0), (0.10, 0.30), (0.35, 0.24), (0.7, 0.08), (1.0, 0.0)])];
    let k = s.k;
    let n = (wide * k).ceil().max(1.0) as usize;
    let mut across: Vec<[u8; 4]> = Vec::with_capacity(n);
    for i in 0..n {
        let u = (i as f32 + 0.5) / n as f32 - 0.5;
        let light: f32 = bands.iter().map(|(from, wide, stops)| {
            let v = (u - from) / wide;
            stops.windows(2).find(|p| (p[0].0..p[1].0).contains(&v)).map_or(0.0, |p| lerp(p[0].1, p[1].1, (v - p[0].0) / (p[1].0 - p[0].0)))
        }).sum();
        let c = |v: f32| (v * light * much).min(255.0) as u8;
        across.push([c(190.0), c(150.0), c(140.0), 0]);
    }
    let w = s.w;
    let (a, b) = ((clip[0] * k).max(0.0) as i32, ((clip[1] * k).max(0.0) as i32).min(w as i32));
    for (y, row) in s.pixels_mut().as_chunks_mut::<4>().0.chunks_exact_mut(w).enumerate() {
        // It leans.
        let from = ((x - wide / 2.0 - ((y as f32 + 0.5) / k - 240.0) / 480.0 * 110.0) * k).round() as i32;
        let (l, r) = (from.max(a), (from + n as i32).min(b));
        if l < r {
            for (o, c) in row[l as usize..r as usize].as_flattened_mut().iter_mut().zip(across[(l - from) as usize..(r - from) as usize].as_flattened()) {
                *o = o.saturating_add(*c);
            }
        }
    }
}

/// What's melted off the name's feet: slowly, and then all at once. `at` is where it hangs from.
fn drip(s: &mut Stage, at: P, since: f32, who: u32) {
    if since <= 0.0 {
        return;
    }
    let far = 30.0 + 64.0 * chance(who, 31);
    let slow = 11.0 * smooth(span(since, 0.0, 0.62));
    let gone = off(span(since, 0.58, 0.16));
    let tip = slow + far * gone;
    let r = 3.4 + 1.6 * chance(who, 32);
    let thin = lerp(1.0, 0.34, gone);
    // The run of it, and the drop at the end of that.
    let n = 14;
    let mut left: Vec<P> = Vec::with_capacity(n * 2 + 24);
    let mut right: Vec<P> = Vec::with_capacity(n);
    for i in 0..=n {
        let k = i as f32 / n as f32;
        let w = (r * 1.7 * (1.0 - k).powi(4) + r * thin * lerp(0.9, 0.62, k)).min(r * 2.2);
        left.push((at.0 - w, at.1 - 2.0 + tip * k));
        right.push((at.0 + w, at.1 - 2.0 + tip * k));
    }
    right.reverse();
    left.extend(right);
    let run = Path::of(left);
    let (top, low) = ((0.0, at.1 - 4.0), (0.0, at.1 + tip + r));
    s.fill(&run, &Map::shift(-2.0, 2.0), faint([20, 2, 8], 0.35));
    s.fill(&run, &Map::ID, Paint::Along(top, low, &[(0.0, HORIZON), (0.35, YELLOW), (0.7, ORANGE), (1.0, YELLOW)]));
    let drop = teardrop_down((at.0, at.1 + tip - 1.0), r * 1.12);
    s.fill(&drop, &Map::ID, Paint::Round((at.0 - r * 0.2, at.1 + tip), r * 1.9, &[(0.0, HORIZON), (0.45, YELLOW), (0.8, ORANGE), (1.0, FIRE)]));
    s.fill(&Path::circle((at.0 - r * 0.35, at.1 + tip - r * 0.2), r * 0.30), &Map::ID, [255, 255, 255]);
    s.glow.spot((at.0, at.1 + tip), 20.0, light(ORANGE, 0.45));
}

fn teardrop_down((x, y): P, r: f32) -> Path {
    Path::of(std::iter::once((x, y - r * 2.6)).chain((0..=16).map(|i| -0.42 + i as f32 / 16.0 * (PI + 0.84)).map(|a| (x + a.cos() * r, y + a.sin() * r))).collect())
}

/// Where the feet are that it runs off, in capitals.
const FEET: [P; 7] = [(0.94, 1.0), (1.09, 1.0), (1.42, 1.0), (1.59, 1.0), (2.0, 1.0), (2.15, 1.0), (0.43, 1.0)];

/// The side door's times, in seconds from when its ident begins: shut, struck, unlatched, rolling, and open.
const SHUT: f32 = frames(11.0);
const STRUCK: f32 = 0.60;
const UNLATCHED: f32 = 1.92;
const ROLLS: f32 = 2.08;
const OPEN: f32 = 2.56;
/// How long before the cut each ident begins.
const BEFORE: f32 = 1.1;

/// Where the door's edge is `at` seconds into its ident, having been at `from`, on its way to `to`. `stuck`: it doesn't go at the first pull.
fn rolling(at: f32, from: f32, to: f32, stuck: bool) -> f32 {
    // Slow to start, as fast as it gets when it hits, and a little way back off the rubber.
    let knock = |t: f32, far: f32| if t < 0.0 { 0.0 } else { far * (-t * 9.5).exp() * (t * PI / 0.115).sin().abs() };
    let late = if stuck { WAIT } else { 0.0 };
    if at < SHUT {
        from * (1.0 - (at.max(0.0) / SHUT).powf(2.3))
    } else if at < ROLLS + late {
        let tug = if stuck { let t = at - ROLLS; if t < 0.0 { 0.0 } else { 26.0 * smooth(span(t, 0.0, 0.10)) * (1.0 - smooth(span(t, 0.12, 0.14))) + knock(t - 0.26, 3.0) } } else { 0.0 };
        knock(at - SHUT, 7.0) + 3.0 * smooth(span(at, UNLATCHED + 0.05, 0.05)) * (1.0 - smooth(span(at, ROLLS, 0.2))) + tug
    } else {
        let k = span(at, ROLLS + late, OPEN - ROLLS);
        to * (0.35 * k * k + 0.65 * k.powi(3)) - knock(at - OPEN - late, 9.0)
    }
}

/// How much later a door that sticks goes.
const WAIT: f32 = 0.52;

/// What she paints for a song: a side door, a pair of back doors, and all of one side of a van.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Work {
    Door,
    Backs,
    Flank,
    Glass,
    Parked,
}

impl Work {
    const ALL: [Work; 5] = [Work::Door, Work::Backs, Work::Flank, Work::Glass, Work::Parked];

    fn wide(self) -> f32 {
        match self {
            Work::Door => DOOR,
            Work::Backs | Work::Glass | Work::Parked => 640.0,
            Work::Flank => LONG,
        }
    }

    /// What the evening's like behind it goes by this: no two of a song's are alike.
    fn out_there(self, job: &Job) -> u32 {
        job.who ^ [0, 0x5a5a, 0x33cc, 0x1c9b, 0x77e1][self as usize]
    }

    fn goes(self, small: bool) -> (Vec<Go>, Vec<usize>) {
        let (mut goes, mut laps) = (Vec::new(), Vec::new());
        match self {
            Work::Door => door_goes(&mut goes, small),
            Work::Backs => back_goes(&mut goes, small),
            Work::Flank => flank_goes(&mut goes, &mut laps, small),
            Work::Glass => glass_goes(&mut goes, small),
            Work::Parked => parked_goes(&mut goes, small),
        }
        (goes, laps)
    }
}

/// One of them, as far as it's got.
#[derive(Default)]
struct Painting {
    easel: Option<Easel>,
    done: Option<Panel>,
    /// How much of the name's before the fire at each place on it.
    front: Vec<u8>,
}

/// The two back doors as things to be swung: as they are lit, and as they are in the dark.
struct Leaves {
    w: usize,
    lit: Vec<[u8; 4]>,
    dark: Vec<[u8; 4]>,
    /// Whether they're as they're painted, or only the van's own paint, for as long as that isn't done.
    painted: bool,
}

pub(in super::super) struct Harrowgate {
    works: [Painting; Work::ALL.len()],
    bare: Option<Panel>,
    leaves: Option<Leaves>,
    /// What's down both sides of a video, but for its fire: the door that's open with its shade, what's screwed to that, and her stripes.
    sides: Option<[Decal; 3]>,
    /// The door's cap and its handle, where they are when its edge is at 0.
    fitted: Option<[Decal; 2]>,
    /// The cap that's the channel's mark, twice the size, and how far it's to its middle, by how far it's to its edge.
    stamped: Option<Sheet>,
    /// The long van's nose, with nothing where there's none of it.
    nose: Option<Panel>,
    /// All that's painted of it, for as long as that's only the front.
    fore: Option<Panel>,
    who: Option<(u32, usize, usize)>,
    /// How many she's done: it goes under each.
    number: u32,
    /// When she last put the brush down, on the pictures' own clock.
    brush: f64,
    /// When an ident was last on: it has work enough of its own.
    laid: f64,
    /// When it was last asked what it does to a video, and when it began to be, on the pictures' own clock.
    seen: f64,
    began: f64,
    /// The brightest place in the video, where a touch of white is, and when it was put there.
    star: Option<(P, f64)>,
    lines: Option<Painted>,
    /// Which play the last lines were of, and the song's name.
    song: Option<(u32, String)>,
    last: Option<Farewell>,
    film: Option<Film>,
    /// Where a picture's put together that isn't the one on the screen.
    room: Option<Stage>,
    hung: Option<Hung>,
    medal: Option<Sheet>,
    /// The ticket, and what's on it.
    given: Option<(String, Decal)>,
    /// When a pause began, and when it was last looked at.
    stopped: Option<(f64, f64)>,
    /// Where the held picture's seen through the back doors, at each pixel: how much of it, how light it is there, and what's on the glass.
    panes: Option<(usize, Vec<[u8; 4]>)>,
}

pub(in super::super) fn new() -> Harrowgate {
    Harrowgate { works: Default::default(), bare: None, leaves: None, sides: None, fitted: None, stamped: None, nose: None, fore: None, who: None, number: 0, brush: -9.0, laid: -9.0, seen: 0.0, began: 0.0, star: None, lines: None, song: None, last: None, film: None, room: None, hung: None, medal: None, given: None, stopped: None, panes: None }
}

/// How the light falls on a video of hers: down to her horizon, what's left of each of its colors, and what there is of the fire on it.
fn evening(y: f32, much: f32) -> ([f32; 3], [f32; 3]) {
    let up = ((LEVEL - y) / LEVEL).clamp(0.0, 1.0);
    let down = ((y - LEVEL) / (480.0 - LEVEL)).clamp(0.0, 1.0);
    let k = 0.80 * up.powf(0.85) * much;
    let j = (0.16 + 0.50 * down) * f32::from(u8::from(y >= LEVEL)) * much;
    let keep = [lerp(1.0, 0.40, k) * lerp(1.0, 0.74, j), lerp(1.0, 0.22, k) * lerp(1.0, 0.30, j), lerp(1.0, 0.58, k) * lerp(1.0, 0.34, j)];
    // Hard at the horizon, and going off above it.
    let line = if y < LEVEL { (-(LEVEL - y) / 34.0).exp() } else { (-(y - LEVEL) / 10.0).exp() * 0.8 };
    let glow = line * 0.36 * much;
    (keep, [255.0 * glow, 112.0 * glow, 20.0 * glow])
}

impl Harrowgate {
    /// A bit more of `which` of this song's: as many goes at it as get it to `far` of the way, at the least one.
    fn work(&mut self, s: &Stage, which: Work, who: u32, far: f32) {
        let now = Some((who, s.w, s.h));
        if self.who != now {
            (self.who, self.works, self.bare, self.leaves, self.sides, self.fitted, self.nose, self.fore, self.film, self.medal) = (now, Default::default(), None, None, None, None, None, None, None, None);
            // How many she's done: she's never lost count.
            self.number = 3100 + (chance(who, 25) * 1500.0) as u32;
        }
        let small = s.small();
        if self.bare.is_none() {
            let mut room = room(s, 160.0);
            let paint = paint_of(who);
            coat(&mut room, [0.0, 0.0, 160.0, 480.0], paint);
            edges(&mut room, DOOR, paint);
            self.bare = Some(Panel::of(&room, times(s)));
        }
        let mut one = true;
        while self.works[which as usize].done.is_none() {
            let work = &mut self.works[which as usize];
            let number = &mut self.number;
            let easel = work.easel.get_or_insert_with(|| {
                *number += 1;
                Easel::new(s, which, Job { who, small, number: *number })
            });
            if !one && easel.done() as f32 >= easel.all as f32 * far {
                break;
            }
            one = false;
            let more = easel.go(which);
            if more && which == Work::Flank && easel.laps.contains(&easel.done()) {
                if easel.done() == easel.laps[0] {
                    self.nose = Some(Panel::shaped(&easel.room, easel.times, &nose(), NOSE + 64.0));
                }
                if easel.times > 1 {
                    self.fore = Some(Panel::of(&easel.room, easel.times));
                }
                if easel.laps.get(2) == Some(&easel.done()) {
                    work.front = front(s, which);
                }
            }
            if !more {
                self.fore = None;
                work.done = Some(Panel::of(&easel.room, easel.times));
                work.front = match which {
                    Work::Parked => Vec::new(),
                    Work::Flank => std::mem::take(&mut work.front),
                    Work::Glass => fire_side(s, who),
                    _ => front(s, which),
                };
                work.easel = None;
            }
        }
        // And what's made of it, once it's dry.
        if let (Some(all), true) = (&self.works[which as usize].done, one || far >= 1.0) {
            if which == Work::Backs && self.leaves.as_ref().is_none_or(|l| !l.painted) {
                self.leaves = Some(leaves(s, all, true));
            }
            if which == Work::Glass {
                match &mut self.film {
                    None => self.film = Some(film(s, who)),
                    Some(film) => { film.more(s); }
                }
            }
        }
    }

    /// Whether there's nothing more of `which` to do.
    fn finished(&self, which: Work, small: bool) -> bool {
        self.works[which as usize].done.is_some() && match which {
            Work::Backs => self.leaves.as_ref().is_some_and(|l| l.painted),
            Work::Glass => self.film.as_ref().is_some_and(|f| small || f.stuck.len() == f.paths.len()),
            _ => true,
        }
    }

    /// Something of the next that isn't done, while there's a video on: a go at it now and then, whether there are many pictures or few.
    fn ahead(&mut self, s: &Stage, who: u32, now: f64) {
        if self.bare.is_some() && (0.0..0.032).contains(&(now - self.brush)) {
            return;
        }
        self.brush = now;
        let next = Work::ALL.into_iter().find(|w| self.who != Some((who, s.w, s.h)) || !self.finished(*w, s.small()));
        if let Some(which) = next {
            self.work(s, which, who, 0.0);
        } else if self.medal.is_none() && !s.small() {
            self.medal = Some(medal((chance(who, 23) * 3.0) as usize, (70.0 * s.k * 1.5) as usize));
        }
    }

    /// The fire in a painting whose left edge is at `x`, `burn` of it, behind the name that's in it.
    fn burning(&self, s: &mut Stage, which: Work, x: f32, lit: f32, burn: f32, air: &Air) {
        if burn <= 0.0 {
            return;
        }
        let k = s.k;
        let over = [x.max(0.0), s.wide().min(x + which.wide())];
        let wide = (which.wide() * k).round() as usize;
        let front = &self.works[which as usize].front;
        let x0 = (x * k).round() as i32;
        let tall = (58.0 + 26.0 * air.cue.loud + 12.0 * air.cue.kick) * if s.small() { 1.3 } else { 1.0 };
        let clear = |px: usize, py: usize| {
            let u = px as i32 - x0;
            if u < 0 || u as usize >= wide { return 1.0 }
            // On the long van it's only where the painting is.
            let there = if which == Work::Flank { smooth(((u as f32 / k - 440.0) / 70.0).min((LONG - 16.0 - u as f32 / k) / 40.0)) } else { 1.0 };
            there - there * f32::from(front.get(py * wide + u as usize).copied().unwrap_or(0)) / 255.0
        };
        fire(s, over, x, tall * burn, air.cue.t.rem_euclid(3600.0) as f32, lerp(0.35, 1.0, lit), clear);
    }

    /// The door with its edge at `x`, as `lit` as it is, and all that's alive on it.
    #[allow(clippy::too_many_arguments)]
    fn side(&self, s: &mut Stage, x: f32, down: f32, smear: f32, lit: f32, air: &Air, burn: f32) {
        let over = [x.max(0.0), s.wide().min(x + DOOR)];
        if over[1] <= over[0] {
            return;
        }
        // Its shade on what's behind it; or as it comes back off the rubber, only the dark there.
        if x > 0.0 && x < 14.0 {
            let k = s.k;
            s.fill(&Path::rect(-1.0, -1.0, (x * k).ceil() / k + 1.0, 482.0), &Map::ID, [2, 1, 4]);
        } else if x > 0.0 {
            let far = 34.0;
            s.each(&Path::rect(x - far, 0.0, far, 480.0), &Map::ID, How::Over, |u, _| ([4, 0, 10], (1.0 - (x - u) / far).powi(2) * 0.62));
        }
        match (&self.works[Work::Door as usize].done, &self.bare) {
            (Some(door), _) => door.onto(s, x, down, smear, over),
            (_, Some(bare)) => {
                // Not painted yet, and it's dark.
                plain(s, bare, x, down, smear, over);
            }
            _ => {}
        }
        dark(s, over, lit);
        self.burning(s, Work::Door, x, lit, burn, air);
    }

    /// What was on the door before she was: its cap and its handle.
    fn fittings(&self, s: &mut Stage, x: f32, down: f32, lit: f32, turn: f32) {
        let small = s.small();
        // On a set it's higher up, off the 1.
        let moon = if small { (x + 598.0, 48.0 + down) } else { (x + MOON.0, MOON.1 + down) };
        if x + MOON.0 - 50.0 < s.wide() {
            if let (Some([it, _]), false) = (&self.fitted, small) {
                it.over(s, (x, down));
            } else {
                cap(s, moon, 44.0, 0.0, false);
            }
            s.fill(&Path::sided(moon, 44.0 * 1.02, 72, 0.0), &Map::ID, faint(NIGHT, 0.66 * (1.0 - lit)));
        }
        if let (Some([_, handle]), true, false) = (&self.fitted, turn == 0.0 && lit >= 1.0, small) {
            return handle.over(s, (x, down));
        }
        handle(s, (x + HANDLE.0 + if small { 14.0 } else { 0.0 }, HANDLE.1 + down - if small { 50.0 } else { 0.0 }), turn, if small { 1.35 } else { 1.0 }, lit);
    }
}

impl Harrowgate {
    /// Evening, over the video that's on the stage; and a touch of white on whatever's brightest in it.
    fn dusk(&mut self, s: &mut Stage, much: f32, air: &Air) {
        let (w, k) = (s.w, s.k);
        for (y, row) in s.pixels_mut().as_chunks_mut::<4>().0.chunks_exact_mut(w).enumerate() {
            let ([r, g, b], [ar, ag, ab]) = evening((y as f32 + 0.5) / k, much);
            let by = [b, g, r, 1.0].map(|v| (v * 256.0) as u16);
            let and = [ab, ag, ar, 0.0].map(|v| v as u16);
            for p in row {
                *p = std::array::from_fn(|c| (((u16::from(p[c]) * by[c]) >> 8) + and[c]).min(255) as u8);
            }
        }
        if s.small() {
            return;
        }
        let now = air.cue.t;
        if air.cue.beat.is_multiple_of(4) && air.cue.loud > 0.02 && self.star.is_none_or(|(_, at)| !(0.0..2.0).contains(&(now - at))) {
            let mut best = (170u32, None);
            let px = s.pixels().as_chunks::<4>().0;
            for y in (24..s.h.saturating_sub(24)).step_by(6) {
                for x in (24..((parked(false) - 30.0) * k) as usize).step_by(6) {
                    let p = px[(y * w + x).min(px.len() - 1)];
                    let v = u32::from(p[0]) + u32::from(p[1]) * 2 + u32::from(p[2]);
                    if v > best.0 {
                        best = (v, Some((x as f32 / k, y as f32 / k)));
                    }
                }
            }
            self.star = best.1.map(|at| (at, now)).or(Some(((-99.0, -99.0), now)));
        }
        if let Some((at, when)) = self.star {
            let since = (now - when) as f32;
            let k = (1.0 - span(since, frames(2.0), frames(7.0))) * span(since, 0.0, frames(1.0));
            touch(s, at, 26.0 * (0.6 + 0.4 * k), k * much);
        }
    }

    /// What's down the sides of a video once it's all there.
    fn settled(&self, s: &Stage, air: &Air) -> [Decal; 3] {
        let x = parked(false);
        let door = Decal::lifted(s, [x - 35.0, 0.0, 640.0, 480.0], |s| self.side(s, x, 0.0, 0.0, 0.92, air, 0.0));
        let on_it = Decal::lifted(s, [x - 4.0, 0.0, 640.0, 480.0], |s| {
            self.striped(s, x, 1.0, 1.0);
            self.fittings(s, x, 0.0, 0.92, 0.0);
        });
        let stripes = Decal::lifted(s, [0.0, 20.0, STRIPE + 38.0, 470.0], |s| self.striped(s, x, 1.0, 1.0));
        [door, on_it, stripes]
    }

    /// Her stripes: down the edge of the door that's open, at `x`, and down the other side of the picture, `far` of the way.
    fn striped(&self, s: &mut Stage, x: f32, far: f32, much: f32) {
        let k = out(far);
        for (at, flip, ends) in [(x + 22.0, 1.0f32, false), (STRIPE - (STRIPE + 28.0) * (1.0 - much), -1.0, true)] {
            if k <= 0.02 {
                continue;
            }
            let (top, low) = if ends { (74.0, 406.0) } else { (20.0, 462.0) };
            pinstripe(s, &(0..=24).map(|i| (at, lerp(top, lerp(top + 6.0, low, k), i as f32 / 24.0))).collect::<Vec<_>>(), flip, 1.0);
            if ends {
                scroll(s, (at, top), -FRAC_PI_2, 1.0);
                if far > 0.8 {
                    scroll(s, (at, low), FRAC_PI_2, out(span(far, 0.8, 0.2)));
                }
            }
        }
    }
}

/// What a striper ends a line with: curls each side of a teardrop, going on `way`, `far` drawn.
fn scroll(s: &mut Stage, at: P, way: f32, far: f32) {
    let mut all = Path::default();
    for (turn, big, side) in [(0.34f32, 62.0f32, 1.0f32), (-0.34, 50.0, -1.0), (0.95, 34.0, 1.0), (-0.95, 28.0, -1.0)] {
        let line = curl(at, way + turn, big, side);
        let n = ((line.len() as f32 * far) as usize).max(3).min(line.len());
        all = all.and(Path::ribbon(&line[..n], |k| 2.6 * (1.0 - k).powf(0.7) * (k * 6.0).min(1.0) + 0.7));
        if far > 0.9 {
            let end = line[line.len() - 1];
            all.runs.push(Path::sided(end, 1.7, 10, 0.0).runs.remove(0));
        }
    }
    let (sin, cos) = way.sin_cos();
    all = all.and(teardrop((at.0 + cos * 7.0, at.1 + sin * 7.0), way, 34.0 * far, 5.6));
    s.fill(&all, &Map::shift(0.9, 1.3), faint([4, 2, 10], 0.45));
    s.fill(&all, &Map::ID, MINT);
}

/// How far in from the left the stripe is that's down that side of a video.
const STRIPE: f32 = 44.0;

/// How big the channel's mark is where it's kept.
const STAMPED: f32 = 58.0;

/// How long a wiper has to take a song's lines off.
const WIPES: f32 = 0.72;

/// The name, as what's before the fire: all of it, but for the last of its feet, that the fire's round.
fn front(s: &Stage, which: Work) -> Vec<u8> {
    let mut room = Stage::new((which.wide() * s.k).round() as usize, s.h);
    room.ground([0, 0, 0]);
    let ((left, top), cap) = place_of(which, s.small());
    let feet = [(0.0, [255u8; 3]), (0.90, [255; 3]), (1.0, [70; 3])];
    let mut path = hers();
    if which == Work::Backs {
        path = path.and(Path::rect(0.88, 0.0, 0.26, 1.0)).and(Path::rect(1.37, 0.0, 0.26, 1.0));
    }
    room.fill(&path, &put(left, top, cap, 0.0), Paint::Along((0.0, top), (0.0, LEVEL + 1.0), &feet));
    room.pixels().as_chunks::<4>().0.iter().map(|p| p[1]).collect()
}

/// The same for a windscreen: no fire on what's film, nor on the line round it.
fn fire_side(s: &Stage, who: u32) -> Vec<u8> {
    let mut room = Stage::new(s.w, s.h);
    room.ground([0, 0, 0]);
    let paths = films(s.small(), who);
    for (dx, dy) in [(0.0, 0.0), (-5.0, 0.0), (5.0, 0.0), (0.0, -5.0), (-3.6, -3.6), (3.6, -3.6)] {
        paths.iter().for_each(|p| room.fill(p, &Map::shift(dx, dy), [255; 3]));
    }
    room.pixels().as_chunks::<4>().0.iter().map(|p| p[1]).collect()
}

/// A pair of doors, cut down the middle.
fn leaves(s: &Stage, all: &Panel, painted: bool) -> Leaves {
    let mut room = Stage::new(s.w, s.h);
    if painted {
        all.onto(&mut room, 0.0, 0.0, 0.0, [0.0, 640.0]);
    } else {
        plain(&mut room, all, 0.0, 0.0, 0.0, [0.0, 640.0]);
    }
    // With its last row again below it, so that what's between two rows can be asked for anywhere.
    let kept = |room: &Stage| {
        let mut px = room.pixels().as_chunks::<4>().0.to_vec();
        px.extend_from_within(px.len() - room.w..);
        px.extend_from_within(px.len() - 1..);
        px
    };
    let lit = kept(&room);
    dark(&mut room, [0.0, 640.0], 0.0);
    Leaves { w: s.w, lit, dark: kept(&room), painted }
}

/// What's `k` sixteenths of the way from one color to another, all three parts of them at once.
fn between(a: u32, b: u32, k: u32) -> u32 {
    let two = |a: u32, b: u32| ((a & 0xff_00ff) * (16 - k) + (b & 0xff_00ff) * k) >> 4 & 0xff_00ff;
    two(a, b) | two(a >> 8, b >> 8) << 8
}

/// What there is of a door that's swung, in one of the picture's columns: a column of its painting, and how much nearer that is than when it's shut
/// (as 1 over it); or its edge, all of one color.
#[derive(Clone, Copy)]
enum Slat {
    None,
    Face(f32, f32),
    Edge([u8; 3]),
}

/// How thick a door is, and what's round it: rubber, and the light on that.
const THICK: f32 = 26.0;
const RUBBER: [(f32, Rgb); 5] = [(0.0, [120, 116, 140]), (0.18, [40, 36, 52]), (0.4, [10, 8, 14]), (0.7, [44, 40, 56]), (1.0, [4, 3, 8])];

/// What's in the column at `x` of the door hung on `side` (1 the left, -1 the right), `a` radians open towards you.
fn slat(x: f32, side: f32, a: f32) -> Slat {
    let (sin, cos) = a.sin_cos();
    let m = side * (x - 320.0) / EYE;
    // How far from its hinge what's there is.
    let d = (320.0 + EYE * m) / (cos + m * sin).max(1e-4);
    if (0.0..320.0).contains(&d) {
        return Slat::Face(if side > 0.0 { d } else { 640.0 - d }, 1.0 - d * sin / EYE);
    }
    let of = |thick: f32| (320.0 * (cos - 1.0) + thick * sin) / (1.0 - (320.0 * sin - thick * cos) / EYE) / EYE;
    let (from, to) = (of(0.0), of(THICK));
    if to > from && (from..to).contains(&m) {
        let [r, g, b] = along(&RUBBER, (m - from) / (to - from));
        return Slat::Edge([b, g, r]);
    }
    Slat::None
}

/// The van's own paint from `x` on, which there's a hand's breadth of: with its edge once, and what's after that over and over.
fn plain(s: &mut Stage, bare: &Panel, x: f32, down: f32, smear: f32, over: [f32; 2]) {
    let edge = 60.0;
    bare.onto(s, x, down, smear, over);
    let mut at = x + 160.0 - edge;
    while at < over[1] {
        bare.onto(s, at, down, smear, [over[0].max(at + edge - 2.0), over[1]]);
        at += 160.0 - edge;
    }
}

impl Harrowgate {
    /// A song's last lines: the evening through its title, the van going home along it with the night after it, and the stars.
    fn farewell(&mut self, s: &mut Stage, lines: &Lines, key: String, t: f32, left: f32, air: &Air) {
        if self.last.as_ref().is_none_or(|l| l.of != key) {
            self.last = Some(farewell(s, lines, key));
        } else if let Some(p) = &mut self.last {
            p.more(s, lines, air.seed, false);
        }
        let Some(p) = &mut self.last else { return };
        if t > frames(9.0) {
            p.more(s, lines, air.seed, true);
        }
        let go = |n: f32| smooth(span(t, frames(n * 2.6), frames(5.0)));
        let goes = [go(0.0), go(1.0), go(2.0)];
        // At the end it's all as it was before she came: it goes a speck at a time.
        let stays = span(left, 0.0, 0.55);
        let k = s.k;
        let keep = |x: f32, y: f32| if stays >= 1.0 { 1.0 } else { ((stays * 1.7 - speck((x * k) as usize, (y * k) as usize) * 0.7) * 1.4).clamp(0.0, 1.0) };
        if goes[2] >= 1.0 && stays >= 1.0 {
            p.cloud.over(s, (0.0, 0.0));
        } else {
            p.cloud.onto(s, |x, y| if goes[2] < 1.0 { p.cloud.gone_over(x, y, goes) } else { keep(x, y) });
        }
        // The van's on its way as soon as there's a road, and gone with time for the stars.
        let long = (t + left).max(4.0);
        let trip = span(t, 0.9, (long - 3.3).max(1.6));
        let [l, r] = p.ends;
        let size = (p.cap * 0.0118).clamp(0.4, 1.15);
        let x = lerp(l - 170.0 * size, r + 50.0, trip);
        // What's behind it is night already.
        let behind = |u: f32| smooth((x - 60.0 * size - u) / 150.0 + if trip >= 1.0 { 1.0 } else { 0.0 });
        let [x0, y0, w, h] = p.at;
        let wide = p.room.w;
        let hand = span(t, frames(26.0), frames(14.0));
        if hand >= 1.0 && stays >= 1.0 {
            p.rest.over(s, (0.0, 0.0));
        } else if hand > 0.0 {
            p.rest.onto(s, |x, y| if hand < 1.0 { passing(x, CREDITS, CREDITS + CREDITS_WIDE, hand) } else { keep(x, y) });
        }
        if w == 0 || h == 0 || p.made < 2 || p.room.w != s.w || p.room.h != s.h {
            return;
        }
        let across: Vec<i32> = (0..w).map(|i| (behind((x0 + i) as f32 / k) * 256.0) as i32).collect();
        // Only where there's a letter to see it through.
        for (j, ((a, b), seen)) in p.evening.chunks_exact(w).zip(p.night.chunks_exact(w)).zip(p.window.chunks_exact(w)).enumerate() {
            let row = &mut p.room.pixels_mut().as_chunks_mut::<4>().0[(y0 + j) * wide + x0..][..w];
            for ((((o, a), b), k), (there, _)) in row.iter_mut().zip(a).zip(b).zip(&across).zip(seen) {
                if *there > 0 {
                    *o = std::array::from_fn(|c| (i32::from(a[c]) + (((i32::from(b[c]) - i32::from(a[c])) * k) >> 8)) as u8);
                }
            }
        }
        let paint = PAINTS[(chance(air.seed, 2) * 4.0) as usize & 3];
        // The sun, on its way down behind where it's going.
        let low = LEVEL - 26.0 + 60.0 * span(t, 0.0, long * 0.7);
        let sun = Path::circle((r - 74.0, low), 30.0);
        if low - 30.0 < LEVEL {
            let light_of = 1.0 - behind(r - 74.0);
            p.room.glow.spot((r - 74.0, low.min(LEVEL)), 130.0, light([255, 170, 60], 0.9 * light_of));
            p.room.each(&sun, &Map::ID, How::Over, |_, y| ([255, 250, 214], if y < LEVEL { light_of } else { 0.0 }));
        }
        for i in 0..90u32 {
            let (u, v) = (lerp(l, r, chance(i, 131)), LEVEL - 14.0 - 200.0 * chance(i, 132));
            let on = (behind(u) - 0.55) * 2.2 * (0.65 + 0.35 * (t * (2.0 + 5.0 * chance(i, 133)) + i as f32).sin());
            if on > 0.0 {
                let r = 0.9 + 1.5 * chance(i, 134).powi(3);
                p.room.fill(&Path::circle((u, v), r), &Map::ID, faint([255, 250, 236], on.min(1.0)));
                if i % 9 == 0 {
                    p.room.glint((u, v), 9.0, 4, 0.0, [on.min(1.0) * 0.8; 3]);
                }
            }
        }
        if trip > 0.0 && trip < 1.0 {
            going_home(&mut p.room, (x, LEVEL + p.cap * 0.13), size, paint, t);
        }
        p.room.develop();
        // Through the title, as far as it's been cut.
        let cut = smooth(span(t, frames(11.0), frames(13.0)));
        let from = p.room.pixels().as_chunks::<4>().0;
        let px = s.pixels_mut().as_chunks_mut::<4>().0;
        for (j, row) in p.window.chunks_exact(w).enumerate() {
            let at = (y0 + j) * wide + x0;
            let y = (y0 + j) as f32 / k;
            for (i, ((o, c), (a, shade))) in px[at..][..w].iter_mut().zip(&from[at..][..w]).zip(row).enumerate() {
                if *a == 0 {
                    continue;
                }
                if cut >= 1.0 && stays >= 1.0 && *a == 255 {
                    let shade = u32::from(*shade) + 1;
                    (0..3).for_each(|n| o[n] = ((u32::from(c[n]) * shade) >> 8) as u8);
                    continue;
                }
                let x = (x0 + i) as f32 / k;
                let a = if cut < 1.0 { (f32::from(*a) * passing(x, l, r, cut)) as i32 } else if stays < 1.0 { (f32::from(*a) * keep(x, y)) as i32 } else { i32::from(*a) };
                (0..3).for_each(|n| o[n] = ((i32::from(o[n]) * (255 - a) + i32::from(c[n]) * i32::from(*shade) / 255 * a) / 255) as u8);
            }
        }
        if cut >= 1.0 && stays >= 1.0 {
            p.rim.over(s, (0.0, 0.0));
        } else if cut > 0.0 {
            p.rim.onto(s, |x, y| if cut < 1.0 { passing(x, l, r, cut) } else { keep(x, y) });
        }
        for (i, at) in p.touches.iter().enumerate() {
            let on = t - frames(27.0) - i as f32 * frames(5.0);
            if on > 0.0 && stays >= 1.0 {
                let flash = 1.0 - out(span(on, 0.0, 0.34));
                touch(s, *at, 15.0 + 28.0 * flash, 1.0);
            }
        }
        s.develop();
    }

    /// The side door: shut on one video, struck, and rolled back off the next.
    fn side_door(&mut self, s: &mut Stage, at: f32, air: &Air) {
        self.work(s, Work::Door, air.seed, if at > STRUCK - 0.04 { 9.0 } else { (at - SHUT) / 0.36 });
        if self.fitted.is_none() && !s.small() {
            let moon = Decal::lifted(s, [MOON.0 - 66.0, 0.0, 640.0, MOON.1 + 70.0], |s| cap(s, MOON, 44.0, 0.0, false));
            let grip = Decal::lifted(s, [0.0, HANDLE.1 - 50.0, HANDLE.0 + 50.0, HANDLE.1 + 60.0], |s| handle(s, HANDLE, 0.0, 1.0, 1.0));
            self.fitted = Some([moon, grip]);
        }
        let stuck = air.chance(12) < 1.0 / 12.0;
        let to = parked(s.small());
        let from = if air.still.is_some() { 676.0 } else { to };
        let x = rolling(at, from, to, stuck);
        let speed = (x - rolling(at - 1.0 / 60.0, from, to, stuck)).abs();
        let since = at - STRUCK;
        // The bolt's what lights it: in three frames, to stay.
        let lit = if since < 0.0 { 0.0 } else { 0.35 + 0.65 * span(since, 0.0, frames(3.0)) } - 0.08 * smooth(span(at, ROLLS, OPEN - ROLLS));
        let shut = at - SHUT;
        let down = if shut > 0.0 { 2.2 * rung(shut, 11.0, 13.0) } else { 0.0 };
        let late = if stuck { WAIT } else { 0.0 };
        let grip = |t: f32| past(span(t, 0.0, frames(4.0)), 1.4) * (1.0 - smooth(span(t, 0.20, 0.12)));
        let turn = -0.70 * (grip(at - UNLATCHED) + if stuck { grip(at - UNLATCHED - late) } else { 0.0 });
        // It flares as it's lit, and then it burns by the song.
        let burn = if since < 0.0 { 0.20 } else { 0.20 + 0.80 * out(span(since, 0.0, 0.4)) + 0.7 * rung(since - 0.05, 0.9, 4.0).max(0.0) * smooth(span(since, 0.0, 0.10)) };
        self.side(s, x, down, if speed > 2.0 { speed } else { 0.0 }, lit, air, burn);
        self.fittings(s, x, down, lit, turn);
        if s.small() {
            bolt(s, (x + MOON.0 - 60.0, MOON.1 + 30.0), (320.0, 40.0), (x + HANDLE.0, HANDLE.1 - 60.0), since, air.seed);
            s.develop();
            return;
        }
        if at > OPEN {
            // It's as it'll be for the rest of the song, and her line goes down it.
            self.striped(s, x, span(at, OPEN + late, frames(14.0)), 1.0);
            self.fittings(s, x, 0.0, lit, turn);
        }
        let over = [x.max(0.0), 640.0];
        let u = |(a, b): P| (x + LEFT + a * CAP, LEVEL - CAP + b * CAP + down);
        // A car going by outside, long after; and the street, as the door stops in it.
        flakes(s, x, over, x * 0.022 + at * 0.7, 0.8 - 0.35 * lit, air.seed);
        sheen(s, x * -0.55 + 430.0 + 22.0 * rung(shut, 2.2, 5.0), 240.0, 0.62 - 0.12 * lit, over);
        let car = span(at, 1.22, 0.52);
        if car > 0.0 && car < 1.0 {
            sheen(s, lerp(800.0, -140.0, car), 260.0, 1.1 * (car * PI).sin(), over);
            flakes(s, x, over, car * 9.0 + 1.0, 1.0, air.seed ^ 5);
        }
        if since > 0.0 {
            let n = 3 + (air.chance(31) * 5.0) as usize;
            for i in 0..n.min(FEET.len()) {
                let j = (i * 3 + air.seed as usize) % FEET.len();
                drip(s, u(FEET[j]), since - 0.10 - i as f32 * 0.13, air.seed ^ i as u32);
            }
            for (i, (p, r)) in TOUCHES.into_iter().enumerate() {
                let on = since - 0.34 - i as f32 * frames(3.0);
                if on > 0.0 {
                    let flash = 1.0 - out(span(on, 0.0, 0.34));
                    touch(s, u(p), (24.0 + 46.0 * flash) * r, 1.0);
                    s.glow.spot(u(p), 30.0 * r, [0.7 * flash; 3]);
                }
            }
            // Its eye's an ember.
            if on_the_door(air.seed) == 0 {
                s.glow.spot((x + 319.0, 38.0), 16.0 + 12.0 * air.cue.kick, light(ORANGE, 0.5 + 1.1 * air.cue.kick));
            }
            embers(s, over, x, at + 40.0, smooth(span(since, 0.05, 0.5)));
        }
        let to = (x + HANDLE.0 - 40.0, HANDLE.1 - 6.0);
        bolt(s, (x + MOON.0 - 34.0, MOON.1 + 14.0), (x + 300.0, 140.0), to, since, air.seed);
        sparks(s, to, since - frames(2.0), 22, air.seed, 90.0);
        s.develop();
    }

    /// The back doors: they swing to, something's shot through what locks them, which makes an "H" of it, and they're thrown open.
    fn back_doors(&mut self, s: &mut Stage, at: f32, air: &Air) {
        // They're shut in the dark, and there's till the light comes to paint them.
        self.work(s, Work::Backs, air.seed, if at > LOCKED - 0.04 { 9.0 } else { (at - SHUT) / 0.50 });
        if let (None, Some(bare)) = (&self.leaves, &self.bare) {
            self.leaves = Some(leaves(s, bare, false));
        }
        let who = air.seed;
        // One time in twelve it doesn't go home at the first try.
        let jams = air.chance(13) < 1.0 / 12.0;
        let late = if jams { 0.34 } else { 0.0 };
        let (home, back, open) = (LOCKED + late, 1.85 + late, 2.10 + late);
        let lead = if air.chance(14) < 0.5 { 0 } else { 1 };
        let ajar = |n: usize, t: f32| {
            let from = if n == lead { 0.0 } else { frames(3.0) };
            let knock = |t: f32, far: f32| if t < 0.0 { 0.0 } else { far * (-t * 9.0).exp() * (t * PI / 0.12).sin().abs() };
            if t < open {
                let k = span(t, from, SHUT);
                WIDE_OPEN * (1.0 - k.powf(2.4)) + knock(t - from - SHUT, 0.045)
            } else {
                WIDE_OPEN * off(span(t, open + from * 0.7, 0.44)).powf(0.72)
            }
        };
        let since = at - home;
        let lit = if since < 0.0 { 0.0 } else { 0.35 + 0.65 * span(since, 0.0, frames(3.0)) };
        let now = [ajar(0, at), ajar(1, at)];
        let swung = now.iter().any(|a| *a > 0.002);
        // It dies down as what kept it in is drawn.
        let kept = 1.0 - smooth(span(at, back, open - back));
        let burn = if since < 0.0 { 0.20 } else { 0.20 + 0.80 * out(span(since, 0.0, 0.4)) + 0.7 * rung(since - 0.05, 0.9, 4.0).max(0.0) * smooth(span(since, 0.0, 0.10)) } * lerp(0.12, 1.0, kept);
        if swung {
            for n in [1 - lead, lead] {
                if now[n] < WIDE_OPEN - 1e-3 {
                    self.leaf(s, n, now[n], ajar(n, at - 1.0 / 60.0), lit);
                }
            }
        } else if let Some(all) = &self.works[Work::Backs as usize].done {
            all.onto(s, 0.0, 0.0, 0.0, [0.0, 640.0]);
            dark(s, [0.0, 640.0], lit);
            self.burning(s, Work::Backs, 0.0, lit, burn, air);
        } else if let Some(bare) = &self.bare {
            plain(s, bare, 0.0, 0.0, 0.0, [0.0, 640.0]);
            dark(s, [0.0, 640.0], lit);
        }
        if s.small() {
            if !swung {
                small_pipe(s, at, home, back);
                bolt(s, (320.0, -10.0), (330.0, 240.0), (320.0, 490.0), since, who);
            }
            s.develop();
            return;
        }
        if !swung {
            if lit < 1.0 {
                for x in TUBES {
                    s.fill(&Path::rect(x - TUBE * 0.34, LEVEL - CAP + 8.0, 4.0, CAP - 16.0), &Map::ID, faint([190, 206, 255], 0.20 * (1.0 - lit)));
                }
            }
            let which = [Pipe::Bar, Pipe::Sword, Pipe::Drumstick, Pipe::Spanner][(air.chance(15) * 4.0) as usize & 3];
            // In from the right, as hard as it'll go; held; and drawn, hot from what it's been keeping in.
            let rest = 246.0;
            let x = move |t: f32| {
                let far = 480.0;
                let first = if jams { let k = span(t, LOCKED - 0.10, frames(3.0)); far * (1.0 - k * 0.80) + 26.0 * rung(t - LOCKED, 9.0, 12.0) * f32::from(u8::from(t >= LOCKED)) } else { far };
                let begins = home - frames(4.0);
                if t < begins {
                    rest + first
                } else if t < back {
                    let k = span(t, begins, frames(4.0));
                    rest + first * (1.0 - k.powf(1.5)) + 9.0 * rung(t - home, 7.0, 13.0) * f32::from(u8::from(t >= home))
                } else {
                    rest - 5.0 * (span(t, back, 0.06) * PI).sin() + far * off(span(t, back + 0.04, frames(5.0))) * 1.1
                }
            };
            if x(at) < 640.0 {
                pipe(s, which, at, x, smooth(span(at, back - 0.22, 0.22)));
            }
            if since >= 0.0 {
                sheen(s, 330.0 + 18.0 * rung(since, 2.2, 5.0), 250.0, 0.44, [0.0, 640.0]);
                let car = span(at, home + 0.45, 0.5);
                sheen(s, lerp(-140.0, 800.0, car), 260.0, 1.0 * (car * PI).sin(), [0.0, 640.0]);
                embers(s, [0.0, 640.0], 0.0, at + 70.0, smooth(span(since, 0.05, 0.5)) * kept);
                for (i, (p, r)) in TOUCHES.into_iter().enumerate() {
                    let on = since - 0.24 - i as f32 * frames(3.0);
                    if on > 0.0 && at < open {
                        let flash = 1.0 - out(span(on, 0.0, 0.34));
                        let p = (LEFT + p.0 * CAP, LEVEL - CAP + p.1 * CAP);
                        touch(s, p, (24.0 * kept + 46.0 * flash) * r, 1.0);
                        s.glow.spot(p, 30.0 * r, [0.7 * flash; 3]);
                    }
                }
                // Its eyes: the fourth's behind the 1, and so is most of the third.
                for (x, y, much) in [(162.0, 46.0, 1.0), (202.0, 160.0, 1.0), (478.0, 46.0, 0.45)] {
                    s.glow.spot((x, y), 20.0 + 14.0 * air.cue.kick, light(ORANGE, (0.20 + 0.9 * air.cue.kick) * much * kept));
                }
                for x in [32.0f32, 608.0] {
                    s.glow.spot((x, 404.0), 60.0, light([255, 40, 30], 0.55 * kept));
                }
            }
            // Down the join, from the top of the van to the bumper.
            bolt(s, (320.0, -8.0), (320.0, 240.0), (320.0, 486.0), since, who);
            sparks(s, (TUBES[1] + 20.0, ACROSS), since, 14, who, 60.0);
            sparks(s, (TUBES[0] - 14.0, ACROSS), since - 0.02, 10, who ^ 9, 60.0);
            if jams {
                sparks(s, (TUBES[1] + 26.0, ACROSS), at - LOCKED, 8, who ^ 3, 40.0);
            }
        }
        s.develop();
    }

    /// The long van: past, and it slows down for its name, and past.
    fn long_van(&mut self, s: &mut Stage, at: f32, air: &Air) {
        let small = s.small();
        let due = self.works[Work::Flank as usize].easel.as_ref().filter(|e| e.job.who == air.seed && !small).map_or(if small { at / 0.34 } else { 0.0 }, |e| e.due(at));
        self.work(s, Work::Flank, air.seed, due);
        let who = air.seed;
        // To the pixel while its nose is there, as that's put on by itself.
        let x = driven(at);
        let x = if x > -NOSE - 20.0 { (x * s.k).round() / s.k } else { x };
        let step = driven(at - 1.0 / 60.0) - driven(at);
        let wide = s.wide();
        // It dips as it brakes, comes up again on its springs, and squats as it goes.
        let down = 9.0 * hopped(span(at, BRAKES, SLOW - BRAKES + 0.12)) - 6.0 * rung(at - SLOW - 0.12, 2.1, 4.6).min(1.0) * smooth(span(at, SLOW + 0.12, 0.1)) + 5.0 * smooth(span(at, LEAVES, 0.16)) * (1.0 - smooth(span(at, LEAVES + 0.3, 0.3)));
        // Its lamps, before it.
        let ahead = smooth(span(at, -0.02, 0.16)) * (1.0 - smooth(span(-x, 60.0, 260.0)));
        if ahead > 0.0 && !small {
            let from = (x + 24.0, 250.0 + down);
            let beam = Path::of(vec![from, (from.0 - 560.0, 150.0), (from.0 - 560.0, 420.0), (from.0, from.1 + 14.0)]);
            s.glow.fill(&beam, &Map::ID, light(HORIZON, 0.22 * ahead));
            s.glow.blur(16.0);
            s.glow.spot(from, 190.0, light(HORIZON, 1.3 * ahead));
            s.glow.spot(from, 60.0, light([255, 255, 255], 2.2 * ahead));
            s.develop();
        }
        let flank = &self.works[Work::Flank as usize];
        let wet = flank.easel.as_ref().filter(|e| e.times == 1 && e.laps.first().is_some_and(|n| e.done() >= *n)).map(|e| (e.room.w, e.room.h, e.room.pixels().as_chunks::<4>().0));
        let Some(all) = flank.done.as_ref().or(self.fore.as_ref()).map(|p| (p.w, p.h, &p.px[..])).or(wet) else {
            // Not painted yet: only the dark of it, coming.
            for part in [nose(), Path::rect(280.0, -6.0, LONG, 500.0)] {
                s.fill(&part, &Map::shift(x, down), NIGHT);
            }
            return;
        };
        let smear = if step > 2.5 { step * 0.55 } else { 0.0 };
        if let Some(front) = &self.nose && x + NOSE > 0.0 {
            front.through(s, x, down, smear, NOSE);
        }
        let over = [(x + NOSE).max(0.0), wide.min(x + LONG)];
        if over[0] < over[1] {
            laid(s, all, x, down, smear, over);
        }
        let name = MIDDLE - 1.11 * CAP;
        let slow = 1.0 - smooth(span(step, 3.0, 9.0));
        if over[0] < over[1] {
            self.burning(s, Work::Flank, x, 1.0, 0.45 + 0.55 * slow, air);
        }
        for a in axles(who) {
            if (-120.0..wide + 120.0).contains(&(x + a)) {
                wheel(s, x + a, -x, step / WHEEL * 0.5);
            }
        }
        if small {
            return;
        }
        let inside = [Inside::Rat, Inside::Two, Inside::Crab, Inside::Nobody][(air.chance(16) * 4.0) as usize & 3];
        if x + PORTHOLE.0 < wide + 90.0 && x + PORTHOLE.0 > -90.0 {
            porthole(s, (x + PORTHOLE.0, PORTHOLE.1 + down), inside, air);
        }
        if slow > 0.0 && at > BRAKES && at < LEAVES + 0.3 {
            for (i, (p, r)) in TOUCHES.into_iter().enumerate() {
                let on = at - SLOW + 0.10 - i as f32 * frames(3.0);
                if on > 0.0 {
                    let flash = 1.0 - out(span(on, 0.0, 0.34));
                    let p = (x + name + p.0 * CAP, (LEVEL - CAP + p.1 * CAP).min(SILL - 3.0) + down);
                    touch(s, p, (24.0 + 46.0 * flash) * r * slow, 1.0);
                    s.glow.spot(p, 30.0 * r, [0.7 * flash; 3]);
                }
            }
            embers(s, [0.0, wide], x + 560.0, at + 20.0, slow);
            // One bolt an ident: from its porthole to its sill.
            let struck = at - SLOW - 0.02;
            bolt(s, (x + PORTHOLE.0 - 62.0, PORTHOLE.1 + 20.0), (x + 900.0, 40.0), (x + 620.0, SILL - 4.0), struck, who);
            sparks(s, (x + 620.0, SILL - 4.0), struck - frames(2.0), 18, who, 90.0);
        }
        // The street in all that lacquer, going the other way.
        for i in 0..3 {
            let every = 900.0;
            let at = (i as f32 * every - x * 0.62).rem_euclid(every * 3.0) - 300.0;
            sheen(s, wide - at, 230.0, 0.55, [over[0].max(0.0), over[1].max(over[0])]);
        }
        // Its tail lamp goes by last, and what it leaves on the eye.
        let tail = x + LONG - 19.0;
        if tail < wide + 60.0 && tail > -700.0 {
            for i in 0..7 {
                let k = i as f32 / 7.0;
                s.glow.spot((tail + k * step * 5.0, 296.0 + down), 74.0 * (1.0 - k * 0.6), light([255, 40, 26], 0.9 * (1.0 - k)));
            }
        }
        s.develop();
        // One time in twelve something comes after it: it's lost a wheel trim.
        if air.chance(17) < 1.0 / 12.0 {
            let t = at - LEAVES - 0.52;
            if (0.0..0.9).contains(&t) {
                let x = 760.0 - 1150.0 * t;
                let y = 440.0 - 130.0 * (t * 6.5 + 0.4).sin().abs() * (1.0 - t * 0.75).max(0.0);
                let m = put(x, y, 1.0, -t * 19.0);
                s.fill(&Path::ellipse((x, 474.0), 34.0, 5.0), &Map::ID, faint([0, 0, 4], 0.4));
                s.fill(&Path::sided((0.0, 0.0), 36.0, 48, 0.0), &m, [12, 10, 20]);
                s.fill(&Path::sided((0.0, 0.0), 34.0, 48, 0.0), &m, Paint::Along((x - 14.0, y - 34.0), (x + 14.0, y + 34.0), &CHROME));
                s.fill(&(0..5).fold(Path::default(), |all, i| all.and(Path::ring((0.0, 0.0), 21.0, 11.0, i as f32 / 5.0 * TAU - 0.4, i as f32 / 5.0 * TAU + 0.4))), &m, [14, 12, 24]);
                s.fill(&Path::circle((x, y), 9.0), &Map::ID, Paint::Along((x, y - 9.0), (x, y + 9.0), &CHROME));
            }
        }
    }

    /// The windscreen: film on it, three goes of paint over that, and the film's peeled off, so that what's on next is on inside the name; and
    /// then the wiper takes the rest.
    fn windscreen(&mut self, s: &mut Stage, at: f32, air: &Air) {
        self.work(s, Work::Glass, air.seed, if at > COATS - 0.04 { 9.0 } else { at / COATS });
        let who = air.seed;
        let small = s.small();
        let k = s.k;
        // The order they're peeled in; and one time in twelve there's one that won't.
        let order: [usize; 4] = [[0, 1, 2, 3], [2, 1, 0, 3], [1, 0, 2, 3], [0, 2, 1, 3]][(air.chance(18) * 4.0) as usize & 3];
        let sticks = if air.chance(19) < 1.0 / 12.0 { (air.chance(20) * 3.0) as usize } else { 9 };
        let two = air.chance(21) < 0.4;
        let mut room = self.room.take().filter(|r| r.w == s.w && r.h == s.h).unwrap_or_else(|| Stage::new(s.w, s.h));
        let coats = [0, 1, 2].map(|i| smooth(span(at, COATS + i as f32 * frames(4.5), frames(10.0))));
        if coats[0] < 1.0
            && let Some(film) = &self.film
        {
            for n in 0..if small { 3 } else { 4 } {
                slapped(s, film, n, at - frames(4.0) - n as f32 * frames(3.5));
            }
        }
        if coats[0] > 0.0
            && let (Some(glass), Some(film)) = (&self.works[Work::Glass as usize].done, &self.film)
        {
            glass.onto(&mut room, 0.0, 0.0, 0.0, [0.0, 640.0]);
            let since = at - FLASHED;
            // Until the bolt it's only as light as paint is, in the dark.
            let lit = if since < 0.0 { 0.50 } else { 0.5 + 0.5 * span(since, 0.0, frames(3.0)) };
            dark(&mut room, [0.0, 640.0], lit);
            let burn = if since < 0.0 { 0.0 } else { out(span(since, 0.0, 0.4)) + 0.6 * rung(since - 0.05, 0.9, 4.0).max(0.0) * smooth(span(since, 0.0, 0.10)) };
            self.burning(&mut room, Work::Glass, 0.0, lit, burn, air);
            // How far each of the films is off: a line that goes across it.
            let off_by: [f32; 4] = std::array::from_fn(|n| {
                let turn = order.iter().position(|o| *o == n).unwrap_or(0) as f32;
                let k = span(at, PEELS + turn * frames(4.0), frames(10.0));
                let k = 0.30 * smooth(k) + 0.70 * k * k;
                let k = if n == sticks { 0.34 * smooth(k * 1.6) + 0.02 * wiggle(who, at, 9.0) * f32::from(u8::from(k > 0.0)) } else { k };
                if k <= 0.0 { -1e6 } else { lerp(film.reach[n][0] - 1.0, film.reach[n][1] + 2.0, k) }
            });
            // The wiper's way: from the right, over the top, to the left.
            let sweep = |at: f32| -0.02 + (PI + 0.06) * { let k = span(at, SWEEPS, SWEPT); 0.4 * k + 0.6 * smooth(k) };
            let turn = sweep(at);
            let wiping = at >= SWEEPS;
            let pivots: &[P] = if two { &[(150.0, 508.0), (490.0, 508.0)] } else { &[(320.0, 500.0)] };
            let (w, wide) = (s.w, 640.0);
            let first = if air.chance(22) < 0.5 { 1 } else { 2 };
            let across: Vec<[f32; 3]> = (0..w).map(|i| (i as f32 + 0.5) / k).map(|x| [passing(x, 0.0, wide, coats[0]), passing(x, wide, 0.0, coats[first]), passing(x, 0.0, wide, coats[3 - first])]).collect();
            let coated = coats[2] >= 1.0;
            let under = [30u8, 9, 15];
            let night = under.map(f32::from);
            // Which way each blade goes over the glass: how far off it a place is.
            let blades: Vec<(P, P)> = pivots.iter().map(|p| (*p, turn.sin_cos())).collect();
            let peeled = off_by.iter().any(|o| *o > -1e6);
            let px = s.pixels_mut().as_chunks_mut::<4>().0;
            if coated && !wiping && !peeled {
                px.copy_from_slice(room.pixels().as_chunks::<4>().0);
            }
            for (y, ((out, from), at)) in px.chunks_exact_mut(w).take(if coated && !wiping && !peeled { 0 } else { usize::MAX }).zip(room.pixels().as_chunks::<4>().0.chunks_exact(w)).zip(film.at.chunks_exact(w)).enumerate() {
                let v = (y as f32 + 0.5) / k;
                let high = smooth((250.0 - v) / 90.0 + 0.5);
                for (x, ((o, c), (n, a))) in out.iter_mut().zip(from).zip(at).enumerate() {
                    if *n == 0 && coated && !wiping {
                        *o = *c;
                        continue;
                    }
                    let u = (x as f32 + 0.5) / k;
                    let mut much = if wiping { blades.iter().map(|(p, (sin, cos))| (0.5 - (u - p.0) * sin - (v - p.1) * cos).clamp(0.0, 1.0)).product() } else { 1.0 };
                    if *n > 0 {
                        let i = usize::from(*n - 1).min(3);
                        let gone = (off_by[i] - u * film.way[i].0 - v * film.way[i].1 + 0.5).clamp(0.0, 1.0) * f32::from(*a) / 255.0;
                        if gone > 0.0 {
                            // It's day on the other side of the glass, whatever's on there: a little lighter, and cold beside all that fire.
                            let up = gone * much;
                            *o = std::array::from_fn(|i| (f32::from(o[i]) * (1.0 + [0.42, 0.30, 0.16, 0.0][i] * up) + [58.0, 40.0, 18.0, 0.0][i] * up) as u8);
                        }
                        much *= 1.0 - gone;
                    }
                    if much <= 0.003 {
                        continue;
                    }
                    if coated {
                        if much > 0.997 {
                            *o = *c;
                        } else {
                            let a = (much * 256.0) as i32;
                            (0..3).for_each(|i| o[i] = ((i32::from(o[i]) * (256 - a) + i32::from(c[i]) * a) >> 8) as u8);
                        }
                        continue;
                    }
                    // Still going on: night, and then what's over it, high up in one go and low down in the other.
                    let [a, b, d] = across[x];
                    if a <= 0.0 {
                        continue;
                    }
                    if a >= 1.0 && b.min(d) >= 1.0 {
                        *o = *c;
                        continue;
                    }
                    if a >= 1.0 && b.max(d) <= 0.0 {
                        *o = std::array::from_fn(|i| if i == 3 { 255 } else { under[i] + ((u16::from(c[i]) * 77) >> 8) as u8 });
                        continue;
                    }
                    let grain = |a: f32| (a + (speck(x, y) - 0.5) * 3.2 * a * (1.0 - a)).clamp(0.0, 1.0);
                    let (a, b) = (grain(a), grain(b * high + d * (1.0 - high)));
                    (0..3).for_each(|i| o[i] = lerp(f32::from(o[i]), lerp(night[i] + f32::from(c[i]) * 0.30, f32::from(c[i]), b), a) as u8);
                }
            }
            // The film as it comes off: the back of it, folded over on what's still stuck.
            if !small {
                for n in 0..4 {
                    let (fold, way, [from, to]) = (off_by[n], film.way[n], film.reach[n]);
                    let begins = PEELS + order.iter().position(|o| *o == n).unwrap_or(0) as f32 * frames(4.0);
                    let away = (at - begins - frames(10.0)).max(0.0) * if n == sticks { 0.0 } else { 1.0 };
                    if fold <= from || away > 0.80 || at > SWEEPS + 0.2 {
                        continue;
                    }
                    let back = behind(&film.paths[n], way, fold);
                    let bend = 1.72;
                    let moved = |p: &P| {
                        let off = (fold - p.0 * way.0 - p.1 * way.1) * bend;
                        (p.0 + way.0 * off, p.1 + way.1 * off)
                    };
                    let flap = Path { runs: back.runs.iter().map(|run| run.iter().map(moved).collect()).collect() };
                    // It goes with the wind, faster and faster, till it's out of the picture.
                    let fly = |a: f32| { let far = (900.0 + 1900.0 * a.max(0.0)) * a.max(0.0); Map::shift(way.0 * far - 60.0 * a, way.1 * far + 1500.0 * a * a) };
                    let m = fly(away);
                    let [l, t, r, b] = flap.moved(&m).bounds();
                    if away > 0.0 && (r < -20.0 || l > 660.0 || b < -20.0 || t > 500.0) {
                        continue;
                    }
                    s.fill(&flap, &m.then(Map::shift(-9.0, 15.0)), faint([4, 0, 14], 0.42));
                    let base = m.at((way.0 * fold, way.1 * fold));
                    let end = (base.0 + way.0 * (to - from) * 0.8, base.1 + way.1 * (to - from) * 0.8);
                    s.moving(&flap, away, fly, Paint::Along(base, end, &[(0.0, [104, 122, 150]), (0.07, [255, 255, 255]), (0.16, PALE), (0.45, [206, 222, 236]), (0.62, [255, 255, 255]), (0.72, PALE), (1.0, [176, 196, 218])]).much(0.94));
                }
                bolt(s, (322.0, -8.0), (330.0, 210.0), (318.0, 488.0), since, who);
                sparks(s, (318.0, 470.0), since - frames(2.0), 20, who, 220.0);
                if since > 0.0 && !wiping {
                    embers(s, [0.0, 640.0], 0.0, at + 10.0, smooth(span(since, 0.05, 0.5)));
                    for (i, (p, r)) in TOUCHES.into_iter().enumerate() {
                        let on = since - 0.20 - i as f32 * frames(3.0);
                        if on > 0.0 {
                            let flash = 1.0 - out(span(on, 0.0, 0.34));
                            let p = (LEFT + p.0 * CAP, LEVEL - CAP + p.1 * CAP);
                            touch(s, p, (22.0 + 44.0 * flash) * r, 1.0);
                        }
                    }
                }
            } else {
                bolt(s, (322.0, -8.0), (330.0, 210.0), (318.0, 488.0), since, who);
            }
            if wiping {
                let fade = 1.0 - smooth(span(at, SWEEPS + SWEPT, frames(10.0)));
                for (i, p) in pivots.iter().enumerate() {
                    if !small {
                        missed(s, *p, turn, 560.0, fade, [150, 30, 14], who ^ i as u32);
                    }
                    if at < SWEEPS + SWEPT + 0.12 {
                        wiper(s, *p, turn + smooth(span(at, SWEEPS + SWEPT, 0.12)) * 0.12, 620.0, sweep(at - 1.0 / 60.0));
                    }
                }
            }
        }
        s.develop();
        self.room = Some(room);
    }

    /// One of the back doors, `a` radians open, and `was` a picture ago: the shutter's open as it goes, so it's in a few places at once.
    fn leaf(&self, s: &mut Stage, n: usize, a: f32, was: f32, lit: f32) {
        let Some(leaves) = self.leaves.as_ref().filter(|l| l.w == s.w && l.lit.len() == s.w * (s.h + 1) + 1) else { return };
        let side = if n == 0 { 1.0f32 } else { -1.0 };
        let (w, h, k) = (s.w, s.h, s.k);
        let times = (((a - was).abs() * 320.0 * k / 4.0).ceil() as usize).clamp(1, 6);
        /// A column of the picture: the columns of its painting that are in it (which, sixteenths on to the next, and how much nearer it is, as
        /// 65536 over it), what its edge comes to there, and how many times it isn't there at all.
        #[derive(Clone, Copy, Default)]
        struct Column {
            faces: [(u32, u32, i32); 6],
            n: usize,
            edge: [u32; 3],
            none: u32,
        }
        let column = |x: usize| {
            let mut c = Column::default();
            for i in 0..times {
                match slat((x as f32 + 0.5) / k, side, lerp(a, was, i as f32 / times as f32)) {
                    Slat::Face(u, near) => {
                        let u = (u * k - 0.5).max(0.0);
                        c.faces[c.n] = (u as u32, (u.fract() * 16.0) as u32, (near * 65536.0) as i32);
                        c.n += 1;
                    }
                    Slat::Edge(rgb) => (0..3).for_each(|i| c.edge[i] += u32::from(rgb[i]) << 8),
                    Slat::None => c.none += 256,
                }
            }
            c
        };
        let across: Vec<Column> = (0..w).map(column).collect();
        let there = |x: &usize| across[*x].none < 256 * times as u32;
        let (Some(from), Some(to)) = ((0..w).find(there), (0..w).rev().find(there)) else { return };
        let px = if lit > 0.5 { &leaves.lit } else { &leaves.dark };
        // The more it's open the less light there is on it.
        let far = a / WIDE_OPEN;
        let keep = ((1.0 - 0.72 * far.clamp(0.0, 1.0)) * 256.0) as u32;
        let night = [12u32, 0, 4].map(|c| c * (256 - keep));
        let share = 4096 / times as u32 + 1;
        // As good as still, it's to be sharp; and as quick as it is otherwise, not every column's to be worked out.
        let sharp = times <= 2;
        let each = match times { 1 => 1, 2..=4 => 2, _ => 3 };
        // What light there is on it goes along it as it turns, leaning: what it comes to, by how far along it is.
        let long = (to + 1 - from) as f32;
        let mid = lerp(0.2, 1.1, far);
        let shine: Vec<[u32; 3]> = (0..2 * w)
            .map(|i| {
                let t = i as f32 / long;
                let light = if t < mid { span(t, mid - 0.22, 0.22) * 0.55 } else { lerp(0.55, 0.12, span(t, mid, 0.08)) * (1.0 - span(t, mid + 0.08, (0.92 - mid).max(0.02))) };
                [214.0f32, 180.0, 170.0].map(|c| (c * light * hopped(far)) as u32)
            })
            .collect();
        let lean = 60.0 * k / long.max(60.0 * k);
        let dim = |v: u32, night: u32| ((v & 0xff_00ff) * keep + night) >> 8 & 0xff_00ff;
        let (odd, even) = (night[0] | night[2] << 16, night[1]);
        for (y, row) in s.pixels_mut().as_chunks_mut::<4>().0.chunks_exact_mut(w).enumerate().take(h) {
            // In halves of a pixel, from the middle.
            let off = 2 * y as i32 + 1 - h as i32;
            let down = ((y as f32 * lean) as usize).min(w - 1);
            for (x, (few, all)) in row[from..=to].chunks_mut(each).zip(across[from..=to].chunks(each)).enumerate() {
                let x = from + x * each;
                let c = &all[0];
                let shine = shine[if side > 0.0 { x - from } else { to - x } + down];
                if let (1, 1, [(u, fu, near), ..], [o]) = (times, c.n, &c.faces, &mut *few) {
                    let v = ((h as i32 - 1) * 32768 + off * (near >> 1)).max(0) as u32;
                    let j = (v >> 16) as usize * w + *u as usize;
                    let (Some([a, b, ..]), Some([c, d, ..])) = (px.get(j..), px.get(j + w..)) else { continue };
                    let p = between(between(u32::from_le_bytes(*a), u32::from_le_bytes(*b), *fu), between(u32::from_le_bytes(*c), u32::from_le_bytes(*d), *fu), (v >> 12) & 15);
                    let p = (dim(p, odd) | dim(p >> 8, even) << 8).to_le_bytes();
                    (0..3).for_each(|i| o[i] = p[i].saturating_add(shine[i] as u8));
                    continue;
                }
                let mut sum = [0u32; 3];
                for (u, fu, near) in &c.faces[..c.n] {
                    let v = ((h as i32 - 1) * 32768 + off * (near >> 1)).max(0) as u32;
                    let j = (v >> 16) as usize * w + *u as usize;
                    if sharp {
                        let (Some([a, b, ..]), Some([c, d, ..])) = (px.get(j..), px.get(j + w..)) else { continue };
                        let p = between(between(u32::from_le_bytes(*a), u32::from_le_bytes(*b), *fu), between(u32::from_le_bytes(*c), u32::from_le_bytes(*d), *fu), (v >> 12) & 15);
                        (0..3).for_each(|n| sum[n] += p >> (8 * n) & 255);
                    } else if let Some(p) = px.get(j) {
                        (0..3).for_each(|n| sum[n] += u32::from(p[n]));
                    }
                }
                let n = c.n as u32;
                let sum: [u32; 3] = std::array::from_fn(|i| sum[i] * keep + night[i] * n + c.edge[i]);
                for o in few {
                    (0..3).for_each(|i| o[i] = ((((sum[i] + u32::from(o[i]) * c.none) * share) >> 20) + shine[i]).min(255) as u8);
                }
            }
        }
    }
}

fn hopped(k: f32) -> f32 {
    (k.clamp(0.0, 1.0) * PI).sin()
}

/// On a set: the pipe between two tubes, which is all there's room for.
fn small_pipe(s: &mut Stage, at: f32, home: f32, back: f32) {
    let ((left, top), cap) = place_of(Work::Backs, true);
    let top = top + 0.33 * cap;
    let (from, gone) = (640.0 * (1.0 - span(at, home - frames(4.0), frames(4.0))), 640.0 * off(span(at, back + 0.04, frames(5.0))));
    if at > home - frames(4.0) && at < back + 0.2 {
        let bar = Path::rect(left + 0.92 * cap, top, 0.67 * cap, 0.30 * cap);
        let steel: [(f32, Rgb); 4] = [(0.0, [120, 140, 190]), (0.34, [255, 255, 255]), (0.60, [206, 214, 236]), (1.0, [40, 34, 66])];
        let hot: [(f32, Rgb); 4] = [(0.0, FIRE), (0.34, YELLOW), (0.60, HORIZON), (1.0, FIRE)];
        s.fill(&bar, &Map::shift(from + gone, 0.0), Paint::Along((0.0, top), (0.0, top + 0.30 * cap), if at > back - 0.2 { &hot } else { &steel }));
    }
}

/// How far a back door's open when it's out of the picture, how far off the eye is, and when what locks them's gone home.
const WIDE_OPEN: f32 = 1.10;
const EYE: f32 = 560.0;
const LOCKED: f32 = 0.80;

/// Whether a picture's too small for any of it: smaller than the smallest set's by half.
fn no_room(s: &Stage) -> bool {
    s.w < 32 || s.h < 24
}

impl House for Harrowgate {
    fn ident(&self, n: usize) -> Span {
        match n % 4 {
            0 => Span { before: BEFORE, after: OPEN - BEFORE + 0.85, covers: (SHUT + frames(5.0) - BEFORE, ROLLS - BEFORE) },
            1 => Span { before: BEFORE, after: 1.9, covers: (SHUT + frames(3.0) - BEFORE, 1.0) },
            2 => Span { before: CUT, after: 2.2, covers: (0.62 + frames(2.0) - CUT, 2.60 - CUT) },
            _ => Span { before: SCREEN, after: SWEEPS + SWEPT + 0.36 - SCREEN, covers: (COATS + frames(20.0) - SCREEN, PEELS - SCREEN) },
        }
    }

    fn lay(&mut self, s: &mut Stage, n: usize, t: f32, air: &Air) {
        if no_room(s) {
            return s.ground(NIGHT);
        }
        self.laid = air.cue.t;
        let at = t + BEFORE;
        match n % 4 {
            0 => self.side_door(s, at, air),
            1 => self.back_doors(s, at, air),
            2 => self.long_van(s, t + CUT, air),
            _ => self.windscreen(s, t + SCREEN, air),
        }
    }

    fn treat(&mut self, s: &mut Stage, air: &Air) {
        if no_room(s) {
            return;
        }
        if !(0.0..0.2).contains(&(air.cue.t - self.laid)) || self.bare.is_none() {
            self.ahead(s, air.seed, air.cue.t);
        }
        // What it's been looking at a while, or has only just begun to.
        let now = air.cue.t;
        if !(0.0..0.25).contains(&(now - self.seen)) {
            self.began = now;
        }
        self.seen = now;
        let much = 1.0 - smooth(air.bare);
        if much > 0.01 {
            self.dusk(s, much, air);
        }
        // The door's open, as far as it goes; for a picture that's to be let alone, further.
        let x = lerp(parked(s.small()), 674.0, smooth(air.bare));
        let far = ((now - self.began) as f32 / frames(14.0)).clamp(0.0, 1.0);
        if far >= 1.0 && air.bare <= 0.0 && !s.small() && self.works[Work::Door as usize].done.is_some() {
            // As it is for nearly all of a song, it's only put down again.
            let sides = self.sides.take().unwrap_or_else(|| self.settled(s, air));
            sides[0].over(s, (0.0, 0.0));
            self.burning(s, Work::Door, x, 0.92, 0.8, air);
            sides[1].over(s, (0.0, 0.0));
            sides[2].over(s, (0.0, 0.0));
            self.sides = Some(sides);
            s.develop();
            return;
        }
        self.side(s, x, 0.0, 0.0, 0.92, air, 0.8);
        if !s.small() {
            self.striped(s, x, far, much);
        }
        self.fittings(s, x, 0.0, 0.92, 0.0);
        if !s.small() {
            sheen(s, x + 60.0, 120.0, 0.35, [x, 640.0]);
        }
        s.develop();
    }

    fn credits(&mut self, s: &mut Stage, lines: &Lines, t: f32, left: f32, air: &Air) {
        if no_room(s) {
            return;
        }
        // With no name of its own, it's whoever sings it that's written large.
        let unnamed = Lines { title: lines.artist, artist: "", source: lines.source, by: lines.by, closing: lines.closing };
        let lines = if lines.title.trim().is_empty() { &unnamed } else { lines };
        if self.song.as_ref().is_none_or(|(who, title)| *who != air.seed || title != lines.title) {
            self.song = Some((air.seed, lines.title.to_string()));
        }
        let key = format!("{}\n{}\n{}\n{}\n{}", lines.title, lines.artist, lines.source, lines.by, s.w);
        if lines.closing {
            return self.farewell(s, lines, key, t, left, air);
        }
        if self.lines.as_ref().is_none_or(|l| l.of != key) {
            self.lines = Some(painted(s, lines, key));
        } else if let Some(p) = &mut self.lines {
            p.more(s, lines, false);
        }
        let Some(p) = &mut self.lines else { return };
        if t > frames(8.0) {
            p.more(s, lines, true);
        }
        // A wiper takes them off, at the end.
        let pivot = (262.0, 520.0);
        let sweep = |left: f32| -0.10 + (PI + 0.2) * { let k = span(WIPES - left, 0.0, WIPES - 0.05); 0.35 * k + 0.65 * smooth(k) };
        let turn = sweep(left);
        let wiped = left < WIPES;
        // Three goes of night, one way and the other; then the steel, the fire back under it, and what's by hand.
        let go = |n: f32| smooth(span(t, frames(n * 2.6), frames(5.0)));
        let goes = [go(0.0), go(1.0), go(2.0)];
        let done = goes[2] >= 1.0;
        let keep = |x: f32, y: f32| if wiped { unwiped(x, y, pivot, turn) } else { 1.0 };
        if done && !wiped {
            p.cloud.over(s, (0.0, 0.0));
        } else {
            p.cloud.onto(s, |x, y| if done { keep(x, y) } else { p.cloud.gone_over(x, y, goes) });
        }
        let (steel, melted) = (smooth(span(t, frames(10.0), frames(10.0))), smooth(span(t, frames(17.0), frames(10.0))));
        let [l, r] = p.ends;
        if let Some(title) = p.title.as_ref().filter(|_| melted >= 1.0 && !wiped) {
            title.over(s, (0.0, 0.0));
        } else if let Some(title) = p.title.as_ref().filter(|_| steel > 0.0) {
            title.onto(s, |x, y| {
                if melted >= 1.0 {
                    return keep(x, y);
                }
                let level = p.levels.iter().copied().min_by(|a, b| (a - y).abs().total_cmp(&(b - y).abs())).unwrap_or(0.0);
                let low = ((y - level) / 5.0 + 0.5).clamp(0.0, 1.0);
                passing(x, l, r, steel) * (1.0 - low) + passing(x, r, l, melted) * low
            });
        }
        let hand = span(t, frames(24.0), frames(12.0));
        if let Some(rest) = p.rest.as_ref().filter(|_| hand >= 1.0 && !wiped) {
            rest.over(s, (0.0, 0.0));
        } else if let Some(rest) = p.rest.as_ref().filter(|_| hand > 0.0) {
            rest.onto(s, |x, y| if hand < 1.0 { passing(x, l, l + CREDITS_WIDE, hand) } else { keep(x, y) });
        }
        // The blade under the title, pulled in one go.
        let pull = out(span(t, frames(22.0), frames(9.0)));
        if pull > 0.02 && !wiped {
            let y = FOOT + 9.0;
            s.fill(&Path::ribbon(&[(l, y), (lerp(l, l + CREDITS_WIDE * 0.5, pull), y + 0.6), (lerp(l, l + CREDITS_WIDE, pull), y)], |k| (4.6 * (1.0 - k)).max(0.3)), &Map::ID, MINT);
        }
        if !wiped {
            for (i, at) in p.touches.iter().enumerate() {
                let on = t - frames(29.0) - i as f32 * frames(5.0);
                if on > 0.0 {
                    let flash = 1.0 - out(span(on, 0.0, 0.34));
                    touch(s, *at, 11.0 + 24.0 * flash, 1.0);
                }
            }
        } else {
            missed(s, pivot, turn, 350.0, smooth(left / 0.25), [26, 10, 44], air.seed);
            wiper(s, pivot, turn, 365.0, sweep(left + 1.0 / 60.0));
        }
    }

    fn fact(&mut self, s: &mut Stage, text: &str, t: f32, left: f32, air: &Air) {
        if no_room(s) {
            return;
        }
        if self.hung.as_ref().is_none_or(|h| h.of != text || t < h.seen - 0.5) {
            // As big as it goes in three lines.
            let wide = 236.0;
            let mut cap = 13.5;
            let mut lines = look::wrapped(&BOLD, text, wide / cap, 0.03);
            while cap > 8.0 && (lines.len() > 3 || lines.iter().any(|l| l.wide * cap > wide + 1.0)) {
                cap -= 0.5;
                lines = look::wrapped(&BOLD, text, wide / cap, 0.03);
            }
            lines.truncate(4);
            let (x, long) = out_of_the_way(air.heads);
            self.hung = Some(Hung { of: text.to_string(), lines, cap, x, long, seen: t });
        }
        let medal = self.medal.get_or_insert_with(|| medal((air.chance(23) * 3.0) as usize, (70.0 * s.k * 1.5) as usize));
        let Some(h) = &mut self.hung else { return };
        h.seen = t;
        // The mirror's put up, the card's let go of from there, and it takes a while to hang still.
        let up = -92.0 * (1.0 - out(span(t, 0.0, frames(8.0)))) - 92.0 * thrown(1.0 - span(left, 0.0, 0.26));
        let y = MIRROR + up;
        let fall = span(t, frames(5.0), frames(10.0));
        let since = t - frames(15.0);
        let long = h.long * fall * fall + if since > 0.0 { 5.0 * rung(since, 4.2, 7.0) } else { 0.0 };
        let deg = |t: f32| (2.0 + 7.0 * (-(t - frames(5.0)).max(0.0) * 0.95).exp()) * (TAU * (t / 1.72 + 0.10)).cos();
        // Whoever's holding it lets go, in the end.
        let gone = (0.42 - left).max(0.0);
        let kick = 1.5 * air.cue.kick * if air.cue.beat.is_multiple_of(2) { 1.0 } else { -1.0 };
        let turn = (deg(t - gone) + kick + gone * 60.0).to_radians();
        let m = Map::turn(turn).then(Map::shift(h.x, y + 17.0));
        let end = m.at((0.0, long));
        let hangs = Map::turn(turn).then(Map::shift(end.0, end.1 + 2300.0 * gone * gone));
        if fall > 0.0 {
            // Its string, through the hole.
            if gone <= 0.0 {
                let (a, b) = ((h.x - 2.4, y + 14.0), (h.x + 2.4, y + 14.0));
                for (from, c) in [(a, [232, 226, 210]), (b, [196, 188, 176])] {
                    s.fill(&Path::ribbon(&[from, end], |_| 1.5), &Map::ID, c);
                }
            }
            let card = card();
            s.fill(&card, &hangs.then(Map::shift(7.0, 12.0)), faint([4, 0, 12], 0.34));
            s.fill(&card, &hangs.then(Map::shift(1.4, 2.2)), [120, 44, 10]);
            s.fill(&card, &hangs, Paint::Along(hangs.at((0.0, 6.0)), hangs.at((0.0, 124.0)), &[(0.0, [255, 224, 96]), (0.45, YELLOW), (0.72, [255, 188, 44]), (0.86, ORANGE), (1.0, FIRE)]));
            // Two lines round it, as on everything she does.
            for (d, w) in [(5.0f32, 1.6f32), (8.6, 0.8)] {
                let line = [(-167.0 + d, 74.0), (-167.0 + d, 20.0), (-157.0 + d, 8.0 + d), (157.0 - d, 8.0 + d), (167.0 - d, 20.0), (167.0 - d, 74.0)];
                s.fill(&Path::ribbon(&line, |_| w), &hangs, OXBLOOD);
            }
            s.fill(&Path::circle((0.0, 0.0), 3.6), &hangs, [70, 26, 10]);
            s.fill(&Path::circle((0.0, 0.0), 2.4), &hangs, [20, 8, 14]);
            let c = (-122.0, 53.0);
            s.fill(&Path::circle(c, 34.0), &hangs, OXBLOOD);
            s.sheet(medal, [c.0 - 31.5, c.1 - 31.5, 63.0, 63.0], &hangs, How::Over, 1.0);
            let pitch = h.cap * 1.66;
            let top = 53.0 - ((h.lines.len().max(1) - 1) as f32 * pitch + h.cap) / 2.0;
            let words = h.lines.iter().enumerate().fold(Path::default(), |all, (i, l)| all.and(l.path().moved(&put(-80.0, top + i as f32 * pitch, h.cap, 0.0))));
            s.fill(&words, &hangs, [34, 8, 22]);
        }
        mirror(s, (h.x, y), t);
    }

    fn bug(&mut self, s: &mut Stage, much: f32, air: &Air) {
        if much <= 0.01 || no_room(s) {
            return;
        }
        let c = air.cue;
        // Screwed on as it comes; and a sixteenth further every beat.
        let on = past(much, 1.2);
        let turn = ((c.beat % 16) as f32 - 1.0 + past(span(c.far * air.beat, 0.0, frames(4.0)), 2.6)) / 16.0 * TAU;
        let r = 27.0 * on * (1.0 + 0.045 * c.kick);
        // As far into the corner as it goes on a kick, when it's biggest.
        let (at, turn) = ((SAFE[2] - 29.0, SAFE[3] - 30.0), turn - (1.0 - much) * 3.0);
        // Its teeth are as they were every sixteenth of the way round, which is where it mostly is.
        let from = (turn / TAU * 16.0).rem_euclid(1.0);
        if s.small() || (0.004..0.996).contains(&from) {
            cap(s, at, r, turn, true);
        } else {
            let sheet = self.stamped.get_or_insert_with(|| {
                let all = Decal::lifted(s, [0.0, 0.0, STAMPED * 2.6, STAMPED * 2.6], |s| cap(s, (STAMPED * 1.3, STAMPED * 1.3), STAMPED, 0.0, true));
                Sheet::new(all.w, all.h, |x, y| { let p = all.px[y * all.w + x]; ([p[2], p[1], p[0]], f32::from(p[3]) / 255.0) })
            });
            s.sheet(sheet, [at.0 - r * 1.3, at.1 - r * 1.3, r * 2.6, r * 2.6], &Map::ID, How::Over, 1.0);
        }
        gauge(s, at, r, turn, c.loud);
        s.develop();
    }

    fn paused(&mut self, s: &mut Stage, text: &str, air: &Air) {
        if no_room(s) {
            return;
        }
        let now = air.cue.t;
        let began = self.stopped.filter(|(_, seen)| (0.0..2.5).contains(&(now - seen))).map_or(now, |(began, _)| began);
        self.stopped = Some((began, now));
        self.work(s, Work::Parked, air.seed, 9.0);
        let small = s.small();
        if self.panes.as_ref().is_none_or(|(w, px)| *w != s.w || px.len() != s.w * s.h) {
            let mut there = Stage::new(s.w, s.h);
            there.ground([0, 0, 0]);
            there.fill(&panes(if small { 8.0 } else { 0.0 }), &Map::ID, [255; 3]);
            // The glass: the street's in it, and it's darker at the top, where the door's thick.
            let glass = |i: usize, a: u8| {
                let (x, y) = ((i % s.w) as f32 / s.k, (i / s.w) as f32 / s.k);
                let u = (x - 342.0).rem_euclid(250.0) + y * 0.42;
                [a, (((y - 36.0) / 26.0).clamp(0.45, 1.0) * 255.0) as u8, if (96.0..142.0).contains(&u) { 26 } else if (152.0..160.0).contains(&u) { 34 } else { 0 }, 0]
            };
            self.panes = Some((s.w, there.pixels().as_chunks::<4>().0.iter().enumerate().map(|(i, p)| glass(i, p[1])).collect()));
        }
        let (Some(van), Some((_, panes))) = (&self.works[Work::Parked as usize].done, &self.panes) else { return };
        // The hazard lights: half a second on and half a second off.
        let t = now.rem_euclid(3600.0) as f32;
        let on = smooth(span(t.fract(), 0.0, 0.05)) * (1.0 - smooth(span(t.fract(), 0.5, 0.12)));
        let mut room = self.room.take().filter(|r| r.w == s.w && r.h == s.h).unwrap_or_else(|| Stage::new(s.w, s.h));
        van.onto(&mut room, 0.0, 0.0, 0.0, [0.0, 640.0]);
        dark(&mut room, [0.0, 640.0], if small { 0.7 } else { 0.42 });
        fire(&mut room, [0.0, 640.0], 0.0, 15.0, t, 0.6, |_, _| 1.0);
        for ((p, van), [a, shade, glare, _]) in s.pixels_mut().as_chunks_mut::<4>().0.iter_mut().zip(room.pixels().as_chunks::<4>().0).zip(panes) {
            if *a == 0 {
                *p = *van;
                continue;
            }
            let a = u32::from(*a);
            (0..3).for_each(|c| p[c] = (((u32::from(p[c]) * u32::from(*shade) / 255 + u32::from(*glare)).min(255) * a + u32::from(van[c]) * (255 - a)) / 255) as u8);
        }
        self.room = Some(room);
        for x in [32.0f32, 608.0] {
            if small {
                s.fill(&Path::rect(x - 32.0, 372.0, 64.0, 80.0), &Map::ID, if on > 0.5 { [255, 176, 40] } else { [120, 20, 24] });
                continue;
            }
            if on > 0.0 {
                s.fill(&Path::round(x - 20.0, 425.0, 40.0, 33.0, 9.0), &Map::ID, Paint::Round((x, 441.0), 30.0, &[(0.0, [255, 250, 220]), (0.4, [255, 206, 90]), (1.0, [255, 140, 20])]).much(on));
                s.glow.spot((x, 441.0), 210.0, light([255, 140, 30], 0.60 * on));
                s.glow.spot((x, 441.0), 60.0, light([255, 190, 80], 1.2 * on));
            }
        }
        if !small {
            embers(s, [0.0, 640.0], 0.0, t, 0.8);
            let song = self.song.as_ref().filter(|(who, _)| *who == air.seed).map_or("", |(_, title)| title);
            let what = format!("{text}\n{song}\n{}", s.w);
            if self.given.as_ref().is_none_or(|(of, _)| *of != what) {
                self.given = Some((what, Decal::lifted(s, [320.0, 230.0, 604.0, 392.0], |s| ticket(s, text, song))));
            }
            if let Some((_, it)) = &self.given {
                it.over(s, (0.0, 0.0));
            }
            stopped_for(s, (now - began) as f32);
        }
        s.develop();
    }

    fn mark(&self) -> Mark {
        Mark { ink: YELLOW, paper: BRUISE, cast: &BOLD }
    }
}
