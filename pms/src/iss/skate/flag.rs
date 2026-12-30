//! The flag by his spot: one white cloth on its pole, hung from a rod along its top as Apollo's were, and on it, in red, a
//! logotype that reads WORM. It's drawn in the manner of NASA's logotype of 1975, the one they call the worm: one heavy stroke, as
//! wide everywhere, round turns, no crossbars and no serifs, the letters close together. A parody in a style: none of NASA's marks
//! is here, nor its name, and the four letters are our own, each the middle line of a stroke made of lines and arcs. It's art, as
//! a logo is, and not a text: it isn't translated.
//!
//! The cloth is one face, unlit, and all there is to see of it is its texture (`worm`), worked out for each pixel from how far
//! that is from the strokes: no bitmap, no strips, no steps, at any size. Its soft folds are the texture's too, drifting slowly
//! with `Ctx::t`. The graphics card draws the same (gpu/skate.hlsl's `skate_worm`: the same numbers, the same steps); nothing
//! here steps from one color to another, so that a last bit's difference between the two is a part of a shade of one pixel.

use std::f32::consts::TAU;

use super::super::bumps::GOLD;
use pms_draw::solid::{Ctx, Face, Mesh, Rgb, V3, all, clamp01, color, cube, mix, shade, textured};

const LINEN: Rgb = [240, 240, 244];
const INK: Rgb = [224, 48, 36];
const POLE: Rgb = [176, 176, 186];

/// Where its pole stands, and how high; its cloth, how wide and how high; and how high up the rod it hangs from is.
pub(super) const POLE_AT: V3 = [-1.45, 0.0, 4.5];
const POLE_HIGH: f32 = 2.38;
const WIDE: f32 = 1.5;
const HIGH: f32 = 0.9;
const ROD: f32 = 2.3;
/// How much of the cloth's width the pole hides, and of its height the rod.
const BEHIND_POLE: f32 = 0.035;
const BEHIND_ROD: f32 = 0.02;

/// What the cloth's texture is told (its material's two numbers), in tenths of a millimetre on the cloth: how wide the soft edge
/// of a stroke is, and how much heavier than drawn the stroke is, each side. On the feed, an edge a little under a pixel of its
/// picture wide. On a set, whose size isn't known here, one a third of a pixel of the smallest set's wide (and of a set at 200%,
/// two thirds), which the picture's own halving softens further; and the stroke a quarter as heavy again, as small print is cut
/// heavier, or the red would be pink there (heavier still, and the letters close up on a set at 150%).
const ON_THE_FEED: [i32; 2] = [80, 0];
const ON_A_SET: [i32; 2] = [300, 70];

/// The flag, onto `out`. What drifts on it (its cloth's folds) drifts with the time its texture is told (`Ctx::t`).
pub(super) fn flag(_t: f32, out: &mut Mesh) {
    let [px, _, pz] = POLE_AT;
    out.extend(cube([px - 0.035, 0.0, pz - 0.035], [px + 0.035, POLE_HIGH, pz + 0.035], all(color(POLE)), false));
    out.extend(cube([px - 0.07, POLE_HIGH, pz - 0.07], [px + 0.07, POLE_HIGH + 0.12, pz + 0.07], all(color(GOLD)), false));
    out.extend(cube([px - WIDE, ROD - 0.02, pz - 0.02], [px, ROD + 0.02, pz + 0.02], all(color(POLE)), false));
    // The cloth: one face, and its back, which is the same seen through. Unlit: its shades are its texture's own.
    let mat = textured(worm).unlit().with(if super::super::fine::fine() { ON_THE_FEED } else { ON_A_SET });
    let pts = [[px - WIDE, ROD - HIGH, pz], [px, ROD - HIGH, pz], [px, ROD, pz], [px - WIDE, ROD, pz]];
    for n in [[0.0, 0.0, -1.0], [0.0, 0.0, 1.0]] {
        out.push(Face { pts, n, mat, obj: pts, id: 0 });
    }
}

// --- The logotype ---------------------------------------------------------------------------------------------------------------
// In cap heights: x from a letter's left, y up from the baseline. A letter is the middle line of its stroke, the stroke `HALF` to
// either side of it, cut flat at the baseline and at the cap line.

/// The cap height, in metres on the cloth.
const CAP: f32 = 0.27;
/// Half the stroke: a fifth of the cap height in all, as heavy as the worm's.
const HALF: f32 = 0.1;
/// The middle line of a stroke along the cap line.
const TOP: f32 = 1.0 - HALF;
/// Further than anything is from a stroke.
const NOWHERE: f32 = 1e9;

