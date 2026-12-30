//! Light, laid over a picture once everything with an edge is on it: what's added here adds up past white, bleeds, streaks away from a lamp,
//! and lingers. It's kept at a quarter of the picture's size each way, since light has no edges, which is what makes it cheap; and it's shown
//! by the screen's own sum, so that it brightens what's under it and never wraps round.

use super::ink::{Ink, Path, Place};
use crate::feed::shape::P;

pub(crate) type Light = [f32; 4];

pub(crate) struct Glow {
    w: usize,
    h: usize,
    /// How many of the picture's pixels each of its is, each way; and how many of its own a unit is.
    each: usize,
    k: f32,
    now: Vec<Light>,
    next: Vec<Light>,
    ink: Ink,
    lit: bool,
    toned: Vec<[u8; 4]>,
}

impl Glow {
    pub(super) fn new(w: usize, h: usize, k: f32) -> Glow {
        let each = if h > 200 { 4 } else if h > 90 { 2 } else { 1 };
        let (w, h) = (w.div_ceil(each), h.div_ceil(each));
        Glow { w, h, each, k: k / each as f32, now: vec![[0.0; 4]; w * h], next: vec![[0.0; 4]; w * h], ink: Ink::new(w, h), lit: false, toned: Vec::new() }
    }

    pub fn clear(&mut self) {
        if self.lit {
            self.now.fill([0.0; 4]);
            self.lit = false;
        }
    }

    /// A shape as light, `light` where it covers.
    pub fn fill(&mut self, path: &Path, m: &impl Place, light: [f32; 3]) {
        self.ink.add(path, m, self.k, 1.0);
        self.lit = true;
        let (w, now) = (self.w, &mut self.now);
        self.ink.lay(|y, x, cover| {
            for (p, c) in now[y * w + x..].iter_mut().zip(cover) {
                p[0] += light[0] * c;
                p[1] += light[1] * c;
                p[2] += light[2] * c;
            }
        });
    }

    /// A shape in the light's way: `keep` of what's behind it left.
    pub fn block(&mut self, path: &Path, m: &impl Place, keep: f32) {
        self.ink.add(path, m, self.k, 1.0);
        let (w, now) = (self.w, &mut self.now);
        self.ink.lay(|y, x, cover| {
            for (p, c) in now[y * w + x..].iter_mut().zip(cover) {
                let k = 1.0 - c * (1.0 - keep);
                p.iter_mut().for_each(|v| *v *= k);
            }
        });
    }

    /// A round light, brightest in its middle and none at `r`.
    pub fn spot(&mut self, at: P, r: f32, light: [f32; 3]) {
        // Never smaller than it can be seen, only fainter.
        let far = (r * self.k).max(1.0);
        let less = (r * self.k / far).powi(2);
        let (cx, cy) = (at.0 * self.k, at.1 * self.k);
        if !(cx + cy).is_finite() || cx + far < 0.0 || cy + far < 0.0 {
            return;
        }
        self.lit = true;
        let (x0, x1) = ((cx - far).max(0.0) as usize, ((cx + far).ceil() as usize).min(self.w));
        let (y0, y1) = ((cy - far).max(0.0) as usize, ((cy + far).ceil() as usize).min(self.h));
        let over = 1.0 / (far * far);
        for y in y0..y1 {
            let dy = y as f32 + 0.5 - cy;
            for (x, p) in (x0..x1).zip(&mut self.now[y * self.w + x0.min(self.w)..]) {
                let dx = x as f32 + 0.5 - cx;
                let k = (1.0 - (dx * dx + dy * dy) * over).max(0.0);
                let k = k * k * less;
                p[0] += light[0] * k;
                p[1] += light[1] * k;
                p[2] += light[2] * k;
            }
        }
    }

    /// Spread out by about `r` units each way.
    pub fn blur(&mut self, r: f32) {
        let r = (r * self.k * 0.6).round() as usize;
        if !self.lit || r == 0 {
            return;
        }
        for _ in 0..2 {
            self.boxed(r, true);
            self.boxed(r, false);
        }
    }

    fn boxed(&mut self, r: usize, across: bool) {
        let (w, h) = (self.w, self.h);
        let share = 1.0 / (2 * r + 1) as f32;
        if across {
            for (from, to) in self.now.chunks_exact(w).zip(self.next.chunks_exact_mut(w)) {
                let mut sum = [0.0f32; 4];
                for p in from.iter().take(r + 1) {
                    (0..4).for_each(|c| sum[c] += p[c]);
                }
                for x in 0..w {
                    to[x] = std::array::from_fn(|c| sum[c] * share);
                    let gone = if x >= r { from[x - r] } else { [0.0; 4] };
                    let come = if x + r + 1 < w { from[x + r + 1] } else { [0.0; 4] };
                    (0..4).for_each(|c| sum[c] += come[c] - gone[c]);
                }
            }
        } else {
            // A row of sums, moved down a row at a time.
            let mut sums = vec![[0.0f32; 4]; w];
            for y in 0..=r.min(h - 1) {
                for (s, p) in sums.iter_mut().zip(&self.now[y * w..][..w]) {
                    (0..4).for_each(|c| s[c] += p[c]);
                }
            }
            for y in 0..h {
                for (to, s) in self.next[y * w..][..w].iter_mut().zip(&sums) {
                    *to = std::array::from_fn(|c| s[c] * share);
                }
                if y + r + 1 < h {
                    for (s, p) in sums.iter_mut().zip(&self.now[(y + r + 1) * w..][..w]) {
                        (0..4).for_each(|c| s[c] += p[c]);
                    }
                }
                if y >= r {
                    for (s, p) in sums.iter_mut().zip(&self.now[(y - r) * w..][..w]) {
                        (0..4).for_each(|c| s[c] = (s[c] - p[c]).max(0.0));
                    }
                }
            }
        }
        std::mem::swap(&mut self.now, &mut self.next);
    }

