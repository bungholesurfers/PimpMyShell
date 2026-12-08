//! The filmer: another astronaut, on a board, who follows him round the park through a line with a camera held low (the filmer's
//! fisheye in cam.rs is this camera). They wait on the flat by his spot, out of the home shot, push off after him as he goes,
//! follow behind and to one side as a skater following another would (pushing to catch up, rolling, slowing as he slows), never
//! up a ramp or onto a rail after him (they wait at its foot, or cut across to where he'll come down), never through anything
//! that stands or anybody, and roll back to wait where they began as he comes home.
//!
//! Their way is worked out once for each line, as a game would: a thirtieth of a second at a time, steered for a spot behind him
//! along a way found round what stands (a breadth-first search over a metre's grid, park.rs's `blocked` and street.rs's
//! `kept_out` widened by a body's half), at a skater's speeds and turns; so it's a pure function of the line.

use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::f32::consts::{PI, TAU};
use std::rc::Rc;
use std::sync::LazyLock;

use super::super::solid::{Mesh, Rgb, Side, V3, all, color, cube, one};
use super::moves::{Clip, pushing, ride};
use super::park;
#[cfg(test)]
use super::rig::Rig;
use super::rig::{Xf, ch::*, put};
use super::street::Body;

/// Where they wait, on the flat in front of his spot and to his left, out of the home shot and clear of every way home.
pub(super) const WAIT: [f32; 2] = [-4.2, -3.2];
/// Their suit and board.
const SUIT: Rgb = [250, 214, 70];
const BOARD: Rgb = [40, 40, 46];
/// Samples a second.
const HZ: f32 = 30.0;
/// How fast they go at most, how quickly they push up to it and slow, how quickly they turn (radians a second, rolling), in m/s.
const TOP: f32 = 7.2;
const PUSH: f32 = 3.2;
const BRAKE: f32 = 3.6;
const TURN: f32 = 2.2;
/// How far they keep from him at the least; how far behind him and to the side they ride; how far back in time they follow him.
const KEEP: f32 = 2.1;
const BACK: f32 = 2.4;
const OUT: f32 = 1.4;
const LAG: f32 = 0.35;
/// How far behind him they let themselves fall before cutting across.
const FAR: f32 = 9.0;
/// How long before the line's end they roll back to wait.
const BACK_HOME: f32 = 6.5;
/// The low camera: how high, and how far out toward him from their middle.
const LENS_HIGH: f32 = 0.62;
const LENS_OUT: f32 = 0.3;

/// Their grid: a metre a cell, from (`GX`, `GZ`), `NX` by `NZ`.
const GX: f32 = -50.0;
const GZ: f32 = -16.0;
const NX: usize = 100;
const NZ: usize = 92;

/// Which cells they can't be in: something of the park's standing within a body's half of it, a half pipe, or somebody's way.
static NAV: LazyLock<Vec<bool>> = LazyLock::new(|| {
    let mut grid = vec![false; NX * NZ];
    for j in 0..NZ {
        for i in 0..NX {
            let (cx, cz) = (GX + i as f32 + 0.5, GZ + j as f32 + 0.5);
            let mut hit = false;
            for a in 0..=7 {
                for b in 0..=7 {
                    let (x, z) = (cx - 0.84 + a as f32 * 0.24, cz - 0.84 + b as f32 * 0.24);
                    if park::blocked(x, z) || super::street::kept_out(x, z) {
                        hit = true;
                    }
                }
            }
            // The flag's pole, which isn't the park's.
            hit |= (cx + 1.45).hypot(cz - 4.5) < 1.2;
            // The half pipes whole, their flats too: a flat's raised off the Moon's, and the crew ride them (else the
            // filmer walked in at the mini's open end, through its floor, as he rode the vert).
            for (p, at) in [(park::VERT, park::VERT_AT), (park::MINI, park::MINI_AT)] {
                hit |= (cx - at[0]).abs() < p.flat / 2.0 + p.r + p.deck + 0.84 && (cz - at[2]).abs() < p.wide / 2.0 + 0.84;
            }
            grid[j * NX + i] = hit;
        }
    }
    grid
});

