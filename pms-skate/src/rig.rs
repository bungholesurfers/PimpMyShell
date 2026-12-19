//! The skater's body: a boxy astronaut with elbows and knees as a jointed body, and his board as a body of its own. (What each
//! part looks like is for whoever draws him.)
//!
//! A pose is a row of numbers (`Pose`, its channels in `ch`), so that two poses are blended a number at a time, and each part of
//! him can be a little behind the rest (moves.rs). What the numbers say:
//! - **The root** is the ground under him (or what his wheels are on): where, turned about the vertical (a spin), tipped nose up
//!   (a ramp's slope, a flip in the plane he rides in) and fallen back (a bail), about a point as high as `ROOT_PIVOT`.
//! - **His hips** are placed over the root, and turned; his chest on his hips; his helmet on his chest.
//! - **His feet** are where they're put, never where his legs happen to end: each on the board (at a place along it, flat on its
//!   deck, however the board's turned), or free (a place over the root), or between the two; his legs are bent to reach them (two
//!   bones, the knee out to the side and the front). So a foot on the board can't slide on it, and a crouch is only his hips lower.
//! - **His arms** swing from the shoulder and bend at the elbow; a hand that grabs is put on a point of the board, and the arm bent
//!   to reach it.
//! - **The board** is placed over the root and turned about the vertical (a shove-it), nose up (a manual, the pop) and about its
//!   length (a kickflip), about a point of its own (`B_PX`, `B_PY`: an axle for a manual, its tail's tip for a pogo, its middle in
//!   the air).
//! - **What's in his right hand**, if a pose says so (`PROP`): a mug, or a tin can on its string, upright whatever his arm does.
//!
//! He faces -z with nothing turned; the board's nose is +x. His arm 0 and foot 0 are on -x (his right; the board's tail), 1 on +x.

use crate::math::{V3, add, cross, dot, len, lerp, mul, norm, sub};

/// The channels of a pose.
pub mod ch {
    pub const ROOT_X: usize = 0;
    pub const ROOT_Y: usize = 1;
    pub const ROOT_Z: usize = 2;
    pub const ROOT_YAW: usize = 3;
    pub const ROOT_TILT: usize = 4;
    pub const ROOT_ROLL: usize = 5;
    pub const ROOT_PIVOT: usize = 6;
    pub const HIP_X: usize = 7;
    pub const HIP_Y: usize = 8;
    pub const HIP_Z: usize = 9;
    /// Forward (toward his front), positive; as his chest's and his head's nod.
    pub const HIP_PITCH: usize = 10;
    pub const HIP_YAW: usize = 11;
    pub const HIP_ROLL: usize = 12;
    pub const CHEST_PITCH: usize = 13;
    pub const CHEST_YAW: usize = 14;
    pub const CHEST_ROLL: usize = 15;
    pub const HEAD_NOD: usize = 16;
    pub const HEAD_LOOK: usize = 17;
    pub const HEAD_TILT: usize = 18;
    /// How far out to the side his knees point: 0 straight ahead.
    pub const KNEES: usize = 19;
    /// An arm's channels start here (`ARM[0]`, his right; `ARM[1]`, his left): forward, out to the side, turned about itself, the
    /// elbow bent; how much its hand's on the board, and where on it (along, up, across).
    pub const ARM: [usize; 2] = [20, 28];
    pub const SWING: usize = 0;
    pub const RAISE: usize = 1;
    pub const TWIST: usize = 2;
    pub const ELBOW: usize = 3;
    pub const GRAB: usize = 4;
    pub const GRAB_X: usize = 5;
    pub const GRAB_Y: usize = 6;
    pub const GRAB_Z: usize = 7;
    /// A foot's channels start here: how much it's on the board, where along it and across it; where it is when it's free (over
    /// the root); which way its toes point, and how far down.
    pub const FOOT: [usize; 2] = [36, 44];
    pub const ON: usize = 0;
    pub const SLOT: usize = 1;
    pub const SLOT_Z: usize = 2;
    pub const FX: usize = 3;
    pub const FY: usize = 4;
    pub const FZ: usize = 5;
    pub const TOES: usize = 6;
    pub const POINT: usize = 7;
    pub const B_X: usize = 52;
    pub const B_Y: usize = 53;
    pub const B_Z: usize = 54;
    pub const B_YAW: usize = 55;
    pub const B_PITCH: usize = 56;
    pub const B_ROLL: usize = 57;
    pub const B_PX: usize = 58;
    pub const B_PY: usize = 59;
    /// From a half up, the board's its own: placed over his spot, not over the root, wherever he's gone and however he's turned.
    pub const B_FREE: usize = 60;
    /// What's in his right hand: nothing (0), a mug (1) or a tin can on its string (-1); and how far it's tipped toward him (a
    /// mug, drunk from).
    pub const PROP: usize = 61;
    pub const PROP_TIP: usize = 62;
    /// Which way the ground he's on goes, turned about the vertical before anything else of the root: where a way through the
    /// park (park.rs) has him heading, its ramps' slopes tipped up along it (`ROOT_TILT`), and his own turns (`ROOT_YAW`) on top.
    pub const ROOT_HEAD: usize = 63;
    /// How far round the board's wheels have turned on their axles, spun (the pogo's, in the air): not the board's track's.
    pub const WHEELS: usize = 64;
    pub const N: usize = 65;
    /// The board's channels: a track of their own, if a move has one.
    pub const BOARD: std::ops::Range<usize> = B_X..PROP;
}

