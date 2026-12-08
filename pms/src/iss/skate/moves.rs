//! What the skater does: each move a `Clip`, keyed pose to pose and eased between, after the skate games of the early 2000s (the
//! skater-select screen's antics with a board, and the player's states in the game: the crouch and the pop, the flick and the
//! catch, a grab held, a manual's arms, a landing that goes right down and comes back up). The timing and the poses are the
//! nostalgia; every key here is our own, set by hand, on a rig of our own (rig.rs).
//!
//! - **Keys.** A move's body is a row of poses at their times, each reached by its own easing: slow in and out, a snap (out of an
//!   impact), into an impact, a little past and back, or flowing through (a spline, for what drifts in the air). The board is a
//!   body of its own: its channels can have a track of their own, with its own timing (a flip under feet that hold still).
//! - **Airs** aren't keyed: each has its hang and its height (`air`), and the root goes up and comes down on the arc between.
//!   They're a skate game's, snappy, not the Moon's: an ollie's off the ground for six tenths of a second, the biggest air about
//!   one. The Moon is in the dust, in his suit's bulk and in where he is.
//! - **Secondary motion.** His chest, his head, his arms and his elbows are each read a little behind his hips (`lag`), so nothing
//!   starts or stops all at once; a move can add what's worked out rather than keyed (`extra`: a manual's wobble and the arms
//!   that answer it, a rest's sway).
//! - **Dust.** Where wheels or a body come down (`Puff`), it flies up and falls back on arcs, as it does with no air to hang in.
//! - **Tricks.** A move says which tricks are in it and when (`call`, `held`), and when they're landed or lost, for the HUD.
//!
//! A move starts and ends in one of two stances, to the number: on the board, at rest (`ride`), or standing beside it, a hand on
//! its nose (`stand`); so that any can follow any that starts as it ends.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use super::park;
use super::rig::ch::*;
use super::rig::{AXLE, DECK, HALF_WIDE, Pose, TIP};
use super::tricks::{Call, Trick};

/// The Moon's gravity, in m/s²: what the dust falls by (mod.rs). His airs don't: each has its own hang and height.
pub(super) const GRAVITY: f32 = 1.62;

const A0: usize = ARM[0];
const A1: usize = ARM[1];
const F0: usize = FOOT[0];
const F1: usize = FOOT[1];

/// How a key's reached from the one before.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Ease {
    Lin,
    /// Slow, then fast: into an impact.
    In,
    /// Fast, then slow: out of one.
    Out,
    InOut,
    /// Out of an impact, faster.
    Snap,
    /// A little past, and back.
    Back,
    /// Through it, on a curve through the keys either side: nothing stops here.
    Flow,
}

impl Ease {
    fn of(self, u: f32) -> f32 {
        match self {
            Ease::Lin | Ease::Flow => u,
            Ease::In => u * u,
            Ease::Out => 1.0 - (1.0 - u) * (1.0 - u),
            Ease::InOut => u * u * (3.0 - 2.0 * u),
            Ease::Snap => 1.0 - (1.0 - u).powi(4),
            Ease::Back => 1.0 + 2.4 * (u - 1.0).powi(3) + 1.4 * (u - 1.0).powi(2),
        }
    }
}

use Ease::{Back, Flow, In, InOut, Lin, Out, Snap};

struct Key {
    t: f32,
    ease: Ease,
    pose: Pose,
}

/// The pose a track has at `t`.
fn sample(keys: &[Key], t: f32) -> Pose {
    let Some(last) = keys.last() else { return ride() };
    if t <= keys[0].t {
        return keys[0].pose;
    }
    if t >= last.t {
        return last.pose;
    }
    let i = keys.iter().rposition(|k| k.t <= t).unwrap_or(0).min(keys.len() - 2);
    let (a, b) = (&keys[i], &keys[i + 1]);
    let dt = b.t - a.t;
    let u = (t - a.t) / dt;
    if b.ease != Ease::Flow {
        return a.pose.mix(&b.pose, b.ease.of(u));
    }
    // A cubic through both, its slope at each the slope between its neighbours.
    let (before, after) = (&keys[i.saturating_sub(1)], &keys[(i + 2).min(keys.len() - 1)]);
    let (u2, u3) = (u * u, u * u * u);
    let (h00, h10, h01, h11) = (2.0 * u3 - 3.0 * u2 + 1.0, u3 - 2.0 * u2 + u, -2.0 * u3 + 3.0 * u2, u3 - u2);
    Pose(std::array::from_fn(|c| {
        let m0 = if i == 0 { 0.0 } else { (b.pose.0[c] - before.pose.0[c]) / (b.t - before.t) };
        let m1 = if i + 2 >= keys.len() { 0.0 } else { (after.pose.0[c] - a.pose.0[c]) / (after.t - a.t) };
        h00 * a.pose.0[c] + h10 * dt * m0 + h01 * b.pose.0[c] + h11 * dt * m1
    }))
}

/// How far behind his hips a channel is read, in seconds: his chest a little, his head and his arms more, his elbows most.
fn lag(c: usize) -> f32 {
    match c {
        CHEST_PITCH | CHEST_YAW | CHEST_ROLL => 0.03,
        HEAD_NOD | HEAD_LOOK | HEAD_TILT => 0.07,
        _ if c == A0 + ELBOW || c == A1 + ELBOW => 0.09,
        _ if (A0..A0 + ELBOW).contains(&c) || (A1..A1 + ELBOW).contains(&c) => 0.05,
        _ => 0.0,
    }
}

/// The longest any channel lags: a move's last key is this long before its end, at least, so that all of him has arrived.
const SETTLED: f32 = 0.1;

/// What an air does to him whatever he's doing in it, `u` of the way through it (and `k`, how much of an air it is): nothing in it
/// holds still. His arms go round a little for balance, one after the other; his chest turns a little and comes back; the board's
/// nose dips at the top (if it's under him); and he looks down for the ground as it comes.
fn float(p: &mut Pose, u: f32, k: f32) {
    let w = (u * PI).sin() * k;
    p.0[A0 + SWING] += 0.45 * (u * TAU).sin() * w;
    p.0[A1 + SWING] -= 0.4 * (u * TAU + 0.9).sin() * w;
    p.0[A0 + RAISE] += 0.2 * (u * TAU + 1.6).sin() * w;
    p.0[A1 + RAISE] -= 0.2 * (u * TAU + 2.2).sin() * w;
    p.0[A0 + ELBOW] += 0.25 * (u * TAU * 1.5).sin() * w;
    p.0[CHEST_YAW] += 0.14 * (u * TAU).sin() * w;
    p.0[CHEST_ROLL] += 0.06 * (u * TAU + 0.5).sin() * w;
    if p.0[B_FREE] < 0.5 {
        p.0[B_PITCH] -= 0.1 * w;
    }
    p.0[HIP_X] += 0.03 * w;
    p.0[HEAD_NOD] += 0.3 * u * u * (1.0 - u) * 4.0 * k.min(1.0);
}

/// What a move is, for dealing them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Kind {
    /// On the board, at rest: what fills the time between the others.
    Rest,
    /// Standing beside it, a hand on its nose.
    Hold,
    /// Between the two.
    Link,
    Trick,
    Wacky,
    Line,
    Bail,
}

/// When a move's dealt.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum When {
    /// Any time (but with the signal lost).
    Any,
    /// While the urine processor's distilling.
    Distilling,
    /// With the tank nearly full.
    Bursting,
    /// With the signal lost.
    Lost,
    /// With the special gauge full (mod.rs's `special`): the special ones.
    Special,
    /// Never dealt: asked for by name, when something happens.
    Called,
    /// Dealt by the round itself, by name, at its own place in it (mod.rs's `round`): never among the others.
    Round,
}

/// How a move starts, or ends.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Stance {
    OnBoard,
    Holding,
}

use Stance::{Holding, OnBoard};

/// Dust: when, where along x from the root, and how much.
#[derive(Clone, Copy)]
pub(super) struct Puff {
    pub t: f32,
    pub x: f32,
    pub much: f32,
}

/// What's worked out over a move's keys: its time, its length, and the pose to change.
type Extra = Box<dyn Fn(f32, f32, &mut Pose) + Send + Sync>;

pub(super) struct Clip {
    pub name: &'static str,
    pub kind: Kind,
    pub from: Stance,
    pub to: Stance,
    pub len: f32,
    body: Vec<Key>,
    board: Vec<Key>,
    /// Each air: when he leaves the ground, for how long, and how high it takes him.
    airs: Vec<(f32, f32, f32)>,
    pub puffs: Vec<Puff>,
    /// The tricks in it, for the HUD: each when it's called. When they're landed (and banked), if they are; or when he bails.
    pub calls: Vec<Call>,
    pub landed: Option<f32>,
    pub bailed: Option<f32>,
    pub when: When,
    extra: Option<Extra>,
    /// A line's way through the park: where the root is at each moment, over its keys.
    pub way: Option<&'static park::Way>,
    /// Where he's balancing in it (a manual, a grind, a stand): the HUD's balance meter swings with the same number his body
    /// answers (`balance`).
    pub poise: Vec<Poise>,
}

/// A balance held: from when until when, how long it takes to come and go, and how fast its wobble goes. What his body does
/// with it is each move's own (`extra`); the number's this.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Poise {
    pub from: f32,
    pub until: f32,
    pub fade: f32,
    pub speed: f32,
    /// Which way it tips: from side to side (a grind, a stand, the pogo), or between nose and tail (a manual).
    pub tips: Tips,
}

/// Which way a balance tips, and so which way the HUD's meter stands: over him, side to side; or upright beside him, nose and tail.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(super) enum Tips {
    #[default]
    Sideways,
    Lengthways,
}

impl Poise {
    pub(super) const fn new(from: f32, until: f32, fade: f32, speed: f32) -> Poise {
        Poise { from, until, fade, speed, tips: Tips::Sideways }
    }

    /// A manual's: tipping between nose and tail.
    pub(super) const fn manual(from: f32, until: f32, fade: f32, speed: f32) -> Poise {
        Poise { from, until, fade, speed, tips: Tips::Lengthways }
    }

    /// How much of it there is at `t`: none outside it, all in its middle.
    fn on(&self, t: f32) -> f32 {
        within(t, self.from, self.until, self.fade)
    }

    /// Its wobble at `t`, as much of it as there is: what his body answers.
    fn at(&self, t: f32) -> f32 {
        wobble(t * self.speed) * self.on(t)
    }
}

/// How far a wobble goes either way at the most.
pub(super) const WOBBLE_MOST: f32 = 1.5;

impl Clip {
    /// The pose at `t` seconds into it.
    pub(super) fn pose(&self, t: f32) -> Pose {
        let t = t.clamp(0.0, self.len);
        // Read at five moments: now, and as far back as each part lags.
        let lags = [0.0, 0.03, 0.05, 0.07, 0.09];
        let read: Vec<Pose> = lags.iter().map(|l| sample(&self.body, (t - l).max(0.0))).collect();
        let deck = (!self.board.is_empty()).then(|| sample(&self.board, t));
        let mut p = Pose(std::array::from_fn(|c| {
            if let Some(deck) = &deck
                && BOARD.contains(&c)
            {
                return deck.0[c];
            }
            let l = lag(c);
            read[lags.iter().position(|x| *x == l).unwrap_or(0)].0[c]
        }));
        for (t0, hang, high) in &self.airs {
            if (*t0..t0 + hang).contains(&t) {
                let u = (t - t0) / hang;
                p.0[ROOT_Y] += 4.0 * high * u * (1.0 - u);
                float(&mut p, u, (hang / 1.5).min(1.0));
            }
        }
        if let Some(extra) = &self.extra {
            extra(t, self.len, &mut p);
        }
        if let Some(way) = self.way {
            way.carry(t, &mut p);
        }
        p
    }

    /// His balance at `t`, if he's balancing: the wobble his body answers, from -1 to 1, and how much the meter's there (it comes
    /// and goes as the balance does).
    pub(super) fn balance(&self, t: f32) -> Option<(f32, f32, Tips)> {
        self.poise.iter().map(|p| (p.at(t) / WOBBLE_MOST, p.on(t), p.tips)).find(|(_, on, _)| *on > 0.0)
    }
}

/// A move being written.
pub(super) struct Take(Clip);

impl Take {
    pub(super) fn new(name: &'static str, kind: Kind, from: Stance, to: Stance) -> Take {
        Take(Clip { name, kind, from, to, len: 0.0, body: Vec::new(), board: Vec::new(), airs: Vec::new(), puffs: Vec::new(), calls: Vec::new(), landed: None, bailed: None, when: When::Any, extra: None, way: None, poise: Vec::new() })
    }

    /// A trick: from the board, to the board.
    fn trick(name: &'static str) -> Take {
        Take::new(name, Kind::Trick, OnBoard, OnBoard)
    }

    /// A wacky one, the same.
    fn wacky(name: &'static str) -> Take {
        Take::new(name, Kind::Wacky, OnBoard, OnBoard)
    }

    /// Something done on the board, at rest.
    fn idle(name: &'static str) -> Take {
        Take::new(name, Kind::Rest, OnBoard, OnBoard)
    }

    /// Something done standing beside it.
    fn beside(name: &'static str) -> Take {
        Take::new(name, Kind::Hold, Holding, Holding)
    }

    /// A key that's left out if it'd come too soon after the last: the way home's carves are as long as the shortest way round
    /// makes them, and one can be next to nothing.
    pub(super) fn key_if(self, t: f32, ease: Ease, pose: Pose) -> Take {
        if self.0.body.last().is_none_or(|k| k.t + 0.05 < t) { self.key(t, ease, pose) } else { self }
    }

    /// The pushes `way` has from `t0` to `t1`, keyed as `pushes` keys a line's first ones, each pose `dressed` (turned as he is
    /// by then, looking where he looks); back to `settle` after the last.
    pub(super) fn pushed_between(mut self, way: &park::Way, (t0, t1): (f32, f32), dressed: &dyn Fn(Pose) -> Pose, settle: Pose) -> Take {
        let mine: Vec<(f32, f32)> = way.pushes.iter().copied().filter(|(f, _)| (t0..t1).contains(f)).collect();
        for (i, (from, until)) in mine.iter().copied().enumerate() {
            let far = way.along(until) - way.along(from);
            let (dir, pusher) = (far.signum(), if far > 0.0 { 0 } else { 1 });
            let (down, up) = push_from_to(far);
            self = self.key(from, InOut, dressed(pushing(dir, [down, 0.0], 1.0))).key(until, Lin, dressed(pushing(dir, [up, 0.0], -1.0))).key(until + 0.13, Out, dressed(pushing(dir, [up - 0.06 * dir, 0.24], -0.6).with(&[(FOOT[pusher] + POINT, 0.7), (HIP_Y, 0.66)])));
            if i + 1 == mine.len() {
                self = self.key(until + 0.34, InOut, settle);
            }
        }
        self
    }

    pub(super) fn key(mut self, t: f32, ease: Ease, pose: Pose) -> Take {
        debug_assert!(self.0.body.last().is_none_or(|k| k.t < t), "{}: its keys in order (at {t})", self.0.name);
        self.0.body.push(Key { t, ease, pose });
        self
    }

    /// A key of the board's own track: only the board's channels of `pose` count.
    pub(super) fn deck(mut self, t: f32, ease: Ease, pose: Pose) -> Take {
        debug_assert!(self.0.board.last().is_none_or(|k| k.t < t), "{}: its board's keys in order (at {t})", self.0.name);
        self.0.board.push(Key { t, ease, pose });
        self
    }

    /// An air: off the ground at `t0` for `hang` seconds, `high` metres up at its top.
    pub(super) fn air(mut self, t0: f32, hang: f32, high: f32) -> Take {
        self.0.airs.push((t0, hang, high));
        self
    }

    pub(super) fn puff(mut self, t: f32, x: f32, much: f32) -> Take {
        self.0.puffs.push(Puff { t, x, much });
        self
    }

    /// A trick called at `t`.
    pub(super) fn call(mut self, t: f32, trick: Trick) -> Take {
        self.0.calls.push(Call { t, until: t, trick });
        self
    }

    /// A trick called at `t` and held until `until`.
    pub(super) fn held(mut self, t: f32, until: f32, trick: Trick) -> Take {
        self.0.calls.push(Call { t, until, trick });
        self
    }

    /// What's been called is landed at `t`.
    pub(super) fn lands(mut self, t: f32) -> Take {
        self.0.landed = Some(t);
        self
    }

    /// He bails at `t`: what's been called is lost.
    pub(super) fn bails(mut self, t: f32) -> Take {
        self.0.bailed = Some(t);
        self
    }

    /// Dealt only `when`.
    fn when(mut self, when: When) -> Take {
        self.0.when = when;
        self
    }

    pub(super) fn extra(mut self, f: impl Fn(f32, f32, &mut Pose) + Send + Sync + 'static) -> Take {
        self.0.extra = Some(Box::new(f));
        self
    }

    pub(super) fn way(mut self, way: &'static park::Way) -> Take {
        self.0.way = Some(way);
        self
    }

    /// A balance he holds in it, for the HUD's meter: its `extra` has his body answer `poise.at`.
    pub(super) fn poise(mut self, poise: Poise) -> Take {
        self.0.poise.push(poise);
        self
    }

    /// Done: as long as its last key and the time the slowest of him takes to arrive there.
    pub(super) fn done(mut self) -> Clip {
        self.0.len = self.0.body.last().map_or(0.0, |k| k.t).max(self.0.board.last().map_or(0.0, |k| k.t)) + SETTLED;
        self.0
    }
}

// --- The poses the moves are made of --------------------------------------------------------------------------------------------

/// Where his feet are on the board at rest: the back one before the tail, the front one behind the nose's bolts.
pub(super) const BACK: f32 = -0.27;
pub(super) const FRONT: f32 = 0.19;
/// And the back one on the tail, to pop.
pub(super) const TAIL: f32 = -0.42;
/// His hips over the ground, riding.
const RIDING: f32 = 0.775;

/// On the board, at rest: knees a little bent, arms loose, the front foot's toes a little toward the nose.
pub(super) fn ride() -> Pose {
    Pose([0.0; N])
        .with(&[(ROOT_PIVOT, 0.85), (HIP_X, -0.04), (HIP_Y, RIDING), (CHEST_PITCH, 0.14), (HEAD_NOD, -0.1), (KNEES, 0.3), (B_PY, 0.1)])
        .with(&[(F0 + FX, -0.15), (F1 + FX, 0.15), (F1 + TOES, -0.25)])
        .arms(0.15, 0.38, 0.5)
        .on(0, BACK)
        .on(1, FRONT)
}

/// Where the board stands when he holds it: on its tail's tip beside him, its underside to us, leaning in to his hand.
const STOOD: f32 = 0.64;
const LEANT: f32 = FRAC_PI_2 + 0.1;
/// Where his hand is on its nose.
const NOSE: [f32; 3] = [TIP.0 - 0.02, TIP.1, 0.0];

/// Standing beside the board, his left hand on its nose.
pub(super) fn stand() -> Pose {
    ride()
        .with(&[(HIP_X, 0.0), (HIP_Y, 0.735), (CHEST_PITCH, 0.04), (HEAD_NOD, 0.0), (KNEES, 0.35), (F1 + TOES, -0.12), (F0 + TOES, 0.12)])
        .with(&[(B_PX, -TIP.0), (B_PY, TIP.1), (B_X, STOOD + TIP.0), (B_Y, -TIP.1), (B_PITCH, LEANT), (B_ROLL, FRAC_PI_2)])
        .foot(0, [-0.15, 0.0, 0.0])
        .foot(1, [0.15, 0.0, 0.0])
        .arm(0, 0.05, 0.14, 0.3)
        .arm(1, 0.1, 0.5, 0.5)
        .grab(1, 1.0, NOSE)
}

/// The same place, with the board's turns about another point of it (`px` along it, `py` up from its wheels' foot): for what
/// turns it about its back axle, or its tail's tip. Where it is doesn't change while it's not turned.
pub(super) fn about(p: Pose, px: f32, py: f32) -> Pose {
    p.with(&[(B_PX, px), (B_PY, py)])
}

/// The board with its middle at `c` (over the root), turned about it: about the vertical, nose up, and about its length.
fn board_at(p: Pose, c: [f32; 3], yaw: f32, pitch: f32, roll: f32) -> Pose {
    p.with(&[(B_PX, 0.0), (B_PY, 0.06), (B_X, c[0]), (B_Y, c[1] - 0.06), (B_Z, c[2]), (B_YAW, yaw), (B_PITCH, pitch), (B_ROLL, roll)])
}

/// The board with its tail's tip at `tip`, its nose `pitch` up from lying toward +x, and turned about its length: as he holds it.
fn board_on_tail(p: Pose, tip: [f32; 3], pitch: f32, roll: f32) -> Pose {
    p.with(&[(B_PX, -TIP.0), (B_PY, TIP.1), (B_X, tip[0] + TIP.0), (B_Y, tip[1] - TIP.1), (B_Z, tip[2]), (B_YAW, 0.0), (B_PITCH, pitch), (B_ROLL, roll)])
}

/// The crouch before a pop, held: right down, chest over his knees, arms back, the back foot on the tail.
pub(super) fn crouch() -> Pose {
    ride().with(&[(HIP_Y, 0.52), (HIP_X, -0.08), (CHEST_PITCH, 0.62), (HEAD_NOD, -0.42), (KNEES, 1.0)]).arms(-0.5, 0.32, 0.35).on(0, TAIL)
}

/// The pop: the tail on the ground, the nose up, his back leg straight down it, his arms thrown up.
pub(super) fn pop() -> Pose {
    about(ride(), -AXLE, 0.0).with(&[(HIP_Y, 0.72), (HIP_X, -0.2), (CHEST_PITCH, 0.1), (HEAD_NOD, 0.0), (KNEES, 0.6), (B_PITCH, 0.44)]).arms(0.55, 1.0, 0.45).on(0, TAIL).on(1, 0.27)
}

/// In the air, knees up under him and the board up with them, level: `up`, how far the board's come up.
pub(super) fn tuck(up: f32) -> Pose {
    ride().with(&[(HIP_Y, 0.8), (CHEST_PITCH, 0.38), (HEAD_NOD, -0.25), (KNEES, 0.95), (B_Y, up)]).arm(0, -0.25, 1.15, 0.6).arm(1, 0.55, 1.0, 0.75).on(1, 0.26)
}

/// Legs down for the ground, arms out.
pub(super) fn reach() -> Pose {
    ride().with(&[(HIP_Y, 0.8), (CHEST_PITCH, 0.2), (KNEES, 0.6), (B_Y, 0.03)]).arms(0.25, 1.05, 0.35)
}

/// The wheels touch: his legs still long, his arms out.
pub(super) fn touch() -> Pose {
    ride().with(&[(HIP_Y, 0.74)]).arms(0.3, 0.9, 0.4)
}

/// The landing, right down in it: lower than the crouch, arms forward and down.
pub(super) fn squat() -> Pose {
    ride().with(&[(HIP_Y, 0.47), (CHEST_PITCH, 0.66), (HEAD_NOD, -0.36), (KNEES, 1.05)]).arms(0.75, 0.55, 0.75)
}

/// His feet off the board and over it, while it turns under them: out to the sides and up, toes down.
pub(super) fn hover(p: Pose, y: f32) -> Pose {
    p.foot(0, [BACK - 0.04, y, 0.03]).foot(1, [FRONT + 0.1, y, -0.02]).with(&[(F0 + POINT, 0.25), (F1 + POINT, 0.25)])
}

/// Both feet on the ground where they are when he stands.
pub(super) fn grounded(p: Pose) -> Pose {
    p.foot(0, [-0.15, 0.0, 0.0]).foot(1, [0.15, 0.0, 0.0])
}

/// Which way he looks: round (toward the screen's left, for a positive turn), and down (up, for a negative nod).
fn looking(p: Pose, look: f32, nod: f32) -> Pose {
    p.with(&[(HEAD_LOOK, look), (HEAD_NOD, nod)])
}

/// How long the crouch and the pop take: he's off the ground this long after he starts down.
const POP: f32 = 0.3;
/// And a landing: from the wheels' touch, right down, and up again to rest.
const LANDING: f32 = 0.42;

impl Take {
    /// The crouch and the pop, from `t`: down in a sixth of a second, and off the ground `POP` after `t`, for `hang`, `high` up
    /// (and `at_pop` is the pop's pose, for a move that pops its own way).
    fn popped(self, t: f32, hang: f32, high: f32, at_pop: Pose) -> Take {
        self.key(t, InOut, ride())
            .key(t + 0.16, InOut, crouch())
            .key(t + 0.22, Lin, crouch().plus(&[(HIP_Y, -0.02)]).arms(-0.1, 0.5, 0.4))
            .key(t + POP, Out, at_pop)
            .air(t + POP, hang, high)
    }

    /// Down from an air that ends at `t`: legs out for it, the wheels touch, right down in a tenth of a second, and up again to
    /// rest by `t` + `LANDING`.
    fn landed(self, t: f32, much: f32) -> Take {
        self.key(t - 0.12, InOut, reach()).key(t, In, touch()).key(t + 0.1, Out, squat()).key(t + LANDING, Back, ride()).puff(t, 0.0, much)
    }
}

