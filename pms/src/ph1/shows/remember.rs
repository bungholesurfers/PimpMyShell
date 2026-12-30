//! REMEMBER 0:12?: the song that's on, as a family album. The video's a print, dropped on the page; then the one before that, and the one before
//! that, each some seconds and a whole generation older, down to an oval on brown card that's cracked across. The camera goes in on that one, and
//! it's the video from the song's first few seconds. Meanwhile the newest has begun to fade.
//!
//! Every picture's one of this song's own videos, and says when it was, in the way its kind did. Nothing's drawn: it's paper, and it falls,
//! slides, curls and lies there, under one warm lamp that's up and to the left. They land on the beat.

use std::f32::consts::{PI, TAU};
use std::rc::Rc;
use std::sync::OnceLock;

use super::super::house::Span;
use super::super::live::Camera;
use super::super::look;
use super::super::show::{News, Show};
use crate::feed::fonts::{Cast, Cut, NORMAL};
use crate::feed::motion::ease::{chance, hop, lerp, off, out, rung, smooth, span, thrown, wiggle};
use crate::feed::motion::ink::{Path, put};
use crate::feed::motion::letters::{in_order, word};
use crate::feed::motion::sheet::{Sheet, clouds};
use crate::feed::motion::{How, Paint, Stage, faint};
use crate::feed::pic::{Rgb, mix};
use crate::feed::shape::{Map, P};
use crate::lang::ph1 as t;

/// The title, and what's stamped in gold on the card.
static TITLE: Cast = Cast { role: "REMEMBER's title", cuts: &[Cut::new("Georgia", 700, NORMAL).italic(), Cut::new("Cambria", 700, NORMAL).italic(), Cut::new("Times New Roman", 700, NORMAL).italic()], track: 0.0 };
/// Its figures, all as tall as its capitals: Georgia's own hang about like small letters.
static FIGURES: Cast = Cast { role: "REMEMBER's figures", cuts: &[Cut::new("Palatino Linotype", 700, NORMAL).italic(), Cut::new("Cambria", 700, NORMAL).italic(), Cut::new("Times New Roman", 700, NORMAL).italic()], track: 0.0 };
/// Its words, where they're read from the right: they've been put in the order they're drawn in already.
static FROM_THE_RIGHT: Cast = Cast { role: "REMEMBER's words from the right", cuts: &[Cut::new("Segoe UI", 700, NORMAL), Cut::new("Arial", 700, NORMAL)], track: 0.0 };
/// What somebody wrote on an instant picture's foot, with whatever pen there was.
static PEN: Cast = Cast { role: "REMEMBER's felt pen", cuts: &[Cut::new("Segoe Print", 700, NORMAL), Cut::new("Ink Free", 400, NORMAL), Cut::new("Comic Sans MS", 700, NORMAL)], track: 0.0 };
/// What the laboratory printed in the margin.
static MARGIN: Cast = Cast { role: "REMEMBER's margins", cuts: &[Cut::new("Arial", 700, NORMAL), Cut::new("Segoe UI", 700, NORMAL)], track: 0.0 };
/// What the photographer wrote on the negative, which comes out white.
static NEGATIVE: Cast = Cast { role: "REMEMBER's white ink", cuts: &[Cut::new("Segoe Script", 700, NORMAL), Cut::new("Georgia", 700, NORMAL).italic(), Cut::new("Times New Roman", 700, NORMAL).italic()], track: 0.0 };

const CORNER: Rgb = [240, 220, 180];
const GOLD: Rgb = [244, 218, 158];

/// The page: its left, top, width and height. The picture's 640 by 480 of it, and the camera's never quite still.
const PAGE: [f32; 4] = [-40.0, -30.0, 720.0, 540.0];
/// How high over the page the camera is, in the page's own units.
const HIGH: f32 = 700.0;
/// How high the card lies: it's thick, and on top of everything else.
const LIFT: f32 = 9.0;
/// Where the lamp is.
const LAMP: P = (180.0, 70.0);

// --- Pictures, and paper that bends -----------------------------------------------------------------------------------------------------------

/// A picture of a thing: blue, green and red as much as there is of it, and how much that is.
#[derive(Default)]
struct Pic {
    w: usize,
    h: usize,
    px: Vec<[u8; 4]>,
}

impl Pic {
    fn new(w: usize, h: usize) -> Pic {
        Pic { w, h, px: vec![[0; 4]; w * h] }
    }

    fn half(&self) -> Pic {
        let (w, h) = ((self.w / 2).max(1), (self.h / 2).max(1));
        let at = |x: usize, y: usize| self.px.get(y.min(self.h - 1) * self.w + x.min(self.w - 1)).copied().unwrap_or_default();
        let px = (0..w * h).map(|i| (i % w * 2, i / w * 2)).map(|(x, y)| {
            let four = [at(x, y), at(x + 1, y), at(x, y + 1), at(x + 1, y + 1)];
            std::array::from_fn(|c| (four.iter().map(|p| u32::from(p[c])).sum::<u32>() / 4) as u8)
        });
        Pic { w, h, px: px.collect() }
    }

    /// The same, each pixel some of its neighbors.
    fn softer(&self) -> Pic {
        let of = |a: &[u8; 4], b: &[u8; 4], c: &[u8; 4]| -> [u8; 4] { std::array::from_fn(|i| ((u16::from(a[i]) + 2 * u16::from(b[i]) + u16::from(c[i]) + 2) >> 2) as u8) };
        let mut across = self.px.clone();
        for (to, from) in across.chunks_exact_mut(self.w.max(1)).zip(self.px.chunks_exact(self.w.max(1))) {
            for (to, three) in to.iter_mut().skip(1).zip(from.windows(3)) {
                *to = of(&three[0], &three[1], &three[2]);
            }
        }
        let mut px = across.clone();
        for (y, to) in px.chunks_exact_mut(self.w.max(1)).enumerate().skip(1).take(self.h.saturating_sub(2)) {
            let from = |y: usize| &across[y * self.w..][..self.w];
            for (to, ((a, b), c)) in to.iter_mut().zip(from(y - 1).iter().zip(from(y)).zip(from(y + 1))) {
                *to = of(a, b, c);
            }
        }
        Pic { w: self.w, h: self.h, px }
    }
}

/// A place on a sheet of paper that bends: where it is in the picture and on the sheet, both in pixels; how much light's on it (1 is as it was
/// printed), and how much of the lamp's seen in it.
#[derive(Clone, Copy, Default, Debug)]
struct Knot {
    x: f32,
    y: f32,
    u: f32,
    v: f32,
    lit: f32,
    shine: f32,
}

/// How a sheet's laid: as it is, all there and lit already; lit, over what's there; or lit, and a share of it added to other shares, to be laid
/// over something once they're all there.
const PLAIN: u8 = 0;
const OVER: u8 = 1;
const SHARE: u8 = 2;

/// `from` on `to` (`w` by `h`), hung on `knots`, `across` of them to a row, `much` of it. Its edges are as soft as they are in the picture of it.
fn drape<const HOW: u8>(to: &mut [[u8; 4]], (w, h): (usize, usize), from: (&[[u8; 4]], usize, usize), knots: &[Knot], across: usize, much: f32) {
    if across < 2 || w == 0 {
        return;
    }
    for two in knots.chunks_exact(across).collect::<Vec<_>>().windows(2) {
        for (a, b) in two[0].windows(2).zip(two[1].windows(2)) {
            patch::<HOW>(to, (w, h), from, [a[0], a[1], b[0]], much);
            patch::<HOW>(to, (w, h), from, [b[1], b[0], a[1]], much);
        }
    }
}

/// Three knots' worth of it. What two of them share an edge at is nobody's twice, and nobody's never.
fn patch<const HOW: u8>(to: &mut [[u8; 4]], (w, h): (usize, usize), from: (&[[u8; 4]], usize, usize), three: [Knot; 3], much: f32) {
    let [a, b, c] = three;
    let area = (b.x - a.x) * (c.y - a.y) - (c.x - a.x) * (b.y - a.y);
    if !area.is_finite() || area.abs() < 1e-3 {
        return;
    }
    let top = a.y.min(b.y).min(c.y).max(0.0);
    let low = a.y.max(b.y).max(c.y).min(h as f32);
    let (first, end) = ((top - 0.5).ceil().max(0.0) as usize, (low - 0.5).ceil().max(0.0) as usize);
    if first >= end {
        return;
    }
    let slope = |of: fn(&Knot) -> f32| {
        let (p, q, r) = (of(&a), of(&b), of(&c));
        let dx = ((q - p) * (c.y - a.y) - (r - p) * (b.y - a.y)) / area;
        let dy = ((r - p) * (b.x - a.x) - (q - p) * (c.x - a.x)) / area;
        (p - dx * a.x - dy * a.y, dx, dy)
    };
    let (u, v, lit, shine) = (slope(|k| k.u), slope(|k| k.v), slope(|k| k.lit), slope(|k| k.shine));
    for y in first..end.min(h) {
        let yc = y as f32 + 0.5;
        let (mut l, mut r) = (f32::MAX, f32::MIN);
        for (p, q) in [(a, b), (b, c), (c, a)] {
            let (p, q) = if (p.y, p.x) <= (q.y, q.x) { (p, q) } else { (q, p) };
            if yc >= p.y && yc < q.y {
                let x = p.x + (yc - p.y) * ((q.x - p.x) / (q.y - p.y));
                (l, r) = (l.min(x), r.max(x));
            }
        }
        if l > r {
            continue;
        }
        let (x0, x1) = ((l - 0.5).ceil().clamp(0.0, w as f32) as usize, (r - 0.5).ceil().clamp(0.0, w as f32) as usize);
        if x0 >= x1 {
            continue;
        }
        let xc = x0 as f32 + 0.5;
        let at = |(o, dx, dy): (f32, f32, f32)| o + dx * xc + dy * yc;
        if let Some(row) = to.get_mut(y * w + x0..y * w + x1) {
            run::<HOW>(row, from, [at(u) - 0.5, at(v) - 0.5, at(lit), at(shine)], [u.1, v.1, lit.1, shine.1], much);
        }
    }
}

/// A row of it: from `at` on the sheet, `step` further each pixel (across, down, the light, the shine).
fn run<const HOW: u8>(row: &mut [[u8; 4]], (px, w, h): (&[[u8; 4]], usize, usize), at: [f32; 4], step: [f32; 4], much: f32) {
    use std::arch::x86_64::*;
    if w < 2 || h < 2 || px.len() < w * h {
        return;
    }
    let (most_u, most_v) = (((w as i32 - 1) << 16) - 1, ((h as i32 - 1) << 16) - 1);
    let whole = |v: f32| (v.clamp(-8000.0, 8000.0) * 65536.0) as i32;
    let (mut u, mut v, du, dv) = (whole(at[0]), whole(at[1]), whole(step[0]), whole(step[1]));
    let much = (much.clamp(0.0, 1.0) * 256.0 + 0.5) as i16;
    // SAFETY: SSE2 is every 64-bit PC's. What's loaded is two pixels of a row of the sheet's, and the two under them: `u` and `v` are at least
    // one short of its last column and row, and there are `w` by `h` of them.
    unsafe {
        let zero = _mm_setzero_si128();
        // How far each is between one of the sheet's pixels and the next, as the low halves of `u` and `v`, eight times over.
        let (mut fu, mut fv, dfu, dfv) = (_mm_set1_epi16(u as i16), _mm_set1_epi16(v as i16), _mm_set1_epi16(du as i16), _mm_set1_epi16(dv as i16));
        // The light in 16384ths, for two pixels; the shine in 128ths of a 255th.
        let (l, dl) = (at[2].clamp(0.0, 1.9) * 16384.0, step[2] * 16384.0);
        let (z, dz) = (at[3].clamp(0.0, 1.0) * 32640.0, step[3] * 32640.0);
        let two = |a: f32, b: f32, last: i16| {
            let (a, b) = (a as i16, b as i16);
            _mm_set_epi16(last, b, b, b, last, a, a, a)
        };
        let (mut lit, dlit) = (two(l, l + dl, 16384), two(dl * 2.0, dl * 2.0, 0));
        let (mut shine, dshine) = (two(z, z + dz, 0), two(dz * 2.0, dz * 2.0, 0));
        let full = _mm_set1_epi32(0xff00_0000u32 as i32);
        let one = |u: i32, v: i32, fu: __m128i, fv: __m128i| {
            if u as u32 > most_u as u32 || v as u32 > most_v as u32 {
                let i = (v.clamp(0, most_v) >> 16) as usize * w + (u.clamp(0, most_u) >> 16) as usize;
                return _mm_unpacklo_epi8(_mm_cvtsi32_si128(i32::from_le_bytes(px[i])), zero);
            }
            let from = px.as_ptr().add((v >> 16) as usize * w + (u >> 16) as usize);
            let (top, low) = (_mm_unpacklo_epi8(_mm_loadl_epi64(from.cast()), zero), _mm_unpacklo_epi8(_mm_loadl_epi64(from.add(w).cast()), zero));
            let side = _mm_add_epi16(top, _mm_srai_epi16::<7>(_mm_mullo_epi16(_mm_sub_epi16(low, top), _mm_srli_epi16::<9>(fv))));
            let right = _mm_unpackhi_epi64(side, side);
            _mm_add_epi16(side, _mm_srai_epi16::<7>(_mm_mullo_epi16(_mm_sub_epi16(right, side), _mm_srli_epi16::<9>(fu))))
        };
        for p in row.chunks_mut(2) {
            let a = one(u, v, fu, fv);
            let b = one(u.wrapping_add(du), v.wrapping_add(dv), _mm_add_epi16(fu, dfu), _mm_add_epi16(fv, dfv));
            (u, v) = (u.wrapping_add(du.wrapping_mul(2)), v.wrapping_add(dv.wrapping_mul(2)));
            (fu, fv) = (_mm_add_epi16(fu, _mm_add_epi16(dfu, dfu)), _mm_add_epi16(fv, _mm_add_epi16(dfv, dfv)));
            let mut c = _mm_unpacklo_epi64(a, b);
            let mut whole = [[0u8; 4]; 2];
            let last = p.len() < 2;
            if last {
                whole[0] = p[0];
            }
            let to: *mut [u8; 4] = if last { whole.as_mut_ptr() } else { p.as_mut_ptr() };
            let out = if HOW == PLAIN {
                _mm_or_si128(_mm_packus_epi16(c, zero), full)
            } else {
                // Lit, and the shine on it: only as much of either as there is of it.
                let a = _mm_shufflehi_epi16::<0xff>(_mm_shufflelo_epi16::<0xff>(c));
                let (l, z) = (_mm_srli_epi16::<7>(lit), _mm_max_epi16(_mm_srai_epi16::<7>(shine), zero));
                (lit, shine) = (_mm_add_epi16(lit, dlit), _mm_add_epi16(shine, dshine));
                if _mm_movemask_epi8(_mm_cmpeq_epi16(a, zero)) == 0xffff {
                    continue;
                }
                c = _mm_srli_epi16::<7>(_mm_mullo_epi16(c, l));
                c = _mm_min_epi16(_mm_add_epi16(c, _mm_srli_epi16::<8>(_mm_mullo_epi16(a, z))), _mm_set1_epi16(255));
                if much < 256 {
                    c = _mm_srli_epi16::<8>(_mm_add_epi16(_mm_mullo_epi16(c, _mm_set1_epi16(much)), _mm_set1_epi16(128)));
                }
                if HOW == SHARE {
                    _mm_adds_epu8(_mm_loadl_epi64(to.cast()), _mm_packus_epi16(c, zero))
                } else {
                    let a = _mm_shufflehi_epi16::<0xff>(_mm_shufflelo_epi16::<0xff>(c));
                    let left = _mm_sub_epi16(_mm_set1_epi16(256), _mm_add_epi16(a, _mm_srli_epi16::<7>(a)));
                    let was = _mm_unpacklo_epi8(_mm_loadl_epi64(to.cast()), zero);
                    _mm_or_si128(_mm_packus_epi16(_mm_add_epi16(c, _mm_srli_epi16::<8>(_mm_mullo_epi16(was, left))), zero), full)
                }
            };
            _mm_storel_epi64(to.cast(), out);
            if last {
                p[0] = whole[0];
            }
        }
    }
}

// --- The camera, and the lamp -----------------------------------------------------------------------------------------------------------------

/// Straight down over the page.
#[derive(Clone, Copy, Debug)]
struct View {
    /// What it's over, how much bigger it makes the page, and how it's turned.
    at: P,
    zoom: f32,
    roll: f32,
    /// The middle of its picture, in the picture's pixels, and how many of those a unit is.
    mid: P,
    k: f32,
}

