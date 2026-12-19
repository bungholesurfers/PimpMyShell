//! Off his board, on foot: where he can walk, the way round to somewhere, and how somebody walks it.
//!
//! - **Where he can walk** (`Ground`): the ground in squares, and which of them somebody can stand in: not in a wall, nor on a ramp's
//!   curve, nor so near anything that a shoulder's in it. Up the stairs and the banks, he can.
//! - **The way** there is found over the squares, the cheapest first (A*), and pulled straight: from corner to corner, as a person cuts them.
//! - **Walking it** (`Walk`): he looks a little ahead along it and leans into it. He takes a step or two to get going and to stop,
//!   turns where he stands before he sets off somewhere behind him, slows for a tight corner and for somebody in his way, and steps
//!   round them. How far through a stride he is comes from how far he's gone, so that a boot on the ground stays where it is.
//!
//! And on his board, on his way to somewhere (`Lie`): how far it is there from every square of it, for somebody who rolls, drops off
//! what he's up on, and pops over what's low.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use crate::level::{Kind, Level, heading, way};
use crate::math::{V3, ease, near, sub};

/// How big a square is, and how far somebody keeps from what stands.
const SQUARE: f32 = 0.5;
const ROOM: f32 = 0.4;

/// What somebody on a board can pop up onto, or over, and a rail he can pop over; and what doing that's worth going round, in metres.
const HOP: f32 = 0.62;
const HOP_RAIL: f32 = 1.0;
const HOPS: f32 = 2.5;

/// Where somebody can walk, over a level.
#[derive(Clone, Debug)]
pub struct Ground {
    from: [f32; 2],
    across: usize,
    down: usize,
    /// How high each square is; not a number where nobody can stand.
    high: Vec<f32>,
    /// What's there for somebody on a board.
    under: Vec<Under>,
}

/// A square, for somebody on a board: how high its top is (not a number, where there's no going); whether there's a rail there to pop
/// over; and whether something he can't is right beside it.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Under {
    top: f32,
    rail: bool,
    tight: bool,
}

impl Ground {
    pub fn of(l: &Level) -> Ground {
        let [x0, x1, z0, z1] = l.bounds;
        let (across, down) = (((x1 - x0) / SQUARE) as usize, ((z1 - z0) / SQUARE) as usize);
        let shut = Under { top: f32::NAN, rail: false, tight: false };
        let of = |c: usize| {
            let (x, z) = (x0 + (c % across) as f32 * SQUARE + SQUARE / 2.0, z0 + (c / across) as f32 * SQUARE + SQUARE / 2.0);
            let Some(h) = l.look([x, 30.0, z], [x, -1.0, z]) else { return (f32::NAN, shut) };
            let on = h.piece.map(|i| l.pieces[i].kind);
            let under = if matches!(on, Some(Kind::Prop | Kind::Wall)) {
                shut
            } else {
                let stands = l.apart([x, h.at[1] + 1.0, z]);
                let by = stands.1[1].abs() < 0.3 && stands.2.is_some();
                let rail = l.rail_by([x, h.at[1], z], ROOM);
                // Room to go by: beside something he can't pop over more than beside something he can.
                let low = l.apart([x, h.at[1] + 0.2, z]);
                let tight = by && stands.0 < 1.4 || low.1[1].abs() < 0.3 && low.2.is_some() && low.0 < 0.7 || l.rail_by([x, h.at[1], z], 0.9).is_some();
                if by && stands.0 < 0.25 || rail.is_some_and(|up| up > HOP_RAIL) { shut } else { Under { top: h.at[1], rail: rail.is_some(), tight } }
            };
            // Not on top of anything that isn't for standing on, nor on anything steep, nor up on the ramps.
            if h.n[1] < 0.9 || matches!(on, Some(Kind::Prop | Kind::Wall)) || h.at[1] > 1.3 {
                return (f32::NAN, under);
            }
            // Room for his shoulders, at the knee and at the chest.
            let clear = [0.55f32, 1.2].iter().all(|up| l.apart([x, h.at[1] + up, z]).0 > ROOM.min(*up * 0.85)) && l.rail_by([x, h.at[1], z], ROOM).is_none();
            (if clear { h.at[1] } else { f32::NAN }, under)
        };
        // Shared out between a few threads: it's most of what there is to do before the park's first seen.
        let (all, hands) = (across * down, std::thread::available_parallelism().map_or(1, |n| n.get().clamp(1, 4)));
        let each = all.div_ceil(hands).max(1);
        let (high, under) = std::thread::scope(|scope| {
            let of = &of;
            let parts: Vec<_> = (0..all).step_by(each).map(|from| scope.spawn(move || (from..(from + each).min(all)).map(of).collect::<Vec<_>>())).collect();
            parts.into_iter().flat_map(|p| p.join().unwrap_or_else(|e| std::panic::resume_unwind(e))).collect()
        });
        Ground { from: [x0, z0], across, down, high, under }
    }