/// A fade: none of something before `from` or after `until`, all of it between, `fade` seconds to come and go.
pub(super) fn within(t: f32, from: f32, until: f32, fade: f32) -> f32 {
    let k = ((t - from) / fade).min((until - t) / fade).clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

/// A balance's wobble at `t`: never still, and never the same twice running.
pub(super) fn wobble(t: f32) -> f32 {
    0.6 * (t * 5.3).sin() + 0.4 * (t * 8.9 + 1.0).sin() + 0.5 * (t * 2.1 + 0.4).sin()
}

// --- At rest: on the board, and standing with it --------------------------------------------------------------------------------

impl Take {
    /// Done, and as long as it's asked to be.
    pub(super) fn lasting(mut self, len: f32) -> Clip {
        self.0.len = len;
        self.0
    }

    /// `stance` held as `pose` for `len` seconds: into it over the first 0.45 s and out of it over the last, all of him back in
    /// his stance at the end. Less of the pose, for less than a second and a half.
    fn posed(self, stance: Pose, pose: Pose, len: f32) -> Take {
        let pose = stance.mix(&pose, (len / 1.5).min(1.0));
        let out = (len - SETTLED).max(0.04);
        let turn = (out / 2.0).min(0.45);
        let take = self.key(0.0, Lin, stance).key(turn, InOut, pose);
        let take = if out - turn > turn + 0.01 { take.key(out - turn, Lin, pose) } else { take };
        take.key(out, InOut, stance)
    }
}

/// A rest's sway: his weight from one foot to the other, the board rocked under it from heel to toe, his head round a little; none
/// of it at either end.
fn sway(t: f32, len: f32, p: &mut Pose) {
    let k = within(t, 0.0, len, 0.6);
    let (a, b) = ((t * TAU / 4.2).sin(), (t * TAU / 2.6 + 0.7).sin());
    p.0[HIP_X] += 0.02 * a * k;
    p.0[HIP_ROLL] += 0.03 * a * k;
    p.0[CHEST_ROLL] -= 0.04 * a * k;
    p.0[B_ROLL] += 0.05 * b * k;
    p.0[HIP_Z] += 0.012 * b * k;
    p.0[HEAD_LOOK] += 0.22 * (t * TAU / 5.4 + 0.3).sin() * k;
    p.0[A0 + SWING] += 0.08 * b * k;
    p.0[A1 + SWING] -= 0.08 * b * k;
}

/// On the board, at rest, for `len` seconds.
pub(super) fn rest(len: f32) -> Clip {
    Take::idle("rest").key(0.0, Lin, ride()).extra(sway).lasting(len)
}

/// Standing with it: his weight on one leg and then the other, a look round, the board leant on.
fn leaning(t: f32, len: f32, p: &mut Pose) {
    let k = within(t, 0.0, len, 0.6);
    let a = (t * TAU / 5.0).sin();
    p.0[HIP_X] += 0.035 * a * k;
    p.0[HIP_ROLL] += 0.05 * a * k;
    p.0[CHEST_ROLL] -= 0.07 * a * k;
    p.0[HEAD_LOOK] += 0.3 * (t * TAU / 6.2 + 1.0).sin() * k;
    p.0[B_PITCH] += 0.03 * (t * TAU / 5.0 + 0.5).sin() * k;
}

pub(super) fn hold(len: f32) -> Clip {
    Take::beside("hold").key(0.0, Lin, stand()).extra(leaning).lasting(len)
}

/// On the board, still, his helmet tipped up at the sky, for `len` seconds: for watching something cross it (whoever asks turns
/// his head to follow it). Only a little of the rest's sway, and none at either end.
pub(super) fn watch(len: f32) -> Clip {
    let up = ride().with(&[(HIP_Y, 0.785), (HIP_X, -0.02), (CHEST_PITCH, -0.05), (HEAD_NOD, -0.62), (KNEES, 0.22)]).arm(0, 0.05, 0.3, 0.3).arm(1, 0.1, 0.34, 0.35);
    Take::idle("watch")
        .when(When::Called)
        .posed(ride(), up, len)
        .extra(|t, len, p| {
            let k = within(t, 0.0, len - SETTLED, 0.6);
            let a = (t * TAU / 5.6).sin();
            p.0[HIP_X] += 0.012 * a * k;
            p.0[CHEST_ROLL] -= 0.02 * a * k;
            p.0[B_ROLL] += 0.02 * (t * TAU / 3.4 + 0.7).sin() * k;
        })
        .lasting(len)
}

/// On the board with the tank nearly full, and so's he: knees together, right down in it, bobbing, his hands pressed in front
/// of him, never still.
pub(super) fn squirm(len: f32) -> Clip {
    let held = ride().with(&[(HIP_Y, 0.66), (HIP_X, 0.0), (CHEST_PITCH, 0.46), (HEAD_NOD, -0.34), (KNEES, -1.1), (A0 + TWIST, 1.0), (A1 + TWIST, 1.0)]).arms(0.55, 0.05, 0.8).on(0, BACK + 0.07).on(1, FRONT - 0.06);
    Take::idle("squirm")
        .when(When::Bursting)
        .posed(ride(), held, len)
        .extra(|t, len, p| {
            let k = within(t, 0.0, len - SETTLED, 0.45);
            let (bob, side) = ((t * TAU * 2.7).sin(), (t * TAU * 1.35).sin());
            p.0[HIP_Y] += 0.035 * bob * k;
            p.0[HIP_X] += 0.035 * side * k;
            p.0[HIP_ROLL] += 0.07 * side * k;
            p.0[CHEST_ROLL] -= 0.1 * side * k;
            p.0[CHEST_PITCH] += 0.06 * bob * k;
            p.0[HEAD_TILT] += 0.12 * side * k;
            p.0[HEAD_LOOK] += 0.35 * (t * TAU / 1.9).sin() * k;
            p.0[B_ROLL] += 0.06 * side * k;
            for a in [A0, A1] {
                p.0[a + ELBOW] += 0.2 * bob * k;
                p.0[a + SWING] -= 0.1 * bob * k;
            }
            // And the shakes.
            p.0[HIP_Z] += 0.006 * (t * 61.0).sin() * k;
        })
        .lasting(len)
}

/// Beside the board, holding it: his legs crossed, bent over them, shaking, the board shaking in his hand.
pub(super) fn clench(len: f32) -> Clip {
    let s = stand();
    let held = s.with(&[(HIP_Y, 0.675), (HIP_X, 0.02), (CHEST_PITCH, 0.36), (HEAD_NOD, -0.3), (KNEES, -0.4), (F0 + TOES, 0.35), (F1 + TOES, -0.3), (A0 + TWIST, 1.1)]).foot(0, [0.09, 0.0, -0.09]).foot(1, [-0.07, 0.0, 0.07]).arm(0, 0.6, 0.02, 0.9);
    Take::beside("clench")
        .when(When::Bursting)
        .posed(s, held, len)
        .extra(|t, len, p| {
            let out = (len - SETTLED).max(0.04);
            let turn = (out / 2.0).min(0.45);
            // His right foot lifted over the other, as his legs cross and as they uncross.
            let step = if t < turn { (t / turn * PI).sin() } else if t > out - turn { ((out - t).max(0.0) / turn * PI).sin() } else { 0.0 };
            p.0[F0 + FY] += 0.07 * step * (len / 1.5).min(1.0);
            let k = within(t, 0.0, out, 0.45);
            let (bob, side) = ((t * TAU * 2.4).sin(), (t * TAU * 1.2).sin());
            p.0[HIP_Y] += 0.025 * bob * k;
            p.0[HIP_X] += 0.02 * side * k;
            p.0[CHEST_ROLL] -= 0.08 * side * k;
            p.0[CHEST_PITCH] += 0.05 * bob * k;
            p.0[HEAD_TILT] += 0.14 * side * k;
            p.0[HEAD_LOOK] += 0.3 * (t * TAU / 2.3 + 1.0).sin() * k;
            p.0[A0 + ELBOW] += 0.15 * bob * k;
            // The shakes, and the board's with them.
            let shake = (t * 57.0).sin() * k;
            p.0[HIP_Z] += 0.006 * shake;
            p.0[B_PITCH] += 0.025 * shake;
        })
        .lasting(len)
}

// --- Onto the board, and off it -----------------------------------------------------------------------------------------------

/// Off the board and up with it: the front foot down beside it, the back one stamps the tail, and the nose comes up into his hand.
fn pick_up() -> Clip {
    let stood = stand();
    // The board's own way: flat, its tail stamped down, and up on its tail's tip to where it stands.
    let flat = about(ride(), -TIP.0, TIP.1);
    Take::new("pick-up", Kind::Link, OnBoard, Holding)
        .key(0.0, Lin, ride())
        .key(0.16, InOut, ride().with(&[(HIP_X, -0.1), (HIP_Y, 0.74), (HIP_Z, -0.05)]).foot(1, [0.15, 0.1, -0.2]).arms(0.2, 0.6, 0.5))
        .key(0.26, In, ride().with(&[(HIP_X, -0.14), (HIP_Y, 0.64), (HIP_Z, -0.08), (CHEST_PITCH, 0.3)]).foot(1, [0.15, 0.0, -0.22]).on(0, -0.44).arm(1, 0.5, 0.5, 0.6))
        .key(0.34, Out, ride().with(&[(HIP_X, -0.12), (HIP_Y, 0.58), (HIP_Z, -0.08), (CHEST_PITCH, 0.35)]).foot(1, [0.15, 0.0, -0.22]).on(0, -0.44).arm(1, 0.7, 0.55, 0.7))
        .key(0.54, InOut, stood.with(&[(HIP_Z, -0.08), (CHEST_PITCH, 0.12)]).foot(1, [0.15, 0.0, -0.2]).foot(0, [-0.15, 0.12, -0.05]))
        .key(0.68, InOut, stood.with(&[(HIP_Z, -0.06)]).foot(1, [0.15, 0.0, -0.2]))
        .key(0.82, InOut, stood.with(&[(HIP_Z, -0.02)]).foot(1, [0.15, 0.09, -0.08]))
        .key(0.96, InOut, stood)
        .deck(0.0, Lin, flat)
        .deck(0.26, Lin, flat)
        .deck(0.33, Snap, flat.with(&[(B_PITCH, 0.52), (B_Y, -TIP.1)]))
        .deck(0.54, Flow, stood.with(&[(B_PITCH, LEANT - 0.25)]))
        .deck(0.68, Back, stood)
        .puff(0.32, -0.5, 0.25)
        .done()
}

/// Down with it and on: a hop, the board swung down flat under his feet while he's up, and he lands on it.
fn put_down() -> Clip {
    let stood = stand();
    let flat = about(ride(), -TIP.0, TIP.1);
    let (up, hang) = (0.24, 0.5);
    let carried = stood.with(&[(B_Y, -TIP.1 + 0.12), (B_PITCH, LEANT - 0.1)]);
    let hop = hover(ride().with(&[(HIP_Y, 0.84), (HIP_X, 0.0), (CHEST_PITCH, 0.3), (KNEES, 0.9)]), 0.26);
    Take::new("put-down", Kind::Link, Holding, OnBoard)
        .key(0.0, Lin, stood)
        .key(0.14, InOut, stood.with(&[(HIP_Y, 0.6), (CHEST_PITCH, 0.4), (KNEES, 0.8), (HEAD_NOD, 0.2), (HEAD_LOOK, -0.4)]).arm(0, -0.4, 0.3, 0.4))
        .key(up, Out, stood.with(&[(HIP_Y, 0.74), (CHEST_PITCH, 0.1)]).arm(0, 0.4, 0.9, 0.4))
        .air(up, hang, 0.34)
        .key(up + 0.14, Out, hop.arm(0, 0.2, 1.2, 0.5).arm(1, 0.4, 0.7, 0.9).grab(1, 1.0, NOSE))
        .key(up + 0.28, InOut, hop.arm(0, 0.2, 1.3, 0.5).arm(1, 0.6, 0.5, 0.6).grab(1, 0.0, NOSE))
        .key(up + hang - 0.1, InOut, hover(ride().with(&[(HIP_Y, 0.8), (KNEES, 0.6)]), 0.17).arms(0.25, 1.05, 0.35))
        .key(up + hang, In, touch())
        .key(up + hang + 0.1, Out, squat().with(&[(HIP_Y, 0.54)]))
        .key(up + hang + LANDING, Back, ride())
        .deck(0.0, Lin, stood)
        .deck(0.2, InOut, carried)
        .deck(up + 0.1, InOut, carried.with(&[(B_Y, -TIP.1 + 0.2)]))
        .deck(up + 0.3, InOut, flat.with(&[(B_Y, 0.02)]))
        .deck(up + hang, InOut, flat)
        .puff(up + hang, 0.0, 0.4)
        .done()
}

// --- Idling on the board --------------------------------------------------------------------------------------------------------

/// Tic-tacs on the spot: its nose lifted and swung well round one way and the other, his shoulders the other way each time, his
/// arms out and going with them.
fn tic_tac() -> Clip {
    let on_back = about(ride(), -AXLE, 0.0);
    let lift = |yaw: f32| on_back.with(&[(B_PITCH, 0.3), (B_YAW, yaw), (HIP_X, -0.17), (HIP_Z, -0.14 * yaw), (HIP_Y, 0.76), (CHEST_YAW, -yaw * 0.9), (HIP_YAW, yaw * 0.5), (HEAD_LOOK, yaw * 0.3), (CHEST_ROLL, 0.1)]).arm(0, 0.2 + yaw * 0.9, 1.05, 0.45).arm(1, 0.2 - yaw * 0.9, 1.05, 0.45);
    let down = |yaw: f32| on_back.with(&[(B_YAW, yaw), (HIP_Z, -0.12 * yaw), (HIP_Y, 0.69), (CHEST_YAW, -yaw * 0.4), (HIP_YAW, yaw * 0.5), (CHEST_PITCH, 0.32)]).arms(0.3, 0.7, 0.6);
    let mut take = Take::idle("tic-tac").key(0.0, Lin, on_back).key(0.12, InOut, lift(0.0));
    let mut t = 0.12;
    for (to, back) in [(0.75f32, 0.5f32), (-0.75, -0.5), (0.7, 0.45), (-0.6, -0.3)] {
        take = take.key(t + 0.15, InOut, lift(to)).key(t + 0.23, In, down(to)).key(t + 0.35, Out, lift(back)).puff(t + 0.23, 0.3, 0.12);
        t += 0.35;
    }
    take.key(t + 0.14, InOut, lift(0.0)).key(t + 0.22, In, on_back.with(&[(HIP_Y, 0.7), (CHEST_PITCH, 0.3)])).key(t + 0.5, Back, on_back).puff(t + 0.22, 0.24, 0.15).done()
}

/// Rocked from heel to toe, side on to us so that it shows: a quarter turn on his back wheels, over on its toe edge, back on its
/// heel edge and too far, his arms round and round for it; saved; and round to us again.
fn rock() -> Clip {
    let on_back = about(ride(), -AXLE, 0.0);
    // Side on, facing the screen's right, his helmet round to us.
    let turned = |p: Pose| p.with(&[(ROOT_YAW, -FRAC_PI_2), (HEAD_LOOK, 0.5)]);
    // On an edge: the wheels of that side on the ground, and him leant over it. The way he faces, for a positive lean.
    let over = |lean: f32, swing: f32| {
        turned(ride())
            .with(&[(B_ROLL, -lean), (B_Y, 0.13 * lean.abs()), (HIP_Z, -0.24 * lean), (HIP_Y, 0.75), (HIP_PITCH, 0.5 * lean), (CHEST_PITCH, 0.14 + 0.9 * lean), (HEAD_NOD, -0.1 - 0.5 * lean), (KNEES, 0.5)])
            .arms(swing, 0.45, 0.35)
    };
    let home = 0.15 + TAU;
    Take::idle("rock")
        .key(0.0, Lin, on_back)
        .key(0.12, InOut, on_back.with(&[(B_PITCH, 0.25), (HIP_X, -0.14), (ROOT_YAW, -0.3)]).arms(0.3, 0.9, 0.5))
        .key(0.3, InOut, turned(on_back).with(&[(B_PITCH, 0.2), (HIP_X, -0.12)]).arms(0.3, 0.9, 0.5))
        .key(0.38, In, turned(on_back))
        .key(0.62, InOut, over(0.32, -0.7))
        .key(0.76, InOut, over(0.28, -0.6))
        // Back, and too far: his arms round and round.
        .key(1.04, InOut, over(-0.4, 1.2))
        .key(1.18, Lin, over(-0.46, 2.6))
        .key(1.32, Lin, over(-0.48, 4.0))
        .key(1.46, Lin, over(-0.4, 5.4))
        .key(1.62, Out, over(0.14, home + 0.3))
        .key(1.86, InOut, turned(on_back).arms(home, 0.38, 0.5))
        // And round to us again.
        .key(1.98, InOut, turned(on_back).with(&[(B_PITCH, 0.25), (HIP_X, -0.14), (ROOT_YAW, -1.3)]).arms(home + 0.15, 0.9, 0.5))
        .key(2.16, InOut, on_back.with(&[(B_PITCH, 0.2), (HIP_X, -0.12), (ROOT_YAW, -0.1)]).arms(home + 0.15, 0.9, 0.5))
        .key(2.24, In, on_back.arms(home + 0.1, 0.6, 0.5))
        .key(2.5, Back, on_back.arms(home, 0.38, 0.5))
        .puff(0.38, 0.0, 0.2)
        .puff(2.24, 0.0, 0.2)
        .done()
}

/// A shuffle on the deck: his toes in and his feet together, his toes out and his feet apart, on the beat; his hips and his
/// helmet with it.
fn shuffle() -> Clip {
    let beat = |open: f32, side: f32| {
        ride()
            .with(&[(HIP_Y, 0.72 + 0.03 * open), (HIP_X, -0.04 + 0.05 * side), (HIP_ROLL, 0.08 * side), (CHEST_ROLL, -0.14 * side), (HEAD_TILT, 0.2 * side), (KNEES, 0.2 + 0.8 * open), (F0 + TOES, 0.6 * (2.0 * open - 1.0)), (F1 + TOES, -0.6 * (2.0 * open - 1.0))])
            .on(0, BACK + 0.13 * (1.0 - open) - 0.06 * open)
            .on(1, FRONT - 0.13 * (1.0 - open) + 0.08 * open)
            .arm(0, 0.5 * side, 0.7, 1.3)
            .arm(1, -0.5 * side, 0.7, 1.3)
    };
    let mut take = Take::idle("shuffle").key(0.0, Lin, ride());
    let mut t = 0.0;
    for (open, side) in [(0.0f32, 1.0f32), (1.0, -1.0), (0.0, 1.0), (1.0, -1.0), (0.0, -1.0), (1.0, 1.0), (0.0, -1.0), (1.0, 1.0)] {
        t += 0.19;
        take = take.key(t, InOut, beat(open, side));
    }
    take.key(t + 0.35, Back, ride()).done()
}

/// A long look round: side on to the screen's right and leant right out that way, a glove up over his visor, the other arm
/// back; the same the other way; nothing; and a shrug at us.
fn peer() -> Clip {
    // Leant out `way` (1: the screen's right), `far`.
    let out = |way: f32, far: f32| {
        let (near, off) = if way > 0.0 { (0, 1) } else { (1, 0) };
        ride()
            .with(&[(HIP_X, -0.04 - 0.12 * way * far), (HIP_Y, 0.74), (HIP_YAW, -0.8 * way), (CHEST_YAW, -0.45 * way), (HEAD_LOOK, -0.3 * way), (HIP_PITCH, 0.18 * far), (CHEST_PITCH, 0.25 + 0.35 * far), (HEAD_NOD, -0.2 - 0.3 * far), (KNEES, 0.4)])
            .arm(near, 2.2, 0.15, 0.6)
            .arm(off, -1.1, 0.3, 0.3)
    };
    let shrug = ride().with(&[(HIP_Y, 0.785), (CHEST_PITCH, 0.04), (HEAD_NOD, 0.0), (A0 + TWIST, -1.3), (A1 + TWIST, -1.3)]).arms(0.2, 1.3, 1.5);
    Take::idle("peer")
        .key(0.0, Lin, ride())
        .key(0.36, InOut, out(1.0, 0.5))
        .key(0.6, InOut, out(1.0, 1.0))
        .key(1.0, Lin, out(1.0, 1.0).plus(&[(HEAD_NOD, 0.1)]))
        // The other way, where the flag is: not so far, so that his helmet's clear of it.
        .key(1.45, InOut, out(-1.0, 0.4))
        .key(1.68, InOut, out(-1.0, 0.7))
        .key(2.08, Lin, out(-1.0, 0.7).plus(&[(HEAD_NOD, 0.1)]))
        .key(2.42, InOut, shrug)
        .key(2.72, Lin, shrug.plus(&[(HEAD_TILT, 0.2), (HIP_Y, 0.01)]))
        .key(3.0, InOut, ride())
        .done()
}

// --- Asked for by name, when something happens --------------------------------------------------------------------------------

/// The tank was flushed: a wave goodbye, up at the meter, with the arm that's against the sky.
fn flush() -> Clip {
    let up = looking(ride().with(&[(HIP_Y, 0.785), (CHEST_YAW, 0.3), (CHEST_ROLL, 0.06), (A1 + TWIST, -FRAC_PI_2)]), 0.5, -0.5);
    let wave = |bent: f32| up.arm(1, 0.1, 2.1, bent);
    Take::idle("flush")
        .when(When::Called)
        .key(0.0, Lin, ride())
        .key(0.24, InOut, wave(0.3))
        .key(0.38, InOut, wave(1.3))
        .key(0.52, InOut, wave(0.2))
        .key(0.66, InOut, wave(1.3))
        .key(0.8, InOut, wave(0.2))
        .key(0.94, InOut, wave(1.2))
        .key(1.04, InOut, wave(0.6))
        .key(1.36, InOut, ride())
        .done()
}

/// The tank's level went up, and so, once in a while, did he, in his suit: a look down, stock still,
/// knees in; a shiver all through him; a long breath out, his shoulders down, and a look round to see whether anybody saw.
fn shiver() -> Clip {
    let stiff = ride().with(&[(HIP_Y, 0.74), (CHEST_PITCH, 0.12), (HEAD_NOD, 0.35), (KNEES, -0.5)]).arms(0.15, 0.05, 0.5);
    let eased = ride().with(&[(HIP_Y, 0.745), (CHEST_PITCH, 0.16), (HEAD_NOD, 0.05), (HEAD_TILT, 0.12)]).arms(-0.05, 0.25, 0.25);
    Take::idle("shiver")
        .when(When::Called)
        .key(0.0, Lin, ride())
        .key(0.22, InOut, stiff)
        .key(1.0, Lin, stiff.with(&[(HEAD_NOD, 0.3)]))
        .key(1.22, InOut, eased)
        .key(1.45, InOut, eased.with(&[(HEAD_LOOK, -0.6)]))
        .key(1.68, InOut, eased.with(&[(HEAD_LOOK, 0.55)]))
        .key(1.92, InOut, ride())
        .extra(|t, _, p| {
            // The shiver: fast, from his hips up, at its worst in the middle of it.
            let k = within(t, 0.28, 1.0, 0.14);
            p.0[CHEST_ROLL] += 0.05 * (t * 57.0).sin() * k;
            p.0[HIP_X] += 0.012 * (t * 49.0).sin() * k;
            p.0[HEAD_TILT] += 0.06 * (t * 63.0).sin() * k;
            p.0[HIP_Y] -= 0.012 * (t * 41.0).sin().abs() * k;
        })
        .done()
}

/// How far from his spot he goes to be out of the picture (the home shot's edge is under 2.6 m off at his distance, at its widest),
/// and how long he's gone, in seconds.
pub(super) const RESTROOM_OUT: f32 = 3.9;
pub(super) const RESTROOM_AWAY: f32 = 30.0;

/// Gone to the restroom, as a rise is answered: a look round, off the board at his spot onto the
/// side `side` of it (1, the picture's right; -1, its left), and off that way at a hurry, knees together, hands in front; gone
/// `RESTROOM_AWAY` seconds, his board left where it was; back at a stroll, shoulders down; turned to us beside it, and a hop on.
/// The camera's home all through (mod.rs's `restroom`). How long each part is: `restroom_times`.
pub(super) fn restroom(side: f32) -> Clip {
    let (gone, back, home) = restroom_times();
    let free = afoot();
    let at = |p: Pose, x: f32, yaw: f32| p.with(&[(ROOT_X, x * side), (ROOT_YAW, yaw * side)]);
    // Facing the way he goes (his own -z): toward `side`, and back toward his spot.
    let (out, ret) = (-FRAC_PI_2, FRAC_PI_2);
    // In a hurry: knees in and bent, bent over a little, hands in front of him.
    let hurried = |p: Pose| p.with(&[(HIP_Y, 0.7), (KNEES, -0.7), (CHEST_PITCH, 0.3), (HEAD_NOD, -0.05)]).arms(0.55, 0.05, 0.9);
    // Relieved: tall, shoulders down, his arms swinging loose.
    let easy = |p: Pose| p.with(&[(HIP_Y, 0.74), (CHEST_PITCH, -0.04), (HEAD_NOD, -0.1)]);
    let mut take = Take::idle("restroom")
        .when(When::Called)
        .key(0.0, Lin, ride())
        // It hits him: a look down, a look toward where he'll go.
        .key(0.3, InOut, ride().with(&[(HEAD_NOD, 0.3), (KNEES, -0.4), (HIP_Y, 0.75)]))
        .key(0.65, InOut, ride().with(&[(HEAD_NOD, 0.0), (HEAD_LOOK, -0.9 * side), (KNEES, -0.5), (HIP_Y, 0.74)]))
        // Off the board, to its side.
        .key(0.95, InOut, at(hurried(stepping(free, if side > 0.0 { 0 } else { 1 }, 0.6)), 0.3, out))
        .key(1.15, InOut, at(hurried(free), 0.5, out));
    // Off, quick short steps.
    let (step, stride) = (0.2, 0.3);
    let mut x = 0.5;
    let mut t = 1.15;
    let mut foot = 0;
    while x < RESTROOM_OUT {
        t += step;
        x = (x + stride).min(RESTROOM_OUT);
        take = take.key(t, Lin, at(hurried(stepping(free, foot, 0.5)), x, out));
        foot = 1 - foot;
    }
    debug_assert!(t <= gone + 1e-3, "out of the picture by when he's gone");
    // Gone; back at a stroll, longer steps, slower.
    take = take.key(gone, Lin, at(free, RESTROOM_OUT, out)).key(back, Lin, at(free, RESTROOM_OUT, ret));
    let (step, stride) = (0.34, 0.42);
    let mut t = back;
    let mut x = RESTROOM_OUT;
    while x > 0.55 {
        t += step;
        x = (x - stride).max(0.5);
        take = take.key(t, Lin, at(easy(stepping(free, foot, 0.5)), x, ret));
        foot = 1 - foot;
    }
    // Turned to us beside the board; a hop sideways onto it.
    let hop = home - 0.75;
    take.key(hop - 0.45, InOut, at(easy(free), 0.5, 0.0))
        .key(hop - 0.2, InOut, at(free.with(&[(HIP_Y, 0.56), (CHEST_PITCH, 0.45), (KNEES, 0.8)]).arms(-0.5, 0.3, 0.3), 0.5, 0.0))
        .key(hop, Out, at(free.with(&[(HIP_Y, 0.74)]).arms(0.6, 0.9, 0.4), 0.42, 0.0))
        .air(hop, 0.42, 0.28)
        .key(hop + 0.22, InOut, hover(ride().with(&[(ROOT_PIVOT, 0.0), (HIP_Y, 0.8), (KNEES, 0.9), (ROOT_X, 0.18 * side)]), 0.22).arms(0.3, 1.2, 0.4))
        .key(hop + 0.42, InOut, touch().with(&[(ROOT_PIVOT, 0.0), (HIP_Y, 0.76)]))
        .key(hop + 0.52, Out, squat().with(&[(ROOT_PIVOT, 0.0), (HIP_Y, 0.54)]))
        .key(home, Back, ride())
        // His board, where he left it.
        .deck(0.0, Lin, ride())
        .deck(0.9, Lin, ride())
        .deck(0.912, Lin, ride().with(&[(B_FREE, 1.0)]))
        .deck(hop + 0.42, Lin, ride().with(&[(B_FREE, 1.0)]))
        .deck(hop + 0.432, Lin, ride())
        .done()
}

/// When in `restroom` he's gone (out of the picture), when he comes back into it, and when he's back on his board, in seconds.
pub(super) fn restroom_times() -> (f32, f32, f32) {
    let gone = 1.15 + 0.2 * ((RESTROOM_OUT - 0.5) / 0.3).ceil() + 0.1;
    let back = gone + RESTROOM_AWAY;
    let home = back + 0.34 * ((RESTROOM_OUT - 0.5) / 0.42).ceil() + 0.45 + 0.75;
    (gone, back, home)
}

/// Nobody's done anything for a while: his hands on his hips, his visor at us, and the board tapped under his back foot.
fn impatient() -> Clip {
    let on_back = about(ride(), -AXLE, 0.0);
    let waiting = on_back.with(&[(HIP_X, -0.14), (HIP_Y, 0.765), (HIP_ROLL, -0.08), (CHEST_ROLL, 0.1), (CHEST_PITCH, 0.08), (HEAD_NOD, 0.14), (HEAD_TILT, 0.2), (A0 + TWIST, 1.5), (A1 + TWIST, 1.5)]).arms(-0.25, 0.85, 1.9).on(0, TAIL + 0.02);
    let mut take = Take::idle("impatient").when(When::Called).key(0.0, Lin, on_back).key(0.36, InOut, waiting);
    let mut t = 0.4;
    for _ in 0..5 {
        take = take.key(t + 0.12, InOut, waiting.with(&[(B_PITCH, 0.2)]).plus(&[(HIP_Y, 0.006)])).key(t + 0.19, In, waiting).puff(t + 0.19, 0.24, 0.08);
        t += 0.34;
    }
    take.key(t + 0.1, Lin, waiting.plus(&[(HEAD_TILT, -0.3)])).key(t + 0.5, InOut, on_back).done()
}

// --- Idling beside it -----------------------------------------------------------------------------------------------------------

/// Standing with it: a look round at Earth, up over his left shoulder (where it is, from his spot), and back.
fn look_at_earth() -> Clip {
    let s = stand();
    let turned = s.with(&[(CHEST_YAW, -0.75), (HIP_YAW, -0.25), (HEAD_LOOK, -0.75), (HEAD_NOD, -0.5), (CHEST_PITCH, -0.06)]).arm(0, 0.3, 0.2, 0.3);
    Take::beside("earth").key(0.0, Lin, s).key(0.4, InOut, turned).key(1.9, InOut, turned.plus(&[(HEAD_TILT, 0.12), (HEAD_NOD, -0.05)])).key(2.35, InOut, s).done()
}

/// Standing with it: he sets it spinning on its tail under his palm, and stops it.
fn spin_it() -> Clip {
    let s = stand();
    let up = s.with(&[(B_PITCH, FRAC_PI_2)]);
    let palm = [TIP.0 + 0.02, TIP.1 - 0.06, 0.0];
    let watching = looking(s, -0.5, 0.25);
    Take::beside("spin-it")
        .key(0.0, Lin, s)
        .key(0.2, InOut, watching.with(&[(CHEST_YAW, -0.2)]).arm(1, 0.25, 0.75, 0.9).grab(1, 1.0, palm))
        .key(0.32, Snap, watching.with(&[(CHEST_YAW, 0.1)]).arm(1, 0.1, 0.6, 0.4).grab(1, 1.0, palm))
        .key(1.7, Lin, watching.arm(1, 0.1, 0.6, 0.4).grab(1, 1.0, palm))
        .key(1.95, InOut, s)
        .deck(0.0, Lin, s)
        .deck(0.2, InOut, up.with(&[(B_ROLL, FRAC_PI_2 - 0.5)]))
        .deck(1.7, Out, up.with(&[(B_ROLL, FRAC_PI_2 + 3.0 * TAU)]))
        .deck(1.95, InOut, s.with(&[(B_ROLL, FRAC_PI_2 + 3.0 * TAU)]))
        .done()
}

/// Standing with it: the time, on his wrist. The board's leant against his side and let go of, and his left forearm's up
/// beside his helmet, against the sky, his visor round at it; it's stopped: shaken out, twice; held to his helmet to hear if
/// it's going; and the board's taken up again.
fn wrist() -> Clip {
    let s = stand();
    // The board against his side, his hand off it; his arm out from the shoulder and its forearm up, as far as `bent`.
    let free = s.with(&[(B_PITCH, LEANT + 0.3), (A1 + TWIST, -FRAC_PI_2)]).grab(1, 0.0, NOSE);
    let up = |bent: f32, look: f32| free.with(&[(HIP_Y, 0.725), (HIP_X, -0.02), (HEAD_LOOK, -look), (HEAD_TILT, -0.12), (CHEST_ROLL, -0.06)]).arm(1, 0.25, 1.55, bent);
    let to_helmet = free.with(&[(HIP_Y, 0.725), (HIP_X, -0.02), (HEAD_LOOK, -0.2), (HEAD_TILT, -0.32), (CHEST_ROLL, -0.1)]).arm(1, 0.3, 2.05, 2.25);
    Take::beside("wrist")
        .key(0.0, Lin, s)
        .key(0.2, InOut, s.with(&[(B_PITCH, LEANT + 0.3), (HIP_Y, 0.72)]).arm(1, 0.3, 0.9, 0.8).grab(1, 0.3, NOSE))
        .key(0.44, InOut, up(1.7, 0.9))
        .key(0.86, Lin, up(1.75, 0.95).plus(&[(HEAD_NOD, 0.08)]))
        .key(0.98, InOut, up(0.5, 0.6))
        .key(1.1, InOut, up(1.7, 0.6))
        .key(1.22, InOut, up(0.5, 0.6))
        .key(1.34, InOut, up(1.7, 0.6))
        .key(1.58, InOut, to_helmet)
        .key(2.0, Lin, to_helmet.plus(&[(HEAD_TILT, -0.06), (HIP_Y, -0.01)]))
        .key(2.24, InOut, s.with(&[(B_PITCH, LEANT + 0.3), (HIP_Y, 0.72)]).arm(1, 0.3, 0.9, 0.8).grab(1, 0.4, NOSE))
        .key(2.46, InOut, s)
        .done()
}

/// Standing with it: flipped up over his head, end over end, while he hops round with his back to us; caught across his back in
/// both hands, its underside our way; and round again with it to where it stood.
fn behind_back() -> Clip {
    let s = stand();
    let round = |p: Pose, a: f32| p.with(&[(ROOT_YAW, a)]);
    let (l, r) = ([0.26, 0.1, 0.13], [-0.26, 0.1, 0.13]);
    // His back to us, and the board across it, its wheels our way: a hand on it over each shoulder, his helmet round at us.
    let across = round(board_at(s, [0.0, 1.02, 0.46], 0.0, TAU + 0.12, 1.5 * PI), PI).with(&[(HEAD_LOOK, 1.1), (CHEST_PITCH, -0.04)]).foot(0, [-0.2, 0.0, 0.0]).foot(1, [0.2, 0.0, 0.0]).arms(-0.6, 0.5, 1.6).grab(1, 1.0, l).grab(0, 1.0, r);
    let (up, hang) = (0.27, 0.48);
    let down = up + hang;
    let (again, back) = (1.56, 1.56 + hang);
    Take::beside("behind-back")
        .key(0.0, Lin, s)
        .key(0.14, InOut, s.with(&[(HIP_Y, 0.64), (CHEST_PITCH, 0.22), (B_PITCH, LEANT + 0.08)]))
        .key(up, Out, board_at(looking(s, -0.3, -0.4), [0.5, 1.05, -0.05], 0.0, LEANT + 0.3, FRAC_PI_2).with(&[(HIP_Y, 0.75)]).arm(1, 0.8, 1.7, 0.2))
        .air(up, hang, 0.16)
        .key(up + 0.2, Flow, round(board_at(looking(s, 0.0, -0.6), [0.22, 1.9, 0.14], 0.0, LEANT + 2.0, PI), 1.3).with(&[(F0 + FY, 0.08), (F1 + FY, 0.08)]).arm(1, 0.3, 1.9, 0.4).grab(1, 0.0, l).arm(0, 0.3, 1.6, 0.5).grab(0, 0.0, r))
        .key(down, InOut, across)
        .key(down + 0.1, Out, across.with(&[(HIP_Y, 0.67)]).plus(&[(B_Y, -0.04)]))
        .key(down + 0.3, Back, across)
        .key(1.36, Lin, across.plus(&[(HEAD_TILT, 0.12)]))
        // And round again, the board with him.
        .key(again - 0.1, InOut, across.with(&[(HIP_Y, 0.64)]))
        .key(again, Out, across.with(&[(HIP_Y, 0.75)]).grab(0, 0.4, r))
        .air(again, hang, 0.16)
        .key(again + 0.22, Flow, round(board_at(s, [0.55, 0.98, 0.3], 0.0, TAU + 1.0, TAU), PI + 1.5).with(&[(F0 + FY, 0.08), (F1 + FY, 0.08)]).arm(1, 0.2, 0.9, 0.6).grab(1, 1.0, [0.36, 0.1, 0.05]).grab(0, 0.0, r))
        .key(back, InOut, round(s, TAU).with(&[(B_PITCH, LEANT + TAU), (B_ROLL, 2.5 * PI), (HIP_Y, 0.72)]))
        .key(back + 0.1, Out, round(s, TAU).with(&[(B_PITCH, LEANT + TAU), (B_ROLL, 2.5 * PI), (HIP_Y, 0.68), (CHEST_PITCH, 0.14)]))
        .key(back + 0.34, Back, round(s, TAU).with(&[(B_PITCH, LEANT + TAU), (B_ROLL, 2.5 * PI)]))
        .puff(down, 0.0, 0.3)
        .puff(back, 0.0, 0.3)
        .done()
}

/// Standing with it: tossed up and caught on a fingertip under its tail, and kept up there, turning, as long as he can chase it.
fn fingertip() -> Clip {
    let s = stand();
    let tip = [-TIP.0, TIP.1 - 0.02, 0.0];
    let up = |turn: f32| looking(board_on_tail(s, [0.58, 1.12, -0.16], FRAC_PI_2, FRAC_PI_2 + turn), -0.45, -0.5).with(&[(HIP_Y, 0.72), (CHEST_ROLL, -0.06)]).arm(1, 0.7, 0.5, 1.4).grab(1, 1.0, tip).arm(0, 0.1, 1.1, 0.3);
    let (from, until) = (0.5, 2.25);
    Take::beside("fingertip")
        .key(0.0, Lin, s)
        .key(0.14, InOut, s.with(&[(HIP_Y, 0.66), (CHEST_PITCH, 0.2), (B_PITCH, FRAC_PI_2)]))
        .key(0.3, Out, board_on_tail(looking(s, -0.4, -0.4), [0.6, 1.3, -0.12], FRAC_PI_2, FRAC_PI_2).with(&[(HIP_Y, 0.75)]).arm(1, 0.9, 0.9, 0.9).grab(1, 0.0, NOSE))
        .key(from, In, up(0.0))
        .key(0.6, Out, up(0.3).plus(&[(HIP_Y, -0.04), (B_Y, -0.05)]))
        .key(until, Lin, up(TAU))
        .key(until + 0.2, In, s.with(&[(B_ROLL, FRAC_PI_2 + TAU), (HIP_Y, 0.72)]))
        .key(until + 0.3, Out, s.with(&[(B_ROLL, FRAC_PI_2 + TAU), (HIP_Y, 0.69), (CHEST_PITCH, 0.14)]))
        .key(until + 0.55, InOut, s.with(&[(B_ROLL, FRAC_PI_2 + TAU)]))
        .extra(move |t, _, p| {
            // It's never still up there: it leans, and his hand and all of him go after it.
            let k = within(t, from + 0.15, until, 0.25);
            let (w, after) = (wobble(t * 0.8) * k, wobble((t - 0.14) * 0.8) * k);
            p.0[B_PITCH] += 0.12 * w;
            p.0[B_X] -= 0.11 * after;
            p.0[HIP_X] -= 0.06 * after;
            p.0[CHEST_ROLL] -= 0.1 * w;
            p.0[A0 + RAISE] += 0.35 * w;
            p.0[HEAD_TILT] -= 0.12 * w;
            p.0[B_Y] += 0.02 * (t * 7.0).sin() * k;
        })
        .puff(until + 0.2, STOOD, 0.2)
        .done()
}

/// Standing with it: played. Its tail at his hip and its nose up in his left hand, his right going up and down across it, his
/// helmet with the beat; and one big last chord.
fn guitar() -> Clip {
    let s = stand();
    let slung = |nose_up: f32, strum: f32| {
        board_on_tail(s, [-0.46, 0.74, -0.31], nose_up, FRAC_PI_2).with(&[(HIP_Y, 0.7), (CHEST_PITCH, 0.12), (KNEES, 0.6)]).foot(0, [-0.24, 0.0, 0.0]).foot(1, [0.23, 0.0, 0.0]).arm(0, 0.8, 0.2, 1.3).grab(0, 1.0, [-0.12, 0.0, strum])
    };
    let mut take = Take::beside("guitar").key(0.0, Lin, s).key(0.34, InOut, slung(0.5, -0.1));
    let mut t = 0.4;
    for i in 0..8 {
        let down = i % 2 == 0;
        let hit = slung(if down { 0.44 } else { 0.54 }, if down { 0.11 } else { -0.1 }).plus(&[(HIP_Y, if down { -0.035 } else { 0.0 }), (HEAD_NOD, if down { 0.36 } else { -0.05 }), (CHEST_PITCH, if down { 0.1 } else { 0.0 }), (HIP_X, if i % 4 < 2 { 0.03 } else { -0.03 })]);
        t += 0.13;
        take = take.key(t, if down { In } else { Out }, hit);
    }
    // The last chord: leant back, its nose up, his arm right round and down across it.
    let back = slung(0.95, -0.1).with(&[(HIP_PITCH, -0.22), (CHEST_PITCH, -0.2), (HEAD_NOD, -0.35), (HIP_Y, 0.72)]);
    take.key(t + 0.2, InOut, back.arm(0, 0.3, 2.7, 0.2).grab(0, 0.0, [-0.12, 0.0, -0.1]))
        .key(t + 0.36, In, back.with(&[(HIP_Y, 0.62), (HEAD_NOD, 0.3), (CHEST_PITCH, 0.0)]).grab(0, 1.0, [-0.12, 0.0, 0.12]))
        .key(t + 0.7, Lin, back.with(&[(HIP_Y, 0.63), (HEAD_NOD, 0.34), (CHEST_PITCH, 0.0)]).grab(0, 1.0, [-0.12, 0.0, 0.12]).arm(0, 0.4, 0.3, 0.6))
        .key(t + 1.1, InOut, s)
        .done()
}

/// Standing with it: a stretch. Up over his head in both hands, a bend to one side and to the other, and up on his toes.
fn stretch() -> Clip {
    let s = stand();
    let (l, r) = ([0.38, 0.06, 0.0], [-0.38, 0.06, 0.0]);
    // Over his head, level, and bent `a` to one side with it (to the screen's left, for a positive bend).
    let over = |a: f32| {
        board_at(s, [-0.98 * a.sin(), 0.76 + 1.0 * a.cos(), -0.18], 0.0, a, 0.7).with(&[(HIP_X, 0.07 * a / 0.4), (HIP_ROLL, 0.3 * a), (CHEST_ROLL, 0.7 * a), (HEAD_NOD, -0.1), (HIP_Y, 0.745)]).arms(2.6, 0.2, 0.3).grab(1, 1.0, l).grab(0, 1.0, r)
    };
    Take::beside("stretch")
        .key(0.0, Lin, s)
        .key(0.3, InOut, board_at(s, [0.0, 1.05, -0.36], 0.0, 0.0, FRAC_PI_2).arms(1.0, 0.2, 0.9).grab(1, 1.0, l).grab(0, 1.0, r))
        .key(0.6, InOut, over(0.0))
        .key(0.75, Lin, over(0.0).plus(&[(B_Y, 0.02)]))
        .key(1.1, InOut, over(0.42))
        .key(1.4, Lin, over(0.46))
        .key(1.85, InOut, over(-0.42))
        .key(2.15, Lin, over(-0.46))
        .key(2.45, InOut, over(0.0).with(&[(CHEST_PITCH, -0.16), (HEAD_NOD, -0.4)]).plus(&[(B_Y, 0.03), (B_Z, 0.08)]))
        .key(2.7, Lin, over(0.0).with(&[(CHEST_PITCH, -0.18), (HEAD_NOD, -0.42)]).plus(&[(B_Y, 0.03), (B_Z, 0.08)]))
        .key(2.95, InOut, board_at(s, [0.3, 1.0, -0.3], 0.0, 0.9, FRAC_PI_2).arms(1.0, 0.2, 0.9).grab(1, 1.0, [0.44, 0.1, 0.0]).grab(0, 0.5, r))
        .key(3.25, InOut, s)
        .done()
}

/// Sat on the board: laid down behind his heels and sat on, knees up; and up again with it. With a `mug`, while the urine
/// processor's distilling: brought out from behind his back, drunk from twice (the second time to the last drop), and put away;
/// without one, a lean back on his hands and a look round.
fn sitting(name: &'static str, mug: bool) -> Clip {
    let s = stand();
    let flat = about(ride(), -TIP.0, TIP.1).with(&[(B_Z, 0.27)]);
    let feet = |p: Pose| p.foot(0, [-0.2, 0.0, -0.2]).foot(1, [0.2, 0.0, -0.2]);
    // The board's channels of `to`, on `p`.
    let board_of = |p: Pose, to: Pose| Pose(std::array::from_fn(|c| if BOARD.contains(&c) { to.0[c] } else { p.0[c] }));
    let sat = feet(board_of(s, flat)).with(&[(HIP_Y, 0.275), (HIP_Z, 0.25), (HIP_PITCH, -0.1), (CHEST_PITCH, 0.4), (HEAD_NOD, -0.2), (KNEES, 0.45)]).arms(0.95, 0.25, 0.7).grab(1, 0.0, NOSE);
    let mut take = Take::beside(name)
        .key(0.0, Lin, s)
        // Laid down: let go of halfway, and it drops the rest.
        .key(0.3, InOut, board_on_tail(s, [0.1, 0.0, 0.2], 0.55, 0.6).with(&[(HIP_Y, 0.6), (CHEST_PITCH, 0.6), (CHEST_ROLL, -0.3), (HEAD_NOD, 0.2), (HEAD_LOOK, -0.4), (KNEES, 0.7)]).grab(1, 0.6, NOSE))
        .key(0.48, In, board_of(s, flat).with(&[(HIP_Y, 0.62), (CHEST_PITCH, 0.5), (KNEES, 0.7)]).arm(1, 0.5, 0.5, 0.6).grab(1, 0.0, NOSE))
        .puff(0.48, 0.0, 0.25)
        // And sat on: a step forward, and down.
        .key(0.72, InOut, feet(board_of(s, flat)).with(&[(HIP_Y, 0.5), (HIP_Z, 0.12), (CHEST_PITCH, 0.7), (KNEES, 0.6)]).arms(0.9, 0.4, 0.6).grab(1, 0.0, NOSE).plus(&[(F0 + FY, 0.05)]))
        .key(0.92, In, sat.plus(&[(HIP_Y, 0.02)]))
        .key(1.0, Out, sat.plus(&[(HIP_Y, -0.012), (CHEST_PITCH, 0.12)]))
        .key(1.2, Back, sat)
        .puff(0.92, 0.0, 0.3);
    let mut t = 1.2;
    if mug {
        let behind = sat.arm(0, -1.0, 0.35, 0.9).with(&[(CHEST_YAW, 0.25), (HEAD_LOOK, 0.4), (HEAD_NOD, 0.1)]);
        let had = sat.arm(0, 0.8, 0.12, 1.5).with(&[(A0 + TWIST, 0.5), (PROP, 1.0)]);
        let sip = |tipped: f32| had.arm(0, 1.3, 0.25, 2.3).with(&[(A0 + TWIST, 1.0), (PROP_TIP, tipped), (HEAD_NOD, -0.2 - 0.3 * tipped), (CHEST_PITCH, 0.4 - 0.25 * tipped), (HIP_PITCH, -0.1 - 0.12 * tipped)]);
        take = take
            .key(t + 0.3, InOut, behind)
            .key(t + 0.36, Lin, behind.with(&[(PROP, 1.0)]))
            .key(t + 0.7, InOut, had.with(&[(HEAD_NOD, 0.25)]))
            .key(t + 1.0, Lin, had.with(&[(HEAD_NOD, 0.3)]))
            .key(t + 1.35, InOut, sip(0.5))
            .key(t + 2.0, Lin, sip(0.75))
            .key(t + 2.35, InOut, had.with(&[(HEAD_NOD, -0.1), (HEAD_TILT, 0.12)]))
            // That's the stuff: a look at us, the mug lifted to us.
            .key(t + 2.8, InOut, had.with(&[(HEAD_NOD, 0.1), (HEAD_TILT, -0.1)]).arm(0, 1.1, 0.5, 1.2))
            .key(t + 3.2, InOut, had.with(&[(HEAD_NOD, 0.2)]))
            .key(t + 3.5, InOut, sip(0.8))
            .key(t + 3.9, Lin, sip(1.35))
            .key(t + 4.3, Lin, sip(1.5))
            .key(t + 4.65, InOut, had.with(&[(HEAD_NOD, 0.3)]))
            .key(t + 5.0, InOut, behind.with(&[(PROP, 1.0)]))
            .key(t + 5.06, Lin, behind)
            .key(t + 5.4, InOut, sat);
        t += 5.4;
    } else {
        let back = sat.with(&[(HIP_PITCH, -0.34), (CHEST_PITCH, 0.12), (HEAD_NOD, -0.3)]).arms(-0.75, 0.4, 0.15);
        take = take
            .key(t + 0.45, InOut, back)
            .key(t + 0.9, InOut, looking(back, -0.6, -0.55))
            .key(t + 1.5, Lin, looking(back, -0.6, -0.6).plus(&[(F1 + FY, 0.06), (F1 + POINT, -0.3)]))
            .key(t + 1.7, InOut, looking(back, -0.5, -0.55))
            .key(t + 1.9, InOut, looking(back, 0.3, -0.2).plus(&[(F0 + FY, 0.06), (F0 + POINT, -0.3)]))
            .key(t + 2.1, InOut, looking(back, 0.3, -0.2))
            .key(t + 2.5, InOut, sat);
        t += 2.5;
    }
    // Up: forward onto his feet, a step back, and the board's nose up into his hand as he straightens.
    take.key(t + 0.25, InOut, sat.with(&[(HIP_Y, 0.36), (HIP_Z, 0.1), (CHEST_PITCH, 0.85), (HEAD_NOD, -0.5)]).arms(1.1, 0.4, 0.4).grab(1, 0.0, NOSE))
        .key(t + 0.5, InOut, feet(board_of(s, flat)).with(&[(HIP_Y, 0.6), (HIP_Z, -0.04), (CHEST_PITCH, 0.6), (CHEST_ROLL, -0.3), (HEAD_LOOK, -0.4), (KNEES, 0.7)]).arm(1, 0.5, 0.45, 0.4).grab(1, 0.5, NOSE))
        .key(t + 0.74, InOut, board_on_tail(s, [0.1, 0.0, 0.2], 0.55, 0.6).with(&[(HIP_Y, 0.62), (CHEST_PITCH, 0.5), (CHEST_ROLL, -0.25), (KNEES, 0.7)]).foot(0, [-0.15, 0.05, -0.08]).foot(1, [0.2, 0.0, -0.2]))
        .key(t + 0.96, InOut, s.foot(1, [0.15, 0.05, -0.08]).with(&[(B_PITCH, LEANT - 0.2)]))
        .key(t + 1.16, Back, s)
        .done()
}

/// The signal's lost: the board held up as an aerial, its nose in his left hand and its tail in the sky, tilted about for
/// reception, a glove to his helmet to hear; there it is; and it's gone again.
fn aerial() -> Clip {
    let s = stand();
    // Its nose where his hand has it, and its tail `round` from straight up from there (toward the screen's right; as he
    // stands with it, it's nearly straight down), turned `turn` about its length.
    let held = |hand: [f32; 3], round: f32, turn: f32| board_on_tail(s, [hand[0] + 0.98 * round.sin(), hand[1] + 0.98 * round.cos(), hand[2]], 1.5 * PI - round, FRAC_PI_2 + turn);
    let up = |tilt: f32, turn: f32| {
        held([0.48, 1.72, -0.05], tilt, turn).with(&[(HIP_Y, 0.745), (HIP_X, 0.03), (CHEST_ROLL, 0.07 - 0.2 * tilt), (HEAD_TILT, 0.22), (HEAD_NOD, 0.05), (A0 + TWIST, -FRAC_PI_2)]).arm(1, 0.3, 2.6, 0.3).arm(0, 0.2, 2.4, 2.0)
    };
    // Swung up there, its tail out and round, and back down the same way.
    let swung = held([0.53, 1.28, -0.03], 1.75, 0.0).with(&[(HIP_Y, 0.7), (CHEST_ROLL, -0.1)]).arm(1, 0.3, 1.6, 0.6).arm(0, 0.1, 0.7, 0.6);
    Take::beside("aerial")
        .when(When::Lost)
        .key(0.0, Lin, s)
        .key(0.28, InOut, swung)
        .key(0.55, InOut, up(0.0, 0.0))
        .key(0.9, InOut, up(0.42, 0.5))
        .key(1.05, Lin, up(0.42, 0.5))
        .key(1.4, InOut, up(-0.3, -0.4))
        .key(1.55, Lin, up(-0.3, -0.4))
        .key(1.8, InOut, up(0.22, 0.1))
        // There: nobody move.
        .key(1.95, InOut, up(0.14, 0.0).with(&[(HEAD_TILT, 0.3), (HIP_Y, 0.735)]))
        .key(2.5, Lin, up(0.14, 0.0).with(&[(HEAD_TILT, 0.32), (HIP_Y, 0.735), (HEAD_NOD, 0.12)]))
        // Gone.
        .key(2.7, InOut, up(0.1, 0.0).with(&[(HEAD_TILT, 0.0), (HEAD_NOD, 0.3), (CHEST_PITCH, 0.2), (HIP_Y, 0.71)]).arm(0, 0.1, 0.4, 0.5))
        .key(3.0, Lin, up(0.1, 0.0).with(&[(HEAD_TILT, 0.0), (HEAD_NOD, 0.32), (CHEST_PITCH, 0.2), (HIP_Y, 0.71)]).arm(0, 0.1, 0.3, 0.4))
        .key(3.25, InOut, swung)
        .key(3.5, InOut, s)
        .done()
}

/// The signal's lost: a tin can on a string, from behind his back, its string straight up off the top of the picture. Held to
/// his helmet; spoken into; listened to again; nobody; and away.
fn tin_can() -> Clip {
    let s = stand();
    let behind = looking(s, 0.5, 0.2).with(&[(CHEST_YAW, 0.25)]).arm(0, -1.0, 0.35, 0.9);
    let had = |p: Pose| p.with(&[(PROP, -1.0)]);
    let at_ear = had(s).with(&[(HEAD_TILT, 0.2), (CHEST_ROLL, 0.05), (A0 + TWIST, -FRAC_PI_2)]).arm(0, 0.2, 2.4, 2.0);
    let at_visor = |nod: f32| had(s).with(&[(A0 + TWIST, 1.0), (HEAD_NOD, nod), (CHEST_PITCH, 0.1 + 0.3 * nod)]).arm(0, 1.45, 0.3, 2.2);
    Take::beside("tin-can")
        .when(When::Lost)
        .key(0.0, Lin, s)
        .key(0.3, InOut, behind)
        .key(0.36, Lin, had(behind))
        .key(0.72, InOut, at_ear)
        .key(1.1, Lin, at_ear.plus(&[(HEAD_NOD, 0.1)]))
        .key(1.3, InOut, at_ear.plus(&[(HEAD_TILT, 0.08)]))
        .key(1.6, InOut, at_visor(0.1))
        .key(1.74, InOut, at_visor(0.3))
        .key(1.88, InOut, at_visor(0.05))
        .key(2.02, InOut, at_visor(0.3))
        .key(2.16, InOut, at_visor(0.05))
        .key(2.5, InOut, at_ear)
        .key(2.95, Lin, at_ear.plus(&[(HEAD_TILT, 0.1), (HEAD_NOD, 0.1)]))
        // Nobody: a shake of his helmet, and away with it.
        .key(3.1, InOut, at_ear.with(&[(HEAD_TILT, 0.0), (HEAD_LOOK, 0.35)]).arm(0, 0.6, 0.8, 1.6))
        .key(3.22, InOut, at_ear.with(&[(HEAD_TILT, 0.0), (HEAD_LOOK, -0.35)]).arm(0, 0.6, 0.8, 1.6))
        .key(3.34, InOut, at_ear.with(&[(HEAD_TILT, 0.0), (HEAD_LOOK, 0.3)]).arm(0, 0.6, 0.8, 1.6))
        .key(3.58, InOut, had(behind))
        .key(3.64, Lin, behind)
        .key(3.9, InOut, s)
        .done()
}

// --- Tricks -----------------------------------------------------------------------------------------------------------------------

impl Take {
    /// The wheels down at `t`, right down in it, and up again to rest by `t` + `LANDING`: a landing but the reach before it.
    fn down(self, t: f32, much: f32) -> Take {
        self.key(t, In, touch()).key(t + 0.1, Out, squat()).key(t + LANDING, Back, ride()).puff(t, 0.0, much)
    }
}

/// The ollie: six tenths of a second off the ground, the board levelled under his feet at the top.
fn ollie() -> Clip {
    let (up, hang) = (POP, 0.6);
    Take::trick("ollie")
        .popped(0.0, hang, 0.5, pop())
        .key(up + 0.12, Out, tuck(0.2).with(&[(B_PITCH, 0.16)]))
        .key(up + 0.3, Flow, tuck(0.25).with(&[(B_PITCH, -0.04)]).arms(0.3, 1.4, 0.4))
        .landed(up + hang, 0.5)
        .call(up, Trick::Ollie)
        .lands(up + hang)
        .done()
}

/// A flip trick: the pop, the flick, the board turning by itself (`yaw` about the vertical, `roll` about its length) for
/// `turning` seconds while his feet wait over it, the catch, and down.
fn flip(name: &'static str, trick: Trick, hang: f32, high: f32, yaw: f32, roll: f32, turning: f32) -> Clip {
    let up = POP;
    let (from, caught) = (up + 0.05, up + 0.05 + turning);
    let level = ride().with(&[(B_Y, 0.2)]);
    let turned = level.with(&[(B_YAW, yaw), (B_ROLL, roll)]);
    // The flick: the front foot off the nose's heel side for a kickflip and its toe side for a heelflip, the back one scooping
    // for a shove-it.
    let off = if roll >= 0.0 { 0.2 } else { -0.24 };
    let flick = hover(tuck(0.2), 0.5).foot(1, if roll != 0.0 { [0.5, 0.42, off] } else { [FRONT + 0.1, 0.52, -0.02] }).foot(0, if yaw != 0.0 { [BACK - 0.1, 0.5, 0.2] } else { [BACK - 0.04, 0.5, 0.03] });
    let waiting = hover(tuck(0.2), 0.52).with(&[(HIP_Y, 0.84), (CHEST_PITCH, 0.45), (HEAD_NOD, 0.1)]).arms(0.2, 1.45, 0.3);
    Take::trick(name)
        .popped(0.0, hang, high, pop())
        .key(from + 0.03, Out, flick)
        .key(from + 0.14, InOut, waiting)
        .key(caught - 0.02, Lin, waiting.plus(&[(HIP_Y, 0.02)]))
        // The catch: his feet slam it, and it gives under them.
        .key(caught + 0.05, In, tuck(0.2).with(&[(HIP_Y, 0.78)]).arms(0.3, 1.2, 0.5))
        .key(caught + 0.14, Out, tuck(0.22).arms(0.3, 1.3, 0.4))
        .landed(up + hang, 0.5)
        .deck(0.0, Lin, ride())
        .deck(0.22, Lin, ride())
        .deck(up, Out, pop())
        .deck(from, Out, level.with(&[(B_PITCH, 0.2), (B_Y, 0.16), (B_YAW, yaw * 0.03), (B_ROLL, roll * 0.03)]))
        .deck(caught, Lin, turned)
        .deck(caught + 0.05, Out, turned.with(&[(B_Y, 0.15)]))
        .deck(caught + 0.14, Out, turned.with(&[(B_Y, 0.22)]))
        .deck(up + hang - 0.12, InOut, turned.with(&[(B_Y, 0.03)]))
        .deck(up + hang, In, turned.with(&[(B_Y, 0.0)]))
        .call(from, trick)
        .lands(up + hang)
        .done()
}

/// The impossible: the board right round his back foot, nose over tail, out in front of his shins and turned a little our way,
/// where it can be seen to go.
fn impossible() -> Clip {
    let (up, hang) = (POP, 0.8);
    let (from, round) = (up + 0.06, 0.44);
    let caught = from + round;
    // Turned about where his back foot is.
    let wrap = |turned: f32, y: f32, z: f32| about(ride(), BACK, 0.16).with(&[(B_PITCH, turned), (B_Y, y), (B_Z, z), (B_YAW, -2.0 * z)]);
    let waiting = tuck(0.2).with(&[(HIP_Y, 0.88), (HIP_Z, 0.1), (CHEST_PITCH, 0.3), (HEAD_NOD, 0.3), (F0 + POINT, 0.5), (F1 + POINT, 0.2)]).foot(0, [BACK, 0.42, -0.24]).foot(1, [FRONT + 0.24, 0.66, 0.08]).arms(0.2, 1.45, 0.3);
    let part = |u: f32| 0.6 + (TAU - 0.6) * u;
    Take::trick("impossible")
        .popped(0.0, hang, 0.6, pop())
        .key(from + 0.08, Out, waiting)
        .key(caught - 0.03, Lin, waiting.plus(&[(HIP_Y, 0.02)]))
        .key(caught + 0.05, In, tuck(0.2).with(&[(HIP_Y, 0.78)]).arms(0.3, 1.2, 0.5))
        .key(caught + 0.14, Out, tuck(0.22).arms(0.3, 1.3, 0.4))
        .landed(up + hang, 0.5)
        .deck(0.0, Lin, ride())
        .deck(0.22, Lin, ride())
        .deck(up, Out, pop())
        .deck(from, Lin, wrap(part(0.0), 0.12, -0.06))
        .deck(from + round * 0.25, Lin, wrap(part(0.25), 0.26, -0.3))
        .deck(from + round * 0.75, Lin, wrap(part(0.75), 0.26, -0.3))
        .deck(caught, Lin, wrap(TAU, 0.2, 0.0))
        .deck(caught + 0.05, Out, wrap(TAU, 0.15, 0.0))
        .deck(caught + 0.14, Out, wrap(TAU, 0.22, 0.0))
        .deck(up + hang - 0.12, InOut, wrap(TAU, 0.03, 0.0))
        .deck(up + hang, In, wrap(TAU, 0.0, 0.0))
        .call(from, Trick::Impossible)
        .lands(up + hang)
        .done()
}

/// A balance, on the back wheels (`way` 1) or the front (-1), between `from` and `until`: the board never still, his arms
/// answering it, the wheels rolling a little under him one way and the other.
fn balance(t: f32, poise: Poise, p: &mut Pose, way: f32) {
    let (k, w) = (poise.on(t), poise.at(t));
    p.0[B_PITCH] += 0.07 * w;
    p.0[ROOT_X] += 0.05 * (t * 2.1 + 2.0).sin() * k;
    p.0[HIP_X] -= 0.03 * w * way;
    p.0[CHEST_ROLL] += 0.09 * w * way;
    p.0[A0 + RAISE] += 0.35 * w * way;
    p.0[A1 + RAISE] -= 0.35 * w * way;
    p.0[A0 + SWING] += 0.2 * (t * 6.1).sin() * k;
    p.0[A1 + SWING] -= 0.2 * (t * 6.1 + 0.8).sin() * k;
    p.0[HEAD_TILT] -= 0.1 * w * way;
}

fn manual() -> Clip {
    let on_back = about(ride(), -AXLE, 0.0);
    let up = on_back.with(&[(B_PITCH, 0.27), (HIP_X, -0.25), (HIP_Y, 0.74), (CHEST_PITCH, 0.3), (CHEST_ROLL, 0.12), (HEAD_LOOK, -0.3), (KNEES, 0.9)]).arms(0.1, 1.35, 0.25);
    let (from, until) = (0.26, 1.9);
    Take::trick("manual")
        .key(0.0, Lin, on_back)
        .key(0.12, InOut, on_back.with(&[(HIP_X, 0.04), (HIP_Y, 0.7)]).arms(0.4, 0.6, 0.6))
        .key(from, Out, up)
        .key(until, Lin, up)
        .key(until + 0.1, In, on_back.with(&[(HIP_Y, 0.72)]).arms(0.3, 0.9, 0.5))
        .key(until + 0.2, Out, on_back.with(&[(HIP_Y, 0.62), (CHEST_PITCH, 0.4)]).arms(0.5, 0.6, 0.6))
        .key(until + 0.5, Back, on_back)
        .extra(move |t, _, p| balance(t, Poise::manual(from, until, 0.25, 1.0), p, 1.0))
        .poise(Poise::manual(from, until, 0.25, 1.0))
        .puff(until + 0.1, 0.24, 0.2)
        .held(from, until, Trick::Manual)
        .lands(until + 0.1)
        .done()
}

fn nose_manual() -> Clip {
    let on_front = about(ride(), AXLE, 0.0);
    let up = on_front.with(&[(B_PITCH, -0.25), (HIP_X, 0.2), (HIP_Y, 0.74), (CHEST_PITCH, 0.34), (CHEST_ROLL, -0.14), (HEAD_LOOK, 0.3), (KNEES, 0.9)]).arm(0, -0.3, 1.2, 0.3).arm(1, 0.5, 1.4, 0.2).on(1, 0.3);
    let (from, until) = (0.26, 1.8);
    Take::trick("nose-manual")
        .key(0.0, Lin, on_front)
        .key(0.12, InOut, on_front.with(&[(HIP_X, -0.1), (HIP_Y, 0.7)]).arms(0.4, 0.6, 0.6).on(1, 0.3))
        .key(from, Out, up)
        .key(until, Lin, up)
        .key(until + 0.1, In, on_front.with(&[(HIP_Y, 0.72)]).arms(0.3, 0.9, 0.5))
        .key(until + 0.2, Out, on_front.with(&[(HIP_Y, 0.62), (CHEST_PITCH, 0.4)]).arms(0.5, 0.6, 0.6))
        .key(until + 0.5, Back, on_front)
        .extra(move |t, _, p| balance(t, Poise::manual(from, until, 0.25, 1.0), p, -1.0))
        .poise(Poise::manual(from, until, 0.25, 1.0))
        .puff(until + 0.1, -0.24, 0.2)
        .held(from, until, Trick::NoseManual)
        .lands(until + 0.1)
        .done()
}

/// An ollie turned all the way round, his chest leading: wound up the other way in the crouch, arms in to turn and out to stop.
fn spin() -> Clip {
    let (up, hang) = (POP, 0.85);
    let wound = crouch().with(&[(CHEST_YAW, 0.55), (HIP_YAW, 0.15), (HEAD_LOOK, -0.3)]).arm(0, -0.8, 0.5, 0.4).arm(1, 0.6, 0.6, 0.6);
    let round = |a: f32| [(ROOT_YAW, -a)];
    Take::trick("spin")
        .key(0.0, InOut, ride())
        .key(0.16, InOut, wound)
        .key(0.22, Lin, wound.plus(&[(HIP_Y, -0.02), (CHEST_YAW, -0.25)]).arm(0, -0.2, 0.7, 0.5).arm(1, 0.2, 0.8, 0.6))
        .key(up, InOut, pop().with(&[(CHEST_YAW, -0.25), (HEAD_LOOK, -0.6)]).arm(0, 0.4, 0.9, 0.6).arm(1, -0.1, 1.0, 0.5))
        .air(up, hang, 0.72)
        .key(up + 0.14, Lin, tuck(0.24).with(&[(CHEST_YAW, -0.45), (HEAD_LOOK, -0.7), (B_PITCH, 0.12)]).arms(0.9, 0.45, 1.5).with(&round(0.5)))
        .key(up + 0.4, Lin, tuck(0.28).with(&[(CHEST_YAW, -0.3), (HEAD_LOOK, -0.7)]).arms(0.9, 0.4, 1.6).with(&round(3.3)))
        .key(up + 0.62, Lin, tuck(0.24).with(&[(CHEST_YAW, -0.1), (HEAD_LOOK, -0.4)]).arms(0.5, 0.9, 0.8).with(&round(5.4)))
        .key(up + hang - 0.1, Out, reach().with(&[(CHEST_YAW, 0.15)]).arms(0.2, 1.4, 0.2).with(&round(TAU)))
        .key(up + hang, In, touch().with(&[(CHEST_YAW, 0.2)]).arms(0.3, 1.2, 0.3).with(&round(TAU)))
        .key(up + hang + 0.1, Out, squat().with(&[(CHEST_YAW, 0.25)]).with(&round(TAU)))
        .key(up + hang + LANDING, Back, ride().with(&round(TAU)))
        .puff(up + hang, 0.0, 0.6)
        .call(up, Trick::Spin)
        .lands(up + hang)
        .done()
}

/// Half way round and down backward, his pack to us; and straight out of that landing, the other half.
fn one_eighty() -> Clip {
    let hang = 0.6;
    let round = |a: f32| [(ROOT_YAW, a)];
    let wound = crouch().with(&[(CHEST_YAW, -0.5), (HIP_YAW, -0.15), (HEAD_LOOK, 0.3)]).arm(0, 0.6, 0.6, 0.6).arm(1, -0.8, 0.5, 0.4);
    let unwinding = wound.plus(&[(HIP_Y, -0.02), (CHEST_YAW, 0.3)]).arm(0, 0.2, 0.8, 0.55).arm(1, -0.2, 0.7, 0.5);
    let popping = pop().with(&[(CHEST_YAW, 0.25), (HEAD_LOOK, 0.6)]).arm(0, -0.1, 1.0, 0.5).arm(1, 0.4, 0.9, 0.6);
    let turning = tuck(0.22).with(&[(CHEST_YAW, 0.4), (HEAD_LOOK, 0.6), (B_PITCH, 0.1)]).arms(0.8, 0.6, 1.3);
    let coming = reach().with(&[(CHEST_YAW, -0.1), (HEAD_LOOK, 0.3)]).arms(0.2, 1.3, 0.25);
    let (up, again) = (POP, POP + hang + 0.38);
    Take::trick("180")
        .key(0.0, InOut, ride())
        .key(0.16, InOut, wound)
        .key(0.22, Lin, unwinding)
        .key(up, InOut, popping)
        .air(up, hang, 0.5)
        .key(up + 0.12, Lin, turning.with(&round(0.6)))
        .key(up + 0.36, Lin, turning.with(&round(2.5)))
        .key(up + hang - 0.1, Out, coming.with(&round(PI)))
        .key(up + hang, In, touch().with(&round(PI)))
        // Down, and wound up in it for the other half.
        .key(up + hang + 0.1, Out, squat().with(&[(CHEST_YAW, -0.3)]).with(&round(PI)))
        .key(up + hang + 0.22, InOut, wound.with(&round(PI)))
        .key(again - 0.08, Lin, unwinding.with(&round(PI)))
        .key(again, InOut, popping.with(&round(PI)))
        .air(again, hang, 0.5)
        .key(again + 0.12, Lin, turning.with(&round(PI + 0.6)))
        .key(again + 0.36, Lin, turning.with(&round(PI + 2.5)))
        .key(again + hang - 0.1, Out, coming.with(&round(TAU)))
        .key(again + hang, In, touch().with(&round(TAU)))
        .key(again + hang + 0.1, Out, squat().with(&round(TAU)))
        .key(again + hang + LANDING, Back, ride().with(&round(TAU)))
        .puff(up + hang, 0.0, 0.5)
        .puff(again + hang, 0.0, 0.5)
        .call(up, Trick::Half)
        .call(again, Trick::Half)
        .lands(again + hang)
        .done()
}

/// A grab, held: folded right up over the board, his back hand on its toe edge between his feet, the other arm thrown up, its
/// underside tipped to us.
fn grab() -> Clip {
    let (up, hang) = (POP, 1.0);
    let at = [-0.1, DECK - 0.02, -HALF_WIDE];
    let held = tuck(0.44).with(&[(HIP_Y, 0.78), (CHEST_PITCH, 1.05), (CHEST_ROLL, 0.3), (HEAD_NOD, -0.7), (HEAD_LOOK, 0.0), (B_ROLL, 0.5), (B_PITCH, 0.1), (KNEES, 1.3)]).arm(0, 0.9, 0.2, 0.5).grab(0, 1.0, at).arm(1, -0.2, 2.3, 0.2);
    Take::trick("grab")
        .popped(0.0, hang, 0.92, pop())
        .key(up + 0.14, Out, tuck(0.26).with(&[(B_PITCH, 0.14)]).grab(0, 0.0, at))
        .key(up + 0.28, InOut, held)
        .key(up + 0.5, Flow, held.plus(&[(B_ROLL, 0.12), (CHEST_ROLL, 0.06), (A1 + RAISE, 0.2), (HEAD_TILT, 0.15)]))
        .key(up + 0.7, Flow, held)
        .key(up + 0.8, InOut, tuck(0.2).grab(0, 0.0, at))
        .landed(up + hang, 0.7)
        .held(up + 0.28, up + 0.7, Trick::Grab)
        .lands(up + hang)
        .done()
}

/// Up on the board's edge and still: a hop flicks it onto its side, he stands on its upper wheels, arms out, and a second hop
/// rolls it the rest of the way round under him.
fn rail_stand() -> Clip {
    // On its side, its heel edge down: its upper wheels this high.
    let (lift, top) = (0.06, 0.33);
    let on_edge = ride().with(&[(B_ROLL, FRAC_PI_2), (B_Y, lift)]);
    let stood = on_edge.with(&[(HIP_Y, top + 0.6), (HIP_X, 0.0), (CHEST_PITCH, 0.2), (KNEES, 0.5), (F1 + TOES, 0.0)]).foot(0, [-AXLE, top, 0.03]).foot(1, [AXLE, top, 0.03]).arms(0.1, 1.4, 0.2);
    let hop = hover(ride().with(&[(HIP_Y, 0.86), (CHEST_PITCH, 0.3), (KNEES, 0.9)]).arms(0.3, 1.2, 0.5), 0.4);
    let over = hover(stood.with(&[(HIP_Y, 0.9), (CHEST_PITCH, 0.35), (KNEES, 0.9)]), 0.52).arms(0.3, 1.4, 0.4);
    let (on, until) = (0.64, 2.1);
    let off = until + 0.2;
    Take::trick("rail-stand")
        .key(0.0, Lin, ride())
        .key(0.14, InOut, ride().with(&[(HIP_Y, 0.62), (CHEST_PITCH, 0.4)]).arms(-0.3, 0.4, 0.4))
        .key(0.22, Out, ride().with(&[(HIP_Y, 0.8)]).arms(0.5, 1.0, 0.5))
        .air(0.22, on - 0.22, 0.26)
        .key(0.34, Out, hop)
        .key(0.54, InOut, hop.with(&[(F1 + TOES, 0.0)]).foot(0, [-AXLE, top + 0.06, 0.03]).foot(1, [AXLE, top + 0.06, 0.03]))
        .key(on, In, stood.with(&[(HIP_Y, top + 0.56)]))
        .key(on + 0.1, Out, stood.with(&[(HIP_Y, top + 0.46), (CHEST_PITCH, 0.4)]).arms(0.5, 1.0, 0.5))
        .key(on + 0.36, Back, stood)
        .key(until, Lin, stood)
        .key(until + 0.12, InOut, stood.with(&[(HIP_Y, top + 0.44), (CHEST_PITCH, 0.4)]).arms(-0.3, 0.6, 0.4))
        .key(off, Out, stood.with(&[(HIP_Y, top + 0.6)]).arms(0.5, 1.1, 0.5))
        .air(off, 0.5, 0.3)
        .key(off + 0.14, Out, over)
        .key(off + 0.36, Lin, over.plus(&[(F0 + FY, -0.02), (F1 + FY, -0.02)]))
        .key(off + 0.42, In, tuck(0.2).with(&[(HIP_Y, 0.8)]))
        .down(off + 0.5, 0.5)
        .deck(0.0, Lin, ride())
        .deck(0.24, Lin, ride())
        .deck(0.42, Out, on_edge.with(&[(B_Y, 0.12)]))
        .deck(on, In, on_edge)
        .deck(off, Lin, on_edge)
        .deck(off + 0.08, Out, on_edge.with(&[(B_Y, 0.2)]))
        .deck(off + 0.36, InOut, ride().with(&[(B_ROLL, TAU), (B_Y, 0.2)]))
        .deck(off + 0.42, Out, ride().with(&[(B_ROLL, TAU), (B_Y, 0.16)]))
        .deck(off + 0.5, In, ride().with(&[(B_ROLL, TAU)]))
        .poise(Poise::new(on + 0.36, until, 0.25, 0.9))
        .extra(move |t, _, p| {
            let w = Poise::new(on + 0.36, until, 0.25, 0.9).at(t);
            p.0[B_ROLL] += 0.05 * w;
            p.0[HIP_Z] += 0.03 * w;
            p.0[CHEST_PITCH] += 0.12 * w;
            p.0[A0 + SWING] -= 0.5 * w;
            p.0[A1 + SWING] -= 0.5 * w;
            p.0[A0 + RAISE] += 0.15 * (t * 3.1).sin() * within(t, on + 0.36, until, 0.25);
            p.0[A1 + RAISE] -= 0.15 * (t * 3.1).sin() * within(t, on + 0.36, until, 0.25);
        })
        .puff(on, 0.0, 0.3)
        .held(on, off, Trick::RailStand)
        .lands(off + 0.5)
        .done()
}

/// The casper: half a flip, and he's balanced on the board upside down, a foot on its tail and the other hooked under its nose,
/// only the tail's tip on the ground; the other half, and he's on it.
fn casper() -> Clip {
    let up = POP;
    // Upside down, on its tail's tip, its nose up.
    let over = about(ride(), -TIP.0, TIP.1).with(&[(B_ROLL, PI), (B_PITCH, 0.3), (B_Y, -TIP.1)]);
    let stood = over.with(&[(HIP_X, -0.3), (HIP_Y, 0.7), (CHEST_PITCH, 0.25), (CHEST_ROLL, 0.15), (KNEES, 0.6), (F1 + POINT, -0.5), (F1 + TOES, 0.0)]).foot(0, [-0.37, 0.09, 0.0]).foot(1, [0.3, 0.13, -0.05]).arm(0, 0.0, 1.3, 0.2).arm(1, 0.4, 1.5, 0.3);
    let level = ride().with(&[(B_Y, 0.2)]);
    let (on, until) = (up + 0.46, up + 2.0);
    let off = until + 0.2;
    Take::trick("casper")
        .popped(0.0, on - up, 0.3, pop())
        .key(up + 0.08, Out, hover(tuck(0.2), 0.5).foot(1, [0.5, 0.42, 0.2]))
        .key(up + 0.22, InOut, hover(tuck(0.2), 0.5))
        .key(up + 0.38, InOut, stood.plus(&[(HIP_Y, 0.06)]))
        .key(on, In, stood)
        .key(on + 0.1, Out, stood.plus(&[(HIP_Y, -0.12), (CHEST_PITCH, 0.2)]))
        .key(on + 0.36, Back, stood)
        .key(until, Lin, stood)
        .key(until + 0.12, InOut, stood.plus(&[(HIP_Y, -0.14), (CHEST_PITCH, 0.2)]).arm(0, -0.3, 0.6, 0.4).arm(1, -0.3, 0.6, 0.4))
        .key(off, Out, stood.plus(&[(HIP_Y, 0.02)]).arms(0.5, 1.1, 0.5))
        .air(off, 0.55, 0.36)
        .key(off + 0.14, Out, hover(tuck(0.2), 0.52).with(&[(HIP_Y, 0.86)]))
        .key(off + 0.38, Lin, hover(tuck(0.2), 0.52).with(&[(HIP_Y, 0.86)]))
        .key(off + 0.45, In, tuck(0.2).with(&[(HIP_Y, 0.78)]))
        .down(off + 0.55, 0.5)
        .deck(0.0, Lin, ride())
        .deck(0.22, Lin, ride())
        .deck(up, Out, pop())
        .deck(up + 0.08, Out, level.with(&[(B_PITCH, 0.2), (B_Y, 0.16), (B_ROLL, 0.1)]))
        .deck(up + 0.32, InOut, level.with(&[(B_ROLL, PI), (B_Y, 0.1)]))
        .deck(on, In, over)
        .deck(off, Lin, over)
        .deck(off + 0.1, Out, level.with(&[(B_ROLL, PI + 0.3), (B_Y, 0.18)]))
        .deck(off + 0.38, InOut, level.with(&[(B_ROLL, TAU)]))
        .deck(off + 0.45, Out, level.with(&[(B_ROLL, TAU), (B_Y, 0.16)]))
        .deck(off + 0.55, In, ride().with(&[(B_ROLL, TAU)]))
        .poise(Poise::new(on + 0.36, until, 0.25, 0.85))
        .extra(move |t, _, p| {
            let w = Poise::new(on + 0.36, until, 0.25, 0.85).at(t);
            p.0[B_PITCH] += 0.05 * w;
            p.0[F1 + FY] += 0.035 * w;
            p.0[HIP_X] -= 0.03 * w;
            p.0[CHEST_ROLL] += 0.1 * w;
            p.0[A0 + RAISE] += 0.3 * w;
            p.0[A1 + RAISE] -= 0.3 * w;
        })
        .puff(on, -0.45, 0.35)
        .held(on, off, Trick::Casper)
        .lands(off + 0.55)
        .done()
}

/// The pogo: a hop stands the board on its tail beside him, its underside to us and its wheels spinning, his back foot on its lower
/// truck and his hand on its nose, and he bounces on it like a pogo stick: hop after hop, turned a little further round with each
/// and carried a little way, his free leg kicked out and his free arm going round over his helmet, never quite still on it; a
/// last big one lays it down under his feet.
fn pogo() -> Clip {
    // Round a little to his left over three hops, back past where he started, and home; a step or two across the pad and back.
    let turns = [0.0, 0.35, 0.75, 1.05, 0.7, 0.2, -0.3, -0.55, -0.25, 0.0];
    let goes = [0.0, -0.05, -0.12, -0.16, -0.14, -0.06, 0.04, 0.1, 0.06, 0.0];
    pogo_of(Take::trick("pogo"), &turns, &goes, 0.17, &[Trick::Pogo])
}

/// The pogo as the special gauge has him do it, full (dealt only then): more hops and higher, all the way round on it over them, and
/// back.
fn pee_go() -> Clip {
    let turns = [0.0, 0.5, 1.1, 1.75, 2.45, 3.2, 3.9, 4.6, 5.3, 5.85, 6.1, 6.25, TAU];
    let goes = [0.0, -0.06, -0.14, -0.2, -0.2, -0.14, -0.04, 0.06, 0.14, 0.16, 0.1, 0.04, 0.0];
    pogo_of(Take::new("pee-go", Kind::Wacky, OnBoard, OnBoard).when(When::Special), &turns, &goes, 0.24, &[Trick::Pogo, Trick::PeeGo])
}

/// The pogo, `turns.len() - 1` hops of it: before each he's turned `turns` round and carried `goes` along, the last of each where
/// he started (or a whole turn on); each hop `high` up. Its tricks: the first called as he's on it, any other half way through.
fn pogo_of(take: Take, turns: &[f32], goes: &[f32], high: f32, tricks: &[Trick]) -> Clip {
    // Stood on its tail's tip, leant out from him and a little in front of him, where it shows; and him on it.
    let lean = 0.34;
    let stood = |p: Pose| board_on_tail(p, [-0.03, 0.0, -0.2], FRAC_PI_2 + lean, FRAC_PI_2);
    let on_it = |hips: f32| {
        stood(ride())
            .with(&[(HIP_X, 0.03), (HIP_Y, hips), (HIP_Z, -0.12), (CHEST_PITCH, 0.16), (CHEST_ROLL, 0.09), (KNEES, 0.5), (F0 + TOES, 0.1), (F1 + POINT, 0.3)])
            .foot(0, [-0.09, 0.3, -0.32])
            .foot(1, [0.38, 0.5, -0.1])
            .arm(0, 0.1, 0.5, 0.5)
            .grab(0, 1.0, NOSE)
            .arm(1, 0.1, 1.35, 0.3)
    };
    let at = |p: Pose, k: usize| p.with(&[(ROOT_YAW, turns[k]), (ROOT_X, goes[k])]);
    let flat = about(ride(), -TIP.0, TIP.1);
    let (on, gap) = (0.62, 0.13);
    let hops = turns.len() - 1;
    let mut take = take
        .key(0.0, Lin, flat)
        .key(0.14, InOut, flat.with(&[(HIP_Y, 0.6), (CHEST_PITCH, 0.45)]).arms(-0.3, 0.4, 0.4))
        .key(0.22, Out, flat.with(&[(HIP_Y, 0.8)]).arms(0.3, 0.9, 0.5))
        .air(0.22, on - 0.22, 0.24)
        .key(0.36, Out, hover(stood(ride()).with(&[(HIP_Y, 0.88), (HIP_X, 0.0), (CHEST_PITCH, 0.3), (KNEES, 0.8)]), 0.42).arm(0, 0.4, 0.5, 0.8).grab(0, 0.5, NOSE).arm(1, 0.2, 1.3, 0.4))
        .key(on, In, on_it(0.88))
        .puff(on, -0.03, 0.3)
        .deck(0.0, Lin, flat)
        .deck(0.21, Lin, flat)
        .deck(0.22, Lin, flat.with(&[(B_FREE, 1.0)]))
        .deck(0.44, Out, stood(ride()).with(&[(B_FREE, 1.0)]))
        .deck(on, Lin, stood(ride()).with(&[(B_FREE, 1.0)]))
        .deck(on + 0.01, Lin, stood(ride()));
    // The hops: down on it, and up, turning and going as he goes; his free leg kicked out at the top of each, the other way each
    // time, and tucked as he comes down; a longer one every third.
    let mut t = on;
    for i in 0..hops {
        let side = if i % 2 == 0 { 1.0 } else { -1.0 };
        let hang = if i % 3 == 2 { 0.42 } else { 0.34 };
        let up = if i % 3 == 2 { high * 1.35 } else { high };
        take = take
            .key(t + gap * 0.5, Out, at(on_it(0.79).plus(&[(CHEST_PITCH, 0.14), (A1 + RAISE, -0.3), (F1 + FY, -0.1), (KNEES, 0.15)]), i))
            .key(t + gap, In, at(on_it(0.9).plus(&[(A1 + RAISE, 0.2)]), i))
            .air(t + gap, hang, up)
            .key(t + gap + hang * 0.5, InOut, at(on_it(0.93), i).mix(&at(on_it(0.93), i + 1), 0.5).plus(&[(F1 + FX, 0.1 * side), (F1 + FY, 0.14), (F1 + FZ, -0.06 * side), (CHEST_ROLL, 0.07 * side), (HEAD_TILT, 0.1 * side), (HEAD_NOD, -0.12)]))
            .key(t + gap + hang, In, at(on_it(0.88), i + 1))
            .puff(t + gap + hang, -0.03, 0.2);
        t += gap + hang;
    }
    let until = t;
    // Off: a bigger one, and the board laid down under him while he's up.
    let (off, hang) = (t + gap, 0.5);
    let last = at(on_it(0.9), hops);
    let level = |p: Pose| p.with(&[(ROOT_YAW, turns[hops]), (ROOT_X, goes[hops])]);
    take = take
        .key(t + gap * 0.5, Out, at(on_it(0.79).plus(&[(CHEST_PITCH, 0.15), (A1 + RAISE, -0.3)]), hops))
        .key(off, In, last)
        .air(off, hang, 0.32)
        .key(off + 0.16, Out, level(hover(flat.with(&[(HIP_Y, 0.86), (CHEST_PITCH, 0.3), (KNEES, 0.9)]), 0.5).arms(0.3, 1.3, 0.4).grab(0, 0.0, NOSE)))
        .key(off + 0.36, Lin, level(hover(flat.with(&[(HIP_Y, 0.86), (CHEST_PITCH, 0.3), (KNEES, 0.9)]), 0.46).arms(0.3, 1.3, 0.4)))
        .key(off + 0.42, In, level(tuck(0.16).with(&[(HIP_Y, 0.8)])))
        .key(off + hang, In, level(touch()))
        .key(off + hang + 0.1, Out, level(squat()))
        .key(off + hang + LANDING, Back, level(flat))
        .puff(off + hang, 0.0, 0.5)
        .deck(off, Lin, stood(ride()))
        .deck(off + 0.3, InOut, flat.with(&[(B_Y, 0.18)]))
        .deck(off + 0.42, Out, flat.with(&[(B_Y, 0.14)]))
        .deck(off + hang, In, flat);
    // Never still on it: his balance (the HUD's meter has the same), the board's lean and his free arm going round over his helmet;
    // and its wheels, spun as he got on, still going.
    let poise = Poise::new(on + 0.2, until, 0.3, 1.1);
    // The wheels: from his pop until the board's down, up to speed and down again, and round a whole number of quarter turns, so
    // that they're as they were when they stop.
    let (spin_from, spin_for) = (0.3, off + 0.3 - 0.3);
    let spins = (22.0 * spin_for / FRAC_PI_2).round() * FRAC_PI_2;
    take = take.poise(poise).extra(move |t, _, p| {
        let (w, k) = (poise.at(t), poise.on(t));
        p.0[B_PITCH] += 0.05 * w;
        p.0[CHEST_ROLL] += 0.08 * w;
        p.0[HIP_X] += 0.02 * w;
        p.0[A1 + RAISE] += (0.35 * w + 0.35 * (t * 7.0).sin()) * k;
        p.0[A1 + SWING] += 0.55 * (t * 7.0 + 1.2).sin() * k;
        p.0[A1 + ELBOW] += 0.3 * (t * 7.0 + 2.0).sin() * k;
        let u = ((t - spin_from) / spin_for).clamp(0.0, 1.0);
        p.0[WHEELS] += spins * (u - (u * TAU).sin() / TAU);
    });
    for (i, trick) in tricks.iter().enumerate() {
        let from = if i == 0 { on } else { on + (until - on) * 0.5 };
        take = take.held(from, off, *trick);
    }
    take.lands(off + hang).done()
}

/// The no comply: his front foot off and planted, the back one pops the board up and round with him, half a turn, and he's on
/// it backward; and slid round on its wheels the rest of the way, low (the revert).
fn no_comply() -> Clip {
    let round = |a: f32| [(ROOT_YAW, a)];
    let planted = [0.3, 0.0, -0.3];
    let (up, hang) = (0.3, 0.46);
    let down = up + hang;
    let slid = down + 0.26;
    Take::trick("no-comply")
        .key(0.0, Lin, ride())
        .key(0.13, InOut, ride().with(&[(HIP_X, 0.04), (HIP_Z, -0.1), (HIP_Y, 0.7), (CHEST_PITCH, 0.3)]).foot(1, [0.3, 0.12, -0.26]).arms(0.2, 0.7, 0.5))
        .key(0.22, In, crouch().with(&[(HIP_X, 0.0), (HIP_Z, -0.14), (HIP_Y, 0.56), (CHEST_YAW, -0.15)]).foot(1, planted).arm(0, 0.4, 0.7, 0.5).arm(1, -0.5, 0.6, 0.4))
        .key(up, InOut, pop().with(&[(HIP_X, -0.1), (HIP_Z, -0.1), (HIP_Y, 0.64), (CHEST_YAW, 0.15)]).foot(1, planted).arm(0, 0.1, 0.9, 0.5).arm(1, 0.1, 0.8, 0.5))
        .air(up, hang, 0.3)
        .key(up + 0.14, Lin, tuck(0.2).with(&[(B_PITCH, 0.2), (CHEST_YAW, 0.4), (HEAD_LOOK, 0.5)]).foot(1, [0.34, 0.3, -0.2]).arms(0.5, 0.9, 0.9).with(&round(0.7)))
        .key(up + 0.32, Lin, tuck(0.16).with(&[(CHEST_YAW, 0.2), (HEAD_LOOK, 0.4)]).arms(0.5, 1.0, 0.8).with(&round(2.5)))
        .key(down, In, touch().with(&round(PI)))
        .key(down + 0.1, Out, squat().with(&[(HIP_Y, 0.52)]).with(&round(PI)))
        // The revert: round on the flat, low, arms thrown round with it.
        .key(slid, InOut, crouch().with(&[(HIP_Y, 0.55), (CHEST_YAW, 0.6), (HEAD_LOOK, 0.4)]).on(0, BACK).arm(0, 0.6, 0.9, 0.5).arm(1, -0.4, 0.9, 0.5).with(&round(PI + 0.9)))
        .key(slid + 0.34, InOut, crouch().with(&[(HIP_Y, 0.56), (CHEST_YAW, -0.2), (HEAD_LOOK, -0.2)]).on(0, BACK).arm(0, -0.2, 1.2, 0.4).arm(1, 0.4, 1.2, 0.4).with(&round(TAU)))
        .key(slid + 0.74, Back, ride().with(&round(TAU)))
        .puff(0.22, 0.3, 0.2)
        .puff(down, 0.0, 0.5)
        .puff(slid + 0.1, 0.0, 0.8)
        .puff(slid + 0.2, 0.0, 0.5)
        .call(up, Trick::NoComply)
        .call(slid, Trick::Revert)
        .lands(slid + 0.34)
        .done()
}

/// The fingerflip: a hop, folded right up over it, and the board flipped under his feet by his hand on its edge.
fn fingerflip() -> Clip {
    let (up, hang) = (POP, 0.74);
    let (from, caught) = (up + 0.14, up + 0.5);
    let edge = [-0.06, DECK - 0.02, -HALF_WIDE];
    let level = ride().with(&[(B_Y, 0.4)]);
    let folded = tuck(0.4).with(&[(HIP_Y, 0.78), (CHEST_PITCH, 1.1), (CHEST_ROLL, 0.3), (HEAD_NOD, -0.6), (KNEES, 1.3)]).arm(1, -0.4, 1.5, 0.4).arm(0, 0.9, 0.2, 0.5);
    let clear = hover(folded.with(&[(HIP_Y, 0.9), (CHEST_ROLL, 0.15)]), 0.72);
    Take::trick("fingerflip")
        .popped(0.0, hang, 0.6, pop())
        .key(from, Out, folded.grab(0, 1.0, edge))
        .key(from + 0.07, Out, clear.arm(0, 0.8, 0.9, 0.7).grab(0, 0.0, edge))
        .key(caught - 0.02, Lin, clear.arm(0, 0.5, 1.3, 0.5).grab(0, 0.0, edge).plus(&[(HIP_Y, 0.02)]))
        .key(caught + 0.05, In, tuck(0.3).with(&[(HIP_Y, 0.8)]).arms(0.3, 1.2, 0.5))
        .key(caught + 0.11, Out, tuck(0.24).arms(0.3, 1.3, 0.4))
        .landed(up + hang, 0.5)
        .deck(0.0, Lin, ride())
        .deck(0.22, Lin, ride())
        .deck(up, Out, pop())
        .deck(from, Out, level.with(&[(B_PITCH, 0.06)]))
        .deck(from + 0.04, Lin, level.with(&[(B_ROLL, -0.3)]))
        .deck(caught, Lin, level.with(&[(B_ROLL, -TAU), (B_Y, 0.34)]))
        .deck(caught + 0.05, Out, level.with(&[(B_ROLL, -TAU), (B_Y, 0.26)]))
        .deck(caught + 0.11, Out, level.with(&[(B_ROLL, -TAU), (B_Y, 0.24)]))
        .deck(up + hang - 0.12, InOut, level.with(&[(B_ROLL, -TAU), (B_Y, 0.03)]))
        .deck(up + hang, In, ride().with(&[(B_ROLL, -TAU)]))
        .call(from, Trick::Fingerflip)
        .lands(up + hang)
        .done()
}

/// Walk the dog: the board walked along under him, end over end, half a turn a step, toward the screen's right (where it shows
/// against the ground). On its front wheels, its tail up and swung round behind him to his other side; on its back ones, its
/// nose; and the same back to where it was.
fn walk_the_dog() -> Clip {
    let (step, high) = (0.4, 0.46);
    // The board on its front wheels, or (a step along) on its back ones: turned, and the end that's off the ground as high.
    let front = |yaw: f32, up: f32| about(ride(), AXLE, 0.0).with(&[(B_YAW, yaw), (B_PITCH, -up)]);
    let back = |yaw: f32, up: f32| about(ride(), -AXLE, 0.0).with(&[(B_X, 4.0 * AXLE), (B_YAW, yaw), (B_PITCH, up)]);
    // Him on it: his hips `x` along and `z` back, turned, and as high; a foot over each axle, its toes to us however the board's
    // turned (`yaw`); his arms out and going.
    let over = |x: f32, z: f32, turn: f32, y: f32, yaw: f32, swing: f32| {
        ride()
            .with(&[(HIP_X, x), (HIP_Z, z), (HIP_Y, y), (HIP_YAW, turn), (CHEST_YAW, -0.6 * turn + 0.25 * swing), (CHEST_PITCH, 0.2), (HEAD_NOD, 0.15), (KNEES, 0.5), (F0 + TOES, -yaw), (F1 + TOES, -yaw - 0.25)])
            .on(0, -AXLE)
            .on(1, AXLE)
            .arm(0, -0.5 * swing, 1.15, 0.4)
            .arm(1, 0.5 * swing, 1.15, 0.4)
    };
    let half = step / 2.0;
    // When each step starts: out on the front wheels and on the back ones, a breath, and back the same way.
    let a = 0.2;
    let c = a + step + 0.02;
    let e = c + step + 0.12;
    let g = e + step + 0.02;
    let h = g + step;
    Take::trick("walk-the-dog")
        .key(0.0, Lin, ride())
        .key(a, InOut, over(0.0, 0.0, 0.0, 0.68, 0.0, 1.0))
        .key(a + half, In, over(0.2, 0.14, 0.5, 0.71, FRAC_PI_2, -1.0))
        .key(a + step, Out, over(0.48, 0.0, 0.3, 0.64, PI, 1.0))
        .key(c, Lin, over(0.48, 0.0, 0.3, 0.64, PI, 1.0))
        .key(c + half, In, over(0.74, 0.1, -0.4, 0.71, 1.5 * PI, -1.0))
        .key(c + step, Out, over(0.96, 0.0, 0.0, 0.66, TAU, 1.0))
        .key(e, Lin, over(0.96, 0.0, 0.0, 0.7, TAU, 0.0).with(&[(HEAD_NOD, -0.05)]))
        .key(e + half, In, over(0.74, 0.1, -0.4, 0.71, 1.5 * PI, 1.0))
        .key(e + step, Out, over(0.48, 0.0, 0.3, 0.64, PI, -1.0))
        .key(g, Lin, over(0.48, 0.0, 0.3, 0.64, PI, -1.0))
        .key(g + half, In, over(0.2, 0.14, 0.5, 0.71, FRAC_PI_2, 1.0))
        .key(h, Out, over(0.0, 0.0, 0.0, 0.68, 0.0, -1.0))
        .key(h + 0.26, Back, ride())
        .deck(0.0, Lin, front(0.0, 0.0))
        .deck(a, Lin, front(0.0, 0.0))
        .deck(a + half, In, front(FRAC_PI_2, high))
        .deck(a + step, Out, front(PI, 0.0))
        .deck(c, Lin, back(PI, 0.0))
        .deck(c + half, In, back(1.5 * PI, high))
        .deck(c + step, Out, back(TAU, 0.0))
        .deck(e, Lin, back(TAU, 0.0))
        .deck(e + half, In, back(1.5 * PI, high))
        .deck(e + step, Out, back(PI, 0.0))
        .deck(g, Lin, front(PI, 0.0))
        .deck(g + half, In, front(FRAC_PI_2, high))
        .deck(h, Out, front(0.0, 0.0))
        .puff(a + step, 0.9, 0.2)
        .puff(c + step, 1.3, 0.2)
        .puff(e + step, 0.9, 0.2)
        .puff(h, -0.4, 0.2)
        .call(a, Trick::WalkTheDog)
        .lands(h)
        .done()
}

/// A body varial: the board stays where it is, and he jumps and turns all the way round over it.
fn body_varial() -> Clip {
    let (up, hang) = (0.28, 0.72);
    let round = |a: f32| [(ROOT_YAW, a)];
    let wound = ride().with(&[(HIP_Y, 0.54), (CHEST_PITCH, 0.55), (CHEST_YAW, -0.6), (HIP_YAW, -0.15), (HEAD_NOD, -0.4), (KNEES, 1.0)]).arm(0, 0.7, 0.6, 0.6).arm(1, -0.8, 0.5, 0.4);
    let turning = hover(ride().with(&[(HIP_Y, 0.82), (CHEST_PITCH, 0.3), (CHEST_YAW, 0.4), (HEAD_LOOK, 0.6), (KNEES, 1.0)]), 0.3).arms(0.8, 0.5, 1.5);
    let free = ride().with(&[(B_FREE, 1.0)]);
    Take::trick("body-varial")
        .key(0.0, InOut, ride())
        .key(0.16, InOut, wound)
        .key(0.21, Lin, wound.plus(&[(CHEST_YAW, 0.4), (HIP_Y, 0.04)]).arm(0, 0.3, 0.8, 0.55).arm(1, -0.2, 0.7, 0.45))
        .key(up, InOut, ride().with(&[(HIP_Y, 0.78), (CHEST_YAW, 0.15), (HEAD_LOOK, 0.5)]).arm(0, 0.0, 0.95, 0.5).arm(1, 0.2, 0.85, 0.5))
        .air(up, hang, 0.55)
        .key(up + 0.12, Lin, turning.with(&round(0.7)))
        .key(up + 0.36, Lin, turning.plus(&[(F0 + FY, 0.08), (F1 + FY, 0.08)]).with(&round(3.3)))
        .key(up + 0.56, Lin, turning.with(&[(CHEST_YAW, 0.1), (HEAD_LOOK, 0.3)]).arms(0.5, 1.0, 0.7).with(&round(5.4)))
        .key(up + hang - 0.08, Out, hover(reach(), 0.14).with(&round(TAU)))
        .key(up + hang, In, touch().with(&round(TAU)))
        .key(up + hang + 0.1, Out, squat().with(&round(TAU)))
        .key(up + hang + LANDING, Back, ride().with(&round(TAU)))
        .deck(0.0, Lin, ride())
        .deck(up - 0.01, Lin, ride())
        .deck(up, Lin, free)
        .deck(up + hang, Lin, free)
        .deck(up + hang + 0.01, Lin, ride())
        .puff(up + hang, 0.0, 0.5)
        .call(up, Trick::BodyVarial)
        .lands(up + hang)
        .done()
}

// --- Wacky ones -----------------------------------------------------------------------------------------------------------------

/// Where his hips are with the shoulder of arm `on` straight over its hand on the board (`hx` along it), his body rolled `roll`
/// from upright: (along, up).
fn over_hand(roll: f32, on: usize, hx: f32) -> [f32; 2] {
    let side = if on == 0 { -1.0 } else { 1.0 };
    let (bx, by) = ([roll.cos(), roll.sin()], [-roll.sin(), roll.cos()]);
    [hx - 0.54 * by[0] - side * 0.32 * bx[0], DECK + 0.54 - 0.54 * by[1] - side * 0.32 * bx[1]]
}

/// Upside down, or on his way there: his hips at `hips`, his body rolled `roll` from upright (π: straight up and down), and each
/// leg out from its hip, as far round from straight up as `legs` says (toward the nose, for a positive one), its sole away from him.
fn upside(hips: [f32; 2], roll: f32, legs: [f32; 2]) -> Pose {
    let bx = [roll.cos(), roll.sin()];
    let mut p = ride().with(&[(HIP_X, hips[0]), (HIP_Y, hips[1]), (HIP_ROLL, roll), (CHEST_PITCH, 0.0), (HEAD_NOD, 0.0), (KNEES, 0.0)]);
    for (i, round) in legs.into_iter().enumerate() {
        let side = if i == 0 { -1.0 } else { 1.0 };
        let hip = [hips[0] + side * 0.12 * bx[0], hips[1] + side * 0.12 * bx[1]];
        p = p.foot(i, [hip[0] + 0.7 * round.sin(), hip[1] + 0.7 * round.cos(), 0.1 * side]).with(&[(FOOT[i] + TOES, FRAC_PI_2 * round.signum()), (FOOT[i] + POINT, PI - round.abs())]);
    }
    p
}

/// A handstand on the board, as his short arms and his big helmet allow: kicked up sideways onto one hand, his body leant well
/// over so that his helmet hangs clear of the deck, his legs apart in the sky and going; rocked across onto the other hand; and
/// on over to his feet.
fn handstand() -> Clip {
    let lean = 0.75;
    let (l, r) = ([-0.32, DECK + 0.04, 0.0], [0.32, DECK + 0.04, 0.0]);
    // On his left hand (the tail's side, upside down), and on his right.
    let (first, second) = (-(PI - lean), -(PI + lean));
    let on_left = |legs: [f32; 2]| upside(over_hand(first, 1, l[0]), first, legs).arm(1, 0.0, 2.9, 0.15).grab(1, 1.0, l).arm(0, 0.0, 1.5, 0.2).grab(0, 0.0, r).with(&[(HEAD_TILT, -0.25)]);
    let on_right = |legs: [f32; 2]| upside(over_hand(second, 0, r[0]), second, legs).arm(0, 0.0, 2.9, 0.15).grab(0, 1.0, r).arm(1, 0.0, 1.5, 0.2).grab(1, 0.0, l).with(&[(HEAD_TILT, 0.25)]);
    let (on, off) = (0.54, 2.7);
    Take::wacky("handstand")
        .key(0.0, Lin, ride())
        .key(0.16, InOut, ride().with(&[(HIP_Y, 0.62), (HIP_X, 0.04), (HIP_ROLL, 0.14), (CHEST_ROLL, 0.16), (CHEST_PITCH, 0.3)]).arm(1, 0.3, 1.9, 0.3).arm(0, 0.2, 0.8, 0.4))
        .key(0.36, Out, upside([-0.3, 0.95], -1.2, [-1.5, -2.4]).arm(1, 0.0, 2.6, 0.3).grab(1, 0.4, l).arm(0, 0.0, 2.0, 0.4).grab(0, 0.0, r))
        .key(on, Out, on_left([-0.15, -1.25]))
        .key(0.95, InOut, on_left([-0.9, -0.5]).arm(0, 0.0, 1.9, 0.3))
        .key(1.35, InOut, on_left([-0.1, -1.3]).arm(0, 0.0, 1.3, 0.2))
        // Across: both hands on it a moment, straight up and down.
        .key(1.6, InOut, upside([0.0, DECK + 1.08], -PI, [0.35, -0.35]).arms(0.0, 2.9, 0.15).grab(1, 1.0, l).grab(0, 1.0, r))
        .key(1.85, InOut, on_right([1.25, 0.15]))
        .key(2.25, InOut, on_right([0.5, 0.9]).arm(1, 0.0, 1.9, 0.3))
        .key(off, InOut, on_right([1.3, 0.1]).arm(1, 0.0, 1.3, 0.2))
        .key(off + 0.24, In, upside([0.3, 0.95], -TAU + 1.2, [2.4, 1.5]).arm(0, 0.0, 2.6, 0.3).grab(0, 0.4, r).arm(1, 0.0, 2.0, 0.4).grab(1, 0.0, l))
        .key(off + 0.48, In, touch().with(&[(HIP_ROLL, -TAU), (HIP_Y, 0.7)]))
        .key(off + 0.58, Out, squat().with(&[(HIP_ROLL, -TAU), (HIP_Y, 0.52)]))
        .key(off + 0.92, Back, ride().with(&[(HIP_ROLL, -TAU)]))
        .poise(Poise::new(on + 0.1, off, 0.25, 0.7))
        .extra(move |t, _, p| {
            let k = within(t, on + 0.1, off, 0.25);
            let w = Poise::new(on + 0.1, off, 0.25, 0.7).at(t);
            p.0[HIP_X] += 0.03 * w;
            p.0[HIP_ROLL] += 0.04 * w;
            p.0[B_ROLL] += 0.03 * (t * 5.1).sin() * k;
        })
        .puff(off + 0.48, 0.0, 0.4)
        .held(on, off, Trick::Handstand)
        .lands(off + 0.48)
        .done()
}

/// Head over heels with the board, in the plane he rides in: a big pop, folded up with both hands on it, once round, and down.
fn moon_flip() -> Clip {
    let (up, hang) = (POP, 1.1);
    let (l, r) = ([BACK + 0.1, DECK - 0.02, -HALF_WIDE], [FRONT + 0.14, DECK - 0.02, -HALF_WIDE]);
    let ball = tuck(0.44).with(&[(HIP_Y, 0.79), (CHEST_PITCH, 1.1), (HEAD_NOD, -0.4), (KNEES, 1.3)]).arms(0.8, 0.2, 0.6).grab(0, 1.0, l).grab(1, 1.0, r);
    let round = |a: f32| [(ROOT_TILT, a)];
    Take::wacky("moon-flip")
        .key(0.0, InOut, ride())
        .key(0.16, InOut, crouch().with(&[(HIP_Y, 0.47)]))
        .key(0.22, Lin, crouch().with(&[(HIP_Y, 0.45), (CHEST_PITCH, 0.36)]).arms(0.5, 0.8, 0.4))
        .key(up, InOut, pop().with(&[(CHEST_PITCH, -0.05), (HEAD_NOD, -0.3)]).arms(0.9, 1.2, 0.3))
        .air(up, hang, 0.95)
        .key(up + 0.14, Out, tuck(0.3).with(&[(B_PITCH, 0.1)]).arms(1.2, 0.9, 0.6).grab(0, 0.0, l).grab(1, 0.0, r).with(&round(0.5)))
        .key(up + 0.28, Lin, ball.with(&round(1.5)))
        .key(up + 0.78, Lin, ball.with(&round(5.3)))
        .key(up + 0.92, Out, tuck(0.24).arms(0.4, 1.5, 0.3).grab(0, 0.0, l).grab(1, 0.0, r).with(&round(TAU)))
        .key(up + hang - 0.1, InOut, reach().with(&round(TAU)))
        .key(up + hang, In, touch().with(&round(TAU)))
        .key(up + hang + 0.1, Out, squat().with(&[(HIP_Y, 0.44)]).with(&round(TAU)))
        .key(up + hang + LANDING + 0.06, Back, ride().with(&round(TAU)))
        .puff(up + hang, 0.0, 1.0)
        .call(up + 0.14, Trick::NumberOne)
        .lands(up + hang)
        .done()
}

/// The moonwalk, on the board: side on to us, a foot flat and slid back, the other up on its toes with its knee out, turn
/// about, his arms going; and the board sliding away under him the while. Three long steps toward the screen's right (facing
/// its left), round on his toes with an arm up at the sky, three back, and round to us.
fn moonwalk() -> Clip {
    // How far apart his feet go, and how far the board slides for each step: not as far, or it would take him off the picture.
    let (stride, glide, beat, turn) = (0.38, 0.25, 0.3, 0.54);
    // Facing `way` (1: the nose), the board `x` from his spot, a foot flat on the deck and the other on its toes, each where it's
    // said to be along it; `swing`, his arms.
    let walking = |way: f32, x: f32, flat: (usize, f32), toes: f32, swing: f32| {
        let facing = -FRAC_PI_2 * way;
        let on_toes = 1 - flat.0;
        let across = |i: usize| if i == 0 { -0.08 * way } else { 0.08 * way };
        ride()
            .with(&[(ROOT_X, x), (HIP_X, 0.0), (HIP_Y, 0.8), (HIP_YAW, facing), (HIP_PITCH, 0.1), (CHEST_PITCH, 0.24), (HEAD_NOD, -0.05), (HEAD_LOOK, 0.3 * way), (KNEES, 0.0), (CHEST_YAW, 0.3 * swing)])
            .foot(flat.0, [flat.1, DECK, across(flat.0)])
            .foot(on_toes, [toes, DECK + 0.13, across(on_toes)])
            .with(&[(FOOT[flat.0] + TOES, facing), (FOOT[on_toes] + TOES, facing), (FOOT[on_toes] + POINT, 0.9), (FOOT[flat.0] + POINT, 0.0)])
            .arm(0, 1.1 * swing, 0.2, 1.1)
            .arm(1, -1.1 * swing, 0.2, 1.1)
    };
    let half = stride / 2.0;
    let mut take = Take::wacky("moonwalk").key(0.0, Lin, ride());
    let (mut t, mut x) = (0.3, 0.0);
    let start = t;
    for way in [-1.0f32, 1.0] {
        // The front foot's the flat one first: his back foot, the way he faces first; after the turn, the same one, at the
        // other end.
        let mut flat = 0;
        for step in 0..3 {
            let swing = if step % 2 == 0 { 1.0 } else { -1.0 };
            take = take.key(t, InOut, walking(way, x, (flat, half * way), -half * way, swing));
            x -= glide * way;
            take = take.key(t + beat - 0.06, Lin, walking(way, x, (flat, -half * way), half * way, -swing));
            t += beat;
            flat = 1 - flat;
        }
        if way < 0.0 {
            // Round on his toes, by way of us: an arm up at the sky, a glove to his helmet's brim, a knee in.
            let posed = walking(way, x, (1, -half), half, 0.0)
                .with(&[(HIP_YAW, 0.0), (HIP_Y, 0.83), (HIP_ROLL, 0.1), (HIP_PITCH, 0.0), (CHEST_PITCH, 0.06), (CHEST_ROLL, -0.12), (HEAD_LOOK, 0.0), (HEAD_NOD, 0.25), (KNEES, 0.5)])
                .with(&[(F0 + TOES, 0.0), (F1 + TOES, 0.0), (F0 + POINT, 0.6), (F1 + POINT, 0.6), (A0 + TWIST, 0.6)])
                .foot(1, [-half, DECK + 0.09, 0.05])
                .foot(0, [half, DECK + 0.09, -0.05])
                .arm(1, 0.1, 2.5, 0.1)
                .arm(0, 2.1, 0.3, 1.3);
            take = take.key(t + 0.14, InOut, posed).key(t + 0.3, Lin, posed.plus(&[(HIP_Y, 0.01)]));
            t += turn;
        }
    }
    let end = t;
    take.key(end + 0.3, InOut, ride())
        .extra(move |t, _, p| {
            // His hips and his helmet, on the beat (but while he's round on his toes).
            let turned = start + 3.0 * beat;
            let k = within(t, start, end, 0.2) * (1.0 - within(t, turned, turned + turn, 0.1));
            let b = ((if t > turned { t - turn } else { t } - start) / beat * PI).sin().abs();
            p.0[HIP_Y] -= 0.025 * b * k;
            p.0[CHEST_PITCH] += 0.06 * b * k;
            p.0[HEAD_NOD] += 0.2 * b * k;
        })
        .held(start, end, Trick::Moonwalk)
        .lands(end)
        .done()
}

/// The long hang: a kickflip that doesn't come down. He does, onto the Moon, and looks for it: at his feet, round, at us; up.
/// There it is, still turning; a jump, both hands, and down with it under him.
fn long_hang() -> Clip {
    let (up, hang) = (POP, 0.6);
    let (from, down) = (up + 0.05, up + hang);
    let (jump, reach_hang) = (down + 2.0, 0.7);
    let (got, back) = (jump + 0.32, jump + reach_hang);
    // Where it hangs, and his hands on it from underneath.
    let hung = 2.45;
    let level = |y: f32, roll: f32| ride().with(&[(B_FREE, 1.0), (B_Y, y), (B_ROLL, roll)]);
    let (l, r) = ([0.2, 0.0, 0.0], [-0.2, 0.0, 0.0]);
    let stood = grounded(ride()).with(&[(HIP_X, 0.0), (HIP_Y, 0.735), (CHEST_PITCH, 0.04), (HEAD_NOD, 0.0), (KNEES, 0.35), (F1 + TOES, -0.12), (F0 + TOES, 0.12)]).arms(0.1, 0.25, 0.4);
    let shrug = looking(stood, 0.0, 0.12).with(&[(A0 + TWIST, -1.2), (A1 + TWIST, -1.2), (HIP_Y, 0.745), (CHEST_PITCH, -0.04)]).arms(0.5, 0.75, 1.5);
    Take::wacky("long-hang")
        .popped(0.0, hang, 0.45, pop())
        .key(from + 0.03, Out, hover(tuck(0.2), 0.5).foot(1, [0.5, 0.42, 0.2]))
        .key(from + 0.14, InOut, hover(tuck(0.2), 0.5).with(&[(HIP_Y, 0.84), (CHEST_PITCH, 0.45), (HEAD_NOD, 0.2)]).arms(0.2, 1.45, 0.3))
        .key(down - 0.12, InOut, hover(reach(), 0.1).with(&[(HEAD_NOD, 0.3), (HIP_X, 0.0)]))
        // Down, on nothing.
        .key(down, In, stood.with(&[(HIP_Y, 0.72)]).arms(0.3, 0.9, 0.4))
        .key(down + 0.1, Out, stood.with(&[(HIP_Y, 0.5), (CHEST_PITCH, 0.6), (HEAD_NOD, 0.3), (KNEES, 1.0)]).arms(0.7, 0.5, 0.7))
        .key(down + 0.42, Back, looking(stood, 0.0, 0.55).with(&[(CHEST_PITCH, 0.3)]))
        .key(down + 0.7, Lin, looking(stood, 0.0, 0.6).with(&[(CHEST_PITCH, 0.34)]).foot(1, [0.2, 0.12, -0.05]))
        .key(down + 0.9, InOut, looking(stood, 0.6, 0.2))
        .key(down + 1.1, InOut, looking(stood, -0.6, 0.2))
        .key(down + 1.32, InOut, shrug)
        .key(down + 1.55, Lin, shrug.plus(&[(HEAD_TILT, 0.15)]))
        // Up there.
        .key(down + 1.75, InOut, looking(stood, 0.0, -0.75).with(&[(CHEST_PITCH, -0.1)]))
        .key(jump - 0.2, InOut, looking(stood, 0.0, -0.7).with(&[(HIP_Y, 0.58), (CHEST_PITCH, 0.3), (KNEES, 1.0)]).arms(-0.5, 0.3, 0.3))
                .key(jump, Lin, looking(stood, 0.0, -0.7).with(&[(HIP_Y, 0.745), (CHEST_PITCH, 0.1)]).arms(0.6, 0.3, 0.3))
        .air(jump, reach_hang, 0.8)
        .key(got, Lin, looking(stood, 0.0, -0.6).with(&[(HIP_Y, 0.75), (F0 + POINT, 0.5), (F1 + POINT, 0.5)]).arms(3.0, 0.2, 0.15).grab(0, 1.0, r).grab(1, 1.0, l))
        .key(got + 0.2, InOut, hover(ride().with(&[(HIP_Y, 0.84), (KNEES, 0.9), (CHEST_PITCH, 0.5), (HEAD_NOD, 0.2)]), 0.36).arms(0.9, 0.4, 0.6).grab(0, 0.0, r).grab(1, 0.0, l))
        .key(back - 0.07, In, tuck(0.1).with(&[(HIP_Y, 0.8)]).arms(0.3, 1.1, 0.4))
        .down(back, 0.6)
        .deck(0.0, Lin, ride())
        .deck(0.22, Lin, ride())
        .deck(up - 0.012, Out, pop())
        .deck(up, Lin, pop().with(&[(B_FREE, 1.0)]))
        .deck(from, Out, level(0.3, 0.2).with(&[(B_PITCH, 0.2)]))
        .deck(up + 0.42, Lin, level(1.35, TAU + 0.6))
        .deck(up + 1.0, Out, level(hung, 2.0 * TAU))
        .deck(got, Lin, level(hung, 4.0 * TAU))
        .deck(got + 0.2, InOut, level(0.74, 4.0 * TAU))
        .deck(back, In, level(0.0, 4.0 * TAU))
        .deck(back + 0.012, Lin, ride().with(&[(B_ROLL, 4.0 * TAU)]))
        .extra(move |t, _, p| {
            p.0[B_Y] += 0.05 * (t * 3.3).sin() * within(t, up + 1.0, got, 0.3);
        })
        .puff(down, 0.0, 0.5)
        .call(from, Trick::Kickflip)
        .call(got, Trick::LongHang)
        .lands(back)
        .done()
}

/// Holding it: up off an ollie and sat on the board in the air, legs crossed, hands on his knees, turning slowly round where
/// nothing should hang; a look down; and down.
fn holding_it() -> Clip {
    let up = POP;
    let (sat, done) = (0.74, 2.3);
    let lotus = ride()
        .with(&[(HIP_X, 0.0), (HIP_Y, DECK + 0.17), (CHEST_PITCH, 0.0), (HEAD_NOD, 0.06), (KNEES, 2.4), (F0 + TOES, -0.9), (F1 + TOES, 0.9), (A0 + TWIST, 0.5), (A1 + TWIST, 0.5)])
        .with(&[(F0 + SLOT, -0.1), (F1 + SLOT, 0.1), (F0 + SLOT_Z, -0.07), (F1 + SLOT_Z, -0.07)])
        .arms(0.5, 0.7, 1.0);
    let at = |p: Pose, high: f32, turned: f32| p.with(&[(ROOT_Y, high), (ROOT_YAW, -turned)]);
    Take::wacky("holding-it")
        .key(0.0, InOut, ride())
        .key(0.16, InOut, crouch())
        .key(0.22, Lin, crouch().plus(&[(HIP_Y, -0.02)]).arms(-0.1, 0.5, 0.4))
        .key(up, Out, pop())
        .key(up + 0.2, Out, at(tuck(0.1).with(&[(HIP_Y, 0.6), (KNEES, 1.6)]), 0.62, 0.0))
        .key(sat, Out, at(lotus, 0.98, 0.0))
        .key(done, Lin, at(lotus, 0.98, TAU))
        // Nothing should hang here.
        .key(done + 0.22, InOut, at(lotus.with(&[(HEAD_NOD, 0.6), (CHEST_PITCH, 0.2)]).arms(0.4, 1.2, 0.6), 1.0, TAU))
        .key(done + 0.34, InOut, at(reach().with(&[(HEAD_NOD, 0.4)]), 0.96, TAU))
        .key(done + 0.56, In, at(touch(), 0.0, TAU))
        .key(done + 0.66, Out, at(squat().with(&[(HIP_Y, 0.44)]), 0.0, TAU))
        .key(done + 0.56 + LANDING + 0.06, Back, at(ride(), 0.0, TAU))
        .extra(move |t, _, p| {
            let k = within(t, sat, done, 0.3);
            p.0[ROOT_Y] += 0.04 * (t * 3.6).sin() * k;
            p.0[B_ROLL] += 0.04 * (t * 2.3).sin() * k;
            p.0[HEAD_TILT] += 0.05 * (t * 1.7).sin() * k;
        })
        .puff(done + 0.56, 0.0, 0.9)
        .call(up, Trick::Ollie)
        .held(sat, done, Trick::HoldingIt)
        .lands(done + 0.56)
        .done()
}

// --- Bails ------------------------------------------------------------------------------------------------------------------------

/// The bail: a kickflip that comes down on a board the wrong way up. It shoots out from under him, and he goes over backward,
/// arms going, onto his pack, side on to us; bounces; sits up, shakes his helmet, gets up, and the board rights itself and rolls
/// back under a hop.
fn bail() -> Clip {
    let (up, hang) = (POP, 0.66);
    let down = up + hang;
    let level = ride().with(&[(B_Y, 0.2)]);
    // Turned to where the board went, and over on his back: the root tipped a quarter round about his heels, then lifted his
    // pack's depth, so that it's his pack that's on the ground.
    let turned = |p: Pose, over: f32| p.with(&[(ROOT_YAW, -FRAC_PI_2), (ROOT_TILT, over), (ROOT_PIVOT, 0.0)]);
    let free = grounded(ride().with(&[(HIP_X, 0.0), (HIP_Y, 0.735), (CHEST_PITCH, 0.0), (HEAD_NOD, 0.0), (KNEES, 0.4), (F1 + TOES, 0.0)]));
    let lying = turned(free, FRAC_PI_2).with(&[(ROOT_Y, 0.39), (HEAD_NOD, 0.15), (F0 + POINT, -0.3), (F1 + POINT, -0.3)]).foot(0, [-0.2, 0.02, -0.02]).foot(1, [0.22, 0.25, -0.3]).arm(0, 0.2, 1.3, 0.3).arm(1, 0.1, 1.5, 0.2);
    // Sat up where his hips were, his legs out along the ground, propped on his hands.
    let sat = turned(free, 0.0).with(&[(ROOT_X, -0.73), (HIP_Y, 0.2), (HIP_PITCH, -0.2), (CHEST_PITCH, 0.45), (HEAD_NOD, 0.1), (KNEES, 0.3)]).foot(0, [-0.18, 0.0, -0.55]).foot(1, [0.18, 0.0, -0.5]).arm(0, -0.7, 0.35, 0.2).arm(1, -0.7, 0.35, 0.2);
    let stood = turned(free, 0.0).with(&[(ROOT_X, -0.73)]).arm(0, 0.05, 0.14, 0.3).arm(1, 0.05, 0.14, 0.3);
    // Where the board ends up, wheels in the air.
    let away = ride().with(&[(B_X, 0.85), (B_ROLL, 3.0 * PI), (B_Y, 0.03), (B_YAW, 0.35), (B_FREE, 1.0)]);
    let home = ride().with(&[(B_ROLL, 4.0 * PI), (B_FREE, 1.0)]);
    let fall = down + 0.08;
    let hit = fall + 0.42;
    let hop = hit + 2.4;
    Take::new("bail", Kind::Bail, OnBoard, OnBoard)
        .popped(0.0, hang, 0.5, pop())
        .key(up + 0.08, Out, hover(tuck(0.2), 0.5).foot(1, [0.5, 0.42, 0.2]))
        .key(up + 0.2, InOut, hover(tuck(0.2), 0.52).with(&[(HIP_Y, 0.84), (CHEST_PITCH, 0.45), (HEAD_NOD, 0.1)]).arms(0.2, 1.45, 0.3))
        .key(down - 0.14, InOut, hover(tuck(0.14), 0.42).with(&[(HIP_Y, 0.84), (CHEST_PITCH, 0.3), (HEAD_NOD, 0.3)]).arms(0.2, 1.5, 0.3))
        // His feet find its wheels, and it's gone.
        .key(down, In, hover(ride(), 0.2).with(&[(HIP_Y, 0.8), (CHEST_PITCH, 0.1), (ROOT_PIVOT, 0.0)]).arms(0.6, 1.6, 0.2))
        .key(fall, Out, free.with(&[(ROOT_PIVOT, 0.0), (ROOT_YAW, -0.3), (ROOT_TILT, 0.08), (HIP_Y, 0.74), (CHEST_PITCH, -0.15)]).foot(1, [0.2, 0.2, -0.25]).arm(0, 1.4, 1.2, 0.2).arm(1, 1.0, 1.5, 0.3))
        .key(fall + 0.16, Lin, turned(free, 0.35).with(&[(ROOT_Y, 0.05), (CHEST_PITCH, 0.25), (HEAD_NOD, 0.3), (KNEES, 0.6)]).foot(0, [-0.18, 0.0, -0.05]).foot(1, [0.2, 0.3, -0.4]).arm(0, 0.4, 1.4, 0.3).arm(1, 2.2, 1.2, 0.2))
        .key(fall + 0.3, Lin, turned(free, 0.95).with(&[(ROOT_Y, 0.18), (CHEST_PITCH, 0.3), (HEAD_NOD, 0.35), (KNEES, 0.6)]).foot(0, [-0.2, 0.15, -0.3]).foot(1, [0.2, 0.2, -0.15]).arm(0, 1.6, 1.3, 0.2).arm(1, 1.0, 1.5, 0.3))
        .key(hit, In, lying.with(&[(CHEST_PITCH, 0.15)]).foot(0, [-0.2, 0.2, -0.45]).foot(1, [0.2, 0.3, -0.35]).arm(0, 0.6, 1.6, 0.3).arm(1, 1.2, 1.4, 0.2))
        .air(hit, 0.24, 0.1)
        .key(hit + 0.12, Out, lying.with(&[(ROOT_TILT, FRAC_PI_2 - 0.14), (CHEST_PITCH, 0.3)]).foot(0, [-0.25, 0.3, -0.6]).foot(1, [0.25, 0.35, -0.5]).arm(0, 0.9, 1.5, 0.2).arm(1, 0.9, 1.5, 0.2))
        .key(hit + 0.24, In, lying.foot(0, [-0.22, 0.1, -0.2]).foot(1, [0.22, 0.25, -0.35]))
        .key(hit + 0.34, Out, lying)
        .key(hit + 0.6, InOut, lying.plus(&[(HEAD_NOD, 0.25), (A0 + RAISE, -0.2)]))
        .key(hit + 0.95, InOut, sat)
        .key(hit + 1.06, InOut, sat.plus(&[(HEAD_LOOK, 0.5)]))
        .key(hit + 1.17, InOut, sat.plus(&[(HEAD_LOOK, -0.5)]))
        .key(hit + 1.28, InOut, sat.plus(&[(HEAD_LOOK, 0.4)]))
        .key(hit + 1.4, InOut, sat)
        .key(hit + 1.7, InOut, stood.with(&[(HIP_Y, 0.42), (CHEST_PITCH, 0.95), (HEAD_NOD, -0.5), (KNEES, 0.9)]).foot(0, [-0.16, 0.0, -0.12]).foot(1, [0.16, 0.0, -0.1]).arms(0.9, 0.3, 0.3))
        .key(hit + 2.0, InOut, stood)
        .key(hit + 2.2, InOut, stood.with(&[(HEAD_LOOK, 0.3)]))
        // A hop back onto it as it comes.
        .key(hop - 0.1, InOut, stood.with(&[(HIP_Y, 0.56), (CHEST_PITCH, 0.5), (KNEES, 0.8)]).arms(-0.5, 0.3, 0.3))
        .key(hop, Out, stood.with(&[(HIP_Y, 0.74)]).arms(0.6, 0.9, 0.4))
        .air(hop, 0.5, 0.32)
        .key(hop + 0.24, InOut, hover(ride().with(&[(ROOT_PIVOT, 0.0), (ROOT_X, -0.3), (ROOT_YAW, -0.6), (HIP_Y, 0.8), (KNEES, 0.9)]), 0.25).arms(0.3, 1.2, 0.4))
        .key(hop + 0.5, InOut, touch().with(&[(ROOT_PIVOT, 0.0), (HIP_Y, 0.76)]))
        .key(hop + 0.6, Out, squat().with(&[(ROOT_PIVOT, 0.0), (HIP_Y, 0.54)]))
        .key(hop + 0.5 + LANDING, Back, ride())
        .deck(0.0, Lin, ride())
        .deck(0.22, Lin, ride())
        .deck(up, Out, pop())
        .deck(up + 0.08, Out, level.with(&[(B_PITCH, 0.2), (B_Y, 0.16), (B_ROLL, 0.1)]))
        .deck(up + 0.48, Lin, level.with(&[(B_ROLL, 3.0 * PI - 0.4), (B_Y, 0.18)]))
        .deck(down - 0.02, Lin, level.with(&[(B_ROLL, 3.0 * PI), (B_Y, 0.03)]))
        .deck(down, Lin, level.with(&[(B_ROLL, 3.0 * PI), (B_Y, 0.03), (B_FREE, 1.0)]))
        .deck(down + 0.35, Out, away.with(&[(B_X, 0.8), (B_YAW, 0.25)]))
        .deck(down + 0.8, Out, away)
        .deck(hit + 1.75, Lin, away)
        // Called, it rights itself with a hop, and rolls back to his spot.
        .deck(hit + 1.9, Out, away.with(&[(B_YAW, 0.15), (B_ROLL, 3.5 * PI), (B_Y, 0.32)]))
        .deck(hit + 2.05, In, away.with(&[(B_YAW, 0.0), (B_ROLL, 4.0 * PI), (B_Y, 0.0)]))
        .deck(hop + 0.1, InOut, home.with(&[(B_X, -0.05)]))
        .deck(hop + 0.25, InOut, home)
        .deck(hop + 0.5, Lin, home)
        .deck(hop + 0.512, Lin, ride().with(&[(B_ROLL, 4.0 * PI)]))
        .puff(down, 0.2, 0.4)
        .puff(hit, -0.8, 1.3)
        .puff(hit + 0.24, -0.8, 0.5)
        .puff(hit + 2.05, 0.85, 0.25)
        .puff(hop + 0.5, 0.0, 0.4)
        .call(up + 0.05, Trick::Kickflip)
        .bails(down)
        .done()
}

/// Another: a spin that doesn't get all the way round. The board goes off behind him, and he goes down on his pack still turning,
/// round and round on it like a turtle, arms and legs in the air; stops; sits up, gets up, and the board comes back under a hop.
fn bail_spin() -> Clip {
    let (up, hang) = (POP, 0.8);
    let down = up + hang;
    let wound = crouch().with(&[(CHEST_YAW, 0.55), (HIP_YAW, 0.15), (HEAD_LOOK, -0.3)]).arm(0, -0.8, 0.5, 0.4).arm(1, 0.6, 0.6, 0.6);
    // How far round he is: turned that far, and (once he's down) over on his pack, about its middle.
    let round = |p: Pose, a: f32| p.with(&[(ROOT_YAW, -a)]);
    let short = 4.4;
    let free = grounded(ride().with(&[(HIP_X, 0.0), (HIP_Y, 0.735), (CHEST_PITCH, 0.0), (HEAD_NOD, 0.0), (KNEES, 0.4), (F1 + TOES, 0.0)]));
    let over = |a: f32, back: f32, y: f32| round(free, a).with(&[(ROOT_PIVOT, 1.05), (ROOT_ROLL, back), (ROOT_Y, y)]);
    // On his pack: his arms and his legs up, and going (`kick`: which leg's up, and how much).
    let turtle = |a: f32, kick: f32| over(a, FRAC_PI_2, -0.66).with(&[(CHEST_PITCH, 0.3), (HEAD_NOD, 0.5), (KNEES, 0.5)]).foot(0, [-0.22, 0.28 + 0.12 * kick, -0.5 - 0.15 * kick]).foot(1, [0.22, 0.28 - 0.12 * kick, -0.5 + 0.15 * kick]).arm(0, 1.3 + 0.4 * kick, 0.9, 0.5).arm(1, 1.3 - 0.4 * kick, 0.9, 0.5);
    // Stopped, his head toward the screen's left: four turns and a quarter from where he started, as the numbers go.
    let stopped = 4.5 * PI;
    let hit = down + 0.42;
    let still = hit + 1.15;
    // Sat up where his hips are, facing the screen's right; and stood there.
    let sat = round(free, stopped).with(&[(ROOT_X, 0.32), (HIP_Y, 0.2), (HIP_PITCH, -0.2), (CHEST_PITCH, 0.45), (HEAD_NOD, 0.1), (KNEES, 0.3)]).foot(0, [-0.18, 0.0, -0.55]).foot(1, [0.18, 0.0, -0.5]).arm(0, -0.7, 0.35, 0.2).arm(1, -0.7, 0.35, 0.2);
    let stood = round(free, stopped).with(&[(ROOT_X, 0.32)]).arm(0, 0.05, 0.14, 0.3).arm(1, 0.05, 0.14, 0.3);
    let hop = still + 1.75;
    // The board: off behind him, the way it was pointing; and back.
    let gone = ride().with(&[(B_FREE, 1.0), (B_YAW, -short), (B_X, -0.25), (B_Z, 2.2)]);
    let home = ride().with(&[(B_FREE, 1.0), (B_YAW, -TAU)]);
    Take::new("bail-spin", Kind::Bail, OnBoard, OnBoard)
        .key(0.0, InOut, ride())
        .key(0.16, InOut, wound)
        .key(0.22, Lin, wound.plus(&[(HIP_Y, -0.02), (CHEST_YAW, -0.25)]).arm(0, -0.2, 0.7, 0.5).arm(1, 0.2, 0.8, 0.6))
        .key(up, InOut, pop().with(&[(CHEST_YAW, -0.25), (HEAD_LOOK, -0.6)]).arm(0, 0.4, 0.9, 0.6).arm(1, -0.1, 1.0, 0.5))
        .air(up, hang, 0.66)
        .key(up + 0.14, Lin, round(tuck(0.24).with(&[(CHEST_YAW, -0.45), (HEAD_LOOK, -0.7), (B_PITCH, 0.12)]).arms(0.9, 0.45, 1.5), 0.5))
        .key(up + 0.45, Lin, round(tuck(0.28).with(&[(CHEST_YAW, -0.3), (HEAD_LOOK, -0.7)]).arms(0.9, 0.4, 1.6), 2.9))
        // Not far enough round, and the ground's here: arms out, too late.
        .key(down - 0.1, Lin, round(reach().with(&[(CHEST_YAW, -0.2), (HEAD_NOD, 0.3)]).arms(0.2, 1.5, 0.2), short - 0.4))
        .key(down, In, round(hover(ride(), 0.12).with(&[(HIP_Y, 0.76), (CHEST_PITCH, -0.1), (ROOT_PIVOT, 1.05)]).arms(0.6, 1.6, 0.2), short))
        .key(down + 0.2, Lin, over(short + 1.2, 0.6, -0.16).with(&[(CHEST_PITCH, 0.3), (HEAD_NOD, 0.3)]).foot(0, [-0.2, 0.1, -0.25]).foot(1, [0.22, 0.25, -0.4]).arm(0, 2.0, 1.2, 0.2).arm(1, 0.6, 1.5, 0.3))
        .key(hit, In, turtle(short + 2.5, 0.5))
        .air(hit, 0.22, 0.08)
        .key(hit + 0.25, Lin, turtle(short + 4.3, -1.0))
        .key(hit + 0.5, Lin, turtle(short + 6.0, 1.0))
        .key(hit + 0.75, Lin, turtle(short + 7.5, -1.0))
        .key(hit + 0.95, Out, turtle(stopped - 0.5, 0.6))
        .key(still, Out, turtle(stopped, 0.0))
        // Stopped. His arms and legs come down.
        .key(still + 0.3, InOut, over(stopped, FRAC_PI_2, -0.66).with(&[(HEAD_NOD, 0.2), (F0 + POINT, -0.3), (F1 + POINT, -0.3)]).foot(0, [-0.2, 0.02, -0.02]).foot(1, [0.22, 0.02, -0.02]).arm(0, 0.2, 1.3, 0.3).arm(1, 0.1, 1.4, 0.2))
        .key(still + 0.5, Lin, over(stopped, FRAC_PI_2, -0.66).with(&[(HEAD_NOD, 0.3), (F0 + POINT, -0.3), (F1 + POINT, -0.3)]).foot(0, [-0.2, 0.02, -0.02]).foot(1, [0.22, 0.02, -0.02]).arm(0, 0.2, 1.2, 0.3).arm(1, 0.1, 1.3, 0.2))
        .key(still + 0.85, InOut, sat)
        .key(still + 1.05, InOut, sat.plus(&[(HEAD_TILT, 0.3), (HEAD_NOD, 0.2)]))
        .key(still + 1.35, InOut, stood.with(&[(HIP_Y, 0.42), (CHEST_PITCH, 0.95), (HEAD_NOD, -0.5), (KNEES, 0.9)]).foot(0, [-0.16, 0.0, -0.12]).foot(1, [0.16, 0.0, -0.1]).arms(0.9, 0.3, 0.3))
        .key(still + 1.6, InOut, stood)
        // A hop back onto it as it comes, and round to us.
        .key(hop - 0.1, InOut, stood.with(&[(HIP_Y, 0.56), (CHEST_PITCH, 0.5), (KNEES, 0.8)]).arms(-0.5, 0.3, 0.3))
        .key(hop, Out, stood.with(&[(HIP_Y, 0.74)]).arms(0.6, 0.9, 0.4))
        .air(hop, 0.5, 0.32)
        .key(hop + 0.24, InOut, hover(round(ride(), stopped - 0.6).with(&[(ROOT_PIVOT, 0.0), (ROOT_X, 0.14), (HIP_Y, 0.8), (KNEES, 0.9)]), 0.25).arms(0.3, 1.2, 0.4))
        .key(hop + 0.5, InOut, round(touch(), 4.0 * PI).with(&[(ROOT_PIVOT, 0.0), (HIP_Y, 0.76)]))
        .key(hop + 0.6, Out, round(squat(), 4.0 * PI).with(&[(ROOT_PIVOT, 0.0), (HIP_Y, 0.54)]))
        .key(hop + 0.5 + LANDING, Back, round(ride(), 4.0 * PI))
        .deck(0.0, Lin, ride())
        .deck(0.22, Lin, ride())
        .deck(up, Out, pop())
        .deck(up + 0.14, Out, tuck(0.24).with(&[(B_PITCH, 0.12)]))
        .deck(up + 0.45, Lin, tuck(0.28))
        .deck(down - 0.1, Lin, reach())
        .deck(down - 0.012, Lin, ride())
        .deck(down, Lin, ride().with(&[(B_FREE, 1.0), (B_YAW, -short)]))
        .deck(down + 0.5, Out, gone.with(&[(B_Z, 1.9)]))
        .deck(down + 1.0, Out, gone)
        .deck(still + 0.9, Lin, gone)
        .deck(hop + 0.1, InOut, home.with(&[(B_Z, 0.1)]))
        .deck(hop + 0.25, InOut, home)
        .deck(hop + 0.5, Lin, home)
        .deck(hop + 0.512, Lin, ride().with(&[(B_YAW, -TAU)]))
        .puff(down, 0.0, 0.5)
        .puff(hit, 0.0, 1.3)
        .puff(hit + 0.3, 0.0, 0.7)
        .puff(hit + 0.7, 0.0, 0.5)
        .puff(hop + 0.5, 0.0, 0.4)
        .call(up, Trick::Spin)
        .bails(down)
        .done()
}

// --- Run into -------------------------------------------------------------------------------------------------------------------

/// When the other skater runs into him in `knocked`, seconds into it; where they meet (the other's middle at his left side, which
/// is the home shot's right), and which way the other's going there (their way's heading: across the picture, right to left, so
/// that neither hides the other).
pub(super) const HIT: f32 = 9.5;
pub(super) const MET: [f32; 3] = [0.6, 0.0, 0.05];
pub(super) const MET_HEADING: f32 = PI;
/// How far off the other starts, along their way back from where they meet.
const RUN_UP: f32 = 57.0;
/// When they bump fists, after.
pub(super) const BUMP: f32 = HIT + 5.7;

/// Him standing, off the board (its channels as they are), arms loose: what a fall starts and ends from.
fn afoot() -> Pose {
    grounded(ride().with(&[(HIP_X, 0.0), (HIP_Y, 0.735), (CHEST_PITCH, 0.0), (HEAD_NOD, 0.0), (KNEES, 0.4), (F1 + TOES, 0.0), (ROOT_PIVOT, 0.0)]))
}

/// Somebody walking toward their own -z, `phase` steps into it (a step each foot in turn, `phase` going up by one a step): each
/// foot on the ground for half the stride, going back under them as they go on, then up and forward for the other half; the arms
/// swinging against the legs. Smooth all the way round, for people walking on and on (street.rs's walkers).
pub(super) fn walking(phase: f32) -> Pose {
    let half = 0.2;
    let mut p = afoot();
    for foot in 0..2 {
        let u = (phase * 0.5 + foot as f32 * 0.5).fract();
        let (z, lift) = if u < 0.5 { (-half + 4.0 * half * u, 0.0) } else { (half - 4.0 * half * (u - 0.5), 0.12 * ((u - 0.5) * 2.0 * PI).sin()) };
        p = p.foot(foot, [if foot == 0 { -0.14 } else { 0.14 }, lift, z]).arm(foot, 0.4 * (z / half), 0.12, 0.3);
    }
    p
}

/// A step of a walk along his own -z (toward where he faces) or back: the foot that's up, `k` of the way through it, and how far
/// along the root's got.
fn stepping(p: Pose, foot: usize, k: f32) -> Pose {
    let lift = (k * PI).sin() * 0.14;
    let reach = -0.16 + 0.32 * k;
    p.foot(foot, [if foot == 0 { -0.15 } else { 0.15 }, lift, -reach]).foot(1 - foot, [if foot == 0 { 0.15 } else { -0.15 }, 0.0, reach * 0.5]).arm(foot, 0.35 * (1.0 - 2.0 * k), 0.14, 0.3).arm(1 - foot, -0.35 * (1.0 - 2.0 * k), 0.14, 0.3)
}

/// Sat on the ground where his hips came down, legs out in front, propped on his hands: facing the way he faced.
fn sat_down(p: Pose) -> Pose {
    p.with(&[(HIP_Y, 0.2), (HIP_PITCH, -0.2), (CHEST_PITCH, 0.45), (HEAD_NOD, 0.1), (KNEES, 0.3)]).foot(0, [-0.18, 0.0, -0.55]).foot(1, [0.18, 0.0, -0.5]).arm(0, -0.7, 0.35, 0.2).arm(1, -0.7, 0.35, 0.2)
}

/// A glove on top of his helmet, rubbing it (`k`, which way the rub's gone).
fn rubbing(p: Pose, k: f32) -> Pose {
    p.arm(1, 2.55 + 0.2 * k, 0.35, 2.0 - 0.25 * k).with(&[(HEAD_NOD, 0.25), (HEAD_TILT, -0.12 * k)])
}

/// Run into from the side, at rest on his board: somebody coming fast across the park from the right of the picture doesn't see
/// him; he hears them as they come, looks round, too late. Shoved off the board, two stumbling steps to the left of the picture
/// and down on his backside, facing us, his board shot off in front of him; sat there, a shake of the head, a rub of his helmet, a
/// look round at them (they're down too, to his left: `COLLIDER`). They come over and give him a hand up; a fist bump; they go off
/// on their board, and he walks back to his spot, calls his board back with a tap, and hops on.
fn knocked() -> Clip {
    let free = afoot();
    let at = |p: Pose, x: f32| p.with(&[(ROOT_X, x)]);
    let down = -1.45;
    let sat = at(sat_down(free), down);
    let back = sat.with(&[(HIP_PITCH, -0.34), (CHEST_PITCH, 0.12), (HEAD_NOD, -0.3)]).arms(-0.75, 0.4, 0.15);
    let bent = at(free.with(&[(HIP_Y, 0.42), (CHEST_PITCH, 0.95), (HEAD_NOD, -0.5), (KNEES, 0.9)]).foot(0, [-0.16, 0.0, -0.12]).foot(1, [0.16, 0.0, -0.1]), down);
    // Facing them, to his left and in front: turned that way, his glove out to theirs.
    let facing = |p: Pose| p.with(&[(ROOT_YAW, -1.15)]);
    let stood = at(free, down).arms(0.05, 0.14, 0.3);
    let h = HIT;
    // His board: shot off in front of him as he goes, over on its back; righted with a hop as he calls it, and back under him.
    let gone = ride().with(&[(B_FREE, 1.0), (B_X, -0.4), (B_Z, -1.5), (B_YAW, 0.5), (B_ROLL, PI), (B_Y, 0.0)]);
    let home = ride().with(&[(B_FREE, 1.0), (B_ROLL, TAU)]);
    let walk = h + 6.2;
    let hop = h + 8.0;
    Take::new("knocked", Kind::Link, OnBoard, OnBoard)
        .key(0.0, Lin, ride())
        .key(h - 1.0, InOut, ride())
        // Something's coming: a look round over his shoulder, and braced for it.
        .key(h - 0.5, InOut, ride().with(&[(HEAD_LOOK, -1.3), (CHEST_YAW, -0.35), (HEAD_NOD, -0.2)]))
        .key(h - 0.12, InOut, ride().with(&[(HEAD_LOOK, -1.0), (CHEST_YAW, -0.3), (HIP_Y, 0.7)]).arms(0.6, 1.2, 0.8))
        // Hit: thrown sideways, off the board.
        .key(h, In, ride().with(&[(ROOT_PIVOT, 0.0), (ROOT_X, -0.12), (CHEST_ROLL, 0.45), (CHEST_PITCH, 0.3), (HEAD_NOD, 0.3), (HEAD_TILT, 0.4), (HIP_Y, 0.72)]).arms(0.4, 2.0, 0.3))
        .key(h + 0.2, Out, at(free, -0.55).with(&[(CHEST_ROLL, 0.35), (CHEST_PITCH, 0.2), (HIP_Y, 0.7), (KNEES, 0.7)]).foot(0, [-0.42, 0.2, 0.0]).foot(1, [0.2, 0.0, 0.0]).arm(0, 0.3, 2.2, 0.3).arm(1, 0.2, 1.6, 0.3))
        .key(h + 0.42, Lin, at(free, -1.0).with(&[(CHEST_ROLL, 0.2), (CHEST_PITCH, 0.2), (HIP_Y, 0.7), (KNEES, 0.6)]).foot(0, [-0.3, 0.0, 0.0]).foot(1, [-0.05, 0.22, 0.0]).arm(0, 0.2, 1.8, 0.3).arm(1, 0.6, 1.3, 0.3))
        // His heels catch, and he sits down hard.
        .key(h + 0.62, Lin, at(free, -1.35).with(&[(HIP_Y, 0.45), (HIP_PITCH, -0.3), (CHEST_PITCH, -0.1), (KNEES, 1.2)]).foot(0, [-0.18, 0.1, -0.45]).foot(1, [0.18, 0.2, -0.5]).arms(-0.6, 0.9, 0.3))
        .key(h + 0.8, In, sat)
        .air(h + 0.8, 0.2, 0.06)
        .key(h + 1.0, Out, back)
        .key(h + 1.3, InOut, back.with(&[(HEAD_TILT, 0.3)]))
        .key(h + 1.5, InOut, back.with(&[(HEAD_TILT, -0.3)]))
        .key(h + 1.7, InOut, back.with(&[(HEAD_TILT, 0.2)]))
        .key(h + 1.9, InOut, sat)
        // A rub of the helmet.
        .key(h + 2.2, InOut, rubbing(sat, 1.0))
        .key(h + 2.4, InOut, rubbing(sat, -1.0))
        .key(h + 2.6, InOut, rubbing(sat, 1.0))
        .key(h + 2.8, InOut, rubbing(sat, -1.0))
        .key(h + 3.1, InOut, sat)
        // A look round for whoever it was.
        .key(h + 3.5, InOut, sat.with(&[(HEAD_LOOK, -1.1), (CHEST_YAW, -0.4)]))
        .key(h + 4.3, InOut, sat.with(&[(HEAD_LOOK, -0.7), (CHEST_YAW, -0.3)]))
        // A hand up: theirs in his.
        .key(h + 4.7, InOut, facing(sat).arm(1, 1.3, 0.4, 0.3).with(&[(HEAD_NOD, -0.1)]))
        .key(h + 5.05, InOut, facing(bent).arm(1, 1.4, 0.3, 0.2))
        .key(h + 5.35, InOut, facing(stood).arm(1, 0.6, 0.2, 0.4))
        // The bump.
        .key(BUMP - 0.2, InOut, facing(stood).arm(1, 1.35, 0.2, 0.8))
        .key(BUMP, In, facing(stood).arm(1, 1.45, 0.15, 0.25).with(&[(CHEST_YAW, -0.12)]))
        .key(BUMP + 0.15, Out, facing(stood).arm(1, 1.3, 0.2, 0.5))
        .key(walk - 0.2, InOut, stood)
        // Back to his spot, walking across, looking where the board went; turned to us again there.
        .key(walk + 0.3, InOut, at(stepping(free, 0, 0.5), down + 0.4).with(&[(ROOT_YAW, -FRAC_PI_2), (HEAD_LOOK, 0.6)]))
        .key(walk + 0.6, InOut, at(stepping(free, 1, 0.5), down + 0.85).with(&[(ROOT_YAW, -FRAC_PI_2), (HEAD_LOOK, 0.7)]))
        .key(walk + 0.9, InOut, at(stepping(free, 0, 0.5), down + 1.25).with(&[(ROOT_YAW, -FRAC_PI_2), (HEAD_LOOK, 0.6)]))
        .key(walk + 1.2, InOut, at(free, 0.0).with(&[(HEAD_LOOK, -0.5)]))
        // A tap of his boot, and it comes; a hop onto it.
        .key(hop - 0.3, InOut, free.with(&[(HIP_Y, 0.56), (CHEST_PITCH, 0.5), (KNEES, 0.8)]).arms(-0.5, 0.3, 0.3))
        .key(hop, Out, free.with(&[(HIP_Y, 0.74)]).arms(0.6, 0.9, 0.4))
        .air(hop, 0.5, 0.32)
        .key(hop + 0.24, InOut, hover(ride().with(&[(ROOT_PIVOT, 0.0), (HIP_Y, 0.8), (KNEES, 0.9)]), 0.25).arms(0.3, 1.2, 0.4))
        .key(hop + 0.5, InOut, touch().with(&[(ROOT_PIVOT, 0.0), (HIP_Y, 0.76)]))
        .key(hop + 0.6, Out, squat().with(&[(ROOT_PIVOT, 0.0), (HIP_Y, 0.54)]))
        .key(hop + 0.5 + LANDING, Back, ride())
        .deck(0.0, Lin, ride())
        .deck(h, Lin, ride())
        .deck(h + 0.012, Lin, ride().with(&[(B_FREE, 1.0)]))
        .deck(h + 0.3, Out, gone.with(&[(B_X, -0.3), (B_Z, -0.8), (B_Y, 0.25), (B_ROLL, 0.6 * PI), (B_YAW, 0.3)]))
        .deck(h + 0.6, In, gone.with(&[(B_X, -0.4), (B_Z, -1.3), (B_ROLL, 0.95 * PI)]))
        .deck(h + 1.0, Out, gone)
        .deck(hop - 0.9, Lin, gone)
        .deck(hop - 0.7, Out, gone.with(&[(B_ROLL, 1.5 * PI), (B_Y, 0.3)]))
        .deck(hop - 0.55, In, gone.with(&[(B_ROLL, TAU), (B_Y, 0.0)]))
        .deck(hop + 0.1, InOut, home.with(&[(B_X, -0.05)]))
        .deck(hop + 0.25, InOut, home)
        .deck(hop + 0.5, Lin, home)
        .deck(hop + 0.512, Lin, ride().with(&[(B_ROLL, TAU)]))
        .extra(|t, _, p| {
            // A rest's sway while he's waiting, none of it once he's been hit.
            let k = within(t, 0.0, HIT - 1.0, 0.6);
            let (a, b) = ((t * TAU / 4.2).sin(), (t * TAU / 2.6 + 0.7).sin());
            p.0[HIP_X] += 0.02 * a * k;
            p.0[CHEST_ROLL] -= 0.04 * a * k;
            p.0[B_ROLL] += 0.05 * b * k;
            p.0[HEAD_LOOK] += 0.22 * (t * TAU / 5.4 + 0.3).sin() * k;
        })
        .puff(h, 0.4, 0.7)
        .puff(h + 0.8, 0.0, 1.4)
        .puff(h + 1.0, -0.6, 0.6)
        .puff(hop - 0.55, -0.4, 0.3)
        .puff(hop + 0.5, 0.0, 0.4)
        // Not his doing, so nothing's called, scored, landed or bailed (the HUD has its own word for it, mod.rs's `trick_line`);
        // dealt only as the round has it (mod.rs's `round`), with whoever runs into him there.
        .when(When::Round)
        .done()
}

/// Whoever runs into him (`knocked`), in their own way's space: going along +x toward where they meet him, which is at its origin
/// (`MET`, turned to `MET_HEADING`: across the picture from its right). In along the front of the park, a push now and then; hit,
/// and thrown back off their board on their back, its tail over, sat up holding their helmet; up, over to him, a hand to help him
/// up, a fist bump, back to their board, and off the way they came, out of the picture.
pub(super) static COLLIDER: std::sync::LazyLock<Clip> = std::sync::LazyLock::new(|| {
    let h = HIT;
    let free = afoot();
    // Lying on their back where they came down, head back the way they came; sat up there; stood.
    let turned = |p: Pose, over: f32| p.with(&[(ROOT_YAW, -FRAC_PI_2), (ROOT_TILT, over), (ROOT_PIVOT, 0.0)]);
    let (lx, lz) = (-0.45, 0.3);
    let lying = turned(free, FRAC_PI_2).with(&[(ROOT_X, lx + 0.4), (ROOT_Z, lz), (ROOT_Y, 0.39), (HEAD_NOD, 0.15), (F0 + POINT, -0.3), (F1 + POINT, -0.3)]).foot(0, [-0.2, 0.02, -0.02]).foot(1, [0.22, 0.25, -0.3]).arm(0, 0.2, 1.3, 0.3).arm(1, 0.1, 1.5, 0.2);
    let sat = turned(sat_down(free), 0.0).with(&[(ROOT_X, lx - 0.33), (ROOT_Z, lz)]);
    let at = |p: Pose, x: f32, z: f32, yaw: f32| p.with(&[(ROOT_X, x), (ROOT_Z, z), (ROOT_YAW, yaw), (ROOT_PIVOT, 0.0)]);
    // Where they walk to, by him (in front of him and to his right), facing him; their board, where it went.
    let (by, board) = ([1.05, 0.5], [-0.8, 0.65]);
    let toward_him = -1.15;
    let to_board = FRAC_PI_2;
    let rolling = |x: f32| ride().with(&[(ROOT_X, x), (HEAD_LOOK, -0.9), (CHEST_YAW, -0.15)]);
    let pushed = |x: f32, foot: f32, swing: f32| pushing(1.0, [foot, 0.0], swing).with(&[(ROOT_X, x)]);
    // Their way in: pushed up to speed, rolling; a push; rolling, eyes down at their board; and him, too late.
    let x_at = |t: f32| -RUN_UP + RUN_UP * (t / h);
    let up = h + 4.35;
    // Back to their board once the fist bump's done (`BUMP`), and off.
    let off = BUMP + 1.2;
    Take::new("collider", Kind::Bail, OnBoard, OnBoard)
        .key(0.0, Lin, rolling(x_at(0.0)))
        .key(2.0, Lin, rolling(x_at(2.0)))
        .key(2.4, Lin, pushed(x_at(2.4), 0.3, 1.0))
        .key(2.75, Lin, pushed(x_at(2.75), -0.3, -1.0))
        .key(3.0, Lin, rolling(x_at(3.0)))
        .key(h - 0.6, Lin, rolling(x_at(h - 0.6)).with(&[(HEAD_NOD, 0.35), (HEAD_LOOK, -0.4)]))
        .key(h - 0.15, Lin, rolling(x_at(h - 0.15)).with(&[(HEAD_NOD, -0.1), (HEAD_LOOK, -1.0), (HIP_Y, 0.7)]).arms(0.9, 1.4, 0.6))
        // Hit: thrown back off it, up, and down on their back.
        .key(h, In, ride().with(&[(ROOT_PIVOT, 0.0), (ROOT_X, -0.05), (CHEST_PITCH, -0.45), (HEAD_NOD, -0.4), (HIP_Y, 0.78)]).arms(1.4, 1.6, 0.4))
        .key(h + 0.2, Out, turned(free, 0.4).with(&[(ROOT_X, -0.3), (ROOT_Z, 0.2), (ROOT_Y, 0.15), (CHEST_PITCH, 0.2), (HEAD_NOD, 0.3), (KNEES, 0.6)]).foot(0, [-0.18, 0.0, -0.05]).foot(1, [0.2, 0.3, -0.4]).arm(0, 1.6, 1.3, 0.2).arm(1, 1.0, 1.5, 0.3))
        .key(h + 0.5, In, lying.with(&[(CHEST_PITCH, 0.15)]).foot(0, [-0.2, 0.2, -0.45]).foot(1, [0.2, 0.3, -0.35]).arm(0, 0.6, 1.6, 0.3).arm(1, 1.2, 1.4, 0.2))
        .air(h + 0.5, 0.24, 0.1)
        .key(h + 0.62, Out, lying.with(&[(ROOT_TILT, FRAC_PI_2 - 0.14), (CHEST_PITCH, 0.3)]).foot(0, [-0.25, 0.3, -0.6]).foot(1, [0.25, 0.35, -0.5]))
        .key(h + 0.8, In, lying)
        .key(h + 1.4, InOut, lying.plus(&[(HEAD_NOD, 0.25), (A0 + RAISE, -0.2)]))
        .key(h + 1.9, InOut, sat)
        .key(h + 2.2, InOut, rubbing(sat, 1.0))
        .key(h + 2.4, InOut, rubbing(sat, -1.0))
        .key(h + 2.6, InOut, rubbing(sat, 1.0))
        .key(h + 2.9, InOut, sat.with(&[(HEAD_LOOK, 0.5)]))
        .key(h + 3.3, InOut, turned(free, 0.0).with(&[(ROOT_X, lx - 0.33), (ROOT_Z, lz), (HIP_Y, 0.42), (CHEST_PITCH, 0.95), (HEAD_NOD, -0.5), (KNEES, 0.9)]).foot(0, [-0.16, 0.0, -0.12]).foot(1, [0.16, 0.0, -0.1]))
        .key(h + 3.6, InOut, at(free, lx - 0.33, lz, -FRAC_PI_2 + 0.4))
        // Over to him: a few steps.
        .key(h + 3.85, InOut, at(stepping(free, 0, 0.5), -0.4, 0.4, -FRAC_PI_2))
        .key(h + 4.1, InOut, at(stepping(free, 1, 0.5), 0.3, 0.47, -FRAC_PI_2))
        .key(up, InOut, at(stepping(free, 0, 0.5), 0.75, 0.5, toward_him))
        .key(up + 0.25, InOut, at(free, by[0], by[1], toward_him).arm(0, 1.0, 0.3, 0.3))
        // A hand to him, and up he comes.
        .key(h + 4.75, InOut, at(free, by[0], by[1], toward_him).with(&[(CHEST_PITCH, 0.35), (HIP_Y, 0.68)]).arm(0, 1.1, 0.25, 0.2))
        .key(h + 5.15, InOut, at(free, by[0], by[1], toward_him).with(&[(CHEST_PITCH, 0.2), (HIP_Y, 0.7)]).arm(0, 0.9, 0.2, 0.4))
        .key(h + 5.4, InOut, at(free, by[0], by[1], toward_him).arm(0, 0.3, 0.14, 0.3))
        .key(BUMP - 0.2, InOut, at(free, by[0], by[1], toward_him).arm(0, 1.35, 0.2, 0.8))
        .key(BUMP, In, at(free, by[0], by[1], toward_him).arm(0, 1.45, 0.15, 0.25))
        .key(BUMP + 0.15, Out, at(free, by[0], by[1], toward_him).arm(0, 1.2, 0.2, 0.6))
        // Back to their board, and on it.
        .key(BUMP + 0.45, InOut, at(stepping(free, 1, 0.5), 0.4, 0.55, to_board))
        .key(BUMP + 0.7, InOut, at(stepping(free, 0, 0.5), -0.3, 0.6, to_board))
        .key(off - 0.35, InOut, at(free.with(&[(HIP_Y, 0.58), (KNEES, 0.8), (CHEST_PITCH, 0.4)]), board[0] + 0.05, board[1], PI))
        .key(off - 0.1, Out, at(free.with(&[(HIP_Y, 0.74)]), board[0], board[1], PI).arms(0.6, 0.9, 0.4))
        .key(off + 0.15, InOut, at(hover(ride(), 0.2), board[0], board[1], PI))
        .key(off + 0.3, In, at(touch(), board[0], board[1], PI))
        .key(off + 0.6, InOut, at(pushing(1.0, [0.3, 0.0], 1.0), board[0] - 0.4, board[1], PI))
        .key(off + 1.0, Lin, at(pushing(1.0, [-0.3, 0.0], -1.0), board[0] - 1.6, board[1], PI))
        .key(off + 1.3, InOut, at(ride(), board[0] - 2.9, board[1], PI).with(&[(HEAD_LOOK, 0.6)]))
        .key(off + 3.5, Lin, at(ride(), board[0] - 16.0, board[1], PI).with(&[(HEAD_LOOK, 0.7)]))
        .deck(0.0, Lin, ride())
        .deck(h, Lin, ride())
        .deck(h + 0.012, Lin, ride().with(&[(B_FREE, 1.0), (B_X, -0.05), (B_YAW, 0.0)]))
        .deck(h + 0.4, Out, ride().with(&[(B_FREE, 1.0), (B_X, -0.3), (B_Z, 0.5), (B_YAW, 0.9), (B_Y, 0.2), (B_PITCH, 0.6)]))
        .deck(h + 0.7, In, ride().with(&[(B_FREE, 1.0), (B_X, -0.6), (B_Z, 0.65), (B_YAW, 2.0)]))
        .deck(h + 1.2, Out, ride().with(&[(B_FREE, 1.0), (B_X, board[0]), (B_Z, board[1]), (B_YAW, PI)]))
        .deck(off + 0.3, Lin, ride().with(&[(B_FREE, 1.0), (B_X, board[0]), (B_Z, board[1]), (B_YAW, PI)]))
        .deck(off + 0.312, Lin, ride())
        .puff(h + 0.5, 0.0, 1.2)
        .puff(h + 0.7, 0.0, 0.5)
        .done()
});

/// A rider of the park's (street.rs) run into head on, in their own way's space going along +x, where they meet at its origin
/// `CRASH_AT` seconds in: thrown back and off to their right, on their back; sat up holding their helmet; up, and back on their
/// board where they came down (`CRASHED`), at rest, to ride on.
pub(super) const CRASH_AT: f32 = 0.3;
pub(super) const CRASHED: [f32; 2] = [-1.1, 0.9];

pub(super) static CRASH: std::sync::LazyLock<Clip> = std::sync::LazyLock::new(|| {
    let h = CRASH_AT;
    let free = afoot();
    let turned = |p: Pose, over: f32| p.with(&[(ROOT_YAW, -FRAC_PI_2), (ROOT_TILT, over), (ROOT_PIVOT, 0.0)]);
    let [ex, ez] = CRASHED;
    let lying = turned(free, FRAC_PI_2).with(&[(ROOT_X, ex + 0.73), (ROOT_Z, ez), (ROOT_Y, 0.39), (HEAD_NOD, 0.15), (F0 + POINT, -0.3), (F1 + POINT, -0.3)]).foot(0, [-0.2, 0.02, -0.02]).foot(1, [0.22, 0.25, -0.3]).arm(0, 0.2, 1.3, 0.3).arm(1, 0.1, 1.5, 0.2);
    let sat = turned(sat_down(free), 0.0).with(&[(ROOT_X, ex), (ROOT_Z, ez)]);
    let stood = free.with(&[(ROOT_X, ex), (ROOT_Z, ez)]);
    let hop = h + 3.6;
    Take::new("crash", Kind::Bail, OnBoard, OnBoard)
        .key(0.0, Lin, ride().with(&[(HEAD_LOOK, -0.8)]))
        .key(h - 0.15, InOut, ride().with(&[(HEAD_LOOK, -0.9), (HIP_Y, 0.7), (CHEST_PITCH, -0.1)]).arms(0.9, 1.4, 0.6))
        .key(h, In, ride().with(&[(ROOT_PIVOT, 0.0), (ROOT_X, -0.05), (CHEST_PITCH, -0.45), (HEAD_NOD, -0.4), (HIP_Y, 0.78)]).arms(1.4, 1.6, 0.4))
        .key(h + 0.2, Out, turned(free, 0.4).with(&[(ROOT_X, -0.35), (ROOT_Z, ez * 0.4), (ROOT_Y, 0.15), (CHEST_PITCH, 0.2), (HEAD_NOD, 0.3), (KNEES, 0.6)]).foot(0, [-0.18, 0.0, -0.05]).foot(1, [0.2, 0.3, -0.4]).arm(0, 1.6, 1.3, 0.2).arm(1, 1.0, 1.5, 0.3))
        .key(h + 0.5, In, lying.with(&[(CHEST_PITCH, 0.15)]).foot(0, [-0.2, 0.2, -0.45]).foot(1, [0.2, 0.3, -0.35]))
        .air(h + 0.5, 0.24, 0.1)
        .key(h + 0.62, Out, lying.with(&[(ROOT_TILT, FRAC_PI_2 - 0.14)]))
        .key(h + 0.8, In, lying)
        .key(h + 1.3, InOut, lying.plus(&[(HEAD_NOD, 0.25)]))
        .key(h + 1.7, InOut, sat)
        .key(h + 1.95, InOut, rubbing(sat, 1.0))
        .key(h + 2.15, InOut, rubbing(sat, -1.0))
        .key(h + 2.4, InOut, sat.with(&[(HEAD_LOOK, 0.5)]))
        .key(h + 2.8, InOut, stood.with(&[(HIP_Y, 0.42), (CHEST_PITCH, 0.95), (HEAD_NOD, -0.5), (KNEES, 0.9)]).foot(0, [-0.16, 0.0, -0.12]).foot(1, [0.16, 0.0, -0.1]))
        .key(h + 3.1, InOut, stood.arms(0.05, 0.14, 0.3))
        .key(hop - 0.15, InOut, stood.with(&[(HIP_Y, 0.56), (CHEST_PITCH, 0.5), (KNEES, 0.8)]).arms(-0.5, 0.3, 0.3))
        .key(hop, Out, stood.with(&[(HIP_Y, 0.74)]).arms(0.6, 0.9, 0.4))
        .air(hop, 0.4, 0.22)
        .key(hop + 0.2, InOut, hover(ride().with(&[(ROOT_PIVOT, 0.0), (ROOT_X, ex), (ROOT_Z, ez), (HIP_Y, 0.8), (KNEES, 0.9)]), 0.2))
        .key(hop + 0.4, InOut, touch().with(&[(ROOT_PIVOT, 0.0), (ROOT_X, ex), (ROOT_Z, ez)]))
        .key(hop + 0.5, Out, squat().with(&[(ROOT_PIVOT, 0.0), (ROOT_X, ex), (ROOT_Z, ez)]))
        .key(hop + 0.4 + LANDING, Back, ride().with(&[(ROOT_X, ex), (ROOT_Z, ez)]))
        .deck(0.0, Lin, ride())
        .deck(h, Lin, ride())
        .deck(h + 0.012, Lin, ride().with(&[(B_FREE, 1.0), (B_X, -0.05)]))
        .deck(h + 0.35, Out, ride().with(&[(B_FREE, 1.0), (B_X, 0.5), (B_Z, ez + 0.6), (B_YAW, 0.8), (B_Y, 0.15), (B_ROLL, 0.5 * PI)]))
        .deck(h + 0.7, In, ride().with(&[(B_FREE, 1.0), (B_X, 0.7), (B_Z, ez + 0.9), (B_YAW, 1.2), (B_ROLL, PI)]))
        .deck(hop - 0.8, Lin, ride().with(&[(B_FREE, 1.0), (B_X, 0.7), (B_Z, ez + 0.9), (B_YAW, 1.2), (B_ROLL, PI)]))
        .deck(hop - 0.55, Out, ride().with(&[(B_FREE, 1.0), (B_X, 0.3), (B_Z, ez + 0.5), (B_YAW, 0.6), (B_ROLL, 1.5 * PI), (B_Y, 0.25)]))
        .deck(hop - 0.35, In, ride().with(&[(B_FREE, 1.0), (B_X, ex + 0.3), (B_Z, ez), (B_YAW, 0.0), (B_ROLL, TAU)]))
        .deck(hop + 0.4, Lin, ride().with(&[(B_FREE, 1.0), (B_X, ex), (B_Z, ez), (B_ROLL, TAU)]))
        .deck(hop + 0.412, Lin, ride().with(&[(B_ROLL, TAU)]))
        .puff(h + 0.5, 0.0, 1.1)
        .puff(hop + 0.4, 0.0, 0.4)
        .done()
});

// --- Lines ------------------------------------------------------------------------------------------------------------------------

/// Where his pushing foot is across from the board (toward us: his toe side), and his hips over the board as he pushes.
const PUSH_Z: f32 = -0.26;
const PUSH_HIPS: f32 = 0.05;

/// Pushing toward `way` (1: the nose; -1: the tail, switch): turned to go, low over the foot that leads, the other off the board
/// at `foot` (along from the root, and up), on our side of it.
pub(super) fn pushing(way: f32, foot: [f32; 2], swing: f32) -> Pose {
    let (pusher, rider) = if way > 0.0 { (0, 1) } else { (1, 0) };
    ride()
        .with(&[(HIP_Y, 0.61), (HIP_X, PUSH_HIPS * way), (HIP_YAW, -0.7 * way), (CHEST_PITCH, 0.42), (CHEST_YAW, 0.3 * swing * way), (HEAD_LOOK, -0.35 * way), (HEAD_NOD, -0.3), (KNEES, 0.2), (FOOT[pusher] + TOES, -1.2 * way)])
        .foot(pusher, [foot[0], foot[1], PUSH_Z])
        .on(rider, 0.14 * way)
        .arm(pusher, 0.7 * swing, 0.3, 0.5)
        .arm(rider, -0.7 * swing, 0.3, 0.5)
}

/// Where his pushing foot's put down and where it's taken up, along from the root, for a push in which the ground goes `far`
/// by (toward the tail, for a positive one): as far before his hip as behind it.
pub(super) fn push_from_to(far: f32) -> (f32, f32) {
    let hip = (PUSH_HIPS - 0.09) * far.signum();
    (hip + far / 2.0, hip - far / 2.0)
}

/// His pushing foot at `t`, if it's on the ground in one of the pushes `way` starts with: where it was put down, less how far
/// the ground's gone by since.
pub(super) fn planted(way: &park::Way, t: f32, p: &mut Pose) {
    for (from, until) in way.pushes.iter().copied() {
        if (from..=until).contains(&t) {
            let far = way.along(until) - way.along(from);
            let f = FOOT[if far > 0.0 { 0 } else { 1 }];
            p.0[f + FX] = push_from_to(far).0 - (way.along(t) - way.along(from));
            p.0[f + FY] = 0.0;
            p.0[f + FZ] = PUSH_Z;
        }
    }
}

/// A line through the park and back (park.rs's `LINE`): his body's keys, at the times its way through the park has him where
/// each belongs. Off to the right, carved round to go away, onto the rail, up the quarter pipe with a grab, back in backward and
/// the revert, a boardslide back along the rail, and home: carved round, a manual most of the run in, slid round to face us.
fn line() -> Clip {
    let line = &*park::LINE;
    let (w, m, h) = (&line.way, &line.marks, &line.marks.home);
    let going = |p: Pose| p.with(&[(HEAD_LOOK, -0.8)]);
    let rolling = going(ride()).with(&[(CHEST_YAW, -0.15)]);
    let grind = going(ride()).with(&[(HIP_Y, 0.68), (CHEST_PITCH, 0.4), (KNEES, 0.95)]).arm(0, -0.2, 1.3, 0.3).arm(1, 0.3, 1.3, 0.3);
    let at = [-0.1, DECK - 0.02, -HALF_WIDE];
    let grabbed = tuck(0.44).with(&[(HIP_Y, 0.78), (CHEST_PITCH, 1.05), (CHEST_ROLL, 0.3), (HEAD_NOD, -0.7), (B_ROLL, 0.45), (KNEES, 1.3)]).arm(0, 0.9, 0.2, 0.5).grab(0, 1.0, at).arm(1, -0.2, 2.2, 0.2);
    let back = |p: Pose| p.with(&[(ROOT_YAW, PI)]);
    // Across the rail, his chest the way he's going.
    let side = |p: Pose| p.with(&[(ROOT_YAW, FRAC_PI_2)]);
    let slide = ride().with(&[(HIP_Y, 0.66), (HIP_X, 0.0), (CHEST_PITCH, 0.45), (KNEES, 1.0)]).arm(0, 0.2, 1.4, 0.3).arm(1, 0.2, 1.4, 0.3);
    let on_back = |p: Pose| about(p, -AXLE, 0.0);
    let manual = back(on_back(ride()).with(&[(B_PITCH, 0.27), (HIP_X, -0.25), (HIP_Y, 0.74), (CHEST_PITCH, 0.3), (CHEST_ROLL, 0.12), (HEAD_LOOK, -0.6), (KNEES, 0.9)]).arms(0.1, 1.35, 0.25));
    let away = |p: Pose| p.with(&[(HEAD_LOOK, -0.6)]);
    // Into a carve, low, looking round it, arms out for it.
    let carving = |p: Pose, way: f32| p.with(&[(HIP_Y, 0.66), (CHEST_PITCH, 0.32), (KNEES, 0.75), (CHEST_YAW, -0.25 * way)]).arms(0.2, 0.75, 0.45);
    pushes(Take::new("line", Kind::Line, OnBoard, OnBoard).key(0.0, Lin, ride()), w, 0.34)
        // Carved round to go away from us.
        .key(m.carve + 0.25, InOut, going(carving(ride(), 1.0)))
        .key(m.carved, InOut, rolling)
        // Onto the rail.
        .key(m.pop - 0.2, InOut, going(crouch()).arms(-0.2, 0.45, 0.4))
        .key(m.pop - 0.1, Lin, going(crouch()).plus(&[(HIP_Y, -0.02)]).arms(0.1, 0.6, 0.4))
        .key(m.pop, InOut, going(pop()).arms(0.4, 0.9, 0.45))
        .key(m.pop + 0.14, Out, going(tuck(0.24)).with(&[(B_PITCH, 0.12)]))
        .key(m.on_rail - 0.12, Flow, going(tuck(0.12)))
        .key(m.on_rail, In, going(touch()).arms(0.3, 1.0, 0.4))
        .key(m.on_rail + 0.1, Out, grind.plus(&[(HIP_Y, -0.1)]))
        .key(m.on_rail + 0.32, Back, grind)
        .key(m.off_rail - 0.1, Lin, grind)
        .key(m.off_rail, Out, going(pop()).with(&[(B_PITCH, 0.2)]))
        .key(m.off_rail + 0.14, Out, going(tuck(0.12)))
        .key(m.down - 0.1, InOut, going(reach()))
        .key(m.down, In, going(touch()))
        .key(m.down + 0.1, Out, going(squat()))
        .key(m.down + 0.4, InOut, rolling)
        // Pushed for the quarter pipe.
        .pushed_between(w, (m.down, m.ramp), &going, rolling)
        // Up the quarter pipe, crouched; off its lip, the grab; and back in, backward.
        .key(m.ramp - 0.05, InOut, rolling)
        .key(m.lip - 0.18, InOut, going(crouch()).with(&[(HIP_Y, 0.56)]).on(0, BACK))
        .key(m.lip, Out, ride().with(&[(HIP_Y, 0.8), (CHEST_PITCH, 0.1)]).arms(0.4, 1.0, 0.4))
        .key(m.lip + 0.16, Out, tuck(0.3).grab(0, 0.0, at))
        .key(m.lip + 0.3, InOut, grabbed)
        .key((m.lip + m.back_in) / 2.0, Flow, grabbed.plus(&[(B_ROLL, 0.15), (A1 + RAISE, 0.2), (HEAD_TILT, 0.15)]))
        .key(m.back_in - 0.3, Flow, grabbed)
        .key(m.back_in - 0.12, InOut, reach().with(&[(HEAD_LOOK, 0.5)]).grab(0, 0.0, at))
        .key(m.back_in, In, touch().with(&[(HEAD_LOOK, 0.6)]))
        .key(m.back_in + 0.1, Out, squat().with(&[(HEAD_LOOK, 0.6), (HIP_Y, 0.52)]))
        .key(m.flat - 0.06, InOut, crouch().with(&[(HEAD_LOOK, 0.6), (HIP_Y, 0.58)]).on(0, BACK))
        // The revert: round on the flat, low, arms thrown round with it.
        .key(m.flat + 0.08, Lin, crouch().with(&[(HIP_Y, 0.56), (CHEST_YAW, 0.4), (HEAD_LOOK, 0.4), (ROOT_YAW, 0.7)]).on(0, BACK).arm(0, 0.5, 0.8, 0.6).arm(1, -0.3, 0.8, 0.6))
        .key(m.flat + 0.36, Lin, back(crouch().with(&[(HIP_Y, 0.56), (CHEST_YAW, -0.2), (HEAD_LOOK, -0.3)]).on(0, BACK).arm(0, -0.2, 0.9, 0.6).arm(1, 0.3, 0.9, 0.6)))
        // The rail again: a quarter turn onto it, along it on the deck's middle, his chest the way he's going, and a quarter back off.
        .key(m.pop2 - 0.32, InOut, back(away(rolling)))
        .key(m.pop2 - 0.2, InOut, back(away(crouch()).with(&[(CHEST_YAW, 0.2)]).arms(-0.2, 0.45, 0.4)))
        .key(m.pop2 - 0.1, Lin, back(away(crouch()).with(&[(CHEST_YAW, 0.1)]).plus(&[(HIP_Y, -0.02)]).arms(0.1, 0.6, 0.4)))
        .key(m.pop2, InOut, back(away(pop()).with(&[(CHEST_YAW, -0.1)]).arms(0.4, 0.9, 0.45)))
        .key(m.pop2 + 0.2, Lin, back(away(tuck(0.24)).with(&[(B_PITCH, 0.1)])).plus(&[(ROOT_YAW, -0.7)]))
        .key(m.on_rail2 - 0.1, Lin, side(tuck(0.1)))
        .key(m.on_rail2, In, side(touch().with(&[(HIP_X, 0.0)]).arms(0.3, 1.0, 0.4)))
        .key(m.on_rail2 + 0.1, Out, side(slide.plus(&[(HIP_Y, -0.1)])))
        .key(m.on_rail2 + 0.32, Back, side(slide))
        .key(m.off_rail2 - 0.1, Lin, side(slide))
        .key(m.off_rail2, Out, side(ride().with(&[(HIP_Y, 0.8), (HIP_X, 0.0), (CHEST_YAW, 0.4)]).arms(0.5, 1.1, 0.4)))
        .key(m.off_rail2 + 0.18, Lin, side(tuck(0.1)).plus(&[(ROOT_YAW, 0.8)]))
        .key(m.down2 - 0.1, Lin, back(away(reach())))
        .key(m.down2, In, back(away(touch())))
        .key(m.down2 + 0.1, Out, back(away(squat())))
        .key(m.down2 + 0.32, InOut, back(away(rolling)))
        // Home: round on the carves, low into each; down into a manual most of the run in.
        .key_if((h.turn1 + h.straight) / 2.0, InOut, back(away(carving(ride(), h.sides[0]))))
        .key_if(h.straight, InOut, back(away(rolling)))
        .pushed_between(w, (h.straight, h.turn2), &|p| back(away(p)), back(away(rolling)))
        .key_if((h.turn2 + h.run_in) / 2.0, InOut, back(away(carving(ride(), h.sides[1]))))
        .key_if(h.run_in, InOut, back(away(rolling)))
        .key(h.manual, InOut, back(away(on_back(ride())).with(&[(B_PITCH, 0.1), (HIP_Y, 0.72)])))
        .key(h.manual + 0.22, InOut, manual)
        .key(h.manual_end, Lin, manual)
        .key(h.manual_end + 0.1, In, back(away(on_back(ride())).with(&[(HIP_Y, 0.72)]).arms(0.3, 0.9, 0.5)))
        .key(h.slide - 0.04, Out, back(away(ride()).with(&[(HIP_Y, 0.66), (CHEST_PITCH, 0.35)]).arms(0.5, 0.6, 0.6)))
        // Home: slid round to face us, low, and up.
        .key(h.slide + 0.1, InOut, back(crouch().with(&[(HIP_Y, 0.6), (CHEST_YAW, 0.5), (HEAD_LOOK, 0.3)]).on(0, BACK).arm(0, 0.7, 0.9, 0.5).arm(1, -0.5, 0.9, 0.5)).plus(&[(ROOT_YAW, 0.4)]))
        .key(h.slide + 0.45, InOut, crouch().with(&[(HIP_Y, 0.56), (HIP_X, 0.12), (HIP_ROLL, -0.2), (CHEST_ROLL, -0.15), (ROOT_YAW, TAU)]).on(0, BACK).arm(0, -0.3, 1.4, 0.3).arm(1, 0.4, 1.4, 0.3))
        .key(h.stop, InOut, crouch().with(&[(HIP_Y, 0.6), (HIP_X, 0.06), (HIP_ROLL, -0.1), (ROOT_YAW, TAU)]).on(0, BACK).arm(0, -0.2, 1.2, 0.3).arm(1, 0.3, 1.2, 0.3))
        .key(h.stop + 0.42, Back, ride().with(&[(ROOT_YAW, TAU)]))
        .extra(move |t, _, p| {
            let line = &*park::LINE;
            let (m, h) = (&line.marks, &line.marks.home);
            planted(&line.way, t, p);
            // The manual's balance, and the grind's.
            let w = wobble(t) * within(t, h.manual + 0.22, h.manual_end, 0.15);
            p.0[B_PITCH] += 0.06 * w;
            p.0[CHEST_ROLL] += 0.08 * w;
            p.0[A0 + RAISE] += 0.3 * w;
            p.0[A1 + RAISE] -= 0.3 * w;
            let w = wobble(t * 1.15) * within(t, m.on_rail + 0.3, m.off_rail - 0.1, 0.15);
            p.0[HIP_Z] += 0.03 * w;
            p.0[CHEST_PITCH] += 0.1 * w;
            p.0[A0 + SWING] -= 0.4 * w;
            p.0[A1 + SWING] -= 0.4 * w;
            p.0[B_ROLL] += 0.03 * w;
            let w = wobble(t * 1.3) * within(t, m.on_rail2 + 0.3, m.off_rail2 - 0.1, 0.15);
            p.0[CHEST_PITCH] += 0.08 * w;
            p.0[A0 + RAISE] += 0.25 * w;
            p.0[A1 + RAISE] -= 0.25 * w;
        })
        // The same balances, for the HUD's meter: keep them as the wobbles above are.
        .poise(Poise::manual(h.manual + 0.22, h.manual_end, 0.15, 1.0))
        .poise(Poise::new(m.on_rail + 0.3, m.off_rail - 0.1, 0.15, 1.15))
        .poise(Poise::new(m.on_rail2 + 0.3, m.off_rail2 - 0.1, 0.15, 1.3))
        .way(w)
        .puff(m.down, 0.0, 0.5)
        .puff(m.flat + 0.15, 0.0, 0.9)
        .puff(m.down2, 0.0, 0.5)
        .puff(h.slide + 0.12, 0.0, 1.0)
        .puff(h.slide + 0.26, 0.0, 0.6)
        .call(m.pop, Trick::Ollie)
        .held(m.on_rail, m.off_rail, Trick::FiftyFifty)
        .held(m.lip + 0.3, m.back_in - 0.3, Trick::Grab)
        .call(m.flat + 0.08, Trick::Revert)
        .held(m.on_rail2, m.off_rail2, Trick::Boardslide)
        .held(h.manual + 0.22, h.manual_end, Trick::Manual)
        .lands(h.manual_end + 0.1)
        .done()
}

// --- All of them ------------------------------------------------------------------------------------------------------------------

/// The pushes a line along `way` starts with (park.rs's `pushed`: its first three), onto `take`: for each, the foot that trails
/// put down ahead of his hips, the ground gone by under it while it's there (`planted` holds it to the ground's speed, to the
/// millimetre), and swung up behind and forward again; and back on the board `after` the last. Those later in the line are
/// keyed where they come (`Take::pushed_between`).
fn pushes(mut take: Take, way: &'static park::Way, after: f32) -> Take {
    let last = way.pushes.len().min(3) - 1;
    for (i, (from, until)) in way.pushes.iter().copied().take(3).enumerate() {
        let far = way.along(until) - way.along(from);
        let (dir, pusher) = (far.signum(), if far > 0.0 { 0 } else { 1 });
        let (down, up) = push_from_to(far);
        take = take.key(from, InOut, pushing(dir, [down, 0.0], 1.0)).key(until, Lin, pushing(dir, [up, 0.0], -1.0)).key(until + 0.13, Out, pushing(dir, [up - 0.06 * dir, 0.24], -0.6).with(&[(FOOT[pusher] + POINT, 0.7), (HIP_Y, 0.66)]));
        if i == last {
            take = take.key(until + after, InOut, ride().with(&[(HEAD_LOOK, -0.8 * dir), (CHEST_YAW, -0.15 * dir)]));
        }
    }
    take
}

/// The other line (park.rs's `LINE2`), off to the left and back, his chest to us on the way out: out switch, his tail first,
/// spun all the way round off the kicker, carved round to go away, a manual across the pad, a heelflip over the quarter pipe's
/// lip, a nose manual back across the pad, and home round from the left, slid to a stop at his spot.
fn line_2() -> Clip {
    let line = &*park::LINE2;
    let (w, m, h) = (&line.way, &line.marks, &line.marks.home);
    // Out, he looks where he's going, to the screen's left; and back, to its right. Once he's spun, he's a turn on; and once
    // the board's flipped, it is.
    let out = |p: Pose| p.with(&[(HEAD_LOOK, 0.8)]);
    let home = |p: Pose| p.with(&[(HEAD_LOOK, -0.8), (ROOT_YAW, TAU), (B_ROLL, -TAU)]);
    let spun = |p: Pose| out(p).with(&[(ROOT_YAW, TAU)]);
    let low = |p: Pose| p.arms(-0.2, 0.45, 0.4);
    let sprung = |p: Pose| p.plus(&[(HIP_Y, -0.02)]).arms(0.1, 0.6, 0.4);
    let popping = |p: Pose| p.arms(0.4, 0.9, 0.45);
    let on_back = |p: Pose| about(p, -AXLE, 0.0);
    let on_front = |p: Pose| about(p, AXLE, 0.0);
    let carving = |p: Pose, way: f32| p.with(&[(HIP_Y, 0.66), (CHEST_PITCH, 0.32), (KNEES, 0.75), (CHEST_YAW, -0.25 * way)]).arms(0.2, 0.75, 0.45);
    let manual = spun(on_back(ride()).with(&[(B_PITCH, 0.27), (HIP_X, -0.25), (HIP_Y, 0.74), (CHEST_PITCH, 0.3), (CHEST_ROLL, 0.12), (KNEES, 0.9)]).arms(0.1, 1.35, 0.25));
    let nose_manual = home(on_front(ride()).with(&[(B_PITCH, -0.25), (HIP_X, 0.2), (HIP_Y, 0.74), (CHEST_PITCH, 0.34), (CHEST_ROLL, -0.14), (KNEES, 0.9)]).arm(0, -0.3, 1.2, 0.3).arm(1, 0.5, 1.4, 0.2).on(1, 0.3));
    let waiting = hover(tuck(0.2), 0.52).with(&[(HIP_Y, 0.84), (CHEST_PITCH, 0.45), (HEAD_NOD, 0.1), (ROOT_YAW, TAU)]).arms(0.2, 1.45, 0.3);
    // The slide home: the board across his way, his chest the way he was going, leant back from it.
    let sliding = |turned: f32| home(crouch()).with(&[(HIP_Y, 0.58), (HIP_Z, 0.14), (HIP_PITCH, -0.2), (CHEST_PITCH, 0.3), (HEAD_LOOK, 0.9), (ROOT_YAW, TAU - turned)]).on(0, BACK).arms(0.9, 0.9, 0.4);
    pushes(Take::new("line-2", Kind::Line, OnBoard, OnBoard).key(0.0, Lin, ride()), w, 0.34)
        // Up the kicker, crouched; off its end, and all the way round, tucked.
        .key(m.kick - 0.1, InOut, low(out(crouch())))
        .key(m.off - 0.08, Lin, sprung(out(crouch())).with(&[(CHEST_YAW, -0.2)]))
        .key(m.off, InOut, popping(out(pop())).with(&[(CHEST_YAW, 0.2)]))
        .key(m.off + 0.14, Lin, out(tuck(0.24)).with(&[(ROOT_YAW, 1.15), (CHEST_YAW, 0.3)]).arms(0.8, 0.5, 1.2))
        .key(m.off + 0.4, Lin, out(tuck(0.28)).with(&[(ROOT_YAW, 3.35), (CHEST_YAW, 0.2)]).arms(0.9, 0.35, 1.8))
        .key(m.down - 0.22, Lin, out(tuck(0.24)).with(&[(ROOT_YAW, 5.3), (CHEST_YAW, 0.1)]).arms(0.8, 0.5, 1.4))
        .key(m.down - 0.1, Lin, spun(reach()))
        .key(m.down, In, spun(touch()))
        .key(m.down + 0.1, Out, spun(squat()))
        // Back up to speed, switch.
        .pushed_between(w, (m.down, m.carve), &spun, spun(ride()))
        // Carved round, low into it, to go away from us.
        .key(m.carve + 0.25, InOut, spun(carving(ride(), 1.0)))
        .key(m.carved, InOut, spun(ride()))
        // Up onto the pad and down on its back wheels: a manual, all the way along it; and popped out of it, off its end.
        .key(m.pop - 0.2, InOut, low(spun(crouch())))
        .key(m.pop - 0.1, Lin, sprung(spun(crouch())))
        .key(m.pop, InOut, popping(spun(pop())))
        .key(m.pop + 0.14, Out, spun(tuck(0.24)).with(&[(B_PITCH, 0.12)]))
        .key(m.on_pad - 0.12, Lin, spun(tuck(0.1)).with(&[(B_PITCH, 0.1)]))
        .key(m.on_pad, In, spun(on_back(touch())).with(&[(B_PITCH, 0.2), (HIP_X, -0.16)]))
        .key(m.on_pad + 0.14, Out, manual)
        .key(m.off_pad - 0.1, Lin, manual)
        .key(m.off_pad, InOut, popping(spun(pop())))
        .key(m.off_pad + 0.14, Out, spun(tuck(0.2)))
        .key(m.down2 - 0.1, InOut, spun(reach()))
        .key(m.down2, In, spun(touch()))
        .key(m.down2 + 0.1, Out, spun(squat()))
        .key(m.down2 + 0.4, InOut, spun(ride()))
        .pushed_between(w, (m.down2, m.ramp), &spun, spun(ride()))
        // Up the quarter pipe, tail first; over its lip, a heelflip; and back in the right way round.
        .key(m.ramp - 0.05, InOut, spun(ride()))
        .key(m.lip - 0.18, InOut, low(spun(crouch())).with(&[(HIP_Y, 0.56)]).on(0, BACK))
        .key(m.lip, InOut, spun(ride()).with(&[(HIP_Y, 0.8), (CHEST_PITCH, 0.1)]).arms(0.4, 1.0, 0.4))
        .key(m.lip + 0.1, Out, spun(hover(tuck(0.2), 0.5)).with(&[(B_ROLL, -0.3)]).foot(1, [0.5, 0.42, -0.24]))
        .key(m.lip + 0.2, InOut, waiting.with(&[(B_ROLL, -1.5)]))
        .key(m.lip + 0.48, Lin, waiting.with(&[(B_ROLL, -TAU)]).plus(&[(HIP_Y, 0.02)]))
        .key(m.lip + 0.54, In, home(tuck(0.2)).with(&[(HIP_Y, 0.78), (HEAD_LOOK, 0.0)]).arms(0.3, 1.2, 0.5))
        .key(m.lip + 0.64, Out, home(tuck(0.22)).with(&[(HEAD_LOOK, -0.3)]).arms(0.3, 1.3, 0.4))
        .key(m.back_in - 0.12, InOut, home(reach()))
        .key(m.back_in, In, home(touch()))
        .key(m.back_in + 0.1, Out, home(squat()).with(&[(HIP_Y, 0.52)]))
        .key(m.flat + 0.12, InOut, home(ride()))
        // The pad again: down on its front wheels, a nose manual back along it, and off its end.
        .key(m.pop2 - 0.2, InOut, low(home(crouch())))
        .key(m.pop2 - 0.1, Lin, sprung(home(crouch())))
        .key(m.pop2, InOut, popping(home(pop())))
        .key(m.pop2 + 0.14, Out, home(tuck(0.24)))
        .key(m.on_pad2 - 0.12, Lin, home(tuck(0.1)).with(&[(B_PITCH, -0.1)]))
        .key(m.on_pad2, In, home(on_front(touch())).with(&[(B_PITCH, -0.18), (HIP_X, 0.12)]).on(1, 0.3))
        .key(m.on_pad2 + 0.14, Out, nose_manual)
        .key(m.off_pad2 - 0.1, Lin, nose_manual)
        .key(m.off_pad2, InOut, home(on_front(ride())).with(&[(HIP_Y, 0.79), (B_PITCH, -0.08)]).arms(0.4, 0.9, 0.45))
        .key(m.off_pad2 + 0.14, Out, home(tuck(0.16)))
        .key(m.down3 - 0.1, InOut, home(reach()))
        .key(m.down3, In, home(touch()))
        .key(m.down3 + 0.1, Out, home(squat()))
        .key(m.down3 + 0.3, InOut, home(ride()))
        // Home: round on the carves, low into each, and the run in.
        .key_if((h.turn1 + h.straight) / 2.0, InOut, home(carving(ride(), h.sides[0])))
        .key_if(h.straight, InOut, home(ride()))
        .pushed_between(w, (h.straight, h.turn2), &home, home(ride()))
        .key_if((h.turn2 + h.run_in) / 2.0, InOut, home(carving(ride(), h.sides[1])))
        .key_if(h.run_in, InOut, home(ride()))
        // Home: the board across his way, leant back from it, dust; and round to us, and up.
        .key(h.slide - 0.12, InOut, home(crouch()).with(&[(HIP_Y, 0.62)]).on(0, BACK))
        .key(h.slide + 0.16, InOut, sliding(1.2))
        .key(h.stop - 0.1, Lin, sliding(1.3))
        .key(h.stop + 0.2, InOut, home(crouch()).with(&[(HIP_Y, 0.62), (HEAD_LOOK, 0.0)]).on(0, BACK).arms(0.3, 1.0, 0.4))
        .key(h.stop + 0.55, Back, home(ride()).with(&[(HEAD_LOOK, 0.0)]))
        .extra(move |t, _, p| {
            let line = &*park::LINE2;
            let m = &line.marks;
            planted(&line.way, t, p);
            // The manual's balance, and the nose manual's.
            for (from, until, way) in [(m.on_pad + 0.14, m.off_pad - 0.1, 1.0f32), (m.on_pad2 + 0.14, m.off_pad2 - 0.1, -1.0)] {
                let w = wobble(t) * within(t, from, until, 0.15);
                p.0[B_PITCH] += 0.06 * w;
                p.0[CHEST_ROLL] += 0.08 * w * way;
                p.0[A0 + RAISE] += 0.3 * w * way;
                p.0[A1 + RAISE] -= 0.3 * w * way;
            }
        })
        // The same balances, for the HUD's meter: keep them as the wobbles above are.
        .poise(Poise::manual(m.on_pad + 0.14, m.off_pad - 0.1, 0.15, 1.0))
        .poise(Poise::manual(m.on_pad2 + 0.14, m.off_pad2 - 0.1, 0.15, 1.0))
        .way(w)
        .puff(m.down, 0.0, 0.6)
        .puff(m.down2, 0.0, 0.4)
        .puff(m.down3, 0.0, 0.4)
        .puff(h.slide + 0.1, 0.0, 1.0)
        .puff(h.slide + 0.24, 0.0, 0.8)
        .puff(h.slide + 0.4, 0.0, 0.5)
        .call(m.off, Trick::Spin)
        .held(m.on_pad, m.off_pad, Trick::Manual)
        .call(m.lip + 0.1, Trick::Heelflip)
        .held(m.on_pad2, m.off_pad2, Trick::NoseManual)
        .lands(m.down3)
        .done()
}

/// The vert line (park.rs's `LINE3`): out to the vert's open end, in along its flat and carved onto it, low and pumping; five
/// walls, each air higher than the last as he pumps for it, each turned half round in the air to come back in nose first: just
/// over the coping, tucked; an indy; a melon; a 540, tucked; and the method, the board pulled up behind him. Carved out of its
/// open end, and home.
fn vert() -> Clip {
    let line = &*park::LINE3;
    let (w, m, h) = (&line.way, &line.marks, &line.marks.home);
    let going = |p: Pose| p.with(&[(HEAD_LOOK, -0.8)]);
    let rolling = going(ride()).with(&[(CHEST_YAW, -0.15)]);
    let carving = |p: Pose, way: f32| p.with(&[(HIP_Y, 0.64), (CHEST_PITCH, 0.34), (KNEES, 0.8), (CHEST_YAW, -0.25 * way)]).arms(0.2, 0.8, 0.45);
    // Turned `k` half turns round his own way.
    let turned = |p: Pose, k: f32| p.plus(&[(ROOT_YAW, k * PI)]);
    let tail = [-0.12, DECK - 0.02, -HALF_WIDE];
    // In the air over the coping: the indy, tucked, the other arm out; the melon, the front hand at his heels; the method, that
    // with the board pulled up behind him.
    let grab = |k: f32| turned(tuck(0.4).with(&[(HIP_Y, 0.8), (CHEST_PITCH, 0.95), (CHEST_ROLL, 0.25), (HEAD_NOD, -0.5), (KNEES, 1.2)]).arm(0, 0.9, 0.2, 0.5).grab(0, 1.0, tail).arm(1, -0.3, 2.1, 0.2), k);
    let tucked = |k: f32| turned(tuck(0.42).with(&[(HIP_Y, 0.76), (CHEST_PITCH, 0.7), (HEAD_NOD, -0.3), (KNEES, 1.3)]).arms(0.6, 0.35, 1.9), k);
    let melon = |k: f32| turned(tuck(0.42).with(&[(HIP_Y, 0.8), (CHEST_PITCH, 0.9), (CHEST_ROLL, -0.2), (HEAD_NOD, -0.45), (KNEES, 1.25)]).arm(1, 0.9, 0.3, 0.5).grab(1, 1.0, [0.02, DECK - 0.02, HALF_WIDE]).arm(0, -0.4, 2.0, 0.2), k);
    let method = |k: f32| turned(tuck(0.46).with(&[(HIP_Y, 0.84), (CHEST_PITCH, 0.6), (CHEST_ROLL, -0.35), (HEAD_NOD, -0.2), (KNEES, 1.4), (B_ROLL, -0.6)]).arm(1, 1.0, 0.4, 0.4).grab(1, 1.0, [0.0, DECK - 0.02, HALF_WIDE]).arm(0, -0.6, 2.2, 0.15), k);
    // Just over the coping, the first: knees up, arms out.
    let small = |k: f32| turned(tuck(0.3).with(&[(HIP_Y, 0.8), (CHEST_PITCH, 0.5), (KNEES, 1.0)]).arms(0.5, 1.2, 0.5), k);
    let mut take = pushes(Take::new("vert", Kind::Line, OnBoard, OnBoard).key(0.0, Lin, ride()), w, 0.34)
        .key(m.way_in + 0.5, InOut, going(carving(ride(), 1.0)))
        .key(m.in_pipe - 0.4, InOut, rolling)
        // In: low, and carved round onto the flat, pumping.
        .key(m.carve + 0.15, InOut, going(carving(crouch().on(0, BACK), 1.0)));
    // The walls: each up from its foot, low; out over the coping and stood up; the air (turned as its trick has it); reaching
    // back for the wall, and down it right down in a squat; up again across the flat.
    type Air<'a> = &'a dyn Fn(f32) -> Pose;
    let walls: [(f32, f32, Air); 5] = [(0.0, 1.0, &small), (1.0, 2.0, &grab), (2.0, 3.0, &melon), (3.0, 6.0, &tucked), (6.0, 7.0, &method)];
    for ((from, to, air), wl) in walls.into_iter().zip(&m.walls) {
        let hang = wl.back_in - wl.lip;
        take = take
            .key(wl.up + 0.05, InOut, turned(going(crouch()).with(&[(HIP_Y, 0.58)]).on(0, BACK), from))
            .key(wl.lip - 0.12, Out, turned(going(ride()).with(&[(HIP_Y, 0.82), (CHEST_PITCH, 0.15)]).arms(0.4, 1.1, 0.4), from));
        // A short air's keyed in fewer steps: there's no time in it for more.
        take = if hang < 0.8 {
            take.key(wl.lip + hang * 0.45, InOut, air(from + (to - from) * 0.5))
        } else {
            take.key(wl.lip + 0.14, Out, turned(tuck(0.3).with(&[(HIP_Y, 0.82)]).arms(0.3, 1.2, 0.5), from + (to - from) * 0.12)).key(wl.lip + hang * 0.4, InOut, air(from + (to - from) * 0.45)).key(wl.lip + hang * 0.68, Flow, air(from + (to - from) * 0.8))
        };
        take = take
            .key(wl.back_in - 0.1, InOut, turned(reach().with(&[(HEAD_NOD, -0.3)]), to))
            .key(wl.back_in, In, turned(touch(), to))
            .key(wl.back_in + 0.12, Out, turned(squat().with(&[(HIP_Y, 0.5)]), to))
            .key(wl.flat + 0.12, InOut, turned(crouch().with(&[(HIP_Y, 0.6)]).on(0, BACK), to));
    }
    take.key(m.out + 0.2, InOut, turned(carving(ride(), -1.0), 7.0))
        .key(m.outside, InOut, turned(rolling, 7.0))
        // Home: round on the carves, low into each, the run in, and slid to a stop.
        .key_if((h.turn1 + h.straight) / 2.0, InOut, turned(carving(ride(), h.sides[0]), 7.0))
        .key_if(h.straight, InOut, turned(rolling, 7.0))
        .pushed_between(w, (h.straight, h.turn2), &|p| turned(p, 7.0), turned(rolling, 7.0))
        .key_if((h.turn2 + h.run_in) / 2.0, InOut, turned(carving(ride(), h.sides[1]), 7.0))
        .key_if(h.run_in, InOut, turned(rolling, 7.0))
        .key(h.slide - 0.12, InOut, turned(crouch().with(&[(HIP_Y, 0.62)]).on(0, BACK), 7.0))
        .key(h.slide + 0.16, InOut, turned(crouch().with(&[(HIP_Y, 0.58), (HIP_Z, 0.14), (HIP_PITCH, -0.2), (CHEST_PITCH, 0.3), (HEAD_LOOK, 0.9)]).on(0, BACK).arms(0.9, 0.9, 0.4), 7.0).plus(&[(ROOT_YAW, -1.2)]))
        .key(h.stop - 0.1, Lin, turned(crouch().with(&[(HIP_Y, 0.58), (HIP_Z, 0.14), (HIP_PITCH, -0.2), (CHEST_PITCH, 0.3), (HEAD_LOOK, 0.9)]).on(0, BACK).arms(0.9, 0.9, 0.4), 7.0).plus(&[(ROOT_YAW, -1.3)]))
        .key(h.stop + 0.2, InOut, turned(crouch().with(&[(HIP_Y, 0.62)]).on(0, BACK).arms(0.3, 1.0, 0.4), 7.0))
        .key(h.stop + 0.55, Back, turned(ride(), 7.0))
        .extra(|t, _, p| planted(&park::LINE3.way, t, p))
        .way(w)
        .puff(h.slide + 0.1, 0.0, 1.0)
        .puff(h.slide + 0.24, 0.0, 0.7)
        .call(m.walls[0].lip + 0.05, Trick::Half)
        .call(m.walls[1].lip + 0.05, Trick::Half)
        .held(m.walls[1].lip + 0.2, m.walls[1].back_in - 0.15, Trick::Indy)
        .call(m.walls[2].lip + 0.05, Trick::Half)
        .held(m.walls[2].lip + 0.2, m.walls[2].back_in - 0.15, Trick::Melon)
        .call(m.walls[3].lip + 0.1, Trick::Spin)
        .call(m.walls[3].lip + 0.5, Trick::Half)
        .call(m.walls[4].lip + 0.05, Trick::Half)
        .held(m.walls[4].lip + 0.2, m.walls[4].back_in - 0.15, Trick::Method)
        .lands(m.walls[4].back_in + 0.1)
        .done()
}

/// A rest-like move at a length of its own under another name, never dealt: for looking at it with the others.
fn shown(name: &'static str, clip: Clip) -> Clip {
    Clip { name, when: When::Called, ..clip }
}

/// Every move but the rests, which are as long as they're asked to be (`rest`, `hold`, `watch`, `squirm`, `clench`).
pub(super) static MOVES: std::sync::LazyLock<Vec<Clip>> = std::sync::LazyLock::new(|| {
    let mut all = vec![
        pick_up(),
        put_down(),
        // On the board.
        tic_tac(),
        rock(),
        shuffle(),
        peer(),
        // Beside it.
        look_at_earth(),
        spin_it(),
        wrist(),
        behind_back(),
        fingertip(),
        guitar(),
        stretch(),
        sitting("sit", false),
        // Tricks.
        ollie(),
        flip("kickflip", Trick::Kickflip, 0.72, 0.55, 0.0, TAU, 0.35),
        flip("heelflip", Trick::Heelflip, 0.72, 0.55, 0.0, -TAU, 0.35),
        flip("shove-it", Trick::ShoveIt, 0.72, 0.5, TAU, 0.0, 0.38),
        flip("360-flip", Trick::TreFlip, 0.78, 0.6, TAU, TAU, 0.42),
        impossible(),
        manual(),
        nose_manual(),
        spin(),
        one_eighty(),
        grab(),
        rail_stand(),
        casper(),
        pogo(),
        no_comply(),
        fingerflip(),
        walk_the_dog(),
        body_varial(),
        // Wacky ones.
        handstand(),
        moon_flip(),
        moonwalk(),
        long_hang(),
        holding_it(),
        pee_go(),
        bail(),
        bail_spin(),
        knocked(),
        line(),
        line_2(),
        vert(),
        // When something happens.
        shiver(),
        flush(),
        impatient(),
        Take::when(Take(sitting("brew", true)), When::Distilling).0,
        aerial(),
        tin_can(),
        shown("watch-3", watch(3.0)),
        shown("squirm-3", squirm(3.0)),
        shown("clench-3", clench(3.0)),
    ];
    // The lines put together from legs (lines.rs).
    all.extend(super::lines::back_lanes());
    all.extend(super::lines::roams());
    all
});

/// The move called `name`.
pub(super) fn named(name: &str) -> Option<&'static Clip> {
    MOVES.iter().find(|c| c.name == name)
}

