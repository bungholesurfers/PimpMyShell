//! What a shot does to the finished picture, besides its camera (timeline's `Fx`): a whip pan's or a whip tilt's smear, a wash
//! toward white, the bridge's bad matrix (the picture sheared) and its broken link (blocks a step out of place), and the Monte
//! Carlo grain of a few samples a pixel. The shake is the show's (`look`); the fisheye, the fog and the one depth pass are the
//! scene's.

use super::timeline::Fx;
use crate::money::draw::{Img, Rgb};
use crate::money::market::hash2;
use crate::money::mograph::{WHITE, whip};

/// Over the rows above `rows`, `s` ms in.
pub(in crate::money) fn post(img: &mut Img, rows: i32, s: i64, fx: &Fx) {
    let rows = rows.clamp(0, img.h as i32);
    if fx.shear.abs() > 0.001 {
        sheared(img, rows, fx.shear);
    }
    if fx.blocks {
        blocks(img, rows, s);
    }
    if fx.spp > 0 {
        grain(img, rows, s, fx.spp);
    }
    whip(img, fx.whip.0, fx.whip.1);
    if fx.tilt > 0.02 {
        tilted(img, rows, fx.tilt);
    }
    img.wash(WHITE, fx.white.clamp(0.0, 1.0));
}

/// Each row pushed sideways by how far it is from the middle, `k` of a pixel a row: the picture leaning as a matrix gone wrong
/// leans it, its edges stretched.
fn sheared(img: &mut Img, rows: i32, k: f32) {
    let w = img.w as i32;
    let mid = rows / 2;
    let mut src: Vec<Rgb> = vec![[0; 3]; img.w];
    for y in 0..rows {
        let push = (k * (y - mid) as f32) as i32;
        if push == 0 {
            continue;
        }
        for (x, c) in src.iter_mut().enumerate() {
            *c = img.get(x as i32, y);
        }
        for x in 0..w {
            img.set(x, y, src[(x - push).clamp(0, w - 1) as usize]);
        }
    }
}

/// The link breaking up, as the call's does: blocks, some a step out of place or their colours swapped, a new deal every 66 ms.
fn blocks(img: &mut Img, rows: i32, s: i64) {
    let w = img.w as i32;
    let b = (w / 24).max(3);
    let step = (s / 66) as u32;
    for by in (0..rows).step_by(b as usize) {
        for bx in (0..w).step_by(b as usize) {
            let h = hash2(step, (by * 977 + bx) as u32 ^ 0x5eed);
            let (sx, sy) = if h.is_multiple_of(7) { (bx + b, by) } else if h.is_multiple_of(11) { (bx, (by - b).max(0)) } else { (bx, by) };
            let c = img.get(sx + b / 2, sy + b / 2);
            let c = if h.is_multiple_of(13) { [c[1], c[0], c[2]] } else { c };
            img.rect(bx, by, b.min(w - bx), b.min(rows - by), c);
        }
    }
}

/// A path tracer's noise at `spp` samples a pixel: each pixel off by about one over the square root of them, in light, a new
/// draw every frame as a render refining would show it.
fn grain(img: &mut Img, rows: i32, s: i64, spp: u32) {
    let amp = 0.9 / (spp as f32).sqrt();
    let frame = (s / 50) as u32;
    for y in 0..rows {
        for x in 0..img.w as i32 {
            let h = hash2(frame ^ (y as u32).wrapping_mul(0x9e37_79b9), x as u32);
            // A pixel's error, most of them small and a few fireflies.
            let r = (h & 0xffff) as f32 / 65535.0;
            let e = if h >> 28 == 0 { 1.5 } else { (r - 0.5) * 2.0 * amp };
            let c = img.get(x, y);
            let k = 1.0 + e;
            img.set(x, y, c.map(|v| (v as f32 * k).clamp(0.0, 255.0) as u8));
        }
    }
}

/// The picture smeared down its columns, as a whip tilt does: each pixel averaged over `k` of a third of the height.
fn tilted(img: &mut Img, rows: i32, k: f32) {
    if rows <= 0 {
        return;
    }
    let reach = ((rows as f32 / 3.0) * k).max(1.0) as i32;
    let mut col: Vec<Rgb> = vec![[0; 3]; rows.max(0) as usize];
    for x in 0..img.w as i32 {
        for (y, c) in col.iter_mut().enumerate() {
            *c = img.get(x, y as i32);
        }
        let at = |y: i32| col[y.clamp(0, rows - 1) as usize];
        let mut sum = [0u32; 3];
        for y in -reach..=reach {
            let c = at(y);
            for i in 0..3 {
                sum[i] += u32::from(c[i]);
            }
        }
        let n = (2 * reach + 1) as u32;
        for y in 0..rows {
            img.set(x, y, [(sum[0] / n) as u8, (sum[1] / n) as u8, (sum[2] / n) as u8]);
            let (gone, comes) = (at(y - reach), at(y + reach + 1));
            for i in 0..3 {
                sum[i] = sum[i] + u32::from(comes[i]) - u32::from(gone[i]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_to_do_leaves_the_picture_as_it_was() {
        let mut img = Img::new(64, 48);
        for y in 0..48 {
            for x in 0..64 {
                img.set(x, y, [(x * 4) as u8, (y * 5) as u8, 90]);
            }
        }
        let before = img.px.clone();
        post(&mut img, 48, 1234, &Fx::default());
        assert_eq!(img.px, before);
        post(&mut img, 48, 1234, &Fx { shear: 0.3, blocks: true, spp: 4, whip: (0.5, 1), tilt: 0.4, white: 0.2, ..Fx::default() });
        assert_ne!(img.px, before);
    }
}
