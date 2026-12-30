//! BETWEEN SONGS: the silence there was before the song, over again. A velvet curtain opens on an empty stage for exactly as long as it had been
//! quiet; then it closes, and there are roses, and now and then a cabbage.
//!
//! The new song's playing by then, but no beat moves anything here: it all hangs, and goes by its weight. The rail pulls the cloth, and the hem
//! comes after it and swings. Light's from the footlights, a lamp up in the roof, and a follow spot that's a little late. Nothing's red but the
//! cloth, and the card's border.

use std::f32::consts::{PI, TAU};

use super::super::house::Span;
use super::super::live::Camera;
use super::super::look::{self, logo};
use super::super::show::{News, Show};
use crate::feed::fonts::{Cast, Cut, NORMAL};
use crate::feed::motion::ease::{chance, hop, lerp, off, out, rung, smooth, span, wiggle};
use crate::feed::motion::ink::{Eye, Path, Place, put};
use crate::feed::motion::sheet::{Sheet, clouds};
use crate::feed::motion::{How, Paint, Stage, Stops, TALL, along, faint, light, lit};
use crate::feed::pic::{Rgb, mix};
use crate::feed::safe;
use crate::feed::shape::{Map, P};
use crate::lang::ph1 as t;

/// How long a silence it can play, in seconds.
const LEAST: f32 = 0.5;
const MOST: f32 = 3.0;

/// How long the curtain takes to open, to close, and to open on the video.
const OPENS: f32 = 0.9;
const CLOSES: f32 = 0.7;
const LEAVES: f32 = 0.7;
/// How long it's closed before it leaves: the roses, and the card.
const BOWS: f32 = 2.25;

/// The middle of the house: everything's as far to one side of it as to the other.
const MIDDLE: f32 = 320.0;
/// Where the curtain's rail is, behind the valance; where its cloth ends, and its fringe; and how far from the middle it goes when it's open.
const RAIL: f32 = 34.0;
const HEM: f32 = 398.0;
const BRAID: f32 = 7.0;
const FRINGE: f32 = 22.0;
const OPEN: f32 = 204.0;
/// Where the boards in front of it begin.
const APRON: f32 = 421.0;
/// The one light on the boards: its middle, and how far it goes each way.
const POOL: P = (320.0, 392.0);
const ACROSS: f32 = 116.0;
const DEEP: f32 = 24.0;

static PRINT: Cast = Cast { role: "BETWEEN SONGS' card", cuts: &[Cut::new("Palatino Linotype", 400, NORMAL).italic(), Cut::new("Georgia", 400, NORMAL).italic(), Cut::new("Times New Roman", 400, NORMAL).italic()], track: 0.0 };

/// Velvet, from no light on it to all there is: by the lamps, and by the footlights.
const VELVET: Stops = &[(0.0, [12, 2, 12]), (0.08, [36, 3, 16]), (0.2, [86, 5, 20]), (0.38, [150, 13, 30]), (0.55, [200, 28, 42]), (0.7, [232, 66, 66]), (0.84, [252, 130, 112]), (1.0, [255, 206, 182])];
const WARM: Stops = &[(0.0, [18, 3, 6]), (0.08, [50, 5, 8]), (0.2, [106, 9, 12]), (0.38, [172, 22, 20]), (0.55, [218, 44, 28]), (0.7, [244, 88, 46]), (0.84, [255, 150, 86]), (1.0, [255, 220, 160])];
/// And gold thread.
const GOLD: Stops = &[(0.0, [24, 9, 4]), (0.1, [70, 33, 8]), (0.24, [138, 80, 18]), (0.42, [206, 142, 36]), (0.6, [244, 198, 80]), (0.78, [255, 234, 156]), (1.0, [255, 252, 230])];

const CARD: Rgb = [250, 241, 220];
const PRINTED: Rgb = [74, 10, 22];

// --- When ------------------------------------------------------------------------------------------------------------------------------------

/// When it's done with each thing, in seconds: the silence, the closing of the curtain, the roses and the card, and all of it.
#[derive(Clone, Copy)]
struct Times {
    shuts: f32,
    shut: f32,
    leaves: f32,
    gone: f32,
}

fn times(news: &News) -> Times {
    let quiet = news.silence.filter(|s| s.is_finite()).unwrap_or(LEAST).clamp(LEAST, MOST);
    let shuts = OPENS + quiet;
    let shut = shuts + CLOSES;
    Times { shuts, shut, leaves: shut + BOWS, gone: shut + BOWS + LEAVES }
}

// --- How the cloth hangs ---------------------------------------------------------------------------------------------------------------------

/// The most edges between pleats a half has.
const EDGES: usize = 12;
/// How many rows its folds' own waviness is known at.
const ROWS: usize = 33;

/// Where one edge between two pleats is: how far from the middle at the rail, and how far off that its hem is and its belly. And how fast it
/// goes, at the rail and at the hem.
#[derive(Clone, Copy, Default)]
struct Hung {
    at: f32,
    swing: f32,
    belly: f32,
    fast: f32,
    swung: f32,
}

type Halves = [[Hung; EDGES]; 2];

/// Both halves of the curtain, all through the show: worked out once for how long the silence is, as every pleat's a weight on a string and goes
/// by all that's happened to it.
struct Cloth(Vec<Halves>);

/// How many of its places a second are kept.
const RATE: f32 = 60.0;

impl Cloth {
    /// How far from the middle the curtain's edge is pulled.
    fn pulled(half: usize, now: f32, at: &Times) -> f32 {
        // Whoever has the other rope is a moment late.
        let late = half as f32 * 0.035;
        if now < at.shuts {
            return OPEN * smooth(span(now, late, OPENS - late).powf(0.82));
        }
        if now < at.leaves {
            return OPEN * (1.0 - span(now, at.shuts, CLOSES).powf(1.7));
        }
        262.0 * smooth(span(now, at.leaves + late, LEAVES - late).powf(0.9))
    }

    fn new(pleats: usize, at: &Times) -> Cloth {
        const STEPS: usize = 4;
        let dt = 1.0 / RATE / STEPS as f32;
        let pleats = pleats.min(EDGES - 1);
        // How wide each pleat is when it's closed, no two alike.
        let wide: [[f32; EDGES]; 2] = std::array::from_fn(|h| {
            let w: [f32; EDGES] = std::array::from_fn(|j| if (1..=pleats).contains(&j) { 0.8 + 0.4 * chance(j as u32 + 40 * h as u32, 3) } else { 0.0 });
            let all: f32 = w.iter().sum();
            w.map(|v| v / all.max(1e-3) * 338.0)
        });
        let mut now: Halves = std::array::from_fn(|h| {
            let mut far = 0.0;
            std::array::from_fn(|j| {
                far += wide[h][j];
                Hung { at: far, ..Hung::default() }
            })
        });
        let mut want: [[f32; EDGES]; 2] = std::array::from_fn(|h| std::array::from_fn(|j| now[h][j].at));
        let mut bellied = [[0.0f32; EDGES]; 2];
        let n = (at.gone * RATE) as usize + 2;
        let mut kept = Vec::with_capacity(n);
        for i in 0..n {
            kept.push(now);
            for step in 0..STEPS {
                let t = i as f32 / RATE + (step + 1) as f32 * dt;
                for h in 0..2 {
                    want[h][0] = Cloth::pulled(h, t, at);
                    for j in 1..=pleats {
                        // Pushed together by the one before, or pulled out by it.
                        let near = want[h][j - 1];
                        want[h][j] = want[h][j].max(near + wide[h][j] * 0.36).min(near + wide[h][j]);
                    }
                    let was = now[h];
                    for j in 0..=pleats {
                        let e = &mut now[h][j];
                        let before = e.fast;
                        if j == 0 {
                            e.fast = (want[h][0] - e.at) / dt;
                            e.at = want[h][0];
                        } else {
                            e.fast += ((want[h][j] - e.at) * 2300.0 - e.fast * 92.0) * dt;
                            e.at += e.fast * dt;
                        }
                        let shove = ((e.fast - before) / dt).clamp(-6000.0, 6000.0);
                        let own = 5.3 + 1.1 * chance(j as u32 + 40 * h as u32, 9);
                        let beside = was[j.saturating_sub(1)].swing + was[(j + 1).min(pleats)].swing - 2.0 * was[j].swing;
                        e.swung += (-own * own * e.swing - 1.9 * e.swung - shove * 0.82 + beside * 26.0) * dt;
                        e.swing += e.swung * dt;
                        let b = &mut bellied[h][j];
                        *b += (-170.0 * e.belly - 5.0 * *b - shove * 0.55) * dt;
                        e.belly += *b * dt;
                    }
                }
                // The two halves meet, and give each other a knock.
                let over = now[0][0].at + now[0][0].swing + now[1][0].at + now[1][0].swing;
                if over < 0.0 {
                    for half in &mut now {
                        half[0].swing -= over / 2.0;
                        half[0].swung = half[0].swung.abs() * 0.3;
                    }
                }
            }
        }
        Cloth(kept)
    }

    fn at(&self, now: f32) -> Halves {
        let last = self.0.len() - 1;
        let at = (now.max(0.0) * RATE).min(last as f32);
        let (i, k) = (at as usize, at.fract());
        let (a, b) = (&self.0[i], &self.0[(i + 1).min(last)]);
        std::array::from_fn(|h| {
            std::array::from_fn(|j| {
                let (a, b) = (&a[h][j], &b[h][j]);
                Hung { at: lerp(a.at, b.at, k), swing: lerp(a.swing, b.swing, k), belly: lerp(a.belly, b.belly, k), fast: lerp(a.fast, b.fast, k), swung: lerp(a.swung, b.swung, k) }
            })
        })
    }
}

/// How far each fold strays from hanging straight, by its half, its edge and how far down it is.
fn strays() -> Vec<[[f32; ROWS]; EDGES]> {
    (0..2u32)
        .map(|h| {
            std::array::from_fn(|j| {
                let c = |n: u32| chance(j as u32 + h * 40, 20 + n) * TAU;
                std::array::from_fn(|r| {
                    let s = r as f32 / (ROWS - 1) as f32;
                    s.powf(0.8) * (2.9 * (s * 3.3 + c(0)).sin() + 1.5 * (s * 7.9 + c(1)).sin())
                })
            })
        })
        .collect()
}

// --- How velvet takes light ------------------------------------------------------------------------------------------------------------------

/// What a pleat gives back all the way across it, left to right, of light from in front, from the left and from the right: for a few kinds of
/// pleat, each pulled out to pushed together, each in and out of the way of a shutter.
///
/// Velvet's the other way about from everything else: its pile stands up, so it's darkest where it faces you and shines where it turns away.
struct Weave(Vec<Pleat>);

type Pleat = [[f32; 4]; WAYS];

const WAYS: usize = 256;
const KINDS: usize = 3;
const PUSHED: usize = 16;
const BLURS: usize = 6;
/// How much of a pleat each of those is blurred over.
const BLURRED: [f32; BLURS] = [0.0, 0.06, 0.14, 0.26, 0.42, 0.62];
/// How wide a pleat is, pushed together and pulled out.
const NARROW: f32 = 8.0;
const FULL: f32 = 36.0;

impl Weave {
    fn new() -> Weave {
        let mut all = Vec::with_capacity(KINDS * PUSHED * BLURS);
        for kind in 0..KINDS {
            for pushed in 0..PUSHED {
                let sharp = Weave::pleat(kind, lerp(NARROW, FULL, pushed as f32 / (PUSHED - 1) as f32));
                for blur in BLURRED {
                    let r = (blur * WAYS as f32 / 2.0) as usize;
                    if r == 0 {
                        all.push(sharp);
                        continue;
                    }
                    let mut sum = [0.0f32; 4];
                    let of = |i: usize| &sharp[i % WAYS];
                    (0..=2 * r).for_each(|d| (0..4).for_each(|c| sum[c] += of(WAYS * 2 + d - r)[c]));
                    all.push(std::array::from_fn(|i| {
                        let out = sum.map(|v| v / (2 * r + 1) as f32);
                        (0..4).for_each(|c| sum[c] += of(WAYS * 2 + i + r + 1)[c] - of(WAYS * 2 + i - r)[c]);
                        out
                    }));
                }
            }
        }
        Weave(all)
    }

    fn pleat(kind: usize, wide: f32) -> [[f32; 4]; WAYS] {
        let n = WAYS as f32;
        // As much cloth to every pleat: the narrower, the deeper.
        let tall = (32.0f32 * 32.0 - wide * wide / 4.0).max(4.0).sqrt();
        let high: [f32; WAYS] = std::array::from_fn(|i| {
            let p = (i as f32 + 0.5) / n;
            let p = [p, p.powf(1.22), 1.0 - (1.0 - p).powf(1.16)][kind];
            let crease = |at: f32, w: f32| (-((p - at) / w).powi(2)).exp();
            let folds = [0.0, 0.13 * crease(0.66, 0.075), 0.10 * crease(0.36, 0.06)][kind];
            tall * ((p * PI).sin().max(0.0).powf([0.80, 0.70, 0.92][kind]) - folds)
        });
        let apart = wide / n;
        std::array::from_fn(|i| {
            let slope = (high[(i + 2).min(WAYS - 1)] - high[i.saturating_sub(2)]) / (4.0 * apart);
            let l = (1.0 + slope * slope).sqrt();
            let (nx, nz) = (-slope / l, 1.0 / l);
            // How high the cloth stands on either side, seen from here.
            let rise = |way: i32| (1..56).map(|d| d * 3).map(|d| ((high[(i as i32 + way * d).rem_euclid(WAYS as i32) as usize] - high[i]) / (d as f32 * apart)).max(0.0)).fold(0.0, f32::max).atan();
            let (left, right) = (rise(-1), rise(1));
            let open = ((PI - left - right) / PI).clamp(0.0, 1.0);
            let sheen = (1.0 - nz).powf(1.5);
            let front = open.powf(1.15) * (0.22 + 0.12 * nz + 1.05 * sheen);
            let raked = |blocked: f32, nx: f32| {
                let low = 0.52f32;
                let facing = (nx * low.cos() + nz * low.sin()).max(0.0);
                let seen = smooth(((low + 0.16 - blocked) / 0.32).clamp(0.0, 1.0));
                seen * (0.24 * facing + 1.10 * sheen * facing.sqrt())
            };
            [front, raked(left, -nx), raked(right, nx), high[i] / tall]
        })
    }