#[cfg(test)]
mod tests {
    use super::super::super::solid::{V3, dot, sub};
    use super::super::rig::Rig;
    use super::*;

    fn far(a: V3, b: V3) -> f32 {
        dot(sub(a, b), sub(a, b)).sqrt()
    }

    /// How far apart two poses are, at worst: his hips, his helmet, his hands, his soles, and the board's ends.
    fn apart(a: &Pose, b: &Pose) -> f32 {
        let pts = |p: &Pose| {
            let r = Rig::of(p);
            vec![r.pelvis.t, r.head.pt([0.2, 0.4, -0.2]), r.arms[0].2, r.arms[1].2, r.legs[0].3, r.legs[1].3, r.board.pt([0.5, 0.14, 0.13]), r.board.pt([-0.5, 0.14, -0.13])]
        };
        pts(a).iter().zip(pts(b)).map(|(p, q)| far(*p, q)).fold(0.0, f32::max)
    }

    /// For looking at: when each part of each line begins, how long each move is, and where in it the most moves at once.
    #[test]
    #[ignore = "prints"]
    fn what_the_moves_are() {
        for c in MOVES.iter() {
            let mut worst = (0.0f32, 0.0f32);
            for i in 1..=(c.len * 60.0) as usize {
                let d = apart(&c.pose(i as f32 / 60.0), &c.pose((i - 1) as f32 / 60.0));
                if d > worst.0 {
                    worst = (d, i as f32 / 60.0);
                }
            }
            println!("{:14} {:?} {:?}>{:?} {:?} {:.2} s; most at {:.2}: {:.2} m in a sixtieth; airs {:?}", c.name, c.kind, c.from, c.to, c.when, c.len, worst.1, worst.0, c.airs);
            if let Some(way) = c.way {
                println!("  pushes {:?}, {:.2} s of way", way.pushes, way.len());
            }
        }
    }

