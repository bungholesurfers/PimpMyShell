//! The PimpStar's logo on the pop-out, and the box's boot screen with it: the set's logo (pimpcast.rs's `logo`, a star and the
//! name in the TVs' letters, 44 by 11 dots) drawn again as shapes, smooth at any size, and turned on the same three axes at the
//! same rates (`turned`), so that it's in the same place in its tumble as the set's at every moment.
//!
//! The logo's laid down once, flat, as a picture a little finer than it's ever shown (`Logo`), each pixel's color with how much
//! of it there is; each frame of the tumble looks it up from the screen's pixels back, four looks a pixel, as the set does.

use super::pic::{Pic, Rect, Rgb, mix};
use super::sans::{Face, Paint};
use super::{AMBER, BAND, LOGO_H, LOGO_W, turned};

/// How many of the logo's pixels to a dot of the set's: on the feed a dot's 11.25 pixels; this is finer, for the turns.
const TEXEL: f32 = 16.0;

/// The logo, flat: `w` by `h` pixels, `TEXEL` to a dot, each pixel's color premultiplied by its cover, and its cover.
pub(super) struct Logo {
    w: usize,
    h: usize,
    px: Vec<[u8; 4]>,
}

const STAR_LIGHT: Rgb = [120, 186, 252];
const STAR_DARK: Rgb = [10, 56, 150];
const STAR_EDGE: Rgb = [4, 22, 72];
const PIMP_TOP: Rgb = [72, 72, 84];
const PIMP_FOOT: Rgb = [6, 6, 10];
const STAR_TOP: Rgb = [40, 128, 220];
const STAR_FOOT: Rgb = [12, 64, 150];

/// A four-pointed star's outline round (`cx`, `cy`), `r` to its points: its sides drawn in.
pub(super) fn star_points(cx: f32, cy: f32, r: f32) -> Vec<(f32, f32)> {
    (0..96)
        .map(|i| {
            let a = i as f32 / 96.0 * std::f32::consts::TAU;
            let (s, c) = a.sin_cos();
            // A superellipse with a power under one: its sides curve in, to points on the axes.
            let k = (c.abs().powf(0.55) + s.abs().powf(0.55)).powf(-1.0 / 0.55);
            (cx + r * k * c, cy + r * k * s)
        })
        .collect()
}

/// Whether `p` is inside `points` closed up, and how far it is from their edge.
pub(super) fn inside(points: &[(f32, f32)], p: (f32, f32)) -> (bool, f32) {
    let (mut d, mut inside) = (f32::MAX, false);
    for i in 0..points.len() {
        let (a, b) = (points[i], points[(i + 1) % points.len()]);
        let (pa, ba) = ((p.0 - a.0, p.1 - a.1), (b.0 - a.0, b.1 - a.1));
        let t = ((pa.0 * ba.0 + pa.1 * ba.1) / (ba.0 * ba.0 + ba.1 * ba.1).max(1e-9)).clamp(0.0, 1.0);
        d = d.min(((pa.0 - ba.0 * t).powi(2) + (pa.1 - ba.1 * t).powi(2)).sqrt());
        if (a.1 > p.1) != (b.1 > p.1) && p.0 < (b.0 - a.0) * (p.1 - a.1) / (b.1 - a.1) + a.0 {
            inside = !inside;
        }
    }
    (inside, d)
}

impl Logo {
    pub fn new() -> Logo {
        let (w, h) = ((LOGO_W as f32 * TEXEL) as usize, (LOGO_H as f32 * TEXEL) as usize);
        let mut px = vec![[0u8; 4]; w * h];
        let over = |px: &mut Vec<[u8; 4]>, x: i32, y: i32, color: Rgb, a: f32| {
            if x < 0 || y < 0 || x as usize >= w || y as usize >= h || a <= 0.0 {
                return;
            }
            let p = &mut px[y as usize * w + x as usize];
            for i in 0..3 {
                p[i] = (f32::from(color[i]) * a + f32::from(p[i]) * (1.0 - a)).round() as u8;
            }
            p[3] = (255.0 * a + f32::from(p[3]) * (1.0 - a)).round() as u8;
        };
        // The star: a gradient from its top left, and a dark edge.
        let star = star_points(5.5 * TEXEL, 5.5 * TEXEL, 5.4 * TEXEL);
        for y in 0..(11.0 * TEXEL) as i32 {
            for x in 0..(11.0 * TEXEL) as i32 {
                let p = (x as f32 + 0.5, y as f32 + 0.5);
                let (is_in, d) = inside(&star, p);
                let signed = if is_in { -d } else { d };
                let a = (0.5 - signed).clamp(0.0, 1.0);
                if a > 0.0 {
                    let along = (p.0 + p.1) / (22.0 * TEXEL);
                    let edge = ((signed + TEXEL * 0.45) / (TEXEL * 0.3)).clamp(0.0, 1.0);
                    // A glint across its middle, where the light catches it.
                    let glint = (1.0 - ((p.0 - p.1).abs() / (TEXEL * 1.6))).max(0.0) * 0.35;
                    let color = mix(mix(mix(STAR_LIGHT, STAR_DARK, along * 1.15), [255, 255, 255], glint), STAR_EDGE, edge);
                    over(&mut px, x, y, color, a);
                }
            }
        }
        // The name, PIMP in black and STAR in blue, as wide as the set's and in the middle of the logo's height.
        let probe = Face::new(100.0, 21.0).tracked(15.0);
        let k = (30.5 * TEXEL) / probe.width("PIMPSTAR") as f32;
        let face = Face { cap: 100.0 * k, weight: 21.0 * k, track: 15.0 * k, ..Face::new(0.0, 0.0) };
        let (x0, y0) = ((12.6 * TEXEL) as i32, ((LOGO_H as f32 * TEXEL - face.cap) / 2.0).round() as i32);
        let cap = face.cap;
        for (word, top, foot, x) in [("PIMP", PIMP_TOP, PIMP_FOOT, x0), ("STAR", STAR_TOP, STAR_FOOT, x0 + face.width("PIMP") as i32 + face.track as i32)] {
            face.each(word, x, y0, |px_, py, a| over(&mut px, px_, py, mix(top, foot, (py - y0) as f32 / cap), a));
        }
        Logo { w, h, px }
    }

