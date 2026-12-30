//! The mice's arm poses, by name, for whoever moves a mouse: the musical's timeline, and pH1's dancers (ph1/moves.rs). Each is where a hand
//! goes on a mouse standing at rest, the way its elbow bends, and what its hand does; the right arm has them mirrored.

use super::{Grip, Squeak};
use pms_draw::solid::{V3, lerp, sub};

/// A mouse's arm pose: where its left hand goes on a standing mouse, the way its elbow bends, its grip (the right arm's the same
/// mirrored).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Paw {
    pub h: V3,
    pub p: V3,
    pub g: Grip,
}

pub(crate) const fn paw(h: V3, p: V3, g: Grip) -> Paw {
    Paw { h, p, g }
}

impl Paw {
    /// `k` of the way from it to `to`: the hand's grip the nearer one's.
    pub fn toward(self, to: Paw, k: f32) -> Paw {
        Paw { h: lerp(self.h, to.h, k), p: lerp(self.p, to.p, k), g: if k < 0.5 { self.g } else { to.g } }
    }

    /// The same, moved.
    pub const fn up(self, by: V3) -> Paw {
        Paw { h: [self.h[0] + by[0], self.h[1] + by[1], self.h[2] + by[2]], ..self }
    }
}

/// The left shoulder of a standing mouse.
pub(crate) const SHOULDER: V3 = [0.22, 0.60, 0.0];

/// `arms` (left, right) as a mouse's: each hand from its shoulder, and its pole.
pub(crate) fn arms_of(q: &mut Squeak, arms: [Paw; 2]) {
    let [l, r] = arms;
    q.arms = [(sub(l.h, SHOULDER), l.p), ([-(r.h[0] - SHOULDER[0]), r.h[1] - SHOULDER[1], r.h[2]], [-r.p[0], r.p[1], r.p[2]])];
    let flip = |g: Grip| match g {
        Grip::Palm(w) => Grip::Palm([-w[0], w[1], w[2]]),
        g => g,
    };
    q.grips = [l.g, flip(r.g)];
}

pub(crate) const OPEN: Grip = Grip::Open;
pub(crate) const FIST: Grip = Grip::Fist;
pub(crate) const POINT: Grip = Grip::Point;
pub(crate) const FLAT: Grip = Grip::Palm([0.0, -1.0, 0.0]);
pub(crate) const STOP: Grip = Grip::Palm([0.0, 0.0, -1.0]);
pub(crate) const DOWNISH: V3 = [0.6, -1.0, 0.0];

// The mice's arm poses, as the left arm has them; right-only poses mirrored into it.
pub(crate) const REST: Paw = paw([0.27, 0.28, -0.03], [1.0, 0.0, 0.6], OPEN);
pub(crate) const HIPS: Paw = paw([0.30, 0.38, 0.0], [1.0, 0.2, 0.3], FIST);
pub(crate) const UP: Paw = paw([0.36, 0.93, -0.06], [1.0, 0.0, 0.0], FIST);
pub(crate) const UP_OPEN: Paw = paw([0.36, 0.93, -0.06], [1.0, 0.0, 0.0], OPEN);
pub(crate) const BROW: Paw = paw([0.10, 0.94, -0.10], [1.0, 0.4, 0.0], OPEN);
pub(crate) const FIST_MID: Paw = paw([0.30, 0.68, -0.14], [0.7, -1.0, 0.2], FIST);
pub(crate) const MIC: Paw = paw([0.03, 0.64, -0.28], DOWNISH, FIST);
pub(crate) const MIC_LOW: Paw = paw([0.03, 0.52, -0.30], DOWNISH, FIST);
pub(crate) const SAFE_IN: Paw = paw([-0.03, 0.60, -0.28], DOWNISH, FLAT);
pub(crate) const SAFE_OUT: Paw = paw([0.58, 0.62, -0.10], [0.0, -1.0, 0.4], FLAT);
pub(crate) const POINT_AT: Paw = paw([0.24, 0.66, -0.37], DOWNISH, POINT);
pub(crate) const PICK_UP: [Paw; 2] = [paw([0.0, 0.66, -0.20], DOWNISH, FIST), paw([0.30, 0.92, 0.04], [1.0, 0.3, 0.0], FIST)];
pub(crate) const PICK_DOWN: [Paw; 2] = [paw([0.04, 0.54, -0.28], DOWNISH, FIST), paw([0.06, 0.48, -0.30], DOWNISH, FIST)];
pub(crate) const HEADPHONE: Paw = paw([0.24, 0.80, 0.0], [1.0, -0.6, -0.2], OPEN);
pub(crate) const CALL: Paw = paw([0.24, 0.80, 0.0], [1.0, -0.6, -0.2], Grip::Call);
pub(crate) const CLAP: Paw = paw([0.03, 0.66, -0.30], [0.7, -1.0, 0.0], Grip::Palm([-1.0, 0.0, 0.0]));
pub(crate) const JAZZ: Paw = paw([0.40, 0.80, -0.15], [0.5, -1.0, 0.3], STOP);
pub(crate) const LINK: Paw = paw([0.48, 0.64, 0.0], [0.0, -1.0, 0.3], OPEN);
pub(crate) const PLATE: Paw = paw([0.10, 0.56, -0.32], DOWNISH, OPEN);
pub(crate) const HOLDUP: Paw = paw([0.12, 0.92, -0.18], [1.0, 0.0, 0.0], OPEN);
pub(crate) const BRUSH: Paw = paw([-0.14, 0.66, -0.10], [0.5, -1.0, -0.3], OPEN);
pub(crate) const FLICK: Paw = paw([0.48, 0.56, -0.22], [0.0, -1.0, 0.3], OPEN);
pub(crate) const PHONE: Paw = paw([0.16, 0.84, -0.26], DOWNISH, FIST);
pub(crate) const CATCH: Paw = paw([0.20, 0.86, -0.28], DOWNISH, STOP);
pub(crate) const CLASP: Paw = paw([0.03, 0.44, -0.28], [0.6, -1.0, 0.2], OPEN);
pub(crate) const CROSS: Paw = paw([-0.04, 0.54, -0.26], DOWNISH, OPEN);
pub(crate) const NECK: Paw = paw([0.20, 0.93, -0.19], [1.0, -0.4, 0.2], FIST);
pub(crate) const PLUCK_A: Paw = paw([0.31, 0.46, -0.30], DOWNISH, POINT);
pub(crate) const PLUCK_B: Paw = paw([0.20, 0.43, -0.28], DOWNISH, POINT);
pub(crate) const BATON: [Paw; 4] = [
    paw([0.31, 0.54, -0.28], DOWNISH, FIST),
    paw([0.10, 0.62, -0.26], DOWNISH, FIST),
    paw([0.48, 0.62, -0.24], DOWNISH, FIST),
    paw([0.29, 0.84, -0.20], DOWNISH, FIST),
];

pub(crate) const fn both(p: Paw) -> [Paw; 2] {
    [p, p]
}