    /// For looking at a move as a 64 by 48 set has it, which is where it has to read: each of `PMS_SKATE_ONLY`'s moves (by commas)
    /// every `PMS_SKATE_STEP` seconds (a tenth, unless it says) from `PMS_SKATE_FROM` to `PMS_SKATE_TO`, the set's own picture
    /// from column `PMS_SKATE_LEFT` on, `PMS_SKATE_BIG` times as big (four) with hard pixels, row under row, into the folder
    /// `PMS_SKATE_OUT` names as `tiny-<move>.png`.
    #[test]
    #[ignore = "writes pictures somewhere to look at"]
    fn skate_tiny() {
        let Some(out) = std::env::var_os("PMS_SKATE_OUT").map(std::path::PathBuf::from) else { return };
        let var = |name: &str, or: f32| std::env::var(name).ok().and_then(|s| s.parse().ok()).unwrap_or(or);
        let (step, from, to) = (var("PMS_SKATE_STEP", 0.1), var("PMS_SKATE_FROM", 0.0), var("PMS_SKATE_TO", f32::MAX));
        let (big, left, cols) = (var("PMS_SKATE_BIG", 4.0) as usize, (var("PMS_SKATE_LEFT", 16.0) as usize).min(48), var("PMS_SKATE_COLS", 6.0) as usize);
        let only = std::env::var("PMS_SKATE_ONLY").unwrap_or_default();
        let (w, h, gap) = (64usize, 48usize, 3usize);
        let wide = w - left;
        for c in MOVES.iter().filter(|c| only.split(',').any(|n| n == c.name)) {
            let mut frames = Vec::new();
            let mut t = from;
            while t <= c.len.min(to) {
                frames.push(super::super::draw(&super::super::super::bumps::Sc::new(w, h), &super::super::shot_of(c, t, t)).px);
                t += step;
            }
            let rows = frames.len().div_ceil(cols);
            let (sw, sh) = (cols * (wide * big + gap) + gap, rows * (h * big + gap) + gap);
            let mut px = vec![24u8; sw * sh * 3];
            for (n, f) in frames.iter().enumerate() {
                let (ox, oy) = (gap + (n % cols) * (wide * big + gap), gap + (n / cols) * (h * big + gap));
                for y in 0..h * big {
                    for x in 0..wide * big {
                        let at = ((oy + y) * sw + ox + x) * 3;
                        px[at..at + 3].copy_from_slice(&f[(y / big) * w + left + x / big]);
                    }
                }
            }
            let file = std::fs::File::create(out.join(format!("tiny-{}.png", c.name))).unwrap();
            let mut e = png::Encoder::new(file, sw as u32, sh as u32);
            e.set_color(png::ColorType::Rgb);
            e.write_header().unwrap().write_image_data(&px).unwrap();
            println!("{}: {:.1} s, {} frames", c.name, c.len, frames.len());
        }
    }