fn cell(x: f32, z: f32) -> Option<usize> {
    let (i, j) = ((x - GX).floor(), (z - GZ).floor());
    (i >= 0.0 && j >= 0.0 && i < NX as f32 && j < NZ as f32).then(|| j as usize * NX + i as usize)
}

fn free(x: f32, z: f32) -> bool {
    cell(x, z).is_some_and(|c| !NAV[c])
}

fn middle(c: usize) -> [f32; 2] {
    [GX + (c % NX) as f32 + 0.5, GZ + (c / NX) as f32 + 0.5]
}

/// How many cells each cell is from `to`, going round what's in the way (eight ways from each).
fn distances(to: usize) -> Vec<u16> {
    let mut d = vec![u16::MAX; NX * NZ];
    let mut q = VecDeque::from([to]);
    d[to] = 0;
    while let Some(c) = q.pop_front() {
        let (i, j) = ((c % NX) as i64, (c / NX) as i64);
        for (di, dj) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
            let (a, b) = (i + di, j + dj);
            if a < 0 || b < 0 || a >= NX as i64 || b >= NZ as i64 {
                continue;
            }
            let n = b as usize * NX + a as usize;
            // Not across a corner that's in the way.
            if NAV[n] || d[n] != u16::MAX || (di != 0 && dj != 0 && (NAV[j as usize * NX + a as usize] || NAV[b as usize * NX + i as usize])) {
                continue;
            }
            d[n] = d[c] + 1;
            q.push_back(n);
        }
    }
    d
}

/// The free cell nearest (`x`, `z`).
fn nearest_free(x: f32, z: f32) -> usize {
    let mut best = (f32::MAX, cell(WAIT[0], WAIT[1]).unwrap_or(0));
    for r in 0..12i64 {
        for di in -r..=r {
            for dj in -r..=r {
                if di.abs().max(dj.abs()) != r {
                    continue;
                }
                let (cx, cz) = (x + di as f32, z + dj as f32);
                if let Some(c) = cell(cx, cz).filter(|c| !NAV[*c]) {
                    let m = middle(c);
                    let d = (m[0] - x).hypot(m[1] - z);
                    if d < best.0 {
                        best = (d, c);
                    }
                }
            }
        }
        if best.0 < f32::MAX {
            break;
        }
    }
    best.1
}

/// Whether the straight way from `a` to `b` is free all along.
fn straight(a: [f32; 2], b: [f32; 2]) -> bool {
    let far = (b[0] - a[0]).hypot(b[1] - a[1]);
    let n = (far / 0.4).ceil().max(1.0) as usize;
    (0..=n).all(|k| {
        let u = k as f32 / n as f32;
        free(a[0] + (b[0] - a[0]) * u, a[1] + (b[1] - a[1]) * u)
    })
}

/// Where they are at a sample: across and along the ground, which way their board's going (park.rs's `dir`), how fast, and how much
/// faster they're getting (pushing, when they are).
#[derive(Clone, Copy, Debug)]
pub(super) struct At {
    pub x: f32,
    pub z: f32,
    pub h: f32,
    pub v: f32,
    pub a: f32,
    /// How fast they're turning, radians a second.
    pub w: f32,
}

/// Where he is (his wheels) `t` into `clip`.
fn him(clip: &Clip, t: f32) -> V3 {
    let p = clip.pose(t);
    [p.0[ROOT_X], p.0[ROOT_Y], p.0[ROOT_Z]]
}