    /// A pleat of a kind, `wide`, and blurred over `blur` of itself: between the four that are nearest to that.
    fn of(&self, kind: usize, wide: f32, blur: f32) -> Pleat {
        let pushed = ((wide - NARROW) / (FULL - NARROW) * (PUSHED - 1) as f32).clamp(0.0, (PUSHED - 1) as f32 - 1e-3);
        let b = BLURRED.iter().rposition(|b| blur >= *b).unwrap_or(0).min(BLURS - 2);
        let bk = ((blur - BLURRED[b]) / (BLURRED[b + 1] - BLURRED[b])).clamp(0.0, 1.0);
        let (p, pk) = (pushed as usize, pushed.fract());
        let at = |p: usize, b: usize| &self.0[(kind % KINDS * PUSHED + p) * BLURS + b];
        let four = [(at(p, b), (1.0 - pk) * (1.0 - bk)), (at(p + 1, b), pk * (1.0 - bk)), (at(p, b + 1), (1.0 - pk) * bk), (at(p + 1, b + 1), pk * bk)];
        std::array::from_fn(|i| std::array::from_fn(|c| four.iter().map(|(t, k)| t[i][c] * k).sum()))
    }
}

/// How its pile lies, brushed a little this way and that: 256 of its threads by as many rows, twice as far apart as the picture's units.
fn nap() -> Vec<[f32; 256]> {
    (0..256).map(|y| std::array::from_fn(|x| 1.0 + 0.30 * (fog(x as f32 * 0.5, y as f32 * 0.16) - 0.5) + 0.17 * (fog(x as f32 * 5.0, y as f32 * 0.9 + 40.0) - 0.5) + 0.05 * (chance(x as u32, y as u32) - 0.5))).collect()
}

/// A color for every amount of light, up to as much as there is.
const LIT: usize = 512;
type Ramp = [[u8; 4]; LIT];

fn ramp(of: impl Fn(f32) -> Rgb) -> Ramp {
    std::array::from_fn(|i| {
        let [r, g, b] = of(i as f32 / (LIT - 1) as f32);
        [b, g, r, 255]
    })
}

/// A place along a pleat's hem: how much lower it is there, how far along the cloth that is, and of the cord of the fringe that's there, how
/// long it is, how much light it gives back and where its twist begins.
#[derive(Clone, Copy, Default)]
struct Cord {
    low: f32,
    twist: f32,
    long: f32,
    round: f32,
    begins: f32,
}

/// How many steps there are from the lamps' velvet to the footlights'.
const STEPS: usize = 24;
/// How much light is the top of a ramp.
const TOP: f32 = 1.5;

#[inline(always)]
fn shade(ramp: &Ramp, l: f32) -> [u8; 4] {
    ramp[((l * ((LIT - 1) as f32 / TOP)) as usize).min(LIT - 1)]
}

#[inline(always)]
fn blend(p: &mut [u8; 4], c: [u8; 4], k: f32) {
    let a = (k.clamp(0.0, 1.0) * 256.0) as u16;
    *p = std::array::from_fn(|i| if i == 3 { 255 } else { ((u16::from(p[i]) * (256 - a) + u16::from(c[i]) * a) >> 8) as u8 });
}

/// What light there is on the curtain.
#[derive(Clone, Copy)]
struct Lamps {
    foot: f32,
    /// The one from the back of the house: where, how big and how bright.
    spot: (P, f32, f32),
    /// What gets past the curtain's edges from the light behind it.
    spill: f32,
    edge: f32,
}

impl Lamps {
    /// From in front, from the left and from the right.
    fn at(&self, x: f32, y: f32) -> [f32; 3] {
        let far = (x - MIDDLE).abs();
        let under = smooth((y - 78.0) / 90.0) * 0.75 + 0.25;
        let low = (y / HEM).clamp(0.0, 1.1);
        let foot = self.foot * (0.18 + 0.62 * low * low * low) * (1.0 - 0.25 * (far / 320.0).powi(2));
        let ((sx, sy), r, bright) = self.spot;
        let d = (x - sx).hypot((y - sy) * 0.96);
        let spot = bright * (1.0 - smooth((d - r * 0.88) / (r * 0.2)));
        // It comes from a little to one side of whatever it's on, so the shine goes over from one side of a pleat to the other across it.
        let side = ((x - sx) / r).clamp(-1.0, 1.0);
        let spill = self.spill * (-((far - self.edge).max(0.0)) / 66.0).exp() * (0.30 + 0.70 * low * low) * under;
        let (from_left, from_right) = if x < MIDDLE { (0.0, spill) } else { (spill, 0.0) };
        let key = 0.44 * under * (0.5 + 0.5 * self.foot) * (1.0 - 0.45 * x / 640.0);
        [(0.05 + foot) * under + spot * 0.62, key + spot * 0.42 * (1.0 + side) + from_left, 0.10 * under * self.foot + spot * 0.42 * (1.0 - side) + from_right]
    }
}

/// How near the camera is, and what it's nearing.
#[derive(Clone, Copy)]
struct Near(f32);

const TOWARDS: P = (320.0, 214.0);

impl Near {
    fn map(&self) -> Map {
        Map([self.0, 0.0, TOWARDS.0 * (1.0 - self.0), 0.0, self.0, TOWARDS.1 * (1.0 - self.0)])
    }
}

// --- What's made once ------------------------------------------------------------------------------------------------------------------------

/// What doesn't change, for a picture as big as this.
struct Kept {
    w: usize,
    h: usize,
    /// The stage with nobody on it, under its one light.
    boards: Vec<[u8; 4]>,
    /// The boards in front of the curtain, by the footlights.
    apron: Sheet,
    valance: Sheet,
    /// Where there's nothing to be seen through it, from which of its pixels to which; and those of its edges that there is, a little.
    solid: Vec<(usize, usize)>,
    soft: Vec<usize>,
    tassel: Sheet,
    shells: Sheet,
}

/// How much longer the valance is in the channel's own picture than in a set's, which is seen whole: the name on it's in title safe there.
fn lower(small: bool) -> f32 {
    if small { 0.0 } else { 16.0 }
}

/// How far the valance comes down, at `x`, `lower` than it does on a set: three swags, the middle one the widest. And which of them it is, and how
/// far along it.
fn swag(x: f32, lower: f32) -> (f32, usize, f32) {
    const ENDS: [f32; 4] = [-14.0, 196.0, 444.0, 654.0];
    let i = if x < ENDS[1] { 0 } else if x < ENDS[2] { 1 } else { 2 };
    let k = ((x - ENDS[i]) / (ENDS[i + 1] - ENDS[i])).clamp(0.0, 1.0);
    let sag = (4.0 * k * (1.0 - k)).powf(0.8);
    (50.0 + lower + sag * [36.0, 48.0, 36.0][i], i, k)
}

/// How tall the picture of the valance is, on a set.
const VALANCE: f32 = 128.0;
const TASSEL: (f32, f32) = (26.0, 66.0);
const ROSE: (f32, f32) = (76.0, 160.0);
const SHELLS: f32 = 22.0;

/// The clouds, between one point of them and the next: `u` and `v` in points.
fn fog(u: f32, v: f32) -> f32 {
    let tile = clouds();
    let (iu, iv) = (u.floor(), v.floor());
    let (fu, fv) = (u - iu, v - iv);
    let (iu, iv) = (iu as i32 as usize, iv as i32 as usize);
    let at = |i: usize, j: usize| tile[(iv.wrapping_add(j) & 255) * 256 + (iu.wrapping_add(i) & 255)];
    lerp(lerp(at(0, 0), at(1, 0), fu), lerp(at(0, 1), at(1, 1), fu), fv)
}

/// The boards' own color at a place in the picture, and how much of it there is between two of them.
fn board(x: f32, y: f32) -> (Rgb, f32) {
    // They all go to one place, straight ahead.
    const FAR: f32 = 226.0;
    let deep = (TALL - FAR) / (y - FAR).max(1.0);
    let u = (x - MIDDLE) * deep / 47.0 + 0.5;
    let (i, f) = (u.floor(), u - u.floor());
    let who = (i as i32 + 60) as u32;
    let long = deep * 260.0 + chance(who, 5) * 400.0;
    let part = (long / 210.0).floor();
    let own = chance(who * 7 + part as i32 as u32, 1);
    let grain = fog(u * 46.0 + own * 90.0, long * 0.16) * 0.7 + fog(u * 150.0, long * 0.5 + own * 77.0) * 0.3;
    let wood = mix([104, 58, 30], [176, 112, 62], (own * 0.55 + grain * 0.6).clamp(0.0, 1.0));
    let line = (f.min(1.0 - f) * 47.0 / deep).min((long / 210.0 - part).min(1.0) * 210.0 / deep * 0.3);
    (wood, 1.0 - smooth(line / 1.3) * 0.8 - 0.2)
}

impl Kept {
    fn new(w: usize, h: usize, weave: &Weave) -> Kept {
        let full = h as f32 / TALL;
        let k = 1.0 / full;
        // How much light comes up off the pool, along the picture and down it.
        let across: Vec<f32> = (0..w).map(|x| (-(((x as f32 + 0.5) * k - POOL.0) / 210.0).powi(2)).exp()).collect();
        let mut boards = Vec::with_capacity(w * h);
        for y in 0..h {
            let y = (y as f32 + 0.5) * k;
            let down = (-((y - POOL.1) / 130.0).powi(2)).exp();
            // Nothing's seen of what's behind the valance.
            boards.extend(across.iter().enumerate().map(|(x, a)| if y < 50.0 { [0, 0, 0, 255] } else { Kept::house((x as f32 + 0.5) * k, y, k, a * down) }).map(|[r, g, b, _]| [b, g, r, 255]));
        }
        let from = (APRON * full) as usize;
        let apron = Sheet::new(w, h.saturating_sub(from).max(2), |x, y| {
            let (x, y) = ((x as f32 + 0.5) * k, ((y + from) as f32 + 0.5) * k);
            let (wood, gap) = board(x, y);
            let warm = 0.30 + 0.62 * smooth((y - APRON) / 50.0);
            let c = mix(wood, [14, 5, 6], gap * 0.9);
            (std::array::from_fn(|i| (f32::from(c[i]) * warm * [1.12, 0.86, 0.62][i] + [16.0, 2.0, 3.0][i]).min(255.0) as u8), 1.0)
        });
        let fine = full.clamp(0.5, 2.0);
        let valance = Kept::valance(w, full, weave);
        let (mut solid, mut soft): (Vec<(usize, usize)>, Vec<usize>) = (Vec::new(), Vec::new());
        for (i, p) in valance.px.iter().enumerate() {
            match (p[3], solid.last_mut()) {
                (0, _) => {}
                (255, Some(run)) if run.1 == i => run.1 = i + 1,
                (255, _) => solid.push((i, i + 1)),
                _ => soft.push(i),
            }
        }
        Kept { w, h, boards, apron, valance, solid, soft, tassel: painted(TASSEL.0, TASSEL.1, fine * 1.5, tassel), shells: painted(640.0, SHELLS, fine, shells) }
    }

    /// The theater behind the curtain at a place: its back wall and its boards, and what the one lamp does to them.
    fn house(x: f32, y: f32, k: f32, bounce: f32) -> [u8; 4] {
        const WALL: f32 = 336.0;
        if y > WALL - 9.0 && y < WALL {
            // The board along the foot of it, with the light on its top edge.
            let c = if y < WALL - 7.6 { [104.0, 70.0, 48.0] } else { [44.0, 24.0, 20.0].map(|v: f32| v * lerp(0.4, 1.0, (WALL - y) / 8.0)) };
            let up = (bounce * 1.1).powf(1.3) + 0.08;
            return [(c[0] * up + 6.0) as u8, (c[1] * up + 5.0) as u8, (c[2] * up + 11.0) as u8, 255];
        }
        if y < WALL {
            // Brick, only just: the light that comes up off the boards.
            let row = (y / 11.0).floor();
            let u = x / 27.0 + if row as i32 % 2 == 0 { 0.5 } else { 0.0 };
            let (fu, fv) = (u - u.floor(), y / 11.0 - row);
            let joint = (fu.min(1.0 - fu) * 27.0).min(fv.min(1.0 - fv) * 11.0);
            let own = chance(u.floor() as i32 as u32, row as u32);
            let brick = (0.72 + 0.4 * own) * (0.55 + 0.45 * smooth(joint / (1.3f32).max(k * 0.3)));
            let up = bounce * 0.95 * smooth((y - 60.0) / 290.0).powf(1.4) + 0.05;
            let c = [122.0, 70.0, 60.0].map(|v| v * brick * up);
            return [(c[0] + 7.0) as u8, (c[1] + 6.0) as u8, (c[2] + 15.0) as u8, 255];
        }
        let (dx, dy) = ((x - POOL.0) / ACROSS, (y - POOL.1) / DEEP);
        let r = dx.hypot(dy);
        let (wood, gap) = board(x, y);
        let gap = if k > 3.0 { 0.0 } else { gap };
        let lamp = (1.0 - smooth((r - 0.9) / 0.16)) * (1.0 - 0.18 * r.min(1.0));
        let glare = lamp * (0.16 + 0.34 * (-dx * dx * 4.0).exp());
        let fringe = (1.0 - ((r - 0.97) / 0.07).abs()).max(0.0) * 0.3;
        let dim = bounce * 0.46 + 0.05;
        let c = mix(wood, [10, 5, 9], gap * 0.85);
        std::array::from_fn(|i| {
            if i == 3 {
                return 255;
            }
            let on = [1.50, 1.52, 1.40][i] * lamp + [0.9, 0.42, 0.1][i] * fringe + [0.9, 0.8, 0.9][i] * dim;
            (f32::from(c[i]) * on + [255.0, 240.0, 206.0][i] * glare + [5.0, 4.0, 9.0][i]).min(255.0) as u8
        })
    }

