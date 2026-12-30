//! Number One's main program on the Media Pimper's card (feed.rs), polished: its graphics package drawn for 640 by 480 the way a
//! 2000s space agency's channel had its own, rather than as the set's dots ten times as big. Only ever on the feed, at its own size
//! (fine.rs's `own_sizes`); the sets draw as they always have, dot for dot.
//!
//! - **The picture** is the skater's (skate/): his park on the Moon in 3D at the scene's moment, the sky's visitors, and his HUD
//!   with the tank's number, drawn for the card's size, by the graphics card where it can be. Nothing of it is drawn or kept here.
//! - **The graphics package** over it is glass panels in the channel's blue, with a light along their tops, their words in Arial
//!   (the 2000s' Helvetica); the bottom line's icons drawn, not dots. The same package, laid out as the set's (look.rs's `Third`,
//!   its bottom line), so that whatever moves on the set moves the same on the card. And the technical difficulties slide, which
//!   is the whole picture while it's up (`slide`).
//! - **What drifts** on the package between the set's pictures, on the card's own clock (feed.rs's `Moment::Main` and `DRIFT_MS`,
//!   four steps a second): the LIVE box's dot glowing and fading, and now and then a soft light along the glass. Nothing slams,
//!   shakes or flashes.
//!
//! The package changes only with the scene's graphics: it's kept as it was last drawn, a part at a time (`Kept`: the bottom line,
//! the notice and the box over the sky, whatever has the bottom left), each laid again over each of the skater's pictures until
//! what it's drawn from changes, so that a picture of his costs his own drawing and a copy, and one part changing isn't the lot
//! drawn again between two of his sixty pictures a second. The bug's asked for with each picture (badge.rs keeps it).

use std::cell::{Cell, RefCell};

use super::look::{self, Paint, Scene};
use crate::feed::fonts::{Cast, Cut, NORMAL};
use crate::feed::sans::Face;
use crate::tv::Canvas;

type Rgb = [u8; 3];

// --- The package's looks --------------------------------------------------------------------------------------------------------

/// A look of the channel's graphics package on the card: its faces, and its panels' colors.
pub(crate) struct Style {
    /// What its words are set in.
    pub label: &'static Cast,
    /// A panel's glass from its top to its foot, and how much of what's behind it shows through.
    pub glass: (Rgb, Rgb),
    pub see: f32,
    /// The light along a panel's top, and how much gloss its upper half has.
    pub rule: Rgb,
    pub gloss: f32,
    /// Its words, and a kicker's tab.
    pub ink: Rgb,
    pub tab: (Rgb, Rgb),
    /// What's lit on the bottom line: the reading a lower third's saying.
    pub lit: (Rgb, Rgb),
    /// How round a panel's corners are, in parts of its height.
    pub round: f32,
}

/// The package's words: Arial for Helvetica, as the 2000s' space agencies set theirs.
pub(crate) static LABEL: Cast = Cast { role: "PTV's package on the card", cuts: &[Cut::new("Arial", 700, NORMAL)], track: 0.01 };
/// A video's credit (the homages', the heavy rotation's), as MTV set its videos' credit tags from 1981 to 2007: in Kabel, a heavy
/// geometric sans with a drop shadow. Windows has no Kabel; Trebuchet MS's bold, round-bowled and a little quirky, is the nearest
/// it ships.
pub(crate) static CREDIT: Cast = Cast { role: "PTV's video credits on the card", cuts: &[Cut::new("Trebuchet MS", 700, NORMAL), Cut::new("Segoe UI", 700, NORMAL), Cut::new("Arial", 700, NORMAL)], track: 0.01 };
/// Mission blue: deep blue glass with a pale rule, as the agency's own channel had in HD.
pub(crate) static BLUE: Style = Style {
    label: &LABEL,
    glass: ([28, 58, 128], [8, 22, 62]),
    see: 0.18,
    rule: [150, 200, 255],
    gloss: 0.16,
    ink: [255, 255, 255],
    tab: ([214, 40, 48], [150, 18, 28]),
    lit: ([60, 130, 230], [24, 70, 170]),
    round: 0.22,
};

thread_local! {
    /// Not drawn polished, for a picture of how it was (a test's).
    static OFF: Cell<bool> = const { Cell::new(false) };
}

/// The package's look: mission blue.
pub(crate) fn style() -> &'static Style {
    &BLUE
}

/// Whether the main program's drawn polished on `c`: on the feed, at its own size.
pub(super) fn wanted(c: &Canvas) -> bool {
    super::fine::own_sizes() && c.h >= 240 && !OFF.get()
}

/// Whether what's drawn now is the card as it was before it was polished (a test's picture of how it was): never, but in a test.
pub(crate) fn as_it_was() -> bool {
    OFF.get()
}

/// `draw`, the main program as it was before it was polished: for a picture of how it was.
#[cfg(test)]
pub(crate) fn unpolished<T>(draw: impl FnOnce() -> T) -> T {
    let was = OFF.replace(true);
    let out = draw();
    OFF.set(was);
    out
}

// --- Pixels ----------------------------------------------------------------------------------------------------------------------

fn f3(c: Rgb) -> [f32; 3] {
    c.map(f32::from)
}

fn u3(c: [f32; 3]) -> Rgb {
    // Rounded to the nearest, a half away from nothing, and kept to a byte: as `v.round().clamp(0.0, 255.0) as u8` has it, to the
    // bit, without `round`'s call for every pixel the package lays (what's cut off is exact, so the half is told exactly).
    c.map(|v| {
        if v >= 255.0 {
            255
        } else if v > 0.0 {
            let whole = v as u8;
            whole + u8::from(v - f32::from(whole) >= 0.5)
        } else {
            0
        }
    })
}

fn mixf(a: [f32; 3], b: [f32; 3], k: f32) -> [f32; 3] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k)
}

fn mix(a: Rgb, b: Rgb, k: f32) -> Rgb {
    u3(mixf(f3(a), f3(b), k.clamp(0.0, 1.0)))
}

fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// `col` laid over pixel (`x`, `y`) of `p`, `k` of it.
fn over(p: &mut Paint, x: i64, y: i64, col: [f32; 3], k: f32) {
    if k <= 0.0 || x < 0 || y < 0 || x >= p.c.w as i64 || y >= p.c.h as i64 {
        return;
    }
    let under = f3(p.get(x, y));
    p.set(x, y, u3(mixf(under, col, k.min(1.0))));
}

// --- Shapes ----------------------------------------------------------------------------------------------------------------------