/// Their way through `clip`, a sample each thirtieth of a second.
fn worked_out(clip: &Clip) -> Vec<At> {
    let n = (clip.len * HZ).ceil() as usize + 1;
    let his: Vec<V3> = (0..n).map(|k| him(clip, (k as f32 / HZ).min(clip.len))).collect();
    let at = |k: i64| his[k.clamp(0, n as i64 - 1) as usize];
    // Where he last was on the flat at or before sample `k`, and which way he was going there.
    let flat = |k: i64| {
        let j = (0..120).map(|b| k - b).find(|j| at(*j)[1] < 0.3).unwrap_or(k - 120);
        let (p, q) = (at(j), at(j - 6));
        let (dx, dz) = (p[0] - q[0], p[2] - q[2]);
        (p, if dx.hypot(dz) > 0.05 { Some((dx, dz)) } else { None })
    };
    // Which side of him they ride: the one with more room, worked out as he sets off.
    let mut s = Vec::with_capacity(n);
    let mut me = At { x: WAIT[0], z: WAIT[1], h: 0.0, v: 0.0, a: 0.0, w: 0.0 };
    let mut going = (1.0f32, 0.0f32);
    let mut side = 1.0f32;
    let mut field: Option<(usize, Vec<u16>)> = None;
    let back_to = cell(WAIT[0], WAIT[1]).unwrap_or(0);
    let from_wait = distances(back_to);
    let mut home = false;
    for k in 0..n {
        s.push(me);
        let t = k as f32 / HZ;
        let dt = 1.0 / HZ;
        let now = at(k as i64);
        // Where they want to be: back where they wait in time to stop there as the line ends (as far as the way back is, at most of
        // their speed, and a few seconds to spare), and once going back, staying.
        let way_back = cell(me.x, me.z).map_or(0.0, |c| f32::from(from_wait[c].min(400)));
        home |= t > clip.len - BACK_HOME - way_back / (0.5 * TOP);
        let home = home || k < 12;
        let goal = if home {
            WAIT
        } else {
            // Behind him; or, fallen well behind, cutting across to where he'll be by the time they could get there.
            let gap = (now[0] - me.x).hypot(now[2] - me.z);
            let ahead = if gap > FAR { ((gap / TOP).min(3.0) * HZ) as i64 } else { ((gap / TOP).clamp(LAG, 1.2) * HZ) as i64 };
            let latest = ((clip.len - BACK_HOME) * HZ) as i64;
            let (p, d) = flat((k as i64 + ahead).min(latest.max(k as i64)));
            if let Some((dx, dz)) = d {
                let l = dx.hypot(dz);
                going = (dx / l, dz / l);
            }
            let across = (-going.1, going.0);
            let spot = |sd: f32, out: f32| [p[0] - going.0 * BACK + across.0 * out * sd, p[2] - going.1 * BACK + across.1 * out * sd];
            // Kept to one side (the other if that's in the way), and off where he's about to go: further out, if it's on it.
            let clear = |q: [f32; 2]| free(q[0], q[1]) && (k as i64 - 15..k as i64 + 75).step_by(5).all(|j| (at(j)[0] - q[0]).hypot(at(j)[2] - q[1]) > 2.0);
            let tries = [(side, OUT), (-side, OUT), (side, 2.0 * OUT), (-side, 2.0 * OUT), (side, 3.5 * OUT), (-side, 3.5 * OUT)];
            match tries.iter().find(|(sd, out)| clear(spot(*sd, *out))) {
                Some((sd, out)) => {
                    side = *sd;
                    spot(*sd, *out)
                }
                None => spot(side, 3.5 * OUT),
            }
        };
        let to = cell(goal[0], goal[1]).filter(|c| !NAV[*c]).unwrap_or_else(|| nearest_free(goal[0], goal[1]));
        if field.as_ref().is_none_or(|(c, _)| *c != to) {
            field = Some((to, distances(to)));
        }
        let d = &field.as_ref().unwrap().1;
        let here = [me.x, me.z];
        let to_him = (now[0] - me.x).hypot(now[2] - me.z);
        // Coming at them: out of his way, across the way he's going, whatever else they wanted.
        let soon = at(k as i64 + 15);
        let closest = (0..=30).step_by(3).map(|j| at(k as i64 + j)).map(|p| (p[0] - me.x).hypot(p[2] - me.z)).fold(f32::MAX, f32::min);
        let resting = home && (WAIT[0] - me.x).hypot(WAIT[1] - me.z) < 1.0;
        let coming = !resting && closest < KEEP + 0.6;
        let (vx, vz) = (soon[0] - now[0], soon[2] - now[2]);
        let l = vx.hypot(vz).max(1e-3);
        let (ax, az) = (-vz / l, vx / l);
        let away = if (me.x - now[0]) * ax + (me.z - now[2]) * az >= 0.0 { 1.0 } else { -1.0 };
        let (ox, oz) = (me.x - now[0], me.z - now[2]);
        let lo = ox.hypot(oz).max(1e-3);
        let dodges = [
            [me.x + ax * away * 3.0, me.z + az * away * 3.0],
            [me.x + ox / lo * 3.0, me.z + oz / lo * 3.0],
            [me.x + ax * away * 1.5, me.z + az * away * 1.5],
            [me.x - ax * away * 3.0, me.z - az * away * 3.0],
        ];
        let dodge = dodges.iter().copied().find(|d| straight(here, *d));
        let aim = if let Some(d) = dodge.filter(|_| coming) {
            d
        } else if straight(here, goal) && free(goal[0], goal[1]) {
            goal
        } else {
            // The neighbouring cell nearest the goal round what's in the way.
            let c = cell(me.x, me.z).unwrap_or(to);
            let (i, j) = ((c % NX) as i64, (c / NX) as i64);
            let mut best = (d[c], middle(to));
            for (di, dj) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
                let (a, b) = (i + di, j + dj);
                if a >= 0 && b >= 0 && a < NX as i64 && b < NZ as i64 {
                    let m = b as usize * NX + a as usize;
                    // Not across a corner that's in the way.
                    let corner = di != 0 && dj != 0 && (NAV[j as usize * NX + a as usize] || NAV[b as usize * NX + i as usize]);
                    if d[m] < best.0 && !corner {
                        best = (d[m], middle(m));
                    }
                }
            }
            best.1
        };
        let far = (aim[0] - me.x).hypot(aim[1] - me.z);
        let left = (goal[0] - me.x).hypot(goal[1] - me.z).max(far);
        // As fast as gets them there and lets them stop on it; slower near him.
        let mut want = (2.0 * BRAKE * 0.7 * (left - 0.15).max(0.0)).sqrt().min(TOP);
        if coming {
            want = TOP * 0.8;
        } else if to_him < KEEP + 1.2 {
            want = want.min((to_him - KEEP).max(0.0) * 2.0);
        }
        // Turned toward it: quickly at a standstill (a kick turn), at a carve's rate rolling.
        let heading = (-(aim[1] - me.z)).atan2(aim[0] - me.x);
        let mut turn = (heading - me.h + PI).rem_euclid(TAU) - PI;
        if far < 0.05 {
            turn = 0.0;
        }
        let rate = if me.v < 0.6 { 5.0 } else { TURN };
        let step = turn.clamp(-rate * dt, rate * dt);
        // Not much speed till they're pointed the right way.
        if turn.abs() > 1.2 {
            want = want.min(1.0);
        }
        let v = if want > me.v { (me.v + PUSH * dt).min(want) } else { (me.v - BRAKE * dt).max(want) };
        // How near he'll come to a spot over the next second: a step's only taken if it keeps them clear of him, or gets them
        // clearer; else the nearest way round that does (swerved hard, as anybody about to be run over would), or they stop.
        let clearance = |x: f32, z: f32| (0..=30).step_by(3).map(|j| at(k as i64 + j)).map(|p| (p[0] - x).hypot(p[2] - z)).fold(f32::MAX, f32::min);
        let was = clearance(me.x, me.z);
        // (Somewhere that's in the way only by a hair, they may step out of.)
        let stuck = !free(me.x, me.z);
        let ok = |x: f32, z: f32| (free(x, z) || stuck) && { let c = clearance(x, z); c >= KEEP || c > was + 1e-3 };
        let mut moved = None;
        for (turn_by, speed) in [(step, v), (step + 0.12, v.max(2.0)), (step - 0.12, v.max(2.0)), (step + 0.25, v.max(3.0)), (step - 0.25, v.max(3.0))] {
            let dir = park::dir(me.h + turn_by);
            let (nx, nz) = (me.x + dir[0] * speed * dt, me.z + dir[1] * speed * dt);
            if ok(nx, nz) {
                moved = Some((nx, nz, speed, turn_by));
                break;
            }
        }
        let (nx, nz, v, step) = moved.unwrap_or((me.x, me.z, 0.0, step));
        me = At { x: nx, z: nz, h: me.h + step, v, a: (v - me.v) / dt, w: step / dt };
        // Come to rest where they wait, as the line ends: stepped the last few centimetres onto it, and turned back to face the way
        // they began, a little at a time.
        let off = (WAIT[0] - me.x).hypot(WAIT[1] - me.z);
        if home && k >= 12 && off < 0.4 && me.v < 0.6 {
            me.x += (WAIT[0] - me.x) * 0.12;
            me.z += (WAIT[1] - me.z) * 0.12;
            me.v = 0.0;
            let back = (-me.h + PI).rem_euclid(TAU) - PI;
            me.h += back.clamp(-4.0 * dt, 4.0 * dt);
        }
    }
    s
}