/// M, and W, which is M upside down: an upright stem, a round turn at its top (`TURN` round at its middle line) into a diagonal
/// down to another round turn on the baseline, in the letter's middle; and the same again, mirrored. `LEAN` is the way from the
/// middle of the top turn's circle to where the diagonal leaves it: 16 degrees and a quarter up from level (a 7-24-25
/// triangle's cos and sin), so the diagonal leans as far off upright. Then where the top turn's circle is, how far across the
/// letter's middle is, where the bottom turn's circle is, and where the diagonal leaves the one and meets the other.
const TURN: f32 = 0.13;
const LEAN: [f32; 2] = [0.96, 0.28];
const M_TURN: [f32; 2] = [HALF + TURN, TOP - TURN];
const M_MID: f32 = HALF + TURN + 2.0 * TURN * LEAN[0] + LEAN[1] / LEAN[0] * (1.0 - 2.0 * HALF - 2.0 * TURN + 2.0 * TURN * LEAN[1]);
const M_VALLEY: [f32; 2] = [M_MID, HALF + TURN];
const M_FROM: [f32; 2] = [M_TURN[0] + TURN * LEAN[0], M_TURN[1] + TURN * LEAN[1]];
const M_TO: [f32; 2] = [M_VALLEY[0] - TURN * LEAN[0], M_VALLEY[1] - TURN * LEAN[1]];
const M_WIDE: f32 = 2.0 * M_MID;
/// O: a ring, its middle line a box `O_ROUND` round at its corners: as round as its height lets them be, so its sides are half
/// circles, with a short straight between them at the top and at the bottom.
const O_WIDE: f32 = 1.06;
const O_ROUND: f32 = 0.4;
/// R: a stem, a round turn at its top (`R_TOP` round) into a bar, a bowl of half a circle (`R_BOWL` round, about `R_BOWL_X`) back
/// to the stem at `R_LOW`, and a leg from under the bowl through the baseline, where it's cut (at 0.78 across).
const R_WIDE: f32 = 0.9;
const R_TOP: f32 = 0.14;
const R_BOWL: f32 = 0.21;
const R_BOWL_X: f32 = R_WIDE - HALF - R_BOWL;
const R_LOW: f32 = TOP - 2.0 * R_BOWL;
const R_LEG: [[f32; 2]; 2] = [[0.44, R_LOW], [1.12, -R_LOW]];
/// Where each letter's left is, W's at 0: close together, and a round letter's neighbours closer still. How wide it all is.
const X_O: f32 = M_WIDE + 0.055;
const X_R: f32 = X_O + O_WIDE + 0.055;
const X_M: f32 = X_R + R_WIDE + 0.07;
const LOGO_WIDE: f32 = X_M + M_WIDE;
/// Where on the cloth the logotype's left and its baseline are, in metres from the cloth's free side and from its hem: in the
/// middle of what the pole and the rod leave to see.
const LEFT: f32 = (WIDE - BEHIND_POLE - LOGO_WIDE * CAP) / 2.0;
const BASE: f32 = (HIGH - BEHIND_ROD - CAP) / 2.0;
/// How far from a letter its stroke is still looked for: further than a stroke's edge is ever soft.
const REACH: f32 = 0.2;

/// How far `p` is from the line from `a` to `b`.
fn line(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let (d, q) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
    let t = clamp01((q[0] * d[0] + q[1] * d[1]) / (d[0] * d[0] + d[1] * d[1]));
    let (x, y) = (q[0] - d[0] * t, q[1] - d[1] * t);
    (x * x + y * y).sqrt()
}

/// How far `p` is from an arc `r` round about `c`, counter-clockwise from the way `a` to the way `b` (half a turn at most).
/// Past its ends, nowhere near: what it joins there is as near.
fn arc(p: [f32; 2], c: [f32; 2], r: f32, a: [f32; 2], b: [f32; 2]) -> f32 {
    let (x, y) = (p[0] - c[0], p[1] - c[1]);
    if a[0] * y - a[1] * x >= 0.0 && x * b[1] - y * b[0] >= 0.0 { ((x * x + y * y).sqrt() - r).abs() } else { NOWHERE }
}

/// How far (x, y) of an M is from its stroke's middle line: one half of it, the other folded onto it.
fn letter_m(x: f32, y: f32) -> f32 {
    let p = [M_MID - (x - M_MID).abs(), y];
    line(p, [HALF, -1.0], [HALF, M_TURN[1]])
        .min(arc(p, M_TURN, TURN, LEAN, [-1.0, 0.0]))
        .min(line(p, M_FROM, M_TO))
        .min(arc(p, M_VALLEY, TURN, [-LEAN[0], -LEAN[1]], [0.0, -1.0]))
}

fn letter_o(x: f32, y: f32) -> f32 {
    let (qx, qy) = ((x - O_WIDE / 2.0).abs() - (O_WIDE / 2.0 - HALF - O_ROUND), (y - 0.5).abs() - (0.5 - HALF - O_ROUND));
    let (ox, oy) = (qx.max(0.0), qy.max(0.0));
    ((ox * ox + oy * oy).sqrt() + qx.max(qy).min(0.0) - O_ROUND).abs()
}

fn letter_r(x: f32, y: f32) -> f32 {
    let p = [x, y];
    line(p, [HALF, -1.0], [HALF, TOP - R_TOP])
        .min(arc(p, [HALF + R_TOP, TOP - R_TOP], R_TOP, [0.0, 1.0], [-1.0, 0.0]))
        .min(line(p, [HALF + R_TOP, TOP], [R_BOWL_X, TOP]))
        .min(arc(p, [R_BOWL_X, TOP - R_BOWL], R_BOWL, [0.0, -1.0], [0.0, 1.0]))
        .min(line(p, [R_BOWL_X, R_LOW], [HALF, R_LOW]))
        .min(line(p, R_LEG[0], R_LEG[1]))
}

/// How far (x, y), in cap heights from the logotype's left and its baseline, is from the nearest stroke's middle line: W, O, R, M.
fn strokes(x: f32, y: f32) -> f32 {
    let mut d = NOWHERE;
    if x < M_WIDE + REACH {
        d = d.min(letter_m(x, 1.0 - y));
    }
    if x > X_O - REACH && x < X_O + O_WIDE + REACH {
        d = d.min(letter_o(x - X_O, y));
    }
    if x > X_R - REACH && x < X_R + R_WIDE + REACH {
        d = d.min(letter_r(x - X_R, y));
    }
    if x > X_M - REACH {
        d = d.min(letter_m(x - X_M, y));
    }
    d
}

