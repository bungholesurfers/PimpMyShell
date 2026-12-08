//! Who else is in the park besides the crew on the pipes: riders on the street and the flat near his spot, people watching, and
//! people far off, so that the place is lived in.
//!
//! - **Behind his spot** (`BAND`, dress.rs): two riders going to and fro across the picture behind him, a turn each way every half
//!   minute: one ollies the cone and manuals the pad, the other passes the other way a lane nearer him. Now and then (dealt by
//!   hash, every couple of minutes) the second comes along the first's lane instead and they run into each other head on: both
//!   thrown off (moves.rs's `CRASH`), sat up rubbing their helmets, back on, and on their way past each other.
//! - **The funbox**: one rider over it and back, up its bank, a manual along its top and an ollie off its end.
//! - **The bowl**: two carving round it, half a turn apart.
//! - **Watching**: on the vert's decks (their arms up as an air comes back in: crew.rs's `cheer`), one sat on the home ledge by the
//!   boombox watching him (a fist up when he lands), one on the bench by the mini ramp, one at the kiosk's counter, one at a
//!   picnic table.
//! - **Far off**: people walking along the far side of the road, small.
//! - **Who runs into him** (`collider`): drawn while his `knocked` is on.
//!
//! None of them ever goes through him, each other or anything that stands: every way here is laid out clear of his three lines and
//! of what stands (park.rs's `blocked`), each rider's way is its own, and while he's being run into (`calm`) the riders near him
//! wait at the ends of their ways. Everything's a pure function of the hour's clock (mod.rs's `Shot::t`), its turns whole numbers
//! of them in an hour, and dealt by hashes, never at random.

use std::f32::consts::{FRAC_PI_2, PI};
use std::sync::LazyLock;

use super::super::solid::{Mesh, Rgb, Side, V3, all, color, cube};
use super::dress::{BAND, BENCH, CONES, LEDGE_TOP, PAD_HIGH, PAD_X};
use super::moves::{self, CRASH, CRASH_AT, CRASHED, about, crouch, grounded, pop, push_from_to, pushing, reach, ride, squat, touch, tuck, within};
use super::park::{self, FALL};
use super::rig::{Pose, Rig, Xf, ch::*, put};

/// The band's ends, and the second rider's lane, a little nearer him.
const X0: f32 = -9.0;
const X1: f32 = 9.6;
const LANE_B: f32 = 7.6;
/// Where the two meet when they run into each other: the first one's middle is this far along x, coming from the right.
const MEET: f32 = 1.6;
/// Where the two ride, for a way that has to keep clear of them (lines.rs's roams): the band from end to end, both lanes, and
/// where they rest at its ends, and a little.
pub(super) fn band_piece() -> park::Piece {
    let mid = (BAND + LANE_B) / 2.0;
    park::Piece { put: park::Put { at: [X0 - 1.2, mid], h: 0.0 }, from: 0.0, to: X1 - X0 + 2.4, half: (BAND - LANE_B) / 2.0 + 1.0 }
}

/// How long a turn is, there and back: a whole number of them in an hour.
const PAIR: f32 = 30.0;
/// The funbox's middle and which way along it; its rider's ends along it.
const BOX_AT: [f32; 2] = [-7.0, 17.0];
const BOX_H: f32 = 0.25;
const BOX_ENDS: (f32, f32) = (-7.8, 5.6);
const BOX_PAIR: f32 = 24.0;
/// The bowl: its middle, and how far out its riders carve.
pub(super) const BOWL: V3 = [39.5, 0.0, 33.5];

/// The suits.
pub(super) const SUITS: [Rgb; 8] = [[236, 96, 168], [92, 196, 96], [70, 160, 230], [214, 46, 58], [244, 226, 186], [120, 140, 200], [246, 160, 60], [176, 132, 222]];
const BOARDS: [Rgb; 4] = [[46, 160, 214], [246, 210, 46], [214, 46, 58], [92, 206, 176]];

/// How fast a rider here goes, in m/s.
const RIDE: f32 = 5.2;
const DT: f32 = 1.0 / 120.0;

/// What a rider does over their way: an obstacle ollied over (its middle along it), a pad manualled along (on, off, how high),
/// an ollie off the top of a bank (where).
#[derive(Clone, Copy)]
enum Feat {
    Over(f32),
    Pad(f32, f32, f32),
    Off(f32),
}

/// What happens in a run, when: a push (from when to when, and how far along it was at each), an air, a manual, the stop.
#[derive(Clone, Copy, Debug)]
enum Ev {
    Push(f32, f32, f32, f32),
    Air(f32, f32),
    Manual(f32, f32),
    Stop(f32, f32),
}

/// A run along a way, worked out once as a skate game would: how far along and how high each 120th of a second, what happens when,
/// and how long it takes to come to a stop at its end.
struct Run {
    at: Vec<[f32; 3]>,
    ev: Vec<Ev>,
    long: f32,
}