    /// The color and cover at (`u`, `v`), in the logo's dots, between its pixels.
    fn sample(&self, u: f32, v: f32) -> [f32; 4] {
        let (x, y) = (u * TEXEL - 0.5, v * TEXEL - 0.5);
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        let at = |xi: i32, yi: i32| -> [f32; 4] {
            if xi < 0 || yi < 0 || xi as usize >= self.w || yi as usize >= self.h {
                return [0.0; 4];
            }
            self.px[yi as usize * self.w + xi as usize].map(f32::from)
        };
        let (a, b, c, d) = (at(x0 as i32, y0 as i32), at(x0 as i32 + 1, y0 as i32), at(x0 as i32, y0 as i32 + 1), at(x0 as i32 + 1, y0 as i32 + 1));
        std::array::from_fn(|i| (a[i] * (1.0 - fx) + b[i] * fx) * (1.0 - fy) + (c[i] * (1.0 - fx) + d[i] * fx) * fy)
    }
}

/// The values of x for which `a` x + `b` is from `lo` to `hi`, if any.
fn span(a: f32, b: f32, lo: f32, hi: f32) -> Option<(f32, f32)> {
    if a.abs() < 1e-6 {
        return (lo..=hi).contains(&b).then_some((f32::MIN, f32::MAX));
    }
    let (p, q) = ((lo - b) / a, (hi - b) / a);
    Some((p.min(q), p.max(q)))
}

/// The gray behind the logo, at row `y` of `tall`: lighter in the middle, as a lit backdrop is.
fn backdrop(y: usize, tall: usize) -> Rgb {
    let k = y as f32 / tall.max(1) as f32;
    let lift = 1.0 - (k - 0.45).abs() * 2.0;
    mix([196, 197, 202], [230, 230, 234], lift.clamp(0.0, 1.0))
}