/// A pose: a number a channel.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Pose(pub [f32; ch::N]);

impl Pose {
    /// This pose with these channels as said.
    pub fn with(mut self, set: &[(usize, f32)]) -> Pose {
        for (c, v) in set {
            self.0[*c] = *v;
        }
        self
    }

    /// This pose with these channels moved by as much.
    pub fn plus(mut self, by: &[(usize, f32)]) -> Pose {
        for (c, v) in by {
            self.0[*c] += *v;
        }
        self
    }

    /// Both arms the same: forward, out, the elbow.
    pub fn arms(self, swing: f32, raise: f32, elbow: f32) -> Pose {
        self.arm(0, swing, raise, elbow).arm(1, swing, raise, elbow)
    }

    pub fn arm(self, i: usize, swing: f32, raise: f32, elbow: f32) -> Pose {
        let a = ch::ARM[i];
        self.with(&[(a + ch::SWING, swing), (a + ch::RAISE, raise), (a + ch::ELBOW, elbow)])
    }

    /// A hand on the board, `w` of the way: at a point along it, above its wheels' foot, and across it.
    pub fn grab(self, i: usize, w: f32, at: V3) -> Pose {
        let a = ch::ARM[i];
        self.with(&[(a + ch::GRAB, w), (a + ch::GRAB_X, at[0]), (a + ch::GRAB_Y, at[1]), (a + ch::GRAB_Z, at[2])])
    }

    /// A foot off the board, at a place over the root.
    pub fn foot(self, i: usize, at: V3) -> Pose {
        let f = ch::FOOT[i];
        self.with(&[(f + ch::ON, 0.0), (f + ch::FX, at[0]), (f + ch::FY, at[1]), (f + ch::FZ, at[2])])
    }

    /// A foot on the board, at a place along it.
    pub fn on(self, i: usize, slot: f32) -> Pose {
        let f = ch::FOOT[i];
        self.with(&[(f + ch::ON, 1.0), (f + ch::SLOT, slot)])
    }

    /// From this to `to`, `t` of the way, a channel at a time.
    pub fn mix(&self, to: &Pose, t: f32) -> Pose {
        Pose(std::array::from_fn(|i| self.0[i] + (to.0[i] - self.0[i]) * t))
    }
}

// --- Turns and moves ----------------------------------------------------------------------------------------------------------

/// Where a part's own space is in the world: which ways its x, y and z go, and where its origin is.
#[derive(Clone, Copy, Debug)]
pub struct Xf {
    pub x: V3,
    pub y: V3,
    pub z: V3,
    pub t: V3,
}

impl Xf {
    /// Where somebody is whose ground's at `t`, who's the way up `up` and whose board points along `nose`.
    pub fn stood(t: V3, nose: V3, up: V3) -> Xf {
        let y = norm(up);
        let z = norm(cross(nose, y));
        Xf { x: cross(y, z), y, z, t }
    }