/// The logotype's strokes as lines to build it of elsewhere (brands.rs's signs and stickers, PTV's bug's partner): each stroke's
/// middle line, in cap heights from the logotype's left and its baseline, its arcs in `steps` pieces each, and whether it goes
/// round. Its stems run past the baseline and the cap line, to be cut there, as the cloth's are. `LOGO_WIDE` across, a stroke
/// `HALF` to either side of each.
/// Lines to draw, each its points and whether it closes on itself.
pub(in super::super) type Lines = Vec<(Vec<[f32; 2]>, bool)>;

pub(in super::super) fn worm_lines(steps: usize) -> Lines {
    let arc = |c: [f32; 2], r: f32, from: f32, to: f32| -> Vec<[f32; 2]> {
        (0..=steps).map(|i| from + (to - from) * i as f32 / steps as f32).map(|a| [c[0] + r * a.cos(), c[1] + r * a.sin()]).collect()
    };
    let lean = LEAN[1].atan2(LEAN[0]);
    // M's left half, from below the baseline up its stem, over its top turn, down the diagonal and round the valley to its middle.
    let mut half = vec![[HALF, -0.3]];
    half.extend(arc(M_TURN, TURN, std::f32::consts::PI, lean));
    half.extend(arc(M_VALLEY, TURN, std::f32::consts::PI + lean, 1.5 * std::f32::consts::PI));
    let mut m = half.clone();
    m.extend(half.iter().rev().skip(1).map(|p| [2.0 * M_MID - p[0], p[1]]));
    let moved = |line: &[[f32; 2]], dx: f32| line.iter().map(|p| [p[0] + dx, p[1]]).collect::<Vec<_>>();
    let w = m.iter().map(|p| [p[0], 1.0 - p[1]]).collect::<Vec<_>>();
    // O: a box round at its corners, its sides half circles.
    let (ox, oy) = (O_WIDE / 2.0 - HALF - O_ROUND, 0.5 - HALF - O_ROUND);
    let (cx, cy) = (O_WIDE / 2.0, 0.5);
    let q = std::f32::consts::FRAC_PI_2;
    let mut o = Vec::new();
    for (k, (sx, sy)) in [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)].into_iter().enumerate() {
        o.extend(arc([cx + sx * ox, cy + sy * oy], O_ROUND, k as f32 * q, (k + 1) as f32 * q));
    }
    o.dedup_by(|a, b| (a[0] - b[0]).hypot(a[1] - b[1]) < 1e-4);
    // R: up its stem, round into its bar, round its bowl and back to the stem; its leg apart.
    let mut r = vec![[HALF, -0.3]];
    r.extend(arc([HALF + R_TOP, TOP - R_TOP], R_TOP, std::f32::consts::PI, q));
    r.extend(arc([R_BOWL_X, TOP - R_BOWL], R_BOWL, q, -q));
    r.push([HALF, R_LOW]);
    let leg = vec![R_LEG[0], R_LEG[1]];
    vec![(w, false), (moved(&o, X_O), true), (moved(&r, X_R), false), (moved(&leg, X_R), false), (moved(&m, X_M), false)]
}

/// How wide the logotype is, in cap heights, and half its stroke.
pub(in super::super) const WORM_WIDE: f32 = LOGO_WIDE;
pub(in super::super) const WORM_HALF: f32 = HALF;

/// How much of the logotype's red there is at (x, y) of the cloth, in metres from its free side and its hem: all of it (1) inside
/// a stroke, none outside, and from one to the other across `soft` metres at its edge; the stroke `bold` metres heavier each side.
fn ink(x: f32, y: f32, soft: f32, bold: f32) -> f32 {
    let (lx, ly) = ((x - LEFT) / CAP, (y - BASE) / CAP);
    let close = lx > -REACH && lx < LOGO_WIDE + REACH && ly > -REACH && ly < 1.0 + REACH;
    if !close {
        return 0.0;
    }
    let d = (strokes(lx, ly) - HALF - bold / CAP).max(-ly).max(ly - 1.0);
    clamp01(0.5 - d * CAP / soft)
}

/// How bright the cloth is at (x, y) at `t` seconds, for its folds: soft, upright, deeper toward the hem, where nothing holds it,
/// leaning a little one way and the other in three minutes, a longer wave crossing them in five (both a whole number of times
/// an hour, when `Ctx::t` starts again). There's no wind on the Moon: it only settles, so slowly that a picture of it kept a
/// while (mod.rs's plate of the park, eight seconds) is a few shades behind at most. And the seam of the hem along its free side
/// and its bottom.
fn folds(x: f32, y: f32, t: f32) -> f32 {
    let a = (11.0 * x + 1.3 * (2.2 * y + TAU * (t / 180.0).fract()).sin() + 0.5).sin();
    let b = (5.3 * x - 3.1 * y - TAU * (t / 300.0).fract() + 2.0).sin();
    let k = 1.0 - (0.05 + 0.06 * (1.0 - y / HIGH)) * (0.5 + 0.5 * a) - 0.035 * (0.5 + 0.5 * b);
    k - 0.07 * clamp01(1.0 - (x.min(y) - 0.035).abs() / 0.012)
}

/// The cloth: asked for each pixel with where on it that is (`u` across from its free side to the pole, `v` up from its hem), and
/// in `param` what `flag` gave its material.
pub(in super::super) fn worm(c: &Ctx, param: [i32; 2], u: f32, v: f32, _o: V3) -> Rgb {
    let (x, y) = (u * WIDE, v * HIGH);
    let (soft, bold) = (param[0].max(1) as f32 * 1e-4, param[1] as f32 * 1e-4);
    shade(mix(LINEN, INK, ink(x, y, soft, bold)), folds(x, y, c.t))
}

#[cfg(test)]
mod tests {
    use super::super::super::bumps::{Sc, graphics_within, halved};
    use super::super::super::gpu::{drawing_with, renderer_on};
    use pms_draw::solid::Cam;
    use super::*;

