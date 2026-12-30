//! How the mice dance: moves by name, each a loop of so many beats, for any mouse at any point of it (`dance`); and a crowd of them, each with
//! its own size, fur, lateness and heart in it (`Dancer`), so that no two are in step unless they mean to be.

use std::f32::consts::{PI, TAU};

use pms_draw::solid::{Rgb, V3};

use crate::feed::motion::ease::{chance, smooth, span};
use crate::mice::paws::*;
use crate::mice::{Detail, FUR, Grip, Leg, Mouse, Prop, Squeak, rest};

/// A dance.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Move {
    /// Down on every beat, and up again.
    Bob,
    /// Two steps left, two steps right, a clap at the end of each.
    Step,
    /// One arm up to the corner of the ceiling, and down across to the other hip.
    Point,
    /// Hands clapped over the head on two and four.
    Clap,
    /// Both arms over the head, from side to side.
    Sway,
    /// The hips one way and the shoulders the other, down and up again.
    Twist,
    /// One joint at a time, each stopping dead: over eight beats it folds at the waist, its arms hang, and it's cranked up again.
    Robot,
    /// Both fists at the ceiling, on every beat.
    Fists,
    /// Straight up and down as high as it goes.
    Pogo,
    /// The head, from the waist, its ears a moment behind it; and round in a ring for the last two beats of eight.
    Bang,
    /// Fists rolled round each other, up on one side and then the other.
    Roll,
    /// Right round on the spot, once every four.
    Spin,
    /// Hands on hips and one foot kicked out at a time.
    Kick,
    /// A pick, up over the shoulder and down on the beat.
    Dig,
    /// A line dance: four counts right with a kick, four left with a kick, heels, stamps, and a quarter turn at the end of sixteen.
    Line,
    /// Its head down and its eyes shut, running on the spot: its feet change places twice a beat, and it slides over and back in eight.
    Shuffle,
    /// A prairie dog's: down, and up with everything it has, its arms and nose at the sky; it comes down on its rump and gets up. Four beats.
    Jump,
    /// A guinea pig's: straight up with a twist, its legs all ways, and down facing somewhere else.
    Popcorn,
    /// A skip for two, arm in arm, once round each other every four beats: the other's 0.9 m to its left, facing the other way, and as late.
    Pair,
    /// Round a ring at a run, leaning in, the middle 1.5 m to its left: fourteen beats from where it stands to there again.
    Pit,
    /// Not dancing.
    Stand,
}

/// Up and down between two beats: 0 on each of them, 1 in the middle.
fn arc(u: f32) -> f32 {
    4.0 * u * (1.0 - u)
}

/// From one pose to the next over the first part of a beat, and past it a little: quick in, and held.
fn hit(u: f32) -> f32 {
    let k = span(u, 0.0, 0.32);
    let over = (k * PI).sin() * 0.22 * k;
    smooth(k) + over
}

/// `poses`, one a beat, each hit and held.
fn through(poses: &[[Paw; 2]], b: f32) -> [Paw; 2] {
    let n = poses.len() as f32;
    let at = b.rem_euclid(n);
    let i = at as usize % poses.len();
    let (from, to, k) = (poses[(i + poses.len() - 1) % poses.len()], poses[i], hit(at.fract()));
    [from[0].toward(to[0], k), from[1].toward(to[1], k)]
}

const POINT_UP: Paw = paw([0.42, 0.98, -0.10], [1.0, -0.2, 0.2], POINT);
const POINT_ACROSS: Paw = paw([-0.08, 0.40, -0.27], DOWNISH, POINT);
const SWING_IN: Paw = paw([0.10, 0.44, -0.26], DOWNISH, FIST);
const SWING_OUT: Paw = paw([0.44, 0.44, -0.10], [0.5, -1.0, 0.3], FIST);
const BENT_UP: Paw = paw([0.44, 0.82, -0.08], [1.0, -0.6, 0.0], FLAT);
const BENT_DOWN: Paw = paw([0.46, 0.38, -0.08], [1.0, 0.6, 0.0], FLAT);
const OVER_LEFT: [Paw; 2] = [paw([0.46, 0.90, -0.08], [1.0, 0.0, 0.0], OPEN), paw([0.06, 0.98, -0.10], [1.0, 0.0, 0.0], OPEN)];
const OVER_RIGHT: [Paw; 2] = [paw([0.06, 0.98, -0.10], [1.0, 0.0, 0.0], OPEN), paw([0.46, 0.90, -0.08], [1.0, 0.0, 0.0], OPEN)];
const CLAP_HIGH: Paw = paw([0.03, 0.97, -0.12], [1.0, 0.2, 0.0], Grip::Palm([-1.0, 0.0, 0.0]));