    pub const SAME: Xf = Xf { x: [1.0, 0.0, 0.0], y: [0.0, 1.0, 0.0], z: [0.0, 0.0, 1.0], t: [0.0; 3] };

    pub fn at(t: V3) -> Xf {
        Xf { t, ..Xf::SAME }
    }

    /// Turned about x: up toward the back, for a positive angle (pms-draw's `turn` has the same ways round).
    pub fn rx(a: f32) -> Xf {
        let (s, c) = a.sin_cos();
        Xf { y: [0.0, c, s], z: [0.0, -s, c], ..Xf::SAME }
    }

    /// About y: the back toward +x.
    pub fn ry(a: f32) -> Xf {
        let (s, c) = a.sin_cos();
        Xf { x: [c, 0.0, -s], z: [s, 0.0, c], ..Xf::SAME }
    }

    /// About z: +x toward up.
    pub fn rz(a: f32) -> Xf {
        let (s, c) = a.sin_cos();
        Xf { x: [c, s, 0.0], y: [-s, c, 0.0], ..Xf::SAME }
    }

    /// A direction of this space, in the world.
    pub fn dir(&self, v: V3) -> V3 {
        add(add(mul(self.x, v[0]), mul(self.y, v[1])), mul(self.z, v[2]))
    }

    /// A point of this space, in the world.
    pub fn pt(&self, p: V3) -> V3 {
        add(self.dir(p), self.t)
    }

    /// `inner`, a space within this one, in the world.
    pub fn then(&self, inner: Xf) -> Xf {
        Xf { x: self.dir(inner.x), y: self.dir(inner.y), z: self.dir(inner.z), t: self.pt(inner.t) }
    }

    /// This space, turned as it is, with its origin at `t`.
    pub fn moved(&self, t: V3) -> Xf {
        Xf { t, ..*self }
    }

    /// A space at `from` whose -y points at `to` (a limb's, hanging from its joint), its front (-z) as near `front` as that leaves it.
    pub fn aim(from: V3, to: V3, front: V3) -> Xf {
        let y = norm(sub(from, to));
        let mut x = cross(y, mul(front, -1.0));
        if dot(x, x) < 1e-8 {
            x = cross(y, [0.0, 0.0, 1.0]);
            if dot(x, x) < 1e-8 {
                x = [1.0, 0.0, 0.0];
            }
        }
        let x = norm(x);
        Xf { x, y, z: cross(x, y), t: from }
    }

    /// Between this turn and `to`, `t` of the way: near enough for a boot between the board and the ground.
    fn toward(&self, to: &Xf, t: f32) -> Xf {
        if t <= 0.0 {
            return *self;
        }
        if t >= 1.0 {
            return *to;
        }
        let y = norm(lerp(self.y, to.y, t));
        let x0 = lerp(self.x, to.x, t);
        let z = norm(cross(x0, y));
        Xf { x: cross(y, z), y, z, t: lerp(self.t, to.t, t) }
    }
}

/// The joint between two bones `l1` and `l2` long, from `a` to as near `c` as they reach, bent toward `pole`; and where they end.
fn two_bones(a: V3, c: V3, l1: f32, l2: f32, pole: V3) -> (V3, V3) {
    let ac = sub(c, a);
    let far = len(ac);
    let d = far.clamp(1e-4, l1 + l2 - 2e-3);
    let dir = if far > 1e-6 { mul(ac, 1.0 / far) } else { [0.0, -1.0, 0.0] };
    let end = add(a, mul(dir, d));
    let x = (l1 * l1 - l2 * l2 + d * d) / (2.0 * d);
    let h = (l1 * l1 - x * x).max(0.0).sqrt();
    let mut perp = sub(pole, mul(dir, dot(pole, dir)));
    if dot(perp, perp) < 1e-8 {
        perp = cross(dir, [1.0, 0.0, 0.0]);
    }
    (add(add(a, mul(dir, x)), mul(norm(perp), h)), end)
}

// --- His measures -------------------------------------------------------------------------------------------------------------