    const NIGHT: Rgb = [6, 6, 16];

    /// (x, y) of the cloth in metres, for a point of a letter in cap heights: the letter's left, and the point in it.
    fn at(letter: f32, x: f32, y: f32) -> (f32, f32) {
        (LEFT + (letter + x) * CAP, BASE + y * CAP)
    }

    /// Whether there's ink at a point of a letter, its edges as sharp as can be.
    fn inked(letter: f32, x: f32, y: f32) -> bool {
        let (x, y) = at(letter, x, y);
        ink(x, y, 1e-4, 0.0) > 0.5
    }

    #[test]
    fn it_reads_worm() {
        // W: its stems, its two turns on the baseline and the one in its middle at the cap line; and nothing between a stem and
        // a diagonal up at the top, nor under its middle.
        assert!(inked(0.0, HALF, 0.5) && inked(0.0, M_WIDE - HALF, 0.5), "W's stems");
        assert!(inked(0.0, M_TURN[0], HALF) && inked(0.0, M_WIDE - M_TURN[0], HALF) && inked(0.0, M_MID, TOP), "W's turns");
        assert!(!inked(0.0, 0.36, 0.9) && !inked(0.0, M_WIDE - 0.36, 0.9) && !inked(0.0, M_MID, 0.2), "W's counters");
        // M is W upside down.
        assert!(inked(X_M, HALF, 0.5) && inked(X_M, M_WIDE - HALF, 0.5), "M's stems");
        assert!(inked(X_M, M_TURN[0], TOP) && inked(X_M, M_WIDE - M_TURN[0], TOP) && inked(X_M, M_MID, HALF), "M's turns");
        assert!(!inked(X_M, 0.36, 0.1) && !inked(X_M, M_WIDE - 0.36, 0.1) && !inked(X_M, M_MID, 0.8), "M's counters");
        // O: a ring.
        assert!(inked(X_O, HALF, 0.5) && inked(X_O, O_WIDE - HALF, 0.5) && inked(X_O, O_WIDE / 2.0, HALF) && inked(X_O, O_WIDE / 2.0, TOP), "O's ring");
        assert!(!inked(X_O, O_WIDE / 2.0, 0.5) && !inked(X_O, 0.02, 0.02) && !inked(X_O, O_WIDE - 0.02, 0.98), "O's counter, and its round corners");
        // R: its stem, its bar, its bowl and the bowl's way back, its leg; its counter open, and nothing between stem and leg.
        assert!(inked(X_R, HALF, 0.2) && inked(X_R, 0.4, TOP) && inked(X_R, R_WIDE - HALF, TOP - R_BOWL) && inked(X_R, 0.4, R_LOW) && inked(X_R, 0.7, 0.11), "R's strokes");
        assert!(!inked(X_R, 0.45, TOP - R_BOWL) && !inked(X_R, 0.32, 0.15) && !inked(X_R, R_WIDE - 0.03, 0.3), "R's counter, and round its leg");
        // Nothing between the letters, nor round them; and the letters are cut flat at the baseline and the cap line.
        for (gap, wide) in [(M_WIDE, X_O - M_WIDE), (X_O + O_WIDE, X_R - X_O - O_WIDE), (X_R + R_WIDE, X_M - X_R - R_WIDE)] {
            for i in 0..=20 {
                assert!(!inked(gap, wide / 2.0, i as f32 / 20.0), "between the letters, {gap} across, {i} of 20 up");
            }
        }
        for i in 0..=40 {
            let x = LOGO_WIDE * i as f32 / 40.0;
            assert!(!inked(0.0, x, -0.02) && !inked(0.0, x, 1.02), "under and over the letters, {x} across");
        }
        assert!(inked(0.0, HALF, 0.99) && inked(X_M, HALF, 0.01) && !inked(0.0, -0.02, 0.5) && !inked(0.0, LOGO_WIDE + 0.02, 0.5));
        // It's on the cloth, with room round it, and in the middle of what's seen of the cloth.
        let (right, top) = (LEFT + LOGO_WIDE * CAP, BASE + CAP);
        assert!(LEFT > 0.06 && (WIDE - BEHIND_POLE - right - LEFT).abs() < 1e-4 && BASE > 0.2 && (HIGH - BEHIND_ROD - top - BASE).abs() < 1e-4, "{LEFT} {right} {BASE} {top}");
    }

    /// How wide the stroke is through `p` of a letter (cap heights), measured along `n`.
    fn stroke_across(letter: f32, p: [f32; 2], n: [f32; 2]) -> f32 {
        let l = (n[0] * n[0] + n[1] * n[1]).sqrt();
        let reach = |sign: f32| (0..4000).map(|i| i as f32 * 1e-4).find(|s| !inked(letter, p[0] + sign * s * n[0] / l, p[1] + sign * s * n[1] / l)).unwrap_or(1.0);
        reach(1.0) + reach(-1.0)
    }

