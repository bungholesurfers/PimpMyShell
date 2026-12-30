//! Pictures as things to be moved about: cut-outs, textures, a whole screen flown off in a corner. And the textures everything's roughened with.

use std::sync::OnceLock;

use super::ease::chance;
use super::ink::{Card, Path, Place};
use super::{How, Stage, lay};
use crate::feed::pic::Rgb;
use crate::feed::shape::Map;

/// A picture with holes in it: blue, green, red and how much of it's there; and the same at half the size, and half of that.
#[derive(Clone, Debug, Default)]
pub(crate) struct Sheet {
    pub w: usize,
    pub h: usize,
    pub px: Vec<[u8; 4]>,
    /// The same with each color as much as there is of it, which is what can be mixed.
    mixed: Vec<[u8; 4]>,
    half: Option<Box<Sheet>>,
}

impl Sheet {
    pub fn new(w: usize, h: usize, of: impl Fn(usize, usize) -> (Rgb, f32)) -> Sheet {
        let px = (0..w * h).map(|i| of(i % w, i / w)).map(|([r, g, b], a)| [b, g, r, (a.clamp(0.0, 1.0) * 255.0 + 0.5) as u8]).collect();
        Sheet { w, h, px, ..Sheet::default() }.halved()
    }

    fn halved(mut self) -> Sheet {
        self.mixed = self.px.iter().map(|p| [0, 1, 2, 3].map(|i| if i == 3 { p[3] } else { (u32::from(p[i]) * u32::from(p[3]) / 255) as u8 })).collect();
        if self.w >= 8 && self.h >= 8 {
            let (w, h) = (self.w / 2, self.h / 2);
            let px = (0..w * h)
                .map(|i| {
                    let (x, y) = (i % w * 2, i / w * 2);
                    let four = [y * self.w + x, y * self.w + x + 1, (y + 1) * self.w + x, (y + 1) * self.w + x + 1].map(|i| self.px[i].map(u32::from));
                    let all: u32 = four.iter().map(|p| p[3]).sum();
                    let c = |i: usize| four.iter().map(|p| p[i] * p[3]).sum::<u32>().checked_div(all).unwrap_or(0) as u8;
                    [c(0), c(1), c(2), (all / 4) as u8]
                })
                .collect();
            self.half = Some(Box::new(Sheet { w, h, px, ..Sheet::default() }.halved()));
        }
        self
    }

    /// It, over up to sixteen pixels: from `u` and `v` in it (in 65536ths of its pixels), `du` and `dv` further each time.
    #[inline]
    fn over_run(&self, px: &mut [[u8; 4]], cover: &[f32], [mut u, mut v]: [i32; 2], [du, dv]: [i32; 2], much: f32) {
        use std::arch::x86_64::*;
        let (most_u, most_v) = (((self.w as i32 - 1) << 16) - 1, ((self.h as i32 - 1) << 16) - 1);
        if most_u < 0 || most_v < 0 {
            return;
        }
        for (p, cover) in px.iter_mut().zip(cover) {
            let (cu, cv) = (u.clamp(0, most_u), v.clamp(0, most_v));
            (u, v) = (u.wrapping_add(du), v.wrapping_add(dv));
            let k = (cover * much * 256.0) as i32;
            if k <= 0 {
                continue;
            }
            let at = (cv >> 16) as usize * self.w + (cu >> 16) as usize;
            let (Some(top), Some(low)) = (self.mixed.get(at..at + 2), self.mixed.get(at + self.w..at + self.w + 2)) else { continue };
            // SAFETY: SSE2 is every x86-64's, and both loads are of eight bytes that are there.
            unsafe {
                let zero = _mm_setzero_si128();
                let two = |p: &[[u8; 4]]| _mm_unpacklo_epi8(_mm_loadl_epi64(p.as_ptr().cast()), zero);
                let (top, low) = (two(top), two(low));
                let (fx, fy) = (((cu >> 8) & 255) as i16, ((cv >> 8) & 255) as i16);
                let side = _mm_srli_epi16::<8>(_mm_add_epi16(_mm_mullo_epi16(top, _mm_set1_epi16(256 - fy)), _mm_mullo_epi16(low, _mm_set1_epi16(fy))));
                let c = _mm_srli_epi16::<8>(_mm_add_epi16(_mm_mullo_epi16(side, _mm_set1_epi16(256 - fx)), _mm_mullo_epi16(_mm_unpackhi_epi64(side, side), _mm_set1_epi16(fx))));
                let c = if k < 256 { _mm_srli_epi16::<8>(_mm_mullo_epi16(c, _mm_set1_epi16(k as i16))) } else { c };
                let a = _mm_extract_epi16::<3>(c);
                if a == 0 {
                    continue;
                }
                let was = _mm_unpacklo_epi8(_mm_cvtsi32_si128(i32::from_le_bytes(*p)), zero);
                let now = _mm_add_epi16(c, _mm_srli_epi16::<8>(_mm_mullo_epi16(was, _mm_set1_epi16((256 - (a + (a >> 7))) as i16))));
                *p = (_mm_cvtsi128_si32(_mm_packus_epi16(now, zero)) | 0xff00_0000u32 as i32).to_le_bytes();
            }
        }
    }

