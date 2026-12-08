//! RAY SEX OFF and ON: P&D's go at the graphics card maker's RTX OFF and RTX ON, over Jetsung Wang's strut (interview.rs), once
//! the camera on foot has gone round him and backed off in front of him. Two pictures of NOVIDEO's room (pms-livinginabox) side by side,
//! each with its badge: on the left, OFF, the room as a renderer that doesn't trace rays draws it, drawn here and now, every frame,
//! by solid (pms-livinginabox's `plain`: flat, lit from one way, nothing reflected, nothing seen through the glass, no shadow, the teapot
//! cut coarse, jagged), its disco ball turning to show it's drawn live; on the right, ON, the room's photograph, path traced on
//! this PC (novideo.rs). Till it's traced, Lena's the missing texture's checks on the left, and the right is nothing but them.

use super::draw::{Img, Rgb, Role, role, text, width};
use super::mograph::{INK, WHITE, ease_out};
use super::package::Lay;
use crate::iss::solid::{Cam, Ctx, Face, Frame, Mat, V3, color, textured};
use crate::lang::money as t;
use pms_livinginabox::plain::{self, Paint};
use std::sync::LazyLock;

/// When each picture comes in, from the start of RAY SEX (`interview::RAY_SEX_LONG`'s), and how long it takes coming down.
const OFF_AT: i64 = 1300;
const ON_AT: i64 = 2300;
const COMING: i64 = 320;
/// How long the disco ball takes to turn once, in ms.
const DISCO_TURN: f32 = 6000.0;
/// The missing texture's colors.
const MAGENTA: Rgb = [255, 0, 255];
const BLACK: Rgb = [0, 0, 0];
/// ON's green: the graphics card maker's, near enough. OFF's grey.
const GREEN: Rgb = [118, 185, 0];
const GREY: Rgb = [160, 160, 160];

/// pms-livinginabox's x, y and z go as the right hand's thumb and fingers do, solid's as the left's: its room with x turned the other
/// way is the same room to solid's camera, Lena the right way round.
fn to_left(p: [f64; 3]) -> V3 {
    [-p[0] as f32, p[1] as f32, p[2] as f32]
}

fn mat(paint: Paint) -> Mat {
    match paint {
        Paint::Color(c) | Paint::Disco(c) => color(c),
        Paint::Glow(c) => color(c).unlit(),
        Paint::Lena => textured(lena),
        Paint::Bars => textured(bars).unlit(),
    }
}

/// The room's faces as solid has them: what stands still, and the disco ball's tiles.
static ROOM: LazyLock<(Vec<Face>, Vec<Face>)> = LazyLock::new(|| {
    let (mut still, mut disco) = (Vec::new(), Vec::new());
    for f in plain::faces() {
        let pts = f.pts.map(to_left);
        let face = Face { pts, n: to_left(f.n), mat: mat(f.paint), obj: pts, id: 0 };
        if matches!(f.paint, Paint::Disco(_)) {
            disco.push(face);
        } else {
            still.push(face);
        }
    }
    (still, disco)
});

/// The missing texture's checks at (`u`, `v`), each 0 to 1, `n` across.
fn missing(u: f32, v: f32, n: f32) -> Rgb {
    if ((u * n) as i32 + (v * n) as i32) % 2 == 0 { MAGENTA } else { BLACK }
}

/// Lena on the walls, as the room traced has her (novideo.rs's `lena_shown`): `u` across her from her left, `v` up her. Or the
/// missing texture, till she's here.
fn lena(_: &Ctx, _: [i32; 2], u: f32, v: f32, _: V3) -> Rgb {
    let n = pms_livinginabox::LENA_PIXELS;
    match crate::novideo::lena_shown() {
        Some(px) => {
            let (x, y) = (((u * n as f32) as usize).min(n - 1), (((1.0 - v) * n as f32) as usize).min(n - 1));
            let i = (y * n + x) * 3;
            [px[i], px[i + 1], px[i + 2]]
        }
        None => missing(u, 1.0 - v, 4.0),
    }
}