/// `q`, at rest, moved as `m` has it at beat `b`, with as much heart as `amp` (1, all of it).
pub(super) fn dance(q: &mut Squeak, m: Move, b: f32, amp: f32) {
    let u = b.rem_euclid(1.0);
    let (b2, b4, b8) = (b.rem_euclid(2.0), b.rem_euclid(4.0), b.rem_euclid(8.0));
    // Everybody's down on the beat, their ears a little behind.
    let down = (-u * 6.0).exp() + smooth(span(u, 0.82, 0.18));
    let bounce = |q: &mut Squeak, k: f32| {
        q.squash = 1.0 - 0.13 * down * k * amp + 0.06 * arc(u) * k * amp;
        q.hop = 0.05 * arc(u) * k * amp;
        q.nod = (-0.16 * down + 0.04) * k * amp;
        q.ears = (0.5 * (TAU * (u - 0.15)).cos() * k * amp).clamp(-1.0, 1.0);
    };
    let side = if b2 < 1.0 { 1.0 } else { -1.0 };
    let mut arms = both(REST);
    let leg = |swing: f32, splay: f32, knee: f32| Leg { swing, splay, knee, tap: 0.0 };
    match m {
        Move::Bob => {
            bounce(q, 1.0);
            arms = through(&[[SWING_IN, SWING_OUT], [SWING_OUT, SWING_IN]], b);
            q.sway = 0.08 * side * hit(u) * amp;
        }
        Move::Step => {
            bounce(q, 0.7);
            // Out for two and back for two.
            let x = if b4 < 2.0 { smooth(b4 / 2.0) } else { 1.0 - smooth((b4 - 2.0) / 2.0) };
            q.at[0] += (x - 0.5) * 0.5 * amp;
            q.legs = if (b as i64).rem_euclid(2) == 0 { [leg(0.1, 0.45 * arc(u), 0.3), leg(0.1, 0.05, 0.3)] } else { [leg(0.1, 0.05, 0.3), leg(0.1, 0.45 * arc(u), 0.3)] };
            arms = through(&[[SWING_OUT, SWING_IN], both(CLAP), [SWING_IN, SWING_OUT], both(CLAP)], b);
            q.list = 0.10 * if b4 < 2.0 { -1.0 } else { 1.0 } * amp;
        }
        Move::Point => {
            bounce(q, 0.6);
            arms = through(&[[HIPS, POINT_UP], [HIPS, POINT_ACROSS]], b);
            let up = if b2 < 1.0 { hit(u) } else { 1.0 - hit(u) };
            q.sway = (-0.20 + 0.36 * up) * amp;
            q.twist = (0.35 - 0.60 * up) * amp;
            q.yaw = (0.3 - 0.8 * up) * amp;
            q.nod += (0.35 * up - 0.12) * amp;
            q.legs = [leg(0.1, 0.30, 0.10), leg(0.15, 0.22, 0.35 + 0.3 * up)];
        }
        Move::Clap => {
            bounce(q, 0.8);
            arms = through(&[both(UP_OPEN), both(CLAP_HIGH)], b);
        }
        Move::Sway => {
            bounce(q, 0.35);
            let k = 0.5 + 0.5 * (b * PI / 2.0).sin();
            arms = [OVER_LEFT[0].toward(OVER_RIGHT[0], k), OVER_LEFT[1].toward(OVER_RIGHT[1], k)];
            q.sway = 0.30 * (0.5 - k) * 2.0 * amp;
            q.tilt = q.sway * 0.8;
        }
        Move::Twist => {
            let low = 0.5 - 0.5 * (b8 * TAU / 8.0).cos();
            let t = (b * TAU).sin();
            q.twist = 0.55 * t * amp;
            q.facing += -0.30 * t * amp;
            q.squash = 1.0 - 0.20 * low * amp;
            q.bend = 0.05 + 0.25 * low * amp;
            q.legs = [leg(0.25, 0.12, 0.35 + 0.5 * low), leg(0.25, 0.12, 0.35 + 0.5 * low)];
            arms = [SWING_IN.toward(SWING_OUT, 0.5 + 0.5 * t), SWING_IN.toward(SWING_OUT, 0.5 - 0.5 * t)];
            q.ears = 0.5 * t;
        }
        Move::Robot => {
            // Each beat's half does one thing, and stops dead: a motor's, so it shakes a little as it stops.
            const HANG: Paw = paw([0.30, 0.30, -0.22], [1.0, 0.0, 0.6], FLAT);
            const AHEAD: Paw = paw([0.26, 0.56, -0.36], DOWNISH, FLAT);
            let (step, v) = ((b * 2.0).floor() as i64, (b * 2.0).rem_euclid(1.0));
            let k = smooth(span(v, 0.0, 0.20));
            let shake = if v > 0.20 { (-(v - 0.20) * 11.0).exp() * ((v - 0.20) * 42.0).cos() } else { 0.0 };
            // Its arms; its head round, its shoulders, all of it, and how far it's folded.
            let at = |s: i64| -> ([Paw; 2], [f32; 4]) {
                match s.rem_euclid(16) {
                    0 => ([BENT_UP, BENT_DOWN], [0.0, 0.0, 0.0, 0.0]),
                    1 => ([BENT_UP, BENT_DOWN], [0.8, 0.0, 0.0, 0.0]),
                    2 => ([BENT_DOWN, BENT_UP], [0.8, 0.0, 0.0, 0.0]),
                    3 => ([BENT_DOWN, BENT_UP], [0.0, 0.0, 0.7, 0.0]),
                    4 => ([BENT_DOWN, BENT_UP], [0.0, 0.0, -0.7, 0.0]),
                    5 => ([BENT_UP, BENT_UP], [0.0, 0.0, -0.7, 0.0]),
                    6 => ([BENT_UP, BENT_UP], [-0.8, 0.0, 0.0, 0.0]),
                    7 => ([BENT_DOWN, BENT_DOWN], [0.0, 0.0, 0.0, 0.0]),
                    // Its spring's run down. Its arms hang, and swing as it's turned.
                    8 => ([HANG, HANG], [0.0, 0.0, 0.0, 0.62]),
                    9 => ([HANG, HANG], [0.0, 0.5, 0.0, 0.62]),
                    10 => ([HANG, HANG], [0.0, -0.5, 0.0, 0.62]),
                    11 => ([HANG, HANG], [0.0, 0.0, 0.0, 0.62]),
                    // Up again, a tooth of the wheel at a time.
                    12 => ([HANG, HANG], [0.0, 0.0, 0.0, 0.40]),
                    13 => ([AHEAD, HANG], [0.0, 0.0, 0.0, 0.18]),
                    14 => ([AHEAD, AHEAD], [0.0, 0.0, 0.0, 0.0]),
                    _ => ([BENT_UP, BENT_UP], [0.0, 0.0, 0.0, -0.10]),
                }
            };
            let (was, is) = (at(step - 1), at(step));
            let go: [f32; 4] = std::array::from_fn(|i| was.1[i] + (is.1[i] - was.1[i]) * (k + 0.10 * shake));
            arms = [was.0[0].toward(is.0[0], k), was.0[1].toward(is.0[1], k)];
            for a in &mut arms {
                a.h[1] += 0.012 * shake;
            }
            (q.yaw, q.twist, q.bend) = (go[0], go[1], go[3]);
            // All of it's on a turntable, which goes at one speed.
            q.facing += (was.1[2] + (is.1[2] - was.1[2]) * span(v, 0.0, 0.6)) * amp;
            // Its weight goes from one foot to the other, and its knees don't give.
            let foot = |s: i64| if s.rem_euclid(4) < 2 { 1.0 } else { -1.0 };
            q.list = 0.05 * (foot(step - 1) + (foot(step) - foot(step - 1)) * k) * amp;
            q.legs = [leg(0.0, 0.14, 0.0), leg(0.0, 0.14, 0.0)];
            q.nod = 0.35 * go[3];
            q.ears = 1.0;
        }
        Move::Fists => {
            bounce(q, 1.1);
            arms = both(FIST_MID.toward(UP, 0.35 + 0.65 * (1.0 - smooth(span(u, 0.0, 0.5)))));
            q.jaw = 0.5 * down;
        }
        Move::Pogo => {
            q.hop = 0.34 * arc(u) * amp;
            q.squash = 1.0 - 0.22 * down * amp + 0.14 * arc(u) * amp;
            q.ears = if u < 0.5 { -0.8 } else { 0.9 };
            let k = 0.15 * down;
            q.legs = [leg(0.0, 0.1, 0.2 + k), leg(0.0, 0.1, 0.2 + k)];
            q.jaw = 0.6;
        }
        Move::Bang => {
            // From the waist, down on the beat and up past straight; its head a moment behind that, and its ears behind its head.
            let whip = |late: f32| { let v = (b - late).rem_euclid(1.0); (-(v - 0.12).max(0.0) * 5.0).exp().max(smooth(span(v, 0.70, 0.30))) };
            // For the last two of eight it goes round instead, once a beat, and its body with it.
            let round = smooth(span(b8, 5.75, 0.4)) * (1.0 - smooth(span(b8, 7.65, 0.35)));
            let (s, c) = (b * TAU).sin_cos();
            q.bend = (0.74 * whip(0.0) - 0.08) * (1.0 - round) * amp + (0.27 + 0.25 * c) * round * amp;
            q.sway = (0.10 * side * whip(0.0) * (1.0 - round) + 0.30 * s * round) * amp;
            q.nod = (0.95 * whip(0.06) - 0.35) * (1.0 - round) * amp + (0.15 + 0.45 * c) * round * amp;
            q.tilt = 0.34 * s * round * amp;
            q.ears = (0.75 - 1.7 * whip(0.16)) * (1.0 - round) - 0.8 * round;
            q.squash = 1.0 - 0.13 * whip(0.0) * amp;
            q.legs = [leg(0.45, 0.28, 0.40 + 0.25 * whip(0.0)), leg(-0.20, 0.28, 0.20 + 0.25 * whip(0.0))];
            q.jaw = 0.35 * whip(0.0) + 0.5 * round;
            // Horns up with one hand, and a fist down with the other on every beat; the other way about in the next eight.
            let horns = paw([0.38, 0.90, -0.10], [1.0, 0.0, 0.0], Grip::Call).up([0.0, 0.07 * (1.0 - whip(0.04)), 0.0]);
            let fist = SWING_OUT.toward(FIST_MID, 0.8 * (1.0 - whip(0.0)));
            let b16 = b.rem_euclid(16.0);
            let k = smooth(span(b16, 7.4, 0.6)) * (1.0 - smooth(span(b16, 15.4, 0.6)));
            arms = [fist.toward(horns, k), horns.toward(fist, k)];
        }
        Move::Roll => {
            bounce(q, 0.6);
            let a = b * TAU * 2.0;
            let up = if b8 < 4.0 { 0.0 } else { 0.24 };
            let roll = |a: f32| paw([0.02, 0.56 + up + 0.08 * a.sin(), -0.27 + 0.07 * a.cos()], DOWNISH, FIST);
            arms = [roll(a), roll(a + PI)];
            q.sway = 0.16 * if b8 < 4.0 { 1.0 } else { -1.0 } * amp;
            q.squash = 1.0 - 0.10 * (1.0 - up * 4.0) * amp;
        }
        Move::Spin => {
            bounce(q, 0.5);
            let k = smooth(span(b4, 2.0, 1.4));
            q.facing += TAU * k;
            let going = (k * PI).sin();
            arms = [SWING_OUT.toward(LINK, going), SWING_OUT.toward(LINK, going)];
            q.squash += 0.10 * going;
            q.hop += 0.08 * going;
            q.ears = -0.6 * going;
        }
        Move::Kick => {
            bounce(q, 0.8);
            arms = both(HIPS);
            let k = arc(u).max(0.0);
            q.legs = if b2 < 1.0 { [leg(1.0 * k, 0.1, 0.15), leg(0.0, 0.05, 0.25)] } else { [leg(0.0, 0.05, 0.25), leg(1.0 * k, 0.1, 0.15)] };
            q.tip = 0.10 * k;
        }
        Move::Dig => {
            // Up on the off beat, and down as the beat falls.
            let k = if u < 0.5 { smooth(span(u, 0.12, 0.38)) } else { 1.0 - span(u, 0.80, 0.20).powi(2) };
            arms = [PICK_DOWN[0].toward(PICK_UP[0], k), PICK_DOWN[1].toward(PICK_UP[1], k)];
            q.bend = (0.42 * (1.0 - k) + 0.02) * amp;
            q.twist = 0.22 * k * amp;
            q.nod = (-0.20 * (1.0 - k) + 0.12 * k) * amp;
            q.squash = 1.0 - 0.10 * (1.0 - k) * amp;
            q.ears = 0.8 - 1.4 * (1.0 - k);
            q.legs = [leg(0.30, 0.25, 0.35), leg(-0.10, 0.25, 0.15)];
        }
        Move::Line => {
            bounce(q, 0.6);
            let b16 = b.rem_euclid(16.0);
            // Which wall it faces: another quarter of the way round after each sixteen, with a hop.
            let wall = (b / 16.0).floor() + smooth(span(b16, 15.0, 0.8));
            q.facing += wall * PI / 2.0;
            q.hop += 0.16 * arc(span(b16, 15.0, 0.8));
            // Three steps each way, and the fourth's the kick.
            let steps = |k: f32| (k.floor().min(3.0) + smooth(span(k.fract(), 0.0, 0.5)) * if k < 3.0 { 1.0 } else { 0.0 }).min(3.0) / 3.0;
            let x = if b16 < 4.0 { -steps(b16) } else if b16 < 8.0 { steps(b16 - 4.0) - 1.0 } else { 0.0 } * 0.75;
            let (s, c) = q.facing.sin_cos();
            q.at = [q.at[0] + x * c, q.at[1], q.at[2] - x * s];
            let n = b16 as i32;
            let other = leg(0.05, 0.06, 0.22);
            q.legs = match n {
                3 => [leg(1.15 * arc(u), 0.05, 0.12), other],
                7 => [other, leg(1.15 * arc(u), 0.05, 0.12)],
                // Heels out in front, toes up; then behind.
                8 | 10 => [Leg { swing: 0.75, splay: 0.08, knee: 0.05, tap: -0.6 }, other],
                9 | 11 => [other, Leg { swing: 0.75, splay: 0.08, knee: 0.05, tap: -0.6 }],
                12..15 => {
                    let up = leg(0.7 * arc(u), 0.08, 0.2 + 1.2 * arc(u));
                    if n % 2 == 0 { [up, other] } else { [other, up] }
                }
                _ if n % 2 == 0 => [leg(0.1, 0.42 * arc(u), 0.3), leg(0.1, 0.05, 0.3)],
                _ => [leg(0.1, 0.05, 0.3), leg(0.1, 0.42 * arc(u), 0.3)],
            };
            // Thumbs in its belt.
            arms = both(paw([0.19, 0.36, -0.20], [1.0, 0.1, 0.3], FIST));
            q.list = -0.05 * if b16 < 4.0 { 1.0 } else if b16 < 8.0 { -1.0 } else { 0.0 };
        }
        Move::Shuffle => {
            // One foot out in front and the other behind, and the other way about on the half beat.
            let v = (b * 2.0).rem_euclid(1.0);
            let left = (b * 2.0).floor().rem_euclid(2.0) < 1.0;
            let k = hit(v);
            let (ahead, behind) = (leg(1.5 * k - 0.7, 0.10, 0.25 + 1.2 * arc(v)), leg(0.8 - 1.5 * k, 0.10, 0.20 + 0.30 * k));
            q.legs = if left { [ahead, behind] } else { [behind, ahead] };
            q.hop = 0.055 * arc(v) * amp;
            q.squash = 1.0 - 0.10 * (-v * 6.0).exp() * amp;
            // It slides over for four and back for four, turned the way it goes, where its feet are seen; and rocks from foot to foot.
            let over = 0.5 - 0.5 * (b8 * TAU / 8.0).cos();
            let going = (b8 * TAU / 8.0).sin();
            let going = going * (1.5 - 0.5 * going * going);
            q.at[0] += (over - 0.5) * 0.60 * amp;
            q.facing -= 0.85 * going * amp;
            q.list = 0.11 * if left { 1.0 - 2.0 * k } else { 2.0 * k - 1.0 } * amp;
            q.bend = (0.16 + 0.07 * (-v * 6.0).exp()) * amp;
            (q.nod, q.blink) = ((0.36 - 0.18 * arc(v)) * amp, 1.0);
            q.ears = -0.35 + 0.35 * (TAU * (v - 0.2)).cos();
            // Its arms go as its feet do.
            let swing = |k: f32| paw([0.40, 0.36 + 0.14 * k, 0.06 - 0.34 * k], [0.8, -0.6, 0.6], FIST);
            let k = if left { k } else { 1.0 - k };
            arms = [swing(1.0 - k), swing(k)];
        }
        Move::Jump => {
            // Down for a fifth of a beat, a beat and a half in the air, and down on its rump.
            let (low, air) = (span(b4, 0.0, 0.20), span(b4, 0.20, 1.50));
            let (up, sat) = (air > 0.0 && air < 1.0, 1.0 - smooth(span(b4, 2.30, 0.55)));
            let crouch = smooth(span(b4, 3.45, 0.55)) + if b4 < 0.20 { 1.0 } else { 0.0 };
            if b4 < 1.70 {
                let open = smooth(span(b4, 0.12, 0.30));
                q.hop = 0.60 * arc(air) * amp;
                q.squash = 1.0 + ((-0.28 - 0.04 * low) * (1.0 - open) + 0.14 * open * (1.0 - air)) * amp;
                // Thrown back, until it looks where it's coming down.
                let back = open * (1.0 - smooth(span(air, 0.55, 0.45)));
                (q.bend, q.nod) = ((0.30 * (1.0 - open) - 0.50 * back) * amp, (-0.20 * (1.0 - open) - 0.12 * back + 0.25 * (open - back)) * amp);
                q.jaw = open * (1.0 - 0.6 * air);
                q.ears = if up { -1.0 + 1.9 * air } else { -0.4 };
                // Its feet kick, and come up in front for the landing.
                let kick = 0.35 * (b4 * TAU * 2.0).sin() * open * (1.0 - air);
                let (hang, under) = (0.95 * smooth(span(air, 0.55, 0.45)), 0.8 * (1.0 - open));
                q.legs = [leg(kick + hang + 0.3 * under, 0.32 * open + 0.10, 0.25 + under), leg(hang - kick + 0.3 * under, 0.32 * open + 0.10, 0.25 + under)];
                arms = both(SWING_IN.toward(UP_OPEN.up([0.04, 0.04, 0.0]), hit(span(b4, 0.08, 0.9))));
            } else {
                // It sits there a moment, its legs out in front of it, and it's on its feet for the next.
                let bump = (-(b4 - 1.70) * 5.0).exp();
                q.tip = 0.25 * sat * amp;
                q.squash = 1.0 - (0.30 * bump + 0.05 * sat + 0.26 * crouch) * amp;
                (q.bend, q.nod) = ((0.12 * sat + 0.30 * crouch) * amp, (0.25 * bump - 0.10 * sat - 0.20 * crouch) * amp);
                q.ears = (0.9 - 1.9 * bump).clamp(-1.0, 1.0) * (1.0 - crouch) - 0.4 * crouch;
                q.jaw = 0.4 * bump;
                let l = leg(1.40 * sat + 0.24 * crouch, 0.42 * sat + 0.10, 0.10 + 0.95 * crouch);
                q.legs = [l, l];
                q.hop += 0.05 * arc(span(b4, 2.30, 0.55));
                arms = both(UP_OPEN.toward(paw([0.42, 0.30, 0.02], [1.0, 0.2, 0.6], OPEN), hit(span(b4, 1.62, 0.8))).toward(SWING_IN, crouch));
            }
        }
        Move::Popcorn => {
            // Which way each of them leaves it facing: never far from the front, and never where it was.
            let way = |n: f32| (if n.rem_euclid(2.0) < 1.0 { 0.35 } else { -0.35 }) + 0.9 * (chance(n.rem_euclid(4096.0) as u32, 91) - 0.5);
            let n = (b / 2.0).floor();
            let air = span(b2, 0.12, 0.72);
            let up = arc(air);
            q.facing += (way(n - 1.0) + (way(n) - way(n - 1.0)) * smooth(air)) * amp;
            q.hop = 0.40 * up * amp;
            // One way as it goes up and the other as it comes down, its back end over its head.
            q.twist = (0.6 * (air * PI * 1.6).sin() * up.sqrt()) * amp;
            q.tip = -0.30 * up * (air * 3.0 - 1.0) * amp;
            q.list = 0.28 * up * way(n).signum() * amp;
            let land = if b2 > 0.84 { (-(b2 - 0.84) * 7.0).exp() } else { 0.0 };
            let low = (1.0 - span(b2, 0.0, 0.14)) + smooth(span(b2, 1.80, 0.20));
            // It's never still between them either.
            let quiver = if b2 > 1.0 { 0.03 * (b * TAU * 4.0).sin() } else { 0.0 };
            q.squash = 1.0 + (0.16 * up - 0.24 * land - 0.20 * low + quiver) * amp;
            q.nod = (-0.35 * up + 0.25 * land + 0.12 * low) * amp;
            q.ears = if air > 0.0 && air < 1.0 { 1.0 - 2.0 * (air * 1.5).min(1.0) } else { 0.9 - 1.6 * land };
            q.jaw = 0.8 * up;
            let k = up.sqrt();
            q.legs = [leg(0.85 * k, 0.60 * k + 0.08, 0.25 + 0.4 * (land + low)), leg(-0.75 * k, 0.60 * k + 0.08, 0.25 + 0.4 * (land + low))];
            arms = [REST.toward(paw([0.60, 0.74, -0.06], [0.0, -1.0, 0.3], OPEN), k), REST.toward(paw([0.54, 0.86, -0.04], [0.3, -1.0, 0.3], OPEN), k)];
        }
        Move::Pair => {
            // About the point between them. Both keep their left to it, so they go round it together.
            let v = (b * 2.0).rem_euclid(1.0);
            let out = 0.45 * q.scale;
            let middle = |facing: f32, at: V3, k: f32| [at[0] + k * out * facing.cos(), at[1], at[2] - k * out * facing.sin()];
            let c = middle(q.facing, q.at, 1.0);
            q.facing -= TAU * b4 / 4.0;
            q.at = middle(q.facing, c, -1.0);
            q.hop = (0.03 + 0.05 * amp) * arc(v);
            q.squash = 1.0 - 0.10 * (-v * 6.0).exp() * amp;
            // One knee and then the other, high; and out from the middle, hanging on.
            let left = (b * 2.0).floor().rem_euclid(2.0) < 1.0;
            let (knee, other) = (leg(1.0 * arc(v), 0.08, 0.3 + 1.0 * arc(v)), leg(-0.25 * arc(v), 0.05, 0.15));
            q.legs = if left { [knee, other] } else { [other, knee] };
            q.list = 0.10 * amp;
            q.yaw = 0.45;
            (q.nod, q.tilt) = (-0.12 * amp, 0.10 * if left { 1.0 } else { -1.0 } * (1.0 - 2.0 * v).abs() * amp);
            q.ears = 0.7 * (TAU * (v - 0.2)).cos();
            q.jaw = 0.5;
            arms = [paw([0.45, 0.64, -0.04], [0.0, -1.0, 0.3], FIST), UP_OPEN.up([0.05 * (b * PI).sin(), 0.04 * arc(v), 0.0])];
            // Whatever heart's in it, it doesn't let go.
            arms_of(q, arms);
            q.tail = 0.5 * (b * TAU / 2.0).sin();
            return;
        }
        Move::Pit => {
            const OUT: f32 = 1.5;
            let turn = TAU * b.rem_euclid(14.0) / 14.0;
            let c = [q.at[0] + OUT * q.facing.cos(), q.at[1], q.at[2] - OUT * q.facing.sin()];
            q.facing -= turn;
            q.at = [c[0] - OUT * q.facing.cos(), c[1], c[2] + OUT * q.facing.sin()];
            // A step each half beat, both feet off the floor between them.
            let v = (b * 2.0).rem_euclid(1.0);
            let left = (b * 2.0).floor().rem_euclid(2.0) < 1.0;
            let k = smooth(v);
            let (ahead, behind) = (leg(1.4 * k - 0.7, 0.05, 0.3 + 1.1 * arc(v)), leg(0.7 - 1.4 * k, 0.05, 0.15 + 0.5 * k));
            q.legs = if left { [ahead, behind] } else { [behind, ahead] };
            q.hop = 0.06 * arc(v) * (0.5 + 0.5 * amp);
            q.squash = 1.0 - 0.09 * (-v * 6.0).exp() * amp;
            // In toward the middle, and forward.
            (q.list, q.bend) = (-0.16, 0.20 + 0.06 * amp);
            q.twist = 0.18 * if left { 1.0 - 2.0 * k } else { 2.0 * k - 1.0 };
            (q.nod, q.yaw) = (0.12, 0.20);
            q.ears = -0.75 + 0.2 * arc(v);
            q.jaw = 0.7;
            let pump = |k: f32| paw([0.36, 0.42 + 0.26 * k, 0.04 - 0.30 * k], [0.6, -1.0, 0.8], FIST);
            let k = if left { k } else { 1.0 - k };
            arms = [pump(1.0 - k), pump(k)];
        }
        Move::Stand => {
            q.ears = 0.1 * (b * TAU / 8.0).sin();
            q.squash = 1.0 - 0.012 * (0.5 + 0.5 * (b * TAU / 4.0).sin());
        }
    }
    if amp < 1.0 {
        let k = 0.35 + 0.65 * amp;
        arms = [REST.toward(arms[0], k), REST.toward(arms[1], k)];
    }
    arms_of(q, arms);
    q.tail = 0.5 * (b * TAU / 2.0).sin();
}