    #[inline]
    fn sample(&self, u: f32, v: f32) -> [f32; 4] {
        let (u, v) = ((u - 0.5).clamp(0.0, self.w as f32 - 1.001), (v - 0.5).clamp(0.0, self.h as f32 - 1.001));
        let (x, y) = (u as usize, v as usize);
        let (fx, fy) = (u - x as f32, v - y as f32);
        let at = y * self.w + x;
        let (right, below) = (usize::from(x + 1 < self.w), if y + 1 < self.h { self.w } else { 0 });
        let four = [(self.px[at], (1.0 - fx) * (1.0 - fy)), (self.px[at + right], fx * (1.0 - fy)), (self.px[at + below], (1.0 - fx) * fy), (self.px[at + below + right], fx * fy)];
        let mut out = [0.0; 4];
        for (p, k) in four {
            let a = f32::from(p[3]) * k;
            out[0] += f32::from(p[0]) * a;
            out[1] += f32::from(p[1]) * a;
            out[2] += f32::from(p[2]) * a;
            out[3] += a;
        }
        out
    }
}

/// A flat place in the picture, and the way back from the picture to it.
pub(crate) trait Flat: Place {
    fn back(&self) -> [f32; 9];
}

impl Flat for Card {
    fn back(&self) -> [f32; 9] {
        Card::back(self)
    }
}

impl Flat for Map {
    fn back(&self) -> [f32; 9] {
        let Map([a, b, c, d, e, f]) = self.inverse();
        [a, b, c, d, e, f, 0.0, 0.0, 1.0]
    }
}

impl Stage {
    /// `sheet`, over the box (`x`, `y`, `w`, `h`) of `m`'s own plane.
    pub fn sheet(&mut self, sheet: &Sheet, [x, y, w, h]: [f32; 4], m: &impl Flat, how: How, much: f32) {
        self.cut(&Path::rect(x, y, w, h), sheet, [x, y, w, h], m, how, much);
    }

    /// The same, only where `path` (on the same plane) is.
    pub fn cut(&mut self, path: &Path, sheet: &Sheet, [x, y, w, h]: [f32; 4], m: &impl Flat, how: How, much: f32) {
        let b = m.back();
        // The size that's nearest to how small it's shown, and never smaller.
        let shown = Path::rect(x, y, w, h).moved(m).bounds();
        let mut from = sheet;
        let big = ((shown[2] - shown[0]) * self.k).max((shown[3] - shown[1]) * self.k).max(1.0);
        while let Some(half) = from.half.as_deref()
            && half.w.max(half.h) as f32 >= big
        {
            from = half;
        }
        let (su, sv) = (from.w as f32 / w, from.h as f32 / h);
        let (wide, k, px) = (self.w, 1.0 / self.k, &mut self.px);
        self.ink.add(path, m, self.k, 1.0);
        self.ink.lay(|row, x0, cover| {
            let v = (row as f32 + 0.5) * k;
            let u = (x0 as f32 + 0.5) * k;
            if how == How::Over {
                // Where each sixteenth pixel is in it, and straight on in between: nothing's stood so steep that it shows.
                let at = |i: usize| {
                    let u = u + i as f32 * k;
                    let over = 1.0 / (b[6] * u + b[7] * v + b[8]);
                    [((b[0] * u + b[1] * v + b[2]) * over - x) * su, ((b[3] * u + b[4] * v + b[5]) * over - y) * sv].map(|p| ((p - 0.5).clamp(-8000.0, 8000.0) * 65536.0) as i32)
                };
                let mut from_here = at(0);
                for (n, (px, cover)) in px[row * wide + x0..].chunks_mut(16).zip(cover.chunks(16)).enumerate() {
                    let to = at((n + 1) * 16);
                    let step = [(to[0] - from_here[0]) >> 4, (to[1] - from_here[1]) >> 4];
                    from.over_run(px, cover, from_here, step, much);
                    from_here = to;
                }
                return;
            }
            let (mut a, mut c, mut d) = (b[0] * u + b[1] * v + b[2], b[3] * u + b[4] * v + b[5], b[6] * u + b[7] * v + b[8]);
            for (p, cover) in px[row * wide + x0..].iter_mut().zip(cover) {
                if *cover > 0.002 {
                    let over = 1.0 / d;
                    let s = from.sample((a * over - x) * su, (c * over - y) * sv);
                    if s[3] > 0.5 {
                        let c = [(s[0] / s[3]) as u8, (s[1] / s[3]) as u8, (s[2] / s[3]) as u8, 255];
                        lay(p, c, (s[3] * cover * much * (256.0 / 255.0) + 0.5) as i32, how);
                    }
                }
                (a, c, d) = (a + b[0] * k, c + b[3] * k, d + b[6] * k);
            }
        });
    }
}