/// PTV's bars on the TV in the corner.
fn bars(_: &Ctx, _: [i32; 2], u: f32, v: f32, _: V3) -> Rgb {
    plain::bars_at(f64::from(u), f64::from(v))
}

/// The room drawn without tracing a ray, `w` by `h`, `s` ms in (the disco ball turns), from where its photograph was taken.
fn off(w: usize, h: usize, s: i64) -> Vec<Rgb> {
    let (still, disco) = &*ROOM;
    let a = std::f32::consts::TAU * (s as f32 / DISCO_TURN).fract();
    let (c, sn) = (a.cos(), a.sin());
    let mid = to_left(plain::DISCO_MIDDLE);
    let spun = |v: V3| [v[0] * c - v[2] * sn, v[1], v[0] * sn + v[2] * c];
    let mut faces = still.clone();
    faces.extend(disco.iter().map(|f| {
        let pts = f.pts.map(|p| {
            let q = spun([p[0] - mid[0], p[1], p[2] - mid[2]]);
            [q[0] + mid[0], q[1], q[2] + mid[2]]
        });
        Face { pts, n: spun(f.n), obj: pts, ..*f }
    }));
    let (eye, at, fov) = pms_livinginabox::photo_camera();
    let cam = Cam::new(to_left(eye), to_left(at), fov as f32, w, h);
    // On the processor, always: a frame of solid's own, never the graphics card's.
    let mut frame = Frame::of(w, h, vec![INK; w * h], vec![f32::MAX; w * h], vec![0; w * h]);
    frame.draw(&faces, &cam, 0.5, &Ctx::default());
    frame.c
}

/// The room's photograph (novideo.rs's `photo`) at (`u`, `v`), each 0 to 1 from its top left, its pixels blended; or the checks.
fn on(photo: Option<&[u8]>, u: f32, v: f32) -> Rgb {
    let Some(px) = photo else { return missing(u, v * 9.0 / 16.0, 8.0) };
    let (w, h) = (pms_livinginabox::PHOTO_W, pms_livinginabox::PHOTO_H);
    let (x, y) = ((u * w as f32 - 0.5).clamp(0.0, (w - 1) as f32), (v * h as f32 - 0.5).clamp(0.0, (h - 1) as f32));
    let (x0, y0) = (x as usize, y as usize);
    let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
    let (fx, fy) = (x - x0 as f32, y - y0 as f32);
    let at = |x: usize, y: usize, c: usize| f32::from(px[(y * w + x) * 3 + c]);
    std::array::from_fn(|c| {
        let top = at(x0, y0, c) * (1.0 - fx) + at(x1, y0, c) * fx;
        let bottom = at(x0, y1, c) * (1.0 - fx) + at(x1, y1, c) * fx;
        (top * (1.0 - fy) + bottom * fy).round() as u8
    })
}

/// A badge, its top left at (`x`, `top`), at `d` pixels a dot: RAY over SEX, and beside them OFF, or ON, big. How wide it is.
fn badge(img: &mut Img, x: i32, top: i32, d: i32, lit: bool) -> i32 {
    let _caption = role(Role::Caption);
    let ray_sex = t::RAY_SEX.t();
    let lines: Vec<&str> = ray_sex.lines().collect();
    let word = if lit { t::RAY_SEX_ON.t() } else { t::RAY_SEX_OFF.t() };
    let (pad, gap) = (2 * d, 2 * d);
    let tall = lines.len() as i32 * 5 * d + (lines.len() as i32 - 1).max(0) * gap;
    let big = ((tall * 2 + 5) / 10).max(d + 1);
    let left = lines.iter().map(|l| width(l, d)).max().unwrap_or(0);
    let wide = pad + left + 2 * d + width(word, big) + pad;
    let bottom = top + tall + 2 * pad;
    img.rect(x, top, wide, tall + 2 * pad, INK);
    let rim = (d / 2).max(1);
    let edge = if lit { GREEN } else { GREY };
    for (rx, ry, rw, rh) in [(x, top, wide, rim), (x, bottom - rim, wide, rim), (x, top, rim, tall + 2 * pad), (x + wide - rim, top, rim, tall + 2 * pad)] {
        img.rect(rx, ry, rw, rh, edge);
    }
    for (k, line) in lines.iter().enumerate() {
        text(img, line, x + pad, top + pad + k as i32 * (5 * d + gap), d, WHITE);
    }
    text(img, word, x + pad + left + 2 * d, top + pad + (tall - 5 * big) / 2, big, edge);
    wide
}