impl View {
    /// Where a place on the page, or `z` over it, is in the picture.
    fn sees(&self, (x, y): P, z: f32) -> P {
        let k = self.k * self.zoom * HIGH / (HIGH - z.min(HIGH - 40.0));
        let (s, c) = self.roll.sin_cos();
        let (dx, dy) = (x - self.at.0, y - self.at.1);
        (self.mid.0 + (dx * c - dy * s) * k, self.mid.1 + (dx * s + dy * c) * k)
    }

    /// And back, to the page itself.
    fn back(&self, (x, y): P) -> P {
        let k = 1.0 / (self.k * self.zoom).max(1e-6);
        let (s, c) = self.roll.sin_cos();
        let (dx, dy) = ((x - self.mid.0) * k, (y - self.mid.1) * k);
        (self.at.0 + dx * c + dy * s, self.at.1 - dx * s + dy * c)
    }

    /// The map of something lying at `at`, `turn`ed, to the picture, in units rather than pixels.
    fn map(&self, at: P, turn: f32, z: f32) -> Map {
        let (o, x, y) = (self.sees(at, z), self.sees((at.0 + turn.cos(), at.1 + turn.sin()), z), self.sees((at.0 - turn.sin(), at.1 + turn.cos()), z));
        let k = 1.0 / self.k;
        Map([(x.0 - o.0) * k, (y.0 - o.0) * k, o.0 * k, (x.1 - o.1) * k, (y.1 - o.1) * k, o.1 * k])
    }
}

/// How much of the lamp's light there is at a place on the page.
fn lamp((x, y): P) -> f32 {
    let (dx, dy) = ((x - LAMP.0) / 500.0, (y - LAMP.1) / 410.0);
    1.16 / (1.0 + (dx * dx + dy * dy) * 0.60)
}

static GRAIN: OnceLock<Vec<f32>> = OnceLock::new();
static CLOUDS: OnceLock<&'static [f32]> = OnceLock::new();

/// Whether there's all the noise there's to be; if there isn't, there's one more kind of it now. They're enough for a picture each.
fn noise() -> bool {
    if GRAIN.get().is_none() {
        grain(0, 0);
        return false;
    }
    if CLOUDS.get().is_none() {
        cloud(0.0, 0.0, 256.0);
        return false;
    }
    true
}

/// The same noise everywhere, 256 by 256, as much under nothing as over it: film's grain, and paper's.
fn grain(x: usize, y: usize) -> f32 {
    GRAIN.get_or_init(|| (0..65536u32).map(|i| chance(i, 401) + chance(i, 402) + chance(i, 403) - 1.5).collect())[(y & 255) * 256 + (x & 255)]
}

/// The clouds at a place, a tile of them `size` units across: for as many places as a print has, so it's only quick.
#[inline(always)]
fn cloud(x: f32, y: f32, size: f32) -> f32 {
    let k = 256.0 / size;
    let at = |v: f32| (v * k + 65536.0) as usize & 255;
    CLOUDS.get_or_init(clouds)[at(y) * 256 + at(x)]
}

/// Grain in clumps, as a fast film's is: from -1 to 1 or so.
fn clumps(x: f32, y: f32) -> f32 {
    let (ix, iy) = (x.floor(), y.floor());
    let (fx, fy) = (x - ix, y - iy);
    let (ix, iy) = (ix as i32 as usize, iy as i32 as usize);
    let at = |x: usize, y: usize| grain(ix.wrapping_add(x), iy.wrapping_add(y));
    lerp(lerp(at(0, 0), at(1, 0), fx), lerp(at(0, 1), at(1, 1), fx), fy)
}

// --- The five of them -------------------------------------------------------------------------------------------------------------------------

/// What kind of a print it is: how old, that is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Glossy,
    Instant,
    Faded,
    Silver,
    Card,
}

impl Kind {
    /// How big it is, in the page's units.
    fn size(self) -> P {
        match self {
            Kind::Glossy => (300.0, 206.0),
            Kind::Instant => (204.0, 246.0),
            Kind::Faded => (272.0, 204.0),
            Kind::Silver => (262.0, 190.0),
            Kind::Card => (352.0, 300.0),
        }
    }

    /// Where on it its picture is: left, top, width and height, from its middle.
    fn window(self) -> [f32; 4] {
        match self {
            Kind::Glossy => [-143.0, -96.0, 286.0, 192.0],
            Kind::Instant => [-89.0, -109.0, 178.0, 176.0],
            Kind::Faded => [-124.0, -90.0, 226.0, 180.0],
            Kind::Silver => [-114.0, -78.0, 228.0, 156.0],
            Kind::Card => [-150.0, -128.0, 300.0, 206.0],
        }
    }

    /// Where it ends up of `n` of them, and how it's turned there; or, as often, the same in a mirror.
    fn place(self, n: usize, mirrored: bool) -> (P, f32) {
        let ((x, y), turn) = match self {
            // Two of them are across from each other, for the page to be all in use.
            Kind::Glossy if n == 3 => ((478.0, 136.0), 0.115),
            Kind::Faded if n == 3 => ((156.0, 348.0), -0.110),
            Kind::Glossy => ((466.0, 142.0), 0.115),
            Kind::Instant => ((148.0, 338.0), -0.13),
            Kind::Faded => ((172.0, 130.0), -0.075),
            Kind::Silver => ((486.0, 350.0), -0.085),
            Kind::Card => ((320.0, 240.0), 0.030),
        };
        if mirrored { ((640.0 - x, y), -turn) } else { ((x, y), turn) }
    }

    /// How long it falls, how far it slides, and how much it turns as it does.
    fn thrown(self) -> (f32, f32, f32) {
        match self {
            Kind::Glossy => (0.34, 30.0, 0.09),
            Kind::Instant => (0.30, 16.0, -0.16),
            Kind::Faded => (0.42, 34.0, 0.20),
            Kind::Silver => (0.29, 40.0, 0.13),
            Kind::Card => (0.36, 5.0, -0.06),
        }
    }

    /// How high over the page it is at (`u`, `v`) of itself, each -1 to 1, lying there: how it's curled.
    fn curl(self, u: f32, v: f32) -> f32 {
        match self {
            Kind::Glossy => 15.0 * ((u + 0.15) / 1.15).max(0.0).powi(3) + 7.0 * ((-u - v) / 2.0).max(0.0).powi(4),
            Kind::Instant => 3.0 * v * v + 1.5,
            Kind::Faded => 11.0 * (u * u * v * v) + 5.0 * v * v,
            Kind::Silver => 17.0 * u.abs().powi(3) + 5.0 * ((u - v) / 2.0).max(0.0).powi(5),
            Kind::Card => LIFT + 3.0 * ((u + v) / 2.0).powi(2),
        }
    }

    /// How much of a shine there is on it.
    fn gloss(self) -> f32 {
        match self {
            Kind::Glossy => 0.62,
            Kind::Instant => 0.22,
            Kind::Faded => 0.16,
            Kind::Silver => 0.26,
            Kind::Card => 0.05,
        }
    }

    /// How far in from its edges there's nothing to be seen through it, whatever's become of its corners.
    fn solid(self) -> f32 {
        if self == Kind::Card { 24.0 } else { 12.0 }
    }

    /// Pixels a unit, in the pop-out.
    fn fine(self) -> f32 {
        if self == Kind::Card { 1.6 } else { 1.3 }
    }

    /// Which kinds there are for so many pictures, the newest first: the oldest's always on card.
    fn of(n: usize) -> &'static [Kind] {
        match n {
            0 => &[],
            1 => &[Kind::Card],
            2 => &[Kind::Glossy, Kind::Card],
            3 => &[Kind::Glossy, Kind::Faded, Kind::Card],
            4 => &[Kind::Glossy, Kind::Instant, Kind::Silver, Kind::Card],
            _ => &[Kind::Glossy, Kind::Instant, Kind::Faded, Kind::Silver, Kind::Card],
        }
    }
}

/// How something lies, or falls: where its middle is and how it's turned; how high it is there, and how much higher for each unit across it and
/// down it; how much of its own curl it has, and how it's flapping.
#[derive(Clone, Copy, Debug)]
struct Pose {
    at: P,
    turn: f32,
    high: f32,
    tilt: P,
    curl: f32,
    flap: f32,
}

/// Something turned about a place: into its own directions, and back out of them.
#[derive(Clone, Copy)]
struct Turned {
    at: P,
    s: f32,
    c: f32,
}

impl Turned {
    fn new(at: P, turn: f32) -> Turned {
        let (s, c) = turn.sin_cos();
        Turned { at, s, c }
    }

    fn out(&self, (u, v): P) -> P {
        (self.at.0 + u * self.c - v * self.s, self.at.1 + u * self.s + v * self.c)
    }

    fn back(&self, (x, y): P) -> P {
        let (dx, dy) = (x - self.at.0, y - self.at.1);
        (dx * self.c + dy * self.s, dy * self.c - dx * self.s)
    }
}

impl Pose {
    /// How high it is at (`u`, `v`) of itself, in units.
    fn high(&self, kind: Kind, (u, v): P) -> f32 {
        let (w, h) = kind.size();
        let (x, y) = (2.0 * u / w, 2.0 * v / h);
        let lies = kind.curl(x, y) * self.curl + self.flap * (x * x * 0.8 + y * y * 0.35);
        self.high + self.tilt.0 * u + self.tilt.1 * v + lies.max(0.0)
    }

    fn on_page(&self, p: P) -> P {
        Turned::new(self.at, self.turn).out(p)
    }
}

/// How much round a print there is in its picture, in pixels: for its edge to be soft, however far out of focus it is.
const ROUND: usize = 16;

/// The knots a print hangs on: how it's bent, lit and shone on, as `view` has it.
fn hung(kind: Kind, pose: &Pose, view: &View, pic: &Pic, fine: f32, small: bool) -> (Vec<Knot>, usize) {
    let (w, h) = kind.size();
    // As many as it bends: board doesn't.
    let (across, down) = if small || kind == Kind::Card { (7, 6) } else if pose.high > 60.0 { (9, 7) } else { (13, 9) };
    // As much further out as there's nothing there.
    let round = ROUND as f32 / fine;
    let (hw, hh) = (w / 2.0 + round, h / 2.0 + round);
    let mut knots = Vec::with_capacity(across * down);
    let near = smooth(pose.high / 260.0);
    let lies = Turned::new(pose.at, pose.turn);
    for j in 0..down {
        for i in 0..across {
            let (u, v) = (lerp(-hw, hw, i as f32 / (across - 1) as f32), lerp(-hh, hh, j as f32 / (down - 1) as f32));
            let on = (u.clamp(-w / 2.0, w / 2.0), v.clamp(-h / 2.0, h / 2.0));
            let z = pose.high(kind, on);
            let d = 3.0;
            let (su, sv) = ((pose.high(kind, (on.0 + d, on.1)) - pose.high(kind, (on.0 - d, on.1))) / (2.0 * d), (pose.high(kind, (on.0, on.1 + d)) - pose.high(kind, (on.0, on.1 - d))) / (2.0 * d));
            // Which way it faces: up at the camera, and off to where it slopes down to.
            let (s, c) = (lies.s, lies.c);
            let n = [-(su * c - sv * s), -(su * s + sv * c), 1.0f32];
            let l = 1.0 / (n[0] * n[0] + n[1] * n[1] + 1.0).sqrt();
            let n = n.map(|v| v * l);
            let p = lies.out((u, v));
            let to = [(LAMP.0 - p.0) / 430.0, (LAMP.1 - p.1) / 430.0, 1.0f32];
            let far = (to[0] * to[0] + to[1] * to[1] + 1.0).sqrt();
            let facing = (n[0] * to[0] + n[1] * to[1] + n[2]).max(0.0) / 1.0;
            let eye = [(view.at.0 - p.0) / HIGH, (view.at.1 - p.1) / HIGH, 1.0f32];
            let half = [to[0] / far + eye[0], to[1] / far + eye[1], 1.0 / far + eye[2]];
            let hl = (half[0] * half[0] + half[1] * half[1] + half[2] * half[2]).sqrt().max(1e-6);
            let shine = ((n[0] * half[0] + n[1] * half[1] + n[2] * half[2]) / hl).max(0.0).powi(90) * kind.gloss();
            let at = view.sees(p, z);
            let lit = lerp(lamp(p) * lerp(1.0, facing, 0.85), 1.0, near);
            knots.push(Knot { x: at.0, y: at.1, u: (u + hw) * fine, v: (v + hh) * fine, lit: lit.clamp(0.0, 1.85), shine: (shine * (1.0 - near)).clamp(0.0, 1.0) });
        }
    }
    let k = pic.w as f32 / ((2.0 * hw) * fine).max(1.0);
    if (k - 1.0).abs() > 0.002 {
        let ky = pic.h as f32 / ((2.0 * hh) * fine).max(1.0);
        knots.iter_mut().for_each(|n| (n.u, n.v) = (n.u * k, n.v * ky));
    }
    (knots, across)
}

/// What a print keeps the lamp's light from: darkest where it touches, soft and further off where it's lifted.
fn shaded(to: &mut [[u8; 4]], (w, h): (usize, usize), view: &View, kind: Kind, pose: &Pose, much: f32) {
    let (pw, ph) = kind.size();
    let (hw, hh) = (pw / 2.0, ph / 2.0);
    let ends = [(-hw, -hh), (hw, -hh), (hw, hh), (-hw, hh)];
    let most = ends.iter().map(|p| pose.high(kind, *p)).fold(pose.high, f32::max);
    // Down and to the right of it, as the lamp's up and to the left.
    let away = |z: f32| (z * 0.34 + 1.2, z * 0.46 + 1.6);
    let soft = |z: f32| 2.2 + z * 0.26;
    let reach = soft(most) + 2.0;
    let far = away(most);
    let mut bounds = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    for (u, v) in ends {
        let p = pose.on_page((u + reach * u.signum(), v + reach * v.signum()));
        for d in [(0.0, 0.0), far] {
            let q = view.sees((p.0 + d.0, p.1 + d.1), 0.0);
            bounds = [bounds[0].min(q.0), bounds[1].min(q.1), bounds[2].max(q.0), bounds[3].max(q.1)];
        }
    }
    let (x0, x1) = (bounds[0].clamp(0.0, w as f32) as usize, bounds[2].ceil().clamp(0.0, w as f32) as usize);
    let (y0, y1) = (bounds[1].clamp(0.0, h as f32) as usize, bounds[3].ceil().clamp(0.0, h as f32) as usize);
    if x0 >= x1 {
        return;
    }
    let edge = |d: f32, soft: f32| {
        let k = (d / soft * 0.5 + 0.5).clamp(0.0, 1.0);
        k * k * (3.0 - 2.0 * k)
    };
    let (lies, seen) = (Turned::new(pose.at, pose.turn), Turned::new((0.0, 0.0), view.roll));
    let near = 1.0 / (view.k * view.zoom).max(1e-6);
    let dark = |x: f32, y: f32| -> f32 {
        let p = seen.back(((x - view.mid.0) * near, (y - view.mid.1) * near));
        let p = (p.0 + view.at.0, p.1 + view.at.1);
        if pose.high < 1.0 {
            // Under it nobody'll see.
            let on = lies.back(p);
            if on.0.abs() < hw - kind.solid() && on.1.abs() < hh - kind.solid() {
                return 0.0;
            }
        }
        let mut z = pose.high;
        let mut on = (0.0, 0.0);
        for _ in 0..2 {
            let d = away(z);
            on = lies.back((p.0 - d.0, p.1 - d.1));
            z = pose.high(kind, (on.0.clamp(-hw, hw), on.1.clamp(-hh, hh)));
        }
        let s = soft(z);
        edge(hw - on.0.abs(), s) * edge(hh - on.1.abs(), s) * much / (1.0 + z * 0.009)
    };
    // Every fourth place's worked out, or fewer where it's softer, and what's between them is between them.
    let each: usize = if soft(pose.high) / near > 40.0 { 16 } else if soft(pose.high) / near > 12.0 { 8 } else { 4 };
    let n = (x1 - x0).div_ceil(each) + 1;
    let row = |y: usize, out: &mut Vec<f32>| {
        out.clear();
        out.extend((0..n).map(|i| dark((x0 + i * each) as f32 + 0.5, y as f32 + 0.5)));
    };
    let (mut above, mut below) = (Vec::new(), Vec::new());
    let mut left = [[256u16; 4]; 16];
    row(y0, &mut above);
    for from in (y0..y1).step_by(each) {
        row(from + each, &mut below);
        for i in 0..n - 1 {
            let four = [above[i], above[i + 1], below[i], below[i + 1]];
            if four.iter().sum::<f32>() < 0.004 {
                continue;
            }
            let from_x = x0 + i * each;
            for y in from..(from + each).min(y1) {
                let ky = (y - from) as f32 / each as f32;
                let (l, r) = (lerp(four[0], four[2], ky) * 256.0, lerp(four[1], four[3], ky) * 256.0);
                let by = (r - l) / each as f32;
                for (j, k) in left.iter_mut().take(each).enumerate() {
                    let v = 256 - ((l + by * j as f32) as u16).min(256);
                    *k = [v, v, v, 256];
                }
                let Some(px) = to.get_mut(y * w + from_x..y * w + (from_x + each).min(x1)) else { continue };
                for (p, k) in px.as_flattened_mut().iter_mut().zip(left.as_flattened()) {
                    *p = ((u16::from(*p) * k) >> 8) as u8;
                }
            }
        }
        std::mem::swap(&mut above, &mut below);
    }
}