impl Run {
    /// From rest at its start to rest `len` metres on, over `feats` in order, on the ground `ground` has (a bank's height along it).
    fn new(len: f32, feats: &[Feat], ground: &dyn Fn(f32) -> f32) -> Run {
        let (mut t, mut d, mut v, mut y) = (0.0f32, 0.0f32, 0.0f32, ground(0.0));
        let (mut at, mut ev) = (Vec::new(), Vec::new());
        let pushes = [(0.2f32, 0.5f32, 3.0f32), (0.72, 0.98, RIDE)];
        for (from, until, _) in pushes {
            ev.push(Ev::Push(from, until, 0.0, 0.0));
        }
        let mut next = 0usize;
        // In the air: from when, from what height, how fast up, and onto what (a pad's height, or the ground).
        let mut air: Option<(f32, f32, f32, Option<f32>)> = None;
        let mut on_pad: Option<(f32, f32, f32)> = None;
        let mut stopping: Option<(f32, f32, f32)> = None;
        loop {
            // Speed: pushed up to it, then rolling, then slid to a stop at the end.
            for (i, (from, until, to)) in pushes.iter().enumerate() {
                if (*from..*until).contains(&t) {
                    let was = if i == 0 { 0.0 } else { pushes[i - 1].2 };
                    v = (v + (to - was) / (until - from) * DT).min(*to);
                }
            }
            if stopping.is_none() && d >= len - 1.5 && air.is_none() && on_pad.is_none() {
                stopping = Some((t, d, v));
            }
            if let Some((t0, d0, v0)) = stopping {
                let rest = (len - d0).max(0.1);
                let a = v0 * v0 / (2.0 * rest);
                let s = t - t0;
                v = (v0 - a * s).max(0.0);
                d = (d0 + v0 * s - 0.5 * a * s * s).min(len);
                if v <= 0.0 || d >= len - 1e-3 {
                    ev.push(Ev::Stop(t0, t));
                    at.push([len, ground(len), 0.0]);
                    break;
                }
            } else {
                d += v * DT;
            }
            // What's next: popped for it when it's that far ahead.
            if air.is_none()
                && on_pad.is_none()
                && let Some(f) = feats.get(next)
            {
                match *f {
                    Feat::Over(c) if d >= c - v * 0.29 => {
                        air = Some((t, y, 2.8, None));
                        next += 1;
                    }
                    Feat::Pad(d0, _, h) if d >= d0 + 0.3 - v * 0.34 => {
                        air = Some((t, y, 2.2, Some(h)));
                        next += 1;
                    }
                    Feat::Off(c) if d >= c => {
                        air = Some((t, y, 2.3, None));
                        next += 1;
                    }
                    _ => {}
                }
            }
            if let Some((t0, y0, up, onto)) = air {
                let s = t - t0;
                let h = y0 + up * s - 0.5 * FALL * s * s;
                let floor = onto.unwrap_or_else(|| ground(d));
                if s > 0.12 && h <= floor && up - FALL * s < 0.0 {
                    y = floor;
                    ev.push(Ev::Air(t0, t));
                    air = None;
                    if onto.is_some()
                        && let Some(Feat::Pad(_, d1, h)) = feats.get(next - 1).copied()
                    {
                        on_pad = Some((t, d1, h));
                    }
                } else {
                    y = h;
                }
            } else if let Some((t0, d1, h)) = on_pad {
                y = h;
                if d >= d1 - 0.15 {
                    ev.push(Ev::Manual(t0 + 0.1, t));
                    air = Some((t, h, 1.5, None));
                    on_pad = None;
                }
            } else {
                y = ground(d);
            }
            at.push([d, y, v]);
            t += DT;
            if t > 60.0 {
                break;
            }
        }
        // The pushes' places along it.
        let along = |t: f32| at.get((t / DT) as usize).map_or(0.0, |a| a[0]);
        for e in &mut ev {
            if let Ev::Push(a, b, ..) = *e {
                *e = Ev::Push(a, b, along(a), along(b));
            }
        }
        Run { long: at.len() as f32 * DT, at, ev }
    }

    /// How far along, how high and how fast, at `t` into it.
    fn read(&self, t: f32) -> [f32; 3] {
        let f = (t / DT).max(0.0);
        let i = (f as usize).min(self.at.len() - 1);
        let j = (i + 1).min(self.at.len() - 1);
        let u = (f - i as f32).min(1.0);
        std::array::from_fn(|k| self.at[i][k] + (self.at[j][k] - self.at[i][k]) * u)
    }

    /// When it's this far along.
    fn when(&self, d: f32) -> f32 {
        self.at.iter().position(|a| a[0] >= d).map_or(self.long, |i| i as f32 * DT)
    }