/// From his hips' middle to a hip, across; and down to it.
pub const HIP_OUT: f32 = 0.12;
pub const HIP_DOWN: f32 = 0.02;
/// A thigh and a shin, joint to joint; and an ankle over its sole.
pub const THIGH: f32 = 0.30;
pub const SHIN: f32 = 0.30;
pub const ANKLE: f32 = 0.13;
/// His chest over his hips' middle, his helmet over his chest's foot, a shoulder from there (across, and up).
pub const WAIST: f32 = 0.02;
pub const NECK: f32 = 0.60;
pub const SHOULDER: (f32, f32) = (0.32, 0.52);
/// An upper arm, and a forearm to the palm of its glove.
pub const UPPER: f32 = 0.27;
pub const FORE: f32 = 0.27;

/// The board: its deck's top over its wheels' foot, half its width, its axles from its middle, where its deck ends and its kicks
/// begin, how long a kick is and how far up it's bent, and its tail's tip (along, and up).
pub const DECK: f32 = 0.115;
pub const HALF_WIDE: f32 = 0.13;
pub const AXLE: f32 = 0.24;
pub const FLAT: f32 = 0.36;
pub const KICK: f32 = 0.16;
pub const KICKED: f32 = 0.38;
pub const TIP: (f32, f32) = (0.5, 0.14);

// --- Posed --------------------------------------------------------------------------------------------------------------------

/// What he can have in his right hand.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Prop {
    Mug,
    Can,
}

/// Him and his board in a pose: where each part is.
pub struct Rig {
    pub board: Xf,
    pub pelvis: Xf,
    pub chest: Xf,
    pub head: Xf,
    /// Each arm's upper half and forearm, and its hand.
    pub arms: [(Xf, Xf, V3); 2],
    /// Each leg's thigh, shin and boot, and its sole.
    pub legs: [(Xf, Xf, Xf, V3); 2],
    /// What's in his right hand, if anything, and where: upright whatever his arm does (but tipped as the pose says), its front
    /// the way his chest faces.
    pub prop: Option<(Prop, Xf)>,
    /// How far round its wheels have turned.
    pub wheels: f32,
}

impl Rig {
    /// Him, as he is in a space of his own (its ground under him, its x the way his board points), where that space is in the world.
    pub fn placed(&self, at: &Xf) -> Rig {
        Rig {
            board: at.then(self.board),
            pelvis: at.then(self.pelvis),
            chest: at.then(self.chest),
            head: at.then(self.head),
            arms: self.arms.map(|(u, f, h)| (at.then(u), at.then(f), at.pt(h))),
            legs: self.legs.map(|(t, s, b, o)| (at.then(t), at.then(s), at.then(b), at.pt(o))),
            prop: self.prop.map(|(p, x)| (p, at.then(x))),
            wheels: self.wheels,
        }
    }