// --- How each was printed ---------------------------------------------------------------------------------------------------------------------

type V = [f32; 3];

fn blend(a: V, b: V, k: f32) -> V {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k)
}

fn step(k: f32, from: f32, to: f32) -> f32 {
    smooth((k - from) / (to - from))
}

/// A curve that's asked for at every place on a print: worked out once, from 0 to `to`.
struct Curve {
    of: Vec<f32>,
    k: f32,
}

impl Curve {
    fn new(to: f32, of: impl Fn(f32) -> f32) -> Curve {
        Curve { of: (0..2048).map(|i| of(i as f32 / 2047.0 * to)).collect(), k: 2047.0 / to }
    }

    #[inline(always)]
    fn at(&self, v: f32) -> f32 {
        self.of[((v.max(0.0) * self.k) as usize).min(2047)]
    }
}

/// The still a print's made from, and a blur of it, for what light does in a lens and in old paper.
struct Negative {
    w: usize,
    h: usize,
    px: Vec<V>,
    sw: usize,
    sh: usize,
    soft: Vec<V>,
}

impl Negative {
    fn new(from: &Sheet) -> Negative {
        let (w, h) = (from.w.max(1), from.h.max(1));
        let px: Vec<V> = (0..w * h).map(|i| from.px.get(i).map_or([0.0; 3], |p| [p[2], p[1], p[0]].map(|v| f32::from(v) / 255.0))).collect();
        let (sw, sh) = (w.min(40), h.min(30));
        let mut soft = vec![[0.0f32; 3]; sw * sh];
        for (i, to) in soft.iter_mut().enumerate() {
            let (x, y) = (i % sw, i / sw);
            let (x0, x1, y0, y1) = (x * w / sw, ((x + 1) * w / sw).max(x * w / sw + 1), y * h / sh, ((y + 1) * h / sh).max(y * h / sh + 1));
            let mut n = 0.0;
            for yy in y0..y1.min(h) {
                for p in &px[yy * w + x0..yy * w + x1.min(w)] {
                    (0..3).for_each(|c| to[c] += p[c]);
                    n += 1.0;
                }
            }
            *to = to.map(|v| v / f32::max(n, 1.0));
        }
        for _ in 0..2 {
            let was = soft.clone();
            for (i, to) in soft.iter_mut().enumerate() {
                let (x, y) = (i % sw, i / sw);
                let mut sum = [0.0f32; 3];
                for (dx, dy) in (0..9).map(|n| (n % 3, n / 3)) {
                    let (xx, yy) = ((x + dx).saturating_sub(1).min(sw - 1), (y + dy).saturating_sub(1).min(sh - 1));
                    (0..3).for_each(|c| sum[c] += was[yy * sw + xx][c] / 9.0);
                }
                *to = sum;
            }
        }
        Negative { w, h, px, sw, sh, soft }
    }

    fn look(px: &[V], w: usize, h: usize, x: f32, y: f32) -> V {
        let (x, y) = ((x * w as f32 - 0.5).clamp(0.0, (w - 1) as f32), (y * h as f32 - 0.5).clamp(0.0, (h - 1) as f32));
        let (ix, iy) = (x as usize, y as usize);
        let (fx, fy) = (x - ix as f32, y - iy as f32);
        let (jx, jy) = ((ix + 1).min(w - 1), (iy + 1).min(h - 1));
        let (a, b, c, d) = (px[iy * w + ix], px[iy * w + jx], px[jy * w + ix], px[jy * w + jx]);
        std::array::from_fn(|i| {
            let top = a[i] + (b[i] - a[i]) * fx;
            top + (c[i] + (d[i] - c[i]) * fx - top) * fy
        })
    }

    /// The picture at (`x`, `y`), each 0 to 1.
    fn at(&self, x: f32, y: f32) -> V {
        Negative::look(&self.px, self.w, self.h, x, y)
    }

    fn soft(&self, x: f32, y: f32) -> V {
        Negative::look(&self.soft, self.sw, self.sh, x, y)
    }
}

fn light(c: V) -> f32 {
    c[0] * 0.30 + c[1] * 0.59 + c[2] * 0.11
}

/// How far a place is outside a box with round corners, or inside it: less than 0.
fn boxed((x, y): P, (hw, hh): P, r: f32) -> f32 {
    let (dx, dy) = (x.abs() - hw + r, y.abs() - hh + r);
    let (ox, oy) = (dx.max(0.0), dy.max(0.0));
    (ox * ox + oy * oy).sqrt() + dx.max(dy).min(0.0) - r
}

/// A spot of something on old paper: where, how big, and how much.
#[derive(Clone, Copy)]
struct Spot {
    at: P,
    r: f32,
    much: f32,
}

/// What a print's made by, a row at a time.
struct Recipe {
    kind: Kind,
    negative: Negative,
    /// What's written on it, and the same out of focus, 0 to 1 for each of its pixels.
    written: Vec<f32>,
    halo: Vec<f32>,
    spots: Vec<Spot>,
    /// How it takes light: what it makes of so much of it.
    tone: Curve,
    who: u32,
    w: usize,
    h: usize,
    fine: f32,
    small: bool,
}

/// A figure as a camera's back shines it onto the film: seven bars. A capital's 1 tall.
fn bars(text: &str) -> Path {
    const LIT: [u8; 10] = [0b1110111, 0b0100100, 0b1011101, 0b1101101, 0b0101110, 0b1101011, 0b1111011, 0b0100101, 0b1111111, 0b1101111];
    let mut all = Path::default();
    let mut pen = 0.0;
    let lean = Map([1.0, -0.10, 0.10, 0.0, 1.0, 0.0]);
    for c in text.chars() {
        if c == ':' {
            for y in [0.27, 0.65] {
                all = all.and(Path::rect(pen + 0.04, y, 0.12, 0.12).moved(&lean));
            }
            pen += 0.29;
            continue;
        }
        let Some(lit) = c.to_digit(10).and_then(|d| LIT.get(d as usize)) else { continue };
        let across = |y: f32| Path::of(vec![(0.09, y), (0.14, y - 0.055), (0.42, y - 0.055), (0.47, y), (0.42, y + 0.055), (0.14, y + 0.055)]);
        let down = |x: f32, y: f32| Path::of(vec![(x, y + 0.03), (x + 0.055, y + 0.08), (x + 0.055, y + 0.37), (x, y + 0.42), (x - 0.055, y + 0.37), (x - 0.055, y + 0.08)]);
        let seven = [across(0.055), down(0.055, 0.055), down(0.505, 0.055), across(0.5), down(0.055, 0.5), down(0.505, 0.5), across(0.945)];
        for (i, bar) in seven.into_iter().enumerate() {
            // Top, the two uprights over the middle, the middle, the two under it, and the foot: from the least bit up.
            if lit >> i & 1 == 1 {
                all = all.and(bar.moved(&Map::shift(pen, 0.0)).moved(&lean));
            }
        }
        pen += 0.70;
    }
    all
}