    /// The rider's pose at `t` into it (the root at the wheels, going along +x): pushing, popped and landed, on a manual, slid to a
    /// stop; between, rolling, looking where they're going.
    fn pose(&self, t: f32) -> Pose {
        let rolling = ride().with(&[(HEAD_LOOK, -0.8), (CHEST_YAW, -0.15)]);
        let mut p = rolling;
        let mix = |a: Pose, b: Pose, k: f32| a.mix(&b, k * k * (3.0 - 2.0 * k));
        let d = self.read(t)[0];
        for e in &self.ev {
            match *e {
                Ev::Push(a, b, d0, d1) if t > a - 0.14 && t < b + 0.2 => {
                    let far = d1 - d0;
                    let (down, up) = push_from_to(far);
                    p = if t < a {
                        mix(rolling, pushing(1.0, [down, 0.16], 1.0), (t - a + 0.14) / 0.14)
                    } else if t < b {
                        pushing(1.0, [down - (d - d0), 0.0], 1.0 - 2.0 * (t - a) / (b - a))
                    } else {
                        mix(pushing(1.0, [up, 0.2], -1.0), rolling, (t - b) / 0.2)
                    };
                }
                Ev::Air(a, b) if t > a - 0.24 && t < b + 0.45 => {
                    let keys = [(a - 0.24, rolling), (a - 0.08, crouch()), (a, pop()), (a + 0.14, tuck(0.24)), (b - 0.12, reach()), (b, touch()), (b + 0.1, squat()), (b + 0.45, rolling)];
                    p = keyed(&keys, t);
                }
                Ev::Manual(a, b) if t > a - 0.05 && t < b + 0.05 => {
                    let manual = about(ride(), -super::rig::AXLE, 0.0).with(&[(B_PITCH, 0.27), (HIP_X, -0.25), (HIP_Y, 0.74), (CHEST_PITCH, 0.3), (CHEST_ROLL, 0.12), (KNEES, 0.9), (HEAD_LOOK, -0.6)]).arms(0.1, 1.35, 0.25);
                    let k = within(t, a, b, 0.12);
                    let w = moves::wobble(t);
                    p = mix(p, manual.plus(&[(B_PITCH, 0.05 * w), (A0 + RAISE, 0.3 * w), (A1 + RAISE, -0.3 * w)]), k);
                }
                Ev::Stop(a, b) if t > a - 0.1 => {
                    let low = squat().with(&[(HIP_Y, 0.6), (CHEST_PITCH, 0.4), (HIP_X, -0.08)]).arms(0.5, 0.7, 0.5);
                    p = mix(p, low, within(t, a - 0.1, b + 0.5, 0.25));
                }
                _ => {}
            }
        }
        p
    }
}

const A0: usize = ARM[0];
const A1: usize = ARM[1];

/// The pose a list of keys has at `t`, each reached slow in and out from the one before.
fn keyed(keys: &[(f32, Pose)], t: f32) -> Pose {
    if t <= keys[0].0 {
        return keys[0].1;
    }
    for w in keys.windows(2) {
        let ((a, pa), (b, pb)) = (w[0], w[1]);
        if t < b {
            let u = ((t - a) / (b - a).max(1e-4)).clamp(0.0, 1.0);
            return pa.mix(&pb, u * u * (3.0 - 2.0 * u));
        }
    }
    keys[keys.len() - 1].1
}

/// The band's runs: the first rider's, out (left to right, over a cone, along the pad and over the other cone) and back; the second
/// rider's, along their lane; and in a turn where they meet, each rider's run up to it and on from where they came down.
struct Band {
    out_a: Run,
    back_a: Run,
    b: Run,
    /// The first rider's run in from the right to where they meet; the second's from the left.
    to_meet_a: Run,
    to_meet_b: Run,
    /// After: each from where they came down to their end.
    on_a: Run,
    on_b: Run,
}

static BAND_RUNS: LazyLock<Band> = LazyLock::new(|| {
    let flat = |_: f32| 0.0;
    let len = X1 - X0;
    let out_a = Run::new(len, &[Feat::Pad(PAD_X.0 - X0, PAD_X.1 - X0, PAD_HIGH), Feat::Over(CONES[1] - X0)], &flat);
    let back_a = Run::new(len, &[Feat::Over(X1 - CONES[1]), Feat::Pad(X1 - PAD_X.1, X1 - PAD_X.0, PAD_HIGH)], &flat);
    let b = Run::new(len, &[Feat::Over(len * 0.42)], &flat);
    let to_meet_a = Run::new(len, &[Feat::Over(X1 - CONES[1])], &flat);
    let to_meet_b = Run::new(len, &[], &flat);
    let on_a = Run::new((MEET + 0.4 - CRASHED[0]) - X0, &[], &flat);
    let on_b = Run::new(X1 - (MEET - 0.4 + CRASHED[0]), &[], &flat);
    Band { out_a, back_a, b, to_meet_a, to_meet_b, on_a, on_b }
});

/// A hash, for dealing.
fn deal(k: &[i64]) -> u32 {
    super::super::hash(k)
}

fn unit(k: &[i64]) -> f32 {
    (deal(k) % 1000) as f32 / 1000.0
}

/// Somebody in the park at a moment: their pose, the space it's in, their suit and board; and whether they're riding (their board
/// drawn, and a shadow under them).
pub(super) struct Body {
    pub pose: Pose,
    pub xf: Xf,
    pub suit: Rgb,
    pub board: Option<Rgb>,
    /// Whether they're running into somebody, or being run into, just now: the only time two bodies may meet (for the tests).
    #[cfg_attr(not(test), allow(dead_code))]
    pub hit: bool,
}

impl Body {
    /// Where their hips are.
    #[cfg(test)]
    pub(super) fn hips(&self) -> V3 {
        self.xf.pt(Rig::of(&self.pose).pelvis.t)
    }
}