    /// A move's keys are in the order of their times, its body's and its board's (in an optimized build nothing else says so).
    #[test]
    fn keys_are_in_order() {
        for c in MOVES.iter().chain(&[rest(2.0), hold(2.0), watch(0.3), watch(2.0), squirm(0.3), squirm(2.0), clench(0.3), clench(2.0)]) {
            for track in [&c.body, &c.board] {
                for pair in track.windows(2) {
                    assert!(pair[0].t < pair[1].t, "{}: a key at {} after one at {}", c.name, pair[1].t, pair[0].t);
                }
            }
            assert!(c.len >= c.body.last().map_or(0.0, |k| k.t), "{}", c.name);
        }
    }

    /// The moves that are as long as they're asked to be start and end in their stance whatever that is, a short one too; and
    /// nothing in them jumps.
    #[test]
    fn a_rest_of_any_length_starts_and_ends_in_its_stance() {
        for len in [0.3f32, 0.9, 1.4, 3.0, 7.5] {
            for c in [rest(len), hold(len), watch(len), squirm(len), clench(len)] {
                let stance = if c.from == OnBoard { ride() } else { stand() };
                assert_eq!((c.len, c.from), (len, c.to), "{}", c.name);
                let (start, end) = (apart(&c.pose(0.0), &stance), apart(&c.pose(len), &stance));
                assert!(start < 1e-3 && end < 1e-3, "{} of {len} s: {start:.4} m from its stance as it starts, {end:.4} as it ends", c.name);
                let steps = (len * 60.0) as usize;
                for i in 1..=steps {
                    let d = apart(&c.pose(i as f32 / 60.0), &c.pose((i - 1) as f32 / 60.0));
                    assert!(d < 0.25, "{} of {len} s at {:.2}: something moved {d:.2} m in a sixtieth", c.name, i as f32 / 60.0);
                }
            }
        }
    }