    #[test]
    fn its_stroke_is_as_wide_everywhere() {
        let mid = [(M_FROM[0] + M_TO[0]) / 2.0, (M_FROM[1] + M_TO[1]) / 2.0];
        let leg = [(R_LEG[0][0] + 0.78) / 2.0, R_LOW / 2.0];
        let all = [
            ("W's stem", 0.0, [HALF, 0.5], [1.0, 0.0]),
            ("W's diagonal", 0.0, [mid[0], 1.0 - mid[1]], [LEAN[0], -LEAN[1]]),
            ("W's turn", 0.0, [M_TURN[0] - TURN * 0.6, 1.0 - M_TURN[1] - TURN * 0.8], [-0.6, -0.8]),
            ("O's side", X_O, [HALF, 0.5], [1.0, 0.0]),
            ("O's top", X_O, [O_WIDE / 2.0, TOP], [0.0, 1.0]),
            ("O's corner", X_O, [O_WIDE / 2.0 + 0.03 + O_ROUND * 0.6, 0.5 + O_ROUND * 0.8], [0.6, 0.8]),
            ("R's stem", X_R, [HALF, 0.2], [1.0, 0.0]),
            ("R's bar", X_R, [0.4, TOP], [0.0, 1.0]),
            ("R's bowl", X_R, [R_BOWL_X + R_BOWL, TOP - R_BOWL], [1.0, 0.0]),
            ("R's leg", X_R, leg, [R_LOW, 0.78 - R_LEG[0][0]]),
            ("M's stem", X_M, [M_WIDE - HALF, 0.5], [1.0, 0.0]),
            ("M's diagonal", X_M, mid, [LEAN[0], LEAN[1]]),
            ("M's valley", X_M, [M_MID, HALF], [0.0, 1.0]),
        ];
        for (what, letter, p, n) in all {
            let wide = stroke_across(letter, p, n);
            assert!((wide - 2.0 * HALF).abs() < 0.004, "{what}: {wide} of a cap height across, not {}", 2.0 * HALF);
        }
    }

    #[test]
    fn the_cloth_is_one_smooth_piece_and_calm() {
        let c = |t: f32| Ctx { t, ..Ctx::default() };
        let far = |a: Rgb, b: Rgb| (0..3).map(|i| (i32::from(a[i]) - i32::from(b[i])).abs()).max().unwrap_or(0);
        // Across it and up it a millimetre at a time, as the feed has it: never a step, in the white or through the red.
        for i in 0..40 {
            let (v, u) = (0.02 + 0.96 * i as f32 / 39.0, 0.02 + 0.96 * i as f32 / 39.0);
            for k in 1..1500 {
                let (a, b) = ((k - 1) as f32 / 1500.0, k as f32 / 1500.0);
                let across = far(worm(&c(3.0), ON_THE_FEED, a, v, [0.0; 3]), worm(&c(3.0), ON_THE_FEED, b, v, [0.0; 3]));
                assert!(across <= 32, "a step of {across} at {b} across, {v} up");
                let up = far(worm(&c(3.0), ON_THE_FEED, u, a, [0.0; 3]), worm(&c(3.0), ON_THE_FEED, u, b, [0.0; 3]));
                assert!(up <= 32, "a step of {up} at {u} across, {b} up");
            }
        }
        // White away from the logotype, red in it, and its folds never deep.
        let mut shades = (255u8, 0u8);
        for i in 0..200 {
            let u = (i as f32 + 0.5) / 200.0;
            for v in [0.08, 0.2, 0.86, 0.95] {
                let w = worm(&c(11.0), ON_THE_FEED, u, v, [0.0; 3]);
                assert!(w[0].abs_diff(w[1]) < 3 && w[2] >= w[0] && w[0] > 180, "white at {u}, {v}: {w:?}");
                shades = (shades.0.min(w[0]), shades.1.max(w[0]));
            }
        }
        assert!(shades.1 - shades.0 > 8, "folds to see: {shades:?}");
        let (x, y) = at(0.0, HALF, 0.5);
        let red = worm(&c(11.0), ON_THE_FEED, x / WIDE, y / HIGH, [0.0; 3]);
        assert!(red[0] > 180 && red[1] < 60 && red[2] < 50, "{red:?}");
        // Calm: from one picture to the next (an eighth of a second, at a set's slowest), no pixel of it more than a shade
        // different; eight seconds on (as old as mod.rs's plate of the park gets), a few; and no jump when the hour's clock starts
        // again. But it does move: a minute on, it's not the same.
        let (mut most_in_eight, mut most_in_sixty) = (0, 0);
        for i in 0..400 {
            let (u, v) = ((i % 20) as f32 / 19.0, (i / 20) as f32 / 19.0);
            for t in [0.0, 4.9, 13.3, 77.0, 1800.0, 3599.9] {
                let d = far(worm(&c(t), ON_A_SET, u, v, [0.0; 3]), worm(&c(t + 0.125), ON_A_SET, u, v, [0.0; 3]));
                assert!(d <= 1, "{d} in an eighth of a second at {u}, {v}, {t} s");
                most_in_eight = most_in_eight.max(far(worm(&c(t), ON_A_SET, u, v, [0.0; 3]), worm(&c(t + 8.0), ON_A_SET, u, v, [0.0; 3])));
                most_in_sixty = most_in_sixty.max(far(worm(&c(t), ON_A_SET, u, v, [0.0; 3]), worm(&c(t + 60.0), ON_A_SET, u, v, [0.0; 3])));
            }
            assert!(far(worm(&c(3599.999), ON_A_SET, u, v, [0.0; 3]), worm(&c(0.0), ON_A_SET, u, v, [0.0; 3])) <= 1, "as the hour turns");
        }
        assert!(most_in_eight <= 6 && most_in_sixty >= 10, "{most_in_eight} in eight seconds, {most_in_sixty} in sixty");
    }

    /// The camera from his spot, on a picture of `sc`'s size.
    fn camera(sc: &Sc) -> Cam {
        super::super::cam::View::home(0.0).cam(sc)
    }

    /// The flag alone against the night, as the program's camera has it from his spot at `t` seconds: on a set `w` by `h`, or
    /// as the feed draws it (`fine`).
    fn alone(w: usize, h: usize, fine: bool, t: f32) -> Vec<Rgb> {
        let sc = Sc::new(w, h);
        let draw = || {
            let mut fr = sc.frame(|_: usize, _: usize| NIGHT);
            let mut scene = Mesh::new();
            flag(t, &mut scene);
            fr.draw(&scene, &camera(&sc), 0.55, &Ctx { t, ..Ctx::default() });
            halved(&fr, &sc).px
        };
        if fine { super::super::super::fine::drawing(Some((85, 48)), || graphics_within(80, draw)) } else { draw() }
    }