thread_local! {
    /// Each line's filmer's way, worked out the first time it's asked for.
    static WAYS: RefCell<HashMap<usize, Rc<Vec<At>>>> = RefCell::new(HashMap::new());
}

/// Their way through `clip`.
fn way(clip: &Clip) -> Rc<Vec<At>> {
    let key = std::ptr::from_ref(clip) as usize;
    WAYS.with_borrow_mut(|w| w.entry(key).or_insert_with(|| Rc::new(worked_out(clip))).clone())
}

/// Where they are `t` into `clip`.
pub(super) fn at(clip: &Clip, t: f32) -> At {
    let w = way(clip);
    let f = (t * HZ).clamp(0.0, (w.len() - 1) as f32);
    let i = (f as usize).min(w.len() - 1);
    let j = (i + 1).min(w.len() - 1);
    let u = f - i as f32;
    let (a, b) = (w[i], w[j]);
    let dh = (b.h - a.h + PI).rem_euclid(TAU) - PI;
    At { x: a.x + (b.x - a.x) * u, z: a.z + (b.z - a.z) * u, h: a.h + dh * u, v: a.v + (b.v - a.v) * u, a: a.a + (b.a - a.a) * u, w: a.w + (b.w - a.w) * u }
}

/// Whether they're close enough to film him from `from` to `until` in `clip`: never more than a few metres off.
pub(super) fn near(clip: &Clip, from: f32, until: f32) -> bool {
    let n = ((until - from) * 10.0).ceil().max(1.0) as usize;
    (0..=n).all(|k| {
        let t = (from + (until - from) * k as f32 / n as f32).min(clip.len);
        let (f, h) = (at(clip, t), him(clip, t));
        (f.x - h[0]).hypot(f.z - h[2]) < 14.0
    })
}

