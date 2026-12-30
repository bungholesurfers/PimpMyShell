//! A graphics room for the channels that are all graphics (pH1, the shopping channel): what After Effects did for television in the years
//! they're from, done at the time it's shown.
//!
//! - `ease`: how things get from one place to another.
//! - `ink`: shapes, cameras, and shapes laid down, with the shutter open while they move.
//! - `glow`: light, over all of it.
//! - `letters`: words as shapes, a letter at a time.
//! - `relief`: words and shapes with a depth and a bevel, in chrome or gold or glass.
//! - `sheet`: pictures as things to be moved about.
//!
//! Everything's placed in units, not pixels: a picture's always 480 of them tall and as wide as that makes it (`Stage::wide`), so a
//! scene's drawn the same in the pop-out and on a set, and only has to leave out what a set's too small to show (`Stage::small`).

pub(crate) mod ease;
pub(crate) mod glow;
pub(crate) mod ink;
pub(crate) mod letters;
pub(crate) mod relief;
pub(crate) mod sheet;

use crate::feed::pic::{Rgb, mix};
use crate::feed::shape::P;
use glow::Glow;
use ink::{Ink, Path, Place};

/// How many units tall every picture is.
pub(crate) const TALL: f32 = 480.0;

/// How long the shutter's open: half of a thirtieth of a second, as a film camera's is of a frame.
const SHUTTER: f32 = 1.0 / 60.0;

/// Colors along a line, each at how far along it is: 0 first, 1 last.
pub(crate) type Stops<'a> = &'a [(f32, Rgb)];

/// What a shape's filled with: places in the picture, in units.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Paint<'a> {
    Flat(Rgb),
    /// From the first place to the second.
    Along(P, P, Stops<'a>),
    /// Out from a place, as far as this.
    Round(P, f32, Stops<'a>),
}

/// How it's laid on what's there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum How {
    Over,
    /// As light: both together, up to white.
    Add,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Look<'a> {
    paint: Paint<'a>,
    how: How,
    much: f32,
}

impl<'a> From<Paint<'a>> for Look<'a> {
    fn from(paint: Paint<'a>) -> Look<'a> {
        Look { paint, how: How::Over, much: 1.0 }
    }
}

impl From<Rgb> for Look<'_> {
    fn from(c: Rgb) -> Self {
        Paint::Flat(c).into()
    }
}

impl<'a> Paint<'a> {
    pub fn how(self, how: How) -> Look<'a> {
        Look { how, ..self.into() }
    }

    pub fn much(self, much: f32) -> Look<'a> {
        Look { much, ..self.into() }
    }
}

impl<'a> Look<'a> {
    pub fn much(self, much: f32) -> Look<'a> {
        Look { much: self.much * much, ..self }
    }
}

/// `c`, `much` of it, however it's to be laid.
pub(crate) fn faint(c: Rgb, much: f32) -> Look<'static> {
    Paint::Flat(c).much(much)
}

/// A color made lighter (up to 1) or darker (down to -1).
pub(crate) fn lit(c: Rgb, k: f32) -> Rgb {
    if k >= 0.0 { mix(c, [255, 255, 255], k) } else { mix(c, [0, 0, 0], -k) }
}

/// A color as light, for the glow.
pub(crate) fn light(c: Rgb, k: f32) -> [f32; 3] {
    c.map(|v| (f32::from(v) / 255.0).powi(2) * k)
}

/// `k` of the way along `stops`.
pub(crate) fn along(stops: Stops, k: f32) -> Rgb {
    let Some(first) = stops.first() else { return [0; 3] };
    if k <= first.0 {
        return first.1;
    }
    for two in stops.windows(2) {
        if k <= two[1].0 {
            return mix(two[0].1, two[1].1, (k - two[0].0) / (two[1].0 - two[0].0).max(1e-6));
        }
    }
    stops[stops.len() - 1].1
}

fn bgr([r, g, b]: Rgb) -> [u8; 4] {
    [b, g, r, 255]
}

/// One color over another, `a` of 256.
#[inline(always)]
fn over(p: &mut [u8; 4], c: [u8; 4], a: u16) {
    *p = std::array::from_fn(|i| ((u16::from(p[i]) * (256 - a) + u16::from(c[i]) * a + 128) >> 8) as u8);
}