    /// Where (x, y) of the cloth, in metres, is in a picture of `sc`'s size.
    fn seen_at(sc: &Sc, x: f32, y: f32) -> (f32, f32) {
        let p = camera(sc).screen([POLE_AT[0] - WIDE + x, ROD - HIGH + y, POLE_AT[2]]);
        (p[0] / 2.0, p[1] / 2.0)
    }

    /// The cloth's box in a picture of `sc`'s size, its left, top, right and bottom: `margin` pixels more each way than holds all
    /// of it; or, below 0, as much less each way than is all cloth (its far side is a little smaller in the picture than its near).
    fn cloth_box(sc: &Sc, margin: f32) -> (usize, usize, usize, usize) {
        let [(ax, ay), (bx, by), (cx, cy), (dx, dy)] = [(0.0, 0.0), (WIDE, 0.0), (WIDE, HIGH), (0.0, HIGH)].map(|(x, y)| seen_at(sc, x, y));
        let (x0, y0, x1, y1) = if margin >= 0.0 { (ax.min(dx), cy.min(dy), bx.max(cx), ay.max(by)) } else { (ax.max(dx), cy.max(dy), bx.min(cx), ay.min(by)) };
        let hold = |v: f32, most: usize| (v.max(0.0) as usize).min(most);
        (hold((x0 - margin).floor(), sc.w), hold((y0 - margin).floor(), sc.h), hold((x1 + margin).ceil(), sc.w), hold((y1 + margin).ceil(), sc.h))
    }

    #[test]
    fn the_flag_in_the_picture_is_a_white_cloth_with_the_logotype_in_red() {
        let (w, h) = (640, 480);
        let sc = Sc::new(w, h);
        let px = alone(w, h, true, 2.0);
        let see = |x: f32, y: f32| {
            let (sx, sy) = seen_at(&sc, x, y);
            px[sy as usize * w + sx as usize]
        };
        let red = |c: Rgb| c[0] > 170 && c[1] < 80 && c[2] < 70;
        let white = |c: Rgb| c[0] > 190 && c[0].abs_diff(c[1]) < 4 && c[2] >= c[0];
        // A stroke of each letter in red; the white inside each letter, and the cloth round the logotype.
        for (what, (x, y)) in [("W", at(0.0, HALF, 0.5)), ("O", at(X_O, HALF, 0.5)), ("R", at(X_R, HALF, 0.3)), ("M", at(X_M, M_WIDE - HALF, 0.5))] {
            assert!(red(see(x, y)), "{what}'s stroke: {:?}", see(x, y));
        }
        for (what, (x, y)) in [("W's counter", at(0.0, M_MID, 0.22)), ("O's counter", at(X_O, O_WIDE / 2.0, 0.5)), ("under R's bowl", at(X_R, 0.34, 0.12)), ("M's counter", at(X_M, M_MID, 0.78))] {
            assert!(white(see(x, y)), "{what}: {:?}", see(x, y));
        }
        for (x, y) in [(LEFT / 2.0, HIGH / 2.0), (WIDE / 2.0, BASE / 2.0), (WIDE / 2.0, BASE + CAP + BASE / 2.0), (WIDE - BEHIND_POLE - LEFT / 2.0, HIGH / 2.0), (0.02, 0.02), (0.02, HIGH - 0.06)] {
            assert!(white(see(x, y)), "the cloth at {x}, {y}: {:?}", see(x, y));
        }
        // The cloth is all there, from its free side to the pole and from its hem to the rod: the night nowhere in it, and all
        // round it.
        let (x0, y0, x1, y1) = cloth_box(&sc, -2.0);
        assert!(x1 - x0 > 100 && y1 - y0 > 60, "the cloth's {} by {} in the feed's picture", x1 - x0, y1 - y0);
        assert!((y0..y1).all(|y| (x0..x1).all(|x| px[y * w + x] != NIGHT)), "a hole in the cloth");
        let (x0, y0, x1, y1) = cloth_box(&sc, 3.0);
        assert!(px[y1 * w + (x0 + x1) / 2] == NIGHT && px[(y0 + y1) / 2 * w + x0] == NIGHT, "the night under it and beside it");
        // On the smallest set, there's red on the white all the same.
        let small = Sc::new(64, 48);
        let px = alone(64, 48, false, 2.0);
        let (x0, y0, x1, y1) = cloth_box(&small, 0.0);
        let reddish = (y0..y1).flat_map(|y| (x0..x1).map(move |x| (x, y))).filter(|(x, y)| { let c = px[y * 64 + x]; c[0] > 150 && c[0] > c[1].saturating_add(40) }).count();
        assert!(reddish >= 12, "{reddish} pixels of red on the smallest set's cloth ({} by {})", x1 - x0, y1 - y0);
    }

    /// How two pictures differ over a box of them: the most any pixel's channel does, the part of the pixels off by more than
    /// `much`, and the mean of each pixel's worst channel.
    fn compare(a: &[Rgb], b: &[Rgb], w: usize, (x0, y0, x1, y1): (usize, usize, usize, usize), much: i32) -> (i32, f64, f64) {
        let (mut most, mut over, mut sum, mut n) = (0, 0usize, 0i64, 0usize);
        for y in y0..y1 {
            for x in x0..x1 {
                let (p, q) = (a[y * w + x], b[y * w + x]);
                let d = (0..3).map(|i| (i32::from(p[i]) - i32::from(q[i])).abs()).max().unwrap_or(0);
                most = most.max(d);
                over += usize::from(d > much);
                sum += i64::from(d);
                n += 1;
            }
        }
        (most, over as f64 / n.max(1) as f64, sum as f64 / n.max(1) as f64)
    }

