//! The skater's rig: the bumps' boxy astronaut (bumps.rs's, box for box, with elbows and pads besides) as a jointed body, and his
//! board as a body of its own.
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
//! - **The day's dress** isn't a pose's: whoever draws him says (`Dress`: a Santa hat on his helmet, an orange board).
//!
//! He faces -z (the camera) with nothing turned; the board's nose is +x. His arm 0 and foot 0 are on -x (his right, the screen's
//! left; the board's tail), 1 on +x.

use std::sync::LazyLock;

use super::super::bumps::{BOOT, PEE, RED, SUIT, WHITE, chest, visor};
use super::super::solid::{Face, Mesh, Rgb, Side, V3, add, all, color, cross, cube, dot, lerp, mul, norm, one, only, sub, textured};

/// The channels of a pose.
pub(super) mod ch {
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
pub(super) struct Pose(pub [f32; ch::N]);

impl Pose {
    /// This pose with these channels as said.
    pub(super) fn with(mut self, set: &[(usize, f32)]) -> Pose {
        for (c, v) in set {
            self.0[*c] = *v;
        }
        self
    }

    /// This pose with these channels moved by as much.
    pub(super) fn plus(mut self, by: &[(usize, f32)]) -> Pose {
        for (c, v) in by {
            self.0[*c] += *v;
        }
        self
    }

    /// Both arms the same: forward, out, the elbow.
    pub(super) fn arms(self, swing: f32, raise: f32, elbow: f32) -> Pose {
        self.arm(0, swing, raise, elbow).arm(1, swing, raise, elbow)
    }

    pub(super) fn arm(self, i: usize, swing: f32, raise: f32, elbow: f32) -> Pose {
        let a = ch::ARM[i];
        self.with(&[(a + ch::SWING, swing), (a + ch::RAISE, raise), (a + ch::ELBOW, elbow)])
    }

    /// A hand on the board, `w` of the way: at a point along it, above its wheels' foot, and across it.
    pub(super) fn grab(self, i: usize, w: f32, at: V3) -> Pose {
        let a = ch::ARM[i];
        self.with(&[(a + ch::GRAB, w), (a + ch::GRAB_X, at[0]), (a + ch::GRAB_Y, at[1]), (a + ch::GRAB_Z, at[2])])
    }

    /// A foot off the board, at a place over the root.
    pub(super) fn foot(self, i: usize, at: V3) -> Pose {
        let f = ch::FOOT[i];
        self.with(&[(f + ch::ON, 0.0), (f + ch::FX, at[0]), (f + ch::FY, at[1]), (f + ch::FZ, at[2])])
    }

    /// A foot on the board, at a place along it.
    pub(super) fn on(self, i: usize, slot: f32) -> Pose {
        let f = ch::FOOT[i];
        self.with(&[(f + ch::ON, 1.0), (f + ch::SLOT, slot)])
    }

    /// From this to `to`, `t` of the way, a channel at a time.
    pub(super) fn mix(&self, to: &Pose, t: f32) -> Pose {
        Pose(std::array::from_fn(|i| self.0[i] + (to.0[i] - self.0[i]) * t))
    }
}

// --- Turns and moves ----------------------------------------------------------------------------------------------------------

/// Where a part's own space is in the world: which ways its x, y and z go, and where its origin is.
#[derive(Clone, Copy, Debug)]
pub(super) struct Xf {
    pub x: V3,
    pub y: V3,
    pub z: V3,
    pub t: V3,
}

impl Xf {
    pub(super) const SAME: Xf = Xf { x: [1.0, 0.0, 0.0], y: [0.0, 1.0, 0.0], z: [0.0, 0.0, 1.0], t: [0.0; 3] };

    pub(super) fn at(t: V3) -> Xf {
        Xf { t, ..Xf::SAME }
    }

    /// Turned about x: up toward the back, for a positive angle (solid.rs's `turn` has the same ways round).
    pub(super) fn rx(a: f32) -> Xf {
        let (s, c) = a.sin_cos();
        Xf { y: [0.0, c, s], z: [0.0, -s, c], ..Xf::SAME }
    }

