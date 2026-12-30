//! H$N's wheel: a chrome one with spinners, lying down for what's sold to stand on, or rolling across the picture between one thing and the
//! next. Its blades go on spinning when it stops, which is what they're for.
//!
//! It's drawn flat, in its own plane, a unit from its middle to its rim's edge, and put wherever by whatever puts it there (`Place`).

use std::f32::consts::TAU;

use super::bling::{INK, chrome};
use crate::feed::motion::ink::{Path, Place};
use crate::feed::motion::{Paint, Stage as Room, faint, lit};
use crate::feed::pic::{Rgb, mix};
use crate::feed::shape::{Map, P};

pub(super) const BLADES: usize = 5;
/// How far out its tire goes.
pub(super) const TIRE: f32 = 1.24;

/// Where the light it's in comes from, round it.
const LAMP: f32 = -2.2;

/// A circle about its middle, and a ring `wide` across: cut fine enough for the wheel to fill the picture.
fn disc(r: f32) -> Path {
    Path::sided((0.0, 0.0), r, 96, 0.0)
}

pub(super) fn hoop(r: f32, wide: f32) -> Path {
    let mut inner = disc(r - wide / 2.0);
    inner.runs.iter_mut().for_each(|run| run.reverse());
    disc(r + wide / 2.0).and(inner)
}

/// A blade, along the wheel's own right: its two halves, each side of its ridge, and the whole of it.
fn blade() -> [Path; 3] {
    let edge: Vec<P> = {
        let (a, b, c, d) = ((0.13, -0.085), (0.36, -0.035), (0.60, -0.10), (0.775, -0.355));
        (0..=10).map(|i| i as f32 / 10.0).map(|t| (t, 1.0 - t)).map(|(t, u)| {
            let of = |a: f32, b: f32, c: f32, d: f32| u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d;
            (of(a.0, b.0, c.0, d.0), of(a.1, b.1, c.1, d.1))
        }).collect()
    };
    // Its end follows the rim, dished a little.
    let end: Vec<P> = (1..=6).map(|i| i as f32 / 6.0).map(|k| (-0.43 * (1.0 - k), 0.852 - 0.03 * k)).map(|(a, r)| (a.cos() * r, a.sin() * r)).collect();
    let half: Vec<P> = std::iter::once((0.13, 0.0)).chain(edge).chain(end).collect();
    let flip = |run: &[P]| -> Vec<P> { run.iter().rev().map(|p| (p.0, -p.1)).collect() };
    let whole: Vec<P> = half.iter().copied().skip(1).chain(flip(&half).into_iter().skip(1).take(half.len() - 2)).collect();
    [Path::of(half.clone()), Path::of(flip(&half)), Path::of(whole)]
}

pub(super) struct Wheel {
    blade: [Path; 3],
    rivets: Path,
}

/// What a piece of it that's facing `way` round shows, at `r` out from its middle.
fn seen(way: f32, r: f32) -> Rgb {
    chrome(0.62 + 0.46 * (way - LAMP).cos() + (r - 0.5) * 0.55)
}

impl Wheel {
    pub fn new() -> Wheel {
        let rivets = [-0.27f32, -0.135, 0.0, 0.135, 0.27].into_iter().fold(Path::default(), |all, a| all.and(Path::sided((a.cos() * 0.765, a.sin() * 0.765), 0.016, 8, 0.0)));
        Wheel { blade: blade(), rivets }
    }