    /// The flag by the graphics card (WARP, made for the test, so it runs where there's none) as by solid: on the feed's
    /// picture, as the feed draws it, and on smaller ones with its cloth as a set's is told; the cloth itself to a few shades
    /// (its edge, where the two fill a pixel here and there differently, aside), and the whole picture within the tolerance
    /// PTV's other pictures are held to. And the graphics card drew every one: the cloth's texture has its twin.
    #[test]
    fn the_graphics_card_draws_the_flag_as_solid_does() {
        let Ok(warp) = pms_draw::straight::warp() else { return };
        let mut gpu = Some(Box::new(renderer_on(warp)));
        assert!(gpu.as_ref().is_some_and(|g| g.is_ready()), "the shaders compiled");
        let mut drawn = 0;
        for (w, h, fine) in [(640usize, 480usize, true), (320, 240, false), (128, 96, false)] {
            let sc = Sc::new(w, h);
            for t in [0.0f32, 7.3, 1234.5] {
                let cpu = alone(w, h, fine, t);
                let on = drawing_with(&mut gpu, || alone(w, h, fine, t));
                drawn += 1;
                let (most, over, mean) = compare(&cpu, &on, w, (0, 0, w, h), 60);
                let (in_most, in_over, in_mean) = compare(&cpu, &on, w, cloth_box(&sc, -2.0), 3);
                let whose = if fine { ", as the feed has it," } else { "" };
                println!("{w}x{h}{whose} at {t} s: the picture at worst {most} off, {:.3}% of it by more than 60, {mean:.4} on average;", over * 100.0);
                println!("    inside the cloth at worst {in_most} off, {:.3}% of it by more than 3, {in_mean:.4} on average", in_over * 100.0);
                assert!(over < 0.005 && mean < 1.0, "{w}x{h} at {t}: {:.2}% of the picture off by more than 60, {mean:.2} on average", over * 100.0);
                assert!(in_most <= 4 && in_over < 0.002 && in_mean < 0.25, "{w}x{h} at {t}: inside the cloth at worst {in_most} off, {:.2}% by more than 3, {in_mean:.3} on average", in_over * 100.0);
            }
        }
        assert_eq!(gpu.as_ref().map(|g| g.counts()), Some((drawn, 0)), "each drawn by the graphics card, none by solid");
    }

    /// What the cloth's texture costs a picture: the flag alone from his spot, on a set of each size and on the feed's picture by
    /// solid, in this thread's cycles, with its cloth as it is and with a plain one in its place (the difference is the
    /// texture's), over 300 pictures each (20 of the feed's).
    /// `CARGO_TARGET_DIR=target/bench-scratch cargo test --release -p pms --lib skate::flag -- --ignored flag_costs --nocapture`.
    #[test]
    #[ignore = "measures"]
    fn flag_costs() {
        use super::super::super::gpu::cycles;
        for (w, h) in [(64usize, 48usize), (85, 48), (128, 96), (640, 480)] {
            let sc = Sc::new(w, h);
            let cam = camera(&sc);
            let mut scene = Mesh::new();
            flag(0.0, &mut scene);
            let plain: Mesh = scene.iter().map(|f| Face { mat: if f.mat.tex.is_some() { color(LINEN).unlit() } else { f.mat }, ..*f }).collect();
            let n = if w > 200 { 20 } else { 300 };
            let cost = |faces: &Mesh| {
                let mut fr = sc.frame(|_: usize, _: usize| NIGHT);
                let began = cycles();
                for i in 0..n {
                    fr.draw(faces, &cam, 0.55, &Ctx { t: i as f32 * 0.08, ..Ctx::default() });
                    // How far everything is, forgotten: or the next time nothing would be nearer than what's there, and nothing drawn.
                    fr.z.fill(f32::MAX);
                }
                (cycles() - began) as f64 / n as f64
            };
            let (_, with, without) = (cost(&scene), cost(&scene), cost(&plain));
            let (x0, y0, x1, y1) = cloth_box(&sc, 0.0);
            println!("{w}x{h}: the cloth is {} by {}; the flag {:.3} M cycles a picture, {:.3} M with a plain cloth: the texture's {:.3} M", x1 - x0, y1 - y0, with / 1e6, without / 1e6, (with - without) / 1e6);
        }
    }

    // --- For looking at -------------------------------------------------------------------------------------------------------

    fn write_png(path: &std::path::Path, w: usize, h: usize, px: &[Rgb]) {
        let file = std::fs::File::create(path).unwrap();
        let mut e = png::Encoder::new(file, w as u32, h as u32);
        e.set_color(png::ColorType::Rgb);
        e.write_header().unwrap().write_image_data(&px.iter().flatten().copied().collect::<Vec<u8>>()).unwrap();
    }

    /// A box of `px` (`w` across), made `k` times as big with hard pixels: it, and its size.
    fn cut(px: &[Rgb], w: usize, (x0, y0, x1, y1): (usize, usize, usize, usize), k: usize) -> (Vec<Rgb>, usize, usize) {
        let mut out = Vec::with_capacity((x1 - x0) * (y1 - y0) * k * k);
        for y in 0..(y1 - y0) * k {
            for x in 0..(x1 - x0) * k {
                out.push(px[(y0 + y / k) * w + x0 + x / k]);
            }
        }
        (out, (x1 - x0) * k, (y1 - y0) * k)
    }