/// A time in the song, as anybody'd write it.
fn clock(at: f32) -> String {
    let s = at.clamp(0.0, 359_999.0) as u32;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

impl Recipe {
    fn new(kind: Kind, still: &Sheet, at: f32, who: u32, scale: f32, small: bool) -> Recipe {
        let (pw, ph) = kind.size();
        let fine = kind.fine() * scale;
        let (w, h) = ((pw * fine).round().max(4.0) as usize + 2 * ROUND, (ph * fine).round().max(4.0) as usize + 2 * ROUND);
        let mut written = Vec::new();
        if !small {
            let mut s = Stage::new(w, h);
            // From the print's own units, about its middle, to that stage's.
            let k = 1.0 / s.k;
            let to = Map::scale(fine * k, fine * k).then(Map::shift(w as f32 / 2.0 * k, h as f32 / 2.0 * k));
            let text = clock(at);
            let path = match kind {
                Kind::Glossy => {
                    let path = bars(&text);
                    let wide = path.bounds()[2];
                    Some(path.moved(&put(111.0 - wide * 23.0, 60.0, 23.0, 0.0)))
                }
                Kind::Instant => {
                    let word = word(&PEN, &text, 0.02);
                    let cap = (120.0 / word.wide.max(0.1)).min(23.0);
                    Some(word.path().moved(&put(-word.wide * cap / 2.0 - 4.0, 85.0, cap, -0.045)))
                }
                Kind::Faded => {
                    let word = word(&MARGIN, &text, 0.10);
                    Some(word.path().moved(&put(125.5, -word.wide * 6.5, 13.0, PI / 2.0)))
                }
                Kind::Silver => {
                    let word = word(&NEGATIVE, &text, 0.02);
                    let cap = (96.0 / word.wide.max(0.1)).min(24.0);
                    Some(word.path().moved(&put(104.0 - word.wide * cap, 46.0, cap, -0.05)))
                }
                Kind::Card => {
                    let lines = lines(at).into_iter().map(|(path, wide, cap, y)| path.moved(&put(-wide * cap / 2.0, y, cap, 0.0)));
                    // And whose studio it was, pressed into a corner that's still there.
                    let left = if lost(who).1 < 0.0 && lost(who).0 < 0.0 { 154.0 - 15.0 * look::WIDE } else { -154.0 };
                    let studio = look::logo().all.moved(&put(left, -130.0, 15.0, 0.0));
                    Some(lines.fold(studio, Path::and))
                }
            };
            if let Some(path) = path {
                s.fill(&path, &to, [255; 3]);
                written = s.pixels().as_chunks::<4>().0.iter().map(|p| f32::from(p[1]) / 255.0).collect();
            }
        }
        let halo = if matches!(kind, Kind::Glossy | Kind::Silver) && !written.is_empty() { glowing(&written, w, h) } else { Vec::new() };
        let n = match kind {
            Kind::Card if !small => 46,
            Kind::Silver if !small => 22,
            _ => 0,
        };
        let spots = (0..n).map(|i| {
            let of = |k: u32| chance(who ^ i, 900 + k);
            Spot { at: ((of(1) - 0.5) * pw, (of(2) - 0.5) * ph), r: 1.2 + 9.0 * of(3).powi(4), much: 0.25 + 0.6 * of(4) }
        });
        let tone = match kind {
            Kind::Glossy => Curve::new(4.0, |v| 1.0 - (-1.75 * v.powf(1.22)).exp()),
            Kind::Instant => Curve::new(1.0, |v| smooth(v) * 0.55 + v * 0.45),
            Kind::Faded => Curve::new(1.0, |v| v.powf(0.85)),
            Kind::Silver => Curve::new(1.0, |v| lerp(v.powf(0.80) * 1.22, smooth(v.powf(0.80) * 1.22), 0.6)),
            Kind::Card => Curve::new(1.0, |v| { let v = (v.powf(0.74) * 1.20).min(1.0); lerp(v, smooth(v), 0.55) }),
        };
        Recipe { kind, negative: Negative::new(still), written, halo, spots: spots.collect(), tone, who, w, h, fine, small }
    }

    /// Row `y` of it.
    fn row(&self, y: usize, to: &mut [[u8; 4]]) {
        let v = (y as f32 + 0.5 - self.h as f32 / 2.0) / self.fine;
        let spots: Vec<Spot> = self.spots.iter().filter(|s| (v - s.at.1).abs() <= s.r * 1.6).copied().collect();
        for (x, p) in to.iter_mut().enumerate() {
            let u = (x as f32 + 0.5 - self.w as f32 / 2.0) / self.fine;
            let (c, a) = self.dot((u, v), (x, y), &spots);
            if a <= 0.0 {
                *p = [0; 4];
                continue;
            }
            // Less than a step more or less, for a slow change not to show its steps.
            let dither = (((x * 7 + y * 13) & 15) as f32 + 0.5) / 16.0;
            let [r, g, b] = c.map(|v| (v.clamp(0.0, 1.0) * a * 254.0 + dither) as u8);
            *p = [b, g, r, (a * 255.0 + 0.5) as u8];
        }
    }

    /// What color it is at a place, in its own units and in its pixels, and how much of it there is.
    fn dot(&self, at: P, (x, y): (usize, usize), spots: &[Spot]) -> (V, f32) {
        let (pw, ph) = self.kind.size();
        let half = (pw / 2.0, ph / 2.0);
        let cover = |d: f32| (0.5 - d * self.fine).clamp(0.0, 1.0);
        let [l, top, w, h] = self.kind.window();
        // Where in its picture that is; and where in the still, which it's as much of as fits.
        let (px, py) = ((at.0 - l) / w, (at.1 - top) / h);
        let still = self.negative.w as f32 / self.negative.h as f32;
        let (sx, sy) = if w / h < still { (0.5 + (px - 0.5) * (w / h) / still, py) } else { (px, 0.5 + (py - 0.5) * still / (w / h)) };
        let mark = self.written.get(y * self.w + x).copied().unwrap_or(0.0);
        let g = if self.small { 0.0 } else { grain(x, y) };
        match self.kind {
            Kind::Glossy => {
                let a = cover(boxed(at, half, 1.5));
                if a <= 0.0 {
                    return ([0.0; 3], 0.0);
                }
                let inside = cover(boxed((at.0 - (l + w / 2.0), at.1 - (top + h / 2.0)), (w / 2.0, h / 2.0), 0.0));
                let paper = [0.965, 0.962, 0.95].map(|v| v + g * 0.006);
                if inside <= 0.0 {
                    return (paper, a);
                }
                (blend(paper, self.glossy(sx, sy, (px, py), g, mark, self.halo.get(y * self.w + x).copied().unwrap_or(0.0)), inside), a)
            }
            Kind::Instant => {
                let a = cover(boxed(at, half, 5.0));
                if a <= 0.0 {
                    return ([0.0; 3], 0.0);
                }
                self.instant(at, (sx, sy), (px, py), cover, (g, mark, a))
            }
            Kind::Faded => {
                let a = cover(boxed(at, half, 15.0));
                if a <= 0.0 {
                    return ([0.0; 3], 0.0);
                }
                self.faded(at, (sx, sy), (px, py), cover, (g, mark, a))
            }
            Kind::Silver => self.silver(at, (sx, sy), (px, py), cover, (x, y), (mark, spots)),
            Kind::Card => self.card(at, (sx, sy), cover, (x, y), spots),
        }
    }

    /// One hour's service, and a flash an arm's length from everybody's face.
    fn glossy(&self, sx: f32, sy: f32, (px, py): P, g: f32, mark: f32, halo: f32) -> V {
        let c = self.negative.at(sx, sy);
        let soft = self.negative.soft(sx, sy);
        let (dx, dy) = ((px - 0.47) * 1.25, (py - 0.55) * 1.05);
        let r = dx * dx + dy * dy;
        let flash = 0.54 + 1.55 * (-r * 7.5).exp();
        let c: V = std::array::from_fn(|i| {
            let v = c[i] + (c[i] - soft[i]) * 0.30;
            // Up into the shoulder, and a glow round whatever's burnt out.
            let v = v.max(0.0) * flash + (soft[i] * flash - 0.8).max(0.0) * 0.5;
            self.tone.at(v)
        });
        let l = light(c);
        let c = blend([l; 3], c, 1.18);
        // The far wall's gone, as it does: to a black with some green in it.
        let c = [c[0] * 1.03, c[1] * 0.99 + 0.012, c[2] * 0.93 + 0.022].map(|v| v + g * 0.035);
        // Often somebody's thumb, in from the corner: burnt out by the flash but for its edge.
        let c = if self.who % 5 < 3 && !self.small {
            let x = if self.who / 5 % 3 == 0 { 1.0 - px } else { px } * 1.49;
            let (dx, dy) = (x + 0.02, py + 0.10);
            let (on, off) = (dx * 0.80 + dy * 0.60, dy * 0.80 - dx * 0.60);
            let d = (on * on * 0.62 + off * off * (1.0 + 0.5 * off.max(0.0))).sqrt() - 0.335;
            let skin = blend([0.66, 0.13, 0.07], [0.99, 0.56, 0.40], step(-d, -0.03, 0.11));
            let skin = blend(skin, [1.0, 0.80, 0.68], step(-d, 0.08, 0.30));
            blend(c, skin.map(|v| v + g * 0.02), step(-d, -0.045, 0.040) * 0.97)
        } else {
            c
        };
        // The time glows into the film round it, and there's nothing so light that it can't be read on.
        let round = (halo * 3.2).min(1.0);
        let c: V = std::array::from_fn(|i| 1.0 - (1.0 - c[i].clamp(0.0, 1.0) * (1.0 - round * [0.62, 0.90, 0.96][i])) * (1.0 - [0.62, 0.10, 0.0][i] * round));
        blend(c, [1.0, 0.58, 0.18], (mark * 1.1).min(1.0))
    }

    /// Out of the front of the camera, and shaken, which never did it any good.
    fn instant(&self, at: P, (sx, sy): P, (px, py): P, cover: impl Fn(f32) -> f32, (g, mark, a): (f32, f32, f32)) -> (V, f32) {
        let (pw, ph) = self.kind.size();
        let [l, top, w, h] = self.kind.window();
        // A plastic frame that's gone a little yellow, grubbiest where it's been held.
        let held = cloud(at.0 + 300.0, at.1 + 90.0, 210.0);
        let edge = (-boxed(at, (pw / 2.0, ph / 2.0), 5.0)).clamp(0.0, 3.0) / 3.0;
        let frame = blend([0.945, 0.925, 0.86], [0.85, 0.80, 0.69], (held - 0.45).max(0.0) * 0.8 + (at.1 / ph + 0.2).max(0.0) * 0.12).map(|v| v * (0.93 + 0.07 * edge) + g * 0.012);
        let d = boxed((at.0 - (l + w / 2.0), at.1 - (top + h / 2.0)), (w / 2.0, h / 2.0), 2.0);
        let inside = cover(d);
        let frame = blend(frame, [0.10, 0.12, 0.26], mark * (0.80 + 0.16 * held));
        if inside <= 0.0 {
            // The lip round the window, which the light catches on its far sides.
            let lip = (1.0 - d / 1.6).clamp(0.0, 1.0);
            let lit = if at.1 > top + h || at.0 > l + w { 0.10 } else { -0.16 };
            return (frame.map(|v| v + lip * lit), a);
        }
        let c = blend(self.negative.at(sx, sy), self.negative.soft(sx, sy), 0.30);
        let light = light(c);
        // Its greens went first, then its blacks; what's left is cream and a sort of blue.
        let green = (c[1] - c[0].max(c[2])).max(0.0);
        let c = blend(c, [light; 3], 0.30 + (green * 2.2).min(0.55));
        let k = |v: f32| self.tone.at(v);
        let c = [0.175 + 0.80 * k(c[0]), 0.195 + 0.70 * k(c[1]), 0.245 + 0.50 * k(c[2])];
        let c = blend(c, [0.90, 0.80, 0.52], (light - 0.25).max(0.0) * 0.38);
        // Darker into its corners; and the jelly never got to the top edge.
        let (dx, dy) = (px - 0.5, py - 0.5);
        let c = c.map(|v| v * (1.08 - 0.62 * (dx * dx + dy * dy)));
        let missed = 0.055 + 0.075 * cloud(at.0 * 1.4 + (self.who % 97) as f32, 40.0, 90.0) - py;
        let c = blend(c, [0.93, 0.80, 0.55], step(missed, 0.0, 0.035) * 0.85);
        let c = blend(c, [0.42, 0.20, 0.10], (1.0 - (missed / 0.014).abs()).max(0.0) * 0.5);
        // It's under a window: the frame's shadow's on it.
        let deep = (-d / 4.0).min(1.0);
        let shade = if px * w < 4.5 || py * h < 5.5 { 0.62 + 0.38 * deep } else { 1.0 };
        (blend(frame, c.map(|v| v * shade + g * 0.018), inside), a)
    }

    /// Drugstore color, thirty summers on a windowsill: only the orange stayed.
    fn faded(&self, at: P, (sx, sy): P, (px, py): P, cover: impl Fn(f32) -> f32, (g, mark, a): (f32, f32, f32)) -> (V, f32) {
        let [l, top, w, h] = self.kind.window();
        let old = cloud(at.0 + 210.0, at.1 + 400.0, 300.0);
        let paper = blend([0.95, 0.90, 0.78], [0.88, 0.77, 0.58], old * 0.7).map(|v| v + g * 0.012);
        let paper = blend(paper, [0.46, 0.33, 0.24], mark * 0.9);
        let inside = cover(boxed((at.0 - (l + w / 2.0), at.1 - (top + h / 2.0)), (w / 2.0, h / 2.0), 9.0));
        if inside <= 0.0 {
            return (paper, a);
        }
        let c = blend(self.negative.at(sx, sy), self.negative.soft(sx, sy), 0.18);
        let l = light(c);
        let c = blend(c, [l; 3], 0.38);
        let k = |v: f32| self.tone.at(v);
        let c = [0.34 + 0.66 * k(c[0]), 0.13 + 0.66 * k(c[1]), 0.07 + 0.36 * k(c[2])];
        // Yellower and paler from the sides in, and a leak where the back of the camera didn't shut.
        let side = (px.min(1.0 - px) * 1.3).min(py.min(1.0 - py));
        let c = blend(c, [0.98, 0.80, 0.48], (1.0 - side / 0.20).max(0.0).powi(2) * 0.42);
        let from = 0.10 + 0.72 * chance(self.who, 71);
        let leak = (1.0 - ((px - from - (py - 0.5) * 0.22) / (0.07 + 0.10 * py)).abs()).max(0.0);
        let c: V = std::array::from_fn(|i| 1.0 - (1.0 - c[i].min(1.0)) * (1.0 - [0.85, 0.34, 0.05][i] * smooth(leak) * (0.35 + 0.5 * py)));
        // Silk finish: a mesh of tiny cushions, which was the best there was.
        let weave = if self.small { 0.0 } else { ((at.0 + at.1) * 1.7).sin() * ((at.0 - at.1) * 1.7).sin() * 0.030 };
        (blend(paper, c.map(|v| v + weave + g * 0.028), inside), a)
    }

    /// Black and white, cut with the wavy knife. It's gone to silver where it's darkest, and somebody's bent the corner.
    fn silver(&self, at: P, (sx, sy): P, (px, py): P, cover: impl Fn(f32) -> f32, (x, y): (usize, usize), (mark, spots): (f32, &[Spot])) -> (V, f32) {
        let (pw, ph) = self.kind.size();
        let [l, top, w, h] = self.kind.window();
        // How far along the nearest edge it is says where in a wave it's cut.
        let (ex, ey) = (pw / 2.0 - at.0.abs(), ph / 2.0 - at.1.abs());
        let (along, which) = if ex < ey { (at.1, at.0.signum() * 31.0) } else { (at.0, at.1.signum() * 77.0) };
        let pitch = if self.small { 40.0 } else { 7.2 };
        let wave = if ex.min(ey) > 9.0 { 0.0 } else { (along / pitch * PI).sin().abs() * 2.9 + (cloud(along * 3.0 + which, which, 100.0) - 0.5) * 2.4 };
        let a = cover(boxed(at, (pw / 2.0 - 1.0, ph / 2.0 - 1.0), 2.0) + wave - 1.0);
        if a <= 0.0 {
            return ([0.0; 3], 0.0);
        }
        let g = if self.small { 0.0 } else { grain(x, y) };
        let paper = blend([0.93, 0.915, 0.87], [0.80, 0.76, 0.68], cloud(at.0 + 90.0, at.1 + 210.0, 190.0) * 0.55).map(|v| v + g * 0.02);
        let inside = cover(boxed((at.0 - (l + w / 2.0), at.1 - (top + h / 2.0)), (w / 2.0, h / 2.0), 0.5));
        let mut c = paper;
        if inside > 0.0 {
            let c0 = self.negative.at(sx, sy);
            let soft = self.negative.soft(sx, sy);
            // A film that couldn't see red: whatever was, is dark.
            let of = |c: V| c[0] * 0.12 + c[1] * 0.50 + c[2] * 0.38;
            let v = of(c0) + (of(c0) - of(soft)) * 0.45;
            let v = self.tone.at(v - 0.03);
            let speck = if self.small { 0.0 } else { clumps(x as f32 * 0.62, y as f32 * 0.62) * 0.105 * (1.1 - (v - 0.45).abs()) };
            let v = (v + speck).clamp(0.0, 1.0);
            c = blend([0.085, 0.080, 0.078], [0.945, 0.935, 0.895], v);
            let side = (px.min(1.0 - px)).min(py.min(1.0 - py));
            let mirror = (1.0 - side / 0.16).max(0.0) * (1.0 - v) * cloud(at.0 + 11.0, at.1 + 59.0, 120.0);
            c = blend(c, [0.62, 0.68, 0.78], mirror * 0.62);
            // Down the film, where it was wound on too fast.
            for i in 0..3u32 {
                let at = chance(self.who + i, 81) + py * 0.012;
                let thin = 1.0 - ((px - at) * w * 1.3).abs();
                if thin > 0.0 && cloud(py * 400.0, i as f32 * 90.0, 200.0) > 0.42 {
                    c = blend(c, [0.9, 0.9, 0.87], thin * 0.35);
                }
            }
            c = blend(paper, c, inside);
            let halo = self.halo.get(y * self.w + x).copied().unwrap_or(0.0);
            c = c.map(|v| v * (1.0 - (halo * 1.7).min(0.72)));
            c = blend(c, [0.98, 0.975, 0.95], mark);
        }
        c = spotted(c, at, spots, [0.60, 0.42, 0.24], 0.45);
        // The corner that was bent, and the line it's left: the picture's come off it.
        let bend = (at.0 + pw / 2.0) + (at.1 + ph / 2.0) * 0.8 - 47.0 + (cloud(at.0 * 3.0, at.1 * 3.0, 90.0) - 0.5) * 3.0;
        if !self.small {
            c = blend(c, [0.96, 0.94, 0.88], (1.0 - bend.abs() / 1.3).clamp(0.0, 1.0) * 0.85);
            c = c.map(|v| v * (1.0 - 0.22 * (1.0 - (bend - 2.5).abs() / 3.5).clamp(0.0, 1.0)) + if bend < 0.0 { 0.035 } else { 0.0 });
        }
        (c, a)
    }

    /// The oldest there is: an oval in brown, on card with a gold line round it, by appointment.
    fn card(&self, at: P, (sx, sy): P, cover: impl Fn(f32) -> f32, (x, y): (usize, usize), spots: &[Spot]) -> (V, f32) {
        let (pw, ph) = self.kind.size();
        let [l, top, w, h] = self.kind.window();
        let g = if self.small { 0.0 } else { grain(x, y) };
        // Its corners are worn round, and one of them's gone, along with what was on it.
        let rough = if self.small { 0.0 } else { (cloud(at.0 * 4.0, at.1 * 4.0, 110.0) - 0.5) * 2.0 };
        let lost = lost(self.who);
        let chip = if self.small { -19.0 } else { (at.0 * lost.0 - pw / 2.0) * 0.62 + (at.1 * lost.1 - ph / 2.0) * 0.78 + 21.0 + (cloud(at.0 * 2.0, at.1 * 2.0, 60.0) - 0.5) * 7.0 + rough * 1.6 };
        let d = (boxed(at, (pw / 2.0 - 1.0, ph / 2.0 - 1.0), 7.0) + (rough - 0.4).max(-0.4) * 0.45).max(chip * 0.8);
        let a = cover(d);
        if a <= 0.0 {
            return ([0.0; 3], 0.0);
        }
        // Board, the color of nothing in particular: paler where the sun's had it, and a hair in it here and there.
        let old = cloud(at.0 + 300.0, at.1 + 300.0, 420.0);
        let pebble = if self.small { 0.5 } else { clumps(at.0 * 0.9 + 400.0, at.1 * 0.9 + 400.0) * 0.5 + 0.5 };
        let hair = if self.small { 0.0 } else { (1.0 - (cloud(at.0 * 5.0 + 31.0, at.1 * 2.0, 230.0) - 0.5).abs() * 46.0).max(0.0) + (1.0 - (cloud(at.0 * 1.6 + 77.0, at.1 * 5.0, 210.0) - 0.42).abs() * 50.0).max(0.0) };
        let mut c = blend([0.335, 0.232, 0.150], [0.505, 0.378, 0.258], (old * 1.5 - 0.25).clamp(0.0, 1.0)).map(|v| v * (0.93 + 0.14 * pebble) + g * 0.026 + hair * 0.035);
        // A gold line all the way round, and a thin one inside it, rubbed off where it's been held.
        for (inset, thick, much) in if self.small { [(14.0, 6.0, 0.60), (14.0, 0.0, 0.0)] } else { [(9.5, 1.9, 0.92), (14.5, 0.8, 0.80)] } {
            let line = boxed(at, (pw / 2.0 - inset, ph / 2.0 - inset), 4.0).abs() - thick / 2.0;
            if line < 1.0 {
                let rubbed = if self.small { 1.0 } else { lerp(0.12, 1.0, step(cloud(at.0 + 13.0, at.1, 160.0) + rough * 0.05, 0.28, 0.46)) };
                c = blend(c, [0.90, 0.75, 0.45], (0.5 - line * self.fine).clamp(0.0, 1.0) * rubbed * much);
            }
        }
        // Its cut edge catches the lamp on one side and not on the other; it's back to pulp at the corners, where it's been knocked, and where
        // the corner that's gone came away, a layer at a time.
        if !self.small {
            let far_side = pw / 2.0 - at.0 < 4.0 || ph / 2.0 - at.1 < 4.0;
            c = blend(c, if far_side { [0.200, 0.128, 0.078] } else { [0.700, 0.560, 0.365] }, step(-d, 2.0, 0.8) * 0.8);
            let corner = (at.0.abs() / (pw / 2.0)).powi(8) * (at.1.abs() / (ph / 2.0)).powi(8);
            let knocked = step(cloud(at.0 * 1.3 + 50.0, at.1 * 1.3 + 9.0, 130.0) + rough * 0.10, 0.56, 0.66);
            let worn = step(-d + rough * 1.4, 11.0, 1.0) * corner * 1.2 + step(-d + rough * 1.2, 3.4, 1.4) * knocked;
            c = blend(c, [0.800, 0.690, 0.510].map(|v| v + g * 0.05), worn.min(1.0) * 0.88);
            let torn = -chip + rough * 2.2 + (cloud(at.0 * 3.0 + 60.0, at.1 * 3.0, 70.0) - 0.5) * 6.0;
            if torn < 13.0 {
                let layer = if torn < 6.0 { [0.870, 0.780, 0.600] } else { [0.690, 0.560, 0.390] };
                let edge = 1.0 - 0.45 * (1.0 - (torn - 6.6).abs() / 1.1).max(0.0);
                c = blend(c, layer.map(|v| (v + g * 0.07 + rough * 0.03) * edge), step(torn, 11.6, 10.4));
            }
        }
        // The oval: pressed into the card, with a lip round it that the lamp's on one side of.
        let (ox, oy) = ((at.0 - (l + w / 2.0)) / (w / 2.0), (at.1 - (top + h / 2.0)) / (h / 2.0));
        let r = (ox * ox + oy * oy).sqrt().max(1e-4);
        let (gx, gy) = (ox / (w / 2.0), oy / (h / 2.0));
        let slope = (gx * gx + gy * gy).sqrt() / r;
        let out = (r - 1.0) / slope.max(1e-6);
        let lip = 8.0;
        let inside = cover(out);
        if out > 0.0 && out < lip {
            let n = (ox / (w / 2.0) / (slope * r), oy / (h / 2.0) / (slope * r));
            let to_lamp = -(n.0 * 0.60 + n.1 * 0.80);
            // Up from the card, over, and down into the picture.
            let k = (out / lip * TAU).sin() * 1.25 * to_lamp;
            c = c.map(|v| (v * (1.0 - 0.70 * k.max(0.0)) + 0.30 * (-k).max(0.0)).max(0.0));
            let gilt = (0.5 - ((out - 1.6).abs() - 0.7) * self.fine).clamp(0.0, 1.0);
            c = blend(c, [0.90, 0.75, 0.45], gilt * 0.8);
        }
        // The title's pressed in too, and the studio's name: their sides away from the lamp are lit, and the ones by it aren't.
        if at.1 > top + h || at.1 < top + 26.0 && inside <= 0.0 {
            let mark = |dx: isize, dy: isize| self.written.get((y as isize + dy) as usize * self.w + (x as isize + dx) as usize).copied().unwrap_or(0.0);
            let slope = mark(-1, -1) + mark(-2, -2) * 0.6 - mark(1, 1) - mark(2, 2) * 0.6;
            c = c.map(|v| v * (1.0 - 0.16 * mark(0, 0)) * (1.0 + 0.46 * slope.max(-1.0)));
            // There was gold in it once, and in places there is.
            let left = step(cloud(at.0 * 1.2 + 140.0, at.1 * 2.0 + 60.0, 120.0) + rough * 0.12, 0.34, 0.62);
            c = blend(c, [0.76, 0.61, 0.36], mark(0, 0) * left * 0.62);
        }
        if inside > 0.0 {
            c = blend(c, self.sepia((sx, sy), r, at, (x, y), g), inside);
        }
        c = spotted(c, at, spots, [0.50, 0.33, 0.19], 0.85);
        // A damp stain, with a dark line at its edge.
        if !self.small {
            let tide = (at.0 * -lost.0 + pw * 0.5) * 0.50 + (at.1 * -lost.1 + ph * 0.5) * 0.86 - 78.0 - 46.0 * chance(self.who, 83) + (cloud(at.0 + 20.0, at.1 + 330.0, 330.0) - 0.5) * 90.0 + rough * 1.2;
            let line = if tide < 0.0 { (1.0 + tide / 1.8).max(0.0) } else { (1.0 - tide / 13.0).max(0.0).powi(2) * 0.75 };
            c = blend(c, [c[0] * 0.60, c[1] * 0.50, c[2] * 0.42], (line + if tide > 0.0 { 0.16 } else { 0.0 }).min(1.0) * 0.80);
        }
        (c, a)
    }

    fn sepia(&self, (sx, sy): P, r: f32, at: P, (x, y): (usize, usize), g: f32) -> V {
        let c = self.negative.at(sx, sy);
        let soft = self.negative.soft(sx, sy);
        // Sharp in the middle and nowhere else, as its lens was.
        let blur = step(r, 0.35, 1.05) * 0.75;
        let of = |c: V| c[0] * 0.16 + c[1] * 0.50 + c[2] * 0.34;
        let v = lerp(of(c) + (of(c) - of(soft)) * 0.25, of(soft), blur);
        let v = self.tone.at(v - 0.03);
        let speck = if self.small { 0.0 } else { clumps(x as f32 * 0.5, y as f32 * 0.5) * 0.06 + g * 0.025 };
        // It fades to paper at its edge.
        let fade = step(r, 0.62, 1.02);
        let v = (lerp(v, 0.86, fade * 0.80) + speck).clamp(0.0, 1.0);
        let tone: &[(f32, V)] = &[(0.0, [0.130, 0.070, 0.035]), (0.35, [0.400, 0.245, 0.130]), (0.70, [0.745, 0.565, 0.350]), (1.0, [0.965, 0.860, 0.670])];
        let mut c = tone.windows(2).find(|two| v <= two[1].0).map_or(tone[3].1, |two| blend(two[0].1, two[1].1, (v - two[0].0) / (two[1].0 - two[0].0)));
        if !self.small {
            // The varnish has crazed: where two clouds are as high as each other there's a line.
            let craze = (cloud(at.0 * 2.0 + 40.0, at.1 * 2.0, 128.0) - cloud(at.0 * 2.0 + 90.0, at.1 * 2.0 + 60.0, 128.0)).abs();
            c = blend(c, [0.36, 0.22, 0.12], (1.0 - craze / 0.012).max(0.0) * 0.30);
        }
        c
    }
}

/// What damp does: brown spots, darker round their rims.
fn spotted(mut c: V, at: P, spots: &[Spot], rust: V, most: f32) -> V {
    for s in spots {
        let (dx, dy) = (at.0 - s.at.0, at.1 - s.at.1);
        if dx.abs() > s.r * 1.6 {
            continue;
        }
        let far = (dx * dx + dy * dy).sqrt() / s.r + (cloud(at.0 * 5.0 + s.at.0, at.1 * 5.0, 100.0) - 0.5) * 0.7;
        let k = step(far, 1.0, 0.72) * (0.55 + 0.45 * step(far, 0.35, 0.85)) * s.much * most;
        c = blend(c, [c[0] * rust[0] * 1.5, c[1] * rust[1] * 1.5, c[2] * rust[2] * 1.5], k.min(1.0));
    }
    c
}

/// Which of the card's corners has gone: never the lower right, where the title ends.
fn lost(who: u32) -> P {
    [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0)][(who / 7 % 3) as usize]
}