    /// Everything of it that doesn't spin: its tire, its rim, and the dark behind its blades with the wheel's own spokes in it.
    pub fn still(&self, s: &mut Room, m: &impl Place, turn: f32) {
        let small = s.small();
        // Rubber, with a line of gold round it.
        s.fill(&disc(TIRE), m, [15, 14, 18]);
        if !small {
            s.fill(&hoop(1.185, 0.05), m, [33, 32, 39]);
            s.fill(&hoop(1.105, 0.026), m, [226, 170, 62]);
            s.fill(&hoop(1.035, 0.03), m, [6, 6, 9]);
        }
        // Its rim: a lip that shows the room from end to end, a step down that shows it the other way about, and another.
        const LIP: [(f32, Rgb); 13] = [
            (0.0, [30, 34, 46]),
            (0.07, [236, 242, 250]),
            (0.15, [120, 132, 156]),
            (0.20, [18, 20, 30]),
            (0.27, [70, 82, 108]),
            (0.36, [255, 255, 255]),
            (0.46, [206, 216, 230]),
            (0.52, [40, 44, 60]),
            (0.60, [12, 14, 22]),
            (0.68, [150, 162, 186]),
            (0.76, [255, 255, 255]),
            (0.88, [84, 94, 118]),
            (1.0, [22, 24, 36]),
        ];
        for (r, wide, back, dim) in [(0.955, 0.09, false, 0.0), (0.885, 0.05, true, -0.35)] {
            let (l, right) = (m.at((-r, -r * 0.5)), m.at((r, r * 0.5)));
            let stops = LIP.map(|(k, c)| (k, lit(c, dim)));
            s.fill(&hoop(r, wide), m, if back { Paint::Along(right, l, &stops) } else { Paint::Along(l, right, &stops) });
        }
        // The dark behind.
        s.fill(&disc(0.862), m, [11, 11, 16]);
        if small {
            return;
        }
        s.fill(&hoop(0.835, 0.03), m, [40, 42, 56]);
        for i in 0..BLADES {
            let a = turn + (i as f32 + 0.5) / BLADES as f32 * TAU;
            for side in [-1.0f32, 1.0] {
                let far = a + side * 0.17;
                let line = [(a.cos() * 0.12, a.sin() * 0.12), (far.cos() * 0.86, far.sin() * 0.86)];
                s.fill(&Path::ribbon(&line, |k| 0.10 - 0.035 * k), m, mix([24, 26, 36], [120, 132, 154], (a + side).cos() * 0.5 + 0.5));
            }
        }
    }

    /// The spinners: `m(a)` puts the wheel's plane where it is with them turned `a`, and `spin(t)` says how far they're turned at `t`. `edged`:
    /// with a dark line round each.
    pub fn spinning<M: Place>(&self, s: &mut Room, m: impl Fn(f32) -> M, t: f32, spin: impl Fn(f32) -> f32, edged: bool) {
        let small = s.small();
        for i in 0..BLADES {
            let one = i as f32 / BLADES as f32 * TAU;
            let at = |t: f32| m(spin(t) + one);
            let here = at(t);
            let way = (spin(t) + one).rem_euclid(TAU);
            let (from, to) = (here.at((0.13, 0.0)), here.at((0.86, 0.0)));
            if edged && !small {
                // A little past it all round.
                s.moving(&self.blade[2].moved(&Map([1.02, 0.0, 0.0, 0.0, 1.10, 0.0])), t, at, INK);
            }
            for (half, side) in [(0, -1.0f32), (1, 1.0)] {
                let stops: [(f32, Rgb); 7] = std::array::from_fn(|j| {
                    let k = j as f32 / 6.0;
                    (k, seen(way + side * 1.15, 0.13 + 0.73 * k))
                });
                s.moving(&self.blade[half], t, at, Paint::Along(from, to, &stops));
            }
            if !small {
                s.moving(&Path::ribbon(&[(0.14, 0.0), (0.82, 0.0)], |k| 0.012 + 0.012 * k), t, at, faint([255, 255, 255], 0.75));
                s.moving(&self.rivets, t, at, [24, 26, 36]);
            }
        }
        // The cap they turn on.
        let m = m(0.0);
        let (c, side) = (m.at((0.0, 0.0)), m.at((0.17, 0.0)));
        let r = (side.0 - c.0).hypot(side.1 - c.1).max(1.0);
        s.fill(&disc(0.185), &m, INK);
        s.fill(&disc(0.17), &m, Paint::Round((c.0 - r * 0.3, c.1 - r * 0.25), r * 1.4, &[(0.0, [255, 255, 255]), (0.25, [226, 234, 246]), (0.42, [70, 80, 104]), (0.55, [214, 224, 238]), (0.8, [44, 50, 68]), (1.0, [150, 162, 184])]));
    }
}