/// The box's boot screen in `r` of `p`, `ms` into the boot: the logo turning over the gray, over a band of the box's details,
/// their words inside what's title safe of `r`. Returns the part that moves (the gray).
pub(super) fn boot(p: &mut Pic, r: Rect, logo: &Logo, ms: i64, band_too: bool) -> Rect {
    let gray_h = r.h * 3 / 4;
    for y in 0..gray_h {
        p.rect(r.x as i32, (r.y + y) as i32, r.w as i32, 1, backdrop(y, gray_h));
    }
    // A dot of the logo, here: what the set's 64 across are, across this.
    let k = r.w as f32 / super::W as f32;
    let [a, b, d, e] = turned(ms as f32);
    let det = a * e - b * d;
    if det.abs() > 0.02 {
        let (cx, cy) = (r.x as f32 + r.w as f32 / 2.0, r.y as f32 + gray_h as f32 / 2.0);
        let (hw, hh) = (LOGO_W as f32 / 2.0, LOGO_H as f32 / 2.0);
        // Turned away from the light, it's a little darker.
        let lit = 0.78 + 0.22 * det.abs().min(1.0);
        // Seen nearly flat on, a look a pixel between the logo's own pixels is smooth enough; turned further, four.
        let looks: &[(f32, f32)] = if det.abs() > 0.6 { &[(0.5, 0.5)] } else { &[(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] };
        for y in r.y..r.y + gray_h {
            // Where on this row the logo is: where both of its coordinates are inside it, a pixel either side.
            let py = (y as f32 + 0.5 - cy) / k;
            let (Some(across), Some(down)) = (span(e / det, -b * py / det, -hw, hw), span(-d / det, a * py / det, -hh, hh)) else { continue };
            let (from, to) = (across.0.max(down.0), across.1.min(down.1));
            if from > to {
                continue;
            }
            let x0 = ((cx + from * k).floor() as i32 - 1).max(r.x as i32) as usize;
            let x1 = ((cx + to * k).ceil() as i32 + 1).min(r.right() as i32).max(x0 as i32) as usize;
            let back = backdrop(y - r.y, gray_h);
            for x in x0..x1 {
                let mut seen = [0f32; 4];
                for (ox, oy) in looks {
                    let (px, py) = ((x as f32 + ox - cx) / k, (y as f32 + oy - cy) / k);
                    let (u, v) = ((e * px - b * py) / det + hw, (a * py - d * px) / det + hh);
                    if (0.0..LOGO_W as f32).contains(&u) && (0.0..LOGO_H as f32).contains(&v) {
                        let s = logo.sample(u, v);
                        for i in 0..4 {
                            seen[i] += s[i] / looks.len() as f32;
                        }
                    }
                }
                let cover = seen[3] / 255.0;
                if cover > 0.0 {
                    let color: Rgb = std::array::from_fn(|i| (seen[i] * lit + f32::from(back[i]) * (1.0 - cover)).round().clamp(0.0, 255.0) as u8);
                    p.set(x as i32, y as i32, color);
                }
            }
        }
    }
    let moving = Rect::new(r.x, r.y, r.w, gray_h);
    if band_too {
        band(p, r, gray_h);
    }
    moving
}

/// The band under the logo: the box's details down the left and the badge on the right, inside what's title safe of `r`.
fn band(p: &mut Pic, r: Rect, gray_h: usize) {
    let (x, y, w, h) = (r.x as i32, (r.y + gray_h) as i32, r.w as i32, (r.h - gray_h) as i32);
    p.vgradient(x, y, w, h, [26, 26, 30], BAND);
    p.rect(x, y, w, 1, [70, 70, 78]);
    let safe = super::safe::title(r.w, r.h);
    let (left, right) = (x + safe.x as i32, x + safe.right() as i32);
    // Four lines in what's left of the band above the safe area's foot.
    let room = (r.y + safe.bottom()) as i32 - y;
    let pitch = (room - 4) / 4;
    let cap = (pitch as f32 * 0.72).max(4.0);
    let face = Face::new(cap, (cap * 0.15).max(1.0)).tracked(cap * 0.16);
    // The details the box listed while it booted, as the set's card has them (xdesk.rs): the machine's own words, in English.
    for (i, line) in super::xdesk::CARD_LINES.iter().enumerate() {
        face.draw(p, line, left, y + 6 + i as i32 * pitch, Paint::Down([255, 222, 96], AMBER));
    }
    // The badge: a blue tile with its P, bevelled.
    let side = (pitch * 4 - 6).min(w / 8);
    let (bx, by) = (right - side, y + 6);
    p.vgradient(bx, by, side, side, [40, 96, 210], [0, 30, 120]);
    p.bevel(bx, by, side, side, (side / 24).max(1), ([130, 170, 250], [0, 14, 70]));
    let big = Face::new(side as f32 * 0.62, side as f32 * 0.13);
    big.centred(p, "P", bx + side / 2, by + (side as f32 * 0.19) as i32, [255, 255, 255], Some([0, 16, 70]));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_logo_has_its_star_and_its_name_and_turns_as_the_sets_does() {
        let logo = Logo::new();
        let covered = logo.px.iter().filter(|p| p[3] > 200).count();
        assert!(covered > logo.w * logo.h / 6 && covered < logo.w * logo.h / 2, "{covered}");
        // The star's middle is blue, the P's stem black.
        let mid = logo.sample(5.5, 5.5);
        assert!(mid[2] > mid[0] + 60.0 && mid[3] > 250.0, "{mid:?}");
        let (w, h) = (super::super::FEED_W, super::super::FEED_H);
        let mut p = Pic::new(w, h);
        let r = Rect::new(0, 0, w, h);
        boot(&mut p, r, &logo, 0, true);
        // Square on at the start: the logo's as wide as the set's, 44 of 64 across, in the middle of the gray.
        let row = 180;
        let dark: Vec<usize> = (0..w).filter(|x| p.get(*x, row).iter().map(|v| u32::from(*v)).sum::<u32>() < 400).collect();
        let (left, right) = (w * 10 / 64, w * 54 / 64);
        assert!(dark.first().is_some_and(|x| (left - 20..left + 20).contains(x)) && dark.last().is_some_and(|x| (right - 30..right + 20).contains(x)), "{:?}", (dark.first(), dark.last()));
        // The band's details are inside title safe.
        let safe = super::super::safe::title(w, h);
        let lit: Vec<(usize, usize)> = (h * 3 / 4..h).flat_map(|y| (0..w).map(move |x| (x, y))).filter(|(x, y)| p.get(*x, *y)[0] > 150).collect();
        assert!(!lit.is_empty() && lit.iter().all(|(x, y)| safe.holds(Rect::new(*x, *y, 1, 1))));
    }
}