/// The light around what's written on a print: worked out only where there's any.
fn glowing(written: &[f32], w: usize, h: usize) -> Vec<f32> {
    let mut all = vec![0.0; w * h];
    let (mut x0, mut x1, mut y0, mut y1) = (w, 0, h, 0);
    for (i, _) in written.iter().enumerate().take(w * h).filter(|(_, v)| **v > 0.0) {
        (x0, x1, y0, y1) = (x0.min(i % w), x1.max(i % w + 1), y0.min(i / w), y1.max(i / w + 1));
    }
    if x0 >= x1 {
        return all;
    }
    let (x0, x1, y0, y1) = (x0.saturating_sub(16), (x1 + 16).min(w), y0.saturating_sub(16), (y1 + 16).min(h));
    let (wide, high) = (x1 - x0, y1 - y0);
    let part: Vec<f32> = written.chunks_exact(w).take(y1).skip(y0).flat_map(|row| &row[x0..x1]).copied().collect();
    let part = spread(&spread(&part, wide, high, 3), wide, high, 4);
    for (to, from) in all.chunks_exact_mut(w).skip(y0).zip(part.chunks_exact(wide)) {
        to[x0..x1].copy_from_slice(from);
    }
    all
}

/// A box blur of `r` pixels, each way.
fn spread(from: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    let line = |get: &dyn Fn(usize) -> f32, n: usize| -> Vec<f32> {
        let mut sum: f32 = (0..=r.min(n - 1)).map(get).sum();
        (0..n)
            .map(|i| {
                let now = sum / (2 * r + 1) as f32;
                sum += if i + r + 1 < n { get(i + r + 1) } else { 0.0 };
                sum -= if i >= r { get(i - r) } else { 0.0 };
                now
            })
            .collect()
    };
    if w == 0 || h == 0 || from.len() < w * h {
        return from.to_vec();
    }
    let across: Vec<f32> = (0..h).flat_map(|y| line(&|x| from[y * w + x], w)).collect();
    let mut out = vec![0.0; w * h];
    for x in 0..w {
        for (y, v) in line(&|y| across[y * w + x], h).into_iter().enumerate() {
            out[y * w + x] = v;
        }
    }
    out
}

// --- The page ---------------------------------------------------------------------------------------------------------------------------------

/// The page they fall on: what's lying there still, all of it, and what it was before anything did.
struct Album {
    stage: Stage,
    fine: f32,
    clean: Vec<[u8; 4]>,
    /// Its rows made so far, and how many prints are lying on it.
    rows: usize,
    lying: usize,
    gone: Vec<Ghost>,
}

impl Album {
    fn new(scale: f32, who: u32, mirrored: bool) -> Album {
        let fine = 1.25 * scale;
        let stage = Stage::new(((PAGE[2] * fine) as usize).max(8), ((PAGE[3] * fine) as usize).max(6));
        let gone = [Kind::Glossy, Kind::Instant, Kind::Faded, Kind::Silver].map(|kind| Ghost::new(kind, who, mirrored));
        Album { stage, fine, clean: Vec::new(), rows: 0, lying: 0, gone: gone.to_vec() }
    }

    fn view(&self) -> View {
        let k = self.stage.k;
        View { at: (PAGE[0] + PAGE[2] / 2.0, PAGE[1] + PAGE[3] / 2.0), zoom: self.fine / k, roll: 0.0, mid: (self.stage.w as f32 / 2.0, self.stage.h as f32 / 2.0), k }
    }

    /// So many more of its rows; and whether that's all of them.
    fn more(&mut self, rows: usize, small: bool) -> bool {
        let (w, h) = (self.stage.w, self.stage.h);
        let gone = std::mem::take(&mut self.gone);
        for y in self.rows..(self.rows + rows).min(h) {
            let v = PAGE[1] + (y as f32 + 0.5) / self.fine;
            let Some(row) = self.stage.pixels_mut().as_chunks_mut::<4>().0.get_mut(y * w..(y + 1) * w) else { break };
            for (x, p) in row.iter_mut().enumerate() {
                let u = PAGE[0] + (x as f32 + 0.5) / self.fine;
                let g = if small { 0.0 } else { grain(x, y) };
                let c = black_paper((u, v), g, &gone);
                let dither = (((x * 7 + y * 13) & 15) as f32 + 0.5) / 16.0;
                let [r, g, b] = c.map(|c| (c.clamp(0.0, 1.0) * 254.0 + dither) as u8);
                *p = [b, g, r, 255];
            }
        }
        if self.rows < h && self.rows + rows >= h {
            // Where something was stuck in once, and isn't any more, its corners still are.
            for g in &gone[2..] {
                let m = self.view().map(g.lies.at, g.lies.s, 0.0);
                corners(&mut self.stage, &m, (g.half.0 * 2.0 + 10.0, g.half.1 * 2.0 + 10.0), [1.0; 4], lamp(g.lies.at) * 0.62);
            }
            self.clean = self.stage.pixels().as_chunks::<4>().0.to_vec();
        }
        self.gone = gone;
        self.rows = (self.rows + rows).min(h);
        self.rows == h
    }
}

impl Album {
    /// All of the picture: the page as `view` has it, but for `hole` of it, which something's over.
    fn under(&self, s: &mut Stage, view: &View, hole: Option<[P; 4]>) {
        let (w, k) = (s.w, self.fine);
        let from = (self.stage.pixels().as_chunks::<4>().0, self.stage.w, self.stage.h);
        let at = |x: f32, y: f32| {
            let p = view.back((x, y));
            ((p.0 - PAGE[0]) * k - 0.5, (p.1 - PAGE[1]) * k - 0.5)
        };
        let (o, right) = (at(0.0, 0.0), at(1.0, 0.0));
        let step = [right.0 - o.0, right.1 - o.1, 0.0, 0.0];
        for (y, row) in s.pixels_mut().as_chunks_mut::<4>().0.chunks_exact_mut(w).enumerate() {
            let yc = y as f32 + 0.5;
            let (mut a, mut b) = (f32::MAX, f32::MIN);
            if let Some(four) = hole {
                for i in 0..4 {
                    let (p, q) = (four[i], four[(i + 1) % 4]);
                    if (yc >= p.1) != (yc >= q.1) {
                        let x = p.0 + (yc - p.1) * (q.0 - p.0) / (q.1 - p.1);
                        (a, b) = (a.min(x), b.max(x));
                    }
                }
            }
            let (a, b) = if a < b { (a.clamp(0.0, w as f32) as usize, b.clamp(0.0, w as f32) as usize) } else { (w, w) };
            for (from_x, to_x) in [(0, a), (b, w)] {
                if from_x < to_x {
                    let p = at(from_x as f32 + 0.5, yc);
                    run::<PLAIN>(&mut row[from_x..to_x], from, [p.0, p.1, 0.0, 0.0], step, 1.0);
                }
            }
        }
    }
}

/// Where a picture used to be, on the page: how it lay, and half its size.
#[derive(Clone, Copy)]
struct Ghost {
    lies: Turned,
    half: P,
}

impl Ghost {
    fn new(kind: Kind, who: u32, mirrored: bool) -> Ghost {
        let ((x, y), _) = kind.place(5, mirrored);
        let (w, h) = kind.size();
        let of = |k: u32| chance(who + kind as u32, 300 + k) - 0.5;
        Ghost { lies: Turned::new((x + of(1) * 8.0, y + of(2) * 8.0), of(3) * 0.03), half: (w / 2.0 - 5.0, h / 2.0 - 5.0) }
    }
}

/// Black sugar paper, gone brown where the light's got at it, and not where a picture's been.
fn black_paper((x, y): P, g: f32, gone: &[Ghost]) -> V {
    let old = cloud(x + 200.0, y + 100.0, 380.0);
    let pulp = cloud(x * 3.0, y * 3.0, 150.0) - 0.5;
    let hair = (1.0 - (cloud(x * 2.0 + 31.0, y * 6.0, 210.0) - 0.5).abs() * 55.0).max(0.0) * ((old - 0.4) * 4.0).clamp(0.0, 1.0);
    let mut c = blend([0.198, 0.186, 0.180], [0.312, 0.278, 0.238], old);
    for g in gone {
        let p = g.lies.back((x, y));
        let q = (g.half.0 - p.0.abs(), g.half.1 - p.1.abs());
        let deep = q.0.min(q.1);
        if deep > -3.0 {
            c = blend(c, [0.125, 0.112, 0.108], (0.5 + deep * 0.5).clamp(0.0, 1.0) * 0.78);
            // Four dabs of glue, and what they took of the paper with them.
            let q = (q.0 - 26.0, q.1 - 24.0);
            let near = q.0 * q.0 + q.1 * q.1;
            if near < 220.0 {
                c = blend(c, [0.400, 0.335, 0.255], step(near.sqrt() + (cloud(x * 4.0, y * 4.0, 100.0) - 0.5) * 9.0, 9.0, 6.5) * 0.55);
            }
        }
    }
    let l = lamp((x, y)).powf(1.35);
    c.map(|v| (v + pulp * 0.030 + g * 0.014 + hair * 0.050) * l)
}

/// The four little cream pockets that hold a print by its corners, `there` 0 to 1 each, on something `w` by `h` put by `m`.
fn corners(s: &mut Stage, m: &Map, (w, h): P, there: [f32; 4], lit: f32) {
    for (i, there) in there.into_iter().enumerate() {
        if there <= 0.0 {
            continue;
        }
        let (sx, sy) = (if i == 0 || i == 3 { -1.0 } else { 1.0 }, if i < 2 { -1.0 } else { 1.0 });
        let from = 14.0 * (1.0 - there);
        let (x, y) = (sx * (w / 2.0 + 3.0 + from), sy * (h / 2.0 + 3.0 + from));
        let leg = 24.0;
        let three = |l: f32, inset: f32| Path::of(vec![(x - sx * inset, y - sy * inset), (x - sx * (l + inset), y - sy * inset), (x - sx * inset, y - sy * (l + inset))]);
        let whole = three(leg, 0.0);
        let shade = |c: Rgb, k: f32| c.map(|v| (f32::from(v) * k * lit).min(255.0) as u8);
        s.fill(&whole.moved(&Map::shift(1.8, 2.4)), m, faint([0; 3], 0.42 * there));
        s.fill(&whole, m, faint(shade(CORNER, 1.0), there.min(1.0)));
        // Pressed with a line inside its edge, and a fold where it goes under.
        let line = [(x - sx * leg, y - sy * 0.4), (x - sx * 0.4, y - sy * leg)];
        s.fill(&Path::ribbon(&line, |_| 1.4), m, faint(shade(CORNER, 1.16), there));
        let line = [(x - sx * (leg - 7.0), y - sy * 2.6), (x - sx * 2.6, y - sy * (leg - 7.0))];
        s.fill(&Path::ribbon(&line, |_| 1.1), m, faint(shade(CORNER, 0.72), 0.8 * there));
        s.fill(&three(leg - 12.0, 2.6), m, faint(shade(CORNER, 0.88), 0.5 * there));
    }
}

// --- The evening ------------------------------------------------------------------------------------------------------------------------------

/// One of them, as it's made, and where it is in the evening.
struct Print {
    kind: Kind,
    still: Rc<Sheet>,
    /// How far into the song it was; and when it lands, in seconds from the cut.
    at: f32,
    land: f32,
    recipe: Option<Recipe>,
    pic: Pic,
    rows: usize,
    /// The same at half the size, for while it's moving; and that out of focus, and more so, for near the lens.
    far: Vec<Pic>,
}