    /// A pushing foot is planted: while it's on the ground it stays where it was put down, to half a centimetre, as the ground
    /// goes by under him.
    #[test]
    fn a_pushing_foot_doesnt_slide() {
        for c in MOVES.iter().filter(|c| c.kind == Kind::Line) {
            let way = c.way.expect("a line has its way");
            for (from, until) in way.pushes.iter().copied() {
                let gone = way.along(until) - way.along(from);
                assert!(until > from && gone.abs() > 0.2, "{}: a push goes somewhere", c.name);
                // The foot that trails pushes: the back one toward the nose, the front one the other way.
                let pusher = if gone > 0.0 { 0 } else { 1 };
                let put = Rig::of(&c.pose(from)).legs[pusher].3;
                assert!(put[1].abs() < 5e-3, "{} at {from:.2}: his foot's put down on the ground, not {:.3} m over it", c.name, put[1]);
                let mut t = from;
                while t <= until {
                    let sole = Rig::of(&c.pose(t)).legs[pusher].3;
                    assert!(far(sole, put) < 5e-3, "{} at {t:.3}: his pushing foot's {:.3} m from where it was put down", c.name, far(sole, put));
                    t += 1.0 / 240.0;
                }
            }
        }
    }

    /// What the HUD's told: every trick, wacky one, line and bail calls what's in it, in order, within its length; lands it after
    /// the last's called, or bails; and every trick there is, is in some move.
    #[test]
    fn every_move_calls_its_tricks() {
        let mut called = Vec::new();
        for c in MOVES.iter() {
            let scored = matches!(c.kind, Kind::Trick | Kind::Wacky | Kind::Line | Kind::Bail);
            assert_eq!(!c.calls.is_empty(), scored, "{}: tricks are called in what scores, and only there", c.name);
            if !scored {
                assert!(c.landed.is_none() && c.bailed.is_none(), "{}", c.name);
                continue;
            }
            assert_eq!(c.bailed.is_some(), c.kind == Kind::Bail, "{}: a bail bails, and nothing else does", c.name);
            assert_ne!(c.landed.is_some(), c.bailed.is_some(), "{}: landed, or bailed", c.name);
            let end = c.landed.or(c.bailed).unwrap_or(0.0);
            assert!(end <= c.len, "{}", c.name);
            let mut last = 0.0;
            for call in &c.calls {
                assert!(call.t >= last && call.until >= call.t && call.t <= end && call.until <= c.len, "{}: {call:?}", c.name);
                last = call.t;
                called.push(call.trick);
            }
        }
        for trick in Trick::ALL {
            assert!(called.contains(trick), "{trick:?} is in no move");
            assert!(trick.points() > 0 && trick.a_second() >= 0);
        }
        assert!(called.iter().all(|t| Trick::ALL.contains(t)));
    }

