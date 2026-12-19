//! PTV's graphics drawn fine, for the Media Pimper's card (feed.rs): the channel's own pictures at the feed's 640 by 480, drawn by
//! the same code as the set's, at the same moment, but for that size, as a channel's graphics package drew for 480 lines.
//!
//! - **Its letters** are smooth (crate::feed's sans.rs), not the TVs' dots: heavy and round-ended for the graphics, the captions
//!   and the ads' cards, as a 2000s cable channel with a toy-block look had them; square-ended and heavier for what's composed big
//!   on the picture (a title, a stinger's block letters); a title too wide for title safe is made smaller till it fits (`fitted`).
//!   Where a broadcast would have set it in a real face and Windows has one (`set_in`, feed/fonts.rs): the level on the bug's
//!   other side in Arial Black, as a scoreboard's; WE'LL BE RIGHT BACK and the rating's card in Arial Bold, as a station's own cards were. The round
//!   strokes are PTV's toy look, which no Windows face is (its rounded and Cooper-like faces come with Office, not Windows), so
//!   they stay ours. Each is as tall as `CAP` of the five dots it stands in for, in the middle of them, so whatever's laid out round
//!   the dots (a band, a box, a line under another) has room round them.
//! - **Its graphics package** (the bug, the bands and their tabs, the LIVE box, YOU ARE WATCHING, the credits) is at its own size
//!   (`package`), smaller than the picture's dots, as P&D's is; the captions a little bigger (`said`); what's composed on the
//!   picture (the titles, the slams, the cards) is the set's composition at the feed's size.
//! - **Its bug** is its blocks rounded at their outer corners, smooth at their edges, with a soft shadow (`blocks`): the same
//!   cells, whatever they're doing, so every move of the set's bug is the feed's.
//! - **What depends on the screen's size** in time (YOU ARE WATCHING's crawl, reel.rs) follows the set's size (`set_size`), so the
//!   feed's goes on and off when the set's does.
//!
//! None of it is ever so on the sets: only while the feed draws (`drawing`), on the feeds' thread. Every drawing here is the fine
//! one; the dots' are where they always were, untouched.

use std::cell::Cell;

use pms_draw::solid::Rgb;
use crate::feed::fonts::{Cast, Cut, NORMAL};
use crate::feed::sans::Face;

/// How the feed's drawing: in step with a set how big, if it's known.
#[derive(Clone, Copy)]
struct Fine {
    set: Option<(usize, usize)>,
}

thread_local! {
    /// How what's drawn on this thread now is the feed's, if it is; and the Windows face its letters are set in, if they're set in
    /// one (`set_in`).
    static FINE: Cell<Option<Fine>> = const { Cell::new(None) };
    static SET_IN: Cell<Option<&'static Cast>> = const { Cell::new(None) };
}

/// The tank's level on the bug's other side (badge.rs), heavy as a scoreboard's.
pub(crate) static NUMBER: Cast = Cast { role: "PTV's bug's level", cuts: &[Cut::new("Arial", 900, NORMAL)], track: 0.0 };
/// WE'LL BE RIGHT BACK and the rating's card, as a station's own cards were set.
pub(crate) static CARD: Cast = Cast { role: "PTV's cards", cuts: &[Cut::new("Arial", 700, NORMAL)], track: 0.01 };

/// `draw`, its fine letters set in `cast`'s face where Windows has it (sans.rs's strokes where it hasn't). Nothing on a set, whose
/// letters are dots.
pub(crate) fn set_in<T>(cast: &'static Cast, draw: impl FnOnce() -> T) -> T {
    let was = SET_IN.replace(Some(cast));
    let out = draw();
    SET_IN.set(was);
    out
}

/// `draw`, as the feed draws: PTV's graphics fine, in step with a set `set` big (if it's known).
pub(crate) fn drawing<T>(set: Option<(usize, usize)>, draw: impl FnOnce() -> T) -> T {
    let was = FINE.replace(Some(Fine { set }));
    let out = pms_draw::solid::with_twins(super::bumps::fine_twin, draw);
    FINE.set(was);
    out
}