    fn square(&self, p: [f32; 2]) -> Option<usize> {
        let (i, j) = ((p[0] - self.from[0]) / SQUARE, (p[1] - self.from[1]) / SQUARE);
        (i >= 0.0 && j >= 0.0 && (i as usize) < self.across && (j as usize) < self.down).then(|| j as usize * self.across + i as usize)
    }

    fn middle(&self, c: usize) -> [f32; 2] {
        [self.from[0] + (c % self.across) as f32 * SQUARE + SQUARE / 2.0, self.from[1] + (c / self.across) as f32 * SQUARE + SQUARE / 2.0]
    }

    /// Whether somebody can stand at `p`.
    pub fn stands(&self, p: [f32; 2]) -> bool {
        self.square(p).is_some_and(|c| !self.high[c].is_nan())
    }

    /// Whether he can step from one square to the next: no higher than a step.
    fn steps(&self, a: usize, b: usize) -> bool {
        (self.high[a] - self.high[b]).abs() < 0.34
    }

    /// How far it is to `to` on a board, from everywhere.
    pub fn lie(&self, to: [f32; 2]) -> Lie {
        let mut left = vec![f32::MAX; self.under.len()];
        let mut next = BinaryHeap::new();
        if let Some(c) = self.square(to) {
            left[c] = 0.0;
            next.push(Reverse((0u32, c as u32)));
        }
        while let Some(Reverse((far, c))) = next.pop() {
            let c = c as usize;
            if far as f32 / 1000.0 > left[c] + 0.002 {
                continue;
            }
            let (i, j) = ((c % self.across) as i32, (c / self.across) as i32);
            let here = self.under[c];
            for (di, dj) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
                let (x, y) = (i + di, j + dj);
                if x < 0 || y < 0 || x >= self.across as i32 || y >= self.down as i32 {
                    continue;
                }
                let n = y as usize * self.across + x as usize;
                let there = self.under[n];
                // From there to here: up, no more than he can pop; down, any way he likes.
                let rise = here.top - there.top;
                if there.top.is_nan() || rise > HOP {
                    continue;
                }
                let long = SQUARE * if di != 0 && dj != 0 { 1.414 } else { 1.0 };
                let new = left[c]
                    + long * if here.tight || there.tight { 2.0 } else { 1.0 }
                    + if rise > 0.1 { HOPS } else { (-rise).max(0.0) }
                    + if here.rail != there.rail { HOPS / 2.0 } else { 0.0 };
                if new < left[n] {
                    left[n] = new;
                    next.push(Reverse(((new * 1000.0) as u32, n as u32)));
                }
            }
        }
        Lie { to, from: self.from, across: self.across, down: self.down, left }
    }

    /// Whether what's at `p`, or a little on from it along `way`, is something to pop over, and not to go round.
    pub fn low(&self, p: V3, way: V3) -> bool {
        [0.0f32, 0.3, 0.6].iter().all(|k| self.square([p[0] + way[0] * k, p[2] + way[2] * k]).is_some_and(|c| !self.under[c].top.is_nan() && self.under[c].top - p[1].max(0.0) < HOP))
    }

    /// The nearest square to `p` that somebody can stand in.
    fn nearest(&self, p: [f32; 2]) -> Option<usize> {
        if let Some(c) = self.square(p).filter(|c| !self.high[*c].is_nan()) {
            return Some(c);
        }
        (0..self.high.len()).filter(|c| !self.high[*c].is_nan()).min_by(|a, b| {
            let d = |c: &usize| {
                let m = self.middle(*c);
                (m[0] - p[0]).hypot(m[1] - p[1])
            };
            d(a).total_cmp(&d(b))
        })
    }

    /// Whether he can walk straight from `a` to `b`.
    pub fn straight(&self, a: [f32; 2], b: [f32; 2]) -> bool {
        let long = (b[0] - a[0]).hypot(b[1] - a[1]);
        let n = (long / (SQUARE * 0.4)).ceil().max(1.0) as usize;
        let mut was = None;
        (0..=n).all(|k| {
            let u = k as f32 / n as f32;
            let Some(c) = self.square([a[0] + (b[0] - a[0]) * u, a[1] + (b[1] - a[1]) * u]).filter(|c| !self.high[*c].is_nan()) else { return false };
            let ok = was.is_none_or(|w| w == c || self.steps(w, c));
            was = Some(c);
            ok
        })
    }

    /// The way from `a` to `b`, corner by corner, with both its ends; none if there's no way.
    pub fn way(&self, a: [f32; 2], b: [f32; 2]) -> Option<Vec<[f32; 2]>> {
        if self.straight(a, b) {
            return Some(vec![a, b]);
        }
        let (from, to) = (self.nearest(a)?, self.nearest(b)?);
        let goal = self.middle(to);
        let far = |c: usize| {
            let m = self.middle(c);
            (m[0] - goal[0]).hypot(m[1] - goal[1])
        };
        let (mut cost, mut before) = (vec![f32::MAX; self.high.len()], vec![usize::MAX; self.high.len()]);
        let mut next = BinaryHeap::new();
        cost[from] = 0.0;
        next.push(Reverse(((far(from) * 1000.0) as u64, from)));
        while let Some(Reverse((_, c))) = next.pop() {
            if c == to {
                break;
            }
            let (i, j) = ((c % self.across) as i32, (c / self.across) as i32);
            for (di, dj) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
                let (x, y) = (i + di, j + dj);
                if x < 0 || y < 0 || x >= self.across as i32 || y >= self.down as i32 {
                    continue;
                }
                let n = y as usize * self.across + x as usize;
                let side = |x: i32, y: i32| !self.high[y as usize * self.across + x as usize].is_nan();
                if self.high[n].is_nan() || !self.steps(c, n) || (di != 0 && dj != 0 && !(side(i + di, j) && side(i, j + dj))) {
                    continue;
                }
                // A climb costs him more than the flat.
                let new = cost[c] + if di != 0 && dj != 0 { SQUARE * 1.414 } else { SQUARE } + (self.high[n] - self.high[c]).abs() * 2.0;
                if new < cost[n] {
                    (cost[n], before[n]) = (new, c);
                    next.push(Reverse((((new + far(n)) * 1000.0) as u64, n)));
                }
            }
        }
        if before[to] == usize::MAX && from != to {
            return None;
        }
        let mut squares = vec![to];
        while let Some(&c) = squares.last()
            && c != from
        {
            squares.push(before[c]);
        }
        let pts: Vec<[f32; 2]> = squares.iter().rev().map(|c| self.middle(*c)).collect();
        // Pulled straight: on to the furthest he can see, each time.
        let mut out = vec![a];
        let mut k = 0;
        while k + 1 < pts.len() {
            let here = if out.len() == 1 && self.stands(a) { a } else { pts[k] };
            let n = (k + 1..pts.len()).rev().find(|&n| self.straight(here, pts[n])).unwrap_or(k + 1);
            out.push(pts[n]);
            k = n;
        }
        if self.stands(b) && out.len() > 1 {
            let last = out.len() - 1;
            out[last] = b;
        }
        Some(out)
    }
}