impl Print {
    /// Whether there's all of it, and nothing left to make it from.
    fn made(&self) -> bool {
        self.rows > 0 && self.recipe.is_none()
    }

    /// So many more of its rows, or the next thing it needs. All of it, if that's as many as there could be.
    fn more(&mut self, rows: usize, who: u32, scale: f32, small: bool) {
        let all = rows >= usize::MAX / 2;
        if self.made() {
            return;
        }
        if self.recipe.is_none() {
            self.recipe = Some(Recipe::new(self.kind, &self.still, self.at, who, scale, small));
            // That's enough for one picture, if there's another.
            if !all {
                return;
            }
        }
        let Some(recipe) = &self.recipe else { return };
        if self.pic.h == 0 {
            self.pic = Pic::new(recipe.w, recipe.h);
        }
        let (from, to) = (self.rows, (self.rows + rows).min(self.pic.h));
        for y in from..to {
            if let Some(row) = self.pic.px.get_mut(y * self.pic.w..(y + 1) * self.pic.w) {
                recipe.row(y, row);
            }
        }
        self.rows = to;
        if to < self.pic.h || from < to && !all {
            return;
        }
        while !small && self.far.len() < 3 {
            let next = match self.far.as_slice() {
                [] => self.pic.half(),
                [half] => half.softer(),
                [.., soft] => soft.half().softer(),
            };
            self.far.push(next);
            if !all {
                return;
            }
        }
        self.recipe = None;
    }
}

/// How long the crack takes to open, once it's gone all the way.
const OPEN: f32 = 0.72;
/// When the last of it's gone; and before the cut, when it may begin.
const GONE: f32 = 6.6;
const EARLY: f32 = 1.35;
/// How long before it lands the first print's the whole picture: the flash.
const FLASH: f32 = 0.56;
/// And how long it stays that before it drops.
const HOLD: f32 = 0.17;
/// How long the shutter's open.
const SHUTTER: f32 = 1.0 / 60.0;
/// How long after it lands a print's lying still.
const STILL: f32 = 0.48;

/// One showing of it: what's in it, and when.
struct Evening {
    who: u32,
    /// Whether it's laid out the other way round.
    mirrored: bool,
    size: (usize, usize),
    small: bool,
    /// The cut, on the clock that only goes on.
    cut: f64,
    /// How long it is from one of them to the next, and when the crack opens.
    each: f32,
    out: f32,
    prints: Vec<Print>,
    album: Album,
    cracked: Vec<P>,
    title: Vec<(Path, f32, f32, f32)>,
}

impl Evening {
    fn new(s: &Stage, t: f32, news: &News) -> Evening {
        let n = news.stills.len();
        let kinds = Kind::of(n);
        // The oldest and the newest, and what's evenly between them where there are more than there's room for.
        let of = |i: usize| (n - 1) - (i * (n - 1) + (kinds.len() - 1) / 2) / (kinds.len() - 1).max(1);
        let prints = kinds.iter().enumerate().filter_map(|(i, kind)| news.stills.get(if kinds.len() < 2 { 0 } else { of(i) }).map(|(still, at)| Print { kind: *kind, still: still.clone(), at: *at, land: 0.0, recipe: None, pic: Pic::default(), rows: 0, far: Vec::new() }));
        let mirrored = news.chance(0x3a) < 0.5;
        let mut it = Evening { who: news.seed, mirrored, size: (s.w, s.h), small: s.small(), cut: 0.0, each: 0.6, out: 5.7, prints: prints.collect(), album: Album::new(s.k, news.seed, mirrored), cracked: crack(news.seed, s.small()), title: Vec::new() };
        it.timed(t, news);
        it
    }

    /// Whether this is it, still.
    fn is(&self, s: &Stage, news: &News) -> bool {
        let kinds = Kind::of(news.stills.len());
        let same = |p: Option<&Print>, still: Option<&(Rc<Sheet>, f32)>| match (p, still) {
            (Some(p), Some(s)) => Rc::ptr_eq(&p.still, &s.0) && p.at == s.1,
            (None, None) => true,
            _ => false,
        };
        self.who == news.seed && self.size == (s.w, s.h) && self.prints.len() == kinds.len() && same(self.prints.last(), news.stills.first()) && (kinds.len() < 2 || same(self.prints.first(), news.stills.last()))
    }

    /// When each of them lands: on a beat, and all of them in two and a half seconds or so.
    fn timed(&mut self, t: f32, news: &News) {
        self.cut = news.cue.t - f64::from(t);
        let mut beat = if news.beat.is_finite() { news.beat.clamp(0.2, 2.4) } else { 0.5 };
        let far = if news.cue.far.is_finite() { news.cue.far.clamp(0.0, 1.0) } else { 0.0 };
        // A beat that was, on the show's own clock; and none of them longer than there's patience for.
        let was = t - far * beat;
        while beat > 0.72 {
            beat /= 2.0;
        }
        let on = |at: f32| was + ((at - was) / beat).round() * beat;
        let n = self.prints.len().max(2) as f32 - 1.0;
        self.each = beat * ((2.4 / n).min(0.9) / beat + 0.25).floor().max(1.0);
        let first = on(-0.12);
        for (i, p) in self.prints.iter_mut().enumerate() {
            p.land = first + i as f32 * self.each;
        }
        self.out = on(5.62).clamp(5.2, GONE - OPEN - 0.05);
    }

    fn place(&self, kind: Kind) -> (P, f32) {
        let ((x, y), turn) = kind.place(self.prints.len(), self.mirrored);
        // Across from another, its time's far out in its margin: it's further in, where there's a time on it.
        let more = if kind == Kind::Faded && self.prints.len() == 3 && !self.small { 18.0 } else { 0.0 };
        ((if self.mirrored { x - more } else { x + more }, y), turn)
    }

    fn last(&self) -> f32 {
        self.prints.last().map_or(0.0, |p| p.land)
    }

    fn flash(&self) -> f32 {
        self.prints.first().map_or(0.0, |p| p.land) - FLASH
    }

    /// The camera, `t` seconds from the cut.
    fn view(&self, s: &Stage, t: f32) -> View {
        let mut v = View { at: (320.0, 240.0), zoom: 1.0, roll: 0.0, mid: (s.w as f32 / 2.0, s.h as f32 / 2.0), k: s.k };
        // How far down to one of them it goes; how far down it is for all of them, and how near; and in the end, how far down from the middle of the
        // oldest, and how much nearer. When each of them was, the title and the name on the card are to be read, so while the camera's still they're
        // title safe; but a set's seen whole.
        let (down, all, end, nearer) = if s.small() { (0.46, (240.0, 0.93), 2.0, 1.82f32) } else { (0.52, (244.0, 0.91), -4.0, 1.80) };
        let key = |p: &Print| {
            let (at, turn) = self.place(p.kind);
            if p.kind == Kind::Card { ((320.0, all.0), all.1, 0.0) } else { ((lerp(320.0, at.0, if p.kind == Kind::Faded && !s.small() { 0.49 } else { 0.44 }), lerp(240.0, at.1, down)), 1.18, -turn * 0.45) }
        };
        for (i, p) in self.prints.iter().enumerate() {
            let to = key(p);
            // It goes there with the one that's falling, and not before: there's nothing to see there yet.
            let long = (self.each - 0.10).clamp(0.1, 0.52);
            let k = if i == 0 { 1.0 } else { smooth(span(t, p.land - 0.02 - long, long)) };
            v.at = (lerp(v.at.0, to.0.0, k), lerp(v.at.1, to.0.1, k));
            v.zoom = lerp(v.zoom, to.1, k);
            v.roll = lerp(v.roll, to.2, k);
        }
        // In on the oldest: slow to start, and not done when it's over.
        let (at, turn) = self.place(Kind::Card);
        let k = span(t, self.last() + 0.30, GONE - self.last());
        let k = lerp(smooth(k), k, 0.45);
        v.at = (lerp(v.at.0, at.0, k), lerp(v.at.1, at.1 + end, k));
        v.zoom *= nearer.powf(k);
        v.roll -= turn * k;
        // It's on a stand, but the stand's on a table: what lands is felt.
        for p in &self.prints {
            let hard = if p.kind == Kind::Card { 6.5 } else { 2.2 };
            let since = t - p.land;
            if (0.0..0.6).contains(&since) {
                v.at.1 -= hard * rung(since, 9.0, 11.0);
                v.zoom *= 1.0 + 0.0028 * hard * rung(since, 7.0, 10.0);
                v.roll += 0.0009 * hard * (chance(self.who, p.kind as u32) - 0.5) * rung(since, 8.0, 9.0);
            }
        }
        v.at.0 += wiggle(self.who ^ 5, t, 0.5) * 1.2;
        v
    }

    /// How the `i`th of them lies or falls at `t`: none before it's been let go of.
    fn pose(&self, i: usize, t: f32, view: &View) -> Option<Pose> {
        let p = self.prints.get(i)?;
        let kind = p.kind;
        let of = |k: u32| chance(self.who ^ 0x51, k * 8 + kind as u32) - 0.5;
        let ((x, y), turn) = self.place(kind);
        let (x, y, turn) = if kind == Kind::Card { (x, y, turn) } else { (x + of(1) * 10.0, y + of(2) * 8.0, turn + of(3) * 0.05) };
        let (fly, slide, spin) = kind.thrown();
        let since = t - p.land;
        let flat = Pose { at: (x, y), turn, high: 0.0, tilt: (0.0, 0.0), curl: 1.0, flap: 0.0 };
        if since >= STILL {
            return Some(flat);
        }
        // From a hand that's under the picture, a little to the right.
        let (dx, dy) = (x - 350.0, y - 560.0);
        let l = dx.hypot(dy).max(1.0);
        let way = (dx / l, dy / l);
        let left = 1.0 - out(span(since, 0.0, 0.34));
        if i == 0 && kind == Kind::Glossy {
            // It's the whole picture, and then it isn't.
            if t < p.land - FLASH {
                return None;
            }
            let k = span(t, p.land - FLASH + HOLD, FLASH - HOLD);
            let k = k * k * lerp(1.0, k, 0.4);
            let [_, _, w, h] = kind.window();
            let full = (640.0 / w).max(480.0 / h) * (1.06 - 0.03 * span(t, p.land - FLASH, HOLD));
            let high = HIGH * (1.0 - view.zoom / full);
            let on = smooth(k);
            if since < 0.0 {
                let to = (x - way.0 * slide, y - way.1 * slide);
                let tilt = hop(k) * 0.30;
                return Some(Pose { at: (lerp(view.at.0, to.0, on), lerp(view.at.1, to.1, on)), turn: lerp(-view.roll, turn - spin, on), high: high * (1.0 - k) + tilt * 90.0, tilt: (tilt, -tilt * 0.6), curl: k, flap: 0.0 });
            }
        } else if since < -fly {
            return None;
        }
        let k = span(since, -fly, fly);
        // In from past the picture's edge, quick, and slower as it comes down.
        let far = (1.0 - k).powi(2) * 400.0;
        let down = 1.0 - k * k;
        // The edge that's down last comes down after it's landed.
        let tips = 1.0 - span(since, -fly, fly + 0.075).powi(2);
        let (tu, tv, flaps) = match kind {
            Kind::Glossy => (0.25, -0.1, 20.0),
            Kind::Instant => (0.10, -0.42, 3.0),
            Kind::Faded => (0.30 + 0.45 * (k * PI * 1.6).sin(), 0.22, 26.0),
            Kind::Silver => (-0.34, 0.18, 24.0),
            Kind::Card => (0.05, -0.16, 0.0),
        };
        let tilt = (tu * tips, tv * tips);
        let (w, h) = kind.size();
        let sway = if kind == Kind::Faded { (k * PI * 1.6).sin() * (1.0 - k) * 46.0 } else { 0.0 };
        Some(Pose {
            at: (x - way.0 * (slide * left + far) + sway, y - way.1 * (slide * left + far)),
            turn: turn - spin * (left + (1.0 - k) * 4.0),
            high: 330.0 * down + tilt.0.abs() * w / 2.0 + tilt.1.abs() * h / 2.0,
            tilt,
            curl: if since < 0.0 { 1.0 } else { lerp(0.25, 1.0, out(span(since, 0.03, STILL - 0.04))) },
            flap: if since < 0.0 { flaps * 0.5 * k } else { flaps * 0.5 * rung(since, 6.5, 9.0) * (1.0 - span(since, 0.3, STILL - 0.3)) },
        })
    }

    /// How far it's come while the shutter was open, in the picture's pixels, at whichever of its corners that's most.
    fn moved(&self, i: usize, t: f32, view: &View, now: &Pose) -> f32 {
        let Some((p, was)) = self.prints.get(i).zip(self.pose(i, t - SHUTTER, view)) else { return 0.0 };
        if t - p.land >= STILL + SHUTTER {
            return 0.0;
        }
        let (w, h) = p.kind.size();
        [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].into_iter().map(|(x, y)| (x * w / 2.0, y * h / 2.0)).fold(0.0, |most, on| {
            let at = |pose: &Pose| view.sees(pose.on_page(on), pose.high(p.kind, on));
            let (a, b) = (at(&was), at(now));
            f32::max(most, (a.0 - b.0).hypot(a.1 - b.1))
        })
    }

    /// How much of each of its corners is on it by `t`: they're stuck down one after another, once it's lying there.
    fn stuck(&self, i: usize, t: f32) -> [f32; 4] {
        match self.prints.get(i) {
            Some(p) if matches!(p.kind, Kind::Faded | Kind::Silver) => std::array::from_fn(|n| thrown(span(t, p.land + 0.10 + self.each * 0.16 * n as f32, 0.08))),
            _ => [0.0; 4],
        }
    }

    /// Everything that's to be made is made in time: a little on each picture, and whatever's wanted now, now.
    fn ahead(&mut self, s: &Stage, t: f32, mut spare: usize) {
        let (who, scale, small) = (self.who, s.k, s.small());
        if t < self.flash() && !noise() {
            return;
        }
        let mut first = true;
        for i in 0..self.prints.len() {
            let due = if i == 0 { self.flash() } else { self.prints[i].land - self.prints[i].kind.thrown().0 };
            let now = t >= due - 0.001;
            let p = &mut self.prints[i];
            if !p.made() && (now || spare > 0) {
                let (pw, _) = p.kind.size();
                let rows = if now || small { usize::MAX / 2 } else { (spare / ((pw * p.kind.fine() * scale) as usize + 1)).max(1) };
                let before = p.rows;
                if p.kind == Kind::Card && p.recipe.is_none() && !small {
                    self.title = lines(p.at);
                }
                p.more(rows, who, scale, small);
                spare = if p.rows == before { 0 } else { spare.saturating_sub((p.rows - before) * p.pic.w) };
            }
            if std::mem::take(&mut first) {
                let now = t >= self.flash() + HOLD;
                if self.album.rows < self.album.stage.h && (now || spare > 0) {
                    // It's quicker made than a print is, by the pixel.
                    let rows = if now || small { usize::MAX / 2 } else { (spare * 2 / self.album.stage.w.max(1)).max(1) };
                    self.album.more(rows, small);
                    spare = 0;
                }
            }
        }
    }

    /// What's done moving goes on the page, and isn't drawn again.
    fn lie(&mut self, s: &Stage, t: f32) {
        let small = s.small();
        let due = self.prints.iter().filter(|p| p.kind != Kind::Card && t >= p.land + STILL).count();
        if due < self.album.lying {
            // It's gone back: everything's taken off again.
            let Album { stage, clean, lying, .. } = &mut self.album;
            if clean.len() == stage.w * stage.h {
                stage.pixels_mut().copy_from_slice(clean.as_flattened());
            }
            *lying = 0;
        }
        while self.album.lying < due {
            let i = self.album.lying;
            let view = self.album.view();
            let (Some(pose), stuck) = (self.pose(i, f32::MAX, &view), self.stuck(i, f32::MAX)) else { break };
            let Some(p) = self.prints.get(i) else { break };
            let (w, h) = (self.album.stage.w, self.album.stage.h);
            let px = self.album.stage.pixels_mut().as_chunks_mut::<4>().0;
            shaded(px, (w, h), &view, p.kind, &pose, SHADE);
            let (knots, across) = hung(p.kind, &pose, &view, &p.pic, p.kind.fine() * s.k, small);
            drape::<OVER>(px, (w, h), (&p.pic.px, p.pic.w, p.pic.h), &knots, across, 1.0);
            corners(&mut self.album.stage, &view.map(pose.at, pose.turn, 0.0), p.kind.size(), stuck, lamp(pose.at));
            self.album.lying += 1;
        }
    }
}