    /// The valance: folds that hang from one end of a swag to the other, lit from under it, and its fringe.
    fn valance(w: usize, full: f32, weave: &Weave) -> Sheet {
        let small = full < 0.4;
        let tall = VALANCE + lower(small);
        let h = ((tall * full) as usize).max(9);
        let k = tall / h as f32;
        let (velvet, gold) = (ramp(|l| along(WARM, l)), ramp(|l| along(GOLD, l)));
        let rgb = |[b, g, r, _]: [u8; 4]| [r, g, b];
        let folds: [[Pleat; 8]; 3] = std::array::from_fn(|i| std::array::from_fn(|n| weave.of(i, 24.0 - 10.0 * (n as f32 + 0.5) / 7.5, 0.0)));
        let fringe = if small { 20.0 } else { 17.0 };
        // The channel's name's sewn on the middle of it.
        let name = (!small).then(|| painted(640.0, tall, full, cipher)).filter(|n| (n.w, n.h) == (w, h));
        Sheet::new(w, h, |px, py| {
            let (x, y) = ((px as f32 + 0.5) / full, (py as f32 + 0.5) * k);
            let (low, i, along_it) = swag(x, lower(small));
            let d = y - low;
            let side = (along_it - 0.5).abs() * 2.0;
            let round = 1.0 - 0.45 * side.powi(3);
            if d < 0.0 {
                // Its folds are all pinched together at the swag's ends.
                let v = (y / low).max(0.0);
                let fold = v.powf(1.25) * 4.6 + 0.35 * (along_it * 5.0 + i as f32 * 2.1).sin() * (1.0 - v) + 0.2;
                let p = folds[i][(side * 7.0) as usize & 7][((fold - fold.floor()) * 255.0) as usize & 255];
                let l = (0.16 * p[0] + 0.74 * p[2] * v + 0.16 * p[1]) * round * (0.35 + 0.75 * v);
                let cloth = rgb(shade(&velvet, l * 1.25));
                let sewn = name.as_ref().and_then(|n| n.px.get(py * w + px)).copied().unwrap_or([0; 4]);
                return (mix(cloth, [sewn[2], sewn[1], sewn[0]], f32::from(sewn[3]) / 255.0), 1.0);
            }
            let thread = x + d * 0.04 * (along_it - 0.5) * 20.0 / 17.0;
            if d < 6.0 {
                let twist = 0.5 + 0.5 * ((thread * 1.15 + d * 0.9).sin());
                return (rgb(shade(&gold, (0.42 + 0.55 * twist) * round * (0.6 + 0.4 * (d / 6.0 * PI).sin()))), 1.0);
            }
            let cord = thread / 3.7;
            let (n, f) = (cord.floor(), cord - cord.floor());
            let long = fringe - 3.0 * chance(n as i32 as u32, 71);
            let bright = (f * PI).sin().max(0.0).powf(0.7) * (0.75 + 0.25 * (d * 1.7 + f * 4.0).sin());
            let edge = ((6.0 + long - d) / k.max(1.0)).clamp(0.0, 1.0);
            (rgb(shade(&gold, bright * round * lerp(0.42, 0.95, (d - 6.0) / fringe))), edge)
        })
    }
}

/// Something painted once, `w` by `h` units, `fine` points to a unit, and nothing where nothing was painted. It's done on black and on white: how
/// far apart the two are is how much shows through.
fn painted(w: f32, h: f32, fine: f32, of: impl Fn(&mut Stage, &Map)) -> Sheet {
    let (pw, ph) = (((w * fine) as usize).max(8), ((h * fine) as usize).max(8));
    let m = Map::scale(TALL / h, TALL / h);
    let on = [[0; 3], [255; 3]].map(|c| {
        let mut s = Stage::new(pw, ph);
        s.ground(c);
        of(&mut s, &m);
        s.pixels().as_chunks::<4>().0.to_vec()
    });
    Sheet::new(pw, ph, |x, y| {
        let (b, w) = (on[0][y * pw + x], on[1][y * pw + x]);
        let there = 255 - u32::from(w[1].saturating_sub(b[1]));
        if there == 0 { ([0; 3], 0.0) } else { ([2, 1, 0].map(|c| (u32::from(b[c]) * 255 / there).min(255) as u8), there as f32 / 255.0) }
    })
}

/// The channel's name in gold thread, where it is on the valance.
fn cipher(s: &mut Stage, m: &Map) {
    const CAP: f32 = 36.0;
    let at = put(MIDDLE - look::WIDE * CAP / 2.0, safe::title(640, 480).y as f32 + 1.0, CAP, 0.0).then(*m);
    let name = &logo().all;
    let big = at.0[0] / CAP;
    s.fill(name, &at.then(Map::shift(0.0, 1.6 * big)), faint([40, 4, 10], 0.8));
    s.each(name, &at, How::Over, |x, y| {
        // Satin stitch: threads side by side on a slant.
        let thread = ((x * 0.9 + y * 0.5) * 2.1 / big).sin() * 0.5 + 0.5;
        (along(GOLD, 0.30 + 0.30 * thread + 0.10 * ((x * 0.12 - y * 0.2) / big).sin()), 1.0)
    });
}

fn tassel(s: &mut Stage, m: &Map) {
    let x = TASSEL.0 / 2.0;
    let across = |a: f32, b: f32| (m.at((x - a, 0.0)), m.at((x + b, 0.0)));
    let gold: Stops = &[(0.0, [94, 50, 10]), (0.3, [226, 164, 50]), (0.42, [255, 236, 160]), (0.6, [206, 138, 34]), (1.0, [66, 30, 8])];
    let (a, b) = across(9.0, 9.0);
    s.fill(&Path::ribbon(&[(x, -2.0), (x, 16.0)], |_| 3.4), m, Paint::Along(a, b, gold));
    // Its skirt, a thread at a time.
    for i in 0..9 {
        let k = i as f32 / 8.0 * 2.0 - 1.0;
        let path = Path::ribbon(&[(x + k * 5.0, 30.0), (x + k * 8.6, 44.0), (x + k * 9.6, 61.0 - k * k * 2.0 - 2.0 * chance(i, 4))], |_| 2.7);
        s.fill(&path, m, along(gold, (k * 0.5 + 0.5 + 0.1 * (chance(i, 2) - 0.5)).clamp(0.0, 1.0)));
    }
    s.fill(&Path::ellipse((x, 23.0), 8.0, 8.6), m, Paint::Along(a, b, gold));
    s.fill(&Path::round(x - 7.4, 28.6, 14.8, 4.4, 2.0), m, Paint::Along(a, b, gold));
    s.fill(&Path::round(x - 5.4, 13.6, 10.8, 3.6, 1.6), m, Paint::Along(a, b, gold));
}

/// The footlights from behind: a row of tin shells.
fn shells(s: &mut Stage, m: &Map) {
    for i in 0..8 {
        let x = 40.0 + i as f32 * 80.0;
        let y = SHELLS + 13.0;
        let ribs = 7;
        let rim: Vec<P> = (0..=ribs * 6).map(|i| i as f32 / (ribs * 6) as f32).map(|k| {
            let a = PI + k * PI;
            let r = 27.0 + 2.6 * (k * ribs as f32 * PI).sin().abs();
            (x + a.cos() * r * 1.05, y + a.sin() * r)
        }).collect();
        let shape = Path::of(rim.clone());
        s.fill(&shape, m, Paint::Round(m.at((x, y)), 30.0 * m.0[0], &[(0.0, [10, 5, 6]), (0.7, [36, 18, 12]), (0.93, [92, 50, 20]), (1.0, [220, 150, 60])]));
        for i in 0..=ribs {
            let a = PI + i as f32 / ribs as f32 * PI;
            s.fill(&Path::ribbon(&[(x, y), (x + a.cos() * 28.0, y + a.sin() * 26.5)], |k| 0.6 + k * 1.2), m, [16, 8, 8]);
        }
        s.fill(&Path::ribbon(&rim, |_| 1.8), m, [255, 214, 128]);
    }
}

/// What roses there may be: from the light down to the deep of them. It's the same all of a play.
const ROSES: [Stops; 3] = [
    &[(0.0, [96, 34, 34]), (0.22, [184, 96, 78]), (0.45, [236, 182, 148]), (0.7, [252, 232, 206]), (1.0, [255, 253, 244])],
    &[(0.0, [104, 18, 48]), (0.22, [196, 70, 96]), (0.45, [240, 146, 154]), (0.7, [255, 206, 200]), (1.0, [255, 244, 236])],
    &[(0.0, [62, 26, 84]), (0.22, [132, 86, 156]), (0.45, [190, 154, 210]), (0.7, [230, 210, 242]), (1.0, [252, 247, 255])],
];

/// A rose with a long stem, its head up, in color `dye`: `which` is how far it's turned to you, and how far it's opened.
fn rose(fine: f32, which: usize, dye: usize) -> Sheet {
    let stalk = painted(ROSE.0, ROSE.1, fine, stalk);
    let (w, h) = (stalk.w, stalk.h);
    let head = bloom((w, h), ((HEAD.0 * fine, HEAD.1 * fine), 29.0 * fine), [0.50, 1.02][which.min(1)], [0.30, 1.0][which.min(1)], ROSES[dye.min(ROSES.len() - 1)]);
    Sheet::new(w, h, |x, y| {
        let ((c, a), [b, g, r, under]) = (head[y * w + x], stalk.px[y * w + x]);
        let under = f32::from(under) / 255.0 * (1.0 - a);
        let all = a + under;
        (mix([r, g, b], c, if all > 0.0 { a / all } else { 0.0 }), all)
    })
}

/// Where a rose's head is in its picture, and how far a unit of it goes there.
const HEAD: P = (ROSE.0 / 2.0, 34.0);

/// What it isn't, one play in seven. It grows the same way.
const CABBAGE: f32 = 92.0;

fn cabbage(fine: f32) -> Sheet {
    let n = ((CABBAGE * fine) as usize).max(9);
    let half = n as f32 / 2.0;
    let head = bloom((n, n), ((half, half * 0.96), half * 0.80), 0.92, 0.62, &[(0.0, [14, 44, 24]), (0.2, [46, 98, 46]), (0.42, [112, 166, 76]), (0.66, [180, 214, 124]), (0.85, [226, 242, 180]), (1.0, [248, 255, 226])]);
    Sheet::new(n, n, |x, y| head[y * n + x])
}

/// Its petals, in the round: each a piece of a cup of its own, further out and further open than the last, a third and a bit of the way round
/// from it. They're drawn once, with what's nearest in front, so it takes no more than there are of them.
fn bloom((w, h): (usize, usize), (at, big): (P, f32), tilt: f32, open: f32, dye: Stops) -> Vec<(Rgb, f32)> {
    const PETALS: usize = 19;
    const ALONG: usize = 13;
    const ACROSS: usize = 15;
    // Twice as fine each way as it's kept.
    let (bw, bh) = (w * 2, h * 2);
    let mut near = vec![f32::MIN; bw * bh];
    let mut bright = vec![0.0f32; bw * bh];
    let (sin, cos) = tilt.sin_cos();
    let big = big * 2.0;
    for i in 0..PETALS {
        let k = i as f32 / (PETALS - 1) as f32;
        let c = |n: u32| chance(i as u32, 500 + n) - 0.5;
        let round = i as f32 * 2.399 + 0.5 * c(0);
        let (r, tall) = (lerp(0.07, 0.62, k.powf(0.85)), lerp(1.02, 0.86, k) + 0.07 * c(1));
        let half = lerp(1.9, 0.86, k.powf(0.5)) + 0.12 * c(2);
        let flare = open * k.powi(3) * 0.85 + 0.05;
        let curl = 0.05 + 0.30 * k * open + 0.05 * c(3);
        let place = |a: usize, b: usize| -> [f32; 3] {
            let (u, v) = (a as f32 / (ACROSS - 1) as f32 * 2.0 - 1.0, b as f32 / (ALONG - 1) as f32);
            // Its end's rounded, with a little point to it.
            let v = v * (1.0 - 0.22 * u.abs().powf(3.0) + 0.04 * (1.0 - (u * 5.0).abs()).max(0.0));
            let lip = (v - 0.72).max(0.0) / 0.28;
            let out = r * (v.powf(0.5) * (1.0 - 0.22 * smooth(v) * (1.0 - k))) + flare * v * v * 0.45 + curl * lip * lip * 0.42 + 0.035 * u + 0.02 * (u * 7.0 + i as f32).sin() * lip;
            let up = tall * v.powf(1.1) - curl * lip * lip * 0.34 - flare * v * v * 0.24;
            let a = round + u * half * (0.55 + 0.45 * (v * PI * 0.62).sin());
            let (x, z) = (a.sin() * out, a.cos() * out);
            // Tipped towards you.
            let y = 0.55 - up;
            [x, y * cos + z * sin - 0.10, z * cos - y * sin]
        };
        let mesh: Vec<[f32; 3]> = (0..ALONG * ACROSS).map(|n| place(n % ACROSS, n / ACROSS)).collect();
        for b in 0..ALONG - 1 {
            for a in 0..ACROSS - 1 {
                let n = b * ACROSS + a;
                for t in [[n, n + 1, n + ACROSS], [n + 1, n + ACROSS + 1, n + ACROSS]] {
                    let p = t.map(|i| mesh[i]);
                    let (e, f): ([f32; 3], [f32; 3]) = (std::array::from_fn(|i| p[1][i] - p[0][i]), std::array::from_fn(|i| p[2][i] - p[0][i]));
                    let mut face = [e[1] * f[2] - e[2] * f[1], e[2] * f[0] - e[0] * f[2], e[0] * f[1] - e[1] * f[0]];
                    let l = (face[0] * face[0] + face[1] * face[1] + face[2] * face[2]).sqrt().max(1e-9);
                    // It's thin: whichever side of it is seen is the one that's lit.
                    let way = if face[2] < 0.0 { -1.0 } else { 1.0 };
                    face = face.map(|v| v / l * way);
                    let lit = (face[0] * -0.36 + face[1] * -0.52 + face[2] * 0.78).max(0.0);
                    // Deep in it, it's dark, and its edges let the light through.
                    let v = (b as f32 + 0.5) / (ALONG - 1) as f32;
                    let l = 0.16 + 0.58 * lit + 0.30 * smooth((v - 0.5) / 0.5) - 0.12 * (1.0 - v);
                    let q = p.map(|p| (at.0 * 2.0 + p[0] * big, at.1 * 2.0 + p[1] * big));
                    let area = (q[1].0 - q[0].0) * (q[2].1 - q[0].1) - (q[1].1 - q[0].1) * (q[2].0 - q[0].0);
                    if area.abs() < 1e-6 {
                        continue;
                    }
                    let span = |v: [f32; 3], n: usize| ((v[0].min(v[1]).min(v[2]).max(0.0)) as usize, ((v[0].max(v[1]).max(v[2]).max(0.0)) as usize + 1).min(n));
                    let ((x0, x1), (y0, y1)) = (span(q.map(|q| q.0), bw), span(q.map(|q| q.1), bh));
                    for y in y0..y1 {
                        for x in x0..x1 {
                            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                            let one = |a: P, b: P| ((b.0 - a.0) * (py - a.1) - (b.1 - a.1) * (px - a.0)) / area;
                            let (c, a) = (one(q[0], q[1]), one(q[1], q[2]));
                            let b = 1.0 - a - c;
                            if a < -1e-3 || b < -1e-3 || c < -1e-3 {
                                continue;
                            }
                            let z = a * p[0][2] + b * p[1][2] + c * p[2][2];
                            if z > near[y * bw + x] {
                                near[y * bw + x] = z;
                                bright[y * bw + x] = l;
                            }
                        }
                    }
                }
            }
        }
    }
    // What stands in front of something shades it.
    let far = (big / 29.0).max(1.0);
    let round: [P; 14] = std::array::from_fn(|i| (i as f32 * 2.399, far * (1.0 + 0.42 * i as f32))).map(|(a, r): P| (a.cos() * r, a.sin() * r - far));
    let shaded: Vec<f32> = (0..bw * bh)
        .map(|n| {
            if near[n] == f32::MIN {
                return 0.0;
            }
            let (x, y) = ((n % bw) as f32, (n / bw) as f32);
            let mut dark = 0.0;
            for (dx, dy) in round {
                let (sx, sy) = (x + dx, y + dy);
                if sx >= 0.0 && sy >= 0.0 && (sx as usize) < bw && (sy as usize) < bh {
                    let over = near[sy as usize * bw + sx as usize] - near[n];
                    dark += (over / 0.10).clamp(0.0, 1.0) * (1.0 - 0.4 * (over / 0.8).clamp(0.0, 1.0));
                }
            }
            (bright[n] * (1.0 - 0.062 * dark)).max(0.02)
        })
        .collect();
    (0..w * h)
        .map(|n| {
            let (x, y) = (n % w * 2, n / w * 2);
            let four = [y * bw + x, y * bw + x + 1, (y + 1) * bw + x, (y + 1) * bw + x + 1];
            let there = four.iter().filter(|i| shaded[**i] > 0.0).count();
            let sum: f32 = four.iter().map(|i| shaded[*i]).sum();
            (along(dye, sum / there.max(1) as f32), there as f32 / 4.0)
        })
        .collect()
}

