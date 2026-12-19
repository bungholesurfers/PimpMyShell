//! The arithmetic of three numbers in a row: across (x), up (y) and along (z), in meters.

pub type V3 = [f32; 3];

pub const UP: V3 = [0.0, 1.0, 0.0];

pub fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub fn mul(a: V3, k: f32) -> V3 {
    [a[0] * k, a[1] * k, a[2] * k]
}

/// `a`, and `k` of `b` on it.
pub fn on(a: V3, b: V3, k: f32) -> V3 {
    [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k]
}

pub fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

pub fn len(a: V3) -> f32 {
    dot(a, a).sqrt()
}

/// `a`, one long; straight up, if there's nothing of it.
pub fn norm(a: V3) -> V3 {
    norm_or(a, UP)
}

pub fn norm_or(a: V3, or: V3) -> V3 {
    let l = len(a);
    if l > 1e-6 { mul(a, 1.0 / l) } else { or }
}

pub fn lerp(a: V3, b: V3, t: f32) -> V3 {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

/// What of `a` lies flat on a surface facing `n`.
pub fn flat(a: V3, n: V3) -> V3 {
    on(a, n, -dot(a, n))
}

/// `a` turned `by` radians about `axis` (one long), the way a right hand's fingers curl round it.
pub fn turn(a: V3, axis: V3, by: f32) -> V3 {
    let (s, c) = by.sin_cos();
    let k = dot(axis, a) * (1.0 - c);
    let x = cross(axis, a);
    std::array::from_fn(|i| a[i] * c + x[i] * s + axis[i] * k)
}

/// An angle as the nearest it can be to nought.
pub fn near(a: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (a + PI).rem_euclid(TAU) - PI
}

/// How much of the way to go in `dt` toward something, to have gone most of it (63%) in `tau`.
pub fn ease(dt: f32, tau: f32) -> f32 {
    1.0 - (-dt / tau).exp()
}

/// `v` turned as `from` is to point along `to`, the shortest way round (both one long): what's along a surface facing one is along a
/// surface facing the other.
pub fn carried(v: V3, from: V3, to: V3) -> V3 {
    let (c, axis) = (dot(from, to), cross(from, to));
    if c < -0.999 {
        return v;
    }
    add(add(mul(v, c), cross(axis, v)), mul(axis, dot(axis, v) / (1.0 + c)))
}
