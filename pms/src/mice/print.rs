//! A shirt with a picture on it, front and back (`Prop::Printed`): black cloth, and what's printed on it from the place's third sheet
//! (`Takes::Shows`), which has every shirt's two pictures at three sizes, for a shirt that's near, further off, and in the back row. Who
//! paints the sheet is who dresses them (ph1/merch.rs).

use std::f32::consts::TAU;

use pms_draw::solid::{Rgb, V3, color};

use super::cast::{Build, Level, Xf};

/// Which sheet the pictures are on.
pub(crate) const SHEET: u8 = 2;
/// How big each picture is on it, for a shirt that's near and on down; how many shirts there are; and how big that makes the sheet: the
/// shirts side by side, their fronts and then their backs, the smaller sizes in a column beside the biggest.
pub(crate) const SIZES: [(usize, usize); 3] = [(192, 128), (72, 48), (24, 16)];
pub(crate) const SHIRTS: usize = 2;
pub(crate) const WIDE: usize = SHIRTS * 2 * (SIZES[0].0 + SIZES[1].0);
pub(crate) const TALL: usize = SIZES[0].1;

pub(crate) const CLOTH: Rgb = [30, 27, 36];

/// Where shirt `n`'s picture is on the sheet, its `back`'s or its front's, at size `size`: its first texel across and down, and how many each
/// way.
pub(crate) fn place(n: usize, back: bool, size: usize) -> [usize; 4] {
    let x = (n % SHIRTS * 2 + usize::from(back)) * (SIZES[0].0 + SIZES[1].0);
    let (w, h) = SIZES[size.min(2)];
    match size {
        0 => [x, 0, w, h],
        1 => [x + SIZES[0].0, 0, w, h],
        _ => [x + SIZES[0].0, SIZES[1].1, w, h],
    }
}

/// How far round to each side the picture goes: that's as wide as it is from in front.
const ROUND: f32 = TAU / 6.0;

/// Shirt `n` on `torso`, in rings of (how high, how far across from its middle) from its hem up: the picture goes over them between `foot` and
/// `head`, which are two of them.
pub(super) fn shirt(b: &mut Build, torso: &Xf, n: u8, level: Level, rings: &[(f32, f32)], (foot, head): (f32, f32)) {
    let round = match level {
        Level::Face => 24,
        Level::Hero | Level::Mid => 12,
        _ => 6,
    };
    let size = match level {
        Level::Face | Level::Hero => 0,
        Level::Mid => 1,
        _ => 2,
    };
    let ring = |(y, r): (f32, f32)| (0..round).map(|i| {
        let (s, k) = (TAU * i as f32 / round as f32).sin_cos();
        torso.p([r * s, y, -r * k * 0.90])
    }).collect::<Vec<V3>>();
    let inside = torso.p([0.0, 0.45, 0.0]);
    let edge = ROUND.sin();
    for two in rings.windows(2) {
        let (lo, hi) = (ring(two[0]), ring(two[1]));
        let up = |y: f32| (y - foot) / (head - foot);
        let (under, over) = (up(two[0].0), up(two[1].0));
        for i in 0..round {
            let j = (i + 1) % round;
            // How far round from the front, and from the back.
            let mid = TAU * (i as f32 + 0.5) / round as f32;
            let back = mid.cos() < 0.0;
            // Across the picture, left to right, for whoever's looking at it: x runs to their right in front, and to their left behind.
            let across = |i: usize| { let x = (TAU * i as f32 / round as f32).sin() / edge; 0.5 + 0.5 * if back { -x } else { x } };
            let ((l, from), (r, to)) = if across(i) < across(j) { ((i, across(i)), (j, across(j))) } else { ((j, across(j)), (i, across(i))) };
            if under < -0.01 || over > 1.01 || from < -0.01 || to > 1.01 || to - from < 0.01 {
                b.face([lo[i], lo[j], hi[j], hi[i]], inside, b.round(CLOTH, round, 5));
                continue;
            }
            let [x, y, w, h] = place(usize::from(n), back, size);
            let cut = |k: f32, n: usize| ((k * n as f32).round() as usize).min(n);
            let (x0, x1, y0, y1) = (cut(from, w), cut(to, w), cut(1.0 - over, h), cut(1.0 - under, h));
            let rect = [x + x0, y + y0, (x1 - x0).max(1), (y1 - y0).max(1)].map(|v| v as u16);
            b.face([lo[l], lo[r], hi[r], hi[l]], inside, color(CLOTH).shows(SHEET, rect, false));
        }
    }
}

#[cfg(test)]
mod tests {
    use pms_draw::solid::{Takes, param_rect};

    use super::super::cast::built;
    use super::super::{Detail, Mouse, Prop, rest};
    use super::*;

    /// What's written on it can be read: from in front of whoever has it on, and from behind them. Neither's in a mirror.
    #[test]
    fn a_shirt_reads_from_left_to_right() {
        for level in [Level::Face, Level::Hero, Level::Mid, Level::Low] {
            // Facing us, who are at -z and have +x to our right.
            let mouse = Mouse { pose: rest([0.0; 3], 0.0), fur: [150; 3], detail: Detail::Face, props: vec![Prop::Printed(1)] };
            let mut seen = [0; 2];
            for f in built(&mouse, level, true) {
                let Takes::Shows { sheet: SHEET, .. } = f.mat.takes else { continue };
                let [x, y, w, _] = param_rect(f.mat.param);
                let middle: V3 = std::array::from_fn(|i| f.pts.iter().map(|p| p[i]).sum::<f32>() / 4.0);
                let back = middle[2] > 0.0;
                seen[usize::from(back)] += 1;
                let place = (0..3).map(|s| place(1, back, s)).find(|[px, py, pw, ph]| (*px..px + pw).contains(&x) && (*py..py + ph).contains(&y));
                let [px, _, pw, _] = place.unwrap_or_else(|| panic!("{level:?}: {x}, {y} is on none of its pictures"));
                let across = (x as f32 + w as f32 / 2.0 - px as f32) / pw as f32 - 0.5;
                let ours = if back { -middle[0] } else { middle[0] };
                assert!(across.abs() < 0.02 || across.signum() == ours.signum(), "{level:?}, back {back}: {across:.2} of the way across is at {ours:.2}");
            }
            assert!(seen.iter().all(|n| *n > 0), "{level:?}: {seen:?} faces in front and behind");
        }
    }
}