/// The lie of the land, for somebody going to `to` on a board: how far there is left to go from each square, in metres, what there is to
/// pop over counted in. Nothing's as far as `f32::MAX`: there's no way from there.
#[derive(Clone, PartialEq, Debug)]
pub struct Lie {
    pub to: [f32; 2],
    from: [f32; 2],
    across: usize,
    down: usize,
    left: Vec<f32>,
}

impl Lie {
    /// The square `p` is in, and those round it, each with how far it is there from `p` by way of its middle.
    fn round(&self, p: [f32; 2]) -> impl Iterator<Item = (usize, f32)> + '_ {
        let (i, j) = (((p[0] - self.from[0]) / SQUARE) as i32, ((p[1] - self.from[1]) / SQUARE) as i32);
        (-1..=1).flat_map(move |dj| (-1..=1).map(move |di| (i + di, j + dj))).filter(|(x, y)| *x >= 0 && *y >= 0 && *x < self.across as i32 && *y < self.down as i32).map(move |(x, y)| {
            let c = y as usize * self.across + x as usize;
            (c, self.left[c] + far(self.middle(c), p))
        })
    }

    fn middle(&self, c: usize) -> [f32; 2] {
        [self.from[0] + (c % self.across) as f32 * SQUARE + SQUARE / 2.0, self.from[1] + (c / self.across) as f32 * SQUARE + SQUARE / 2.0]
    }

    /// How far there is left to go from `p`.
    pub fn left(&self, p: [f32; 2]) -> f32 {
        if far(p, self.to) < 1.0 {
            return far(p, self.to);
        }
        self.round(p).map(|(_, d)| d).fold(f32::MAX, f32::min)
    }

    /// Where the way there from `p` has got to, `on` metres along it: there, if that's nearer.
    pub fn along(&self, p: [f32; 2], on: f32) -> [f32; 2] {
        let (mut at, mut gone) = (p, 0.0);
        let mut was = f32::MAX;
        while gone < on {
            let Some((c, _)) = self.round(at).min_by(|a, b| self.left[a.0].total_cmp(&self.left[b.0])) else { break };
            if self.left[c] >= was || self.left[c] < SQUARE {
                return if self.left[c] < SQUARE { self.to } else { at };
            }
            was = self.left[c];
            let next = self.middle(c);
            gone += far(at, next);
            at = next;
        }
        at
    }
}