/// RAY SEX over the top of the picture, `s` ms after it starts, the picture `rows` tall: OFF on the left, ON on the right, each
/// coming down from above in its turn.
pub(super) fn over(img: &mut Img, lay: &Lay, s: i64, rows: i32) {
    let g = (lay.w / 40).max(2);
    let span = lay.right - lay.left;
    let pw = ((span - g) / 2).max(16);
    let ph = pw * 9 / 16;
    // Under SLO-MO's tag, in the top left.
    let top = lay.top + 9 * lay.t;
    if top + ph > rows {
        return;
    }
    let d = (ph / 48).max(1);
    let photo = crate::novideo::photo();
    for (lit, at, x) in [(false, OFF_AT, lay.left), (true, ON_AT, lay.left + pw + g)] {
        if s < at {
            continue;
        }
        let k = ease_out(((s - at) as f32 / COMING as f32).min(1.0));
        let y = top - ((1.0 - k) * (top + ph) as f32) as i32;
        let (w, h) = (pw as usize, ph as usize);
        let picture: Vec<Rgb> = if lit { (0..w * h).map(|i| on(photo, (i % w) as f32 / w as f32, (i / w) as f32 / h as f32)).collect() } else { off(w, h, s) };
        let rim = (d / 2).max(1);
        img.rect(x - rim, y - rim, pw + 2 * rim, ph + 2 * rim, INK);
        for (i, c) in picture.into_iter().enumerate() {
            img.set(x + (i % w) as i32, y + (i / w) as i32, c);
        }
        // A flash on it as it lands.
        let landed = s - at - COMING;
        if (0..120).contains(&landed) {
            img.rect_mix(x, y, pw, ph, WHITE, 0.6 * (1.0 - landed as f32 / 120.0));
        }
        // In its top left, where there's only the red wall and the ceiling: the balls and the rug are low on the left, the TV low
        // on the right.
        badge(img, x + g / 2, y + g / 2, d, lit);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_room_drawn_without_rays_is_the_photographs() {
        // Lena on the back wall, in the middle of the picture, as the photograph has her; the red wall on the left, the green on
        // the right; the ceiling's light lit, as bright drawn as it is.
        let (w, h) = (192, 108);
        let c = off(w, h, 0);
        let at = |x: usize, y: usize| c[y * w + x];
        let [r, g, b] = at(4, h / 2);
        assert!(r > 2 * g && r > 2 * b, "red on the left: {:?}", at(4, h / 2));
        let [r, g, b] = at(w - 5, h / 2);
        assert!(g > r + 24 && g > b + 24, "green on the right: {:?}", at(w - 5, h / 2));
        assert!((w / 2 - 6..w / 2 + 6).any(|x| [MAGENTA, BLACK].contains(&at(x, h / 2 - 4))), "Lena's the checks till she's here");
        assert!(c.contains(&[255, 255, 255]), "the light, unlit");
        // And the photograph's checks, till it's traced.
        assert_eq!(on(None, 0.01, 0.01), MAGENTA);
        assert_eq!(on(None, 0.13, 0.01), BLACK);
    }
}