/// The same all along a row, four at a time: `of` says each one's color, `cover` how much of it there is, `much` of 256 at the most. Most of
/// all the drawing there is comes down to this.
#[inline(always)]
fn over_row(row: &mut [[u8; 4]], cover: &[f32], much: f32, of: impl Fn(usize) -> [u8; 4]) {
    use std::arch::x86_64::*;
    let n = row.len().min(cover.len());
    let fours = n / 4;
    for i in 0..fours {
        let (row, cover) = (&mut row[i * 4..][..4], &cover[i * 4..][..4]);
        // Safety: SSE2 is every 64-bit PC's, and both are four long.
        unsafe {
            let a = _mm_cvtps_epi32(_mm_mul_ps(_mm_loadu_ps(cover.as_ptr()), _mm_set1_ps(much)));
            if _mm_movemask_epi8(_mm_cmpeq_epi32(a, _mm_setzero_si128())) == 0xffff {
                continue;
            }
            let c = [of(i * 4), of(i * 4 + 1), of(i * 4 + 2), of(i * 4 + 3)];
            let c = _mm_loadu_si128(c.as_ptr().cast());
            let a = _mm_packs_epi32(a, a);
            let a = _mm_unpacklo_epi16(a, a);
            let (al, ah) = (_mm_unpacklo_epi32(a, a), _mm_unpackhi_epi32(a, a));
            let p = _mm_loadu_si128(row.as_ptr().cast());
            let (zero, all, half) = (_mm_setzero_si128(), _mm_set1_epi16(256), _mm_set1_epi16(128));
            let laid = |p: __m128i, c: __m128i, a: __m128i| _mm_srli_epi16::<8>(_mm_add_epi16(_mm_add_epi16(_mm_mullo_epi16(p, _mm_sub_epi16(all, a)), _mm_mullo_epi16(c, a)), half));
            let low = laid(_mm_unpacklo_epi8(p, zero), _mm_unpacklo_epi8(c, zero), al);
            let high = laid(_mm_unpackhi_epi8(p, zero), _mm_unpackhi_epi8(c, zero), ah);
            _mm_storeu_si128(row.as_mut_ptr().cast(), _mm_packus_epi16(low, high));
        }
    }
    for i in fours * 4..n {
        over(&mut row[i], of(i), (cover[i] * much + 0.5) as u16);
    }
}

/// The same, however it's to be laid.
#[inline(always)]
fn lay(p: &mut [u8; 4], c: [u8; 4], a: i32, how: How) {
    if how == How::Over {
        return over(p, c, a as u16);
    }
    for i in 0..3 {
        let (v, c) = (i32::from(p[i]), i32::from(c[i]));
        p[i] = match how {
            How::Over => c,
            How::Add => (v + ((c * a + 128) >> 8)).min(255),
        } as u8;
    }
}

/// The picture that's being made.
pub(crate) struct Stage {
    pub w: usize,
    pub h: usize,
    /// Pixels a unit.
    pub k: f32,
    pub glow: Glow,
    px: Vec<[u8; 4]>,
    ink: Ink,
}

impl Stage {
    pub fn new(w: usize, h: usize) -> Stage {
        let k = h as f32 / TALL;
        Stage { w, h, k, glow: Glow::new(w, h, k), px: vec![[0, 0, 0, 255]; w * h], ink: Ink::new(w, h) }
    }

    /// How many units wide the picture is, and its middle.
    pub fn wide(&self) -> f32 {
        self.w as f32 / self.k
    }

    pub fn middle(&self) -> P {
        (self.wide() / 2.0, TALL / 2.0)
    }

    /// Whether it's a set's: too few pixels for a letter's edge to be one.
    pub fn small(&self) -> bool {
        self.h < 200
    }

    /// The picture as bytes, blue first.
    pub fn pixels(&self) -> &[u8] {
        self.px.as_flattened()
    }

    /// The same, for something else to draw on.
    pub fn pixels_mut(&mut self) -> &mut [u8] {
        self.px.as_flattened_mut()
    }