/// How fast he walks, and runs; how fast he gets going, and stops, m/s each second; and how fast he turns, walking and stood still.
pub const WALK: f32 = 1.35;
pub const RUN: f32 = 3.1;
const GO: f32 = 2.6;
const STOP: f32 = 3.4;
const TURN: f32 = 4.2;
const TURN_STOOD: f32 = 3.6;
/// How long a stride is (two steps), at a walk and for each m/s past it.
pub const STRIDE: f32 = 1.24;

/// Somebody on foot: where he is, which way he faces, how fast he's going, how far through a stride; and the way he's going.
#[derive(Clone, PartialEq, Debug)]
pub struct Walk {
    pub p: [f32; 2],
    pub h: f32,
    pub v: f32,
    /// How far through a stride: nought and 1 with the left heel down, a half with the right.
    pub phase: f32,
    /// How fast he's turning, in radians a second, for the lean of it.
    pub turning: f32,
    way: Vec<[f32; 2]>,
    next: usize,
    /// How fast he means to go; and which way to face when he's there.
    pub pace: f32,
    pub face: Option<f32>,
}

impl Walk {
    pub fn at(p: [f32; 2], h: f32) -> Walk {
        Walk { p, h, v: 0.0, phase: 0.0, turning: 0.0, way: Vec::new(), next: 0, pace: WALK, face: None }
    }

    /// Off to `to`, to face `face` there; whether there's a way.
    pub fn go(&mut self, g: &Ground, to: [f32; 2], face: Option<f32>, pace: f32) -> bool {
        (self.face, self.pace) = (face, pace);
        match g.way(self.p, to) {
            Some(way) => {
                (self.way, self.next) = (way, 1);
                true
            }
            None => false,
        }
    }

    /// Whether he's where he was going, stood still, and facing as he should.
    pub fn there(&self) -> bool {
        self.next >= self.way.len() && self.v < 0.02 && self.face.is_none_or(|f| near(f - self.h).abs() < 0.06)
    }

    /// How far he has left to go.
    pub fn left(&self) -> f32 {
        let mut at = self.p;
        self.way
            .iter()
            .skip(self.next)
            .map(|q| {
                let d = (q[0] - at[0]).hypot(q[1] - at[1]);
                at = *q;
                d
            })
            .sum()
    }