    pub fn of(p: &Pose) -> Rig {
        let v = &p.0;
        let pivot = [0.0, v[ch::ROOT_PIVOT], 0.0];
        let root = Xf::at(add([v[ch::ROOT_X], v[ch::ROOT_Y], v[ch::ROOT_Z]], pivot)).then(Xf::ry(v[ch::ROOT_HEAD])).then(Xf::rz(v[ch::ROOT_TILT])).then(Xf::ry(v[ch::ROOT_YAW])).then(Xf::rx(v[ch::ROOT_ROLL])).then(Xf::at(mul(pivot, -1.0)));
        let about = [v[ch::B_PX], v[ch::B_PY], 0.0];
        let over = if v[ch::B_FREE] >= 0.5 { Xf::SAME } else { root };
        let board = over.then(Xf::at(add([v[ch::B_X], v[ch::B_Y], v[ch::B_Z]], about))).then(Xf::ry(v[ch::B_YAW])).then(Xf::rz(v[ch::B_PITCH])).then(Xf::rx(v[ch::B_ROLL])).then(Xf::at(mul(about, -1.0)));
        let pelvis = root.then(Xf::at([v[ch::HIP_X], v[ch::HIP_Y], v[ch::HIP_Z]])).then(Xf::ry(v[ch::HIP_YAW])).then(Xf::rz(v[ch::HIP_ROLL])).then(Xf::rx(-v[ch::HIP_PITCH]));
        let chest = pelvis.then(Xf::at([0.0, WAIST, 0.0])).then(Xf::ry(v[ch::CHEST_YAW])).then(Xf::rz(v[ch::CHEST_ROLL])).then(Xf::rx(-v[ch::CHEST_PITCH]));
        let head = chest.then(Xf::at([0.0, NECK, 0.0])).then(Xf::ry(v[ch::HEAD_LOOK])).then(Xf::rz(v[ch::HEAD_TILT])).then(Xf::rx(-v[ch::HEAD_NOD]));
        let front = chest.dir([0.0, 0.0, -1.0]);
        let arms = [0usize, 1].map(|i| {
            let (a, side) = (ch::ARM[i], if i == 0 { -1.0f32 } else { 1.0 });
            let shoulder = chest.pt([side * SHOULDER.0, SHOULDER.1, 0.0]);
            let upper = chest.then(Xf::rx(v[a + ch::SWING])).then(Xf::rz(side * v[a + ch::RAISE])).then(Xf::ry(side * v[a + ch::TWIST]));
            let mut elbow = add(shoulder, upper.dir([0.0, -UPPER, 0.0]));
            let mut hand = add(elbow, upper.then(Xf::rx(v[a + ch::ELBOW])).dir([0.0, -FORE, 0.0]));
            let grab = v[a + ch::GRAB].clamp(0.0, 1.0);
            if grab > 0.0 {
                let to = lerp(hand, board.pt([v[a + ch::GRAB_X], v[a + ch::GRAB_Y], v[a + ch::GRAB_Z]]), grab);
                // Bent the way it was: its elbow's side of the line from his shoulder to his hand.
                (elbow, hand) = two_bones(shoulder, to, UPPER, FORE, sub(elbow, lerp(shoulder, hand, 0.5)));
            }
            (Xf::aim(shoulder, elbow, front), Xf::aim(elbow, hand, front), hand)
        });
        let legs = [0usize, 1].map(|i| {
            let (f, side) = (ch::FOOT[i], if i == 0 { -1.0f32 } else { 1.0 });
            let hip = pelvis.pt([side * HIP_OUT, -HIP_DOWN, 0.0]);
            let toes = Xf::ry(v[f + ch::TOES]).then(Xf::rx(-v[f + ch::POINT]));
            let free = root.then(Xf::at([v[f + ch::FX], v[f + ch::FY], v[f + ch::FZ]])).then(toes);
            let on = board.then(Xf::at([v[f + ch::SLOT], DECK, v[f + ch::SLOT_Z]])).then(toes);
            let sole = free.toward(&on, v[f + ch::ON]);
            let pole = pelvis.dir(norm([side * v[ch::KNEES], 0.0, -1.0]));
            let (knee, ankle) = two_bones(hip, add(sole.t, mul(sole.y, ANKLE)), THIGH, SHIN, pole);
            (Xf::aim(hip, knee, pole), Xf::aim(knee, ankle, pole), sole.moved(ankle), sub(ankle, mul(sole.y, ANKLE)))
        });
        let which = if v[ch::PROP] >= 0.5 {
            Some(Prop::Mug)
        } else if v[ch::PROP] <= -0.5 {
            Some(Prop::Can)
        } else {
            None
        };
        let prop = which.map(|which| {
            // Upright, its back the way his chest's is, as near as that leaves it.
            let mut back = [chest.z[0], 0.0, chest.z[2]];
            if dot(back, back) < 1e-6 {
                back = [0.0, 0.0, 1.0];
            }
            let (y, z) = ([0.0, 1.0, 0.0], norm(back));
            (which, Xf { x: cross(y, z), y, z, t: arms[0].2 }.then(Xf::rx(v[ch::PROP_TIP])))
        });
        Rig { board, pelvis, chest, head, arms, legs, prop, wheels: v[ch::WHEELS] }
    }

    /// The lowest any of the board's wheels and its two tips is, over the root's ground: what touches first.
    pub fn board_clear(&self) -> f32 {
        let mut low = f32::MAX;
        for x in [-AXLE, AXLE] {
            for z in [-HALF_WIDE, HALF_WIDE] {
                low = low.min(self.board.pt([x, 0.0, z])[1]);
            }
        }
        for end in [-1.0f32, 1.0] {
            low = low.min(self.board.pt([end * TIP.0, TIP.1, 0.0])[1]);
        }
        low
    }
}