/// The filmer `t` into `clip` (a line), as `Shot::filmed` has them: their body, where their camera is, and where he is.
pub(super) fn filmed(clip: &Clip, t: f32) -> (Body, V3, V3) {
    let (f, h) = (at(clip, t), him(clip, t));
    (body_at(f, h, t), lens_at(f, h), h)
}

/// The filmer where they wait, between lines (as every line leaves them: `the_filmer_follows_every_line_and_comes_back_to_wait`),
/// him at `his`: still on their board, turned the way they set off, their head and camera to him. Never gone from the park.
pub(super) fn waiting(his: V3) -> (Body, V3, V3) {
    let f = At { x: WAIT[0], z: WAIT[1], h: 0.0, v: 0.0, a: 0.0, w: 0.0 };
    (body_at(f, his, 0.0), lens_at(f, his), his)
}

/// Where their camera is `t` into `clip`: low, held out toward him.
pub(super) fn lens(clip: &Clip, t: f32) -> V3 {
    lens_at(at(clip, t), him(clip, t))
}

/// Their camera, where they are (`f`), him at `h`.
fn lens_at(f: At, h: V3) -> V3 {
    let (dx, dz) = (h[0] - f.x, h[2] - f.z);
    let l = dx.hypot(dz).max(1e-3);
    [f.x + dx / l * LENS_OUT, LENS_HIGH, f.z + dz / l * LENS_OUT]
}