    /// On by `dt` seconds, with `others` about: where they are, and how they're going.
    pub fn step(&mut self, dt: f32, others: &[([f32; 2], [f32; 2])]) {
        let left = self.left();
        let mut want = None;
        if let Some(q) = self.way.get(self.next) {
            let d = [q[0] - self.p[0], q[1] - self.p[1]];
            let far = d[0].hypot(d[1]);
            let last = self.next + 1 == self.way.len();
            // Round a corner a little before he's on it; to the end, right up to it.
            if far < if last { 0.06 } else { 0.35 } {
                self.next += 1;
            }
            want = Some([d[0] / far.max(1e-4), d[1] / far.max(1e-4)]);
        }
        let mut slow = 1.0f32;
        if let Some(w) = &mut want {
            for (p, v) in others {
                // Where they'll be in half a second: round them, on the side they're not going.
                let d = [p[0] + v[0] * 0.5 - self.p[0], p[1] + v[1] * 0.5 - self.p[1]];
                let (far, ahead) = (d[0].hypot(d[1]), d[0] * w[0] + d[1] * w[1]);
                if far < 1.8 && ahead > 0.0 && left > 0.6 {
                    let side = if d[0] * w[1] - d[1] * w[0] >= 0.0 { 1.0 } else { -1.0 };
                    let k = (1.8 - far) / 1.8 * side;
                    *w = [w[0] - w[1] * k, w[1] + w[0] * k];
                    slow = slow.min((far / 0.9).clamp(0.15, 1.0));
                }
            }
        }
        let was = self.h;
        match want {
            Some(w) => {
                let to = heading([w[0], 0.0, w[1]]);
                let by = near(to - self.h);
                // Off somewhere behind him, he turns where he stands first.
                let stood = self.v < 0.25;
                let rate = if stood { TURN_STOOD } else { TURN };
                self.h = near(self.h + (by * ease(dt, 0.12)).clamp(-rate * dt, rate * dt));
                let straight = by.cos().max(0.0);
                let top = if stood && by.abs() > 0.7 { 0.0 } else { self.pace * straight * straight * slow };
                // Slowing in time to stop there.
                let top = top.min((2.0 * STOP * 0.6 * left).sqrt().max(0.25));
                self.v += (top - self.v).clamp(-STOP * dt, GO * dt);
            }
            None => {
                self.v = (self.v - STOP * dt).max(0.0);
                if let Some(f) = self.face {
                    let by = near(f - self.h);
                    self.h = near(self.h + (by * ease(dt, 0.14)).clamp(-TURN_STOOD * dt, TURN_STOOD * dt));
                }
            }
        }
        self.turning += (near(self.h - was) / dt - self.turning) * ease(dt, 0.1);
        let w = way(self.h);
        (self.p[0], self.p[1]) = (self.p[0] + w[0] * self.v * dt, self.p[1] + w[2] * self.v * dt);
        // Turning where he stands takes steps too, small ones.
        let gone = self.v + if self.v < 0.2 { self.turning.abs() * 0.16 } else { 0.0 };
        self.phase = (self.phase + gone * dt / self.stride()).fract();
    }

    /// How long a stride of his is, as fast as he's going: two steps.
    pub fn stride(&self) -> f32 {
        STRIDE + 0.32 * (self.v - WALK).max(0.0)
    }

    /// How he's going over the ground.
    pub fn going(&self) -> [f32; 2] {
        let w = way(self.h);
        [w[0] * self.v, w[2] * self.v]
    }
}

/// How far apart two places on the ground are.
pub fn far(a: [f32; 2], b: [f32; 2]) -> f32 {
    crate::math::len(sub([a[0], 0.0, a[1]] as V3, [b[0], 0.0, b[1]]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::park::PARK;

    /// From anywhere he can stand to anywhere else there's a way, round what stands; and he gets there, without going through any of
    /// it, and stops where he meant to, facing as he meant to.
    #[test]
    fn he_gets_there_on_foot() {
        let l = &*PARK;
        let g = Ground::of(l);
        for (a, b) in [([0.0f32, -3.0f32], [-7.6f32, 44.0f32]), ([-20.0, 22.5], [12.0, 8.0]), ([22.0, 36.0], [-16.0, 2.6]), ([1.0, 45.0], [-21.0, 31.0])] {
            assert!(g.stands(a) && g.stands(b), "{a:?} {} {b:?} {}", g.stands(a), g.stands(b));
            let mut w = Walk::at(a, 1.0);
            assert!(w.go(&g, b, Some(-1.2), WALK), "no way from {a:?} to {b:?}");
            let mut t = 0.0;
            while !w.there() && t < 120.0 {
                w.step(1.0 / 60.0, &[]);
                t += 1.0 / 60.0;
                let y = l.high_at(w.p[0], w.p[1]);
                assert!(l.apart([w.p[0], y + 0.8, w.p[1]]).0 > 0.12, "through something at {:?}", w.p);
            }
            assert!(far(w.p, b) < 0.15 && near(w.h + 1.2).abs() < 0.1, "{a:?} to {b:?}: at {:?} after {t} s", w.p);
        }
    }
}