/// How dark the darkest of a shadow is.
const SHADE: f32 = 0.78;

// --- The crack --------------------------------------------------------------------------------------------------------------------------------

/// Where the oldest's cracked: from its right edge to its left, and on past both of them as far as the picture goes, in the card's own units.
fn crack(who: u32, small: bool) -> Vec<P> {
    let of = |k: u32| chance(who ^ 0xc7, k) - 0.5;
    let (from, to) = ((190.0, -78.0 + 26.0 * of(1)), (-190.0, 26.0 + 20.0 * of(2)));
    let far = 620.0;
    let mut on = vec![from];
    let n = if small { 5 } else { 8 };
    for i in 1..n {
        // The crack zigzags,
        let k = (i as f32 + of(60 + i) * 0.6) / n as f32;
        on.push((lerp(from.0, to.0, k), lerp(from.1, to.1, k) + (if i % 2 == 0 { 9.0 } else { -9.0 }) + of(90 + i) * 26.0));
    }
    on.push(to);
    // with smaller zigzags on each stretch of it.
    for (n, by) in if small { vec![] } else { vec![(1u32, 11.0), (2, 6.5), (3, 3.4)] } {
        let mut next = Vec::with_capacity(on.len() * 2);
        for (i, two) in on.windows(2).enumerate() {
            let k = 0.5 + of(200 * n + i as u32) * 0.36;
            next.extend([two[0], (lerp(two[0].0, two[1].0, k) + of(300 * n + i as u32) * by * 0.35, lerp(two[0].1, two[1].1, k) + of(400 * n + i as u32) * by)]);
        }
        next.push(to);
        on = next;
    }
    // Always further left, or it'd cross itself.
    for i in 1..on.len() {
        on[i].0 = on[i].0.min(on[i - 1].0 - 0.4);
    }
    let mut out = vec![(from.0 + far, from.1 - far * 0.34)];
    out.extend((1..8u32).map(|i| (1.0 - i as f32 / 8.0, i)).map(|(k, i)| (from.0 + far * k, from.1 - far * 0.34 * k + of(40 + i) * 16.0)));
    out.extend(on);
    out.extend((1..8u32).map(|i| (i as f32 / 8.0, i)).map(|(k, i)| (to.0 - far * k, to.1 + far * 0.34 * k + of(140 + i) * 16.0)));
    out.push((to.0 - far, to.1 + far * 0.34));
    out
}

/// As much of a line as there is up to `x`, going left.
fn as_far_as(line: &[P], x: f32) -> Vec<P> {
    let mut out: Vec<P> = Vec::new();
    for p in line {
        if p.0 >= x {
            out.push(*p);
        } else {
            if let Some(q) = out.last().copied() {
                out.push((x, lerp(q.1, p.1, ((q.0 - x) / (q.0 - p.0).max(1e-3)).clamp(0.0, 1.0))));
            }
            break;
        }
    }
    out
}

// --- The show ---------------------------------------------------------------------------------------------------------------------------------

pub(in super::super) struct Remember {
    evening: Option<Evening>,
    halves: Halves,
    /// When it was last drawn, in seconds from the cut.
    was: f32,
    /// Which one's over and put away: whose it was, its cut, and when that was from there.
    over: Option<(u32, f64, f32)>,
}

pub(in super::super) fn new(_small: bool) -> Remember {
    Remember { evening: None, halves: Halves::default(), was: 0.0, over: None }
}

impl Show for Remember {
    fn can(&self, news: &News) -> bool {
        news.stills.len() >= 3 && news.stills.iter().all(|(s, _)| s.w > 1 && s.h > 1)
    }

    fn span(&self, _: &News) -> Span {
        // The flash waits for a beat, so the video's under it until the latest it can be.
        Span { before: EARLY, after: GONE, covers: (-0.25, 5.15) }
    }

    fn draw(&mut self, s: &mut Stage, _: &mut Camera, t: f32, news: &News) {
        if !(-EARLY - 0.1..=GONE).contains(&t) {
            (self.evening, self.halves) = (None, Halves::default());
            return;
        }
        let cut = news.cue.t - f64::from(t);
        if self.over.is_some_and(|(who, at, from)| who == news.seed && (at - cut).abs() < 0.3 && t >= from) {
            return;
        }
        if !self.evening.as_ref().is_some_and(|e| e.is(s, news)) {
            self.evening = Some(Evening::new(s, t, news));
        }
        let Some(e) = &mut self.evening else { return };
        if (cut - e.cut).abs() > 0.3 {
            e.timed(t, news);
        }
        // There's more time to make things in before there's anything to draw.
        let spare = if t < e.flash() { 26_000.0 } else { 4_500.0 } * ((t - self.was) * 60.0).clamp(1.0, 3.0);
        self.was = t;
        e.ahead(s, t, spare as usize);
        if t < e.flash() && t < -0.25 {
            return;
        }
        e.lie(s, t);
        if t < e.out {
            // It holds its breath, and is got ready to come apart: what there is of it now, and then one half and the other.
            let holds = t > e.out - 0.055;
            if holds && self.halves.are(s, e) {
                self.halves.more(s, e);
                s.pixels_mut().copy_from_slice(self.halves.all.as_flattened());
                return;
            }
            scene(s, e, t);
            if holds {
                self.halves = Halves::new(s, e, t);
            }
            return;
        }
        if t < e.out + OPEN {
            apart(s, e, t, &mut self.halves);
            return;
        }
        // There's nothing left of it to draw, and it's a lot to keep.
        self.over = Some((e.who, e.cut, e.out + OPEN));
        (self.evening, self.halves) = (None, Halves::default());
    }
}

/// The page, what's on it and what's falling on it, all of the picture.
fn scene(s: &mut Stage, e: &Evening, t: f32) {
    let small = s.small();
    let view = e.view(s, t);
    let (w, h) = (s.w, s.h);
    let since = t - e.flash();
    if (0.0..0.034).contains(&since) {
        s.ground([255, 253, 248]);
        return;
    }
    // Under the last of them to fall there's nothing to draw: near the lens, that's most of the picture.
    let under = (0..e.prints.len()).rev().filter(|i| *i >= e.album.lying).find_map(|i| Some((i, e.prints.get(i)?.kind, e.pose(i, t, &view)?))).map(|(i, kind, pose)| {
        let (w, h) = kind.size();
        // But for as much round its edges as can be seen through, out of focus and moving.
        let edge = kind.solid() + 14.0 * unfocused(i, &pose) + e.moved(i, t, &view, &pose) * (HIGH - pose.high.min(HIGH - 40.0)) / (HIGH * view.zoom * view.k);
        [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, y)| {
            let on = (x * (w / 2.0 - edge).max(0.0), y * (h / 2.0 - edge).max(0.0));
            view.sees(pose.on_page(on), pose.high(kind, on))
        })
    });
    // Nor while the first's still all the picture.
    let full = t < e.flash() + HOLD && e.prints.first().is_some_and(|p| p.kind == Kind::Glossy);
    if !full {
        e.album.under(s, &view, under);
    }
    for (i, p) in e.prints.iter().enumerate() {
        if p.kind != Kind::Card && i < e.album.lying {
            puff(s, e, &view, i, t);
            continue;
        }
        let Some(pose) = e.pose(i, t, &view) else { continue };
        if p.kind == Kind::Card {
            older(s, e, &view, t);
            // The lamp's on that one, more and more, and off the rest.
            s.corners(0.62 * smooth(span(t, p.land + 0.2, 2.8)));
        }
        if !full {
            shaded(s.pixels_mut().as_chunks_mut::<4>().0, (w, h), &view, p.kind, &pose, SHADE);
        }
        puff(s, e, &view, i, t);
        let (moved, blur) = (e.moved(i, t, &view, &pose), unfocused(i, &pose));
        if small || p.far.len() < 3 || blur < 0.05 && moved < if i == 0 { 9.0 } else { 4.5 } {
            let (knots, across) = hung(p.kind, &pose, &view, &p.pic, p.kind.fine() * s.k, small);
            drape::<OVER>(s.pixels_mut().as_chunks_mut::<4>().0, (w, h), (&p.pic.px, p.pic.w, p.pic.h), &knots, across, 1.0);
        } else {
            falling(s, e, i, t, &view, (moved, blur));
        }
        let stuck = e.stuck(i, t);
        if stuck[0] > 0.0 {
            corners(s, &view.map(pose.at, pose.turn, 0.0), p.kind.size(), stuck, lamp(pose.at));
        }
        if p.kind == Kind::Card {
            let m = view.map(pose.at, pose.turn, pose.high + LIFT);
            title(s, e, &m, t);
            cracks(s, e, &m, t);
        }
    }
    if !small {
        dust(s, e, t);
    }
    if since < 0.5 {
        // What's left of the flash: the picture comes up out of it, the lightest parts last.
        let k = (1.0 - (since - 0.034) / 0.42).clamp(0.0, 1.0);
        let (more, over) = ([214.0, 238.0, 255.0].map(|v: f32| v * k * k * 0.9), k.powi(4));
        let table: [[u8; 256]; 3] = std::array::from_fn(|c| std::array::from_fn(|v| lerp((v as f32 + more[c]).min(255.0), [248.0, 253.0, 255.0][c], over) as u8));
        for p in s.pixels_mut().as_chunks_mut::<4>().0 {
            *p = [table[0][usize::from(p[0])], table[1][usize::from(p[1])], table[2][usize::from(p[2])], 255];
        }
    }
    s.develop();
}

/// It's been a while, by then: the newest has begun to go the way of the others.
fn older(s: &mut Stage, e: &Evening, view: &View, t: f32) {
    let k = smooth(span(t, e.last() + 0.9, (e.out - e.last() - 1.3).max(0.5)));
    let Some((p, pose)) = e.prints.first().filter(|p| p.kind == Kind::Glossy).zip(e.pose(0, t, view)) else { return };
    if k <= 0.0 {
        return;
    }
    let [l, top, w, h] = p.kind.window();
    let m = view.map(pose.at, pose.turn, 2.0);
    let (paper, all) = (p.kind.size(), lamp(pose.at));
    let lit = |c: Rgb| c.map(|v| (f32::from(v) * all).min(255.0) as u8);
    s.fill(&Path::rect(-paper.0 / 2.0, -paper.1 / 2.0, paper.0, paper.1), &m, faint(lit([236, 196, 120]), 0.34 * k));
    s.fill(&Path::rect(l, top, w, h), &m, faint(lit([222, 150, 74]), 0.44 * k));
}

/// How far out of focus one of them is: 0 to 2. But for the first of them, which is what the flash went off at.
fn unfocused(i: usize, pose: &Pose) -> f32 {
    if i == 0 { 0.0 } else { 2.0 * smooth((pose.high - 36.0) / 250.0) }
}

/// One of them on its way down, with the shutter open: a few moments of it, a share of each, at half the size, as there's nothing in it that's
/// sharp; and then all of that over the picture.
fn falling(s: &mut Stage, e: &Evening, i: usize, t: f32, view: &View, (moved, blur): (f32, f32)) {
    let Some(p) = e.prints.get(i) else { return };
    let mut of = Pic::new(s.w.div_ceil(2), s.h.div_ceil(2));
    let half = View { mid: (view.mid.0 / 2.0, view.mid.1 / 2.0), k: view.k / 2.0, ..*view };
    // Enough of them for there to be no telling one from the next, and fewer where it's so near that it's all over the picture.
    let (w, h) = p.kind.size();
    let size = e.pose(i, t, view).map_or(1.0, |pose| w * h * (half.k * view.zoom * HIGH / (HIGH - pose.high.min(HIGH - 40.0))).powi(2)).min((of.w * of.h) as f32);
    let n = ((moved / (4.0 + 6.0 * blur)).min(9.0) as usize + if blur > 0.05 { 3 } else { 2 }).min((130_000.0 / size.max(1.0)) as usize).clamp(3, 7);
    let mut bounds = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    for j in 0..n {
        let part = (j as f32 + 0.5) / n as f32;
        // What isn't there yet as the shutter opens is where it's first seen.
        let Some(pose) = e.pose(i, t - SHUTTER * part, view).or_else(|| e.pose(i, t, view)) else { continue };
        // Some of its moments are in one picture of it and some in the next, for it to come into focus and not to jump there.
        let at = ((blur.max((moved / 60.0).min(1.0)) + part) as usize).min(2);
        let Some(pic) = p.far.get(at) else { continue };
        let (mut knots, across) = hung(p.kind, &pose, &half, &p.pic, p.kind.fine() * s.k, false);
        let (ku, kv) = (pic.w as f32 / p.pic.w.max(1) as f32, pic.h as f32 / p.pic.h.max(1) as f32);
        for k in &mut knots {
            (k.u, k.v) = (k.u * ku, k.v * kv);
            bounds = [bounds[0].min(k.x), bounds[1].min(k.y), bounds[2].max(k.x), bounds[3].max(k.y)];
        }
        drape::<SHARE>(&mut of.px, (of.w, of.h), (&pic.px, pic.w, pic.h), &knots, across, 1.0 / n as f32);
    }
    let within = |v: f32, most: usize| v.clamp(0.0, most as f32) as usize;
    let (across, down) = (within(bounds[0] - 1.0, of.w)..within(bounds[2] + 2.0, of.w), within(bounds[1] - 1.0, of.h) * 2..within(bounds[3] + 2.0, of.h) * 2);
    let w = s.w;
    twice(s.pixels_mut().as_chunks_mut::<4>().0, w, &of, across, down);
}

/// `from`, twice as big, over `to`, `w` across: as much of it as is between `across` in its own pixels and `down` in the other's.
fn twice(to: &mut [[u8; 4]], w: usize, from: &Pic, across: std::ops::Range<usize>, down: std::ops::Range<usize>) {
    let n = across.len();
    if n == 0 || from.h == 0 {
        return;
    }
    let row = |y: usize| from.px.get(y.min(from.h - 1) * from.w..).and_then(|px| px.get(across.clone()));
    // The two rows a pixel's between, three quarters of the one it's nearer; and the same again between two pixels of that.
    let mut mixed = vec![[0u16; 4]; n + 2];
    for (y, out) in to.chunks_exact_mut(w.max(1)).enumerate().take(down.end).skip(down.start) {
        let (near, far) = (y / 2, if y % 2 == 0 { (y / 2).saturating_sub(1) } else { y / 2 + 1 });
        let (Some(a), Some(b)) = (row(near), row(far)) else { continue };
        for (m, (a, b)) in mixed[1..].iter_mut().zip(a.iter().zip(b)) {
            *m = std::array::from_fn(|i| 3 * u16::from(a[i]) + u16::from(b[i]));
        }
        (mixed[0], mixed[n + 1]) = (mixed[1], mixed[n]);
        let Some(out) = out.get_mut(across.start * 2..) else { continue };
        for (two, m) in out.chunks_mut(2).zip(mixed.windows(3)) {
            if m[1][3] == 0 && m[0][3] == 0 && m[2][3] == 0 {
                continue;
            }
            for (p, by) in two.iter_mut().zip([&m[0], &m[2]]) {
                let c: [u16; 4] = std::array::from_fn(|i| (3 * m[1][i] + by[i] + 8) >> 4);
                let left = 256 - (c[3] + (c[3] >> 7));
                *p = std::array::from_fn(|i| (c[i] + ((u16::from(p[i]) * left) >> 8)).min(255) as u8);
                p[3] = 255;
            }
        }
    }
}

/// The dust that's knocked out of the page where something lands.
fn puff(s: &mut Stage, e: &Evening, view: &View, i: usize, t: f32) {
    let Some(p) = e.prints.get(i) else { return };
    let since = t - p.land;
    let heavy = p.kind == Kind::Card;
    let long = if heavy { 1.1 } else { 0.6 };
    if s.small() || !(0.0..long).contains(&since) {
        return;
    }
    let Some(pose) = e.pose(i, f32::MAX, view) else { return };
    let (w, h) = p.kind.size();
    for n in 0..if heavy { 90 } else { 34u32 } {
        let of = |k: u32| chance(e.who ^ (n * 16 + i as u32), 500 + k);
        let life = long * (0.4 + 0.6 * of(1));
        let k = since / life;
        if k >= 1.0 {
            continue;
        }
        let a = of(2) * TAU;
        // Out from its edge, whichever side that is.
        let edge = (w / 2.0 / a.cos().abs().max(1e-3)).min(h / 2.0 / a.sin().abs().max(1e-3));
        let gone = edge - 6.0 + (12.0 + 70.0 * of(3) * of(3) * if heavy { 1.5 } else { 1.0 }) * out(k);
        let at = view.sees(pose.on_page((a.cos() * gone, a.sin() * gone)), 30.0 * hop(k) * of(4));
        let r = (0.5 + 1.3 * of(5)) * view.zoom;
        s.fill(&Path::sided((at.0 / view.k, at.1 / view.k), r, 7, a), &Map::ID, faint([222, 200, 168], 0.75 * (1.0 - k) * (0.3 + 0.7 * of(6))));
    }
}