/// How far (`x`, `y`) is outside a box (left, top, right, bottom) with its corners `r` round: less than 0 inside.
fn sd_box(x: f32, y: f32, b: [f32; 4], r: f32) -> f32 {
    let (cx, cy) = ((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0);
    let r = r.min((b[2] - b[0]) / 2.0).min((b[3] - b[1]) / 2.0).max(0.0);
    let (hx, hy) = ((b[2] - b[0]) / 2.0 - r, (b[3] - b[1]) / 2.0 - r);
    let (qx, qy) = ((x - cx).abs() - hx, (y - cy).abs() - hy);
    // Inside both ways there's no corner to measure to: nothing for `hypot`, the slow part of this, to work out.
    let (ox, oy) = (qx.max(0.0), qy.max(0.0));
    let out = if ox > 0.0 || oy > 0.0 { ox.hypot(oy) } else { 0.0 };
    out + qx.max(qy).min(0.0) - r
}

/// How far (`x`, `y`) is outside a stroke from `a` to `b`, `r` each side, round at its ends.
fn sd_capsule(x: f32, y: f32, a: (f32, f32), b: (f32, f32), r: f32) -> f32 {
    let (px, py, bx, by) = (x - a.0, y - a.1, b.0 - a.0, b.1 - a.1);
    let k = ((px * bx + py * by) / (bx * bx + by * by).max(1e-6)).clamp(0.0, 1.0);
    (px - bx * k).hypot(py - by * k) - r
}

/// How far outside a triangle (its points either way round).
fn sd_triangle(x: f32, y: f32, t: [(f32, f32); 3]) -> f32 {
    let turn = (t[1].0 - t[0].0) * (t[2].1 - t[0].1) - (t[1].1 - t[0].1) * (t[2].0 - t[0].0);
    let sign = if turn < 0.0 { -1.0 } else { 1.0 };
    let mut inside = f32::MIN;
    let mut near = f32::MAX;
    for i in 0..3 {
        let (a, b) = (t[i], t[(i + 1) % 3]);
        let (ex, ey) = (b.0 - a.0, b.1 - a.1);
        let long = ex.hypot(ey).max(1e-6);
        inside = inside.max(-sign * (ex * (y - a.1) - ey * (x - a.0)) / long);
        near = near.min(sd_capsule(x, y, a, b, 0.0));
    }
    if inside > 0.0 { near } else { inside }
}

/// Each pixel of a box (left, top, right, bottom, in pixels), grown `pad`: to `f`, with its middle's position.
fn each_in(p: &mut Paint, b: [f32; 4], pad: f32, mut f: impl FnMut(&mut Paint, i64, i64, f32, f32)) {
    let (w, h) = (p.c.w as i64, p.c.h as i64);
    for y in ((b[1] - pad).floor() as i64).max(0)..((b[3] + pad).ceil() as i64).min(h) {
        for x in ((b[0] - pad).floor() as i64).max(0)..((b[2] + pad).ceil() as i64).min(w) {
            f(p, x, y, x as f32 + 0.5, y as f32 + 0.5);
        }
    }
}

/// A soft solid, `col`, with light on it from the upper left, as the bottom line's icons are: `sd` is how far outside it each point is
/// (pixels), `b` the box it's in, and `depth` how far in its shading goes.
fn pillow(p: &mut Paint, b: [f32; 4], depth: f32, col: Rgb, sd: impl Fn(f32, f32) -> f32) {
    let base = f3(col);
    let lum = (base[0] * 0.3 + base[1] * 0.59 + base[2] * 0.11) / 255.0;
    let (cx, cy, hw, hh) = ((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0, ((b[2] - b[0]) / 2.0).max(1.0), ((b[3] - b[1]) / 2.0).max(1.0));
    let cool = [150.0, 160.0, 190.0];
    each_in(p, b, 1.5, |p, x, y, fx, fy| {
        let d = sd(fx, fy);
        let k = (0.5 - d).clamp(0.0, 1.0);
        if k <= 0.0 {
            return;
        }
        let inside = smooth(0.0, depth.max(1.0), -d);
        let (nx, ny) = ((fx - cx) / hw, (fy - cy) / hh);
        let light = (0.55 - 0.3 * nx - 0.45 * ny).clamp(0.0, 1.0);
        // Its edges toward the dark side and cool, as the light falls off round it; a shine high on its lit side.
        let shaded = mixf(mixf(base, std::array::from_fn(|i| base[i] * 0.55 + cool[i] * 0.12 * lum), 1.0 - inside), base, 0.0);
        let lit = shaded.map(|v| v * (0.86 + 0.26 * light));
        let shine = (1.0 - ((nx + 0.35).hypot(ny + 0.45) / 0.6)).clamp(0.0, 1.0);
        let c = mixf(lit, [255.0; 3], shine * shine * 0.3 * lum);
        over(p, x, y, c, k);
    });
}

/// A soft round light: a core `r` pixels across and a glow `reach` past it, `k` strong.
fn spark(p: &mut Paint, (cx, cy): (f32, f32), r: f32, reach: f32, col: Rgb, k: f32) {
    let c = f3(col);
    let b = [cx - r - reach, cy - r - reach, cx + r + reach, cy + r + reach];
    each_in(p, b, 1.0, |p, x, y, fx, fy| {
        let d = (fx - cx).hypot(fy - cy);
        let core = (r + 0.5 - d).clamp(0.0, 1.0);
        let glow = if reach > 0.0 { (1.0 - (d - r).max(0.0) / reach).clamp(0.0, 1.0).powi(2) * 0.45 } else { 0.0 };
        over(p, x, y, c, (core + glow * (1.0 - core)) * k);
    });
}

/// Lets go of what's kept: the feed's closed.
pub(crate) fn forget() {
    KEPT.set(Kept::default());
}

/// Something else is on (a bump): a part half made isn't finished. What's kept stays, three small boxes: back from the bump, the
/// package is there for the main program's first picture, not all of it drawn again in that one.
pub(crate) fn rest() {
    KEPT.with_borrow_mut(|k| (k.line.half, k.air.half, k.corner.half, k.scratch) = (None, None, None, Scratch::default()));
}

// --- Words ---------------------------------------------------------------------------------------------------------------------------

/// The face `cast` picks, its capitals `cap` pixels tall.
fn face(cast: &'static Cast, cap: f32) -> Face {
    Face::new(cap, cap * 0.2).cast(cast)
}

/// A cover of some pixels: where its top left is, how big, and how much of each pixel's covered.
struct Layer {
    x0: i64,
    y0: i64,
    w: usize,
    h: usize,
    a: Vec<f32>,
}

impl Layer {
    fn new(x0: i64, y0: i64, w: usize, h: usize) -> Layer {
        Layer { x0, y0, w, h, a: vec![0.0; w * h] }
    }

    fn laid(f: Face, text: &str, x: f32, y: f32, pad: i64) -> Layer {
        let (x, y) = (x.round() as i64, y.round() as i64);
        let below = f.below(text).max(0) as i64;
        let grow = f.grow.ceil() as i64;
        let (w, h) = (f.width(text) as i64 + 2 * pad + 2 * grow + (f.cap * 0.3) as i64 + 4, f.cap.ceil() as i64 + below + 2 * pad + 2 * grow + 4);
        let mut l = Layer::new(x - pad - grow - 2, y - pad - grow - 2, w.max(1) as usize, h.max(1) as usize);
        f.each(text, x as i32, y as i32, |px, py, a| l.max_at(i64::from(px), i64::from(py), a));
        l
    }

    fn max_at(&mut self, x: i64, y: i64, a: f32) {
        let (i, j) = (x - self.x0, y - self.y0);
        if i >= 0 && j >= 0 && (i as usize) < self.w && (j as usize) < self.h {
            let at = j as usize * self.w + i as usize;
            self.a[at] = self.a[at].max(a);
        }
    }

    /// Softened, `r` pixels each way: three boxes across, three down.
    fn blurred(&self, r: usize) -> Layer {
        let mut out = Layer { a: self.a.clone(), ..*self };
        if r == 0 {
            return out;
        }
        let mut tmp = vec![0.0f32; out.a.len()];
        let (w, h) = (out.w, out.h);
        let k = 1.0 / (2 * r + 1) as f32;
        for _ in 0..2 {
            for j in 0..h {
                let row = &out.a[j * w..(j + 1) * w];
                let mut sum: f32 = (0..=r).map(|i| row[i.min(w - 1)]).sum::<f32>() + row[0] * r as f32;
                for i in 0..w {
                    tmp[j * w + i] = sum * k;
                    sum += row[(i + r + 1).min(w - 1)] - row[i.saturating_sub(r)];
                }
            }
            for i in 0..w {
                let mut sum: f32 = (0..=r).map(|j| tmp[j.min(h - 1) * w + i]).sum::<f32>() + tmp[i] * r as f32;
                for j in 0..h {
                    out.a[j * w + i] = sum * k;
                    sum += tmp[(j + r + 1).min(h - 1) * w + i] - tmp[j.saturating_sub(r) * w + i];
                }
            }
        }
        out
    }

    /// Laid on `p`, moved by (`dx`, `dy`), in `col`, `k` of it.
    fn paint(&self, p: &mut Paint, (dx, dy): (i64, i64), col: [f32; 3], k: f32) {
        for j in 0..self.h {
            for i in 0..self.w {
                let a = self.a[j * self.w + i];
                if a > 0.0 {
                    over(p, self.x0 + i as i64 + dx, self.y0 + j as i64 + dy, col, a * k);
                }
            }
        }
    }
}

// --- The package ---------------------------------------------------------------------------------------------------------------------

/// A panel of the package, `b` (pixels): glass going from `glass`'s first to its second down it, its corners round as the look has
/// them (its left ones only if `left`), a light along its top and gloss on its upper half, and a soft shadow under it.
fn panel(p: &mut Paint, b: [f32; 4], left: bool, glass: (Rgb, Rgb), st: &Style) {
    let r = (b[3] - b[1]) * st.round;
    let mid = (b[0] + b[2]) / 2.0;
    let sd = |fx: f32, fy: f32| {
        let rr = if fx < mid && !left { 0.0 } else { r };
        sd_box(fx, fy, b, rr)
    };
    let (g0, g1, rule) = (f3(glass.0), f3(glass.1), f3(st.rule));
    let h = (b[3] - b[1]).max(1.0);
    // Each pixel of its box and its shadow's, a row at a time: a band's the widest thing the package draws, so what's the same
    // all along a row (the glass's color) is worked out once for it, and the shadow only where it shows.
    let (cw, ch) = (p.c.w as i64, p.c.h as i64);
    let (left, right) = (((b[0] - 2.0).floor() as i64).max(0), ((b[2] + 6.0).ceil() as i64).min(cw));
    for y in ((b[1] - 2.0).floor() as i64).max(0)..((b[3] + 9.0).ceil() as i64).min(ch) {
        let fy = y as f32 + 0.5;
        let mut row: Option<[f32; 3]> = None;
        for x in left..right {
            let fx = x as f32 + 0.5;
            let d = sd(fx, fy);
            let k = (0.5 - d).clamp(0.0, 1.0);
            // Its shadow, down a little and soft: only where the panel doesn't cover it whole.
            if k < 1.0 {
                let sh = (1.0 - smooth(-3.0, 6.0, sd(fx - 1.0, fy - 3.5))) * 0.5 * (1.0 - k);
                if sh > 0.0 {
                    over(p, x, y, [0.0, 2.0, 12.0], sh);
                }
            }
            if k <= 0.0 {
                continue;
            }
            let c = *row.get_or_insert_with(|| {
                let t = (fy - b[1]) / h;
                let mut c = mixf(g0, g1, smooth(0.0, 1.0, t));
                if t < 0.47 {
                    c = mixf(c, [255.0; 3], st.gloss * (1.0 - t / 0.47 * 0.6));
                }
                let from_top = fy - b[1];
                if from_top < 2.0 {
                    c = mixf(c, rule, 0.9 * (1.0 - from_top / 2.0).max(0.4));
                }
                if b[3] - fy < 1.0 {
                    c = c.map(|v| v * 0.6);
                }
                c
            });
            over(p, x, y, c, k * (1.0 - st.see));
        }
    }
}

/// `text` in the package's face at `d` dots (fine.rs's sizes), the dots' top left at (`x`, `y`), in `col`, with a soft shadow; only
/// what's from `clip`'s first to short of its second across.
fn label(p: &mut Paint, text: &str, (x, y): (i64, i64), d: i64, col: Rgb, clip: (i64, i64)) {
    super::fine::set_in(style().label, || label_in(p, text, (x, y), d, col, clip));
}

/// The same, in the face it's set in now.
fn label_in(p: &mut Paint, text: &str, (x, y): (i64, i64), d: i64, col: Rgb, clip: (i64, i64)) {
    lay(p, super::fine::face(d), text, (x, y + super::fine::lowered(d)), col, clip);
}

/// `text` in `f`, its capitals' top left at (`x`, `top`), in `col`, with a soft shadow if it's light; only what's from `clip`'s
/// first to short of its second across.
fn lay(p: &mut Paint, f: Face, text: &str, (x, top): (i64, i64), col: Rgb, clip: (i64, i64)) {
    let light = f3(col).iter().sum::<f32>() > 380.0;
    let mut l = Layer::laid(f, text, x as f32, top as f32, 3);
    for j in 0..l.h {
        for i in 0..l.w {
            if !(clip.0..clip.1).contains(&(l.x0 + i as i64)) {
                l.a[j * l.w + i] = 0.0;
            }
        }
    }
    if light {
        l.blurred(1).paint(p, (1, 1), [0.0, 4.0, 20.0], 0.55);
    }
    l.paint(p, (0, 0), f3(col), 1.0);
}

/// The technical difficulties slide, polished: the station's bars over two thirds of it and its plate under them, as the set's; PTV's
/// P standing on the plate (the logo's own block letter, bumps.rs's `P_BOXES`: yellow, its blue side out behind it, inked, its
/// shadow soft on the bars) with a plunger in its hand, a red cup on a wooden handle; and its lines in the package's face, inside
/// title safe.
pub(super) fn slide(p: &mut Paint, lines: &[String; 2]) {
    const BARS: [Rgb; 7] = [[192, 192, 192], [192, 192, 0], [0, 192, 192], [0, 192, 0], [192, 0, 192], [192, 0, 0], [0, 0, 192]];
    let (w, h) = (p.c.w as i64, p.c.h as i64);
    let split = h * 2 / 3;
    for y in 0..h {
        for x in 0..w {
            p.set(x, y, if y < split { BARS[((x * 7 / w.max(1)) as usize).min(6)] } else { [0, 0, 0] });
        }
    }
    let d = p.dots(1.0);
    // The P, as tall as the set's (six of its blocks of three dots), its foot on the plate's top edge over the cyan.
    let tall = (18 * d) as f32;
    let k = tall / 580.0;
    let (left, foot) = ((w * 2 / 7 + d) as f32 - 8.0 * k, split as f32);
    let boxes: Vec<[f32; 4]> = super::bumps::P_BOXES.iter().map(|b| [left + (b[0] - 120.0) * k, foot - (640.0 - b[1]) * k, left + (b[2] - 120.0) * k, foot - (640.0 - b[3]) * k]).collect();
    // How much of a pixel at (`x`, `y`) its boxes cover, grown `by`: theirs added, as they meet edge to edge.
    let cover = |x: f32, y: f32, by: f32| boxes.iter().map(|b| (0.5 - sd_box(x, y, *b, 0.0) + by).clamp(0.0, 1.0)).sum::<f32>().min(1.0);
    let (deep, ink) = ((tall * 0.06).round().max(2.0), (d as f32 * 0.3).max(1.5));
    let bound = [left - ink - 2.0, foot - tall - ink - 2.0, left + 520.0 * k + deep + ink + 2.0, foot + 1.0];
    each_in(p, [bound[0], bound[1], bound[2] + deep * 1.5, bound[3]], 1.0, |p, x, y, fx, fy| {
        if fy > foot {
            return;
        }
        let t = ((fy - (foot - tall)) / tall).clamp(0.0, 1.0);
        let front = cover(fx, fy, 0.0);
        // Where its face covers all of a pixel, nothing under it shows.
        if front >= 1.0 {
            return over(p, x, y, mixf([255.0, 232.0, 110.0], [228.0, 178.0, 24.0], t), 1.0);
        }
        // Its side, back to `deep` down and to the right, and how far back the nearest of it is; and the ink round it all.
        let (mut side, mut back, mut inked) = (0.0f32, 1.0f32, 0.0f32);
        for t in 0..=deep as i32 {
            let (sx, sy) = (fx - t as f32, fy - t as f32);
            inked = inked.max(cover(sx, sy, ink));
            if t > 0 {
                let k = cover(sx, sy, 0.0);
                if k > side + 0.01 && side < 1.0 {
                    back = back.min(t as f32 / deep);
                }
                side = side.max(k);
            }
        }
        // Its shadow on the bars, soft, further down and right again.
        let sd = boxes.iter().map(|b| sd_box(fx - deep * 1.6, fy - deep * 1.6, *b, 0.0)).fold(f32::MAX, f32::min);
        let shadow = (0.5 - sd / (deep * 0.8)).clamp(0.0, 1.0) * 0.45 * (1.0 - inked);
        over(p, x, y, [0.0; 3], shadow);
        over(p, x, y, [12.0, 14.0, 24.0], inked);
        over(p, x, y, mixf([46.0, 160.0, 230.0], [16.0, 84.0, 150.0], back), side);
        over(p, x, y, mixf([255.0, 232.0, 110.0], [228.0, 178.0, 24.0], t), front);
    });
    // The plunger in its hand: up from the plate over the green, its cup on the plate.
    let (sx, cup) = (left + 520.0 * k + deep + 3.0 * d as f32, d as f32 * 2.6);
    let stick = ((sx, foot - tall * 0.78), (sx, foot - cup * 0.6));
    let r = d as f32 * 0.42;
    each_in(p, [sx - cup - ink, foot - tall * 0.78 - r - ink, sx + cup + ink, foot], 1.0, |p, x, y, fx, fy| {
        let handle = sd_capsule(fx, fy, stick.0, stick.1, r);
        let dome = if fy > foot { f32::MAX } else { ((fx - sx) / cup).hypot((fy - foot) / (cup * 0.85)) - 1.0 } * cup * 0.85;
        let all = handle.min(dome);
        over(p, x, y, [12.0, 14.0, 24.0], (0.5 - (all - ink * 0.8)).clamp(0.0, 1.0));
        let lit = ((sx - fx) / r * 0.5 + 0.5).clamp(0.0, 1.0);
        over(p, x, y, mixf([120.0, 74.0, 36.0], [196.0, 140.0, 84.0], lit), (0.5 - handle).clamp(0.0, 1.0));
        let shine = (1.0 - ((fx - sx + cup * 0.35) / cup).hypot((fy - foot + cup * 0.5) / cup) / 0.45).clamp(0.0, 1.0);
        over(p, x, y, mixf(mixf([150.0, 16.0, 26.0], [226.0, 40.0, 52.0], ((foot - fy) / cup).clamp(0.0, 1.0)), [255.0, 190.0, 190.0], shine * 0.6), (0.5 - dome).clamp(0.0, 1.0));
    });
    // Its lines, at the captions' size, in the middle of the plate above title safe's foot.
    let said = super::fine::said(h as usize, d);
    let room = crate::feed::safe::title(w as usize, h as usize).bottom() as i64 - split;
    let tall = 7 * said + (5.0 * said as f32 * 0.84) as i64;
    for (i, line) in lines.iter().enumerate() {
        let x = (w - label_width(line, said)) / 2;
        label(p, line, (x, split + (room - tall) / 2 + i as i64 * 7 * said), said, [255, 255, 255], super::fine::WHOLE);
    }
}

/// The stand-by card (standby.rs), smooth: its art with its edges soft over a pixel, and its words in the package's face, each
/// as big as fits, red with a shadow.
pub(super) fn stand_by(p: &mut Paint, lines: &[String; 3]) {
    use super::standby as sb;
    let (w, h) = (p.c.w as i64, p.c.h as i64);
    let (wf, hf) = (w as f32, h as f32);
    each_in(p, [0.0, 0.0, wf, hf], 0.0, |p, x, y, fx, fy| {
        let c = sb::color(fx / hf, fy / hf, wf / hf, 1.0 / hf);
        over(p, x, y, c.map(f32::from), 1.0);
    });
    let fit = |text: &str, room: f32, tall: f32| (1..=64).rev().find(|d| label_width(text, *d) as f32 <= room && (5 * d) as f32 <= tall).unwrap_or(1);
    let big = fit(&lines[0], sb::TITLE_WIDE * wf, 0.13 * hf).min(fit(&lines[1], sb::TITLE_WIDE * wf, 0.13 * hf));
    let sub = sb::sub_lines(&lines[2]);
    let small = sub.iter().map(|l| fit(l, sb::SUB_WIDE * wf, 0.095 * hf)).min().unwrap_or(1).min(big);
    let say = |p: &mut Paint, text: &str, mid: f32, top: i64, d: i64| {
        let x = (mid * wf) as i64 - label_width(text, d) / 2;
        // A shadow down and to the right, where the letters are big enough to have one apart from them.
        let off = if d >= 2 { (d / 3).max(1) } else { 0 };
        label(p, text, (x + off, top + off), d, sb::RED_SHADOW, super::fine::WHOLE);
        label(p, text, (x, top), d, sb::RED, super::fine::WHOLE);
    };
    for (i, line) in lines[..2].iter().enumerate() {
        say(p, line, sb::TITLE_MID, (sb::TITLE[i] * hf) as i64 - 5 * big / 2, big);
    }
    for (i, line) in sub.iter().enumerate() {
        say(p, line, sb::SUB_MID, ((sb::SUB.0 + sb::SUB.1 * i as f32) * hf) as i64, small);
    }
}

/// The whole picture while the park's made ready (look.rs's `making`), for the card: stars over the Moon's edge, and the space
/// agency's worm, filling with its red as that gets on; and on the package's glass under it, what's going on and how far it is.
pub(super) fn making(p: &mut Paint, m: look::Making) {
    let (w, h) = (p.c.w as f32, p.c.h as f32);
    let t = (m.step * look::MAKING_MS) as f32 / 1000.0;
    let k = f32::from(m.done) / 100.0;
    // Space, and the Moon's edge along the foot of it, the light coming up on it from the right as it's made.
    let (mid, round) = ((w * 0.5, h * 2.05), h * 1.28);
    each_in(p, [0.0, 0.0, w, h], 0.0, |p, x, y, fx, fy| {
        let out = (fx - mid.0).hypot(fy - mid.1) - round;
        let mut c = mixf([4.0, 6.0, 16.0], [10.0, 18.0, 44.0], fy / h);
        c = mixf(c, [64.0, 104.0, 190.0], 0.4 * (-out.max(0.0) / (h * 0.05)).exp() * (0.4 + 0.6 * k));
        if out < 0.5 {
            let up = (fx / w - (1.0 - k) * 1.1 + 0.25).clamp(0.0, 1.0);
            let deep = (-out / (h * 0.28)).clamp(0.0, 1.0);
            let ground = mixf([22.0, 24.0, 34.0], [150.0, 150.0, 158.0], up * (1.0 - 0.55 * deep));
            c = mixf(c, ground, (0.5 - out).clamp(0.0, 1.0));
        }
        over(p, x, y, c, 1.0);
    });
    for i in 0..90i64 {
        let n = i64::from(super::hash(&[i, 71]));
        let at = ((n % 4096) as f32 / 4096.0 * w, ((n >> 12) % 4096) as f32 / 4096.0 * h * 0.74);
        let big = 0.5 + ((n >> 24) % 8) as f32 / 10.0;
        spark(p, at, big, 0.0, [214, 222, 250], 0.35 + 0.35 * (t * (1.0 + big) + i as f32).sin());
    }
    let cap = (h * 0.17).round();
    let (wide, base) = (super::badge::worm_mark_wide(cap), (h * 0.5) as i64);
    let left = (p.c.w as i64 - wide) / 2;
    super::badge::worm_filling(p, (left, base), cap, k);
    spark(p, (left as f32 + wide as f32 * k, base as f32 - cap / 2.0), cap * 0.05, cap * 0.5, [255, 214, 200], 0.5 + 0.2 * (t * 9.0).sin());
    let d = p.package();
    let (x0, x1, top) = (left as f32 - d as f32, (left + wide + d) as f32, base + 4 * d);
    panel(p, [x0, top as f32, x1, (top + 12 * d) as f32], true, style().glass, style());
    // What's going on, as big as there's room for beside how far it is.
    let (words, room) = (crate::lang::ptv::MAKING.t(), wide - 4 * d - label_width("100%", d));
    let big = (1..=d).rev().find(|d| label_width(words, *d) <= room).unwrap_or(1);
    label(p, words, (left + d, top + 2 * d + (5 * (d - big)) / 2), big, style().ink, super::fine::WHOLE);
    let much = format!("{}%", m.done);
    label(p, &much, (left + wide - d - label_width(&much, d), top + 2 * d), d, style().ink, super::fine::WHOLE);
    bar(p, [(left + d) as f32, (top + 9 * d) as f32, (left + wide - d) as f32, (top + 10 * d) as f32 + 1.0], k, t, |_| WORM);
}

/// The worm's red, as the bars have it.
const WORM: Rgb = [224, 48, 36];

/// A bar `b`, `k` of it lit (0 to 1), each part of it the color `lit` says of how far along it is, a light at the end of what is.
fn bar(p: &mut Paint, b: [f32; 4], k: f32, t: f32, lit: impl Fn(f32) -> Rgb) {
    let r = (b[3] - b[1]) / 2.0;
    let end = b[0] + (b[2] - b[0]) * k;
    each_in(p, b, 1.0, |p, x, y, fx, fy| {
        let k = (0.5 - sd_box(fx, fy, b, r)).clamp(0.0, 1.0);
        over(p, x, y, [2.0, 8.0, 28.0], 0.75 * k);
        let on = k * (end - fx + 0.5).clamp(0.0, 1.0);
        let sheen = 0.25 * (1.0 - (fy - b[1]) / (b[3] - b[1]));
        over(p, x, y, mixf(f3(lit((fx - b[0]) / (b[2] - b[0]))), [255.0; 3], sheen), on);
    });
    if k > 0.0 && k < 1.0 {
        spark(p, (end, (b[1] + b[3]) / 2.0), r * 0.7, r * 4.0, [255, 246, 224], 0.75 + 0.25 * (t * 11.0).sin());
    }
}

/// The meter of the park's light being worked out (skate/gi.rs), `done` hundredths of it and at `at`: a band of the bottom line's
/// glass in from the picture's right edge, under the clock and clear of the tricks' names (hud.rs): a sun whose rays come out as the light does, what it is and how far,
/// a bar lit as a lamp warms up, what's being worked through and on what, and the worm, whose reading it is, as on the bottom line.
/// Drawn with each picture, on the card's clock `t`: it's up a while.
pub(super) fn working(p: &mut Paint, (done, at, device): (u8, super::skate::gi::At, super::skate::gi::Device), t: f32) {
    use super::skate::gi::{At, Device};
    use crate::lang::ptv as w;
    let st = style();
    let d = (p.package() * 2 / 3).max(1);
    let k = f32::from(done) / 100.0;
    let cap = 5.0 * d as f32 * 0.84;
    let (right, top) = (p.px(look::W), p.oy.round() as i64 + 17 * p.package());
    let (wide, high) = (60 * d, 25 * d);
    let left = right - wide;
    panel(p, [left as f32, top as f32, p.c.w as f32 + 20.0, (top + high) as f32], true, st.glass, st);
    // The sun.
    let (cx, cy, u) = ((left + 5 * d) as f32 + 0.5, (top + 5 * d) as f32, d as f32);
    let hot = look::glowing(0.35 + 0.65 * k);
    each_in(p, [cx - 5.0 * u, cy - 5.0 * u, cx + 5.0 * u, cy + 5.0 * u], 0.0, |p, x, y, fx, fy| {
        let (dx, dy) = (fx - cx, fy - cy);
        let r = dx.hypot(dy);
        let turn = dy.atan2(dx) / std::f32::consts::TAU * 8.0 + t * 0.6;
        let side = (turn - turn.round()).abs() / 8.0 * std::f32::consts::TAU * r;
        let ray = (0.5 - (side - 0.32 * u).max(r - (2.2 + 1.6 * k) * u).max(1.9 * u - r)).clamp(0.0, 1.0);
        over(p, x, y, f3(hot), (0.5 - (r - 1.5 * u)).clamp(0.0, 1.0).max(ray));
    });
    let words = small(cap);
    let x = left + 11 * d;
    lay(p, words, w::LIGHT.t(), (x, top + 3 * d), st.ink, super::fine::WHOLE);
    let much = format!("{done}%");
    lay(p, words, &much, (right - d - words.width(&much) as i64, top + 3 * d), st.ink, super::fine::WHOLE);
    bar(p, [(left + 2 * d) as f32, (top + 10 * d) as f32, (right - d) as f32, (top + 12 * d) as f32 + 1.0], k, t, look::glowing);
    let doing = match at {
        At::Ready => w::LIGHT_READY.t().to_string(),
        At::Straight => w::LIGHT_STRAIGHT.t().to_string(),
        At::Bounce(n) => w::LIGHT_BOUNCE.with(&[("n", &n)]),
        At::Finer(n, of) => w::LIGHT_FINER.with(&[("n", &n), ("of", &of)]),
        At::Round => w::LIGHT_ROUND.t().to_string(),
        At::Done => w::LIGHT_DONE.t().to_string(),
    };
    lay(p, small(cap * 0.85), &doing, (left + 2 * d, top + 15 * d), [176, 204, 244], super::fine::WHOLE);
    let on = match device {
        Device::Card => w::LIGHT_CARD.t().to_string(),
        Device::Processor(n, of) => w::LIGHT_PROCESSOR.with(&[("n", &n), ("of", &of)]),
    };
    lay(p, small(cap * 0.7), &w::LIGHT_DEVICE.with(&[("device", &on)]), (left + 2 * d, top + 20 * d), [132, 156, 196], super::fine::WHOLE);
    let mark = cap * 0.8;
    super::badge::worm_mark(p, (right - d - super::badge::worm_mark_wide(mark), top + 15 * d + mark.round() as i64), mark);
}

/// How wide `text` is in the package's face at `d` dots.
fn label_width(text: &str, d: i64) -> i64 {
    super::fine::set_in(style().label, || super::fine::width(text, d))
}

/// The box over the sky, top left, saying how live it is: a lozenge of glass in red with a soft white dot, grey, or amber.
pub(super) fn onair(p: &mut Paint, on: &look::OnAir) {
    let st = style();
    let d = p.package();
    let dot = if on.tone == look::Tone::Live { 3 * d } else { 0 };
    let (x, top) = (p.px(look::FX - 1.0).max(0), p.oy.round() as i64);
    let (w, h) = (label_width(&on.words, d) + 3 * d + dot, 6 * d);
    let glass = match on.tone {
        look::Tone::Live => ([236, 52, 58], [150, 14, 26]),
        look::Tone::Delay => ([132, 138, 156], [70, 74, 92]),
        look::Tone::Lost => ([238, 160, 50], [166, 92, 10]),
    };
    panel(p, [x as f32, top as f32, (x + w) as f32, (top + h) as f32], true, glass, &Style { see: 0.0, rule: mix(glass.0, [255, 255, 255], 0.5), ..*st });
    if on.dot && on.tone == look::Tone::Live {
        let at = ((x + d * 2) as f32 + d as f32 * 0.4, (top + h / 2) as f32);
        spark(p, at, d as f32 * 0.62, d as f32 * 1.2, [255, 255, 255], 1.0);
        DOT.set(Some((at.0, at.1, d as f32)));
    }
    label(p, &on.words, (x + (3 * d) / 2 + dot, top + (h - 5 * d) / 2), d, [255, 255, 255], super::fine::WHOLE);
}

/// A bar over the moon saying `words`: a panel of glass in the middle.
pub(super) fn notice(p: &mut Paint, words: &str) {
    let st = style();
    let d = p.package();
    let (w, h) = (label_width(words, d) + 6 * d, 9 * d);
    let (x, y) = ((p.c.w as i64 - w) / 2, p.py(look::FY + look::FH) + 2 * d);
    panel(p, [x as f32, y as f32, (x + w) as f32, (y + h) as f32], true, st.glass, st);
    label(p, words, (x + 3 * d, y + 2 * d), d, st.ink, super::fine::WHOLE);
}

/// A lower third: its band of glass out from the picture's left edge, its line on it; its tab over it in the channel's red with its
/// kicker, and the bug in the tab if it's there. Laid out as the set's (`Third`).
pub(super) fn lower(p: &mut Paint, s: &Scene, card: &look::Card) {
    // A show's name whole: there's room on the card.
    let card = &look::Card { line: super::full_name(&card.line), ..card.clone() };
    let l = look::Third::of(p, card);
    band(p, &l, l.right);
    label(p, &card.line, (l.x, l.top + 2 * l.d), l.d, style().ink, super::fine::WHOLE);
    if let Some(kicker) = &card.kicker {
        tab(p, &l, l.tab_right);
        label(p, kicker, (l.kx, l.ky), l.d, [255, 255, 255], super::fine::WHOLE);
        if card.bug {
            look::tab_bug(p, &l, s);
        }
    }
}

/// A lower third's band, to `right`.
fn band(p: &mut Paint, l: &look::Third, right: i64) {
    let st = style();
    panel(p, [-20.0, l.top as f32, right as f32, l.foot as f32], false, st.glass, st);
}

/// Its tab, to `right`.
fn tab(p: &mut Paint, l: &look::Third, right: i64) {
    let st = style();
    panel(p, [-20.0, l.tab as f32, right as f32, (l.top - 1) as f32], false, st.tab, &Style { see: 0.0, rule: mix(st.tab.0, [255, 255, 255], 0.45), ..*st });
}

/// The bug calls UP NEXT, frame `f`, as the set's does (look.rs's `call`): in, as glass.
pub(super) fn call(p: &mut Paint, s: &Scene, card: &look::Card, f: u8) {
    if f + 1 >= look::CALL_FRAMES || card.kicker.is_none() {
        return lower(p, s, card);
    }
    let card = &look::Card { line: super::full_name(&card.line), ..card.clone() };
    let l = look::Third::of(p, card);
    let (d, x) = (l.d, l.x);
    let kicker = card.kicker.as_deref().unwrap_or("");
    match f {
        0 | 1 => look::call_leap(p, s, &l, f),
        2 => {
            tab(p, &l, x + 11 * d);
            look::call_leap(p, s, &l, f);
            look::tab_bug(p, &l, s);
        }
        3 => {
            band(p, &l, x + (l.right - x) / 2);
            let mid = (x + 11 * d + l.tab_right) / 2;
            tab(p, &l, mid);
            label(p, kicker, (l.kx - (l.tab_right - mid), l.ky), d, [255, 255, 255], (l.kx, mid - d));
            look::tab_bug(p, &l, s);
        }
        _ => {
            band(p, &l, l.right);
            tab(p, &l, l.tab_right);
            label(p, kicker, (l.kx, l.ky), d, [255, 255, 255], super::fine::WHOLE);
            let edge = x + (label_width(&card.line, d) / 2 / d).max(1) * d;
            label(p, &card.line, (x, l.top + 2 * d), d, style().ink, (x, edge));
            // The writing head, a soft light.
            spark(p, (edge as f32 + d as f32 * 0.5, (l.top + 4 * d) as f32), d as f32 * 0.5, d as f32 * 2.0, [200, 230, 255], 0.9);
            look::tab_bug(p, &l, s);
        }
    }
}

/// A video's credit, in the bottom left: its lines white, with a soft shadow, as the package's words are.
pub(super) fn credit(p: &mut Paint, lines: &[String], x: i64, foot: i64) {
    let d = p.package();
    let pitch = 7 * d;
    let n = lines.len() as i64;
    for (i, line) in lines.iter().enumerate() {
        let y = foot - 5 * d - (n - 1 - i as i64) * pitch;
        super::fine::set_in(&CREDIT, || super::fine::shadowed(p, line, (x, y), d, [255, 255, 255], &[(1.6, 0.35), (0.9, 0.7)]));
    }
}

/// The bottom line along the foot of the graphics, as look.rs lays it out (`chips`, `line_up`): a bar of glass across the picture,
/// each reading an icon and its words, the one a lower third's saying lit, the time at the right with the signal's bars, and the
/// worm before it (the space agency's, PTV's partner: badge.rs's `worm_mark`) where there's room. How tall it is: 0, not drawn.
pub(super) fn bottom_line(p: &mut Paint, s: &Scene) -> i64 {
    let st = style();
    let d = (p.package() * 2 / 3).max(1);
    let chips = look::chips(&s.stats, crate::lang::current());
    let (left, right) = (p.px(0.0), p.px(look::W));
    let Some((cap, laid)) = line_up(&chips, d, right - left) else { return 0 };
    let (foot, h) = (p.bottom(), 9 * d);
    let top = foot - h;
    panel(p, [-20.0, top as f32, p.c.w as f32 + 20.0, foot as f32], false, st.glass, st);
    let y = top + 2 * d;
    let words_top = top + ((h as f32 - cap) / 2.0).round() as i64;
    for (n, (i, words, x)) in laid.iter().enumerate() {
        let (chip, x) = (&chips[*i], left + x);
        let wide = chip_width(chip, words, d, cap);
        if s.stats.spot == Some(chip.stat) {
            let b = [(x - d) as f32, (top + d) as f32 + 0.5, (x + wide + d) as f32, (foot - d) as f32 - 0.5];
            panel(p, b, true, st.lit, &Style { see: 0.0, round: 0.5, rule: mix(st.lit.0, [255, 255, 255], 0.5), ..*st });
        }
        if n > 0 && chip.stat != look::Stat::Signal {
            let mid = x - GAP * d / 2;
            each_in(p, [mid as f32, (top + 2 * d) as f32, mid as f32 + 1.0, (foot - 2 * d) as f32], 0.0, |p, px, py, _, _| over(p, px, py, f3(st.rule), 0.35));
        }
        let mut tx = x;
        if chip.icon.is_some() {
            icon(p, chip.stat, &s.stats, (x as f32, (y + d / 2) as f32), 4.5 * d as f32);
            tx += ICON * d;
        }
        let col = if chip.col == look::WHITE { st.ink } else { chip.col };
        lay(p, small(cap), words, (tx, words_top), col, super::fine::WHOLE);
    }
    // The readings' partner, the worm, in the room between the last of them and the time, if there's room for it.
    let end = laid.iter().filter(|(i, ..)| chips[*i].stat != look::Stat::Signal).map(|(i, w, x)| left + x + chip_width(&chips[*i], w, d, cap)).max().unwrap_or(left);
    let time = laid.iter().find(|(i, ..)| chips[*i].stat == look::Stat::Signal).map_or(right - d, |(_, _, x)| left + x);
    let mark = cap * 0.9;
    let wide = super::badge::worm_mark_wide(mark);
    if time - end >= wide + 3 * GAP * d {
        let base = words_top + cap.round() as i64 - ((cap - mark) / 2.0).round() as i64;
        super::badge::worm_mark(p, (time - GAP * d * 3 / 2 - wide, base), mark);
    }
    h
}

/// What moves on the bottom line, over it as it's kept, at every picture on the card's clock `t`: a ticker that's never quite
/// still, and never more than a glance would catch. A trace of telemetry scrolling through its glass, under the words; a glint
/// along its top edge now and then; the clock's color climbing the signal's bars while there's signal, and the first of them
/// looking for it while there isn't; bubbles rising in the flask while it distills; and the reading a lower third's saying
/// breathing.
fn bottom_line_life(p: &mut Paint, s: &Scene, t: f32) {
    let st = style();
    let d = (p.package() * 2 / 3).max(1);
    let chips = look::chips(&s.stats, crate::lang::current());
    let (left, right) = (p.px(0.0), p.px(look::W));
    let Some((cap, laid)) = line_up(&chips, d, right - left) else { return };
    let (foot, h) = (p.bottom(), 9 * d);
    let top = foot - h;
    let df = d as f32;
    // The trace: a line of readings going by, faint, only where the glass shows (not over the words or the icons).
    let mid = (top + foot) as f32 / 2.0 + 0.5 * df;
    let rule = mixf(f3(st.rule), [255.0; 3], 0.4);
    let mut was: Option<f32> = None;
    for x in left..right {
        let u = (x - left) as f32 / (14.0 * df) - t * 0.55;
        let y = mid + df * (0.8 * u.sin() + 0.35 * (2.7 * u + 1.3).sin() + 0.22 * (5.3 * u + t * 0.9).sin());
        let from = was.unwrap_or(y);
        was = Some(y);
        let (lo, hi) = (from.min(y), from.max(y));
        for py in (lo.floor() as i64)..=(hi.ceil() as i64) {
            let k = (1.0 - ((py as f32 + 0.5) - (lo + hi) / 2.0).abs() / ((hi - lo) / 2.0 + 0.75)).clamp(0.0, 1.0);
            let under = f3(p.get(x, py));
            if py > top + d && py < foot - d && under[0] * 0.3 + under[1] * 0.59 + under[2] * 0.11 < 100.0 {
                over(p, x, py, rule, 0.11 * k);
            }
        }
    }
    // The glint along the top edge: every nine seconds, a second and a half across.
    let k = (t + 4.0).rem_euclid(9.0) / 1.5;
    if k < 1.0 {
        let cx = left as f32 + (right - left) as f32 * smooth(0.0, 1.0, k);
        let reach = 18.0 * df;
        for x in ((cx - reach) as i64).max(left)..((cx + reach) as i64).min(right) {
            let a = (1.0 - (x as f32 + 0.5 - cx).abs() / reach).max(0.0).powi(2) * (1.0 - (2.0 * k - 1.0).powi(4));
            for (dy, f) in [(0, 0.55), (1, 0.3), (2, 0.08)] {
                over(p, x, top + dy, [255.0; 3], a * f);
            }
        }
    }
    let icon_top = (top + 2 * d) as f32 + df / 2.0;
    let size = 4.5 * df;
    let u = size / 10.0;
    for (i, _, x) in &laid {
        let (chip, x) = (&chips[*i], (left + x) as f32);
        match chip.stat {
            // The bars, each lit in turn in the clock's color, lowest first, every few seconds; without a signal, the first looking
            // for one, in its.
            look::Stat::Signal => {
                let on = s.stats.signal == Some(true);
                for bar in 0..4 {
                    let (bx, bt) = (x + (bar as f32 * 2.6) * u, icon_top + (7.5 - bar as f32 * 2.3) * u);
                    let b = [bx, bt, bx + 1.9 * u, icon_top + size];
                    let lift = if on {
                        let q = (t / 3.5).fract() * 3.5 - bar as f32 * 0.16;
                        (1.0 - (q - 0.2).abs() / 0.2).max(0.0) * 0.55
                    } else if bar == 0 {
                        (0.5 + 0.5 * (t * 3.0).sin()) * 0.35
                    } else {
                        0.0
                    };
                    if lift > 0.0 {
                        let col = f3(chip.col);
                        each_in(p, b, 1.0, |p, px, py, fx, fy| over(p, px, py, col, lift * (0.5 - sd_box(fx, fy, b, u * 0.35)).clamp(0.0, 1.0)));
                    }
                }
            }
            // Bubbles up through the flask, from its foot to its neck, while it distills.
            look::Stat::Processor if s.stats.processor.is_some_and(|(code, _)| code == super::DISTILLING) => {
                for (n, (lane, r, period)) in [(3.6f32, 0.55f32, 1.7f32), (6.2, 0.45, 1.3), (5.0, 0.38, 2.1)].into_iter().enumerate() {
                    let q = ((t + n as f32 * 0.57) / period).fract();
                    let (bx, by) = (x + (lane + 0.5 * (q * 9.0 + n as f32).sin() * (1.0 - q)) * u, icon_top + (9.0 - 6.0 * q) * u);
                    spark(p, (bx, by), r * u * (0.7 + 0.3 * q), 0.0, [235, 255, 240], 0.75 * (1.0 - q * q));
                }
            }
            _ => {}
        }
    }
    // The reading a lower third's saying, breathing under its light.
    if let Some((i, words, x)) = laid.iter().find(|(i, ..)| s.stats.spot == Some(chips[*i].stat)) {
        let x = left + x;
        let wide = chip_width(&chips[*i], words, d, cap);
        let b = [(x - d) as f32, (top + d) as f32 + 0.5, (x + wide + d) as f32, (foot - d) as f32 - 0.5];
        let k = 0.05 + 0.04 * (t * 2.2).sin();
        each_in(p, b, 0.0, |p, px, py, fx, fy| over(p, px, py, [255.0; 3], k * (0.5 - sd_box(fx, fy, b, (b[3] - b[1]) * 0.5)).clamp(0.0, 1.0)));
    }
}

/// Dots an icon and the room after it take on the bottom line, and the room between readings.
const ICON: i64 = 6;
const GAP: i64 = 3;

/// The bottom line's face, its capitals `cap` pixels tall: the package's, its letters a little nearer.
fn small(cap: f32) -> Face {
    face(&SMALL, cap)
}

static SMALL: Cast = Cast { role: "PTV's bottom line on the card", cuts: &[Cut::new("Arial", 700, NORMAL)], track: -0.01 };

/// How wide a reading is, said `words` at `d` dots, its letters `cap` tall: its icon and the room after it, and its words.
pub(super) fn chip_width(chip: &look::Chip, words: &str, d: i64, cap: f32) -> i64 {
    chip.icon.map_or(0, |_| ICON * d) + small(cap).width(words) as i64
}

/// Each reading on the bottom line: which, said how, and how far in.
pub(super) type Laid = Vec<(usize, String, i64)>;

/// Where each reading goes across `room` pixels, at `d` dots, as look.rs's `line_up` does it on the set: all in full if they fit,
/// else short where they can be; else short and the letters a tenth or a fifth smaller; else without anybody's miles; else without the
/// time, as small as it takes; else none. How tall the letters are, and each reading.
pub(super) fn line_up(chips: &[look::Chip], d: i64, room: i64) -> Option<(f32, Laid)> {
    let full = 5.0 * d as f32 * 0.84;
    let sizes = |short, miles, time| [1.0f32, 0.9, 0.8].map(|k| (k, short, miles, time));
    let tries = [(1.0, false, true, true)].into_iter().chain(sizes(true, true, true)).chain(sizes(true, false, true)).chain(sizes(true, false, false));
    tries.into_iter().find_map(|(k, short, miles, time)| {
        let cap = full * k;
        let said: Vec<(usize, String)> = chips.iter().enumerate().filter(|(_, c)| (time || c.stat != look::Stat::Signal) && (miles || c.stat != look::Stat::Miles)).map(|(i, c)| (i, if short { c.short.clone().unwrap_or_else(|| c.full.clone()) } else { c.full.clone() })).collect();
        let gap = GAP * d;
        let wide: i64 = said.iter().map(|(i, w)| chip_width(&chips[*i], w, d, cap)).sum::<i64>() + gap * (said.len() as i64 - 1).max(0) + 2 * d;
        (wide <= room && !said.is_empty()).then(|| {
            let mut x = d;
            let laid = said
                .into_iter()
                .map(|(i, w)| {
                    let at = if chips[i].stat == look::Stat::Signal { room - d - chip_width(&chips[i], &w, d, cap) } else { x };
                    x += chip_width(&chips[i], &w, d, cap) + gap;
                    (i, w, at)
                })
                .collect();
            (cap, laid)
        })
    })
}

/// A reading's icon, drawn: `size` pixels square, its top left at `at`. The waste water's drop, the drinking water's glass, the
/// urine processor's flask (bubbling green while it distills), the signal's bars (lit with a signal), the loo.
fn icon(p: &mut Paint, stat: look::Stat, st: &look::Stats, (x, y): (f32, f32), size: f32) {
    let u = size / 10.0;
    let at = |a: f32, b: f32| (x + a * u, y + b * u);
    let b = [x - 1.0, y - 1.0, x + size + 1.0, y + size + 1.0];
    match stat {
        look::Stat::Waste => {
            let (c, tip) = (at(5.0, 6.4), at(5.0, 0.4));
            pillow(p, b, u * 3.0, [176, 136, 80], |fx, fy| {
                let round = (fx - c.0).hypot(fy - c.1) - u * 3.5;
                let cone = sd_triangle(fx, fy, [tip, at(1.9, 5.2), at(8.1, 5.2)]);
                round.min(cone)
            });
        }
        look::Stat::Drink => {
            let glass = [at(1.5, 0.5), at(8.5, 0.5), at(7.2, 9.5), at(2.8, 9.5)];
            each_in(p, b, 1.0, |p, px, py, fx, fy| {
                let outside = sd_triangle(fx, fy, [glass[0], glass[1], glass[2]]).min(sd_triangle(fx, fy, [glass[0], glass[2], glass[3]]));
                let k = (0.5 - outside).clamp(0.0, 1.0);
                if k > 0.0 {
                    let water = fy > y + 3.5 * u;
                    let c = if water { mixf([120.0, 190.0, 255.0], [40.0, 110.0, 220.0], (fy - y) / size) } else { [200.0, 220.0, 240.0] };
                    over(p, px, py, c, k * if water { 1.0 } else { 0.35 });
                }
                let edge = (1.0 - (outside + u * 0.5).abs() / (u * 0.6)).clamp(0.0, 1.0);
                over(p, px, py, [235.0, 242.0, 250.0], edge * 0.9);
            });
        }
        look::Stat::Processor => {
            let distilling = st.processor.is_some_and(|(code, _)| code == super::DISTILLING);
            let col = if distilling { [100, 226, 130] } else { [150, 156, 172] };
            pillow(p, b, u * 2.0, col, |fx, fy| {
                let neck = sd_box(fx, fy, [x + 3.8 * u, y + 0.5 * u, x + 6.2 * u, y + 4.5 * u], u * 0.5);
                let body = sd_triangle(fx, fy, [at(5.0, 2.0), at(0.5, 9.6), at(9.5, 9.6)]) - u * 0.4;
                neck.min(body)
            });
            if distilling {
                for (bx, by, r) in [(4.0, 7.5, 0.7), (6.0, 6.2, 0.5), (5.2, 8.6, 0.45)] {
                    spark(p, at(bx, by), r * u, 0.0, [235, 255, 240], 0.9);
                }
            }
        }
        look::Stat::Signal => {
            let on = st.signal == Some(true);
            for i in 0..4 {
                let (bx, top) = (x + (i as f32 * 2.6) * u, y + (7.5 - i as f32 * 2.3) * u);
                let bb = [bx, top, bx + 1.9 * u, y + size];
                let col = if on { [255, 255, 255] } else { [96, 100, 116] };
                pillow(p, bb, u, col, |fx, fy| sd_box(fx, fy, bb, u * 0.35));
            }
        }
        look::Stat::Miles => {
            // The member's card, in the color of its tier.
            let c = crate::shop::tier(st.miles.unwrap_or(0)).2;
            let card = [x + 0.3 * u, y + 1.8 * u, x + 9.7 * u, y + 8.4 * u];
            pillow(p, b, u * 1.6, c, |fx, fy| sd_box(fx, fy, card, u * 1.0));
            each_in(p, b, 1.0, |p, px, py, fx, fy| {
                let band = (0.5 - sd_box(fx, fy, [card[0], y + 3.4 * u, card[2], y + 4.9 * u], 0.0)).clamp(0.0, 1.0);
                over(p, px, py, [40.0, 34.0, 26.0], band * 0.85);
            });
        }
        look::Stat::Flush => {
            // The loo: its tank behind, its bowl round in front.
            pillow(p, b, u * 2.0, [244, 246, 252], |fx, fy| {
                let tank = sd_box(fx, fy, [x + 0.5 * u, y + 0.5 * u, x + 3.6 * u, y + 6.0 * u], u * 0.6);
                let seat = sd_box(fx, fy, [x + 0.5 * u, y + 4.2 * u, x + 9.5 * u, y + 6.4 * u], u * 1.0);
                let bowl = sd_capsule(fx, fy, (x + 4.6 * u, y + 6.6 * u), (x + 6.4 * u, y + 7.4 * u), u * 1.9).max(-(fy - (y + 5.4 * u)));
                let foot = sd_box(fx, fy, [x + 3.8 * u, y + 7.5 * u, x + 6.8 * u, y + 9.8 * u], u * 0.4);
                tank.min(seat).min(bowl).min(foot)
            });
        }
    }
}

// --- The whole -----------------------------------------------------------------------------------------------------------------------

/// What's laid over a picture, kept to lay again: each pixel's color times how much it covers, and how much it covers, in a box (a
/// screen's own BGRA order). Made by drawing it once on black and once on white (`of`): what's drawn by laying colors over what's
/// there comes out the same laid again over anything, as everything kept this way is drawn.
struct Overlay {
    x0: usize,
    y0: usize,
    w: usize,
    px: Vec<[u8; 4]>,
}

impl Overlay {
    /// What `draw` lays over a picture `w` by `h`, and what it says of it.
    fn of<X>(w: usize, h: usize, draw: impl Fn(&mut Canvas) -> X) -> (Overlay, X) {
        let (mut black, mut white) = (vec![0u8; w * h * 4], vec![255u8; w * h * 4]);
        let said = draw(&mut Canvas { w, h, px: &mut black });
        draw(&mut Canvas { w, h, px: &mut white });
        (Overlay::from(w, h, &black, &white).0, said)
    }

    /// From a drawing's picture on black and its picture on white, what it lays; and the rows it drew on, from the first to
    /// short of the last.
    fn from(w: usize, h: usize, black: &[u8], white: &[u8]) -> (Overlay, (usize, usize)) {
        // How much a pixel's covered, from how far it is from each ground: what's left of the white is what shows through.
        let cover = |i: usize| (0..3).map(|c| 255 - i32::from(white[i * 4 + c]) + i32::from(black[i * 4 + c])).max().unwrap_or(0).clamp(0, 255) as u8;
        let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
        let mut drawn = (h, 0);
        for y in 0..h {
            // A row nothing was drawn on is as it was made: most are, and aren't looked at a pixel at a time.
            let row = y * w * 4..(y + 1) * w * 4;
            if all_are(&black[row.clone()], 0) && all_are(&white[row], 255) {
                continue;
            }
            drawn = (drawn.0.min(y), y + 1);
            for x in 0..w {
                if cover(y * w + x) > 0 {
                    (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x + 1), y1.max(y + 1));
                }
            }
        }
        if x1 <= x0 {
            return (Overlay { x0: 0, y0: 0, w: 0, px: Vec::new() }, drawn);
        }
        let mut px = Vec::with_capacity((x1 - x0) * (y1 - y0));
        for y in y0..y1 {
            for x in x0..x1 {
                let i = y * w + x;
                px.push([black[i * 4], black[i * 4 + 1], black[i * 4 + 2], cover(i)]);
            }
        }
        (Overlay { x0, y0, w: x1 - x0, px }, drawn)
    }

    /// Laid over `c`.
    fn on(&self, c: &mut Canvas) {
        if self.w == 0 {
            return;
        }
        for (j, row) in self.px.chunks(self.w).enumerate() {
            let y = self.y0 + j;
            if y >= c.h {
                break;
            }
            for (i, o) in row.iter().enumerate() {
                let x = self.x0 + i;
                if o[3] == 0 || x >= c.w {
                    continue;
                }
                let at = (y * c.w + x) * 4;
                if o[3] == 255 {
                    c.px[at..at + 3].copy_from_slice(&o[..3]);
                    continue;
                }
                let keep = 255 - u32::from(o[3]);
                for (k, v) in o[..3].iter().enumerate() {
                    c.px[at + k] = (u32::from(*v) + (u32::from(c.px[at + k]) * keep + 127) / 255).min(255) as u8;
                }
            }
        }
    }

    /// How much of (`x`, `y`) it covers, 0 to 1.
    fn cover_at(&self, x: usize, y: usize) -> f32 {
        if self.w == 0 || x < self.x0 || y < self.y0 || x >= self.x0 + self.w {
            return 0.0;
        }
        self.px.get((y - self.y0) * self.w + x - self.x0).map_or(0.0, |o| f32::from(o[3]) / 255.0)
    }

    #[cfg(test)]
    fn bytes(&self) -> usize {
        self.px.len() * 4
    }
}

/// Whether every byte of `row` is `v`: its first is, and each is the one before it (one comparison of memory with memory).
fn all_are(row: &[u8], v: u8) -> bool {
    row.first().is_none_or(|b| *b == v) && row[1..] == row[..row.len() - 1]
}

/// The two pictures a part's made from while the program's live, a black one and a white one, kept from one part's making to
/// the next's so that making one costs its two drawings and little else (not two pictures' worth of fresh memory each time);
/// and which part's first drawing is on the black one now, if one is. Let go of when something else is on (`rest`).
#[derive(Default)]
struct Scratch {
    size: (usize, usize),
    black: Vec<u8>,
    white: Vec<u8>,
    /// Whose first half is on the black one.
    making: Option<u8>,
    /// Whether a drawing was left on them that came to nothing.
    stale: bool,
}

impl Scratch {
    /// As made, for pictures `w` by `h`.
    fn ready(&mut self, (w, h): (usize, usize)) {
        if self.size != (w, h) || self.black.len() != w * h * 4 {
            (self.size, self.black, self.white, self.stale) = ((w, h), vec![0u8; w * h * 4], vec![255u8; w * h * 4], false);
        }
        if std::mem::take(&mut self.stale) {
            self.wipe((0, h));
        }
    }

    /// Rows `from` to short of `to` as made again, where they aren't.
    fn wipe(&mut self, (from, to): (usize, usize)) {
        let w = self.size.0;
        for y in from..to.min(self.size.1) {
            let row = y * w * 4..(y + 1) * w * 4;
            if !all_are(&self.black[row.clone()], 0) {
                self.black[row.clone()].fill(0);
            }
            if !all_are(&self.white[row.clone()], 255) {
                self.white[row].fill(255);
            }
        }
    }

    /// `id`'s half made part comes to nothing, if it has one.
    fn drop_half(&mut self, id: u8) {
        if self.making == Some(id) {
            (self.making, self.stale) = (None, true);
        }
    }
}

/// A part of the graphics package as it's kept between pictures: what it was last drawn for, what that laid, and what its drawing
/// said of it; and, while it's being made again for something new, what for (its first half's on the scratch pictures' black).
struct Part<K, X> {
    kept: Option<(K, Overlay, X)>,
    half: Option<(K, X)>,
}

impl<K, X> Default for Part<K, X> {
    fn default() -> Self {
        Part { kept: None, half: None }
    }
}

impl<K: PartialEq, X: Copy> Part<K, X> {
    /// Brought up to `key`, `draw` its drawing on a picture `w` by `h`; `id` says which part it is. Nothing, while it's kept for
    /// that. Made all at once where there's nothing of it yet, or where pictures don't come one after another (`spread` isn't
    /// set: a still). Otherwise over two pictures, its two drawings one in each, what's kept laid meanwhile (a sixtieth late,
    /// twice): a band of glass is drawn a pixel at a time, twice, and both in one picture would be a hitch in the skater's. One
    /// part's drawing a picture (`worked`), and one part's being made at a time (`scratch`): the others wait their turn.
    fn turn(&mut self, id: u8, key: K, (w, h): (usize, usize), spread: bool, (worked, scratch): (&mut bool, &mut Scratch), draw: impl Fn(&mut Canvas) -> X) {
        if self.kept.as_ref().is_some_and(|(k, ..)| *k == key) {
            if self.half.take().is_some() {
                scratch.drop_half(id);
            }
            return;
        }
        if self.kept.is_none() || !spread {
            if self.half.take().is_some() {
                scratch.drop_half(id);
            }
            let (o, said) = Overlay::of(w, h, draw);
            self.kept = Some((key, o, said));
            return;
        }
        if *worked || scratch.making.is_some_and(|m| m != id) {
            return;
        }
        *worked = true;
        match self.half.take() {
            Some((k, said)) if k == key && scratch.making == Some(id) && scratch.size == (w, h) => {
                draw(&mut Canvas { w, h, px: &mut scratch.white });
                let (o, drawn) = Overlay::from(w, h, &scratch.black, &scratch.white);
                scratch.wipe(drawn);
                scratch.making = None;
                self.kept = Some((key, o, said));
            }
            _ => {
                scratch.drop_half(id);
                scratch.ready((w, h));
                let said = draw(&mut Canvas { w, h, px: &mut scratch.black });
                scratch.making = Some(id);
                self.half = Some((key, said));
            }
        }
    }

    fn laid(&self) -> Option<&Overlay> {
        self.kept.as_ref().map(|(_, o, _)| o)
    }
}

/// What the polished main program keeps between pictures: the graphics package as it was last drawn, a part at a time, each
/// with what it was drawn for, so that one of them changing (the LIVE dot blinking, a lower third going up, the clock's minute)
/// isn't all of them drawn again in the middle of the skater's sixty pictures a second: the bottom line (and how high it is), the
/// notice and the box over the sky (and where its dot is), and whatever has the bottom left.
#[derive(Default)]
struct Kept {
    line: Part<LineKey, i64>,
    air: Part<AirKey, Option<Dot>>,
    corner: Part<CornerKey, ()>,
    scratch: Scratch,
}

/// Where a part's drawn: the box the graphics keep to, the picture's size, and the language.
type Where = ((usize, usize, usize, usize), usize, usize, usize);
/// What of a scene each part's drawn from: the bottom line's readings; the notice and the box over the sky; the credit, the lower
/// third and UP NEXT's call with the legs of the logo in its tab (which sit on the bottom line, so how high that is).
type LineKey = (look::Stats, Where);
type AirKey = (Option<&'static str>, Option<look::OnAir>, Where);
type CornerKey = (Option<Vec<String>>, Option<look::Card>, Option<u8>, bool, i64, Where);

/// Where the LIVE box's dot is, and how big a dot of the package is.
type Dot = (f32, f32, f32);

thread_local! {
    static KEPT: RefCell<Kept> = RefCell::new(Kept::default());
    /// The card's own clock, in seconds, for what drifts on it between the set's pictures (feed.rs's `Moment::Main`).
    static CLOCK: Cell<f32> = const { Cell::new(0.0) };
    /// Where the LIVE box's dot was just drawn, and how big: for its glow to breathe on the card's clock.
    static DOT: Cell<Option<Dot>> = const { Cell::new(None) };
}

/// `draw`, at `t` seconds on the card's own clock.
pub(super) fn at<T>(t: f32, draw: impl FnOnce() -> T) -> T {
    let was = CLOCK.replace(t);
    let out = draw();
    CLOCK.set(was);
    out
}

/// How many bytes what's kept holds, for measuring.
#[cfg(test)]
pub(crate) fn kept_bytes() -> usize {
    KEPT.with_borrow(|k| [k.line.laid(), k.air.laid(), k.corner.laid()].into_iter().flatten().map(Overlay::bytes).sum())
}

/// The main program polished, on `c`: its graphics kept inside `graphics` (left, top, width, height) if it's given, as a broadcast
/// keeps them to its title safe area. The picture under them is the skater's, drawn each time; the package, if it hasn't changed
/// since the last picture, is laid again as it was (`Kept`); and what drifts on it on the card's clock (`at`) is drawn each time:
/// the LIVE dot's glow, and now and then a light passing along the glass.
pub(super) fn draw(c: &mut Canvas, s: &Scene, graphics: Option<(usize, usize, usize, usize)>) {
    let st = style();
    let t = CLOCK.get();
    let (w, h) = (c.w, c.h);
    // The skater in his park at the scene's moment, with his HUD (skate/), drawn for this size, by the graphics card where it can
    // be; the package over it, kept while it's the same.
    if s.slide.is_none() && s.stand_by.is_none() && s.making.is_none() {
        super::skate::paint(c, s, graphics);
    }
    super::fine::set_in(st.label, || {
        let mut p = Paint::on(c);
        p.soft = true;
        if let Some(lines) = &s.slide {
            return look::slide(&mut p, lines);
        }
        if let Some(lines) = &s.stand_by {
            return look::stand_by(&mut p, lines);
        }
        if let Some(m) = s.making {
            return look::making(&mut p, m);
        }
        KEPT.with_borrow_mut(|kept| {
            // The graphics package, a part at a time: each drawn again only when what it's drawn from has changed, over two
            // pictures while the program's live (`Part::turn`), and laid.
            let at: Where = (graphics.unwrap_or((0, 0, w, h)), w, h, crate::lang::current());
            let on = |c: &mut Canvas, draw: &dyn Fn(&mut Paint)| {
                super::fine::set_in(st.label, || {
                    let mut p = match graphics {
                        Some(inside) => Paint::within(c, inside),
                        None => Paint::on(c),
                    };
                    p.soft = true;
                    draw(&mut p);
                })
            };
            let (spread, mut worked) = (s.skate.live, false);
            let Kept { line, air, corner, scratch } = kept;
            line.turn(0, (s.stats.clone(), at), (w, h), spread, (&mut worked, &mut *scratch), |c| {
                let high = Cell::new(0);
                on(c, &|p| high.set(look::overlay_line(p, s)));
                high.get()
            });
            let high = line.kept.as_ref().map_or(0, |(.., high)| *high);
            air.turn(1, (s.bar, s.onair.clone(), at), (w, h), spread, (&mut worked, &mut *scratch), |c| {
                DOT.set(None);
                on(c, &|p| look::overlay_air(p, s));
                DOT.get()
            });
            corner.turn(2, (s.credit.clone(), s.lower.clone(), s.call, s.crossed, high, at), (w, h), spread, (&mut worked, &mut *scratch), |c| on(c, &|p| look::overlay_corner(p, s, high)));
            let parts = [line.laid(), air.laid(), corner.laid()];
            for o in parts.into_iter().flatten() {
                o.on(p.c);
            }
            // The LIVE dot's glow, breathing; and now and then a light along the glass, left to right.
            if let Some((x, y, r)) = air.kept.as_ref().and_then(|(.., dot)| *dot) {
                spark(&mut p, (x, y), r * 0.4, r * 2.4, [255, 210, 200], 0.18 + 0.22 * (0.5 + 0.5 * (t * 2.4).sin()));
            }
            sweep(&mut p, &parts, t);
            // The bug, asked for with every picture (badge.rs lays it): what it's doing changes more often than the rest.
            let mut q = match graphics {
                Some(inside) => Paint::within(p.c, inside),
                None => Paint::on(p.c),
            };
            q.soft = true;
            // What moves on the bottom line, where it's drawn.
            if super::fine::own_sizes() && line.laid().is_some() {
                bottom_line_life(&mut q, s, t);
            }
            look::overlay_bug(&mut q, s, high);
            if let Some(w) = s.working {
                working(&mut q, w, t);
            }
        });
    });
}

/// A light passing along the package's glass from left to right, six seconds every twenty: wide and soft, as a reflection is, so
/// that the card's slow steps (feed.rs's `DRIFT_MS`) don't show; brighter where the glass covers more, leaning.
fn sweep(p: &mut Paint, parts: &[Option<&Overlay>], t: f32) {
    let (w, h) = (p.c.w as f32, p.c.h as f32);
    let k = (t / 20.0).fract() * 20.0 / 6.0;
    if !(0.0..1.0).contains(&k) {
        return;
    }
    let half = 150.0;
    let mid = -half + (w + 2.0 * half) * k;
    for o in parts.iter().flatten().filter(|o| o.w > 0) {
        let rows = o.px.len() / o.w;
        for y in o.y0..(o.y0 + rows).min(h as usize) {
            let lean = (y as f32 - h / 2.0) * 0.35;
            let from = ((mid + lean - half).max(0.0) as usize).max(o.x0);
            let to = ((mid + lean + half).max(0.0) as usize).min(w as usize).min(o.x0 + o.w);
            for x in from..to {
                let cover = o.cover_at(x, y);
                if cover > 0.6 {
                    let d = ((x as f32 - mid - lean) / half).abs();
                    over(p, x as i64, y as i64, [255.0, 255.0, 255.0], (1.0 - d).max(0.0).powi(2) * 0.12 * cover);
                }
            }
        }
    }
}