/// Whether PTV's graphics are being drawn fine (the feed's) on this thread now.
pub(crate) fn fine() -> bool {
    FINE.get().is_some()
}

/// The size of the set the feed's in step with, while the feed draws, if it's known.
pub(crate) fn set_size() -> Option<(usize, usize)> {
    FINE.get().and_then(|f| f.set)
}

/// Whether the graphics package is at the feed's own size: it's the feed. Only then is there room for the main program's bottom
/// line (look.rs). (The same as `fine` since the box over the news's shoulder stopped being the main program filmed, a picture
/// inside the feed's picture with its package at its own dots: it's a graphic of the news's own now.)
pub(crate) fn own_sizes() -> bool {
    fine()
}

/// How tall the fine letters' capitals are, of the five dots they stand in for.
const CAP: f32 = 0.84;

/// Pixels a dot of PTV's graphics package on a picture `h` tall: on a set, the picture's own dots, `dot`; on the feed, its own, a
/// 96th of the picture (5 on 480 lines: its letters' capitals 21 pixels tall, its bug 50 wide), chunky as the channel is but no
/// bigger than THC's and P&D's words beside it (an 80th was too big).
pub(crate) fn package(h: usize, dot: i64) -> i64 {
    if own_sizes() { (h / 96).max(1) as i64 } else { dot }
}

/// The corner the card's bug has, in the package's dots across and up. On the card the bug's in the bottom right of title safe,
/// where the set's is in the bottom left; what's laid out for the card keeps out of this corner.
pub(crate) const BUG_CORNER: (i64, i64) = (13, 10);

/// That corner in a picture `h` tall whose graphics go to `right` and `foot`, on the feed at its own sizes: its left, top, right and
/// foot. None on a set.
pub(crate) fn bug_corner(h: usize, (right, foot): (i64, i64)) -> Option<(i64, i64, i64, i64)> {
    let t = package(h, 1);
    own_sizes().then(|| (right - BUG_CORNER.0 * t, foot - BUG_CORNER.1 * t, right, foot))
}

/// Pixels a dot of the captions over a picture `h` tall: the set's dots; on the feed, a third again the package's (8 on 480 lines).
pub(crate) fn said(h: usize, dot: i64) -> i64 {
    if own_sizes() { (h / 60).max(1) as i64 } else { dot }
}

/// The face of the fine letters at `d` pixels a dot: below 9, the graphics' heavy round-ended face; to 16, what's composed on the
/// picture, square-ended and heavier; from 16, heavier and wider still. In a Windows face, inside `set_in`.
pub(crate) fn face(d: i64) -> Face {
    let cap = CAP * 5.0 * d.max(1) as f32;
    let face = match d {
        ..9 => Face::new(cap, (cap * 0.2).max(1.6)).tracked((cap * 0.11).max(1.0)),
        9..16 => Face::new(cap, cap * 0.23).squared(1.0).tracked(cap * 0.09),
        16.. => Face::new(cap, cap * 0.25).squared(1.06).tracked(cap * 0.07),
    };
    match SET_IN.get() {
        Some(cast) => face.cast(cast),
        None => face,
    }
}

/// How far down from where the dots' top would be the fine letters' capitals start: they're in the middle of the dots' height.
pub(crate) fn lowered(d: i64) -> i64 {
    ((5.0 * d as f32 * (1.0 - CAP)) / 2.0).round() as i64
}

/// How wide `text` is at `d` pixels a dot: in the dots, three a letter and one between; fine, as the face lays it.
pub(crate) fn width(text: &str, d: i64) -> i64 {
    if fine() { face(d).width(text) as i64 } else { (text.chars().count() as i64 * 4 - 1).max(0) * d }
}

