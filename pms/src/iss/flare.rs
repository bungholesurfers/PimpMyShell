//! The Sun in a camera's lens, over a picture already drawn and halved (so the same on solid's pictures and the graphics card's):
//! its glare, and the ghosts of the lens's glass strung along a line from it through the picture's middle; and the Sun's glint
//! off Earth's seas, smaller.
//!
//! The Sun needn't be in the picture: a lens takes light from a little past what it shows, so the glare and the ghosts come in
//! from past its edges, fading out as the Sun gets further from them (`POUR`), and with how far off the way it looks it is.
//! Nothing here is a lens's real optics: it's what looks like one, cheaply. A picture's worked over once, in a pass of sums and
//! a square root for each pixel near the Sun; most of what's far from it is left as it was.

use super::bumps::Rows;
use pms_draw::solid::{Cam, V3};

/// How far past the picture's edge the Sun still pours into it, in halves of the picture (from its middle to the edge being 1).
const POUR: f32 = 1.4;
/// The glare's color, and the glint's (the Sun off water, a little bluer).
const SUN: [f32; 3] = [255.0, 244.0, 222.0];
const GLINT: [f32; 3] = [235.0, 242.0, 255.0];
/// The ghosts: where each is on the line from the Sun through the middle (1 at the Sun, 0 at the middle, -1 as far the other
/// side), how big (of the picture's height, to the corners of a six-sided aperture), how bright and what color.
const GHOSTS: [(f32, f32, f32, [f32; 3]); 7] = [
    (0.62, 0.022, 0.10, [255.0, 220.0, 150.0]),
    (0.25, 0.045, 0.07, [140.0, 255.0, 170.0]),
    (-0.18, 0.030, 0.09, [255.0, 150.0, 220.0]),
    (-0.42, 0.075, 0.06, [130.0, 180.0, 255.0]),
    (-0.70, 0.016, 0.16, [255.0, 240.0, 200.0]),
    (-1.05, 0.120, 0.045, [190.0, 140.0, 255.0]),
    (-1.45, 0.050, 0.07, [120.0, 255.0, 230.0]),
];

/// Where `dir` (a way from the camera) is in the halved picture `w` by `h`, and how far it's off the way the camera looks (its
/// cosine): none if it's behind, or so far aside that it's nowhere near.
fn seen(cam: &Cam, dir: V3, w: f32, h: f32) -> Option<([f32; 2], f32)> {
    let (_, r, u, f, big_f) = cam.basis();
    let d = |a: V3| a[0] * dir[0] + a[1] * dir[1] + a[2] * dir[2];
    let (x, y, z) = (d(r), d(u), d(f));
    let l = (x * x + y * y + z * z).sqrt();
    if z <= 0.12 * l {
        return None;
    }
    // In the halved picture: half the full one's pixels.
    let k = big_f / 2.0 / z;
    Some(([w / 2.0 + x * k, h / 2.0 - y * k], z / l))
}

/// How much of the Sun's disc made it into `rows` (solid's `sun`: each of its pixels hidden where something's in front of it),
/// drawn `col` and `r` across in the picture at twice the size, the Sun the way `dir`: 0 to 1. None where its middle's out of the
/// picture or it's too small in it to tell; what's in its way is the caller's to say then.
pub(crate) fn shown(rows: &Rows, cam: &Cam, dir: V3, r: f32, col: [u8; 3]) -> Option<f32> {
    let (w, h) = (rows.w as f32, rows.h as f32);
    let (at, _) = seen(cam, dir, w, h)?;
    let r = r / 2.0;
    if r < 1.5 || at[0] < 0.0 || at[1] < 0.0 || at[0] >= w || at[1] >= h {
        return None;
    }
    // Its middle and four round it, well inside it (each halved pixel there four of the disc's, or of what hid it).
    let near = |p: [u8; 3]| (0..3).all(|c| (i32::from(p[c]) - i32::from(col[c])).abs() <= 8);
    let (mut inside, mut lit) = (0, 0);
    for (a, b) in [(0.0f32, 0.0f32), (0.35, 0.0), (-0.35, 0.0), (0.0, 0.35), (0.0, -0.35)] {
        let (x, y) = (at[0] + a * r, at[1] + b * r);
        if x < 0.0 || y < 0.0 || x >= w || y >= h {
            continue;
        }
        inside += 1;
        lit += usize::from(near(rows.px[y as usize * rows.w as usize + x as usize]));
    }
    (inside > 0).then_some(lit as f32 / inside as f32)
}