/// The rest of it: a stem with thorns, two leaves, and what holds the head.
fn stalk(s: &mut Stage, m: &Map) {
    let m = &Map::shift(HEAD.0, HEAD.1).then(*m);
    let (leaf, dark, pale): (Rgb, Rgb, Rgb) = ([70, 126, 56], [24, 58, 38], [168, 200, 112]);
    let stem = [(0.0, 12.0), (-1.5, 46.0), (0.5, 78.0), (3.5, 124.0)];
    for (at, way, long) in [((-1.0, 56.0), -1.0f32, 30.0f32), ((0.8, 84.0), 1.0, 34.0)] {
        let l = |u: f32, v: f32| (at.0 + way * (u * 0.92 - v * 0.38) * long, at.1 - (u * 0.42 + v) * long - 5.0 * (u * PI).sin());
        let side = |k: f32| Path::of((0..=14).map(|i| i as f32 / 14.0).map(|u| l(u, ((u.powf(0.8) * PI).sin().max(0.0)).powf(0.8) * 0.25 * k)).chain([l(0.66, 0.0), l(0.33, 0.0)]).collect());
        let (a, b) = (m.at(l(0.0, 0.0)), m.at(l(1.0, 0.0)));
        s.fill(&side(1.0), m, Paint::Along(a, b, &[(0.0, dark), (0.4, leaf), (1.0, pale)]));
        s.fill(&side(-1.0), m, Paint::Along(a, b, &[(0.0, [16, 40, 30]), (0.6, dark), (1.0, leaf)]));
        s.fill(&Path::ribbon(&[l(0.0, 0.0), l(0.33, 0.0), l(0.66, 0.0), l(0.97, 0.0)], |k| 1.6 - k), m, pale);
    }
    s.fill(&Path::ribbon(&stem, |_| 5.0), m, dark);
    s.fill(&Path::ribbon(&stem.map(|(x, y)| (x - 0.7, y)), |_| 2.8), m, leaf);
    s.fill(&Path::ribbon(&stem.map(|(x, y)| (x - 1.4, y)), |_| 1.0), m, pale);
    for (y, way) in [(40.0, 1.0f32), (68.0, -1.0), (102.0, -1.0)] {
        s.fill(&Path::of(vec![(way * 1.6, y - 3.5), (way * 6.4, y - 2.0), (way * 1.6, y + 3.0)]), m, leaf);
    }
    for (x, y) in [(-19.0, 25.0), (18.0, 26.0), (-7.0, 32.0), (9.0, 31.0)] {
        s.fill(&Path::ribbon(&[(x * 0.12, 14.0), (x * 0.62, 17.0 + (y - 17.0) * 0.45), (x, y)], |k| 6.4 * (1.0 - k) + 0.6), m, Paint::Along(m.at((0.0, 14.0)), m.at((x, y)), &[(0.0, dark), (1.0, leaf)]));
    }
    s.fill(&Path::ellipse((0.0, 15.0), 6.4, 5.0), m, dark);
}

/// Something that's thrown: `box_of` its own plane it is, and each color as much as there is of it, so that a few of it can be added up.
struct Thing {
    w: usize,
    h: usize,
    box_of: [f32; 4],
    px: Vec<[u8; 4]>,
}

/// What there is to throw, as it's made; and what the shutter's seen along a row of the picture, added up.
type Things = [Option<Thing>; 3];
type Sums = Vec<[u16; 4]>;

/// The most moments it's seen at while the shutter's open, and how long that is.
const MOMENTS: usize = 8;
const SHUTTER: f32 = 0.0095;

impl Thing {
    fn new(sheet: &Sheet, box_of: [f32; 4]) -> Thing {
        let px = sheet.px.iter().map(|p| std::array::from_fn(|i| if i == 3 { p[3] } else { (u32::from(p[i]) * u32::from(p[3]) / 255) as u8 })).collect();
        Thing { w: sheet.w, h: sheet.h, box_of, px }
    }

    /// It, put by what `at` says at each moment, `t` the last of them, all of them one picture; in the light there is, `lit`.
    fn swept(&self, s: &mut Stage, sums: &mut Sums, t: f32, lit: [f32; 3], at: impl Fn(f32) -> Map) {
        let [x, y, w, h] = self.box_of;
        let k = s.k;
        let corners = [(x, y), (x + w, y), (x + w, y + h), (x, y + h)];
        let (from, to) = (at(t - SHUTTER), at(t));
        let far = corners.iter().map(|p| (from.at(*p), to.at(*p))).map(|(a, b)| (a.0 - b.0).hypot(a.1 - b.1) * k).fold(0.0, f32::max);
        if !far.is_finite() {
            return;
        }
        // Never fewer than four, each a part of a pixel from the last: that's what keeps its edges smooth when it's still.
        let n = ((far / 1.7) as usize).clamp(4, MOMENTS);
        let (mut top, mut low) = (f32::MAX, f32::MIN);
        let (mut left, mut right) = (f32::MAX, f32::MIN);
        let mut back = [Map::ID; MOMENTS];
        for (i, back) in back.iter_mut().enumerate().take(n) {
            let nudge = [(-0.25, 0.08), (0.08, 0.25), (0.25, -0.08), (-0.08, -0.25)][i & 3];
            let m = at(t - SHUTTER * i as f32 / n as f32).then(Map::scale(k, k)).then(Map::shift(nudge.0, nudge.1));
            for p in corners.map(|p| m.at(p)) {
                (left, right, top, low) = (left.min(p.0), right.max(p.0), top.min(p.1), low.max(p.1));
            }
            *back = m.inverse().then(Map::shift(-x, -y)).then(Map::scale(self.w as f32 / w, self.h as f32 / h));
        }
        let (x0, x1) = ((left.max(0.0) as usize).min(s.w), ((right.max(0.0) as usize) + 1).min(s.w));
        let (y0, y1) = ((top.max(0.0) as usize).min(s.h), ((low.max(0.0) as usize) + 1).min(s.h));
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let wide = s.w;
        // In parts of 65536: how much of what's added up is one of them, by how much light there is; and how much of it hides what's behind.
        let share = [2, 1, 0].map(|i| (lit[i].clamp(0.0, 1.4) * 65536.0 / n as f32) as u32);
        let hides = 65536 / (255 * n as u32);
        for row in y0..y1 {
            sums.clear();
            sums.resize(x1 - x0, [0; 4]);
            let v = row as f32 + 0.5;
            for Map([a, b, c, d, e, f]) in &back[..n] {
                let (u0, v0) = (a * (x0 as f32 + 0.5) + b * v + c, d * (x0 as f32 + 0.5) + e * v + f);
                // From where to where along the row it's in its picture at all.
                let (mut from, mut to) = (0.0f32, (x1 - x0) as f32);
                for (at, step, most) in [(u0, *a, self.w as f32), (v0, *d, self.h as f32)] {
                    if step.abs() < 1e-5 {
                        if at < 0.0 || at >= most {
                            to = 0.0;
                        }
                        continue;
                    }
                    let (p, q) = (-at / step, (most - at) / step);
                    (from, to) = (from.max(p.min(q)), to.min(p.max(q)));
                }
                if to <= from {
                    continue;
                }
                let (from, to) = (from.ceil() as usize, to.ceil() as usize);
                let fixed = |v: f32| (v * 65536.0) as i32;
                let (mut u, mut v, du, dv) = (fixed(u0 + a * from as f32), fixed(v0 + d * from as f32), fixed(*a), fixed(*d));
                for sum in sums.iter_mut().take(to).skip(from) {
                    let at = (v >> 16).max(0) as usize * self.w + (u >> 16).max(0) as usize;
                    if let Some(p) = self.px.get(at) {
                        *sum = std::array::from_fn(|i| sum[i] + u16::from(p[i]));
                    }
                    (u, v) = (u.wrapping_add(du), v.wrapping_add(dv));
                }
            }
            for (p, sum) in s.pixels_mut().as_chunks_mut::<4>().0[row * wide + x0..].iter_mut().zip(&*sums) {
                if sum[3] > 0 {
                    let left = 65536 - (u32::from(sum[3]) * hides).min(65536);
                    (0..3).for_each(|i| p[i] = ((u32::from(p[i]) * left + u32::from(sum[i]) * share[i]) >> 16).min(255) as u8);
                }
            }
        }
    }
}

// --- The show --------------------------------------------------------------------------------------------------------------------------------

pub(in super::super) struct Between {
    pleats: usize,
    weave: Weave,
    velvet: Vec<Ramp>,
    gold: Ramp,
    nap: Vec<[f32; 256]>,
    waves: [f32; 256],
    strays: Vec<[[f32; ROWS]; EDGES]>,
    /// Each pleat as it is in this picture, and what hangs off it.
    shades: Vec<Pleat>,
    hems: Vec<[Cord; WAYS]>,
    /// The curtain, for the silence it was last worked out for.
    cloth: Option<(u32, Cloth)>,
    kept: Option<Kept>,
    /// The roses, seen from the side and from in front, and what isn't one; and which color they are.
    things: Things,
    dye: usize,
    /// What's printed on the card, and for which silence.
    said: Option<(u32, [Line; 2])>,
    sums: Sums,
    /// The light along a row of the picture, from each of three ways: above it, below it, and on it.
    rows: [Vec<f32>; 9],
}

pub(in super::super) fn new(small: bool) -> Between {
    let weave = Weave::new();
    let (w, h) = if small { (64, 48) } else { (640, 480) };
    Between {
        pleats: if small { 6 } else { EDGES - 1 },
        kept: Some(Kept::new(w, h, &weave)),
        weave,
        velvet: (0..STEPS).map(|i| i as f32 / (STEPS - 1) as f32).map(|k| ramp(|l| mix(along(VELVET, l), along(WARM, l), k))).collect(),
        gold: ramp(|l| along(GOLD, l)),
        nap: nap(),
        waves: std::array::from_fn(|i| (i as f32 / 256.0 * TAU).sin()),
        strays: strays(),
        shades: Vec::new(),
        hems: Vec::new(),
        cloth: None,
        things: Things::default(),
        dye: 0,
        said: None,
        sums: Vec::new(),
        rows: Default::default(),
    }
}

impl Show for Between {
    fn can(&self, news: &News) -> bool {
        news.silence.is_some_and(|s| (LEAST..=MOST).contains(&s))
    }

    fn span(&self, news: &News) -> Span {
        let at = times(news);
        Span { before: 0.0, after: at.gone, covers: (0.0, at.leaves) }
    }