/// The most pixels a dot, up to `d`, that `text` fits `room` at: on the feed, a title as big as it's composed unless title safe's too
/// narrow for it, as a broadcast's titles kept to it; on a set, `d`.
pub(crate) fn fitted(text: &str, d: i64, room: i64) -> i64 {
    if fine() { (1..=d).rev().find(|d| width(text, *d) <= room).unwrap_or(1) } else { d }
}

/// How far the pen goes for `text` at `d` pixels a dot, to where the next letter would start.
pub(crate) fn advance(text: &str, d: i64) -> i64 {
    if fine() {
        let f = face(d);
        f.width(text) as i64 + if text.is_empty() { 0 } else { f.track.round() as i64 }
    } else {
        text.chars().count() as i64 * 4 * d
    }
}

/// How thick the edge round fine letters at `d` pixels a dot is.
fn edge_of(d: i64) -> f32 {
    face(d).cap * 0.12 + 0.5
}

/// Somewhere PTV draws: the shown picture (bumps.rs's `Rows`), the main program's (look.rs's painting).
pub(crate) trait Surface {
    fn size(&self) -> (i64, i64);
    fn get(&self, x: i64, y: i64) -> Rgb;
    fn put(&mut self, x: i64, y: i64, c: Rgb);

    /// `c` over what's at (`x`, `y`), `k` of it.
    fn blend(&mut self, x: i64, y: i64, c: Rgb, k: f32) {
        let (w, h) = self.size();
        if k <= 0.0 || x < 0 || y < 0 || x >= w || y >= h {
            return;
        }
        let c = if k >= 1.0 { c } else { pms_draw::solid::mix(self.get(x, y), c, k) };
        self.put(x, y, c);
    }
}

/// Each pixel `text` at `d` pixels a dot covers, its dots' top left at (`x`, `y`), grown `grow` pixels each side, and how much:
/// to `put`. Where its right side is.
fn each(text: &str, (x, y): (i64, i64), d: i64, grow: f32, mut put: impl FnMut(i64, i64, f32)) -> i64 {
    let f = face(d);
    let f = if grow > 0.0 { f.grown(grow) } else { f };
    i64::from(f.each(text, x as i32, (y + lowered(d)) as i32, |px, py, a| put(i64::from(px), i64::from(py), a)))
}

/// `text`, fine, `d` pixels a dot, its dots' top left at (`x`, `y`), in `col`; with an edge of `edge` round it if there's one; only
/// what of it is from `clip`'s first to short of its second, across.
pub(crate) fn text<S: Surface>(s: &mut S, text: &str, (x, y): (i64, i64), d: i64, col: Rgb, edge: Option<Rgb>, clip: (i64, i64)) {
    let inside = |px: i64| (clip.0..clip.1).contains(&px);
    if let Some(edge) = edge {
        each(text, (x, y), d, edge_of(d), |px, py, a| {
            if inside(px) {
                s.blend(px, py, edge, a);
            }
        });
    }
    each(text, (x, y), d, 0.0, |px, py, a| {
        if inside(px) {
            s.blend(px, py, col, a);
        }
    });
}

/// No clip: all of it.
pub(crate) const WHOLE: (i64, i64) = (i64::MIN, i64::MAX);

/// `text`, fine, with soft shadows under it, down and to the right, as far as the dots' (`dots`: how far, in dots, and how dark).
pub(crate) fn shadowed<S: Surface>(s: &mut S, text: &str, (x, y): (i64, i64), d: i64, col: Rgb, dots: &[(f32, f32)]) {
    for (off, a) in dots {
        let off = (off * d as f32 * 0.35).round().max(1.0) as i64;
        each(text, (x + off, y + off), d, 0.0, |px, py, k| s.blend(px, py, [0, 0, 0], k * a));
    }
    each(text, (x, y), d, 0.0, |px, py, a| s.blend(px, py, col, a));
}