/// How much of the Sun's way `at` is in the picture, by how far past its edge it is: 1 in it, nothing `POUR` past.
fn pouring(at: [f32; 2], w: f32, h: f32) -> f32 {
    let out = ((at[0] - w / 2.0).abs() / (w / 2.0)).max((at[1] - h / 2.0).abs() / (h / 2.0)) - 1.0;
    1.0 - smooth(0.0, POUR, out)
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let k = ((x - a) / (b - a)).clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

#[inline(always)]
fn add(rows: &mut Rows, i: usize, col: [f32; 3], k: f32) {
    let p = &mut rows.px[i];
    *p = std::array::from_fn(|c| (f32::from(p[c]) + col[c] * k).min(255.0) as u8);
}

/// Whether something as bright as the Sun, the way `dir`, would pour any of its light into a picture `w` by `h` through `cam`, with
/// nothing in front of it.
pub(crate) fn reaches(cam: &Cam, dir: V3, w: usize, h: usize) -> bool {
    let (w, h) = (w as f32, h as f32);
    seen(cam, dir, w, h).is_some_and(|(at, ahead)| ahead > 0.0 && pouring(at, w, h) > 0.0)
}

/// The Sun's flare over `rows`, seen through `cam` (the camera the picture was drawn with, at twice its size), the Sun the way
/// `sun` from it and `much` of it to be seen (none down, or behind something), and Earth's glint where `glint` has it.
pub(crate) fn flare(rows: &mut Rows, cam: &Cam, sun: V3, much: f32, glint: Option<(V3, f32)>) {
    let (w, h) = (rows.w as f32, rows.h as f32);
    if w < 2.0 || h < 2.0 {
        return;
    }
    if much > 0.0
        && let Some((at, ahead)) = seen(cam, sun, w, h)
    {
        let s = much * pouring(at, w, h) * ahead * ahead;
        if s > 0.004 {
            glare(rows, at, s);
            ghosts(rows, at, s);
        }
    }
    if let Some((way, bright)) = glint
        && bright > 0.0
        && let Some((at, _)) = seen(cam, way, w, h)
        && (0.0..w).contains(&at[0])
        && (0.0..h).contains(&at[1])
    {
        sparkle(rows, at, bright);
    }
}

/// The glare round the Sun at `at`, `s` of it: a hot core, a halo, a long dim tail, six rays from the aperture's blades, a faint
/// ring, and the veil of light scattered in the lens over the whole picture, more of it on the Sun's side.
fn glare(rows: &mut Rows, at: [f32; 2], s: f32) {
    let (w, h) = (rows.w as usize, rows.h as usize);
    let unit = h as f32;
    // Past where the tail and the rays are under a level of the picture's color there's only the veil, which is cheap: the rest's
    // worked out in the box within that.
    let reach = (0.15 * ((0.14 * s * 255.0).max(1.0) - 1.0).sqrt()).max(0.22 * (0.55 * s * 255.0).max(1.0).ln()).max(0.32) * unit;
    let (x0, x1) = (at[0] - reach, at[0] + reach);
    let (y0, y1) = (at[1] - reach, at[1] + reach);
    for y in 0..h {
        let fy = y as f32 + 0.5;
        let dy = (fy - at[1]) / unit;
        let near_y = (y0..y1).contains(&fy);
        for x in 0..w {
            let fx = x as f32 + 0.5;
            let dx = (fx - at[0]) / unit;
            let rr2 = dx * dx + dy * dy;
            let veil = 0.035 + 0.09 / (1.0 + rr2 / 0.09);
            let mut k = veil;
            if near_y && (x0..x1).contains(&fx) {
                let rr = rr2.sqrt();
                let core = 1.6 * (-rr2 / (0.013 * 0.013)).exp();
                let halo = 0.42 * (-rr / 0.05).exp();
                let tail = 0.14 / (1.0 + rr2 / (0.15 * 0.15));
                // Six rays: cos 3θ from the way to the Sun, without an angle (the cube of dx + i dy), steeply sharpened.
                let c3 = if rr > 1e-6 { (dx * dx * dx - 3.0 * dx * dy * dy) / (rr2 * rr) } else { 1.0 };
                let blade = c3 * c3;
                let blade = blade * blade;
                let blade = blade * blade;
                let blade = blade * blade * blade * blade;
                let rays = 0.55 * blade * (-rr / 0.22).exp();
                let ring = 0.05 * (-((rr - 0.3) / 0.012).powi(2)).exp();
                k += core + halo + tail + rays + ring;
            }
            add(rows, y * w + x, SUN, s * k);
        }
    }
}

/// The lens's ghosts: six-sided, each where it falls on the line from the Sun at `at` through the picture's middle.
fn ghosts(rows: &mut Rows, at: [f32; 2], s: f32) {
    let (w, h) = (rows.w as usize, rows.h as usize);
    let (mx, my) = (w as f32 / 2.0, h as f32 / 2.0);
    for (along, size, bright, col) in GHOSTS {
        let c = [mx + (at[0] - mx) * along, my + (at[1] - my) * along];
        let r = size * h as f32;
        let (x0, x1) = (((c[0] - r - 1.0).floor().max(0.0)) as usize, ((c[0] + r + 1.0).ceil().clamp(0.0, w as f32)) as usize);
        let (y0, y1) = (((c[1] - r - 1.0).floor().max(0.0)) as usize, ((c[1] + r + 1.0).ceil().clamp(0.0, h as f32)) as usize);
        let soft = (1.5 / r).min(0.5);
        for y in y0..y1 {
            let dy = (y as f32 + 0.5 - c[1]) / r;
            for x in x0..x1 {
                let dx = (x as f32 + 0.5 - c[0]) / r;
                // How far out in a hexagon, its corners at 1.
                let hex = dx.abs().max((0.5 * dx + 0.866 * dy).abs()).max((-0.5 * dx + 0.866 * dy).abs()) / 0.866;
                let inside = 1.0 - smooth(1.0 - soft, 1.0, hex);
                if inside > 0.0 {
                    add(rows, y * w + x, col, s * bright * inside * (0.55 + 0.45 * hex * hex));
                }
            }
        }
    }
}

/// The glint's sparkle: a pinpoint, a little halo and four short rays.
fn sparkle(rows: &mut Rows, at: [f32; 2], bright: f32) {
    let (w, h) = (rows.w as usize, rows.h as usize);
    let unit = h as f32;
    let reach = 0.05 * unit;
    let (x0, x1) = (((at[0] - reach).floor().max(0.0)) as usize, ((at[0] + reach).ceil().clamp(0.0, w as f32)) as usize);
    let (y0, y1) = (((at[1] - reach).floor().max(0.0)) as usize, ((at[1] + reach).ceil().clamp(0.0, h as f32)) as usize);
    for y in y0..y1 {
        let dy = (y as f32 + 0.5 - at[1]) / unit;
        for x in x0..x1 {
            let dx = (x as f32 + 0.5 - at[0]) / unit;
            let rr2 = dx * dx + dy * dy;
            let rr = rr2.sqrt();
            // Four rays, along the picture's across and up: cos 2θ squared, sharpened.
            let c2 = if rr > 1e-6 { (dx * dx - dy * dy) / rr2 } else { 1.0 };
            let cross = c2 * c2;
            let cross = cross * cross;
            let cross = cross * cross * cross * cross;
            let k = bright * (1.2 * (-rr2 / (0.0035 * 0.0035)).exp() + 0.3 * (-rr / 0.008).exp() + 0.5 * cross * (-rr / 0.012).exp());
            if k > 0.004 {
                add(rows, y * w + x, GLINT, k);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Sun in the middle brightens the middle to white and leaves the corners near what they were; just past the edge it
    /// still pours in; far past it, or behind, nothing changes.
    #[test]
    fn the_sun_pours_in() {
        let cam = Cam::new([0.0; 3], [0.0, 0.0, 10.0], 60.0, 640, 480);
        let blank = || Rows { px: vec![[20, 20, 30]; 320 * 240], w: 320, h: 240 };
        let mut mid = blank();
        flare(&mut mid, &cam, [0.0, 0.0, 1.0], 1.0, None);
        assert_eq!(mid.px[120 * 320 + 160], [255, 255, 255]);
        assert!(mid.px[2 * 320 + 2][0] < 80, "{:?}", mid.px[2 * 320 + 2]);
        // Just past the left edge (the picture's 37.6 degrees from its middle to it), it still reaches in, and the ghosts across.
        let mut aside = blank();
        let past = 42f32.to_radians();
        flare(&mut aside, &cam, [-past.sin(), 0.0, past.cos()], 1.0, None);
        let changed = aside.px.iter().filter(|p| **p != [20, 20, 30]).count();
        assert!(changed > 320 * 240 / 10, "{changed}");
        for dir in [[-(70f32.to_radians().sin()), 0.0, 70f32.to_radians().cos()], [0.0, 0.0, -1.0]] {
            let mut far = blank();
            flare(&mut far, &cam, dir, 1.0, None);
            assert!(far.px.iter().all(|p| *p == [20, 20, 30]), "{dir:?}");
        }
    }
}