    /// About y: the back toward +x.
    pub(super) fn ry(a: f32) -> Xf {
        let (s, c) = a.sin_cos();
        Xf { x: [c, 0.0, -s], z: [s, 0.0, c], ..Xf::SAME }
    }

    /// About z: +x toward up.
    pub(super) fn rz(a: f32) -> Xf {
        let (s, c) = a.sin_cos();
        Xf { x: [c, s, 0.0], y: [-s, c, 0.0], ..Xf::SAME }
    }

    /// A direction of this space, in the world.
    pub(super) fn dir(&self, v: V3) -> V3 {
        add(add(mul(self.x, v[0]), mul(self.y, v[1])), mul(self.z, v[2]))
    }

    /// A point of this space, in the world.
    pub(super) fn pt(&self, p: V3) -> V3 {
        add(self.dir(p), self.t)
    }

    /// `inner`, a space within this one, in the world.
    pub(super) fn then(&self, inner: Xf) -> Xf {
        Xf { x: self.dir(inner.x), y: self.dir(inner.y), z: self.dir(inner.z), t: self.pt(inner.t) }
    }

    /// This space, turned as it is, with its origin at `t`.
    fn moved(&self, t: V3) -> Xf {
        Xf { t, ..*self }
    }

    /// A space at `from` whose -y points at `to` (a limb's, hanging from its joint), its front (-z) as near `front` as that leaves it.
    fn aim(from: V3, to: V3, front: V3) -> Xf {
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

fn len(v: V3) -> f32 {
    dot(v, v).sqrt()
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
const HIP_OUT: f32 = 0.12;
const HIP_DOWN: f32 = 0.02;
/// A thigh and a shin, joint to joint; and an ankle over its sole.
pub(super) const THIGH: f32 = 0.30;
pub(super) const SHIN: f32 = 0.30;
pub(super) const ANKLE: f32 = 0.13;
/// His chest over his hips' middle, his helmet over his chest's foot, a shoulder from there (across, and up).
const WAIST: f32 = 0.02;
const NECK: f32 = 0.60;
const SHOULDER: (f32, f32) = (0.32, 0.52);
/// An upper arm, and a forearm to the palm of its glove.
const UPPER: f32 = 0.27;
const FORE: f32 = 0.27;

/// The board: its deck's top over its wheels' foot, half its width, its axles from its middle, where its deck ends and its kicks
/// begin, how long a kick is and how far up it's bent, and its tail's tip (along, and up).
pub(super) const DECK: f32 = 0.115;
pub(super) const HALF_WIDE: f32 = 0.13;
pub(super) const AXLE: f32 = 0.24;
const FLAT: f32 = 0.36;
const KICK: f32 = 0.16;
const KICKED: f32 = 0.38;
pub(super) const TIP: (f32, f32) = (0.5, 0.14);

const PACK: Rgb = [170, 172, 186];
const PAD: Rgb = [66, 68, 80];
const GRIP: Rgb = [40, 40, 48];
const TRUCK: Rgb = [170, 172, 186];
const NAVY: Rgb = [28, 34, 82];
const PUMPKIN: Rgb = [240, 128, 22];
const PUMPKIN_DARK: Rgb = [176, 84, 14];
const CARVED: Rgb = [34, 24, 16];
const STALK: Rgb = [70, 120, 44];
const CHINA: Rgb = [236, 236, 244];
const TIN: Rgb = [186, 190, 204];
const STRING: Rgb = [214, 214, 222];

static PELVIS: LazyLock<Mesh> = LazyLock::new(|| {
    let mut m = cube([-0.26, -0.03, -0.18], [0.26, 0.05, 0.18], all(color(BOOT)), false);
    m.extend(cube([-0.23, -0.13, -0.15], [0.23, -0.03, 0.15], all(color(SUIT)), false));
    m
});

static CHEST: LazyLock<Mesh> = LazyLock::new(|| {
    let mut m = cube([-0.25, 0.0, -0.17], [0.25, 0.58, 0.17], one(Side::Front, textured(chest), color(SUIT)), false);
    m.extend(cube([-0.22, 0.06, 0.17], [0.22, 0.54, 0.38], all(color(PACK)), false));
    m.extend(cube([-0.17, 0.56, -0.175], [0.17, 0.62, 0.17], all(color(BOOT)), false));
    m
});

static HELMET: LazyLock<Mesh> = LazyLock::new(|| cube([-0.21, 0.0, -0.21], [0.21, 0.44, 0.21], one(Side::Front, textured(visor), color(SUIT)), false));

static UPPER_ARM: LazyLock<Mesh> = LazyLock::new(|| {
    let mut m = cube([-0.07, -UPPER, -0.07], [0.07, 0.0, 0.07], all(color(SUIT)), false);
    m.extend(cube([-0.075, -0.13, -0.075], [0.075, -0.07, 0.075], all(color(RED)), false));
    m
});

static FOREARM: LazyLock<Mesh> = LazyLock::new(|| {
    let mut m = cube([-0.065, -0.19, -0.065], [0.065, 0.0, 0.065], all(color(SUIT)), false);
    // An elbow pad, and the glove.
    m.extend(cube([-0.078, -0.07, -0.01], [0.078, 0.03, 0.085], all(color(PAD)), false));
    m.extend(cube([-0.08, -0.31, -0.08], [0.08, -0.19, 0.08], all(color(BOOT)), false));
    m
});

static THIGH_MESH: LazyLock<Mesh> = LazyLock::new(|| cube([-0.09, -THIGH, -0.09], [0.09, 0.0, 0.09], all(color(SUIT)), false));

static SHIN_MESH: LazyLock<Mesh> = LazyLock::new(|| {
    let mut m = cube([-0.085, -SHIN, -0.085], [0.085, 0.0, 0.085], all(color(SUIT)), false);
    // A knee pad.
    m.extend(cube([-0.098, -0.09, -0.11], [0.098, 0.04, -0.01], all(color(PAD)), false));
    m
});

static BOOT_MESH: LazyLock<Mesh> = LazyLock::new(|| cube([-0.1, -ANKLE, -0.17], [0.1, 0.0, 0.1], all(color(BOOT)), false));

/// A board, its wheels' foot at its origin: grip on top, `under` underneath with what's `stuck` on it (thin, each from where to
/// where along and across, and its color), its edges `edge`, and its nose's underside and its tail's each a color of its own, so
/// that which way up and which way round it is shows from anywhere.
fn board(under: Rgb, edge: Rgb, ends: [Rgb; 2], stuck: &[([f32; 4], Rgb)]) -> Mesh {
    let deck = |under: Rgb| move |s: Side| Some(color(match s {
        Side::Top => GRIP,
        Side::Bottom => under,
        _ => edge,
    }));
    let mut m = cube([-FLAT, 0.085, -HALF_WIDE], [FLAT, DECK, HALF_WIDE], deck(under), false);
    for ([x0, x1, z0, z1], c) in stuck {
        m.extend(cube([*x0, 0.079, *z0], [*x1, 0.085, *z1], all(color(*c)), false));
    }
    for (end, under) in [(1.0f32, ends[0]), (-1.0, ends[1])] {
        let kick = if end > 0.0 { cube([0.0, 0.0, -HALF_WIDE], [KICK, 0.03, HALF_WIDE], deck(under), false) } else { cube([-KICK, 0.0, -HALF_WIDE], [0.0, 0.03, HALF_WIDE], deck(under), false) };
        put(&kick, &Xf::at([end * FLAT, 0.085, 0.0]).then(Xf::rz(end * KICKED)), &mut m);
        m.extend(cube([end * AXLE - 0.035, 0.04, -0.1], [end * AXLE + 0.035, 0.085, 0.1], all(color(TRUCK)), false));
    }
    m
}

/// A wheel, its middle at its origin, its axle along z: white where it rolls and grey on its other sides, so that it shows when it
/// spins.
static WHEEL: LazyLock<Mesh> = LazyLock::new(|| cube([-0.045, -0.045, -0.035], [0.045, 0.045, 0.035], |s: Side| Some(color(if matches!(s, Side::Left | Side::Right) { WHEEL_SIDE } else { WHITE })), false));
const WHEEL_SIDE: Rgb = [150, 152, 166];

/// His board: pee-yellow underneath with a red band, its nose's underside red and its tail's navy.
static BOARD: LazyLock<Mesh> = LazyLock::new(|| board(PEE, RED, [RED, NAVY], &[([-0.11, 0.11, -HALF_WIDE, HALF_WIDE], RED)]));

/// And Halloween's: a pumpkin's orange, with its face cut in it (two eyes toward the nose, a nose, and a mouth turned up at its
/// ends), and a stalk's green under its nose.
static PUMPKIN_BOARD: LazyLock<Mesh> = LazyLock::new(|| {
    let cut = |x0: f32, x1: f32, z0: f32, z1: f32| ([x0, x1, z0, z1], CARVED);
    board(PUMPKIN, PUMPKIN_DARK, [STALK, PUMPKIN_DARK], &[cut(0.1, 0.2, -0.1, -0.03), cut(0.1, 0.2, 0.03, 0.1), cut(-0.04, 0.03, -0.025, 0.025), cut(-0.2, -0.11, -0.1, 0.1), cut(-0.11, -0.07, -0.1, -0.06), cut(-0.11, -0.07, 0.06, 0.1)])
});

/// A mug, held: where his hand is at its origin, his front toward -z. White, a red band round it, with what the urine processor
/// made in it.
static MUG: LazyLock<Mesh> = LazyLock::new(|| {
    let mut m = cube([-0.085, -0.08, -0.2], [0.085, 0.12, -0.03], all(color(CHINA)), false);
    m.extend(cube([-0.065, 0.117, -0.18], [0.065, 0.123, -0.05], only(Side::Top, color(PEE)), false));
    m.extend(cube([0.085, -0.04, -0.14], [0.13, 0.07, -0.09], all(color(CHINA)), false));
    m.extend(cube([-0.088, -0.03, -0.203], [0.088, 0.03, -0.027], all(color(RED)), false));
    m
});

/// A tin can, held to his helmet, and its string: from its far end straight up, further than any picture goes.
static CAN: LazyLock<Mesh> = LazyLock::new(|| {
    let mut m = cube([-0.13, -0.08, -0.08], [0.07, 0.08, 0.08], all(color(TIN)), false);
    m.extend(cube([-0.08, -0.084, -0.084], [0.02, 0.084, 0.084], all(color(RED)), false));
    m.extend(cube([-0.146, -0.014, -0.014], [-0.118, 9.0, 0.014], all(color(STRING).unlit()), false));
    m
});

/// December's hat, on his helmet (the helmet's foot at its origin): a white brim round its top, red above it, bent over to one
/// side, and a white bobble on its end.
static SANTA_HAT: LazyLock<Mesh> = LazyLock::new(|| {
    let mut m = cube([-0.235, 0.36, -0.235], [0.235, 0.46, 0.235], all(color(WHITE)), false);
    m.extend(cube([-0.19, 0.46, -0.19], [0.19, 0.58, 0.19], all(color(RED)), false));
    m.extend(cube([-0.11, 0.58, -0.13], [0.17, 0.68, 0.13], all(color(RED)), false));
    m.extend(cube([0.05, 0.62, -0.08], [0.27, 0.74, 0.08], all(color(RED)), false));
    m.extend(cube([0.24, 0.5, -0.07], [0.38, 0.64, 0.07], all(color(WHITE)), false));
    m
});

/// `mesh`, in `xf`'s space, onto `out`.
pub(super) fn put(mesh: &[Face], xf: &Xf, out: &mut Mesh) {
    out.extend(mesh.iter().map(|f| Face { pts: f.pts.map(|p| xf.pt(p)), n: xf.dir(f.n), ..*f }));
}

// --- Posed --------------------------------------------------------------------------------------------------------------------

/// What he can have in his right hand.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Prop {
    Mug,
    Can,
}

/// How he's dressed for the day: a Santa hat on his helmet (December), an orange board (Halloween).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(super) struct Dress {
    pub santa_hat: bool,
    pub pumpkin_board: bool,
}

/// Him and his board in a pose: where each part is.
pub(super) struct Rig {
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
    pub(super) fn of(p: &Pose) -> Rig {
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

    /// His faces, onto `out`, and what's in his hand.
    #[cfg(test)]
    pub(super) fn body(&self, out: &mut Mesh) {
        self.body_dressed(out, Dress::default());
    }

    /// The same, dressed for the day.
    pub(super) fn body_dressed(&self, out: &mut Mesh, dress: Dress) {
        put(&PELVIS, &self.pelvis, out);
        put(&CHEST, &self.chest, out);
        put(&HELMET, &self.head, out);
        if dress.santa_hat {
            put(&SANTA_HAT, &self.head, out);
        }
        if let Some((which, at)) = &self.prop {
            put(if *which == Prop::Mug { &MUG } else { &CAN }, at, out);
        }
        for (upper, fore, _) in &self.arms {
            put(&UPPER_ARM, upper, out);
            put(&FOREARM, fore, out);
        }
        for (thigh, shin, boot, _) in &self.legs {
            put(&THIGH_MESH, thigh, out);
            put(&SHIN_MESH, shin, out);
            put(&BOOT_MESH, boot, out);
        }
    }

    /// Someone else in his suit, of another colour (the park's crew, crew.rs): what's the suit's white is `suit`, and the board's
    /// underside `under`; none of the day's dress. Their pads and their boots are his.
    pub(super) fn body_in(&self, out: &mut Mesh, suit: Rgb, under: Rgb) {
        let from = out.len();
        self.body_dressed(out, Dress::default());
        self.deck_dressed(out, Dress::default());
        for f in &mut out[from..] {
            if f.mat.tex.is_none() && f.mat.color == SUIT {
                f.mat.color = suit;
            } else if f.mat.tex.is_none() && f.mat.color == PEE {
                f.mat.color = under;
            }
        }
    }

    /// Someone in his suit of another colour, without a board: who's watching, sat or stood (street.rs).
    pub(super) fn figure_in(&self, out: &mut Mesh, suit: Rgb) {
        let from = out.len();
        self.body_dressed(out, Dress::default());
        for f in &mut out[from..] {
            if f.mat.tex.is_none() && f.mat.color == SUIT {
                f.mat.color = suit;
            }
        }
    }

    /// His board's.
    #[cfg(test)]
    pub(super) fn deck(&self, out: &mut Mesh) {
        self.deck_dressed(out, Dress::default());
    }

    /// The same, as the day has it.
    pub(super) fn deck_dressed(&self, out: &mut Mesh, dress: Dress) {
        put(if dress.pumpkin_board { &PUMPKIN_BOARD } else { &BOARD }, &self.board, out);
        for end in [-1.0f32, 1.0] {
            for side in [-1.0f32, 1.0] {
                put(&WHEEL, &self.board.then(Xf::at([end * AXLE, 0.045, side * 0.125])).then(Xf::rz(self.wheels)), out);
            }
        }
    }

    /// The lowest any of the board's wheels and its two tips is, over the root's ground: what touches first.
    #[cfg(test)]
    pub(super) fn board_clear(&self) -> f32 {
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

#[cfg(test)]
mod tests {
    use super::super::super::bumps::{Paint, Sc, halved};
    use super::super::super::solid::Ctx;
    use super::super::moves;
    use super::*;

    /// What a pose and a day's dress have drawn: how many faces he is, how many his board is, and what's in his hand.
    fn drawn(p: &Pose, dress: Dress) -> (usize, usize, Option<Prop>) {
        let rig = Rig::of(p);
        let (mut him, mut deck) = (Vec::new(), Vec::new());
        rig.body_dressed(&mut him, dress);
        rig.deck_dressed(&mut deck, dress);
        (him.len(), deck.len(), rig.prop.map(|p| p.0))
    }

    #[test]
    fn he_can_be_dressed_for_the_day_and_handed_a_mug_or_a_can() {
        let (stood, plain) = (moves::stand(), Dress::default());
        let bare = drawn(&stood, plain);
        assert_eq!(bare.2, None, "nothing in his hand unless a pose says so");
        // Undressed, the old way of asking is the new one.
        let rig = Rig::of(&stood);
        let (mut him, mut deck) = (Vec::new(), Vec::new());
        rig.body(&mut him);
        rig.deck(&mut deck);
        assert_eq!((him.len(), deck.len()), (bare.0, bare.1));
        // The hat's on him and the pumpkin's his board: each changes only its own.
        let hat = drawn(&stood, Dress { santa_hat: true, ..plain });
        assert!(hat.0 > bare.0 && hat.1 == bare.1);
        let pumpkin = drawn(&stood, Dress { pumpkin_board: true, ..plain });
        assert!(pumpkin.0 == bare.0 && pumpkin.1 > bare.1, "its face is cut in it");
        // The mug and the can are in his right hand, upright whatever his arm's doing; between the two, nothing.
        for (prop, which) in [(1.0f32, Prop::Mug), (-1.0, Prop::Can)] {
            let p = stood.with(&[(ch::PROP, prop)]).arm(0, 1.3, 0.4, 2.0);
            assert_eq!(drawn(&p, plain).2, Some(which));
            assert!(drawn(&p, plain).0 > bare.0);
            let (at, hand) = (Rig::of(&p).prop.map(|p| p.1).unwrap(), Rig::of(&p).arms[0].2);
            assert!((at.y[1] - 1.0).abs() < 1e-5 && at.t == hand, "upright, in his hand");
        }
        assert_eq!(drawn(&stood.with(&[(ch::PROP, 0.4)]), plain).2, None);
        assert_eq!(drawn(&stood.with(&[(ch::PROP, -0.4)]), plain).2, None);
        // The can's string goes up off the top of any picture.
        let can = Rig::of(&stood.with(&[(ch::PROP, -1.0)]));
        let mut him = Vec::new();
        can.body(&mut him);
        assert!(him.iter().flat_map(|f| f.pts).any(|p| p[1] > 8.0));
    }

    /// For looking at: him in December's hat, with Halloween's board, with the mug at his visor and with the can at his helmet,
    /// side by side, into the folder `PMS_SKATE_OUT` names as `dress.png`.
    #[test]
    #[ignore = "writes a picture somewhere to look at"]
    fn dress_sheet() {
        let Some(out) = std::env::var_os("PMS_SKATE_OUT").map(std::path::PathBuf::from) else { return };
        let pose = |name: &str, t: f32| moves::named(name).map_or(moves::stand(), |c| c.pose(t));
        let views = [(moves::stand(), Dress { santa_hat: true, pumpkin_board: false }), (moves::stand(), Dress { santa_hat: true, pumpkin_board: true }), (pose("brew", 3.0), Dress::default()), (pose("brew", 4.1), Dress::default()), (pose("tin-can", 1.0), Dress::default())];
        let (w, h) = (200usize, 200usize);
        let mut all = vec![0u8; views.len() * w * h * 3];
        for (i, (p, dress)) in views.iter().enumerate() {
            let sc = Sc::new(w, h);
            let cam = sc.cam([0.5, 1.15, -4.6], [0.15, 0.95, 0.0], 30.0);
            let mut fr = sc.frame(Paint::Flat([24, 26, 46]));
            let rig = Rig::of(p);
            let mut mesh = Vec::new();
            rig.body_dressed(&mut mesh, *dress);
            rig.deck_dressed(&mut mesh, *dress);
            fr.draw(&mesh, &cam, 0.55, &Ctx::default());
            let rows = halved(&fr, &sc);
            for y in 0..h {
                for x in 0..w {
                    let at = (y * views.len() * w + i * w + x) * 3;
                    all[at..at + 3].copy_from_slice(&rows.px[y * w + x]);
                }
            }
        }
        let file = std::fs::File::create(out.join("dress.png")).unwrap();
        let mut e = png::Encoder::new(file, (views.len() * w) as u32, h as u32);
        e.set_color(png::ColorType::Rgb);
        e.write_header().unwrap().write_image_data(&all).unwrap();
    }
}