/// `text`, fine, in a gradient down its letters (`paint`, from their capitals' top at 0 to their foot at 1), edged in `edge`; and,
/// `spiked`, a point up off each letter's top left, leaning right, as a metal band's are.
pub(crate) fn chrome<S: Surface>(s: &mut S, text: &str, (x, y): (i64, i64), d: i64, edge: Rgb, spiked: bool, paint: impl Fn(f32) -> Rgb) {
    let f = face(d);
    let top = y + lowered(d);
    let chars: Vec<char> = text.chars().collect();
    let spikes: Vec<[(f32, f32); 3]> = (0..chars.len())
        .filter(|i| spiked && chars[*i] != ' ')
        .map(|i| {
            // The letter's left, where the pen puts it, and a point off its top as wide as a stroke and a third of a capital tall.
            let l = (x + advance(&chars[..i].iter().collect::<String>(), d)) as f32;
            let (foot, w, up) = (top as f32 + f.weight * 0.6, f.weight * 1.1, f.cap * 0.3);
            [(l, foot), (l + w, foot), (l + w * 0.9, top as f32 - up)]
        })
        .collect();
    let grow = edge_of(d);
    for t in &spikes {
        triangle(t, grow, |px, py, a| s.blend(px, py, edge, a));
    }
    each(text, (x, y), d, grow, |px, py, a| s.blend(px, py, edge, a));
    for t in &spikes {
        triangle(t, 0.0, |px, py, a| s.blend(px, py, [255, 255, 255], a));
    }
    let cap = f.cap.max(1.0);
    each(text, (x, y), d, 0.0, |px, py, a| s.blend(px, py, paint((py - top) as f32 / cap), a));
}

/// Each pixel the triangle `t` covers, grown `grow` each side, and how much: smooth at its edges.
fn triangle(t: &[(f32, f32); 3], grow: f32, mut put: impl FnMut(i64, i64, f32)) {
    let (x0, x1) = (t.iter().map(|p| p.0).fold(f32::MAX, f32::min) - grow - 1.0, t.iter().map(|p| p.0).fold(f32::MIN, f32::max) + grow + 1.0);
    let (y0, y1) = (t.iter().map(|p| p.1).fold(f32::MAX, f32::min) - grow - 1.0, t.iter().map(|p| p.1).fold(f32::MIN, f32::max) + grow + 1.0);
    // How far a point is outside each edge (the triangle's points in either order).
    let turn = (t[1].0 - t[0].0) * (t[2].1 - t[0].1) - (t[1].1 - t[0].1) * (t[2].0 - t[0].0);
    let sign = if turn < 0.0 { -1.0 } else { 1.0 };
    let outside = |px: f32, py: f32| {
        (0..3)
            .map(|i| {
                let (a, b) = (t[i], t[(i + 1) % 3]);
                let (ex, ey) = (b.0 - a.0, b.1 - a.1);
                let long = (ex * ex + ey * ey).sqrt().max(1e-6);
                -sign * (ex * (py - a.1) - ey * (px - a.0)) / long
            })
            .fold(f32::MIN, f32::max)
    };
    for py in y0.floor() as i64..y1.ceil() as i64 {
        for px in x0.floor() as i64..x1.ceil() as i64 {
            let k = (0.5 - (outside(px as f32 + 0.5, py as f32 + 0.5) - grow)).clamp(0.0, 1.0);
            if k > 0.0 {
                put(px, py, k);
            }
        }
    }
}