    fn draw(&mut self, s: &mut Stage, _: &mut Camera, now: f32, news: &News) {
        let now = if now.is_finite() { now.max(0.0) } else { 0.0 };
        let at = times(news);
        if now >= at.gone {
            return;
        }
        let key = at.shuts.to_bits();
        if self.cloth.as_ref().is_none_or(|(k, _)| *k != key) {
            self.cloth = Some((key, Cloth::new(self.pleats, &at)));
        } else {
            self.ready(s, &at, news.seed);
        }
        if now > at.shuts - 0.1 {
            // It's all wanted by then.
            (0..self.things.len() + 1).for_each(|_| self.ready(s, &at, news.seed));
        }
        if self.kept.as_ref().is_none_or(|k| (k.w, k.h) != (s.w, s.h)) {
            self.kept = Some(Kept::new(s.w, s.h, &self.weave));
        }
        let (Some((_, cloth)), Some(kept)) = (self.cloth.take(), self.kept.take()) else { return };
        self.picture(s, now, &at, news, &cloth, &kept);
        (self.cloth, self.kept) = (Some((key, cloth)), Some(kept));
    }
}

impl Between {
    /// Makes the next of what's wanted later that isn't there yet, if there is one: one a picture, while the curtain opens, and not all of it at
    /// once in the first.
    fn ready(&mut self, s: &Stage, at: &Times, seed: u32) {
        let (key, small, house) = (at.shuts.to_bits(), s.small(), House::new(seed, s.small()));
        if !small && self.said.as_ref().is_none_or(|(k, _)| *k != key) {
            self.said = Some((key, Between::said(at)));
            return;
        }
        if self.dye != house.dye() {
            (self.things, self.dye) = (Things::default(), house.dye());
        }
        let fine = s.k.clamp(0.5, 2.0) * 1.4;
        let stem = [-ROSE.0 / 2.0, -ROSE.1 * 0.46, ROSE.0, ROSE.1];
        // Nobody's brought a cabbage, most times.
        let wanted = if House::critic(seed) { 3 } else { 2 };
        if let Some(i) = self.things.iter().take(wanted).position(Option::is_none) {
            self.things[i] = Some(if i == 2 { Thing::new(&cabbage(fine), [-CABBAGE / 2.0, -CABBAGE / 2.0, CABBAGE, CABBAGE]) } else { Thing::new(&rose(fine, i, self.dye), stem) });
        }
    }

    fn picture(&mut self, s: &mut Stage, now: f32, at: &Times, news: &News, cloth: &Cloth, kept: &Kept) {
        let hung = &cloth.at(now);
        let leaving = span(now, at.leaves, LEAVES);
        let near = Near(1.0 + 1.5 * leaving.powf(2.5));
        let map = near.map();
        let edge = (hung[0][0].at + hung[1][0].at) / 2.0;
        // The footlights go down as it opens, and up again for the bow.
        let foot = lerp(lerp(1.0, 0.34, smooth(span(now, 0.08, 0.6))), 1.0, smooth(span(now, at.shuts + 0.10, 0.55)));
        let lamps = Lamps { foot, spot: Between::spot(now, at, news.seed), spill: if now < at.leaves { lerp(1.7, 2.7, smooth(edge / 180.0)) } else { 0.7 } * smooth(edge / 40.0), edge };
        if now < at.leaves {
            // All that can be seen of it: between the two halves, and under them.
            let wide = |i: usize| (hung[i][0].at + hung[i][0].swing.max(0.0) * 1.1 + hung[i][0].belly.max(0.0) + 24.0).max(0.0);
            let (w, k) = (s.w, s.k);
            let gap = (((MIDDLE - wide(0)) * k).max(0.0) as usize).min(w)..(((MIDDLE + wide(1)) * k) as usize).min(w);
            for (y, (row, from)) in s.pixels_mut().as_chunks_mut::<4>().0.chunks_exact_mut(w).zip(kept.boards.chunks_exact(w)).enumerate() {
                let part = if (y as f32) < (HEM - 4.0) * k { gap.clone() } else { 0..w };
                row[part.clone()].copy_from_slice(&from[part]);
            }
            // The hem's still apart for a while after the rail's shut.
            let parted = hung.iter().map(|h| h[0].at + h[0].swing.max(0.0)).fold(0.0, f32::max);
            if parted > 1.0 {
                Between::beam(s, now, at, news, parted + 6.0 + 34.0 * smooth(edge / 40.0));
            }
        }
        if (0.5..160.0).contains(&edge) && now < at.leaves {
            Between::burst(s, hung, edge, now, news.seed);
        }
        if leaving <= 0.0 {
            let k = (smooth((foot - 0.2) / 0.8) * 256.0) as u16;
            let (w, unit) = (s.w, s.k);
            let from = (APRON * unit) as usize;
            for (y, (row, own)) in s.pixels_mut().chunks_exact_mut(w * 4).skip(from).zip(kept.apron.px.chunks_exact(w)).enumerate() {
                let k = (f32::from(k) * smooth((y as f32 + 0.5) / unit / 13.0)) as u16;
                for (p, c) in row.iter_mut().zip(own.as_flattened()) {
                    *p = ((u16::from(*p) * (256 - k) + u16::from(*c) * k) >> 8) as u8;
                }
            }
        } else {
            s.sheet(&kept.apron, [0.0, APRON, 640.0, TALL - APRON], &map, How::Over, 1.0);
        }
        let hidden = if leaving <= 0.0 { Hanging::at(now, at, news.seed).map(|c| c.hides()) } else { None };
        self.curtain(s, hung, &lamps, near, hidden);
        if now < at.leaves {
            Between::shine(s);
            if edge > 1.0 {
                // And falls on the boards in front.
                let e = edge * 1.02;
                let path = Path::of(vec![(MIDDLE - e, 420.0), (MIDDLE + e, 420.0), (MIDDLE + e * 1.3 + 14.0, 486.0), (MIDDLE - e * 1.3 - 14.0, 486.0)]);
                s.fill(&path, &Map::ID, Paint::Along((0.0, 420.0), (0.0, 484.0), &[(0.0, [0; 3]), (0.3, [140, 86, 43]), (1.0, [16, 8, 3])]).how(How::Add).much(0.62 - 0.3 * smooth(edge / 200.0)));
            }
        }
        Between::over(s, now, at, news, (kept, &self.things, self.said.as_ref().map(|s| &s.1), &mut self.sums), hung, &lamps, near, leaving);
        s.develop();
        if leaving < 0.6 {
            s.corners(0.42 * (1.0 - smooth(leaving / 0.6)));
        }
    }

    /// The light behind the curtain as it comes out through the gap, all at once: it fans out to either side over the cloth.
    fn burst(s: &mut Stage, hung: &Halves, edge: f32, now: f32, seed: u32) {
        let much = smooth(edge / 16.0) * (1.0 - smooth((edge - 34.0) / 126.0));
        let side = |i: usize, down: f32| MIDDLE + (hung[i][0].at + hung[i][0].swing * down) * [-1.0, 1.0][i];
        let (left, right) = (side(0, 0.2), side(1, 0.2));
        // It begins where the valance ends.
        let gap = Path::of((0..=8).map(|i| lerp(left, right, i as f32 / 8.0)).map(|x| (x, swag(x, lower(s.small())).0 + 22.0)).chain([(side(1, 1.0), 428.0), (side(0, 1.0), 428.0)]).collect());
        for i in 0..18u32 {
            let c = |k: u32| chance(seed.wrapping_add(i * 13), 700 + k);
            // As many to one side as to the other, each in a part of the fan of its own.
            let way = if i % 2 == 0 { 0.0 } else { PI };
            let a = way + 2.0 * (((i / 2) as f32 + c(0)) / 9.0 - 0.5) + 0.04 * wiggle(700 + i, now, 2.0);
            let thin = 0.016 + 0.042 * c(1) * c(1) + if s.small() { 0.03 } else { 0.0 };
            let from = (MIDDLE, 262.0 + 100.0 * a.sin());
            let long = (170.0 + 230.0 * c(3)) * (0.4 + 0.6 * much);
            for (part, k) in [(1.0, 0.06), (0.70, 0.09), (0.42, 0.15), (0.20, 0.20)] {
                let end = |t: f32| (from.0 + (a + t).cos() * (long * part + edge), from.1 + (a + t).sin() * (long * part + edge));
                s.glow.fill(&Path::of(vec![from, end(-thin), end(thin)]), &Map::ID, light([255, 196, 120], k * 1.9 * much * (0.5 + 0.8 * c(2))));
            }
        }
        s.glow.blur(4.0);
        s.glow.block(&gap, &Map::ID, 0.35);
        // Little of it gets as far forward as the valance.
        s.glow.block(&Path::of((0..=32).map(|i| i as f32 * 20.0).map(|x| (x, swag(x, lower(s.small())).0 + 16.0)).chain([(640.0, 0.0), (0.0, 0.0)]).collect()), &Map::ID, 0.3);
        s.glow.fill(&gap, &Map::ID, light([255, 214, 150], 0.20 * much));
        s.glow.blur(3.0);
    }

    /// Where the light from the back of the house is, how big it is and how bright. After the bow it's looking for the card.
    fn spot(now: f32, at: &Times, seed: u32) -> (P, f32, f32) {
        if now < at.shuts {
            return ((MIDDLE, 226.0), 192.0, 1.0 - smooth(span(now, 0.04, 0.42)));
        }
        let t = now - at.shut - 0.10;
        let from = if chance(seed, 61) < 0.5 { -1.0 } else { 1.0 };
        let left = (-t.max(0.0) * 5.2).exp() * (t.max(0.0) * 6.6).cos();
        let by_hand = (wiggle(5, now, 1.7) * 3.0, wiggle(6, now, 1.4) * 2.4);
        ((MIDDLE + from * 470.0 * left + by_hand.0, 226.0 + 120.0 * left + by_hand.1), 196.0, smooth(span(t, 0.0, 0.1)) * (1.0 - smooth(span(now, at.leaves - 0.05, 0.4))))
    }

    /// The lamp's light on its way down, and what's floating in it.
    fn beam(s: &mut Stage, now: f32, at: &Times, news: &News, edge: f32) {
        let (w, k) = (s.w, s.k);
        let half = |y: f32| lerp(17.0, ACROSS, (y + 70.0) / (POOL.1 + 70.0));
        let tile = clouds();
        // The haze goes by, a part of a point at a time.
        let (drift, between) = ((now * 5.0) as usize & 255, (now * 5.0).fract());
        let small = s.small();
        // How bright it is from one side of it to the other, and what color: nearly white in its middle, amber where it's thin. The lamp's own
        // streaks go all the way down it.
        let across: [[u32; 3]; 320] = std::array::from_fn(|i| {
            let far = (i as f32 - 159.5) / 128.0;
            let thick = smooth((1.16 - far.abs()) / 0.36) * (0.46 + 0.54 * (1.0 - far * far).max(0.0));
            let streak = 0.66 + 0.68 * fog(i as f32 * 2.0, now * 2.2);
            let c = mix([255, 128, 44], [255, 204, 122], smooth(thick));
            [2, 1, 0].map(|n| (f32::from(c[n]) * thick * streak) as u32)
        });
        for (row, line) in s.pixels_mut().as_chunks_mut::<4>().0.chunks_exact_mut(w).enumerate() {
            let y = (row as f32 + 0.5) / k;
            let deep = (y - POOL.1) / DEEP;
            if y < 60.0 {
                continue;
            }
            if deep >= 1.0 {
                break;
            }
            // Below the pool's middle it's as wide as the pool still is there.
            let hw = if deep > 0.0 { ACROSS * (1.0 - deep * deep).sqrt() } else { half(y) };
            let reach = (hw * 1.14).min(edge);
            let (a, b) = ((((MIDDLE - reach) * k).max(0.0)) as usize, (((MIDDLE + reach) * k) as usize).min(w));
            let bright = lerp(1.35, 0.30, ((y - 60.0) / (POOL.1 - 60.0)).min(1.0).powf(0.55)) * (1.0 - deep.max(0.0)) * 256.0;
            let (one, two): (&[f32], &[f32]) = (&tile[(y as usize & 255) * 256..][..256], &tile[((y as usize / 2) & 255) * 256..][..256]);
            let unit = if small { 1.0 / k } else { 2.0 / k };
            let step = unit / hw * 128.0;
            let mut d = ((a as f32 + 0.5) / k - MIDDLE) / hw * 128.0 + 160.0;
            let mut u = a as f32 * unit;
            // Two at a time: there's nothing in it that fine.
            for beside in line[a.min(b)..b].chunks_mut(if small { 1 } else { 2 }) {
                let ux = u as usize;
                let haze = if small { 0.75 } else { 0.42 + 0.42 * lerp(one[(ux + drift) & 255], one[(ux + drift + 1) & 255], between) + 0.34 * lerp(two[(ux * 2 + 346 - drift) & 255], two[(ux * 2 + 345 - drift) & 255], between) };
                let l = (bright * haze).min(256.0) as u32;
                let c = across[(d as usize).min(319)];
                let add = |v: u8, c: u32| (u32::from(v) + (((255 - u32::from(v)) * c * l) >> 16)) as u8;
                beside.iter_mut().for_each(|p| *p = [add(p[0], c[0]), add(p[1], c[1]), add(p[2], c[2]), 255]);
                (d, u) = (d + step, u + unit);
            }
        }
        // No more of it gets past the cloth than there's room for.
        let open = smooth(edge / 90.0);
        s.glow.spot(POOL, 150.0, light([255, 196, 120], 0.30 * open));
        s.glow.spot((MIDDLE, 96.0), 74.0, light([255, 206, 130], 0.55 * open));
        // Dust: whatever's in the beam shows, and what's near its middle shows most. The curtain's draft carries it along.
        let draft = 26.0 * out(span(now, 0.1, 1.6));
        let n = if small { 14 } else { 260 };
        for i in 0..n {
            let c = |k: u32| chance(news.seed.wrapping_add(i * 31), 200 + k);
            let y = (c(1) * 460.0 + now * (5.0 + 9.0 * c(2)) + 10.0 * (now * (0.6 + c(3)) + c(4) * TAU).sin()).rem_euclid(430.0) - 20.0;
            let hw = half(y);
            let u = c(5) * 2.4 - 1.2;
            let x = MIDDLE + u * hw + 9.0 * (now * (0.4 + 0.8 * c(6)) + c(7) * TAU).sin() + draft * (c(8) - 0.5);
            let d = (x - MIDDLE).abs() / hw;
            if (x - MIDDLE).abs() > edge || y > POOL.1 {
                continue;
            }
            // A few are near, and out of focus. The rest are no more than points, and each turns over as it goes and glints when it's flat to you.
            let near = !small && i % 37 == 0;
            let turn = 0.5 + 0.5 * (now * (1.2 + 2.6 * c(9)) + c(10) * TAU).sin();
            let bright = smooth((1.06 - d) / 0.3) * (0.18 + 0.82 * turn.powi(4)) * (0.35 + 0.65 * c(11).powi(2));
            speck(s, (x, y), if near { 6.0 + 5.0 * c(12) } else { 1.1 + 1.0 * c(12) * c(12) }, if near { 0.22 * smooth((1.0 - d) / 0.4) } else { bright });
        }
        // And one that has the stage to itself. It comes down as the silence ends.
        let k = span(now, 0.25, at.shuts - 0.25);
        let sway = (1.0 - k) * (k * (2.0 + at.shuts * 1.1) * PI).sin();
        let one = (MIDDLE + 62.0 * sway, lerp(150.0, POOL.1 + 2.0, k * (0.75 + 0.25 * k)) - 10.0 * sway.abs());
        let shine = 0.5 + 0.5 * (now * 7.0).sin();
        speck(s, one, if small { 5.0 } else { 3.4 + shine }, 1.0);
        if !small {
            s.glint(one, 8.0 + 9.0 * shine, 4, 0.3 * now, light([255, 240, 206], 0.6 + 0.4 * shine));
            s.glow.spot(one, 30.0, light([255, 206, 130], 0.3));
        }
    }

