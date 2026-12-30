//! How things get from one place to another: nothing that's looked at goes there at one speed. Every curve takes how far along it is, 0 to 1,
//! and is still at both ends of that.

use std::f32::consts::{PI, TAU};

/// How far `t` is into what begins at `from` and takes `long`: 0 before it, 1 after.
pub(crate) fn span(t: f32, from: f32, long: f32) -> f32 {
    ((t - from) / long.max(1e-6)).clamp(0.0, 1.0)
}

/// Frames, as they were counted: thirtieths of a second.
pub(crate) const fn frames(n: f32) -> f32 {
    n / 30.0
}

pub(crate) fn lerp(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}

/// Slow, quick, slow.
pub(crate) fn smooth(k: f32) -> f32 {
    let k = k.clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

/// There at once, and then settling.
pub(crate) fn out(k: f32) -> f32 {
    1.0 - (1.0 - k.clamp(0.0, 1.0)).powi(3)
}

/// The same, as if thrown.
pub(crate) fn thrown(k: f32) -> f32 {
    let k = k.clamp(0.0, 1.0);
    if k >= 1.0 { 1.0 } else { (1.0 - (2.0f32).powf(-10.0 * k)) / (1.0 - 1.0 / 1024.0) }
}

/// Slow to go, and gone.
pub(crate) fn off(k: f32) -> f32 {
    k.clamp(0.0, 1.0).powi(3)
}

/// Past it, and back: `by` 1.7 is a tenth too far.
pub(crate) fn past(k: f32, by: f32) -> f32 {
    let k = k.clamp(0.0, 1.0) - 1.0;
    1.0 + k * k * ((by + 1.0) * k + by)
}

/// A spring let go at `t` seconds since: from 0 to 1, swinging `times` a second and settling at `stiff` (6 is loose, 14 is tight).
pub(crate) fn sprung(t: f32, times: f32, stiff: f32) -> f32 {
    if t <= 0.0 { 0.0 } else { 1.0 - (-t * stiff).exp() * (t * times * TAU).cos() }
}

/// What's left of a knock `t` seconds ago: 1 as it lands, swinging away to nothing.
pub(crate) fn rung(t: f32, times: f32, stiff: f32) -> f32 {
    if t < 0.0 { 0.0 } else { (-t * stiff).exp() * (t * times * TAU).cos() }
}

/// Up and down again: 0, 1 halfway, 0.
pub(crate) fn hop(k: f32) -> f32 {
    (k.clamp(0.0, 1.0) * PI).sin()
}

/// On and off again: up over `on` seconds, there until `long`, and off over the last `off`.
pub(crate) fn held(t: f32, long: f32, on: f32, off: f32) -> f32 {
    span(t, 0.0, on).min(1.0 - span(t, long - off, off))
}

/// Never still, never the same, and never far: -1 to 1, about `times` a second, each `who` its own way.
pub(crate) fn wiggle(who: u32, t: f32, times: f32) -> f32 {
    let at = t * times;
    let i = at.floor();
    let k = smooth(at - i);
    let n = |i: f32| chance(who, i as i32 as u32) * 2.0 - 1.0;
    lerp(n(i), n(i + 1.0), k)
}

/// The same number every time for the same two, 0 to 1.
pub(crate) fn chance(who: u32, what: u32) -> f32 {
    let mut n = who.wrapping_mul(0x9e37_79b1) ^ what.wrapping_mul(0x85eb_ca6b) ^ 0x2545_f491;
    n = (n ^ (n >> 15)).wrapping_mul(0x2c1b_3c6d);
    n = (n ^ (n >> 12)).wrapping_mul(0x297a_2d39);
    n ^= n >> 15;
    (n >> 8) as f32 / (1 << 24) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_curve_starts_and_ends_where_it_should() {
        for (name, f) in [("smooth", smooth as fn(f32) -> f32), ("out", out), ("thrown", thrown), ("off", off), ("past", |k| past(k, 1.7))] {
            assert!(f(0.0).abs() < 1e-4, "{name} starts at {}", f(0.0));
            assert!((f(1.0) - 1.0).abs() < 1e-4, "{name} ends at {}", f(1.0));
        }
        assert!(past(0.6, 1.7) > 1.0, "it goes past");
        assert!((sprung(3.0, 2.0, 8.0) - 1.0).abs() < 1e-3, "it settles");
        assert!((0..500).all(|i| (0.0..1.0).contains(&chance(i, i * 7))));
    }
}