/// `text`, fine, standing out `deep` pixels down and to the right in `side` (darker the further back), edged `line` pixels in
/// `ink`, its face in `face`: block letters, as a stinger's are.
pub(crate) fn extruded<S: Surface>(s: &mut S, text: &str, (x, y): (i64, i64), d: i64, (face_col, side): (Rgb, Rgb), deep: i64, ink: Rgb) {
    // The letters' cover once, in a box round them, and everything from that: the edge, the side, the face.
    let f = face(d);
    let grow = edge_of(d);
    let pad = grow.ceil() as i64 + 2;
    let (left, top) = (x - pad, y + lowered(d) - pad);
    let (w, h) = (f.width(text) as i64 + 2 * pad + deep + 2, f.cap.ceil() as i64 + 2 * pad + deep + 2);
    let mut cover = vec![0f32; (w * h) as usize];
    let mut edged = vec![0f32; (w * h) as usize];
    let lay = |into: &mut Vec<f32>, g: f32| {
        each(text, (x, y), d, g, |px, py, a| {
            let (i, j) = (px - left, py - top);
            if i >= 0 && j >= 0 && i < w && j < h {
                let at = (j * w + i) as usize;
                into[at] = into[at].max(a);
            }
        });
    };
    lay(&mut cover, 0.0);
    lay(&mut edged, grow);
    // A cover's most over `from` to `to` steps back down the diagonal: a window, widened by doubling.
    let behind = |buf: &[f32], from: i64, to: i64| -> Vec<f32> {
        let shifted = |buf: &[f32], k: i64| -> Vec<f32> {
            let (w, k) = (w as usize, k.clamp(0, w.min(h)) as usize);
            let mut out = vec![0f32; buf.len()];
            for (j, row) in out.chunks_exact_mut(w).enumerate().skip(k) {
                row[k..].copy_from_slice(&buf[(j - k) * w..(j - k) * w + w - k]);
            }
            out
        };
        let (n, mut span, mut most) = (to - from + 1, 1, shifted(buf, from));
        while span * 2 <= n {
            let back = shifted(&most, span);
            most.iter_mut().zip(back).for_each(|(a, b)| *a = a.max(b));
            span *= 2;
        }
        if span < n {
            let back = shifted(&most, n - span);
            most.iter_mut().zip(back).for_each(|(a, b)| *a = a.max(b));
        }
        most
    };
    // The edge round all of it, the front and its depth; the side, its every step back; and how many steps back the nearest of them
    // is, for its shade (each the one up and to the left's and one more, where the face isn't).
    let ink_k = behind(&edged, 0, deep);
    let side_k = behind(&cover, 1, deep.max(1));
    let mut steps = vec![i64::MAX; (w * h) as usize];
    for j in 0..h {
        for i in 0..w {
            let at = (j * w + i) as usize;
            steps[at] = if cover[at] >= 0.5 { 0 } else if i > 0 && j > 0 { steps[at - w as usize - 1].saturating_add(1) } else { i64::MAX };
        }
    }
    // All three over what's there, at once.
    let (sw, sh) = s.size();
    let over = |c: [f32; 3], col: Rgb, k: f32| std::array::from_fn(|n| c[n] + (f32::from(col[n]) - c[n]) * k.clamp(0.0, 1.0));
    for j in 0..h {
        for i in 0..w {
            let at = (j * w + i) as usize;
            let (e, sk, front) = (ink_k[at], side_k[at], cover[at]);
            let (px, py) = (left + i, top + j);
            if (e <= 0.0 && sk <= 0.0 && front <= 0.0) || px < 0 || py < 0 || px >= sw || py >= sh {
                continue;
            }
            let mut c = s.get(px, py).map(f32::from);
            c = over(c, ink, e);
            if sk > 0.0 {
                let near = if steps[at] >= 1 { steps[at] } else if i > 0 && j > 0 { steps[at - w as usize - 1].saturating_add(1) } else { 1 };
                c = over(c, pms_draw::solid::shade(side, 1.0 - 0.35 * near.clamp(1, deep.max(1)) as f32 / deep.max(1) as f32), sk);
            }
            c = over(c, face_col, front);
            s.put(px, py, c.map(|v| v.round().clamp(0.0, 255.0) as u8));
        }
    }
}

/// A block of the bug: its cell, and its color and how much of what's under it it covers.
pub(crate) type Block = (i64, i64, Rgb, f32);