    /// All of it `paint`ed, whatever was there.
    pub fn ground<'a>(&mut self, paint: impl Into<Paint<'a>>) {
        let paint = paint.into();
        let (w, k) = (self.w, 1.0 / self.k);
        let table = table(paint);
        let mut far = vec![0.0f32; w];
        for (y, row) in self.px.chunks_exact_mut(w).enumerate() {
            let v = (y as f32 + 0.5) * k;
            match paint {
                Paint::Flat(c) => row.fill(bgr(c)),
                Paint::Along(a, b, _) => {
                    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                    let l = (dx * dx + dy * dy).max(1e-6);
                    let (mut t, step) = ((((0.5 * k - a.0) * dx + (v - a.1) * dy) / l) * 255.0, k * dx / l * 255.0);
                    for (x, p) in row.iter_mut().enumerate() {
                        *p = table[(t + DITHER[y & 3][x & 3]).clamp(0.0, 255.0) as usize];
                        t += step;
                    }
                }
                Paint::Round(c, r, _) => {
                    let dy = (v - c.1) / r;
                    // How far out each is first, all along the row, and then its color: the first's done many at a time.
                    for (x, (t, dither)) in far.iter_mut().zip(DITHER[y & 3].iter().cycle()).enumerate() {
                        let dx = ((x as f32 + 0.5) * k - c.0) / r;
                        *t = ((dx * dx + dy * dy).sqrt() * 255.0 + dither).min(255.0);
                    }
                    for (p, t) in row.iter_mut().zip(&far) {
                        *p = table[*t as usize & 255];
                    }
                }
            }
        }
    }

    /// `path`, put by `m`, looking like `look`.
    pub fn fill<'a>(&mut self, path: &Path, m: &impl Place, look: impl Into<Look<'a>>) {
        self.ink.add(path, m, self.k, 1.0);
        self.inked(look.into());
    }

    /// `path` as it moves: put by what `m` says at each moment, `t` the last of them, with the shutter open on the way there.
    pub fn moving<'a, M: Place>(&mut self, path: &Path, t: f32, m: impl Fn(f32) -> M, look: impl Into<Look<'a>>) {
        let [l, top, r, low] = path.bounds();
        let (from, to) = (m(t - SHUTTER), m(t));
        // As many moments as leave none of it more than a couple of pixels from itself.
        let far = [(l, top), (r, top), (r, low), (l, low)].into_iter().map(|p| (from.at(p), to.at(p))).map(|(a, b)| (a.0 - b.0).hypot(a.1 - b.1) * self.k).fold(0.0, f32::max);
        let n = if far.is_finite() { ((far / 2.2).ceil() as usize).clamp(1, 12) } else { 1 };
        for i in 0..n {
            let at = t - SHUTTER * i as f32 / n as f32;
            self.ink.add(path, &m(at), self.k, 1.0 / n as f32);
        }
        self.inked(look.into());
    }

    /// `path`, each of its pixels asked for: where it is in the picture, in units, for a color and how much of it.
    pub fn each(&mut self, path: &Path, m: &impl Place, how: How, of: impl Fn(f32, f32) -> (Rgb, f32)) {
        self.ink.add(path, m, self.k, 1.0);
        self.asked(how, of);
    }

    fn asked(&mut self, how: How, of: impl Fn(f32, f32) -> (Rgb, f32)) {
        let (w, k, px) = (self.w, 1.0 / self.k, &mut self.px);
        self.ink.lay(|y, x0, cover| {
            let v = (y as f32 + 0.5) * k;
            for (i, (p, a)) in px[y * w + x0..].iter_mut().zip(cover).enumerate() {
                if *a > 0.002 {
                    let (c, much) = of(((x0 + i) as f32 + 0.5) * k, v);
                    lay(p, bgr(c), (a * much * 256.0 + 0.5) as i32, how);
                }
            }
        });
    }

    fn inked(&mut self, look: Look) {
        let (w, k, px) = (self.w, 1.0 / self.k, &mut self.px);
        let much = (look.much.clamp(0.0, 1.0)) * 256.0;
        if much < 0.5 {
            self.ink.lay(|_, _, _| {});
            return;
        }
        let how = look.how;
        match look.paint {
            Paint::Flat(c) => {
                let c = bgr(c);
                self.ink.lay(|y, x0, cover| {
                    let row = &mut px[y * w + x0..][..cover.len()];
                    if how == How::Over {
                        over_row(row, cover, much, |_| c);
                    } else {
                        for (p, a) in row.iter_mut().zip(cover) {
                            lay(p, c, (a * much + 0.5) as i32, how);
                        }
                    }
                });
            }
            Paint::Along(a, b, _) => {
                let table = table(look.paint);
                let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                let l = (dx * dx + dy * dy).max(1e-6);
                let step = k * dx / l * 255.0;
                self.ink.lay(|y, x0, cover| {
                    let from = (((x0 as f32 + 0.5) * k - a.0) * dx + ((y as f32 + 0.5) * k - a.1) * dy) / l * 255.0;
                    let of = |i: usize| table[(from + step * i as f32 + 0.5).clamp(0.0, 255.0) as usize];
                    let row = &mut px[y * w + x0..][..cover.len()];
                    if how == How::Over {
                        over_row(row, cover, much, of);
                    } else {
                        for (i, (p, c)) in row.iter_mut().zip(cover).enumerate() {
                            lay(p, of(i), (c * much + 0.5) as i32, how);
                        }
                    }
                });
            }
            Paint::Round(at, r, _) => {
                let table = table(look.paint);
                self.ink.lay(|y, x0, cover| {
                    let dy = ((y as f32 + 0.5) * k - at.1) / r;
                    let of = |i: usize| {
                        let dx = (((x0 + i) as f32 + 0.5) * k - at.0) / r;
                        table[((dx * dx + dy * dy).sqrt() * 255.0 + 0.5).min(255.0) as usize]
                    };
                    let row = &mut px[y * w + x0..][..cover.len()];
                    if how == How::Over {
                        over_row(row, cover, much, of);
                    } else {
                        for (i, (p, c)) in row.iter_mut().zip(cover).enumerate() {
                            lay(p, of(i), (c * much + 0.5) as i32, how);
                        }
                    }
                });
            }
        }
    }

    /// A glint, as a star filter on the lens makes of anything bright: `points` thin spikes, `r` long, the first at `turn`.
    pub fn glint(&mut self, at: P, r: f32, points: usize, turn: f32, light: [f32; 3]) {
        let c = light.map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8);
        if r * self.k < 0.6 {
            return;
        }
        self.fill(&Path::star(at, r, r * 0.045, points, turn), &crate::feed::shape::Map::ID, Paint::Round(at, r, &[(0.0, c), (0.25, c), (1.0, [0; 3])]).how(How::Add));
        self.glow.spot(at, r * 0.5, light);
        self.glow.spot(at, r * 0.16, light.map(|v| v * 1.6));
    }

    /// Darker towards its corners, by `k`.
    pub fn corners(&mut self, k: f32) {
        let side = |n: usize, by: f32| -> Vec<f32> { (0..n).map(|i| (i as f32 + 0.5) / n as f32 * 2.0 - 1.0).map(|v| v * v * v * v * by).collect() };
        // Each of a pixel's four bytes its own share, for them to be done many at a time: the last is all there.
        let across: Vec<u16> = side(self.w, k).into_iter().flat_map(|a| [((1.0 - a) * 255.0) as u16; 3].into_iter().chain([255])).collect();
        for (row, d) in self.px.chunks_exact_mut(self.w).zip(side(self.h, k * 0.8)) {
            let d = ((1.0 - d) * 255.0) as u16;
            for (p, a) in row.as_flattened_mut().iter_mut().zip(&across) {
                *p = ((u16::from(*p) * ((a * d) >> 8) + 128) >> 8) as u8;
            }
            row.iter_mut().for_each(|p| p[3] = 255);
        }
    }

    /// Paper under all of it: its fibres and its unevenness, always the same ones.
    pub fn fibres(&mut self) {
        let tile = sheet::fibres();
        for (y, row) in self.px.chunks_exact_mut(self.w).enumerate() {
            for part in row.chunks_mut(256) {
                for (p, k) in part.as_flattened_mut().iter_mut().zip(tile[y & 255].as_flattened()) {
                    *p = ((u16::from(*p) * u16::from(*k)) >> 8) as u8;
                }
                part.iter_mut().for_each(|p| p[3] = 255);
            }
        }
    }

    /// The light there is, over all of that; and it's put out, for the next picture.
    pub fn develop(&mut self) {
        self.glow.develop(&mut self.px, self.w);
        self.glow.clear();
    }
}

impl From<Rgb> for Paint<'_> {
    fn from(c: Rgb) -> Self {
        Paint::Flat(c)
    }
}

/// A paint's colors, 256 of them along it.
fn table(paint: Paint) -> [[u8; 4]; 256] {
    match paint {
        Paint::Flat(c) => [bgr(c); 256],
        Paint::Along(.., stops) | Paint::Round(.., stops) => std::array::from_fn(|i| bgr(along(stops, i as f32 / 255.0))),
    }
}

/// Less than a step of a gradient or two, by the pixel, so that its steps don't show.
const DITHER: [[f32; 4]; 4] = [[0.0, 1.06, 0.32, 1.32], [1.56, 0.56, 1.82, 0.82], [0.44, 1.44, 0.18, 1.18], [1.94, 0.94, 1.68, 0.68]];

#[cfg(test)]
mod tests;