thread_local! {
    /// Whether the band's rider last placed is in the moment of running into the other.
    static HIT_NOW: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Where a rider is in the band's turn: rest at an end, a run, the crash. The pose and the space it's in.
fn on_band(rider: usize, t: f32, calm: &dyn Fn(f32, f32) -> bool) -> (Pose, Xf) {
    let runs = &*BAND_RUNS;
    let j = (t / PAIR).floor() as i64;
    let jj = j.rem_euclid((3600.0 / PAIR) as i64);
    let into = t - j as f32 * PAIR;
    let half = PAIR / 2.0;
    // Where each is at rest between runs, and which way they face there (toward where they go next).
    let lane = |r: usize| if r == 0 { BAND } else { LANE_B };
    let rest = |r: usize, at_x: f32, from: f32, to: f32, s: f32, long: f32| {
        // A slow pivot round to face the way back, a while into the rest.
        let h = from + (to - from) * smooth(((s - long * 0.3) / 0.8).clamp(0.0, 1.0));
        let p = ride().with(&[(HEAD_LOOK, 0.2 * (s * 0.7 + r as f32).sin())]);
        (p, Xf::at([at_x, 0.0, lane(r)]).then(Xf::ry(h)))
    };
    // A quiet turn: nobody rides it.
    if calm(j as f32 * PAIR, (j + 1) as f32 * PAIR) {
        let (x, h) = if rider == 0 { (X0, 0.0) } else { (X1, PI) };
        return rest(rider, x, h, h, 0.0, 1.0);
    }
    let crash = deal(&[jj, 5, 77]).is_multiple_of(4);
    // Each half: who goes which way, from when.
    let (out, s) = if into < half { (true, into) } else { (false, into - half) };
    // The first rider goes right in the first half, left in the second; the second rider the other way.
    let right = (rider == 0) == out;
    let wait = 0.5 + 1.5 * unit(&[jj, out as i64, rider as i64, 78]);
    if !out && crash {
        return crashing(rider, s, jj, &rest);
    }
    let run = match (rider, out) {
        (0, true) => &runs.out_a,
        (0, false) => &runs.back_a,
        _ => &runs.b,
    };
    let (from_x, to_x, h0, h1) = if right { (X0, X1, 0.0, PI) } else { (X1, X0, PI, 0.0) };
    if s < wait {
        // Waiting to go, facing the way they'll go (turned round at the end of the last run).
        return rest(rider, from_x, h0 + PI, h0, s + 2.0, 1.0);
    }
    let r = s - wait;
    if r >= run.long {
        return rest(rider, to_x, h0, h1, r - run.long, half - wait - run.long);
    }
    let [d, y, _] = run.read(r);
    let x = if right { X0 + d } else { X1 - d };
    // Never the same line twice: each pass bows a little off the lane, one way or the other, by how much dealt (the first rider
    // only a little, over the pad), back on it at each end; turned along the bow.
    // (The second rider's bows only away from the first's lane, a metre over.)
    let k = unit(&[jj, out as i64, rider as i64, 80]);
    let bow = if rider == 0 { 0.12 * (2.0 * k - 1.0) } else { -0.45 * k };
    let len = run.at.last().map_or(1.0, |a| a[0]).max(1e-3);
    let u = (d / len).clamp(0.0, 1.0);
    let z = lane(rider) + bow * (PI * u).sin();
    let slope = bow * PI / len * (PI * u).cos();
    let h0 = h0 + if right { -slope.atan() } else { slope.atan() };
    let mut p = run.pose(r);
    // The second rider looks across at the first as they pass.
    if rider == 1 {
        p.0[HEAD_LOOK] += 0.6 * within(r, run.long * 0.3, run.long * 0.6, 0.3);
    }
    (p, Xf::at([x, y, z]).then(Xf::ry(h0)))
}

fn smooth(u: f32) -> f32 {
    u * u * (3.0 - 2.0 * u)
}

/// A turn back where they meet: the first rider in from the right on their lane, the second from the left, on to the first's lane
/// as they come; they run into each other at `MEET`, both go down, get up, and ride on to their ends past each other.
fn crashing(rider: usize, s: f32, jj: i64, rest: &dyn Fn(usize, f32, f32, f32, f32, f32) -> (Pose, Xf)) -> (Pose, Xf) {
    let runs = &*BAND_RUNS;
    let (to_meet, on) = if rider == 0 { (&runs.to_meet_a, &runs.on_a) } else { (&runs.to_meet_b, &runs.on_b) };
    // Each one's middle when they meet, and how far that is along their run in.
    let (meet_a, meet_b) = (MEET + 0.4, MEET - 0.4);
    let (ta, tb) = (runs.to_meet_a.when(X1 - meet_a), runs.to_meet_b.when(meet_b - X0));
    let base = 0.5 + 0.8 * unit(&[jj, 79]);
    // Both there at once.
    let hit = base + ta.max(tb);
    let wait = if rider == 0 { hit - ta } else { hit - tb };
    let (from_x, h) = if rider == 0 { (X1, PI) } else { (X0, 0.0) };
    // Where the second rider's lane is at `x`: theirs until past the pad, then a swerve onto the first rider's (not looking).
    let lane_b = |x: f32| BAND + (LANE_B - BAND) * smooth(((meet_b - 0.2 - x) / 1.2).clamp(0.0, 1.0));
    if s < wait {
        return rest(rider, from_x, h + PI, h, s + 2.0, 1.0);
    }
    let r = s - wait;
    let lead = 0.15;
    if r < hit - wait - lead {
        let [d, y, _] = to_meet.read(r);
        let x = if rider == 0 { X1 - d } else { X0 + d };
        let z = if rider == 0 { BAND } else { lane_b(x) };
        return (to_meet.pose(r), Xf::at([x, y, z]).then(Xf::ry(h)));
    }
    // The crash, in the space of where they meet, going their way.
    let at = if rider == 0 { meet_a } else { meet_b };
    let c = s - hit + CRASH_AT;
    let space = Xf::at([at, 0.0, BAND]).then(Xf::ry(h));
    if c < CRASH.len {
        let mut p = CRASH.pose(c);
        if c < CRASH_AT {
            p.0[ROOT_X] -= RIDE * (CRASH_AT - c);
        }
        HIT_NOW.set((CRASH_AT - 0.3..CRASH_AT + 1.2).contains(&c));
        return (p, space);
    }
    // On to their end from where they came down, and turned round there to wait.
    let r = c - CRASH.len;
    let start = space.pt([CRASHED[0], 0.0, CRASHED[1]]);
    let end_lane = if rider == 0 { BAND } else { LANE_B };
    let to_x = if rider == 0 { X0 } else { X1 };
    if r >= on.long {
        return rest(rider, to_x, h, h + PI, r - on.long, 8.0);
    }
    let [d, y, _] = on.read(r);
    let x = if rider == 0 { start[0] - d } else { start[0] + d };
    // Back onto their own lane over the last two metres.
    let u = smooth((1.0 - (to_x - x).abs() / 2.0).clamp(0.0, 1.0));
    let z = start[2] + (end_lane - start[2]) * u;
    (on.pose(r), Xf::at([x, y, z]).then(Xf::ry(h)))
}

/// The funbox's height along its rider's way (d along it from its start, going `forward`).
fn box_ground(u: f32) -> f32 {
    let (top, high, bank) = (1.8f32, 0.62f32, 0.62f32 * 2.6);
    let a = u.abs();
    if a <= top {
        high
    } else if a <= top + bank {
        high * (1.0 - (a - top) / bank)
    } else {
        0.0
    }
}

struct BoxRuns {
    forward: Run,
    back: Run,
}

static BOX_RUNS: LazyLock<BoxRuns> = LazyLock::new(|| {
    let len = BOX_ENDS.1 - BOX_ENDS.0;
    let forward = Run::new(len, &[Feat::Off(1.55 - BOX_ENDS.0)], &|d| box_ground(BOX_ENDS.0 + d));
    let back = Run::new(len, &[Feat::Off(BOX_ENDS.1 + 1.55)], &|d| box_ground(BOX_ENDS.1 - d));
    BoxRuns { forward, back }
});

/// The funbox's rider at `t`: over it one way, a rest, and back.
fn on_box(t: f32, calm: &dyn Fn(f32, f32) -> bool) -> (Pose, Xf) {
    let runs = &*BOX_RUNS;
    let j = (t / BOX_PAIR).floor() as i64;
    let jj = j.rem_euclid((3600.0 / BOX_PAIR) as i64);
    let into = t - j as f32 * BOX_PAIR;
    let half = BOX_PAIR / 2.0;
    let dir = park::dir(BOX_H);
    let place = |u: f32, y: f32, h: f32, tilt: f32| Xf::at([BOX_AT[0] + dir[0] * u, y, BOX_AT[1] + dir[1] * u]).then(Xf::ry(h)).then(Xf::rz(tilt));
    let resting = |u: f32, h: f32, s: f32| (ride().with(&[(HEAD_LOOK, 0.25 * (s * 0.6).sin())]), place(u, 0.0, h, 0.0));
    if calm(j as f32 * BOX_PAIR, (j + 1) as f32 * BOX_PAIR) {
        return resting(BOX_ENDS.0, BOX_H, 0.0);
    }
    let (forward, s) = if into < half { (true, into) } else { (false, into - half) };
    let run = if forward { &runs.forward } else { &runs.back };
    let wait = 0.6 + 2.0 * unit(&[jj, forward as i64, 81]);
    let (from, to, h) = if forward { (BOX_ENDS.0, BOX_ENDS.1, BOX_H) } else { (BOX_ENDS.1, BOX_ENDS.0, BOX_H + PI) };
    if s < wait {
        return resting(from, h, s);
    }
    let r = s - wait;
    if r >= run.long {
        // At the end, turned round to go back.
        let k = smooth(((r - run.long - 1.0) / 0.8).clamp(0.0, 1.0));
        return resting(to, h + PI * k, r);
    }
    let [d, y, _] = run.read(r);
    let u = if forward { from + d } else { from - d };
    let g = |d: f32| box_ground(if forward { from + d } else { from - d });
    // On the ground, tipped as it is under the wheels; in the air, level.
    let on_ground = (y - g(d)).abs() < 0.02;
    let tilt = if on_ground { ((g(d + 0.08) - g(d - 0.08)) / 0.16).atan() } else { 0.0 };
    (run.pose(r), place(u, y, h, tilt))
}

/// The bowl's two riders at `t`: round it half a turn apart, carving up toward the coping and back down as they go.
fn in_bowl(rider: usize, t: f32) -> (Pose, Xf) {
    let w = RIDE / 4.3;
    let a = w * t + rider as f32 * PI;
    let r = 4.3 + 0.55 * (a * 2.0).sin();
    let y = ((r - 3.6) / (4.5 - 3.6)).clamp(0.0, 1.0) * 0.44 + 0.18;
    let bank = 0.25 + 0.35 * ((r - 3.7) / 1.1).clamp(0.0, 1.0);
    let p = [BOWL[0] + a.cos() * r, y, BOWL[2] + a.sin() * r];
    // Going round (a growing): along the tangent; leant into the wall, toward the middle.
    let heading = (-a.cos()).atan2(-a.sin());
    let pose = ride().with(&[(HEAD_LOOK, -0.7), (HIP_Y, 0.68), (KNEES, 0.75), (CHEST_PITCH, 0.3)]).arms(0.25, 0.8, 0.45);
    (pose, Xf::at(p).then(Xf::ry(heading)).then(Xf::rx(-bank)))
}

/// Who's watching: where, which way they face, sat (on what height) or stood, and in what suit; and what they cheer.
#[derive(Clone, Copy)]
enum Cheers {
    Vert,
    Him,
    Nobody,
    /// Not watching at all: a local, about their own business (life.rs's signs of life).
    Local(Act),
}

/// What a local's doing: eating, a bite now and then; talking, a hand going; on their phone, looking up now and then; waiting
/// for the porta-pod, from foot to foot; selling hot dogs, hands on the cart.
#[derive(Clone, Copy)]
enum Act {
    Eat,
    Talk,
    Phone,
    Wait,
    Vend,
}

const WATCHERS: [(V3, f32, Option<f32>, usize, Cheers); 12] = [
    ([-12.9, 4.5, 26.0], -FRAC_PI_2 - 0.3, None, 0, Cheers::Vert),
    ([-12.8, 4.5, 36.2], -FRAC_PI_2 + 0.3, None, 2, Cheers::Vert),
    ([-29.2, 4.5, 35.8], FRAC_PI_2 - 0.3, None, 4, Cheers::Vert),
    ([-3.0, 0.0, 3.82], -0.25, Some(LEDGE_TOP), 1, Cheers::Him),
    ([BENCH[0] + 0.4, 0.0, BENCH[2] + 0.02], -0.4, Some(0.46), 5, Cheers::Nobody),
    ([-4.4, 0.0, 25.7], PI, None, 6, Cheers::Nobody),
    ([-11.4, 0.0, 22.28], 0.2, Some(0.45), 7, Cheers::Nobody),
    // The locals: across the first picnic table, talking to whoever's there; at the second, eating; outside the porta-pod,
    // waiting; by the cart on their phone; and the cart's own.
    ([-11.74, 0.0, 23.71], 0.2 + PI, Some(0.45), 3, Cheers::Local(Act::Talk)),
    ([-8.47, 0.0, 23.68], -0.1, Some(0.45), 0, Cheers::Local(Act::Eat)),
    ([-9.45, 0.0, 29.55], 2.56, None, 5, Cheers::Local(Act::Wait)),
    ([2.5, 0.0, 32.2], 0.35, None, 1, Cheers::Local(Act::Phone)),
    ([4.28, 0.0, 34.25], 0.15, None, 4, Cheers::Local(Act::Vend)),
];

/// A local's pose at `t`, doing `act`: `p` (as `watching` has them, sat or stood) with what they're doing on it.
fn doing(p: Pose, act: Act, t: f32, seed: usize) -> Pose {
    let s = seed as f32 * 1.3;
    // Now and then, for a moment: `every` seconds apart, `long` of it, eased in and out.
    let now_and_then = |every: f32, long: f32| {
        let u = (t + s * 2.9).rem_euclid(every);
        within(u, 0.0, long, 0.3)
    };
    match act {
        Act::Eat => {
            let bite = now_and_then(5.0, 1.4);
            p.arm(1, 0.7 + 0.45 * bite, 0.25, 1.0 + 1.3 * bite).arm(0, 0.6, 0.3, 1.2).with(&[(HEAD_NOD, 0.12 - 0.1 * bite), (HEAD_LOOK, 0.0)])
        }
        Act::Talk => p.arm(0, 0.6 + 0.25 * (t * 2.1 + s).sin(), 0.35, 1.3 + 0.35 * (t * 3.3 + s).sin()).with(&[(HEAD_NOD, 0.08 * (t * 2.7 + s).sin()), (HEAD_LOOK, 0.1 * (t * 0.6).sin())]),
        Act::Phone => {
            let up = now_and_then(9.0, 1.6);
            p.arms(0.85, 0.12, 2.0).with(&[(HEAD_NOD, 0.5 * (1.0 - up)), (HEAD_LOOK, 0.5 * up * (t * 0.3 + s).sin())])
        }
        Act::Wait => p.arms(0.45, 0.18, 1.7).with(&[(HIP_X, 0.06 * (t * 3.1 + s).sin()), (HIP_ROLL, 0.08 * (t * 3.1 + s).sin()), (HEAD_LOOK, 0.25 * (t * 0.8).sin()), (HEAD_NOD, 0.1)]),
        Act::Vend => p.arms(0.75, 0.15, 0.85).with(&[(HEAD_LOOK, 0.45 * (t * 0.35 + s).sin()), (HEAD_NOD, 0.15)]),
    }
}

/// A watcher's pose at `t`, cheering `k` of the way: stood with their weight going from leg to leg and a look round, or sat; arms
/// up and a hop for a cheer.
fn watching(sat: Option<f32>, t: f32, seed: usize, k: f32, him: bool) -> Pose {
    let s = seed as f32;
    let free = grounded(ride().with(&[(HIP_X, 0.0), (HIP_Y, 0.735), (CHEST_PITCH, 0.0), (HEAD_NOD, 0.0), (KNEES, 0.4), (FOOT[1] + TOES, 0.0), (ROOT_PIVOT, 0.0)]));
    let look = 0.35 * (t * 0.45 + s * 1.7).sin();
    let mut p = match sat {
        Some(seat) => free.with(&[(HIP_Y, seat + 0.14), (HIP_Z, 0.12), (HIP_PITCH, -0.1), (CHEST_PITCH, 0.25), (KNEES, 0.5), (HEAD_LOOK, look)]).foot(0, [-0.18, 0.0, -0.42]).foot(1, [0.18, 0.0, -0.38]).arms(0.6, 0.3, 0.9),
        None => free.with(&[(HIP_X, 0.03 * (t * 0.9 + s).sin()), (HIP_ROLL, 0.05 * (t * 0.9 + s).sin()), (HEAD_LOOK, look)]).arms(0.05, 0.14, 0.3),
    };
    if k > 0.0 {
        let pump = (t * 9.0).sin() * 0.15;
        let up = if him {
            // One fist up, for him.
            p.arm(1, 0.3, 2.5 + pump, 0.6).with(&[(HEAD_NOD, -0.15)])
        } else {
            p.arm(0, 0.2, 2.7 + pump, 0.3).arm(1, 0.2, 2.7 - pump, 0.3).with(&[(HEAD_NOD, -0.25), (ROOT_Y, if sat.is_none() { 0.06 * (t * 9.0).sin().abs() } else { 0.0 })])
        };
        p = p.mix(&up, k);
    }
    p
}

/// Far off, past the road: people walking along the far curb, small and few.
fn walkers(t: f32, eye: V3, seen: &dyn Fn(V3, f32) -> bool, out: &mut Mesh) {
    for k in 0..6i64 {
        let speed = 1.1 + 0.4 * unit(&[k, 84]);
        let span = 120.0;
        let way = if k % 2 == 0 { 1.0 } else { -1.0 };
        let x = ((t * speed + unit(&[k, 85]) * span).rem_euclid(span) - span / 2.0) * way;
        // Along the sidewalks: the far one, past the strip's shops, going one way and the other; and the near one, by the park.
        let z = if k < 4 { park::ROAD_FAR + 1.4 + 1.1 * (k % 2) as f32 } else { park::ROAD_NEAR - 2.7 + 1.1 * (k % 2) as f32 };
        let at = [x, 0.0, z];
        if !seen([x, 0.9, z], 1.0) {
            continue;
        }
        let suit = SUITS[(k as usize) % SUITS.len()];
        // On the card, whole, walking (`moves::walking`, a step each 0.62 m); on a set, a few boxes.
        if super::super::fine::fine() {
            let along = t * speed + unit(&[k, 85]) * span;
            let body = Body { pose: moves::walking(along / 0.62), xf: Xf::at(at).then(Xf::ry(-FRAC_PI_2 * way)), suit, board: None, hit: false };
            draw(&body, eye, seen, out);
            continue;
        }
        let step = (t * speed * 2.6 + k as f32).sin() * 0.18;
        let body = |lo: V3, hi: V3, c: Rgb, out: &mut Mesh| out.extend(cube([at[0] + lo[0], lo[1], at[2] + lo[2]], [at[0] + hi[0], hi[1], at[2] + hi[2]], all(color(c)), false));
        body([-0.22, 0.75, -0.16], [0.22, 1.4, 0.16], suit, out);
        body([-0.18, 1.4, -0.18], [0.18, 1.78, 0.18], suit, out);
        body([-0.15 + step, 0.0, -0.08], [-0.03 + step, 0.75, 0.08], suit, out);
        body([0.03 - step, 0.0, -0.08], [0.15 - step, 0.75, 0.08], suit, out);
        out.extend(cube([at[0] - 0.13, 1.5, at[2] - 0.185], [at[0] + 0.13, 1.68, at[2] - 0.18], super::super::solid::only(Side::Front, color([210, 170, 60])), false));
    }
}

/// Everybody here at `t` (seconds into the hour), but who runs into him: the band's two, the funbox's, the bowl's two, and who's
/// watching. `calm` says whether he's being run into between two moments; `cheer` how much he's just landed something.
pub(super) fn bodies(t: f32, calm: &dyn Fn(f32, f32) -> bool, cheer: f32) -> Vec<Body> {
    let mut all = Vec::new();
    for rider in 0..2 {
        HIT_NOW.set(false);
        let (pose, xf) = on_band(rider, t, calm);
        all.push(Body { pose, xf, suit: SUITS[rider], board: Some(BOARDS[rider]), hit: HIT_NOW.get() });
    }
    let (pose, xf) = on_box(t, calm);
    all.push(Body { pose, xf, suit: SUITS[2], board: Some(BOARDS[2]), hit: false });
    for rider in 0..2 {
        let (pose, xf) = in_bowl(rider, t);
        all.push(Body { pose, xf, suit: SUITS[3 + rider], board: Some(BOARDS[(3 + rider) % BOARDS.len()]), hit: false });
    }
    let vert = super::crew::cheer(t);
    for (i, (at, h, sat, suit, cheers)) in WATCHERS.iter().enumerate() {
        let k = match cheers {
            Cheers::Vert => vert,
            Cheers::Him => cheer,
            Cheers::Nobody | Cheers::Local(_) => 0.0,
        };
        let mut pose = watching(*sat, t, i, k, matches!(cheers, Cheers::Him));
        if let Cheers::Local(act) = cheers {
            pose = doing(pose, *act, t, i);
        }
        all.push(Body { pose, xf: Xf::at(*at).then(Xf::ry(*h)), suit: SUITS[*suit], board: None, hit: false });
    }
    all
}

/// The same, drawn onto `out`: only who `seen` says the camera can see something of; and the walkers far off.
pub(super) fn street(t: f32, calm: &dyn Fn(f32, f32) -> bool, cheer: f32, eye: V3, seen: &dyn Fn(V3, f32) -> bool, out: &mut Mesh) {
    for b in bodies(t, calm, cheer) {
        draw(&b, eye, seen, out);
    }
    walkers(t, eye, seen, out);
}

/// How far from the camera somebody's drawn whole: further, a few pixels tall on a set, as a few boxes (`far_off`). The card's
/// picture is big enough to see boxes for what they are anywhere in the park or across the road, so there it's everybody whole.
fn whole() -> f32 {
    if super::super::fine::fine() { f32::INFINITY } else { 20.0 }
}

/// One of them onto `out`, if it can be seen from `eye`: their body and board, and a shadow under a rider on the ground.
pub(super) fn draw(b: &Body, eye: V3, seen: &dyn Fn(V3, f32) -> bool, out: &mut Mesh) {
    let mid = b.xf.pt([0.0, 0.9, 0.0]);
    if !seen(mid, 1.3) {
        return;
    }
    let rig = Rig::of(&b.pose);
    let mut m: Mesh = Vec::new();
    let far = (mid[0] - eye[0]).hypot(mid[2] - eye[2]) > whole();
    match b.board {
        _ if far => far_off(&rig, b, &mut m),
        Some(under) => rig.body_in(&mut m, b.suit, under),
        None => rig.figure_in(&mut m, b.suit),
    }
    put(&m, &b.xf, out);
    if b.board.is_some() {
        let hips = b.xf.pt(rig.pelvis.t);
        let ground = b.xf.pt([0.0, 0.0, 0.0])[1];
        if ground < 0.05 && hips[1] < 2.2 {
            park::shadow(hips[0], hips[2], 0.5, 0.34, 0.005, out);
        }
    }
}

/// Whether (`x`, `z`) is where somebody here rides or stands: the band's lanes and their ends, the funbox rider's way, the bowl,
/// who's watching on the flat. For whoever else moves about the park, to keep out of (filmer.rs).
pub(super) fn kept_out(x: f32, z: f32) -> bool {
    let band = (X0 - 1.0..X1 + 0.5).contains(&x) && (LANE_B.min(BAND) - 0.7..LANE_B.max(BAND) + 1.3).contains(&z);
    let d = park::dir(BOX_H);
    let (u, v) = ((x - BOX_AT[0]) * d[0] + (z - BOX_AT[1]) * d[1], -(x - BOX_AT[0]) * d[1] + (z - BOX_AT[1]) * d[0]);
    let funbox = (BOX_ENDS.0 - 1.0..BOX_ENDS.1 + 1.0).contains(&u) && v.abs() < 3.4;
    let bowl = (x - BOWL[0]).hypot(z - BOWL[2]) < 6.5;
    let watched = WATCHERS.iter().any(|(at, _, _, _, _)| at[1] < 0.1 && (x - at[0]).hypot(z - at[2]) < 1.0);
    band || funbox || bowl || watched
}

/// Somebody far off, as a few boxes where their hips, chest, helmet, legs and board are: as much as a few pixels show.
fn far_off(rig: &Rig, b: &Body, out: &mut Mesh) {
    put(&cube([-0.23, -0.85, -0.13], [0.23, 0.05, 0.13], all(color(b.suit)), false), &rig.pelvis, out);
    put(&cube([-0.25, 0.0, -0.17], [0.25, 0.6, 0.3], all(color(b.suit)), false), &rig.chest, out);
    put(&cube([-0.21, 0.0, -0.21], [0.21, 0.44, 0.21], super::super::solid::one(Side::Front, color([210, 170, 60]), color(b.suit)), false), &rig.head, out);
    if let Some(under) = b.board {
        put(&cube([-0.4, 0.0, -0.11], [0.4, 0.05, 0.11], all(color(under)), false), &rig.board, out);
    }
}

/// Who runs into him, `t` seconds into his `knocked`: in the space of where they meet.
pub(super) fn collider(t: f32) -> Body {
    let [x, y, z] = moves::MET;
    Body { pose: moves::COLLIDER.pose(t), xf: Xf::at([x, y, z]).then(Xf::ry(moves::MET_HEADING)), suit: SUITS[6], board: Some(BOARDS[0]), hit: (moves::HIT - 0.3..moves::HIT + 1.2).contains(&t) }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "prints"]
    fn street_crashes() {
        for j in 0..40i64 {
            if deal(&[j, 5, 77]).is_multiple_of(4) {
                println!("band crash turn from {} s", j as f32 * PAIR + PAIR / 2.0);
            }
        }
    }

    #[test]
    #[ignore = "prints"]
    fn street_runs() {
        for r in [&BAND_RUNS.out_a, &BAND_RUNS.back_a, &BAND_RUNS.b, &BAND_RUNS.to_meet_a, &BOX_RUNS.forward] {
        println!("{:?}", r.ev);
        for k in (0..r.at.len()).step_by(12) {
            println!("{:.2} {:?}", k as f32 * DT, r.at[k]);
        }
        }
    }
}