    /// The curtain, both halves of it, from the valance down to the ends of its fringe. What's `hidden` by something else needn't be there.
    fn curtain(&mut self, s: &mut Stage, hung: &Halves, lamps: &Lamps, near: Near, hidden: Option<[f32; 4]>) {
        const NODE: f32 = 11.0;
        let (w, h, k) = (s.w, s.h, s.k);
        let (kk, ox, oy) = (k * near.0, TOWARDS.0 * (1.0 - near.0) * k, TOWARDS.1 * (1.0 - near.0) * k);
        let n = self.pleats;
        self.rows.iter_mut().for_each(|r| r.resize(w, 0.0));
        let small = s.small();
        // A sine, from a table: so many turns of it.
        let waves = self.waves;
        let wave = |turns: f32| waves[(turns * 256.0) as i32 as usize & 255];
        let mut node = i32::MIN;
        // What each pleat's shaded by goes by how wide it is halfway down.
        let pushed: [[f32; EDGES]; 2] = std::array::from_fn(|i| std::array::from_fn(|j| if j == 0 || j > n { 0.0 } else { (hung[i][j].at + hung[i][j].swing * 0.6 - hung[i][j - 1].at - hung[i][j - 1].swing * 0.6) * n as f32 / 11.0 }));
        let fast: [[f32; EDGES]; 2] = std::array::from_fn(|i| std::array::from_fn(|j| (hung[i][j].fast + hung[i][j].swung * 0.6).abs() / 60.0));
        self.shades.clear();
        for i in 0..2 {
            // No sharper than a pixel is, nor than the shutter leaves it.
            self.shades.extend((0..=n).map(|j| self.weave.of((i * 5 + j * 7 + j / 3) % KINDS, pushed[i][j], fast[i][j].max(1.0 / kk) / (pushed[i][j] * 11.0 / n.max(1) as f32).max(3.0))));
        }
        self.hems.clear();
        for i in 0..2 {
            for j in 0..=n {
                let table = &self.shades[i * (n + 1) + j];
                let full = (pushed[i][j] * 11.0 / n.max(1) as f32 / 26.0).clamp(0.0, 1.0);
                self.hems.push(std::array::from_fn(|w| {
                    let cloth = (j as f32 + w as f32 / WAYS as f32) * 8.0;
                    let (cord, f) = (cloth.floor(), cloth.fract());
                    let round = if small { 0.8 } else { lerp(0.62, 0.12 + 0.88 * wave(f * 0.5), full) };
                    Cord { low: 6.0 * table[w][3], twist: cloth * 0.5, long: FRINGE - 4.0 * chance(cord as u32 + 100 * i as u32, 71), round, begins: f * 4.0 / TAU }
                }));
            }
        }
        let bottom = HEM + 6.0 + BRAID + FRINGE;
        let (first, last) = ((((if near.0 > 1.0 { 52.0 } else { 62.0 } * kk + oy).max(0.0)) as usize).min(h), ((((bottom + 14.0) * kk + oy).max(0.0)) as usize).min(h));
        let px = s.pixels_mut().as_chunks_mut::<4>().0;
        // Two rows are the same but for its gold: a fold leans less than a third of a pixel from one to the next.
        let first = if small { first } else { first & !1 };
        for row in first..last {
            let y = (row as f32 + 0.5 - oy) / kk;
            let again = !small && row & 1 == 1 && y < HEM - 2.0;
            let at = (y / NODE).floor() as i32;
            if at != node {
                self.lights(lamps, at as f32 * NODE, NODE, (w, kk, ox), node + 1 == at);
                node = at;
            }
            let ramp = &self.velvet[((y / HEM).clamp(0.0, 1.0).powi(2) * (STEPS - 1) as f32 * lamps.foot.min(1.0) + 0.5) as usize % STEPS];
            let down = ((y - RAIL) / (HEM - RAIL)).clamp(0.0, 1.09);
            let (lean, belly) = (down.powf(1.25), (down.min(1.0) * PI).sin());
            let r = (down.min(1.0) * (ROWS - 1) as f32).min((ROWS - 1) as f32 - 1e-3);
            let (ri, rf) = (r as usize, r.fract());
            // The fringe comes after the hem, as the hem does after the rail.
            let trail = ((y - HEM - BRAID) / FRINGE).max(0.0) * 0.016;
            let (above, line) = px.split_at_mut(row * w);
            let (above, line) = (&above[(row.max(1) - 1) * w..], &mut line[..w]);
            let nap = &self.nap[(y * 0.5) as usize & 255];
            let behind = hidden.filter(|b| y > b[1] && y < b[3]).map_or((w, 0), |b| ((b[0].max(0.0) * k) as usize, (b[2].max(0.0) * k) as usize));
            let edges: [[f32; EDGES]; 2] = std::array::from_fn(|i| {
                let mut edge = [0.0f32; EDGES];
                for j in 0..=n {
                    let e = &hung[i][j];
                    let stray = lerp(self.strays[i][j][ri], self.strays[i][j][ri + 1], rf) * if j == 0 { 0.5 } else { (pushed[i][j] / 26.0).clamp(0.25, 1.0) };
                    let q = e.at + e.swing * lean + e.belly * belly + stray - e.swung * trail;
                    edge[j] = if j == 0 { (q - 2.6).max(-3.0) } else { q.max(edge[j - 1] + 3.0) };
                }
                edge[n] = edge[n].max(350.0);
                edge
            });
            let f = y / NODE - at as f32;
            let [top, low, on] = self.rows.each_mut_three();
            for i in [1, 0] {
                let way = if i == 0 { -1.0 } else { 1.0 };
                let edge = &edges[i];
                // The light there is where this half is, along this row.
                let its = {
                    let lead = ((MIDDLE + way * edge[0]) * kk + ox - way * (2.0 + fast[i][1] * kk)).clamp(0.0, w as f32) as usize;
                    let all = if i == 0 { 0..(lead + 1).min(w) } else { lead..w };
                    if again {
                        let beside = ((MIDDLE + way * edge[1]) * kk + ox + 0.5).clamp(all.start as f32, all.end as f32) as usize;
                        let (same, own) = if i == 0 { (0..beside, beside..all.end) } else { (beside..w, all.start..beside) };
                        line[same.clone()].copy_from_slice(&above[same]);
                        own
                    } else {
                        all
                    }
                };
                for ((on, top), low) in on.iter_mut().zip(&*top).zip(&*low) {
                    for ((o, a), b) in on[its.clone()].iter_mut().zip(&top[its.clone()]).zip(&low[its.clone()]) {
                        *o = a + (b - a) * f;
                    }
                }
                let hem = y > HEM - 1.0;
                for j in 1..=if again { 1 } else { n } {
                    let (a, b) = (MIDDLE + way * edge[j - 1], MIDDLE + way * edge[j]);
                    // Left to right, whichever half it is.
                    let (a, b) = if way > 0.0 { (a, b) } else { (b, a) };
                    let (xa, xb) = (a * kk + ox, b * kk + ox);
                    let wide = (xb - xa).max(1.0);
                    let (table, hangs) = (&self.shades[i * (n + 1) + j], &self.hems[i * (n + 1) + j]);
                    // Which threads of the pile it's of: as many to a pleat, however it's pushed.
                    let thread = j * 41 + i * 97;
                    let step = WAYS as f32 / wide;
                    let lead = j == 1;
                    // Its very edge is as soft as it's quick.
                    let soft = if lead { (fast[i][1] * kk).max(1.0) } else { 1.0 };
                    let (from, to) = if lead && way > 0.0 { (xa - soft * 0.5, xb) } else if lead { (xa, xb + soft * 0.5) } else { (xa, xb) };
                    let from = ((from + if lead && way > 0.0 { 0.0 } else { 0.5 }).max(0.0) as usize).min(w);
                    let to = ((to + if lead && way < 0.0 { 1.0 } else { 0.5 }).max(0.0) as usize).min(w);
                    if from >= to || from >= behind.0 && to <= behind.1 {
                        continue;
                    }
                    // Nearly all of the picture's this: a look in the pleat, the three lights, and a look at the velvet. All but where there's
                    // gold thread to it.
                    let gold = if !lead { 0.0 } else { (if small { 12.0 } else { 11.0 }) * kk + soft };
                    let (plain, from, to) = if hem {
                        (from..from, from, to)
                    } else if way > 0.0 {
                        let cut = if lead { ((xa + gold) as usize + 1).clamp(from, to) } else { from };
                        (cut..to, from, cut)
                    } else {
                        let cut = if lead { ((xb - gold).max(0.0) as usize).clamp(from, to) } else { to };
                        (from..cut, cut, to)
                    };
                    let (mut q, dq) = (((plain.start as f32 + 0.5 - xa).max(0.0) * step * 65536.0) as u32, (step * 65536.0) as u32);
                    let lights = on[0][plain.clone()].iter().zip(&on[1][plain.clone()]).zip(&on[2][plain.clone()]);
                    for (p, ((a, b), c)) in line[plain].iter_mut().zip(lights) {
                        let t = &table[(q >> 16) as usize & (WAYS - 1)];
                        *p = shade(ramp, (t[0] * a + t[1] * b + t[2] * c) * nap[(thread + (q >> 18) as usize) & 255]);
                        q = q.wrapping_add(dq);
                    }
                    let mut p = (from as f32 + 0.5 - xa) * step;
                    let lit = |x: usize, t: &[f32; 4]| t[0] * on[0][x] + t[1] * on[1][x] + t[2] * on[2][x];
                    for (x, px) in line.iter_mut().enumerate().take(to).skip(from) {
                        let way_across = p.clamp(0.0, (WAYS - 1) as f32);
                        let t = &table[way_across as usize];
                        p += step;
                        let l = lit(x, t);
                        // How far in from its own edge, and how far below its hem, which is lower where a pleat comes forward.
                        let inside = if !lead { 99.0 } else if way > 0.0 { x as f32 + 0.5 - xa } else { xb - x as f32 - 0.5 };
                        let cover = if lead { (inside / soft + 0.5).clamp(0.0, 1.0) } else { 1.0 };
                        let inside = inside / kk;
                        let cord = &hangs[way_across as usize];
                        let below = y - HEM - cord.low;
                        let (c, there) = if below < 0.0 {
                            if inside < 7.5 && !small || inside < 11.0 && small {
                                let twist = if small { 0.7 } else { 0.5 + 0.5 * wave((y * 0.85 + inside * 0.8 * if inside > 3.7 { 1.0 } else { -1.0 }) / TAU) };
                                (shade(&self.gold, (l + 0.12) * (0.62 + 1.1 * twist) * if (inside - 3.7).abs() < 0.6 { 0.6 } else { 1.0 }), 1.0)
                            } else {
                                (shade(ramp, l * nap[(thread + way_across as usize / 4) & 255] * if inside < 10.5 { 0.55 } else { 1.0 }), 1.0)
                            }
                        } else if below < BRAID {
                            let twist = if small { 0.7 } else { 0.5 + 0.5 * wave(cord.twist + below / TAU) };
                            (shade(&self.gold, (l * 1.25 + 0.05) * (0.5 + 0.95 * twist)), 1.0)
                        } else {
                            let d = below - BRAID;
                            if d > cord.long + 1.0 / kk {
                                // Its shadow on the boards.
                                *px = px.map(|v| (f32::from(v) * (1.0 - 0.72 * (1.0 - (d - cord.long) / 14.0).max(0.0).powi(2) * cover)) as u8);
                                px[3] = 255;
                                continue;
                            }
                            (shade(&self.gold, (l * 1.3 + 0.07) * cord.round * (1.0 + 0.3 * wave(d * (1.5 / TAU) + cord.begins)) * (0.7 + d * (0.5 / FRINGE))), ((cord.long - d) * kk + 0.5).clamp(0.0, 1.0))
                        };
                        let cover = cover * there;
                        if cover >= 1.0 { *px = c } else { blend(px, c, cover) }
                    }
                }
            }
        }
    }