/// The furs of a crowd: greys mostly, and a few that aren't.
const FURS: [Rgb; 9] = [FUR, [118, 112, 112], [150, 138, 128], [104, 98, 96], [160, 152, 148], [128, 112, 102], [236, 232, 228], [142, 98, 66], [58, 52, 58]];

/// One of a crowd, by number: always the same one.
#[derive(Clone, Debug)]
pub(super) struct Dancer {
    pub at: V3,
    pub facing: f32,
    pub fur: Rgb,
    pub scale: f32,
    /// How far behind the beat it is, how much heart it's in it with, and when it blinks.
    pub late: f32,
    pub heart: f32,
    pub blink: f32,
    pub props: Vec<Prop>,
}

impl Dancer {
    pub fn new(n: u32, at: V3, facing: f32) -> Dancer {
        let die = |k: u32| chance(n * 13 + k, 77);
        let fur = FURS[((die(0) * die(0)) * FURS.len() as f32) as usize % FURS.len()];
        Dancer { at, facing: facing + (die(1) - 0.5) * 0.5, fur, scale: 0.92 + 0.20 * die(2), late: (die(3) - 0.35) * 0.14, heart: 0.72 + 0.4 * die(4), blink: die(5) * 5.0, props: Vec::new() }
    }

    /// It, at beat `b` and `t` seconds, dancing `m`.
    pub fn moved(&self, m: Move, b: f32, t: f32, detail: Detail) -> Mouse {
        let mut q = rest(self.at, self.facing);
        q.scale = self.scale;
        dance(&mut q, m, b - self.late, self.heart);
        // Under a hat its ears are down.
        if self.props.iter().any(|p| matches!(p, Prop::Stetson(_))) {
            q.ears = -0.75 + 0.15 * q.ears;
        }
        // A blink's about a tenth of a second, every few.
        let since = (t + self.blink).rem_euclid(3.1 + self.blink * 0.4);
        q.blink = q.blink.max(1.0 - ((since - 0.07) / 0.07).abs().min(1.0));
        Mouse { pose: q, fur: self.fur, detail, props: self.props.clone() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NEW: [Move; 5] = [Move::Shuffle, Move::Jump, Move::Popcorn, Move::Pair, Move::Pit];

    fn at(m: Move, b: f32, amp: f32) -> Squeak {
        let mut q = rest([2.0, 0.0, 3.0], 0.4);
        dance(&mut q, m, b, amp);
        q
    }

    #[test]
    fn nobody_jerks_from_one_picture_to_the_next() {
        // At 120 beats a minute, thirty pictures a second.
        for m in NEW.into_iter().chain([Move::Robot, Move::Bang]) {
            for i in 0..1200 {
                let (a, z) = (at(m, i as f32 / 15.0, 1.0), at(m, (i + 1) as f32 / 15.0, 1.0));
                let far = |a: f32, z: f32, most: f32, what: &str| assert!((a - z).abs() < most && z.is_finite(), "{m:?}'s {what} at beat {}: {a} and then {z}", i as f32 / 15.0);
                (0..3).for_each(|k| far(a.at[k], z.at[k], 0.12, "place"));
                far(a.hop, z.hop, 0.17, "hop");
                // (Down from a jump, it's flat at once.)
                far(a.squash, z.squash, 0.32, "squash");
                far(a.bend, z.bend, 0.62, "bend");
                far(a.tip, z.tip, 0.26, "tip");
                far(a.nod, z.nod, 0.80, "nod");
                (0..2).for_each(|h| (0..3).for_each(|k| far(a.arms[h].0[k], z.arms[h].0[k], 0.52, "hand")));
                let turned = (a.facing - z.facing + PI).rem_euclid(TAU) - PI;
                assert!(turned.abs() < 0.8, "{m:?} turns {turned} at once at beat {}", i as f32 / 15.0);
            }
        }
    }

    #[test]
    fn a_dance_is_whole_whenever_it_is_asked_for() {
        // Before it began, hours in, and with no heart in it or too much.
        for m in NEW.into_iter().chain([Move::Robot, Move::Bang]) {
            for b in [-90000.3f32, -7.9, -0.001, 0.0, 3.9999, 86399.7] {
                for amp in [0.0f32, 0.3, 1.0, 1.3] {
                    let q = at(m, b, amp);
                    let all = q.at.into_iter().chain([q.facing, q.hop, q.bend, q.nod, q.tilt, q.twist, q.list, q.tip, q.ears, q.jaw]).chain(q.arms.iter().flat_map(|a| a.0));
                    assert!(all.into_iter().all(|v| v.is_finite() && v.abs() < 20.0) && (0.3..1.6).contains(&q.squash) && q.hop > -0.001, "{m:?} at beat {b} with {amp}: {q:?}");
                }
            }
        }
    }

    #[test]
    fn a_pair_keep_hold_and_a_ring_comes_round() {
        let hand = |q: &Squeak| { let (s, c) = q.facing.sin_cos(); let x = 0.22 + q.arms[0].0[0]; let z = q.arms[0].0[2]; [q.at[0] + x * c + z * s, q.at[2] - x * s + z * c] };
        for i in 0..80 {
            let b = i as f32 * 0.21;
            let (mut one, mut other) = (rest([1.0, 0.0, 2.0], 0.3), rest([1.0 + 0.9 * 0.3f32.cos(), 0.0, 2.0 - 0.9 * 0.3f32.sin()], 0.3 + PI));
            dance(&mut one, Move::Pair, b, 1.0);
            dance(&mut other, Move::Pair, b, 0.7);
            let (a, z) = (hand(&one), hand(&other));
            assert!((a[0] - z[0]).hypot(a[1] - z[1]) < 0.12, "{a:?} and {z:?} at beat {b}");
        }
        let (a, z) = (at(Move::Pit, 0.0, 1.0), at(Move::Pit, 13.999, 1.0));
        assert!((a.at[0] - z.at[0]).hypot(a.at[2] - z.at[2]) < 0.01);
        let half = at(Move::Pit, 7.0, 1.0);
        assert!(((a.at[0] - half.at[0]).hypot(a.at[2] - half.at[2]) - 3.0).abs() < 0.01, "a ring 3 m across");
    }

    #[test]
    fn a_jump_leaves_the_ground_and_lands_sitting() {
        let top = (0..60).map(|i| at(Move::Jump, i as f32 / 15.0, 1.0).hop).fold(0.0, f32::max);
        assert!((0.55..0.65).contains(&top), "{top}");
        let sat = at(Move::Jump, 2.0, 1.0);
        assert!(sat.hop == 0.0 && sat.tip > 0.2 && sat.legs[0].swing > 1.0);
        assert!(at(Move::Jump, 3.2, 1.0).tip < 0.01, "it's on its feet again");
    }
}