    /// Pictures one under another, a gap between.
    fn stacked(all: &[(Vec<Rgb>, usize, usize)]) -> (Vec<Rgb>, usize, usize) {
        let gap = 6;
        let (w, h) = (all.iter().map(|p| p.1).max().unwrap_or(1), all.iter().map(|p| p.2 + gap).sum::<usize>() - gap);
        let mut out = vec![[24u8; 3]; w * h];
        let mut top = 0;
        for (px, pw, ph) in all {
            for y in 0..*ph {
                out[(top + y) * w..(top + y) * w + pw].copy_from_slice(&px[y * pw..(y + 1) * pw]);
            }
            top += ph + gap;
        }
        (out, w, h)
    }

    /// The skater's picture at `ms`, `w` by `h`: a set's, or the feed's (`fine`), before the signal.
    fn program(ms: i64, w: usize, h: usize, fine: bool) -> Vec<Rgb> {
        let sc = Sc::new(w, h);
        let draw = || super::super::draw(&sc, &super::super::tests::playing(ms)).px;
        if fine { super::super::super::fine::drawing(Some((85, 48)), || graphics_within(80, draw)) } else { draw() }
    }

    /// The flag to look at, as PNGs into the folder `PMS_SKATE_OUT` names, from the program's own picture at `PMS_SKATE_MS` (a
    /// moment at his spot, unless it says): `skate-flag-feed.png`, the flag cut from the pop-out's picture as the graphics
    /// card draws it (WARP), at its size and twice as big; `-feed-solid.png`, the same by solid; `-set64.png`, `-set96.png` and
    /// `-set128.png`, a set's whole picture at 100%, 150% and 200% and the flag cut from it, with hard pixels; `-ripple.png`, the
    /// cloth alone half a minute apart; and `-big.png`, the logotype as a picture three times the feed's would have it.
    /// `PMS_SKATE_OUT=... cargo test -p pms --lib skate::flag -- --ignored flag_previews --nocapture`.
    #[test]
    #[ignore = "writes pictures somewhere to look at"]
    fn flag_previews() {
        let Some(out) = std::env::var_os("PMS_SKATE_OUT").map(std::path::PathBuf::from) else { return };
        let ms: i64 = std::env::var("PMS_SKATE_MS").ok().and_then(|s| s.parse().ok()).unwrap_or(8_000);
        let save = |name: &str, (px, w, h): (Vec<Rgb>, usize, usize)| {
            assert!(w <= 500, "{name}: {w} wide");
            write_png(&out.join(format!("skate-flag-{name}.png")), w, h, &px);
            println!("skate-flag-{name}.png: {w} by {h}");
        };
        // The feed's.
        let (w, h) = (640, 480);
        let sc = Sc::new(w, h);
        let round = cloth_box(&sc, 14.0);
        let boxes = [cloth_box(&sc, 0.0), cloth_box(&Sc::new(64, 48), 0.0), cloth_box(&Sc::new(128, 96), 0.0)];
        println!("the cloth's box (left, top, right, bottom) on the feed, on a set 64 by 48, and on one 128 by 96: {boxes:?}");
        let solid = program(ms, w, h, true);
        save("feed-solid", stacked(&[cut(&solid, w, round, 1), cut(&solid, w, round, 2)]));
        if let Ok(warp) = pms_draw::straight::warp() {
            let mut gpu = Some(Box::new(renderer_on(warp)));
            let on = drawing_with(&mut gpu, || program(ms, w, h, true));
            let counts = gpu.as_ref().map(|g| g.counts());
            println!("the program's picture on the feed: the graphics card drew {counts:?} (drawn, left to solid)");
            let (near, inside) = (compare(&solid, &on, w, round, 3), compare(&solid, &on, w, cloth_box(&sc, -2.0), 3));
            println!("    against solid's (at worst, the part off by more than 3, on average): round the flag {near:?}, inside its cloth {inside:?}");
            save("feed", stacked(&[cut(&on, w, round, 1), cut(&on, w, round, 2)]));
        }
        // The sets'.
        for (w, h, whole, close) in [(64usize, 48usize, 6usize, 16usize), (96, 72, 4, 11), (128, 96, 3, 8)] {
            let sc = Sc::new(w, h);
            let px = program(ms, w, h, false);
            let margin = w as f32 / 32.0;
            save(&format!("set{w}"), stacked(&[cut(&px, w, (0, 0, w, h), whole), cut(&px, w, cloth_box(&sc, margin), close)]));
        }
        // The cloth alone, half a minute apart.
        let frames: Vec<_> = (0..4).map(|i| cut(&alone(w, h, true, i as f32 * 30.0), w, round, 1)).collect();
        save("ripple", stacked(&frames));
        // The logotype, big: a picture three times the feed's, cut to the letters.
        let (bw, bh) = (1920, 1440);
        let big = Sc::new(bw, bh);
        let ((x0, y1), (x1, y0)) = (seen_at(&big, LEFT - 0.03, BASE - 0.03), seen_at(&big, LEFT + LOGO_WIDE * CAP + 0.03, BASE + CAP + 0.03));
        let cam = camera(&big);
        let mut scene = Mesh::new();
        flag(0.0, &mut scene);
        let cloth: Mesh = scene.into_iter().filter(|f| f.mat.tex.is_some()).map(|f| Face { mat: f.mat.with([20, 0]), ..f }).collect();
        let mut fr = big.frame(|_: usize, _: usize| NIGHT);
        fr.draw(&cloth, &cam, 0.55, &Ctx::default());
        save("big", cut(&halved(&fr, &big).px, bw, (x0 as usize, y0 as usize, x1 as usize, y1 as usize), 1));
    }
}