    /// What's asked for by name is there, as long as it was asked to be, and never dealt; and what a mood deals is its mood's.
    #[test]
    fn the_moves_asked_for_by_name_are_there() {
        for (name, at_most) in [("shiver", 2.1f32), ("flush", 1.5), ("impatient", 2.8)] {
            let c = named(name).unwrap_or_else(|| panic!("no move called {name}"));
            assert!(c.when == When::Called && c.from == OnBoard && c.to == OnBoard && c.len <= at_most, "{name}: {} s", c.len);
        }
        for (name, when, from, to) in [("brew", When::Distilling, 6.0f32, 9.0f32), ("aerial", When::Lost, 3.0, 4.0), ("tin-can", When::Lost, 3.0, 4.0)] {
            let c = named(name).unwrap_or_else(|| panic!("no move called {name}"));
            assert!(c.when == when && c.kind == Kind::Hold && c.from == Holding && c.to == Holding && (from..=to).contains(&c.len), "{name}: {} s", c.len);
        }
        for name in ["line", "bail", "pick-up", "put-down"] {
            assert!(named(name).is_some_and(|c| c.when == When::Any), "{name}");
        }
        // No two the same.
        for (i, c) in MOVES.iter().enumerate() {
            assert!(MOVES.iter().skip(i + 1).all(|d| d.name != c.name), "two called {}", c.name);
        }
    }