/// Blocks, fine: `cells`, each `d` pixels square from (`x0`, `y0`), as one shape, its outer corners rounded and its edges smooth, each
/// pixel in the color of the block it's in; and under them, if there's one, a soft shadow of them all, `(off, k)`: `off` of a block
/// down and to the right, `k` dark. The bug, and whatever's drawn in its cells.
pub(crate) fn blocks<S: Surface>(s: &mut S, (x0, y0): (i64, i64), d: i64, cells: &[Block], shadow: Option<(f32, f32)>) {
    glass_blocks(s, (x0, y0), d, cells, shadow, 0.0);
}

/// The same, as glass when `gloss` is more than 0 (the main program's polished bug on the card, glow.rs): rounder, each block lit
/// toward its top and a little darker toward its foot.
pub(crate) fn glass_blocks<S: Surface>(s: &mut S, (x0, y0): (i64, i64), d: i64, cells: &[Block], shadow: Option<(f32, f32)>, gloss: f32) {
    if cells.is_empty() || d <= 0 {
        return;
    }
    let df = d as f32;
    let has = |x: i64, y: i64| cells.iter().any(|c| (c.0, c.1) == (x, y));
    // Each block's box in pixels, pulled in a corner's round where it has no neighbor, and its corners as round as that.
    let r = df * if gloss > 0.0 { 0.42 } else { 0.32 };
    let boxes: Vec<([f32; 4], Rgb, f32)> = cells
        .iter()
        .map(|&(cx, cy, col, a)| {
            let (l, t) = ((x0 + cx * d) as f32, (y0 + cy * d) as f32);
            let pull = |free: bool| if free { r } else { 0.0 };
            ([l + pull(!has(cx - 1, cy)), t + pull(!has(cx, cy - 1)), l + df - pull(!has(cx + 1, cy)), t + df - pull(!has(cx, cy + 1))], col, a)
        })
        .collect();
    let sd = |b: &[f32; 4], px: f32, py: f32| {
        let (qx, qy) = ((b[0] - px).max(px - b[2]), (b[1] - py).max(py - b[3]));
        qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
    };
    let (cx0, cy0) = (cells.iter().map(|c| c.0).min().unwrap_or(0), cells.iter().map(|c| c.1).min().unwrap_or(0));
    let (cx1, cy1) = (cells.iter().map(|c| c.0).max().unwrap_or(0) + 1, cells.iter().map(|c| c.1).max().unwrap_or(0) + 1);
    // Which blocks are in each cell, so that a point's asked of only those round it.
    let gw = (cx1 - cx0) as usize;
    let mut grid: Vec<Vec<usize>> = vec![Vec::new(); gw * (cy1 - cy0) as usize];
    for (i, c) in cells.iter().enumerate() {
        grid[(c.1 - cy0) as usize * gw + (c.0 - cx0) as usize].push(i);
    }
    // How far a point is outside the whole shape, and the block it's nearest.
    let nearest = |px: f32, py: f32| {
        let (cx, cy) = (((px - x0 as f32) / df).floor() as i64, ((py - y0 as f32) / df).floor() as i64);
        let mut best = (f32::MAX, [0; 3], 0.0);
        for gy in (cy - 1).max(cy0)..(cy + 2).min(cy1) {
            for gx in (cx - 1).max(cx0)..(cx + 2).min(cx1) {
                for &i in &grid[(gy - cy0) as usize * gw + (gx - cx0) as usize] {
                    let (b, col, a) = &boxes[i];
                    let dist = sd(b, px, py);
                    if dist < best.0 {
                        best = (dist, *col, *a);
                    }
                }
            }
        }
        best
    };
    let (off, dark) = shadow.unwrap_or((0.0, 0.0));
    let (soft, reach) = (df * 0.35, (off * df).ceil() as i64 + d);
    for py in y0 + cy0 * d - 1..y0 + cy1 * d + reach + 1 {
        for px in x0 + cx0 * d - 1..x0 + cx1 * d + reach + 1 {
            let (fx, fy) = (px as f32 + 0.5, py as f32 + 0.5);
            let (dist, col, a) = nearest(fx, fy);
            let k = (0.5 - dist).clamp(0.0, 1.0);
            if dark > 0.0 {
                // The shadow, soft, where the blocks don't cover it.
                let (sdist, ..) = nearest(fx - off * df, fy - off * df);
                let sk = (0.5 - sdist / soft).clamp(0.0, 1.0) * (1.0 - k);
                s.blend(px, py, [0, 0, 0], sk * dark);
            }
            if k > 0.0 {
                let col = if gloss > 0.0 {
                    // Lit toward the top of its block, and its edge a little darker, as glass is.
                    let t = (fy - y0 as f32).rem_euclid(df) / df;
                    let lit = (1.0 - t * 1.6).max(0.0) * gloss;
                    let edge = (1.0 + dist / (df * 0.3)).clamp(0.0, 1.0) * 0.18;
                    pms_draw::solid::mix(pms_draw::solid::mix(col, [255, 255, 255], lit), [0, 0, 0], edge)
                } else {
                    col
                };
                s.blend(px, py, col, k * a);
            }
        }
    }
}