    /// Streaks out of `from`, as long as `long` of the way there (0 to 1), `keep` of the light left at their ends: light through what's cut
    /// out before a lamp. What's lit already stays, `gain` times the streaks laid over it.
    pub fn rays(&mut self, from: P, long: f32, keep: f32, gain: f32) {
        if !self.lit {
            return;
        }
        let (w, h) = (self.w, self.h);
        let (cx, cy) = (from.0 * self.k, from.1 * self.k);
        let was = self.now.clone();
        // Each pass goes half as far again as all the ones before it did, so six reach as sixty-four steps would.
        let mut step = long.clamp(0.0, 0.98) / 2.0;
        let mut dim = keep.max(1e-3).powf(0.5);
        for _ in 0..6 {
            let k = 1.0 - step;
            for y in 0..h {
                let v = cy + (y as f32 + 0.5 - cy) * k - 0.5;
                let v = v.clamp(0.0, h as f32 - 1.001);
                let (iv, fv) = (v as usize, v.fract());
                let (a, b) = (&self.now[iv * w..][..w], &self.now[(iv + 1).min(h - 1) * w..][..w]);
                let to = &mut self.next[y * w..][..w];
                let here = &self.now[y * w..][..w];
                let mut u = cx + (0.5 - cx) * k - 0.5;
                for x in 0..w {
                    let cu = u.clamp(0.0, w as f32 - 1.001);
                    let (iu, fu) = (cu as usize, cu.fract());
                    let j = (iu + 1).min(w - 1);
                    for c in 0..3 {
                        let top = a[iu][c] + (a[j][c] - a[iu][c]) * fu;
                        let low = b[iu][c] + (b[j][c] - b[iu][c]) * fu;
                        to[x][c] = 0.5 * (here[x][c] + (top + (low - top) * fv) * dim);
                    }
                    u += k;
                }
            }
            std::mem::swap(&mut self.now, &mut self.next);
            step /= 2.0;
            dim = dim.sqrt();
        }
        for (p, w) in self.now.iter_mut().zip(&was) {
            for c in 0..3 {
                p[c] = p[c] * gain + w[c];
            }
        }
    }

    /// Its light over a picture `w` pixels wide.
    pub(super) fn develop(&mut self, px: &mut [[u8; 4]], w: usize) {
        if !self.lit {
            return;
        }
        let tone = |v: f32| (255.0 - 255.0 * (-v.max(0.0) * 1.25).exp()) as u8;
        self.toned.clear();
        self.toned.extend(self.now.iter().map(|p| if p[0] + p[1] + p[2] < 0.002 { [0; 4] } else { [tone(p[2]), tone(p[1]), tone(p[0]), 0] }));
        let (lw, lh, n) = (self.w, self.h, self.each);
        if n == 1 {
            screened(px.as_flattened_mut(), self.toned.as_flattened());
            return;
        }
        // Between two rows of light, and along them, in parts of 2n: all of it in sixteen bits, many at a time.
        let (all, shift) = (2 * n as u16, 2 * (2 * n).ilog2());
        let mut line = vec![[0u16; 4]; lw + 2];
        let mut wide = vec![[0u8; 4]; (lw + 1) * n];
        for (y, row) in px.chunks_exact_mut(w).enumerate() {
            let at = (2 * y + 1 + n).saturating_sub(2 * n).min((lh - 1) * 2 * n);
            let (j, k) = (at / (2 * n), (at % (2 * n)) as u16);
            let (a, b) = (&self.toned[j * lw..][..lw], &self.toned[(j + 1).min(lh - 1) * lw..][..lw]);
            let mut any = 0;
            for ((l, a), b) in line[1..].iter_mut().zip(a).zip(b) {
                *l = std::array::from_fn(|c| u16::from(a[c]) * (all - k) + u16::from(b[c]) * k);
                any |= l[0] | l[1] | l[2];
            }
            if any == 0 {
                continue;
            }
            (line[0], line[lw + 1]) = (line[1], line[lw]);
            for (two, out) in line.windows(2).zip(wide.chunks_exact_mut(n)) {
                for (i, p) in out.iter_mut().enumerate() {
                    let k = 2 * i as u16 + 1;
                    *p = std::array::from_fn(|c| ((two[0][c] * (all - k) + two[1][c] * k) >> shift) as u8);
                }
            }
            screened(row.as_flattened_mut(), wide[n / 2..].as_flattened());
        }
    }
}

/// Light over a picture, byte for byte: what neither of them leaves dark.
fn screened(px: &mut [u8], light: &[u8]) {
    for (p, l) in px.iter_mut().zip(light) {
        let (v, l) = (255 - u16::from(*p), 255 - u16::from(*l));
        let both = v * l + 128;
        *p = 255 - ((both + (both >> 8)) >> 8) as u8;
    }
}