/// What's in the lamp's light over the page, once there's time to look: slow, and most of it out of focus.
fn dust(s: &mut Stage, e: &Evening, t: f32) {
    let much = smooth(span(t, e.last() + 0.35, 1.2));
    if much <= 0.0 {
        return;
    }
    for n in 0..54u32 {
        let of = |k: u32| chance(e.who ^ 0xd0 ^ (n * 32), 700 + k);
        let near = of(1);
        let (vx, vy) = (6.0 + 16.0 * near, -5.0 - 14.0 * near);
        let x = (of(2) * 760.0 + vx * t + wiggle(e.who + n, t, 0.6) * 12.0).rem_euclid(760.0) - 60.0;
        let y = (of(3) * 600.0 + vy * t + wiggle(e.who + n + 99, t, 0.5) * 9.0).rem_euclid(600.0) - 60.0;
        let lit = lamp((x, y)).powi(3) * (0.55 + 0.45 * wiggle(n, t, 1.3)) * much;
        if near > 0.80 {
            // Nearly on the lens.
            let r = 7.0 + 17.0 * of(4);
            s.fill(&Path::circle((x, y), r), &Map::ID, Paint::Round((x, y), r, &[(0.0, [16, 13, 9]), (0.78, [20, 17, 12]), (0.90, [27, 23, 16]), (1.0, [0, 0, 0])]).how(How::Add).much(lit.clamp(0.0, 1.0)));
        } else {
            let r = 0.7 + 1.3 * near;
            s.fill(&Path::sided((x, y), r, 8, 0.0), &Map::ID, faint([255, 236, 200], (lit * 0.75).clamp(0.0, 1.0)));
        }
    }
}

/// A line of the title, its capitals 1 tall, and how wide it is: its words in one face, and its figures in another.
fn set(text: &str) -> (Path, f32) {
    let drawn = in_order(text);
    let usual = if drawn == text { look::cast_for(text, &TITLE) } else { &FROM_THE_RIGHT };
    let mut runs: Vec<(bool, String)> = Vec::new();
    for c in drawn.chars() {
        let figure = c.is_ascii_digit() || (c == ':' && runs.last().is_some_and(|r| r.0));
        match runs.last_mut() {
            Some((was, run)) if *was == figure => run.push(c),
            _ => runs.push((figure, c.to_string())),
        }
    }
    let (mut path, mut pen) = (Path::default(), 0.0);
    for (figure, run) in &runs {
        let word = word(if *figure { &FIGURES } else { usual }, run, 0.012);
        let one = word.path().moved(&Map::shift(pen, 0.0));
        // Those figures are lighter than the letters are: they're set twice, a hair apart.
        path = path.and(if *figure { one.moved(&Map::shift(0.035, 0.0)) } else { Path::default() }).and(one);
        pen += word.wide + if *figure { 0.047 } else { 0.012 };
    }
    (path, pen)
}

/// How the title's set: each of its lines, how wide that is, how tall its capitals are, and where their tops are.
fn lines(at: f32) -> Vec<(Path, f32, f32, f32)> {
    let text = t::REMEMBER.with(&[("n", &clock(at))]);
    let (wide, high, low) = (300.0, 87.0, 131.0);
    let (path, one) = set(&text);
    let cap = (wide / one.max(0.1)).min(28.0);
    // In two, where one would be too small to read and there's somewhere to part it.
    let parts = text.char_indices().filter(|(_, c)| c.is_whitespace()).map(|(i, _)| i).min_by_key(|i| (*i as i64 * 2 - text.len() as i64).abs());
    let Some(at) = parts.filter(|_| cap < 17.0) else { return vec![(path, one, cap, (low + high - cap) / 2.0)] };
    let two = [set(text[..at].trim()), set(text[at..].trim())];
    let cap = two.iter().map(|(_, w)| wide / w.max(0.1)).fold(17.0, f32::min);
    let room = (low - high - cap * 2.0) / 3.0;
    two.into_iter().enumerate().map(|(i, (path, w))| (path, w, cap, high + room + (cap + room) * i as f32)).collect()
}

/// The title, stamped into the card's foot: only pressed there, until the light goes over it and it's gold.
fn title(s: &mut Stage, e: &Evening, m: &Map, t: f32) {
    let from = e.last() + 0.34;
    let at = -0.15 + 1.45 * span(t, from, 0.95);
    let again = -0.3 + 1.9 * span(t, from + 2.0, 1.3);
    if t < from {
        return;
    }
    // On a set, two strokes of it.
    let lines = if s.small() { &vec![(Path::rect(0.0, 0.0, 9.0, 1.0).and(Path::rect(10.5, 0.0, 4.0, 1.0)), 14.5, 15.0, 104.0)] } else { &e.title };
    for (path, wide, cap, y) in lines {
        let m = put(-wide * cap / 2.0, *y, *cap, 0.0).then(*m);
        let glint = |k: f32| (1.0 - ((k - again) / 0.10).abs()).max(0.0);
        let mut stops: Vec<(f32, Rgb)> = (0..=20).map(|i| i as f32 / 20.0).map(|k| (k, mix(mix(GOLD, [214, 170, 96], hop(k * 2.0 % 1.0) * 0.35), [255, 255, 246], glint(k)))).collect();
        if at < 1.2 {
            stops.iter_mut().for_each(|(k, c)| *c = mix(*c, [255, 255, 250], (1.0 - (at - *k) / 0.22).clamp(0.0, 1.0)));
        }
        // As much of it as the light's got to.
        let so_far = Path { runs: path.runs.iter().filter(|run| run.iter().map(|p| p.0).fold(f32::MAX, f32::min) < at * wide).cloned().collect() };
        let light = Paint::Along(m.at((0.0, 1.0)), m.at((*wide, 0.0)), &stops);
        s.fill(if at < 1.2 { &so_far } else { path }, &m, light);
    }
}

/// How far across the card the crack is by `t`, from its right edge at 0 to its left at 1: it starts as it lands, and goes on by the beat.
fn cracked(e: &Evening, t: f32) -> f32 {
    let since = t - e.last();
    if since < 0.05 {
        return 0.0;
    }
    let mut far = 0.16 * thrown(span(since, 0.05, 0.16));
    let left = (e.out - e.last()).max(0.5);
    let ticks = ((left / e.each).round() as usize).clamp(2, 14);
    for i in 1..ticks {
        // It goes a little every other beat, and more as it goes on.
        let at = i as f32 * left / ticks as f32;
        let part = if i + 1 == ticks { 1.0 } else if i % 2 == 0 { 0.2 } else { 0.0 };
        far += (1.0 - far) * part * thrown(span(since, at, 0.12));
    }
    far
}

fn cracks(s: &mut Stage, e: &Evening, m: &Map, t: f32) {
    let far = cracked(e, t);
    if far <= 0.0 {
        return;
    }
    let (w, _) = Kind::Card.size();
    let line: Vec<P> = as_far_as(&e.cracked, lerp(w / 2.0, -w / 2.0 - 4.0, far)).into_iter().filter(|p| p.0 < w / 2.0 + 14.0).collect();
    let on: Vec<P> = line.iter().map(|p| (p.0.min(w / 2.0 - 1.0), p.1)).collect();
    let small = s.small();
    let n = on.len().max(2) - 1;
    let wide = |at: f32| {
        let i = (at * n as f32 + 0.5) as u32;
        if small { 5.0 } else { (0.35 + 1.9 * (1.0 - at).powf(0.55)) * (0.55 + 0.9 * chance(e.who, 1400 + i)) }
    };
    // The varnish has lifted along one side of it, and the lamp's on that.
    if t < e.out {
        s.fill(&Path::ribbon(&on, |at| wide(at) * 1.3 + 0.5).moved(&Map::shift(0.5, 1.2)), m, faint([240, 214, 168], 0.70));
        s.fill(&Path::ribbon(&on, wide), m, faint([18, 9, 4], 0.95));
    }
    if small {
        return;
    }
    // Others set out from it, and didn't get far.
    for i in 0..5u32 {
        let of = |k: u32| chance(e.who ^ 0xb7, i * 8 + k);
        let Some(from) = e.cracked.get(12 + (of(1) * 44.0) as usize).copied().filter(|p| p.0.abs() < w / 2.0 - 12.0) else { continue };
        let grown = thrown(((from.0 - on.last().map_or(from.0, |p| p.0)) / 40.0).clamp(0.0, 1.0));
        if grown <= 0.0 {
            continue;
        }
        let (a, long) = (if i % 2 == 0 { 2.2 } else { -2.4 } + (of(2) - 0.5) * 0.9, (14.0 + 34.0 * of(3)) * grown);
        let hair: Vec<P> = (0..6u32).map(|j| j as f32 / 5.0 * long).zip(0u32..).map(|(d, j)| (from.0 + a.cos() * d + (of(20 + j) - 0.5) * 4.0 * f32::from(j > 0), from.1 + a.sin() * d + (of(30 + j) - 0.5) * 4.0 * f32::from(j > 0))).collect();
        s.fill(&Path::ribbon(&hair, |at| 1.0 * (1.0 - at) + 0.15), m, faint([30, 16, 8], 0.85));
    }
}

/// Everything there was as the crack went all the way, in two: what's over the crack, and what's under it.
#[derive(Default)]
struct Halves {
    /// Which evening's they are, and when it opened.
    of: Option<(u32, f64, f32)>,
    /// The crack across the picture, from its right to its left, in units; and how far down it is in each column, in pixels.
    line: Vec<P>,
    down: Vec<f32>,
    all: Vec<[u8; 4]>,
    /// The upper, and the lower, once they're made.
    two: Vec<Pic>,
}

impl Halves {
    /// Whether they're of this evening, and this size.
    fn are(&self, s: &Stage, e: &Evening) -> bool {
        self.of == Some((e.who, e.cut, e.out)) && self.all.len() == s.w * s.h
    }

    /// One more of them, if there's one to make.
    fn more(&mut self, s: &Stage, e: &Evening) {
        if self.two.len() < 2 {
            let up = if self.two.is_empty() { 1.0 } else { -1.0 };
            self.two.push(self.half(up, s.w, s.h, s.k, e.who));
        }
    }

    /// Of the picture there is, as it was drawn for `t`.
    fn new(s: &Stage, e: &Evening, t: f32) -> Halves {
        let view = e.view(s, t);
        let at = e.prints.len().checked_sub(1).and_then(|i| e.pose(i, t, &view)).map_or(((320.0, 240.0), 0.0), |p| (p.at, p.turn));
        let m = view.map(at.0, at.1, LIFT);
        let line: Vec<P> = e.cracked.iter().map(|p| m.at(*p)).collect();
        let (w, h, k) = (s.w, s.h, s.k);
        let mut down = vec![h as f32 / 2.0; w];
        for two in line.windows(2) {
            let (r, l) = ((two[0].0 * k, two[0].1 * k), (two[1].0 * k, two[1].1 * k));
            let column = |x: f32| (x - 0.5).ceil().clamp(0.0, w as f32) as usize;
            for (x, d) in down.iter_mut().enumerate().take(column(r.0)).skip(column(l.0)) {
                *d = lerp(l.1, r.1, ((x as f32 + 0.5 - l.0) / (r.0 - l.0).max(1e-3)).clamp(0.0, 1.0));
            }
        }
        Halves { of: Some((e.who, e.cut, e.out)), line, down, all: s.pixels().as_chunks::<4>().0.to_vec(), two: Vec::new() }
    }

    /// What's over the crack, `up` 1, or under it, -1: with its last few pixels gone to what it's made of, which is paler, and rough.
    fn half(&self, up: f32, w: usize, h: usize, k: f32, who: u32) -> Pic {
        let mut pic = Pic::new(w, h);
        let rows = pic.px.chunks_exact_mut(w.max(1)).zip(self.all.chunks_exact(w.max(1)));
        for (y, (row, all)) in rows.enumerate() {
            for (x, ((to, p), down)) in row.iter_mut().zip(all).zip(&self.down).enumerate() {
                let far = (down - y as f32 - 0.5) * up;
                if far > 7.0 * k + 1.0 {
                    *to = *p;
                } else if far > -0.5 {
                    let i = (y * w + x) as u32;
                    let deep = (1.2 + 5.0 * chance(who ^ (x / 3) as u32, 1200) * chance(who ^ (x / 17) as u32, 1201) + (chance(i, 1202) - 0.5) * 1.2) * k.max(0.35);
                    let a = (far + 0.5).min(1.0);
                    let pulp = (deep - far + 0.5).clamp(0.0, 1.0);
                    let c: [u8; 3] = std::array::from_fn(|c| (lerp(f32::from(p[c]), [150.0, 196.0, 226.0][c] * (0.80 + 0.25 * chance(i, 1203)), pulp) * a) as u8);
                    *to = [c[0], c[1], c[2], (a * 255.0) as u8];
                }
            }
        }
        pic
    }
}

/// The crack's gone all the way: everything comes apart along it, and there's a video behind.
fn apart(s: &mut Stage, e: &Evening, t: f32, halves: &mut Halves) {
    let since = t - e.out;
    if !halves.are(s, e) {
        let was = s.pixels().to_vec();
        scene(s, e, e.out);
        *halves = Halves::new(s, e, e.out);
        s.pixels_mut().copy_from_slice(&was);
    }
    while halves.two.len() < 2 {
        halves.more(s, e);
    }
    // A jolt, a breath, and it goes.
    let gap = 7.0 * thrown(since / 0.10) + 640.0 * off(span(since, 0.10, OPEN - 0.08)).powf(0.82);
    let gone = span(since, 0.08, OPEN).powi(2);
    let (w, h, k) = (s.w, s.h, s.k);
    let both = [(1.0f32, (0.16, 1.0), 0.26), (-1.0, (-0.20, -1.0), -0.20)];
    for (which, (side, way, turn)) in both.into_iter().enumerate() {
        let put = Map::turn(turn * gone).then(Map::scale(1.0 + 0.30 * gone, 1.0 + 0.30 * gone)).about((320.0, 240.0)).then(Map::shift(way.0 * gap, way.1 * gap));
        if side < 0.0 {
            // The upper one's in the lamp's way.
            for (d, much) in [(26.0, 0.13), (17.0, 0.16), (10.0, 0.20), (5.0, 0.24)] {
                let d = d * (gap / 22.0).min(1.5);
                let mut band = halves.line.clone();
                band.extend(halves.line.iter().rev().map(|p| (p.0 + d * 0.5, p.1 + d)));
                s.fill(&Path::of(band), &put, faint([0; 3], much));
            }
        }
        // Hung on as many knots as follow the crack, so that none of what isn't there is asked for.
        let Some(pic) = halves.two.get(1 - which) else { continue };
        let n = if s.small() { 8 } else { 24 };
        let ends: Vec<f32> = (0..=n).map(|i| {
            let (l, r) = ((i as f32 - 1.0) / n as f32 * 640.0, (i as f32 + 1.0) / n as f32 * 640.0);
            let near = halves.line.windows(2).filter(|two| two[1].0 <= r && two[0].0 >= l).flatten().map(|p| p.1 * side);
            near.fold(f32::MAX, f32::min) * side
        }).collect();
        let knot = |i: usize, y: f32| {
            let p = (i as f32 / n as f32 * 640.0, y);
            let q = put.at(p);
            Knot { x: q.0 * k, y: q.1 * k, u: p.0 * k, v: p.1 * k, lit: 1.0, shine: 0.0 }
        };
        let outer = if side > 0.0 { 480.0 } else { 0.0 };
        let knots: Vec<Knot> = (0..=n).map(|i| knot(i, outer)).chain((0..=n).map(|i| knot(i, if ends[i].is_finite() { ends[i] - 4.0 * side } else { 480.0 - outer }))).collect();
        drape::<OVER>(s.pixels_mut().as_chunks_mut::<4>().0, (w, h), (&pic.px, pic.w, pic.h), &knots, n + 1, 1.0);
    }
}