/// Their body where they are (`f`), him at `h`, `t` seconds into a line (for the pace of a push).
fn body_at(f: At, h: V3, t: f32) -> Body {
    // Where he is from their board: its nose is +x; their front, -z.
    let (dx, dz) = (h[0] - f.x, h[2] - f.z);
    let (c, s) = (f.h.cos(), f.h.sin());
    let (bx, bz) = (dx * c - dz * s, dx * s + dz * c);
    let look = bx.atan2(-bz);
    let mut p = if f.a > 0.4 && f.v < TOP - 0.2 {
        // A push a second and a bit, the back foot down and along the ground, then up and forward again.
        let phase = (t / 0.8).fract();
        let foot = if phase < 0.55 { [0.42 - phase / 0.55 * 0.9, 0.0] } else { [-0.48 + (phase - 0.55) / 0.45 * 0.9, 0.1 * ((phase - 0.55) / 0.45 * PI).sin()] };
        pushing(1.0, foot, 1.0 - 2.0 * phase.min(0.55) / 0.55)
    } else {
        ride().with(&[(HIP_Y, 0.7), (KNEES, 0.55), (CHEST_PITCH, 0.25)])
    };
    p = p.with(&[(HEAD_LOOK, (-look).clamp(-1.3, 1.3)), (CHEST_YAW, (-look * 0.35).clamp(-0.5, 0.5))]).arm(1, 1.0, 0.45, 0.35).arm(0, -0.3, 0.9, 0.4);
    let lean = (f.v * f.w / 9.0).clamp(-0.3, 0.3);
    Body { pose: p, xf: Xf::at([f.x, 0.0, f.z]).then(Xf::ry(f.h)).then(Xf::rx(lean)), suit: SUIT, board: Some(BOARD), hit: false }
}

/// Their camera, onto `out`: a little black box at `at` (`filmed`'s, `waiting`'s), its lens toward him at `h`.
pub(super) fn camera(at: V3, h: V3, out: &mut Mesh) {
    let turn = (-(h[2] - at[2])).atan2(h[0] - at[0]);
    let xf = Xf::at(at).then(Xf::ry(turn));
    let mut m = cube([-0.1, -0.06, -0.06], [0.08, 0.06, 0.06], one(Side::Right, color([30, 30, 34]), color([58, 58, 64])), false);
    m.extend(cube([0.08, -0.04, -0.04], [0.14, 0.04, 0.04], all(color([20, 20, 22])), false));
    put(&m, &xf, out);
}

/// Their hips, for the tests that nobody meets.
#[cfg(test)]
pub(super) fn hips(clip: &Clip, t: f32) -> V3 {
    let b = body_at(at(clip, t), him(clip, t), t);
    b.xf.pt(Rig::of(&b.pose).pelvis.t)
}

#[cfg(test)]
mod tests {
    use super::super::moves::{Kind, MOVES};
    use super::*;