/// Specks, 256 by 256: as much lighter as darker.
pub(super) fn speckle() -> &'static [i8] {
    static TILE: OnceLock<Vec<i8>> = OnceLock::new();
    TILE.get_or_init(|| (0..65536u32).map(|i| ((chance(i, 77) + chance(i, 78) - 1.0) * 127.0) as i8).collect())
}

/// Paper, 256 by 256: how much of what's on it each place gives back, for all four of a pixel's bytes.
pub(super) fn fibres() -> &'static [[[u8; 4]; 256]] {
    static TILE: OnceLock<Vec<[[u8; 4]; 256]>> = OnceLock::new();
    TILE.get_or_init(|| {
        let of = |x: usize, y: usize| {
            let long = clouds()[((y * 3) & 255) * 256 + (x & 255)] * 0.6 + clouds()[((y + 90) & 255) * 256 + ((x * 5) & 255)] * 0.4;
            let speck = f32::from(speckle()[y * 256 + x]) / 127.0;
            (0.985 + (long - 0.5) * 0.05 + speck * 0.022).clamp(0.0, 0.999)
        };
        (0..256).map(|y| std::array::from_fn(|x| [(of(x, y) * 256.0) as u8; 4])).collect()
    })
}

/// Clouds, 256 by 256 and the same past its edges, 0 to 1: rough at every size.
pub(crate) fn clouds() -> &'static [f32] {
    static TILE: OnceLock<Vec<f32>> = OnceLock::new();
    TILE.get_or_init(|| {
        let mut out = vec![0.0f32; 65536];
        let mut most = 0.0;
        for (octave, share) in [(4u32, 0.5f32), (8, 0.26), (16, 0.14), (32, 0.08), (64, 0.05)] {
            most += share;
            let n = |x: u32, y: u32| chance((x % octave) * 131 + octave, (y % octave) * 97 + 5);
            for (i, v) in out.iter_mut().enumerate() {
                let (x, y) = ((i % 256) as f32 / 256.0 * octave as f32, (i / 256) as f32 / 256.0 * octave as f32);
                let (ix, iy) = (x as u32, y as u32);
                let (fx, fy) = (super::ease::smooth(x.fract()), super::ease::smooth(y.fract()));
                let top = n(ix, iy) + (n(ix + 1, iy) - n(ix, iy)) * fx;
                let low = n(ix, iy + 1) + (n(ix + 1, iy + 1) - n(ix, iy + 1)) * fx;
                *v += (top + (low - top) * fy) * share;
            }
        }
        out.iter().map(|v| ((v / most - 0.5) * 1.7 + 0.5).clamp(0.0, 1.0)).collect()
    })
}

/// The clouds at a place, a tile of them `size` units across.
pub(crate) fn cloud(x: f32, y: f32, size: f32) -> f32 {
    let at = |v: f32| (v / size * 256.0).rem_euclid(256.0) as usize & 255;
    clouds()[at(y) * 256 + at(x)]
}