    /// The light along the two rows of places it's known at that what's drawn next is between: from `y` down. If it's `next` to where it was,
    /// the lower one's the upper one now.
    fn lights(&mut self, lamps: &Lamps, y: f32, node: f32, (w, kk, ox): (usize, f32, f32), next: bool) {
        let every = (node * kk).max(1.0);
        if next {
            (0..3).for_each(|c| self.rows.swap(c, c + 3));
        }
        for (part, y) in [(0, y), (3, y + node)].into_iter().skip(usize::from(next)) {
            let mut from = lamps.at(-ox / kk, y);
            let (mut i, mut x) = (0, 0);
            while x < w {
                let to = lamps.at(((i + 1) as f32 * every - ox) / kk, y);
                let end = (((i + 1) as f32 * every) as usize).clamp(x + 1, w);
                for c in 0..3 {
                    let step = (to[c] - from[c]) / every;
                    for (n, v) in self.rows[part + c][x..end].iter_mut().enumerate() {
                        *v = from[c] + step * n as f32;
                    }
                }
                (x, i, from) = (end, i + 1, to);
            }
        }
    }

    /// The boards in front are varnished: what stands on them is in them, a little.
    fn shine(s: &mut Stage) {
        let (w, h) = (s.w, s.h);
        let line = (431.0 * s.k) as usize;
        let (above, below) = s.pixels_mut().as_chunks_mut::<4>().0.split_at_mut((line * w).min(w * h));
        for (i, row) in below.chunks_exact_mut(w).enumerate() {
            let Some(from) = line.checked_sub(2 * i + 1).and_then(|r| above.get(r * w..(r + 1) * w)) else { break };
            let k = (52.0 * (1.0 - i as f32 / (h - line).max(1) as f32)) as u16;
            for (p, c) in row.iter_mut().zip(from) {
                *p = std::array::from_fn(|i| (u16::from(p[i]) + ((u16::from(c[i]) * k) >> 8)).min(255) as u8);
            }
        }
    }

    /// What's in front of the curtain: the valance, the roses, the card and the footlights.
    #[expect(clippy::too_many_arguments, reason = "all of it's one picture")]
    fn over(s: &mut Stage, now: f32, at: &Times, news: &News, (kept, things, said, sums): (&Kept, &Things, Option<&[Line; 2]>, &mut Sums), hung: &Halves, lamps: &Lamps, near: Near, leaving: f32) {
        let small = s.small();
        let map = near.map();
        let lower = lower(small);
        let up = Map::shift(0.0, -(130.0 + lower) * leaving.powf(1.6)).then(map);
        if leaving > 0.0 {
            s.sheet(&kept.valance, [0.0, 0.0, 640.0, VALANCE + lower], &up, How::Over, 1.0);
        } else {
            // It hangs still, and most of it's nothing but itself.
            let all = s.pixels_mut().as_chunks_mut::<4>().0;
            let from = &kept.valance.px;
            for (a, b) in kept.solid.iter().copied() {
                if let (Some(to), Some(from)) = (all.get_mut(a..b), from.get(a..b)) {
                    to.copy_from_slice(from);
                }
            }
            for i in kept.soft.iter().copied().filter(|i| *i < from.len()) {
                if let Some(p) = all.get_mut(i) {
                    blend(p, from[i], f32::from(from[i][3]) / 255.0);
                }
            }
        }
        for (i, x) in [196.0, 444.0].into_iter().enumerate() {
            let hang = hung[i][3].swing * 0.006 * if i == 0 { -1.0 } else { 1.0 };
            let at = Map::shift(-TASSEL.0 / 2.0, 0.0).then(Map::turn(hang)).then(Map::shift(x, 40.0 + lower)).then(up);
            s.sheet(&kept.tassel, [0.0, 0.0, TASSEL.0, TASSEL.1], &at, How::Over, 1.0);
        }
        if leaving < 0.5 {
            for i in 0..8 {
                s.glow.spot(map.at((40.0 + i as f32 * 80.0, 474.0)), 74.0, light([255, 164, 70], 0.42 * lamps.foot * (1.0 - 2.0 * leaving)));
            }
        }
        let bow = now - at.shut;
        // Gold thread catches the light as it goes by.
        for (x, y, when) in [(357.0, 51.0, 0.10), (357.0, 51.0, at.shut + 0.34), (196.0, 63.0 + lower, at.shut + 0.20), (444.0, 63.0 + lower, at.shut + 0.44)] {
            let k = hop(span(now, when - 0.10, 0.34));
            if k > 0.02 && !small {
                s.glint((x, y), 26.0 * k, 4, 0.18 + 0.5 * k, light([255, 236, 190], 0.9 * k));
            }
        }
        // The two halves meet, and what was in the cloth comes out of it.
        if (0.0..1.1).contains(&bow) && !small {
            for i in 0..46u32 {
                let c = |k: u32| chance(news.seed.wrapping_add(i * 23), 800 + k);
                let went = out(bow / 1.1);
                let at = (MIDDLE + (c(0) - 0.5) * (40.0 + 230.0 * c(1) * went), 416.0 - 330.0 * c(2) * c(2) - (18.0 + 40.0 * c(3)) * went + 26.0 * bow * bow);
                speck(s, at, 0.8 + 1.5 * c(4), 0.62 * (1.0 - bow / 1.1) * (0.4 + 0.6 * c(5)));
            }
        }
        let house = House::new(news.seed, small);
        if bow > 0.0 {
            house.lie(s, bow, (things, &mut *sums), lamps, &map);
        }
        s.sheet(&kept.shells, [0.0, TALL - SHELLS, 640.0, SHELLS], &map, How::Over, 1.0);
        if bow > 0.2 {
            Between::card(s, now, at, news.seed, lamps, said);
        }
        if bow > -0.8 {
            house.fly(s, bow, (things, sums), lamps, &map);
        }
    }

    /// The card, let down on two cords.
    fn card(s: &mut Stage, now: f32, at: &Times, seed: u32, lamps: &Lamps, said: Option<&[Line; 2]>) {
        const WIDE: f32 = Hanging::WIDE;
        const HIGH: f32 = Hanging::HIGH;
        let Some(Hanging { y, swing, turn, side }) = Hanging::at(now, at, seed) else { return };
        let eye = Eye::new([320.0, 240.0, -1000.0], [320.0, 240.0, 0.0], 0.0, 1000.0, (320.0, 240.0));
        let at_card = eye.card([MIDDLE - swing * (y + 260.0), y, -30.0], [0.0, turn, swing], 1.0);
        let small = s.small();
        let board = Path::rect(-WIDE / 2.0, -HIGH / 2.0, WIDE, HIGH);
        // Its shadow, on cloth that isn't flat; softer the further out. There's only what shows of it: under it, and to one side.
        let shade = Map::shift(side * -13.0, 17.0);
        for (grow, much) in [(9.0, 0.16), (5.0, 0.2), (1.0, 0.26)] {
            let (l, t, r, b) = (-WIDE / 2.0 - grow, -HIGH / 2.0 - grow + 2.0, WIDE / 2.0 + grow, HIGH / 2.0 + grow);
            let mut path = Path::rect(l + 4.0, HIGH / 2.0 - 30.0, r - l - 8.0, b - HIGH / 2.0 + 30.0);
            path.runs.push(if side > 0.0 { vec![(l, t), (l + 40.0, t), (l + 40.0, HIGH / 2.0 - 30.0), (l, HIGH / 2.0 - 30.0)] } else { vec![(r - 40.0, t), (r, t), (r, HIGH / 2.0 - 30.0), (r - 40.0, HIGH / 2.0 - 30.0)] });
            s.fill(&path.moved(&at_card), &shade, faint([16, 0, 6], much));
        }
        for x in [-WIDE * 0.43, WIDE * 0.43] {
            let hole = at_card.at((x, -HIGH / 2.0 - 2.0));
            let top = (MIDDLE + x, -20.0);
            s.fill(&Path::ribbon(&[(top.0 + 1.2, top.1), (hole.0 + 1.2, hole.1)], |_| 3.4), &Map::ID, [92, 48, 12]);
            s.fill(&Path::ribbon(&[top, hole], |_| 1.8), &Map::ID, [248, 206, 98]);
        }
        s.fill(&Path::rect(-WIDE / 2.0 - 1.0, HIGH / 2.0 - 4.0, WIDE + 2.0, 6.0).moved(&at_card), &Map::shift(0.8, 3.0), [120, 70, 26]);
        let edge = at_card.at((0.0, -HIGH / 2.0)).1;
        let mut gilt = Path::rect(-WIDE / 2.0 - 2.4, -HIGH / 2.0 - 2.4, WIDE + 4.8, HIGH + 4.8);
        gilt.runs.push(vec![(-WIDE / 2.0 + 1.0, -HIGH / 2.0 + 1.0), (-WIDE / 2.0 + 1.0, HIGH / 2.0 - 1.0), (WIDE / 2.0 - 1.0, HIGH / 2.0 - 1.0), (WIDE / 2.0 - 1.0, -HIGH / 2.0 + 1.0)]);
        s.fill(&gilt, &at_card, Paint::Along((MIDDLE - 190.0, edge), (MIDDLE + 190.0, edge + 120.0), &[(0.0, [150, 92, 26]), (0.22, [255, 232, 150]), (0.4, [196, 130, 34]), (0.62, [255, 222, 122]), (0.8, [160, 98, 26]), (1.0, [232, 180, 74])]));
        let ((sx, sy), r, bright) = lamps.spot;
        let (lightest, dim) = (mix(lit(CARD, -0.42), CARD, bright), mix([112, 70, 58], [196, 160, 130], lamps.foot));
        s.fill(&board, &at_card, Paint::Round((sx, sy), r * 1.12, &[(0.0, mix(lightest, [255, 255, 250], 0.4 * bright)), (0.80, lightest), (0.97, mix(lightest, dim, 0.7)), (1.0, dim)]));
        if small {
            s.fill(&rest(), &at_card.shown((0.0, 0.0), 2.3), PRINTED);
            return;
        }
        // Its border, a thick rule and a thin one.
        let mut frame = Path::default();
        for (inset, wide) in [(7.0, 2.6), (12.6, 1.0)] {
            let (w, h) = (WIDE / 2.0 - inset, HIGH / 2.0 - inset);
            frame.runs.extend(Path::rect(-w, -h, 2.0 * w, 2.0 * h).runs);
            frame.runs.push(vec![(-w + wide, -h + wide), (-w + wide, h - wide), (w - wide, h - wide), (w - wide, -h + wide)]);
        }
        s.fill(&frame, &at_card, [158, 30, 38]);
        // What it plays, in the only way it's written: a rest.
        s.fill(&rest(), &at_card.shown((0.0, -41.0), 0.62), [158, 30, 38]);
        for way in [-1.0, 1.0] {
            s.fill(&Path::ribbon(&[(way * 16.0, -41.0), (way * 60.0, -41.0), (way * 118.0, -41.0)], |k| 2.8 * (1.0 - k) + 0.7), &at_card, [158, 30, 38]);
        }
        for (Line { path, wide, size }, (y, cap)) in said.into_iter().flatten().zip([(-17.0, 27.0), (27.0, 17.5)]) {
            s.fill(path, &at_card.shown((-wide * size / 2.0, y + (cap - size) / 2.0), *size), PRINTED);
        }
    }

    /// What's printed on the card.
    fn said(at: &Times) -> [Line; 2] {
        let line = |text: &str, cap: f32, track: f32| {
            let (word, size) = look::fitted(&PRINT, text, cap, 10.0, Hanging::WIDE - 52.0, track);
            Line { path: word.path(), wide: word.wide, size }
        };
        let quiet = format!("{:.1}", at.shuts - OPENS);
        [line(t::BETWEEN_SONGS.t(), 27.0, 0.10), line(&t::BETWEEN_SONGS_UNDER.with(&[("n", &quiet)]), 17.5, 0.02)]
    }
}

/// What the house has to say about it: seven roses. Six come together; and there's one who's waited, to be sure, and who one time in four hasn't
/// brought a rose, and hasn't a good arm.
struct House {
    seed: u32,
    thrown: [Thrown; 7],
}

/// One of them: when it lands, where, and which way it lies.
#[derive(Clone, Copy)]
struct Thrown {
    who: u32,
    when: f32,
    at: P,
    turn: f32,
    which: usize,
}

/// How something in the air is: where, how far it's turned, how big it is, how much of its length is seen, and how much it's lying down.
struct Flown {
    at: P,
    turn: f32,
    size: f32,
    flat: f32,
    laid: f32,
}

impl Flown {
    /// Bigger on a set, or a rose is a twig there.
    fn map(&self, map: &Map, small: bool) -> Map {
        let size = self.size * if small { 1.45 } else { 1.0 };
        Map::scale(size, size * self.flat).then(Map::turn(self.turn)).then(Map::scale(1.0, self.laid)).then(Map::shift(self.at.0, self.at.1)).then(*map)
    }
}

impl House {
    /// How long one's in the air, and how big they are on the boards, and how much less tall for lying on them.
    const FLIES: f32 = 0.62;
    const SIZE: f32 = 0.76;
    const LAID: f32 = 0.76;
    const HEAVY: f32 = 0.72;
    /// When the cabbage gets to the card, after the curtain's shut, and how long it takes from there to the boards.
    const HITS: f32 = 1.04;
    const FALLS: f32 = 0.30;

    fn new(seed: u32, small: bool) -> House {
        // How far down the boards the first, and how much further the last of them can be: not so far on the channel's own picture, for what a
        // television doesn't show of that.
        let (first, more, last_of_all) = if small { (431.0, 19.0, 451.0) } else { (427.0, 15.0, 443.0) };
        let mut order: [usize; 7] = std::array::from_fn(|i| i);
        order.sort_by(|a, b| chance(seed, 300 + *a as u32).total_cmp(&chance(seed, 300 + *b as u32)));
        let side = Hanging::side(seed);
        let thrown = std::array::from_fn(|i| {
            let c = |k: u32| chance(seed.wrapping_add(i as u32 * 17), 320 + k);
            let last = i == 6;
            if last && House::critic(seed) {
                return Thrown { who: i as u32, when: House::HITS + House::FALLS, at: (MIDDLE + side * 188.0, 446.0), turn: side, which: 2 };
            }
            Thrown {
                who: i as u32,
                when: if last { 1.32 } else { 0.06 + 0.10 * i as f32 + 0.06 * c(0) },
                // They're thrown at where somebody would be standing, so most of them are there.
                at: ([128.0, 206.0, 262.0, 312.0, 364.0, 426.0, 520.0][order[i]] + 26.0 * (c(1) - 0.5), if last { last_of_all } else { first + more * c(2) }),
                turn: if c(3) < 0.5 { -1.0 } else { 1.0 } * (PI / 2.0 + 1.5 * (c(4) - 0.5)),
                which: usize::from(c(5) < 0.62),
            }
        });
        House { seed, thrown }
    }