    /// Through every line: the filmer begins and ends at rest where they wait, never goes anywhere that's in the way, never comes
    /// within a body's width of him, and never jumps.
    #[test]
    fn the_filmer_follows_every_line_and_comes_back_to_wait() {
        for clip in MOVES.iter().filter(|c| c.kind == Kind::Line) {
            let w = way(clip);
            let (first, last) = (w[0], w[w.len() - 1]);
            let off = (last.x - WAIT[0]).hypot(last.z - WAIT[1]);
            println!("{}: ends {off:.2} m from where they wait, at {:.2} m/s, heading {:.2}", clip.name, last.v, last.h);
            let turned = (last.h + PI).rem_euclid(TAU) - PI;
            assert!(first.x == WAIT[0] && first.z == WAIT[1] && off < 0.005 && last.v < 0.05 && turned.abs() < 0.01, "{}: {off} m off, {} m/s", clip.name, last.v);
            let mut far_off = 0.0f32;
            for (k, s) in w.iter().enumerate() {
                assert!(free(s.x, s.z), "{} at {k}: in the way at {:.2}, {:.2}", clip.name, s.x, s.z);
                let t = k as f32 / HZ;
                let (me, his) = (hips(clip, t.min(clip.len)), super::him(clip, t.min(clip.len)));
                assert!((me[0] - his[0]).hypot(me[2] - his[2]) > 1.0, "{} at {t:.2}: on him", clip.name);
                if k > 0 {
                    let step = (s.x - w[k - 1].x).hypot(s.z - w[k - 1].z);
                    assert!(step <= TOP / HZ + 1e-3, "{} at {k}: jumps {step}", clip.name);
                }
                far_off = far_off.max((s.x - his[0]).hypot(s.z - his[2]));
            }
            println!("  at most {far_off:.1} m from him");
            println!("  {}", (0..w.len()).step_by(30).map(|k| { let h = super::him(clip, (k as f32 / HZ).min(clip.len)); format!("{:.0}", (w[k].x - h[0]).hypot(w[k].z - h[2])) }).collect::<Vec<_>>().join(" "));
        }
    }

    #[test]
    #[ignore = "prints"]
    fn filmer_print() {
        let clip = super::super::moves::named(&std::env::var("PMS_SKATE_ONLY").unwrap_or_else(|_| "vert".into())).unwrap();
        let (a, b): (f32, f32) = (std::env::var("PMS_SKATE_FROM").ok().and_then(|s| s.parse().ok()).unwrap_or(7.3), std::env::var("PMS_SKATE_TO").ok().and_then(|s| s.parse().ok()).unwrap_or(7.7));
        let mut t = a;
        while t < b {
            let v = super::super::cam::view_as(clip, t, 3, [0.0; 3], super::super::cam::Shoot::Filmer);
            println!("{t:.3} filmer {:?} lens {:?} eye {:?} him {:?}", at(clip, t), lens(clip, t), v.eye, super::him(clip, t));
            t += 1.0 / 60.0;
        }
    }

    #[test]
    #[ignore = "prints"]
    fn filmer_map() {
        let clip = super::super::moves::named(&std::env::var("PMS_SKATE_ONLY").unwrap_or_else(|_| "vert".into())).unwrap();
        let w = way(clip);
        for (k, s) in w.iter().enumerate().step_by(15) {
            let h = super::him(clip, (k as f32 / HZ).min(clip.len));
            println!("{:.1}: {:.1} {:.1} v {:.1} h {:.2}  him {:.1} {:.1} {:.1}", k as f32 / HZ, s.x, s.z, s.v, s.h, h[0], h[1], h[2]);
        }
        for j in (0..NZ).rev().step_by(1) {
            let row: String = (0..NX).map(|i| {
                let c = j * NX + i;
                let mine = w.iter().any(|s| cell(s.x, s.z) == Some(c));
                let his = (0..(clip.len * 10.0) as usize).any(|k| { let h = super::him(clip, k as f32 / 10.0); cell(h[0], h[2]) == Some(c) });
                if mine { 'f' } else if his { 'h' } else if NAV[c] { '#' } else { '.' }
            }).collect();
            println!("{:4} {row}", GZ as i64 + j as i64);
        }
    }
}