/// Pee running off the foot of `line`, fine, as the set's runs off its dots (throne.rs's `drips`): the line across the middle at `d`
/// pixels a dot, its top at `y`; from a third of each letter's width, where the letter stands on its foot there and the same hash
/// says so, a run as long as the set's (in the picture's dots, `dot`), round at its end.
pub(crate) fn drips<S: Surface>(s: &mut S, line: &str, y: i64, d: i64, dot: i64, t: f32, seed: i64) {
    let (w, _) = s.size();
    let x0 = (w - width(line, d)) / 2;
    // Where the letters stand on their foot: the cover of their last row.
    let f = face(d);
    let foot = y + lowered(d) + f.cap.round() as i64 - 1;
    let mut stands = std::collections::HashMap::new();
    each(line, (x0, y), d, 0.0, |px, py, a| {
        if py == foot {
            stands.insert(px, a);
        }
    });
    let chars: Vec<char> = line.chars().collect();
    let thick = (f.weight * 0.55).max(2.0);
    for i in 0..chars.len() {
        let left = x0 + advance(&chars[..i].iter().collect::<String>(), d);
        let wide = (advance(&chars[i].to_string(), d) - f.track.round() as i64).max(1);
        for rx in 0..3i64 {
            let x = left + wide * (2 * rx + 1) / 6;
            if stands.get(&x).is_none_or(|a| *a < 0.5) || pms_draw::solid::noise(&[i as i64, rx, seed, 77]) < 170 {
                continue;
            }
            let long = ((t * 6.0 * dot as f32) as i64).min(2 + pms_draw::solid::noise(&[i as i64, rx, seed, 78]) * 4 * dot / 255);
            if long <= 0 {
                continue;
            }
            // The run, and a drop at its end.
            let (cx, top, end) = (x as f32 + 0.5, foot as f32, (foot + long) as f32);
            let r = thick * 0.75;
            for py in foot..foot + long + r.ceil() as i64 + 1 {
                for px in (cx - r - 1.0).floor() as i64..(cx + r + 1.0).ceil() as i64 {
                    let (fx, fy) = (px as f32 + 0.5, py as f32 + 0.5);
                    let run = if fy <= end { (fx - cx).abs() - thick / 2.0 } else { f32::MAX };
                    let blob = (fx - cx).hypot(fy - (end - r * 0.4)) - r;
                    let k = (0.5 - run.min(blob)).clamp(0.0, 1.0);
                    if k > 0.0 && fy >= top {
                        s.blend(px, py, if fy > end - r { super::bumps::PEE_DARK } else { super::bumps::PEE }, k);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Pic(Vec<Rgb>, i64, i64);

    impl Surface for Pic {
        fn size(&self) -> (i64, i64) {
            (self.1, self.2)
        }
        fn get(&self, x: i64, y: i64) -> Rgb {
            self.0[(y * self.1 + x) as usize]
        }
        fn put(&mut self, x: i64, y: i64, c: Rgb) {
            self.0[(y * self.1 + x) as usize] = c;
        }
    }

    #[test]
    fn its_sizes_and_widths_are_the_dots_on_a_set_and_its_own_on_the_feed() {
        assert_eq!((fine(), package(480, 10), said(480, 10), width("PTV", 2), advance("PTV", 2)), (false, 10, 10, 22, 24));
        drawing(Some((85, 48)), || {
            assert_eq!((fine(), set_size(), package(480, 10), said(480, 10)), (true, Some((85, 48)), 5, 8));
            // Smooth letters are narrower than the dots, on the whole, and the pen goes a letter's room further than a width.
            assert!(width("PTV NEWS", 5) < 31 * 5 && width("PTV NEWS", 5) > 20 * 5);
            assert!(advance("PTV", 5) > width("PTV", 5));
        });
        assert!(!fine() && set_size().is_none(), "only while it draws");
    }

    /// On the feed, every caption of the shows and the ads, filled in as wide as it can be, in every language, fits title safe at the
    /// captions' size.
    #[test]
    fn on_the_feed_every_caption_fits_title_safe() {
        let room = crate::feed::safe::title(640, 480).w as i64;
        drawing(None, || {
            let d = said(480, 10);
            for (language, l) in crate::lang::LANGUAGES.iter().enumerate() {
                let time = crate::lang::fill(crate::lang::ptv_news::HOURS.of(language), &[("n", &999)]);
                let shows = crate::lang::ptv_shows::all().map(|id| (id.key(), crate::lang::fill(id.of(language), &[("level", &100), ("n", &99), ("time", &time)])));
                let ads = crate::lang::ptv_ads::all().map(|id| (id.key(), crate::lang::fill(id.of(language), &[("level", &100), ("time", &"23:59")])));
                for (key, text) in shows.chain(ads) {
                    for line in super::super::reel::lines(&text) {
                        assert!(width(&line, d) <= room, "{}: {key}: {line} is {} wide", l.code, width(&line, d));
                    }
                }
            }
        });
    }

    #[test]
    fn letters_and_blocks_are_drawn_smooth_where_they_should_be() {
        let mut p = Pic(vec![[0, 0, 0]; 200 * 60], 200, 60);
        drawing(None, || text(&mut p, "LIVE", (10, 10), 5, [255, 255, 255], Some([200, 0, 0]), WHOLE));
        let lit = p.0.iter().filter(|c| **c == [255, 255, 255]).count();
        let soft = p.0.iter().filter(|c| c[1] == c[2] && c[1] > 20 && c[1] < 235).count();
        assert!(lit > 100 && soft > 0, "{lit} {soft}");
        // Inside the dots' box (25 tall from 10), and edged.
        assert!(p.0.iter().enumerate().all(|(i, c)| *c == [0, 0, 0] || (5..42).contains(&(i as i64 / 200))));
        assert!(p.0.iter().any(|c| c[0] > 100 && c[1] == 0));
        // Two blocks side by side: one shape, round outside, square where they meet.
        let mut p = Pic(vec![[0, 0, 0]; 40 * 30], 40, 30);
        blocks(&mut p, (5, 5), 10, &[(0, 0, [255, 255, 255], 1.0), (1, 0, [255, 255, 255], 1.0)], Some((0.5, 0.5)));
        assert_eq!((p.get(15, 10), p.get(10, 10)), ([255, 255, 255], [255, 255, 255]), "solid across the seam");
        assert!(p.get(5, 5)[0] < 128, "a rounded corner");
        assert!(p.get(26, 17)[0] == 0 && p.get(27, 17) == [0, 0, 0], "the shadow's dark");
    }
}