    /// Whether there's a cabbage.
    fn critic(seed: u32) -> bool {
        chance(seed, 64) < 0.25
    }

    /// What light there is on one of them.
    fn lit(lamps: &Lamps, (x, y): P) -> [f32; 3] {
        let ((sx, sy), r, bright) = lamps.spot;
        let spot = bright * (1.0 - smooth(((x - sx).hypot(y - sy) - r * 0.9) / (r * 0.3)));
        let foot = lamps.foot * smooth((y - 120.0) / 320.0);
        [0.52 + 0.52 * foot + 0.36 * spot, 0.47 + 0.45 * foot + 0.40 * spot, 0.50 + 0.33 * foot + 0.42 * spot].map(|v| v.min(1.08))
    }

    /// Those that are down.
    fn lie(&self, s: &mut Stage, bow: f32, (things, sums): (&Things, &mut Sums), lamps: &Lamps, map: &Map) {
        let small = s.small();
        let mut far = self.thrown;
        far.sort_by(|a, b| a.at.1.total_cmp(&b.at.1));
        for Thrown { who, when, at: (x, y), turn, which } in far {
            let since = bow - when;
            if since < 0.0 {
                continue;
            }
            let lit = House::lit(lamps, (x, y));
            if which == 2 {
                // It's heavier, and it's round.
                let at = |since: f32| {
                    let up = 30.0 * hop(span(since, 0.0, 0.26)) + 10.0 * hop(span(since, 0.26, 0.17)) + 3.0 * hop(span(since, 0.43, 0.1));
                    let rolled = out(span(since, 0.0, 1.0));
                    (Flown { at: (x + turn * 62.0 * rolled, y - 10.0 - up), turn: turn * (0.4 + 2.4 * rolled), size: House::HEAVY, flat: 1.0, laid: 1.0 }, up)
                };
                let (now, up) = at(since);
                s.fill(&Path::ellipse((now.at.0, y + 15.0), 29.0, 6.4), map, faint([20, 4, 6], 0.6 * (1.0 - up / 44.0)));
                if let Some(it) = &things[2] {
                    it.swept(s, sums, since, lit, |t| at(t).0.map(map, small));
                }
                continue;
            }
            // Down, a bounce, and still.
            let at = |since: f32| {
                let up = 15.0 * hop(span(since, 0.0, 0.19)) + 4.0 * hop(span(since, 0.19, 0.12));
                (Flown { at: (x, y - up), turn: turn + 0.10 * rung(since, 5.0, 9.0) * turn.signum(), size: House::SIZE, flat: 1.0, laid: House::LAID }, up)
            };
            let (now, up) = at(since);
            if !small {
                // Its shadow: the stem's, and the head's.
                let on = Flown { at: (x - 2.0, y + 8.0), ..now }.map(map, small);
                let dark = faint([20, 4, 6], 0.55 * (1.0 - up / 24.0));
                s.fill(&Path::ribbon(&[(2.0, 82.0), (0.0, 40.0), (0.0, -10.0)], |_| 8.0).and(Path::ellipse((0.0, -38.0), 29.0, 27.0)), &on, dark);
            }
            if let Some(it) = &things[which.min(1)] {
                it.swept(s, sums, since, lit, |t| at(t.max(0.0)).0.map(map, small));
            }
            // A petal or two it does without.
            for p in 0..2u32 {
                let c = |k: u32| chance(self.seed.wrapping_add(who * 5 + p * 77), 360 + k);
                let k = span(since, 0.0, 0.5 + 0.5 * c(0));
                let at = (x + (c(1) - 0.5) * 130.0 * out(k), y + 8.0 - (20.0 + 26.0 * c(2)) * hop(k.powf(0.7)));
                let turn = c(3) * TAU + (1.0 - k) * 5.0;
                let color = along(ROSES[self.dye()], 0.55 + 0.4 * c(4));
                let color = std::array::from_fn(|i| (f32::from(color[i]) * lit[i]).min(255.0) as u8);
                s.fill(&Path::ellipse((0.0, 0.0), 5.6, 3.4 * (0.45 + 0.55 * (1.0 - k) * (since * 14.0).sin().abs())), &put(at.0, at.1, 1.0, turn).then(*map), Paint::Flat(color));
            }
        }
    }

    /// Those that are on their way: thrown from the front rows, so big and near, and dark until they're over the footlights.
    fn fly(&self, s: &mut Stage, bow: f32, (things, sums): (&Things, &mut Sums), lamps: &Lamps, map: &Map) {
        let small = s.small();
        for Thrown { who, when, at: (x, y), turn, which } in self.thrown {
            let c = |k: u32| chance(self.seed.wrapping_add(who * 17), 380 + k);
            // What's heavy is stopped by the card on its way, and drops.
            let lands = if which == 2 { when - House::FALLS } else { when };
            let flies = if which == 2 { 0.44 } else { House::FLIES };
            let since = bow - lands + flies;
            if since < 0.0 || bow >= when {
                continue;
            }
            let (to, from, high) = if which == 2 { ((MIDDLE + turn * 160.0, 266.0), MIDDLE - turn * 90.0, 26.0) } else { ((x, y), x + 260.0 * (c(0) - 0.5), 250.0 + 60.0 * c(1)) };
            let at = |since: f32| {
                let k = (since / flies).max(0.0);
                if k > 1.0 {
                    let q = (since - flies) / House::FALLS;
                    return Flown { at: (lerp(to.0, x, q), to.1 + (y - 10.0 - to.1) * (1.6 * q * q - 0.6 * q)), turn: turn * 0.4 * q, size: House::HEAVY * lerp(1.12, 1.0, q), flat: 1.0, laid: 1.0 };
                }
                let place = (lerp(from, to.0, k), lerp(600.0, to.1, k) - 4.0 * high * k * (1.0 - k));
                if which == 2 {
                    return Flown { at: place, turn: (k - 1.0) * turn * 7.0, size: House::HEAVY * lerp(3.4, 1.12, out(k)), flat: 1.0, laid: 1.0 };
                }
                Flown { at: place, turn: turn - (1.0 - k) * turn.signum() * (3.6 + 2.6 * c(2)), size: House::SIZE * lerp(2.5, 1.0, out(k)), flat: lerp(0.55 + 0.45 * (k * 5.0 + who as f32).cos().abs(), 1.0, off(k)), laid: lerp(1.0, House::LAID, off(k)) }
            };
            let k = span(since, 0.0, flies);
            let near = lerp(0.24, 1.0, smooth(k * 2.6));
            if let Some(it) = &things[which.min(2)] {
                it.swept(s, sums, since, House::lit(lamps, at(since).at).map(|v| v * near), |t| at(t).map(map, small));
            }
        }
        // What comes off a cabbage.
        let struck = bow - House::HITS;
        if House::critic(self.seed) && struck > 0.0 {
            let side = Hanging::side(self.seed);
            for i in 0..5u32 {
                let c = |k: u32| chance(self.seed.wrapping_add(i * 29), 400 + k);
                let floor = 436.0 + 18.0 * c(0);
                let (vx, vy) = (side * 60.0 + 260.0 * (c(1) - 0.5), -60.0 - 190.0 * c(2));
                // Each comes down as a leaf does, no quicker than the air lets it.
                let lands = 0.5 + 0.45 * c(3);
                let q = struck.min(lands);
                let y = lerp(266.0, floor, (q / lands).powf(1.7)) + vy * q * (1.0 - q / lands);
                let at = (MIDDLE + side * 160.0 + vx * q + 10.0 * (q * 11.0 + c(4) * TAU).sin(), y);
                let edge = 0.35 + 0.65 * (q * (9.0 + 5.0 * c(5)) + c(6)).cos().abs();
                let leaf = Path::of(vec![(-9.0, 0.0), (-5.0, -5.5), (1.0, -7.0), (8.0, -4.0), (10.0, 1.0), (5.0, 6.0), (-3.0, 6.5)]);
                let (dark, pale): (Rgb, Rgb) = ([84, 140, 62], [206, 230, 148]);
                let m = Map::scale(1.0, edge).then(put(at.0, at.1, 0.7 + 0.5 * c(7), c(8) * TAU + q * 5.0)).then(*map);
                s.fill(&leaf, &m, mix(dark, pale, c(9)));
            }
        }
    }

    fn dye(&self) -> usize {
        ((chance(self.seed, 60) * ROSES.len() as f32) as usize).min(ROSES.len() - 1)
    }
}

/// A line of what's printed on the card: its capitals 1 tall and their tops at 0, how wide it is, and the size it fits at.
struct Line {
    path: Path,
    wide: f32,
    size: f32,
}

/// How the card hangs: how far down, and which way it's swung and turned.
struct Hanging {
    y: f32,
    swing: f32,
    turn: f32,
    side: f32,
}

impl Hanging {
    const WIDE: f32 = 384.0;
    const HIGH: f32 = 146.0;

    /// Which side of it's the nearer as it comes down, and which one's hit: -1 or 1.
    fn side(seed: u32) -> f32 {
        if chance(seed, 63) < 0.5 { -1.0 } else { 1.0 }
    }

    fn at(now: f32, at: &Times, seed: u32) -> Option<Hanging> {
        let t = now - at.shut - 0.30;
        let fell = span(t, 0.0, 0.27);
        let bounce = if t > 0.27 { 13.0 * (-(t - 0.27) * 7.5).exp() * ((t - 0.27) * 2.7 * TAU).sin() } else { 0.0 };
        let away = now - (at.leaves - 0.16);
        let gone = 7.0 * hop(span(away, 0.0, 0.14)) - 470.0 * span(away, 0.10, 0.40).powi(2);
        let y = 226.0 - 380.0 * (1.0 - fell * fell) + bounce + gone;
        let since = (t - 0.2).max(0.0);
        let side = Hanging::side(seed);
        // What a cabbage does to it: that end goes back, and all of it swings.
        let struck = if House::critic(seed) { (now - at.shut - House::HITS).max(0.0) } else { 0.0 };
        let knock = |much: f32, stiff: f32, times: f32| side * much * (-struck * stiff).exp() * (struck * times * TAU).sin();
        let swing = side * 0.030 * (-since).exp() * (since * 0.85 * TAU).sin() - knock(0.085, 2.6, 1.05);
        let turn = side * 0.30 * (-since * 1.5).exp() * (since * 0.8 * TAU).cos() * span(t, 0.0, 0.2) - knock(0.62, 3.4, 1.7);
        (y > -110.0).then_some(Hanging { y, swing, turn, side })
    }

    /// What of the picture's behind it, whichever way it's turned: left, top, right and bottom.
    fn hides(&self) -> [f32; 4] {
        let (lean, turn) = (self.swing.abs(), self.turn.abs());
        let x = MIDDLE - self.swing * (self.y + 260.0);
        let (wide, high) = (Hanging::WIDE / 2.0 * (self.turn.cos() - 0.10 * turn) - 24.0 - lean * Hanging::HIGH, Hanging::HIGH / 2.0 * (1.0 - 0.2 * turn) - 10.0 - lean * Hanging::WIDE / 2.0);
        [x - wide, self.y - high, x + wide, self.y + high]
    }
}

/// A quarter rest, 50 tall, about its own middle.
fn rest() -> Path {
    Path::svg("M-5 -25 C1 -18 6 -13 11 -7 C4 0 4 6 12 15 C3 12 -3 16 4 25 C-10 18 -10 7 2 9 C-3 4 -7 0 -10 -3 C-3 -9 -2 -16 -7 -24Z")
}

/// A place of its own on something flat that's before a camera.
struct Shown<'a, M: Place>(&'a M, P, f32);

trait Shows: Place + Sized {
    fn shown(&self, at: P, size: f32) -> Shown<'_, Self> {
        Shown(self, at, size)
    }
}

impl<M: Place> Shows for M {}

impl<M: Place> Place for Shown<'_, M> {
    fn at(&self, p: P) -> P {
        self.0.at((self.1.0 + p.0 * self.2, self.1.1 + p.1 * self.2))
    }
}

/// The three sets of three rows the light's worked out in.
trait Threes {
    fn each_mut_three(&mut self) -> [&mut [Vec<f32>]; 3];
}

impl Threes for [Vec<f32>; 9] {
    fn each_mut_three(&mut self) -> [&mut [Vec<f32>]; 3] {
        let (a, rest) = self.split_at_mut(3);
        let (b, c) = rest.split_at_mut(3);
        [a, b, c]
    }
}

/// A mote of dust in the light: `r` to where there's no more of it, brightest in its middle, laid straight on the picture, as there are a great
/// many.
fn speck(s: &mut Stage, at: P, r: f32, bright: f32) {
    const LIGHT: [f32; 3] = [196.0, 234.0, 255.0];
    let (w, h, k) = (s.w, s.h, s.k);
    let (cx, cy, far) = (at.0 * k, at.1 * k, (r * k).max(1.0) + 0.4);
    if bright <= 0.01 || !(cx + cy).is_finite() || cx < 0.0 || cy < 0.0 {
        return;
    }
    let (x0, x1) = ((cx - far).max(0.0) as usize, ((cx + far) as usize + 1).min(w));
    let (y0, y1) = ((cy - far).max(0.0) as usize, ((cy + far) as usize + 1).min(h));
    let px = s.pixels_mut().as_chunks_mut::<4>().0;
    for y in y0..y1 {
        for x in x0..x1 {
            let d = (x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2);
            let k = bright * (1.0 - (d / (far * far)).powi(2)).max(0.0);
            let p = &mut px[y * w + x];
            (0..3).for_each(|i| p[i] = (f32::from(p[i]) + (LIGHT[i] - f32::from(p[i])).max(0.0) * k) as u8);
        }
    }
}