    /// Snappy: an ollie's off the ground for about six tenths of a second, a flip trick's whole air's under eight, no air's
    /// much over a second, and nothing but a line or a mood's move is longer than five seconds.
    #[test]
    fn the_timing_is_a_skate_games() {
        for c in MOVES.iter() {
            for (_, hang, high) in &c.airs {
                assert!(*hang <= 1.15 && *high <= 1.0, "{}: an air of {hang} s, {high} m up", c.name);
            }
            if c.when == When::Any && c.kind != Kind::Line {
                // The pogo's the showpiece: hop after hop, so a little longer.
                assert!(c.len <= if c.kind == Kind::Bail { 5.6 } else if c.name == "pogo" { 6.5 } else { 5.2 }, "{}: {} s", c.name, c.len);
            }
        }
        let air = |name: &str| named(name).map_or(0.0, |c| c.airs[0].1);
        assert!((air("ollie") - 0.6).abs() < 0.05 && (0.6..=0.8).contains(&air("kickflip")) && (0.6..=0.8).contains(&air("360-flip")));
        // A line goes round the park, out and home again on carves, so it takes longer than one along the camera's
        // way would, and a little longer again round whatever stands; the vert's five walls, each higher as he pumps, longer still, and the back
        // lane's down it and back (lines.rs) the longest.
        for c in MOVES.iter().filter(|c| c.kind == Kind::Line) {
            let most = if c.name == "vert" { 40.0 } else if c.name.starts_with("sidewalk") { 46.0 } else if c.name.starts_with("roam") { 44.0 } else if c.name.starts_with("back-lane") { 35.0 } else { 25.0 };
            assert!(c.len < most, "{}: {} s", c.name, c.len);
        }
    }
}
