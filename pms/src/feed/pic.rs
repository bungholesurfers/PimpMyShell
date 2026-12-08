//! A picture a feed draws on (THC's pimpcast/feed.rs, P&D's money/feed.rs), and the few things it draws with: boxes, gradients, a bevel, a copy of part of another
//! picture, and a pixel laid over what's there. BGRA, opaque, top row first, as a TV's are.

use crate::tv::Canvas;

pub(crate) type Rgb = [u8; 3];

/// A part of a picture: left, top, width, height.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) struct Rect {
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
}

impl Rect {
    pub const fn new(x: usize, y: usize, w: usize, h: usize) -> Rect {
        Rect { x, y, w, h }
    }
}

pub(crate) struct Pic {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u8>,
}

pub(crate) fn mix(a: Rgb, b: Rgb, k: f32) -> Rgb {
    let k = k.clamp(0.0, 1.0);
    std::array::from_fn(|i| (f32::from(a[i]) + (f32::from(b[i]) - f32::from(a[i])) * k).round() as u8)
}

impl Pic {
    pub fn new(w: usize, h: usize) -> Pic {
        Pic { w, h, px: vec![255; w * h * 4] }
    }

    pub fn canvas(&mut self) -> Canvas<'_> {
        Canvas { w: self.w, h: self.h, px: &mut self.px }
    }

    #[inline]
    pub fn set(&mut self, x: i32, y: i32, [r, g, b]: Rgb) {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
            let i = (y as usize * self.w + x as usize) * 4;
            self.px[i..i + 4].copy_from_slice(&[b, g, r, 255]);
        }
    }

    #[inline]
    pub fn get(&self, x: usize, y: usize) -> Rgb {
        let i = (y * self.w + x) * 4;
        [self.px[i + 2], self.px[i + 1], self.px[i]]
    }

    /// `color` over what's there, `k` of it (0 none, 1 all).
    #[inline]
    pub fn blend(&mut self, x: i32, y: i32, color: Rgb, k: f32) {
        if k <= 0.0 || x < 0 || y < 0 || x as usize >= self.w || y as usize >= self.h {
            return;
        }
        let was = self.get(x as usize, y as usize);
        self.set(x, y, mix(was, color, k));
    }

    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: Rgb) {
        let (x0, y0) = (x.max(0) as usize, y.max(0) as usize);
        let (x1, y1) = (((x + w).max(0) as usize).min(self.w), ((y + h).max(0) as usize).min(self.h));
        let [r, g, b] = color;
        for py in y0..y1 {
            let row = &mut self.px[(py * self.w + x0) * 4..(py * self.w + x1.max(x0)) * 4];
            for p in row.as_chunks_mut::<4>().0 {
                *p = [b, g, r, 255];
            }
        }
    }

    /// From `top` at the top to `bottom` at the bottom.
    pub fn vgradient(&mut self, x: i32, y: i32, w: i32, h: i32, top: Rgb, bottom: Rgb) {
        for row in 0..h {
            self.rect(x, y + row, w, 1, mix(top, bottom, row as f32 / (h - 1).max(1) as f32));
        }
    }

    /// A box's edge, `light` along its top and left and `dark` along its bottom and right, `t` pixels thick.
    pub fn bevel(&mut self, x: i32, y: i32, w: i32, h: i32, t: i32, (light, dark): (Rgb, Rgb)) {
        for i in 0..t {
            self.rect(x + i, y + i, w - 2 * i, 1, light);
            self.rect(x + i, y + i, 1, h - 2 * i, light);
            self.rect(x + i, y + h - 1 - i, w - 2 * i, 1, dark);
            self.rect(x + w - 1 - i, y + i, 1, h - 2 * i, dark);
        }
    }

    /// `color` over a box of what's there, `k` of it: a shade, a glow.
    pub fn shade(&mut self, x: i32, y: i32, w: i32, h: i32, color: Rgb, k: f32) {
        let (x0, y0) = (x.max(0), y.max(0));
        let (x1, y1) = ((x + w).min(self.w as i32), (y + h).min(self.h as i32));
        for py in y0..y1 {
            for px in x0..x1 {
                self.blend(px, py, color, k);
            }
        }
    }

    /// A soft shadow under a box, down and right of it, on what's there.
    pub fn shadow(&mut self, x: i32, y: i32, w: i32, h: i32, color: Rgb) {
        for i in 0..5 {
            self.shade(x + 2 + i, y + 2 + i, w - i, h - i, color, 0.09);
        }
    }

    /// A box's outline, a pixel thick.
    pub fn frame(&mut self, x: i32, y: i32, w: i32, h: i32, color: Rgb) {
        self.bevel(x, y, w, h, 1, (color, color));
    }

    /// `from`'s part `r` copied in at (`x`, `y`), whatever of it lands on this one.
    pub fn blit(&mut self, from: &Pic, r: Rect, x: i32, y: i32) {
        for row in 0..r.h as i32 {
            let (dy, sy) = (y + row, r.y as i32 + row);
            if dy < 0 || dy as usize >= self.h || sy < 0 || sy as usize >= from.h {
                continue;
            }
            // The columns that are on both.
            let left = 0.max(-x).max(-(r.x as i32));
            let right = (r.w as i32).min(self.w as i32 - x).min(from.w as i32 - r.x as i32);
            if right <= left {
                continue;
            }
            let (d0, s0) = ((dy as usize * self.w + (x + left) as usize) * 4, (sy as usize * from.w + r.x + left as usize) * 4);
            let n = (right - left) as usize * 4;
            self.px[d0..d0 + n].copy_from_slice(&from.px[s0..s0 + n]);
        }
    }

    /// All of `from` copied in at (`x`, `y`).
    pub fn put(&mut self, from: &Pic, x: i32, y: i32) {
        self.blit(from, Rect::new(0, 0, from.w, from.h), x, y);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_lands_off_the_picture_is_left_out() {
        let mut p = Pic::new(10, 10);
        p.rect(-5, -5, 8, 8, [1, 2, 3]);
        assert_eq!(p.get(2, 2), [1, 2, 3]);
        assert_eq!(p.get(3, 3), [255, 255, 255]);
        let mut from = Pic::new(4, 4);
        from.rect(0, 0, 4, 4, [9, 9, 9]);
        p.put(&from, 8, -2);
        assert_eq!(p.get(9, 1), [9, 9, 9]);
        assert_eq!(p.get(9, 2), [255, 255, 255]);
        p.put(&from, -3, 7);
        assert_eq!(p.get(0, 9), [9, 9, 9]);
        assert_eq!(p.get(1, 9), [255, 255, 255]);
    }

    #[test]
    fn a_gradient_goes_from_one_to_the_other() {
        let mut p = Pic::new(3, 5);
        p.vgradient(0, 0, 3, 5, [0, 0, 0], [200, 100, 40]);
        assert_eq!(p.get(1, 0), [0, 0, 0]);
        assert_eq!(p.get(1, 4), [200, 100, 40]);
        assert_eq!(p.get(1, 2), [100, 50, 20]);
    }
}
