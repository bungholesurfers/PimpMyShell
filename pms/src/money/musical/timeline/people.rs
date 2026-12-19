//! The people: Jetsung, his four singers and the two preachers, posed from the people's arm poses (each arm's elbow and hand from
//! its shoulder, in the torso's frame, as the left arm has them: the right's mirrored), their bodies' and heads' keys, the grooves
//! they move to between keys, and where they stand or walk; built (interview.rs's `person`) and put where they are, his jacket
//! told what to reflect.

use super::super::Set;
use super::{Ease, Mix, Voice, bb, beats, dice, groove, mouth, smooth, span, track};
use pms_draw::solid::{Mesh, V3, add, lerp};
use crate::money::interview::{self as iv, Body, DARIUS, ENTOURAGE, Held, JETSUNG, Mover, SAMUEL, Who};
use crate::money::musical::Grip;
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use Ease::{Glide, Hit, Over, Snap, Steady};

/// An arm's pose: its elbow and hand from its shoulder (as the left arm has them), and what the hand does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Arm {
    e: V3,
    h: V3,
    g: Grip,
}

const fn arm(e: V3, h: V3, g: Grip) -> Arm {
    Arm { e, h, g }
}

impl Mix for Arm {
    fn mix(self, to: Arm, k: f32) -> Arm {
        Arm { e: lerp(self.e, to.e, k), h: lerp(self.h, to.h, k), g: if k < 0.5 { self.g } else { to.g } }
    }
}

impl Mix for [Arm; 2] {
    fn mix(self, to: [Arm; 2], k: f32) -> [Arm; 2] {
        [self[0].mix(to[0], k), self[1].mix(to[1], k)]
    }
}

impl Arm {
    /// The same pose for the right arm, its x the other way.
    fn mirrored(self) -> (V3, V3, Grip) {
        let m = |p: V3| [-p[0], p[1], p[2]];
        let g = match self.g {
            Grip::Palm(w) => Grip::Palm(m(w)),
            g => g,
        };
        (m(self.e), m(self.h), g)
    }

    fn moved(self, by: V3) -> Arm {
        Arm { h: add(self.h, by), e: add(self.e, [by[0] * 0.5, by[1] * 0.5, by[2] * 0.5]), ..self }
    }
}

const OPEN: Grip = Grip::Open;
const FIST: Grip = Grip::Fist;
const POINT: Grip = Grip::Point;
const FRONT: Grip = Grip::Palm([0.0, 0.0, -1.0]);
const SIDE: Grip = Grip::Palm([1.0, 0.0, 0.0]);
const UPWARD: Grip = Grip::Palm([0.0, 1.0, 0.0]);
const DOWNWARD: Grip = Grip::Palm([0.0, -1.0, 0.0]);
const INWARD: Grip = Grip::Palm([-1.0, 0.0, 0.0]);

// The people's arm poses, as the left arm has them.
const DOWN: Arm = arm([0.08, -0.27, 0.05], [0.08, -0.52, -0.06], OPEN);
const HIP: Arm = arm([0.15, -0.24, 0.06], [-0.05, -0.40, -0.02], FIST);
const MIC: Arm = arm([-0.03, -0.21, -0.19], [-0.19, 0.0, -0.25], FIST);
const TAP: Arm = arm([0.02, -0.15, -0.2], [-0.25, 0.04, -0.25], POINT);
const OPENED: Arm = arm([0.19, -0.19, -0.10], [0.30, -0.08, -0.32], OPEN);
const OPEN_LOW: Arm = arm([0.19, -0.22, -0.10], [0.30, -0.2, -0.3], OPEN);
const UP: Arm = arm([0.06, 0.28, -0.03], [0.05, 0.55, -0.06], POINT);
const DISCO_UP: Arm = arm([0.23, 0.17, -0.04], [0.36, 0.40, -0.10], POINT);
const POINT_FWD: Arm = arm([0.0, -0.05, -0.29], [-0.06, 0.02, -0.54], POINT);
const POINT_SIDE: Arm = arm([0.29, -0.03, -0.03], [0.54, 0.05, -0.08], POINT);
const POINT_CROWD: Arm = arm([0.02, -0.13, -0.26], [-0.04, -0.14, -0.52], POINT);
const POINT_WIDE: Arm = arm([0.2, -0.15, -0.2], [0.3, -0.25, -0.4], POINT);
const ACROSS: Arm = arm([-0.22, -0.07, -0.17], [-0.45, 0.0, -0.30], OPEN);
const WIDE: Arm = arm([0.27, -0.05, -0.09], [0.48, 0.08, -0.20], OPEN);
const PALM_FRONT: Arm = arm([0.05, -0.16, -0.24], [-0.08, -0.04, -0.44], FRONT);
const PALM_FRONT_OUT: Arm = arm([0.08, -0.16, -0.24], [0.07, -0.04, -0.44], FRONT);
const PALM_FRONT_IN: Arm = arm([0.0, -0.16, -0.24], [-0.23, -0.02, -0.4], FRONT);
const PALM_SIDE: Arm = arm([0.25, -0.15, 0.03], [0.42, 0.0, -0.12], SIDE);
const PALM_UP: Arm = arm([0.16, 0.24, -0.04], [-0.04, 0.42, -0.08], UPWARD);
const PALM_UP_LOW: Arm = arm([0.18, 0.18, -0.04], [-0.04, 0.36, -0.08], UPWARD);
const HEART: Arm = arm([0.03, -0.29, -0.02], [-0.14, -0.12, -0.15], OPEN);
const CHEST_FIST: Arm = arm([0.03, -0.29, -0.02], [-0.12, -0.1, -0.17], FIST);
const HANDHEART: Arm = arm([0.0, -0.24, -0.17], [-0.19, -0.10, -0.30], OPEN);
const HANDHEART_OUT: Arm = arm([0.0, -0.22, -0.2], [-0.19, -0.08, -0.38], OPEN);
const BROW: Arm = arm([0.06, 0.26, -0.10], [-0.20, 0.29, -0.15], OPEN);
const EAR: Arm = arm([0.17, 0.20, -0.13], [-0.07, 0.22, -0.01], OPEN);
const EAR_FIST: Arm = arm([0.17, 0.20, -0.13], [-0.07, 0.22, -0.01], FIST);
const TEMPLE: Arm = arm([0.17, 0.19, -0.14], [-0.08, 0.26, -0.06], POINT);
const SHADES_IN: Arm = arm([0.07, 0.21, -0.19], [-0.13, 0.25, -0.15], POINT);
const SHADES_OUT: Arm = arm([0.07, 0.21, -0.19], [-0.25, 0.25, -0.13], POINT);
const WAG: Arm = arm([0.02, -0.08, -0.28], [-0.12, 0.15, -0.30], POINT);
const BYE: Arm = arm([0.23, -0.09, -0.14], [0.18, 0.15, -0.25], OPEN);
const THUMB_BACK: Arm = arm([0.28, -0.05, -0.05], [0.08, 0.10, 0.05], FIST);
const COLLAR: Arm = arm([-0.05, -0.19, -0.21], [-0.14, 0.05, -0.14], FIST);
const BRUSH: Arm = arm([-0.05, -0.12, -0.22], [-0.40, 0.02, -0.08], OPEN);
const TUG: Arm = arm([0.06, -0.28, 0.02], [-0.07, -0.45, -0.14], FIST);
const FIST_UP: Arm = arm([0.09, 0.27, -0.04], [0.06, 0.54, -0.08], FIST);
const FIST_MID: Arm = arm([0.24, -0.13, -0.10], [0.10, 0.10, -0.14], FIST);
const PUMP_LOW: Arm = arm([0.2, 0.05, -0.06], [0.06, 0.29, -0.08], FIST);
const HANDS_UP: Arm = arm([0.16, 0.24, -0.02], [0.22, 0.50, -0.06], OPEN);
const ROOF: Arm = arm([0.0, 0.28, -0.08], [-0.18, 0.48, -0.12], INWARD);
const WAVE_L: Arm = arm([0.17, 0.23, -0.02], [0.20, 0.50, -0.05], OPEN);
const WAVE_R: Arm = arm([0.03, 0.29, -0.03], [-0.08, 0.53, -0.05], OPEN);
const DECK: Arm = arm([0.04, -0.24, -0.16], [-0.02, -0.34, -0.40], OPEN);
const KNOB: Arm = arm([0.02, -0.26, -0.13], [-0.12, -0.30, -0.36], POINT);
const CROSS: Arm = arm([-0.12, -0.24, -0.11], [-0.36, -0.26, -0.24], OPEN);
const POUND_WIND: Arm = arm([0.23, 0.17, 0.04], [0.04, 0.36, 0.06], FIST);
const POUND: Arm = arm([0.03, -0.15, -0.25], [-0.07, -0.30, -0.45], FIST);
const HEAVEN: Arm = arm([0.21, 0.20, -0.04], [0.38, 0.40, -0.09], OPEN);
const STEEPLE: Arm = arm([-0.06, -0.15, -0.24], [-0.20, 0.08, -0.25], OPEN);
const PLATE: Arm = arm([0.02, -0.20, -0.21], [-0.12, -0.16, -0.44], OPEN);
const POLE: Arm = arm([0.02, -0.20, -0.21], [-0.12, -0.16, -0.44], FIST);
const HANDDOWN: Arm = arm([-0.01, -0.25, -0.15], [-0.10, -0.42, -0.34], OPEN);
const LIFT: Arm = arm([-0.02, 0.28, -0.09], [-0.11, 0.52, -0.16], OPEN);
const ARM_ROUND: Arm = arm([0.27, -0.08, 0.06], [0.52, 0.02, 0.06], OPEN);
const SHOULDER_HAND: Arm = arm([0.1, -0.12, -0.25], [0.05, -0.02, -0.5], OPEN);
const SAFE_IN: Arm = arm([-0.10, -0.20, -0.18], [-0.32, -0.15, -0.34], DOWNWARD);
const SAFE_OUT: Arm = arm([0.28, -0.06, -0.05], [0.54, -0.06, -0.12], DOWNWARD);
const CRADLE: Arm = arm([-0.10, -0.26, -0.06], [-0.32, -0.26, -0.22], OPEN);
const SHRUG: Arm = arm([0.13, -0.25, -0.05], [0.22, -0.20, -0.30], OPEN);
const PRESENT: Arm = arm([0.12, -0.26, -0.01], [0.26, -0.30, -0.24], OPEN);
const JAZZ: Arm = arm([0.28, -0.01, -0.09], [0.22, 0.24, -0.18], FRONT);
const SNAP: Arm = arm([0.12, -0.26, 0.05], [0.10, -0.30, -0.22], FIST);
const PULL: Arm = arm([-0.05, -0.26, -0.11], [-0.24, -0.38, -0.26], FIST);
const ON_HEAD: Arm = arm([0.2, 0.15, 0.0], [-0.05, 0.3, -0.02], DOWNWARD);
const RACK_HI: Arm = arm([0.05, -0.12, -0.26], [-0.06, 0.04, -0.54], FRONT);
const RACK_LO: Arm = arm([0.05, -0.2, -0.24], [-0.06, -0.1, -0.54], FRONT);
// The corners of a box drawn in the air, and the same box smaller (toward the middle of the chest).
const BOX_TC: Arm = arm([-0.06, 0.02, -0.28], [-0.20, 0.22, -0.40], POINT);
const BOX_TR: Arm = arm([0.13, -0.01, -0.26], [0.08, 0.22, -0.40], POINT);
const BOX_BR: Arm = arm([0.07, -0.25, -0.13], [0.08, -0.35, -0.38], POINT);
const BOX_TC_65: Arm = arm([-0.06, 0.0, -0.26], [-0.207, 0.12, -0.365], POINT);
const BOX_BR_65: Arm = arm([0.07, -0.22, -0.14], [-0.025, -0.252, -0.352], POINT);
const BOX_TC_40: Arm = arm([-0.06, -0.02, -0.24], [-0.212, 0.046, -0.34], POINT);
const BOX_BR_40: Arm = arm([0.06, -0.2, -0.15], [-0.10, -0.182, -0.332], POINT);
const BOX_TC_60: Arm = arm([-0.06, 0.0, -0.26], [-0.208, 0.104, -0.36], POINT);
const BOX_TR_60: Arm = arm([0.1, -0.02, -0.26], [-0.04, 0.104, -0.36], POINT);
const BOX_BR_60: Arm = arm([0.07, -0.22, -0.14], [-0.04, -0.238, -0.348], POINT);

type Arms = [Arm; 2];

/// Both arms the same.
const fn both(a: Arm) -> Arms {
    [a, a]
}

// --- Jetsung ----------------------------------------------------------------------------------------------------------------

/// His arms (right, then left), bar by bar.
const J_ARMS: &[(f32, Arms, Ease)] = &[
    (0.0, both(DOWN), Snap),
    (bb(2, 1.0), [MIC, TAP], Hit),
    (bb(3, 1.0), [MIC, OPENED], Hit),
    (bb(3, 2.0), [MIC, ACROSS], Glide),
    (bb(3, 3.0), [MIC, POINT_FWD], Hit),
    (bb(4, 1.0), [DOWN, PUMP_LOW], Hit),
    (bb(4, 1.5), [DOWN, FIST_MID], Hit),
    (bb(4, 2.0), [DOWN, PUMP_LOW], Hit),
    (bb(4, 2.5), [DOWN, FIST_MID], Hit),
    (bb(4, 3.0), [DOWN, PUMP_LOW], Hit),
    (bb(4, 3.5), [DOWN, FIST_MID], Hit),
    (bb(4, 4.0), [MIC, FIST_MID], Hit),
    (bb(5, 1.0), [MIC, OPENED], Hit),
    (bb(5, 4.0), [MIC, POINT_FWD], Hit),
    (bb(6, 1.0), [MIC, HEART], Hit),
    (bb(6, 3.0), [MIC, POINT_FWD], Hit),
    (bb(6, 4.5), [MIC, DISCO_UP], Glide),
    (bb(7, 1.0), [MIC, UP], Hit),
    (bb(8, 1.0), [MIC, DISCO_UP], Glide),
    (bb(8, 2.0), [MIC, UP], Hit),
    (bb(8, 4.0), [MIC, THUMB_BACK], Hit),
    (bb(9, 1.0), [MIC, OPEN_LOW], Hit),
    (bb(9, 4.0), [MIC, DISCO_UP], Hit),
    (bb(10, 1.0), [MIC, HIP], Hit),
    (bb(11, 1.0), [MIC, PALM_FRONT_OUT], Hit),
    (bb(11, 2.8), [MIC, PALM_FRONT_IN], Glide),
    (bb(11, 4.0), both(JAZZ), Hit),
    (bb(12, 1.0), [MIC, DOWN], Over(1.0)),
    (bb(12, 3.0), [MIC, SHADES_OUT], Hit),
    (bb(12, 4.0), [MIC, SHADES_IN], Glide),
    (bb(13, 1.0), both(DOWN), Over(1.0)),
    (bb(14, 1.0), both(BOX_TC), Hit),
    (bb(14, 1.5), both(BOX_BR), Hit),
    (bb(14, 2.0), both(BOX_TC_65), Hit),
    (bb(14, 2.5), both(BOX_BR_65), Hit),
    (bb(14, 3.0), both(BOX_TC_40), Hit),
    (bb(14, 3.5), both(BOX_BR_40), Hit),
    (bb(14, 4.0), both(SHRUG), Hit),
    (bb(15, 1.0), [MIC, DOWN], Over(1.0)),
    (bb(15, 2.0), both(CHEST_FIST), Hit),
    (bb(15, 4.0), [MIC, COLLAR], Hit),
    (bb(16, 3.0), both(WIDE), Hit),
    (bb(16, 4.0), [MIC, DOWN], Over(0.5)),
    (bb(17, 1.0), both(PALM_FRONT), Hit),
    (bb(17, 2.0), [PALM_SIDE, PALM_FRONT], Hit),
    (bb(17, 2.5), both(PALM_SIDE), Hit),
    (bb(17, 3.0), both(PALM_UP), Hit),
    (bb(17, 4.0), both(PALM_UP_LOW), Hit),
    (bb(18, 1.0), [POINT_SIDE, HIP], Hit),
    (bb(19, 1.0), [MIC, HIP], Hit),
    (bb(19, 3.0), [MIC, HEART], Over(0.5)),
    (bb(19, 4.0), both(WIDE), Hit),
    (bb(20, 1.0), [MIC, POINT_FWD], Hit),
    (bb(20, 3.0), [MIC, POINT_SIDE], Hit),
    (bb(21, 1.0), [MIC, UP], Hit),
    (bb(21, 2.0), [MIC, HEART], Hit),
    (bb(21, 3.0), [MIC, WAG], Hit),
    (bb(22, 1.0), [MIC, DOWN], Over(1.0)),
    (bb(22, 3.0), both(WIDE), Over(0.5)),
    (bb(23, 1.0), both(PALM_FRONT), Hit),
    (bb(23, 2.0), [PALM_SIDE, PALM_FRONT], Hit),
    (bb(23, 2.5), both(PALM_SIDE), Hit),
    (bb(23, 3.0), both(PALM_UP), Hit),
    (bb(23, 4.0), both(PALM_UP_LOW), Hit),
    (bb(24, 1.0), [MIC, DOWN], Over(1.0)),
    (bb(24, 3.0), [MIC, UP], Hit),
    (bb(24, 4.0), [MIC, DOWN], Over(0.5)),
    (bb(25, 1.0), [MIC, EAR_FIST], Snap),
    (bb(25, 3.5), [MIC, POUND_WIND], Hit),
    (bb(25, 4.0), [MIC, PRESENT], Hit),
    (bb(26, 1.0), [MIC, DOWN], Over(1.0)),
    (bb(26, 4.0), [MIC, WAG], Hit),
    (bb(27, 1.0), [MIC, HIP], Snap),
    (bb(29, 4.0), [MIC, COLLAR], Hit),
    (bb(30, 1.0), [MIC, HIP], Over(1.0)),
    (bb(30, 3.0), [MIC, BRUSH], Hit),
    (bb(30, 3.5), [MIC, OPENED], Hit),
    (bb(30, 4.0), [MIC, BRUSH], Hit),
    (bb(30, 4.5), [MIC, OPENED], Hit),
    (bb(31, 1.0), [MIC, HEART], Hit),
    (bb(31, 3.0), [MIC, POINT_FWD], Hit),
    (bb(31, 4.0), [MIC, OPENED], Hit),
    (bb(32, 1.0), [MIC, WAG], Hit),
    (bb(32, 2.0), [MIC, BYE], Hit),
    (bb(33, 1.0), [MIC, DOWN], Snap),
    (bb(34, 1.0), [MIC, WAG], Hit),
    (bb(34, 4.0), [MIC, POINT_SIDE], Hit),
    (bb(35, 1.0), [MIC, DOWN], Over(1.0)),
    (bb(35, 4.0), [MIC, ACROSS], Hit),
    (bb(36, 2.0), [MIC, OPENED], Over(1.0)),
    (bb(36, 4.0), [MIC, UP], Hit),
    (bb(37, 1.0), both(UP), Snap),
    (bb(37, 4.0), both(ROOF), Hit),
    (bb(38, 1.0), [POINT_SIDE, UP], Hit),
    (bb(38, 4.0), [MIC, DOWN], Over(1.0)),
    (bb(39, 1.0), both(PALM_FRONT), Hit),
    (bb(39, 4.0), [MIC, DOWN], Over(1.0)),
    (bb(41, 1.0), [MIC, EAR_FIST], Hit),
    (bb(41, 2.5), [MIC, POUND_WIND], Hit),
    (bb(41, 3.0), [MIC, PRESENT], Hit),
    (bb(41, 4.0), both(SHRUG), Hit),
    (bb(42, 2.0), both(CHEST_FIST), Hit),
    (bb(42, 4.0), both(ROOF), Hit),
    (bb(43, 1.0), [MIC, DOWN], Over(1.0)),
    (bb(44, 3.0), [MIC, UP], Hit),
    (bb(45, 1.0), both(PALM_FRONT), Hit),
    (bb(45, 2.0), [PALM_SIDE, PALM_FRONT], Hit),
    (bb(45, 2.5), both(PALM_SIDE), Hit),
    (bb(45, 3.0), both(PALM_UP), Hit),
    (bb(47, 1.0), both(SAFE_OUT), Hit),
    (bb(47, 2.0), both(SAFE_IN), Hit),
    (bb(47, 3.0), both(SAFE_OUT), Hit),
    (bb(47, 4.0), both(SAFE_IN), Hit),
    (bb(48, 1.0), [MIC, DOWN], Snap),
    (bb(48, 1.9), [MIC, POINT_SIDE], Glide),
    (bb(48, 2.0), [PULL, POINT_SIDE], Hit),
    (bb(48, 3.0), both(DOWN), Hit),
    (bb(48, 3.5), both(TUG), Hit),
    (bb(49, 1.0), [POINT_SIDE, DOWN], Hit),
    (bb(50, 1.0), [MIC, DOWN], Hit),
    (bb(50, 3.0), [POUND_WIND, DOWN], Hit),
    (bb(51, 1.0), [FIST_UP, DOWN], Hit),
    (bb(51, 1.5), [FIST_MID, DOWN], Hit),
    (bb(51, 2.0), [FIST_UP, DOWN], Hit),
    (bb(51, 2.5), [FIST_MID, DOWN], Hit),
    (bb(51, 3.0), [FIST_UP, DOWN], Hit),
    (bb(51, 3.5), [FIST_MID, DOWN], Hit),
    (bb(51, 4.0), [PRESENT, DOWN], Hit),
    (bb(52, 1.0), both(DOWN), Over(0.5)),
    (bb(52, 4.0), both(COLLAR), Over(0.5)),
    (bb(53, 1.0), [EAR, BOX_TC], Over(1.0)),
    (bb(53, 1.75), [EAR, BOX_BR], Glide),
    (bb(53, 2.0), [EAR, THUMB_BACK], Hit),
    (bb(53, 3.0), [EAR, OPENED], Hit),
    (bb(53, 3.25), [EAR, DECK], Hit),
    (bb(53, 3.5), [EAR, OPENED], Hit),
    (bb(53, 3.75), [EAR, DECK], Hit),
    (bb(53, 4.0), [EAR, OPENED], Hit),
    (bb(53, 4.25), [EAR, DECK], Hit),
    (bb(53, 4.5), [EAR, OPENED], Hit),
    (bb(54, 1.0), both(HANDHEART), Hit),
    (bb(54, 2.0), both(HANDHEART_OUT), Hit),
    (bb(54, 3.0), [POINT_CROWD, DECK], Hit),
    (bb(54, 3.75), [POINT_FWD, DECK], Hit),
    (bb(54, 4.0), both(KNOB), Hit),
    (bb(55, 1.0), [FIST_UP, EAR], Hit),
    (bb(55, 1.5), [FIST_MID, EAR], Hit),
    (bb(55, 2.0), [FIST_UP, EAR], Hit),
    (bb(55, 2.5), [FIST_MID, EAR], Hit),
    (bb(55, 3.0), [FIST_UP, EAR], Hit),
    (bb(55, 3.5), [FIST_MID, EAR], Hit),
    (bb(55, 4.0), [FIST_UP, EAR], Hit),
    (bb(56, 1.0), both(KNOB), Hit),
    (bb(57, 1.0), [EAR, DECK], Over(1.0)),
    (bb(57, 2.0), [EAR, TEMPLE], Hit),
    (bb(57, 3.0), [CHEST_FIST, DECK], Hit),
    (bb(57, 4.0), [POINT_CROWD, DECK], Hit),
    (bb(58, 1.0), [DECK, EAR], Hit),
    (bb(58, 4.0), both(HEAVEN), Hit),
    (bb(59, 1.0), [EAR, DECK], Over(1.0)),
    (bb(60, 2.0), [DECK, DECK], Hit),
    (bb(60, 4.0), [EAR, DECK], Over(1.0)),
    (bb(67, 4.0), [DECK, DECK], Hit),
    (bb(68, 2.0), [EAR, DECK], Over(1.0)),
    (bb(71, 1.0), both(PALM_FRONT), Hit),
    (bb(71, 1.5), both(PALM_SIDE), Hit),
    (bb(71, 2.0), both(PALM_UP), Hit),
    (bb(71, 4.0), both(PALM_UP_LOW), Glide),
    (bb(72, 1.0), both(DECK), Over(1.0)),
    (bb(72, 3.0), both(RACK_HI), Hit),
    (bb(72, 4.0), both(RACK_LO), Hit),
    (bb(73, 1.0), both(POINT_WIDE), Hit),
    (bb(73, 3.0), both(DOWN), Over(1.0)),
    (bb(73, 4.0), both(HANDDOWN), Over(1.0)),
    (bb(74, 1.0), [HEART, CRADLE], Over(1.0)),
    (bb(75, 1.0), [SAFE_IN, CRADLE], Hit),
    (bb(75, 3.0), [SAFE_OUT, CRADLE], Hit),
    (bb(75, 4.0), [HEART, CRADLE], Over(1.0)),
];

/// His body: the pelvis up or down (m), lean (+ back), twist (+ toward -x), roll, shrug.
const J_BODY: &[(f32, [f32; 5], Ease)] = &[
    (0.0, [0.0; 5], Snap),
    (bb(2, 4.0), [0.0, -0.1, 0.0, 0.0, 0.0], Over(0.5)),
    (bb(3, 1.0), [0.0; 5], Over(0.5)),
    (bb(10, 1.0), [0.03, 0.0, 0.0, 0.0, 0.0], Hit),
    (bb(10, 2.0), [0.0; 5], Over(0.5)),
    (bb(10, 3.0), [0.03, 0.0, 0.0, 0.0, 0.0], Hit),
    (bb(10, 4.0), [0.0; 5], Over(0.5)),
    (bb(11, 4.0), [0.0, 0.0, -0.3, 0.0, 0.0], Hit),
    (bb(12, 1.0), [0.0; 5], Over(1.0)),
    (bb(14, 4.0), [0.0, 0.0, 0.0, 0.0, 0.04], Hit),
    (bb(15, 1.0), [0.0; 5], Over(1.0)),
    (bb(15, 4.0), [0.0, 0.0, 0.0, 0.0, 0.04], Hit),
    (bb(16, 1.0), [0.0; 5], Over(1.0)),
    (bb(17, 3.0), [-0.06, 0.0, 0.0, 0.0, 0.0], Hit),
    (bb(17, 4.0), [-0.12, 0.0, 0.0, 0.0, 0.0], Hit),
    (bb(18, 1.0), [0.0, 0.0, 0.3, 0.0, 0.0], Hit),
    (bb(18, 4.0), [0.0; 5], Hit),
    (bb(23, 3.0), [-0.06, 0.0, 0.0, 0.0, 0.0], Hit),
    (bb(23, 4.0), [-0.12, 0.0, 0.0, 0.0, 0.0], Hit),
    (bb(24, 1.0), [0.0; 5], Over(1.0)),
    (bb(29, 4.0), [0.0, 0.0, 0.0, 0.0, 0.04], Hit),
    (bb(30, 1.0), [0.0; 5], Over(1.0)),
    (bb(33, 1.0), [-0.03, 0.0, 0.0, 0.0, 0.05], Snap),
    (bb(33, 1.6), [0.0; 5], Over(0.3)),
    (bb(35, 2.0), [0.0, 0.0, 0.0, 0.0, 0.03], Snap),
    (bb(35, 2.4), [0.0; 5], Over(0.2)),
    (bb(39, 1.0), [0.0, -0.2, 0.0, 0.0, 0.0], Hit),
    (bb(39, 3.0), [0.0, -0.3, 0.0, 0.0, 0.0], Hit),
    (bb(39, 4.0), [0.0; 5], Hit),
    (bb(41, 4.0), [0.0, 0.0, 0.0, 0.0, 0.04], Hit),
    (bb(42, 1.0), [0.0; 5], Over(1.0)),
    (bb(45, 3.0), [-0.06, 0.0, 0.0, 0.0, 0.0], Hit),
    (bb(46, 4.0), [-0.06, 0.0, -0.15, 0.0, 0.03], Snap),
    (bb(47, 1.0), [0.0; 5], Over(0.5)),
    (bb(50, 1.0), [0.0, 0.05, 0.0, 0.0, 0.0], Hit),
    (bb(50, 2.0), [-0.12, 0.0, 0.0, 0.0, 0.0], Over(1.0)),
    (bb(50, 4.0), [-0.2, 0.0, 0.0, 0.0, 0.0], Hit),
    (bb(51, 1.0), [0.06, 0.0, 0.0, 0.0, 0.0], Hit),
    (bb(51, 2.0), [0.0; 5], Over(0.5)),
    (bb(54, 2.0), [0.0, -0.1, 0.0, 0.0, 0.0], Hit),
    (bb(54, 3.0), [0.0, 0.0, 0.3, 0.0, 0.0], Hit),
    (bb(54, 3.4), [0.0; 5], Hit),
    (bb(54, 3.75), [0.0, 0.0, -0.3, 0.0, 0.0], Hit),
    (bb(54, 4.0), [0.0, -0.25, 0.0, 0.0, 0.0], Hit),
    (bb(55, 1.0), [0.0; 5], Hit),
    (bb(55, 4.0), [0.06, 0.0, 0.0, 0.0, 0.0], Hit),
    (bb(56, 1.0), [0.0, -0.25, 0.0, 0.0, 0.0], Hit),
    (bb(57, 1.0), [0.0; 5], Over(1.0)),
    (bb(58, 1.0), [0.0, -0.15, 0.0, 0.0, 0.0], Hit),
    (bb(58, 4.0), [0.0; 5], Hit),
    (bb(59, 1.0), [0.0, -0.1, 0.0, 0.0, 0.0], Over(1.0)),
    (bb(71, 1.0), [0.0; 5], Over(0.5)),
    (bb(71, 2.0), [0.0; 5], Hit),
    (bb(71, 4.0), [-0.12, 0.0, 0.0, 0.0, 0.0], Glide),
    (bb(72, 1.0), [0.0, -0.1, 0.0, 0.0, 0.0], Over(1.0)),
    (bb(73, 3.0), [0.0; 5], Over(1.0)),
    (bb(73, 4.0), [-0.22, -0.5, 0.0, 0.0, 0.0], Over(1.0)),
    (bb(74, 1.0), [0.0; 5], Over(1.0)),
];

/// His head: nod (+ chin up), turn (+ toward -x), tilt.
const J_HEAD: &[(f32, [f32; 3], Ease)] = &[
    (0.0, [0.0; 3], Snap),
    (bb(7, 1.0), [0.45, 0.0, 0.0], Hit),
    (bb(8, 1.0), [0.2, 0.0, 0.0], Glide),
    (bb(8, 2.0), [0.4, 0.0, 0.0], Hit),
    (bb(8, 4.0), [0.0; 3], Hit),
    (bb(10, 1.0), [0.0, -0.5, 0.0], Hit),
    (bb(11, 1.0), [0.0; 3], Over(1.0)),
    (bb(11, 3.0), [0.0, -0.6, 0.0], Hit),
    (bb(12, 1.0), [0.4, 0.9, 0.0], Over(1.0)),
    (bb(12, 3.0), [0.0; 3], Over(0.5)),
    (bb(13, 1.0), [-0.2, 0.0, 0.0], Over(1.0)),
    (bb(14, 1.0), [0.0; 3], Over(1.0)),
    (bb(15, 4.0), [0.15, 0.3, 0.0], Hit),
    (bb(16, 1.0), [0.0; 3], Over(1.0)),
    (bb(17, 2.0), [0.0, 0.4, 0.0], Hit),
    (bb(17, 2.5), [0.0, -0.4, 0.0], Hit),
    (bb(17, 3.0), [0.3, 0.0, 0.0], Hit),
    (bb(17, 4.0), [0.0; 3], Hit),
    (bb(18, 1.0), [0.0, 0.6, 0.0], Hit),
    (bb(18, 4.0), [0.0; 3], Snap),
    (bb(23, 2.0), [0.0, 0.4, 0.0], Hit),
    (bb(23, 2.5), [0.0, -0.4, 0.0], Hit),
    (bb(23, 3.0), [0.3, 0.0, 0.0], Hit),
    (bb(23, 4.0), [0.0; 3], Hit),
    (bb(24, 4.0), [0.6, -0.3, 0.0], Over(0.5)),
    (bb(25, 1.0), [0.0; 3], Snap),
    (bb(26, 1.0), [-0.3, 0.5, 0.0], Glide),
    (bb(26, 4.0), [0.0; 3], Hit),
    (bb(27, 1.0), [0.0, 0.6, 0.0], Hit),
    (bb(27, 2.0), [0.0; 3], Hit),
    (bb(27, 3.0), [0.0, -0.6, 0.0], Hit),
    (bb(27, 4.0), [0.0; 3], Hit),
    (bb(28, 1.0), [0.0, 0.6, 0.0], Hit),
    (bb(28, 2.0), [0.0; 3], Hit),
    (bb(28, 3.0), [0.0, -0.6, 0.0], Hit),
    (bb(28, 4.0), [0.0; 3], Hit),
    (bb(30, 1.0), [0.0, 0.5, 0.0], Over(1.0)),
    (bb(31, 1.0), [0.0; 3], Over(1.0)),
    (bb(32, 1.0), [0.2, 0.0, 0.0], Snap),
    (bb(32, 2.5), [0.0, 0.0, 0.15], Snap),
    (bb(33, 1.0), [0.0; 3], Snap),
    (bb(35, 2.0), [0.0, -0.6, 0.0], Snap),
    (bb(35, 2.4), [0.0; 3], Over(0.2)),
    (bb(36, 4.0), [0.45, 0.0, 0.0], Hit),
    (bb(37, 1.0), [0.3, 0.0, 0.0], Snap),
    (bb(38, 4.0), [0.0; 3], Over(1.0)),
    (bb(44, 3.0), [0.3, 0.0, 0.0], Hit),
    (bb(45, 1.0), [0.0; 3], Hit),
    (bb(45, 2.0), [0.0, 0.4, 0.0], Hit),
    (bb(45, 2.5), [0.0, -0.4, 0.0], Hit),
    (bb(45, 3.0), [0.3, 0.0, 0.0], Hit),
    (bb(46, 3.0), [0.3, 0.0, 0.25], Over(1.0)),
    (bb(46, 4.0), [0.0, -0.6, 0.0], Snap),
    (bb(47, 1.0), [0.0; 3], Over(0.5)),
    (bb(48, 2.0), [0.0, -0.5, 0.0], Glide),
    (bb(48, 4.0), [0.0; 3], Hit),
    (bb(49, 1.0), [0.0, -0.3, 0.0], Hit),
    (bb(50, 1.0), [0.5, 0.0, 0.0], Hit),
    (bb(50, 4.0), [0.6, 0.0, 0.0], Hit),
    (bb(51, 1.0), [0.2, 0.0, 0.0], Hit),
    (bb(51, 2.0), [0.0; 3], Over(1.0)),
    (bb(56, 2.0), [0.0, 0.7, 0.0], Hit),
    (bb(56, 3.0), [0.0; 3], Hit),
    (bb(56, 4.0), [0.0, -0.7, 0.0], Hit),
    (bb(57, 1.0), [0.0; 3], Hit),
    (bb(58, 4.0), [0.3, 0.0, 0.0], Hit),
    (bb(59, 1.0), [0.0; 3], Over(1.0)),
    (bb(68, 3.0), [0.0, 0.0, 0.1], Hit),
    (bb(69, 1.0), [0.0; 3], Over(1.0)),
    (bb(73, 1.0), [-0.3, 0.0, 0.0], Hit),
    (bb(73, 3.0), [0.0; 3], Over(1.0)),
    (bb(74, 1.0), [-0.35, 0.0, 0.15], Over(1.0)),
    (bb(75, 1.0), [0.0; 3], Hit),
    (bb(75, 4.0), [-0.5, 0.0, 0.0], Over(1.0)),
];

/// Where he stands: x, z, facing (0 the house; + turning toward -x).
const J_PLACE: &[(f32, [f32; 3], Ease)] = &[
    (0.0, [-0.75, 1.2, 0.0], Snap),
    (bb(16, 3.0), [-0.75, 1.2, 0.0], Snap),
    (bb(17, 1.0), [0.0, 0.7, 0.0], Steady(2.0)),
    (bb(19, 3.0), [0.0, 0.7, 0.0], Snap),
    (bb(19, 4.0), [0.0, 0.7, -TAU], Over(1.0)),
    (bb(19, 4.01), [0.0, 0.7, 0.0], Snap),
    (bb(24, 3.5), [0.0, 0.7, 0.0], Snap),
    (bb(24, 4.0), [0.0, 0.7, PI], Over(0.5)),
    (bb(25, 1.0), [-0.75, 1.2, 0.0], Snap),
    (bb(27, 1.0), [0.0, 0.7, 0.0], Snap),
    (bb(33, 1.0), [-0.75, 1.2, 0.0], Snap),
    (bb(37, 1.0), [-1.4, 1.25, 0.0], Snap),
    (bb(38, 4.0), [-1.4, 1.25, -0.6], Steady(7.0)),
    (bb(39, 0.9), [-1.4, 1.25, -0.49], Over(0.4)),
    (bb(39, 1.0), [-1.26, 0.99, -0.49], Hit),
    (bb(39, 4.0), [-1.26, 0.99, -0.49], Snap),
    (bb(40, 4.0), [-1.4, 1.25, 0.0], Steady(2.5)),
    (bb(43, 1.0), [-1.4, 1.25, 0.0], Snap),
    (bb(44, 2.0), [0.0, 0.7, 0.0], Steady(5.0)),
    (bb(52, 1.0), [0.0, 0.7, -1.85], Over(0.25)),
    (bb(52, 2.2), [1.1, 1.0, -1.85], Steady(1.2)),
    (bb(52, 3.5), [1.1, 2.15, -PI], Steady(1.3)),
    (bb(52, 4.2), [0.0, 2.0, -4.8], Steady(0.7)),
    (bb(53, 1.0), [0.0, 2.0, -TAU], Over(0.8)),
];

// --- The singers ------------------------------------------------------------------------------------------------------------

/// Which of `ENTOURAGE` is which.
const YELLOW: usize = 0;
const RED: usize = 1;
const TEAL: usize = 3;

/// Their arms, all four together (the ripples and their own poses are added where they're placed).
const E_ARMS: &[(f32, Arms, Ease)] = &[
    (0.0, both(DOWN), Snap),
    (bb(5, 1.0), both(SNAP), Hit),
    (bb(7, 1.0), [DISCO_UP, SNAP], Hit),
    (bb(7, 2.0), both(SNAP), Over(0.5)),
    (bb(7, 3.0), [SNAP, DISCO_UP], Hit),
    (bb(7, 4.0), both(SNAP), Over(0.5)),
    (bb(11, 4.0), both(JAZZ), Hit),
    (bb(12, 1.0), both(SNAP), Over(1.0)),
    (bb(13, 2.0), [BYE, SNAP], Hit),
    (bb(14, 1.0), both(SNAP), Over(1.0)),
    (bb(17, 1.0), both(HIP), Hit),
    (bb(17, 2.0), both(BOX_TC), Hit),
    (bb(17, 2.5), both(BOX_TR), Hit),
    (bb(17, 3.0), both(BOX_BR), Hit),
    (bb(17, 4.0), both(PRESENT), Hit),
    (bb(18, 1.0), [POINT_SIDE, HIP], Hit),
    (bb(19, 1.0), both(HIP), Hit),
    (bb(20, 3.0), [HIP, POINT_SIDE], Hit),
    (bb(21, 1.0), both(UP), Hit),
    (bb(21, 2.0), both(HEART), Hit),
    (bb(21, 3.0), both(CROSS), Hit),
    (bb(23, 1.0), both(HIP), Hit),
    (bb(23, 2.0), both(BOX_TC), Hit),
    (bb(23, 2.5), both(BOX_TR), Hit),
    (bb(23, 3.0), both(BOX_BR), Hit),
    (bb(23, 4.0), both(PRESENT), Hit),
    (bb(24, 1.0), both(DISCO_UP), Hit),
    (bb(24, 3.0), both(UP), Hit),
    (bb(24, 4.0), both(DOWN), Over(0.5)),
    (bb(25, 1.0), both(SNAP), Snap),
    (bb(27, 1.0), both(WIDE), Hit),
    (bb(27, 3.0), both(HIP), Hit),
    (bb(28, 1.0), both(SNAP), Over(1.0)),
    (bb(30, 2.0), both(SHRUG), Hit),
    (bb(31, 1.0), both(SNAP), Over(1.0)),
    (bb(35, 4.0), both(HIP), Snap),
    (bb(36, 1.0), both(SNAP), Over(1.0)),
    (bb(37, 1.0), both(WIDE), Snap),
    (bb(37, 4.0), both(HANDS_UP), Hit),
    (bb(38, 1.0), both(WIDE), Hit),
    (bb(39, 1.0), both(HIP), Hit),
    (bb(41, 1.0), both(WIDE), Hit),
    (bb(42, 4.0), both(ROOF), Hit),
    (bb(43, 1.0), both(SNAP), Over(1.0)),
    (bb(44, 3.0), both(UP), Hit),
    (bb(45, 1.0), both(BOX_TC), Hit),
    (bb(45, 2.0), both(BOX_TR), Hit),
    (bb(47, 1.5), both(SAFE_OUT), Hit),
    (bb(47, 2.5), both(SAFE_IN), Hit),
    (bb(47, 3.5), both(SAFE_OUT), Hit),
    (bb(47, 4.5), both(SAFE_IN), Hit),
    (bb(48, 1.0), both(DOWN), Over(0.5)),
    (bb(50, 1.0), both(ON_HEAD), Hit),
    (bb(51, 2.0), both(DOWN), Over(1.0)),
    (bb(51, 3.0), both(FIST_UP), Hit),
    (bb(51, 4.0), both(DOWN), Over(1.0)),
    (bb(53, 1.0), [WAVE_R, WAVE_L], Over(1.0)),
    (bb(54, 4.0), both(SHRUG), Hit),
    (bb(55, 1.0), both(FIST_UP), Hit),
    (bb(56, 1.0), [WAVE_R, WAVE_L], Over(1.0)),
    (bb(58, 4.0), both(HEAVEN), Hit),
    (bb(59, 1.0), both(HIP), Over(1.0)),
    (bb(69, 1.0), [HIP, SHOULDER_HAND], Over(1.0)),
    (bb(70, 1.0), both(HIP), Over(1.0)),
    (bb(71, 2.0), both(BOX_TC_60), Hit),
    (bb(71, 2.5), both(BOX_TR_60), Hit),
    (bb(71, 3.0), both(BOX_BR_60), Hit),
    (bb(71, 4.0), both(PRESENT), Hit),
    (bb(72, 1.0), both(SNAP), Over(1.0)),
    (bb(74, 1.0), both(HEART), Hit),
    (bb(75, 1.0), both(SAFE_IN), Hit),
    (bb(75, 3.0), both(SAFE_OUT), Hit),
];

const E_BODY: &[(f32, [f32; 5], Ease)] = &[
    (0.0, [0.0; 5], Snap),
    (bb(10, 1.0), [0.04, 0.0, 0.0, 0.0, 0.0], Hit),
    (bb(10, 1.5), [0.0; 5], Over(0.5)),
    (bb(10, 3.0), [0.04, 0.0, 0.0, 0.0, 0.0], Hit),
    (bb(10, 3.5), [0.0; 5], Over(0.5)),
    (bb(27, 3.0), [0.0, 0.0, 0.0, 0.04, 0.0], Hit),
    (bb(28, 1.0), [0.0; 5], Over(1.0)),
    (bb(30, 2.0), [0.0, 0.0, 0.0, 0.0, 0.04], Hit),
    (bb(31, 1.0), [0.0; 5], Over(1.0)),
    (bb(33, 1.0), [-0.03, 0.0, 0.0, 0.0, 0.05], Snap),
    (bb(33, 1.6), [0.0; 5], Over(0.3)),
    (bb(50, 1.0), [-0.12, -0.1, 0.0, 0.0, 0.0], Hit),
    (bb(51, 2.0), [0.0; 5], Over(1.0)),
    (bb(54, 4.0), [0.0, 0.0, 0.0, 0.0, 0.04], Hit),
    (bb(55, 1.0), [0.0; 5], Over(1.0)),
    (bb(71, 4.0), [-0.04, 0.0, 0.0, 0.0, 0.0], Hit),
    (bb(72, 1.0), [0.0; 5], Over(1.0)),
];

const E_HEAD: &[(f32, [f32; 3], Ease)] = &[
    (0.0, [0.0; 3], Snap),
    (bb(8, 2.0), [0.45, 0.0, 0.0], Hit),
    (bb(8, 3.0), [0.0; 3], Hit),
    (bb(12, 2.0), [0.4, 0.9, 0.0], Hit),
    (bb(14, 1.0), [0.0; 3], Over(1.0)),
    (bb(18, 1.0), [0.0, 0.6, 0.0], Hit),
    (bb(18, 4.0), [0.0; 3], Hit),
    (bb(20, 3.0), [0.0, -0.6, 0.0], Hit),
    (bb(21, 1.0), [0.45, 0.0, 0.0], Hit),
    (bb(21, 2.0), [0.0; 3], Hit),
    (bb(24, 1.0), [0.4, 0.0, 0.0], Hit),
    (bb(24, 4.0), [0.6, -0.3, 0.0], Over(0.5)),
    (bb(25, 1.0), [0.0; 3], Snap),
    (bb(25, 4.0), [-0.3, 0.3, 0.0], Hit),
    (bb(26, 2.0), [0.0; 3], Over(1.0)),
    (bb(36, 4.0), [0.45, 0.0, 0.0], Hit),
    (bb(37, 1.0), [0.1, 0.0, 0.0], Snap),
    (bb(48, 1.0), [0.0, -0.6, 0.0], Snap),
    (bb(50, 1.0), [0.4, 0.0, 0.0], Hit),
    (bb(51, 1.5), [0.0, 0.5, 0.0], Glide),
    (bb(51, 3.0), [0.0, -0.5, 0.0], Glide),
    (bb(51, 4.0), [0.0; 3], Over(0.5)),
    (bb(57, 2.0), [0.0, 0.7, 0.0], Hit),
    (bb(58, 1.0), [0.0, -0.7, 0.0], Over(1.0)),
    (bb(58, 4.0), [0.3, 0.0, 0.0], Hit),
    (bb(59, 1.0), [0.0; 3], Over(1.0)),
    (bb(73, 1.0), [-0.3, 0.0, 0.0], Hit),
    (bb(74, 1.0), [0.0, 0.0, 0.2], Hit),
    (bb(75, 1.0), [0.0; 3], Hit),
    (bb(75, 4.0), [-0.4, 0.0, 0.0], Over(1.0)),
];

/// Each singer's own marks and walks, in `ENTOURAGE`'s order: x, z, facing.
const E_PLACE: [&[(f32, [f32; 3], Ease)]; 4] = [
    // YELLOW: down the green side, along z 0.9, the bump, a twirl into a lower lane, onto the hook line; N in the star.
    &[
        (0.0, [2.3, 3.2, 0.0], Snap),
        (bb(13, 1.0), [2.3, 3.2, 0.0], Snap),
        (bb(14, 4.0), [2.3, 0.9, 0.0], Steady(7.0)),
        (bb(15, 1.0), [2.3, 0.9, FRAC_PI_2], Over(0.5)),
        (bb(16, 1.0), [0.25, 0.9, FRAC_PI_2], Steady(4.0)),
        (bb(16, 1.5), [0.0, 0.9, FRAC_PI_2], Steady(0.5)),
        (bb(16, 2.5), [-0.35, 0.72, FRAC_PI_2 + TAU], Steady(1.0)),
        (bb(16, 4.0), [-1.05, 0.72, FRAC_PI_2 + TAU], Steady(1.5)),
        (bb(17, 1.0), [-1.05, 0.5, TAU], Hit),
        (bb(17, 1.01), [-1.05, 0.5, 0.0], Snap),
        (bb(24, 3.5), [-1.05, 0.5, 0.0], Snap),
        (bb(24, 4.0), [-1.05, 0.5, PI], Over(0.5)),
        (bb(25, 1.0), [2.3, 3.2, 0.0], Snap),
        (bb(37, 1.0), [-1.4, 2.1, PI], Snap),
        (bb(43, 1.0), [-1.4, 2.1, PI], Snap),
        (bb(43, 1.5), [-1.4, 2.1, 0.3], Over(0.5)),
        (bb(44, 2.0), [-1.05, 0.5, 0.0], Steady(4.5)),
        (bb(51, 3.5), [-1.05, 0.5, 0.0], Snap),
        (bb(51, 4.0), [-1.1, 1.05, -3.05], Steady(0.5)),
        (bb(52, 3.0), [-1.1, 2.4, -PI], Steady(2.0)),
        (bb(52, 4.0), [-0.55, 3.2, -TAU], Steady(1.0)),
    ],
    // RED: behind the short block (Kilroy), round its back, down the green side, across to the hook line; E in the star.
    &[
        (0.0, [1.15, 3.75, 0.0], Snap),
        (bb(15, 1.0), [1.15, 3.75, 0.0], Snap),
        (bb(15, 4.0), [2.3, 3.0, -1.8], Steady(3.0)),
        (bb(16, 3.0), [2.3, 1.4, 0.0], Steady(3.0)),
        (bb(16, 4.5), [1.05, 1.05, 1.3], Steady(1.5)),
        (bb(17, 1.0), [1.05, 0.5, 0.0], Hit),
        (bb(24, 3.5), [1.05, 0.5, 0.0], Snap),
        (bb(24, 4.0), [1.05, 0.5, PI], Over(0.5)),
        (bb(25, 1.0), [1.15, 3.75, 0.0], Snap),
        (bb(37, 1.0), [-0.55, 1.25, -FRAC_PI_2], Snap),
        (bb(40, 1.0), [-0.55, 1.25, -FRAC_PI_2], Snap),
        (bb(40, 1.5), [-0.5, 1.0, -0.6], Hit),
        (bb(40, 3.5), [-0.5, 1.0, -0.6], Snap),
        (bb(40, 4.5), [-0.55, 1.25, -FRAC_PI_2], Steady(1.0)),
        (bb(43, 1.0), [-0.55, 1.25, -FRAC_PI_2], Snap),
        (bb(43, 1.5), [-0.55, 1.25, -1.2], Over(0.5)),
        (bb(44, 2.0), [1.05, 0.5, 0.0], Steady(4.5)),
        (bb(51, 3.0), [1.05, 0.5, 0.0], Snap),
        (bb(51, 4.0), [1.1, 1.0, -3.05], Steady(1.0)),
        (bb(52, 3.0), [1.1, 2.4, -PI], Steady(2.0)),
        (bb(52, 4.0), [0.55, 3.2, -TAU], Steady(1.0)),
    ],
    // WHITE: down the red side, eight steps along z 0.6 with the dolly, onto the hook line; S in the star.
    &[
        (0.0, [-2.05, 1.7, 0.0], Snap),
        (bb(13, 3.0), [-2.05, 1.7, 0.0], Snap),
        (bb(14, 4.0), [-2.2, 0.6, 0.0], Steady(5.0)),
        (bb(15, 1.0), [-2.2, 0.6, -FRAC_PI_2], Over(0.5)),
        (bb(16, 4.0), [2.1, 0.6, -FRAC_PI_2], Steady(7.0)),
        (bb(17, 1.0), [2.1, 0.5, 0.0], Hit),
        (bb(24, 3.5), [2.1, 0.5, 0.0], Snap),
        (bb(24, 4.0), [2.1, 0.5, -PI], Over(0.5)),
        (bb(25, 1.0), [-2.05, 1.7, 0.0], Snap),
        (bb(37, 1.0), [-1.4, 0.4, 0.0], Snap),
        (bb(43, 1.0), [-1.4, 0.4, 0.0], Snap),
        (bb(43, 1.5), [-1.4, 0.4, -1.3], Over(0.5)),
        (bb(44, 2.0), [2.1, 0.45, -1.3], Steady(4.5)),
        (bb(44, 2.5), [2.1, 0.5, 0.0], Over(0.5)),
        (bb(51, 3.5), [2.1, 0.5, 0.0], Snap),
        (bb(52, 4.0), [1.65, 3.2, -3.0], Steady(2.5)),
    ],
    // TEAL: to the front of the red side, a hop onto the line; W in the star.
    &[
        (0.0, [-1.55, 2.2, 0.0], Snap),
        (bb(15, 1.0), [-1.55, 2.2, 0.0], Snap),
        (bb(16, 2.0), [-2.1, 1.0, 0.4], Steady(5.0)),
        (bb(17, 1.0), [-2.1, 0.5, 0.0], Hit),
        (bb(24, 3.5), [-2.1, 0.5, 0.0], Snap),
        (bb(24, 4.0), [-2.1, 0.5, PI], Over(0.5)),
        (bb(25, 1.0), [-1.55, 2.2, 0.0], Snap),
        (bb(37, 1.0), [-2.25, 1.25, FRAC_PI_2], Snap),
        (bb(43, 1.0), [-2.25, 1.25, FRAC_PI_2], Snap),
        (bb(43, 1.5), [-2.25, 1.25, 0.2], Over(0.5)),
        (bb(44, 2.0), [-2.1, 0.5, 0.0], Steady(4.5)),
        (bb(51, 3.5), [-2.1, 0.5, 0.0], Snap),
        (bb(52, 4.0), [-1.65, 3.2, -2.98], Steady(2.5)),
    ],
];

/// The singers' snap-in poses, each her own (the cold open's count, and again when the star breaks): TEAL a hand on her hip,
/// YELLOW both, RED snapping, WHITE presenting.
fn own_pose(k: usize) -> Arms {
    match k {
        TEAL => [HIP, DOWN],
        YELLOW => both(HIP),
        RED => both(SNAP),
        _ => [OPENED, HIP],
    }
}

/// Where the singers' podiums put them after the turn, and when they step up.
const PODIUM: f32 = 0.5;

// --- The preachers ----------------------------------------------------------------------------------------------------------

/// Where each preacher stands on his lift, and which way he faces (turned in toward the middle).
const PREACHER_AT: [[f32; 2]; 2] = [[-4.148, 1.217], [4.148, 1.217]];
const PREACHER_FACING: [f32; 2] = [-0.436, 0.436];
/// Where they meet in front of the booth, either side of the deacon.
const MEET: [[f32; 2]; 2] = [[-0.55, 0.12], [0.55, 0.12]];

const S_ARMS: &[(f32, Arms, Ease)] = &[
    (0.0, both(HEAVEN), Snap),
    (bb(57, 4.5), [BYE, HEAVEN], Hit),
    (bb(58, 1.5), both(STEEPLE), Over(1.0)),
    (bb(59, 1.0), both(STEEPLE), Hit),
    (bb(59, 2.0), [UP, STEEPLE], Hit),
    (bb(59, 3.0), both(LIFT), Hit),
    (bb(60, 2.0), [DOWN, EAR], Hit),
    (bb(61, 1.0), both(CROSS), Over(1.0)),
    (bb(63, 1.0), both(STEEPLE), Hit),
    (bb(63, 3.0), [SNAP, STEEPLE], Hit),
    (bb(63, 4.0), both(PRESENT), Hit),
    (bb(64, 1.0), both(DOWN), Over(1.0)),
    (bb(64, 4.0), both(PLATE), Hit),
    (bb(65, 2.0), both(CROSS), Over(1.0)),
    (bb(67, 1.0), both(DOWN), Over(1.0)),
    (bb(67, 2.0), [HANDDOWN, DOWN], Hit),
    (bb(67, 4.0), [FIST_MID, DOWN], Over(0.5)),
    (bb(68, 1.0), [DOWN, FIST_MID], Hit),
    (bb(68, 3.0), [PLATE, ARM_ROUND], Hit),
    (bb(68, 4.0), [PLATE, DOWN], Hit),
    (bb(73, 1.0), both(POLE), Snap),
];

const D_ARMS: &[(f32, Arms, Ease)] = &[
    (0.0, [DOWN, DOWN], Snap),
    (bb(58, 1.5), [BROW, DOWN], Hit),
    (bb(58, 2.0), [POUND_WIND, DOWN], Hit),
    (bb(58, 3.0), [POUND, DOWN], Hit),
    (bb(59, 1.0), both(CROSS), Over(1.0)),
    (bb(60, 2.1), [DOWN, EAR], Hit),
    (bb(61, 1.0), both(DOWN), Hit),
    (bb(61, 2.0), [BROW, DOWN], Hit),
    (bb(61, 2.5), both(POUND_WIND), Hit),
    (bb(61, 3.0), both(POUND), Hit),
    (bb(61, 3.5), both(POUND_WIND), Hit),
    (bb(61, 4.0), both(POUND), Hit),
    (bb(62, 1.0), both(DOWN), Over(1.0)),
    (bb(63, 1.0), both(CROSS), Over(1.0)),
    (bb(65, 1.0), both(DOWN), Hit),
    (bb(65, 2.0), both(POLE), Hit),
    (bb(67, 1.0), both(DOWN), Over(1.0)),
    (bb(67, 4.0), [HANDDOWN, DOWN], Hit),
    (bb(68, 1.0), [DOWN, FIST_MID], Hit),
    (bb(68, 3.0), [ARM_ROUND, POLE], Hit),
    (bb(68, 4.0), both(POLE), Hit),
    (bb(73, 1.0), both(POLE), Snap),
];

const S_BODY: &[(f32, [f32; 5], Ease)] = &[
    (0.0, [0.0; 5], Snap),
    (bb(59, 1.0), [0.0, -0.15, 0.0, 0.0, 0.0], Hit),
    (bb(59, 2.0), [0.0; 5], Hit),
    (bb(60, 2.0), [0.0, -0.25, -0.3, 0.0, 0.0], Hit),
    (bb(61, 1.0), [0.0; 5], Over(1.0)),
    (bb(67, 2.0), [0.0, -0.35, 0.0, 0.0, 0.0], Hit),
    (bb(67, 3.0), [0.0; 5], Over(1.0)),
    (bb(68, 3.0), [0.0, 0.0, 0.0, -0.05, 0.0], Hit),
    (bb(70, 1.0), [0.0; 5], Over(1.0)),
];

const D_BODY: &[(f32, [f32; 5], Ease)] = &[
    (0.0, [0.0; 5], Snap),
    (bb(58, 3.0), [0.0, -0.15, 0.0, 0.0, 0.0], Hit),
    (bb(59, 1.0), [0.0; 5], Over(1.0)),
    (bb(60, 2.1), [0.0, -0.25, 0.3, 0.0, 0.0], Hit),
    (bb(61, 1.0), [0.0; 5], Over(1.0)),
    (bb(61, 3.0), [0.0, -0.15, 0.0, 0.0, 0.0], Hit),
    (bb(61, 4.0), [0.0, -0.25, 0.0, 0.0, 0.0], Hit),
    (bb(62, 1.0), [0.0; 5], Over(1.0)),
    (bb(62, 4.0), [0.0, -0.3, 0.0, 0.0, 0.0], Hit),
    (bb(63, 1.0), [0.0; 5], Over(0.5)),
    (bb(65, 3.0), [0.0, 0.0, 0.4, 0.0, 0.0], Over(1.0)),
    (bb(65, 4.0), [0.0, 0.0, -0.3, 0.0, 0.0], Over(1.0)),
    (bb(66, 2.0), [0.0, 0.0, 0.3, 0.0, 0.0], Over(1.0)),
    (bb(66, 4.0), [0.0; 5], Over(1.0)),
    (bb(67, 4.0), [0.0, -0.35, 0.0, 0.0, 0.0], Hit),
    (bb(68, 1.0), [0.0; 5], Over(0.5)),
    (bb(68, 3.0), [0.0, 0.0, 0.0, 0.05, 0.0], Hit),
    (bb(70, 1.0), [0.0; 5], Over(1.0)),
];

const S_HEAD: &[(f32, [f32; 3], Ease)] = &[
    (0.0, [0.25, 0.0, 0.0], Snap),
    (bb(58, 1.0), [0.0; 3], Over(1.0)),
    (bb(60, 2.0), [0.0, -0.4, 0.2], Hit),
    (bb(61, 1.0), [0.0; 3], Over(1.0)),
    (bb(62, 1.0), [0.0, -0.6, 0.0], Over(1.0)),
    (bb(63, 1.0), [-0.15, 0.0, 0.0], Over(1.0)),
    (bb(64, 4.0), [-0.5, 0.0, 0.0], Hit),
    (bb(64, 4.5), [0.0, -0.5, 0.0], Snap),
    (bb(65, 2.0), [0.0; 3], Over(1.0)),
    (bb(70, 1.0), [-0.4, 0.0, 0.0], Hit),
    (bb(70, 2.0), [0.0; 3], Hit),
];

const D_HEAD: &[(f32, [f32; 3], Ease)] = &[
    (0.0, [0.0; 3], Snap),
    (bb(58, 4.0), [0.0, 1.0, 0.0], Snap),
    (bb(59, 1.0), [0.0; 3], Over(1.0)),
    (bb(60, 2.1), [0.0, 0.4, -0.2], Hit),
    (bb(61, 1.0), [0.0; 3], Over(1.0)),
    (bb(61, 4.5), [0.25, 0.0, 0.0], Snap),
    (bb(61, 4.6), [0.0; 3], Snap),
    (bb(62, 4.0), [-0.6, -0.4, 0.0], Hit),
    (bb(63, 1.0), [0.0; 3], Over(0.5)),
    (bb(70, 1.0), [-0.4, 0.0, 0.0], Hit),
    (bb(70, 2.0), [0.0; 3], Hit),
];

// --- Building them ----------------------------------------------------------------------------------------------------------

/// The people's outline ids: past the set pieces' (outlines are drawn where ids change, so somebody whose id were a wall's would
/// have no line against it) and below the mice's. Jetsung's, the singers' from the next, the preachers' after theirs.
pub(super) const JETSUNG_ID: u16 = 101;
const SINGERS_ID: u16 = 102;
pub(super) const PREACHERS_ID: u16 = 106;

/// Somebody at a moment: where (feet, facing, tipped and listed), walking (a stride's phase, and how much swagger) or standing,
/// their pelvis up or down and torso, their head, their arms, their mouth.
struct Pose {
    at: V3,
    facing: f32,
    list: f32,
    stride: Option<(f32, f32)>,
    body: [f32; 5],
    head: [f32; 3],
    arms: Arms,
    mouth: f32,
}

/// `p` as a body: walking or standing on both feet, the arms placed from the shoulders.
fn body_of(p: &Pose, walking_arms: bool) -> Body {
    let [dy, lean, twist, roll, shrug] = p.body;
    let mut b = match p.stride {
        Some((phase, swag)) => iv::walk(phase, swag, 1.0 - swag),
        None => {
            let mut b = Body::STILL;
            b.pelvis = [b.pelvis[0] + roll * 0.4, iv::PELVIS_UP + dy, b.pelvis[2]];
            b.stand_on([[-0.1, iv::ANKLE_UP, 0.0], [0.1, iv::ANKLE_UP, 0.0]]);
            b
        }
    };
    b.lean += lean;
    b.twist += twist;
    b.roll = roll;
    b.shrug = shrug;
    b.nod += p.head[0];
    b.yaw += p.head[1];
    b.tilt = p.head[2];
    b.mouth = p.mouth;
    if p.stride.is_none() || !walking_arms {
        let (re, rh, rg) = p.arms[0].mirrored();
        b.arms_from([(re, rh), (p.arms[1].e, p.arms[1].h)]);
        b.grips = [rg, p.arms[1].g];
    }
    b
}

/// A blink now and then (`who`'s own), a frame and a half long.
fn blinking(who: u32, s: i64) -> f32 {
    let period = 3100 + i64::from(who) * 370;
    let t = (s + i64::from(who) * 911).rem_euclid(period);
    if t < 100 { 1.0 } else { 0.0 }
}

/// Whether a place is moving on: where it is a little later.
fn stride_of(keys: &[(f32, [f32; 3], Ease)], b: f32, swag: f32) -> Option<(f32, f32)> {
    let now = track(keys, b);
    let next = track(keys, b + 0.1);
    let d = ((next[0] - now[0]).powi(2) + (next[1] - now[1]).powi(2)).sqrt() * 10.0;
    if d < 0.12 {
        return None;
    }
    // A step a beat at a walk; two when hurrying.
    let rate = if d > 0.9 { 1.0 } else { 0.5 };
    Some((b * rate, swag))
}

/// The noise (verse 2's "1 sample per pixel"): everybody in the box jittered, the amount falling as the render converges, each at
/// their own rate (the singers held noisy until the denoiser), with a firefly now and then.
fn noise(s: i64, who: u32, rate: f32, floor: f32) -> V3 {
    const FROM: i64 = 55_500;
    const DENOISED: i64 = 69_500;
    if !(FROM..DENOISED).contains(&s) {
        return [0.0; 3];
    }
    let n = ((s - FROM) / 50) as f32;
    let frame = s / 50;
    let mut amp = (0.04 / (1.0 + n * rate).sqrt()).max(floor);
    if dice(&[frame, i64::from(who), 25]) < 0.04 {
        amp = 0.12;
    }
    if rate >= 1.0 && n > 60.0 {
        return [0.0; 3];
    }
    let d = |k: i64| (dice(&[frame, i64::from(who), k]) - 0.5) * 2.0 * amp;
    [d(1), d(2) * 0.5, d(3)]
}

/// Builds `who` as `body` has them, `id` round them, at `m`, `scale` times their size, into `out`.
fn add_person(who: &Who, body: &Body, id: u16, m: &Mover, scale: f32, shades: bool, out: &mut Mesh) {
    let mut built = iv::moved(&iv::ided(iv::person(who, body, id, 0.0, shades), id), m, scale);
    // Tipped or listed about the middle of their feet, the foot on the low side goes through the floor: they're lifted onto it.
    if m.tip != 0.0 || m.list != 0.0 {
        let low = built.iter().flat_map(|f| f.pts.iter().map(|p| p[1])).fold(f32::MAX, f32::min);
        let up = (m.at[1] - low).max(0.0);
        for f in &mut built {
            for p in &mut f.pts {
                p[1] += up;
            }
        }
    }
    out.extend(built);
}

/// The people at `s`, with the set as it is: Jetsung, the four singers, the preachers once their lifts bring them up; his jacket
/// and shades told where they are (and to reflect the arena once the walls are down).
pub(super) fn people(s: i64, set: &Set, fine: bool) -> Mesh {
    let b = beats(s);
    let t = s as f32 / 1000.0;
    let mut out = Mesh::new();
    jetsung(s, b, t, &mut out);
    for k in 0..4 {
        singer(k, s, b, t, set, fine, &mut out);
    }
    if t >= 100.0 {
        for k in 0..2 {
            preacher(k, s, b, t, set, &mut out);
        }
    }
    let mut out = iv::jacketed(&out);
    if t >= 100.25 {
        iv::in_the_arena(&mut out);
    }
    out
}

fn jetsung(s: i64, b: f32, t: f32, out: &mut Mesh) {
    let place = track(J_PLACE, b);
    let walking = stride_of(J_PLACE, b, 1.0).map(|(p, _)| (p, if b < bb(18, 1.0) { 1.0 } else { 0.2 }));
    let singing = mouth(Voice::Jetsung, s);
    let mut arms = track(J_ARMS, b);
    let mut body = track(J_BODY, b);
    let mut head = track(J_HEAD, b);
    // Grooves between the keys: crooning in the box, nodding at the decks.
    let held = |a: f32, z: f32| (bb_f(a)..bb_f(z)).contains(&b);
    let still = held(18.0, 18.75) || held(24.75, 25.0) || held(44.5, 45.0) || held(46.0, 46.5) || held(48.75, 49.0) || held(76.0, 77.0);
    if t < 100.0 && !still && walking.is_none() {
        body[0] += groove(&[(0.0, -0.015), (0.3, 0.0)], 1.0, b);
        body[3] += groove(&[(0.0, 0.03), (0.5, -0.03)], 4.0, b);
        head[0] += groove(&[(0.0, -0.06), (0.35, 0.0)], 1.0, b);
    }
    if (106.0..145.5).contains(&t) {
        let k = if (116.0..140.0).contains(&t) { 0.5 } else { 1.0 };
        head[0] += k * groove(&[(0.0, -0.12), (0.4, 0.0)], 1.0, b);
        body[0] += k * groove(&[(0.0, -0.03), (0.4, 0.0)], 1.0, b);
    }
    // The judder: the mime box stuck between two of its poses, two frames each, until the record stops.
    if (bb(45, 3.0)..bb(46, 1.0)).contains(&b) {
        arms = if (s / 100) % 2 == 0 { [PALM_SIDE, PALM_FRONT] } else { both(PALM_UP) };
    }
    // The finger wags; the bye-bye wave; the dice shaken; the platter scratched and spun back.
    if (bb(21, 3.0)..bb(22, 1.0)).contains(&b) || (bb(26, 4.0)..bb(27, 1.0)).contains(&b) {
        arms[1] = arms[1].moved([0.04 * (b * 4.0 * PI).sin(), 0.0, 0.0]);
    }
    if (bb(32, 2.0)..bb(33, 1.0)).contains(&b) {
        arms[1] = arms[1].moved([0.05 * (t * 2.0 * TAU).sin(), 0.0, 0.0]);
    }
    if (bb(25, 1.0)..bb(25, 3.5)).contains(&b) || (bb(41, 1.0)..bb(41, 2.5)).contains(&b) {
        arms[1] = arms[1].moved([0.0, 0.025 * (t * 5.0 * TAU).sin(), 0.0]);
    }
    if (bb(31, 1.0)..bb(31, 3.0)).contains(&b) {
        let a = b * 2.0 * TAU;
        arms[1] = arms[1].moved([0.06 * a.cos(), 0.06 * a.sin(), 0.0]);
    }
    if (bb(60, 2.0)..bb(60, 3.0)).contains(&b) {
        arms[0] = arms[0].moved([0.0, 0.0, 0.06 * (t * 5.0 * TAU).sin()]);
    }
    if (bb(67, 4.0)..bb(68, 2.0)).contains(&b) {
        let a = b * TAU;
        arms[0] = arms[0].moved([0.08 * a.cos(), 0.0, 0.08 * a.sin()]);
    }
    // THE HAND: the struggle, both hands shaking.
    if (bb(48, 2.0)..bb(48, 3.0)).contains(&b) {
        let k = if (s / 50) % 2 == 0 { 0.03 } else { -0.03 };
        arms[0] = arms[0].moved([k, 0.0, 0.0]);
        arms[1] = arms[1].moved([-k, 0.0, 0.0]);
    }
    // THE TEAPOT's lullaby.
    if (146.25..148.0).contains(&t) {
        body[3] += 0.06 * (b * PI / 2.0).sin();
    }
    let jitter = noise(s, 1, 1.0, 0.0);
    // THE PULL: listed toward GEMM in jerks.
    let list = match b {
        b if (bb(49, 1.0)..bb(49, 2.0)).contains(&b) => -5f32.to_radians(),
        b if (bb(49, 2.0)..bb(49, 3.0)).contains(&b) => -10f32.to_radians(),
        b if (bb(49, 3.0)..bb(49, 4.0)).contains(&b) => -15f32.to_radians(),
        b if (bb(49, 4.0)..bb(50, 1.0)).contains(&b) => -22f32.to_radians(),
        _ => 0.0,
    };
    let pose = Pose { at: [place[0] + jitter[0], 0.0, place[1] + jitter[2]], facing: place[2], list, stride: walking, body, head, arms, mouth: singing };
    let mut body = body_of(&pose, true);
    body.blink = [blinking(1, s), blinking(1, s)];
    if (bb(20, 1.0)..bb(20, 1.3)).contains(&b) || (bb(34, 4.0)..bb(34, 4.3)).contains(&b) {
        body.blink[1] = 1.0;
    }
    if (bb(33, 1.0)..bb(33, 1.3)).contains(&b) {
        body.blink = [1.0, 1.0];
    }
    // The mic in his right hand till he tosses it to the deacon; the headphones round his neck, on his ears at the decks, round
    // his neck again for the teapot, cradled in his arms to the end.
    let toss = bb(51, 4.0);
    if b < toss {
        body.held[0] = Some(Held::Mic);
    }
    let on = smooth(span(t, 103.5, 104.0)) * (1.0 - smooth(span(t, 145.5, 145.8)));
    body.cans = Some(on);
    if t >= 145.9 {
        body.held[1] = Some(Held::Teapot);
    }
    let m = Mover { at: pose.at, facing: pose.facing, tip: 0.0, list: pose.list };
    add_person(&JETSUNG, &body, JETSUNG_ID, &m, 1.0, true, out);
    // The mic in the air, from his hand to the deacon's.
    if (101.5..102.0).contains(&t) {
        let k = span(t, 101.5, 102.0);
        let from = [0.1, 1.1, 0.55];
        let to = [0.0, 0.62, 0.0];
        let mut p = lerp(from, to, k);
        p[1] += 4.0 * (2.6 - 1.1) * k * (1.0 - k);
        let mut mic = Mesh::new();
        iv::mic_at(p, k * 9.0, JETSUNG_ID, &mut mic);
        out.extend(mic);
    }
}

/// `bar` (from 1, with its beat as a fraction) in beats.
fn bb_f(bar: f32) -> f32 {
    (bar - 1.0) * 4.0
}

fn singer(k: usize, s: i64, b: f32, t: f32, set: &Set, fine: bool, out: &mut Mesh) {
    let keys = E_PLACE[k];
    let mut place = track(keys, b);
    // The star: orbiting about `star` in tiny steps on their toes, 45 degrees against the camera's turn; walked back after.
    let star = [-1.4, 1.25];
    let theta = if (bb(37, 1.0)..bb(39, 1.0)).contains(&b) {
        -FRAC_PI_2 / 2.0 * span(b, bb(37, 1.0), bb(39, 1.0))
    } else if (bb(39, 1.0)..bb(39, 4.0)).contains(&b) {
        -FRAC_PI_2 / 2.0 * (1.0 - span(b, bb(39, 1.0), bb(39, 4.0)))
    } else {
        0.0
    };
    if theta != 0.0 {
        let (dx, dz) = (place[0] - star[0], place[1] - star[1]);
        let (c, s_) = (theta.cos(), theta.sin());
        place = [star[0] + c * dx + s_ * dz, star[1] - s_ * dx + c * dz, place[2] + theta];
    }
    let mut walking = stride_of(keys, b, 0.2);
    if theta != 0.0 {
        walking = Some((b, 0.0));
    }
    // Their own phase in the ripples: GLOBAL opens along the line, the cold open's poses one a count.
    let ripple = match k {
        TEAL => 0.0,
        YELLOW => 0.5,
        RED => 1.5,
        _ => 2.0,
    };
    let mut arms = if (bb(22, 2.0)..bb(23, 1.0)).contains(&b) { track(E_ARMS, b - ripple) } else { track(E_ARMS, b) };
    let mut body = track(E_BODY, b);
    let mut head = track(E_HEAD, b);
    let count = match k {
        TEAL => bb(4, 1.0),
        YELLOW => bb(4, 2.0),
        RED => bb(4, 3.0),
        _ => bb(4, 4.0),
    };
    if (count..bb(5, 1.0)).contains(&b) || (bb(39, 1.0)..bb(41, 1.0)).contains(&b) {
        arms = own_pose(k);
    }
    // MATRIX TIMES, half a beat late and stuttering: their time sampled five times a second.
    if (bb(47, 1.0)..bb(48, 1.0)).contains(&b) {
        arms = track(E_ARMS, beats((s / 200) * 200));
    }
    // The judder: drawing the box, stuck between two corners.
    if (bb(45, 3.0)..bb(46, 1.0)).contains(&b) {
        arms = if (s / 100) % 2 == 0 { both(BOX_TC) } else { both(BOX_TR) };
    }
    // WEATHERVANE: every arm at the red wall, whichever way each faces.
    if (bb(38, 1.0)..bb(38, 4.0)).contains(&b) {
        let way = -place[2];
        let local = [-way.cos(), 0.0, -way.sin()];
        let hand = [0.54 * local[0], 0.05, 0.54 * local[2]];
        let pointing = arm([0.29 * local[0], -0.03, 0.29 * local[2]], hand, POINT);
        if local[0] > 0.0 {
            arms[1] = pointing;
        } else {
            let (e, h) = ([-pointing.e[0], pointing.e[1], pointing.e[2]], [-hand[0], hand[1], hand[2]]);
            arms[0] = arm(e, h, POINT);
        }
    }
    // Swaying when the song lets them; still in the holds; the club sway in the arena, at a third through the sermon.
    let swaying = (bb(5, 1.0)..bb(13, 1.0)).contains(&b)
        || (bb(25, 1.0)..bb(37, 1.0)).contains(&b)
        || (bb(41, 1.0)..bb(42, 4.0)).contains(&b)
        || (bb(53, 1.0)..bb(71, 1.0)).contains(&b)
        || (bb(72, 1.0)..bb(74, 1.0)).contains(&b);
    if swaying && walking.is_none() {
        let k_sway = if (bb(59, 1.0)..bb(71, 1.0)).contains(&b) { 0.33 } else { 1.0 };
        let x = groove(&[(0.0, -0.12), (0.25, -0.12), (0.5, 0.12), (0.75, 0.12)], 4.0, b) * k_sway;
        let roll = groove(&[(0.0, 0.05), (0.25, 0.05), (0.5, -0.05), (0.75, -0.05)], 4.0, b) * k_sway;
        body[3] += roll;
        head[2] += roll * 1.2;
        place = [place[0] + x * place[2].cos(), place[1] - x * place[2].sin(), place[2]];
        if (bb(53, 1.0)..bb(59, 1.0)).contains(&b) && ((b / 2.0) as i64) % 2 == 1 {
            arms = [WAVE_L, WAVE_R];
        }
    }
    // The noise: each at her own rate, noisy until the denoiser.
    let rate = match k {
        TEAL => 0.25,
        YELLOW => 0.2,
        RED => 0.15,
        _ => 0.3,
    };
    let jitter = noise(s, 2 + k as u32, rate, 0.012);
    // In the arena they stand on their podiums, stepping up onto them at the end of their walk.
    let mut y = 0.0;
    if t >= 102.8 {
        let top = PODIUM + 0.55 * (set.booth - 1.0);
        y = top * smooth(span(t, 102.8, 103.25));
    }
    // NEIGHBOUR: in pairs, turned to each other.
    if (bb(69, 1.0)..bb(70, 1.0)).contains(&b) {
        let turn = if k == TEAL || k == RED { -FRAC_PI_2 } else { FRAC_PI_2 };
        place[2] += turn * smooth(span(b, bb(69, 1.0), bb(69, 2.0)));
        head[2] += 0.15;
    }
    let pose = Pose { at: [place[0] + jitter[0], y, place[1] + jitter[2]], facing: place[2], list: 0.0, stride: walking, body, head, arms, mouth: mouth(Voice::Singers, s) };
    let mut body = body_of(&pose, true);
    body.blink = if fine { [blinking(2 + k as u32, s); 2] } else { [0.0; 2] };
    let (who, ..) = &ENTOURAGE[k];
    let m = Mover { at: pose.at, facing: pose.facing, tip: 0.0, list: 0.0 };
    add_person(who, &body, SINGERS_ID + k as u16, &m, 0.97, who.shades, out);
}

fn preacher(k: usize, s: i64, b: f32, t: f32, set: &Set, out: &mut Mesh) {
    let p = set.pulpits[k];
    let dropping = (139.5..140.0).contains(&t);
    let cameo = (144.6..146.2).contains(&t);
    if p <= -3.4 && !(dropping && p > -4.95) && !(cameo && p > -4.95) {
        return;
    }
    let side = if k == 0 { -1.0 } else { 1.0 };
    let lift_y = 0.12 + 0.6 * p;
    let home = PREACHER_AT[k];
    // The power walk out to meet in front of the booth, and the scramble back.
    let (from_walk, met, back_from, home_again) = (bb(67, 4.5), bb(68, 2.5), bb(70, 2.0), bb(70, 3.5));
    let path = [[home[0], lift_y, home[1]], [side * 3.25, 0.12, 0.55], [side * 2.7, 0.0, 0.35], [MEET[k][0], 0.0, MEET[k][1]]];
    let along = |k_: f32| -> V3 {
        let k_ = k_.clamp(0.0, 1.0) * 3.0;
        let i = (k_ as usize).min(2);
        lerp(path[i], path[i + 1], k_ - i as f32)
    };
    let (at, walking, facing) = if (from_walk..back_from).contains(&b) {
        let k_ = span(b, from_walk, met);
        let facing = if k_ < 1.0 { side * FRAC_PI_2 * 0.9 } else { -side * 0.3 };
        (along(k_), (k_ < 1.0).then_some((b, 0.0)), facing)
    } else if (back_from..home_again).contains(&b) {
        let k_ = 1.0 - span(b, back_from, home_again);
        (along(k_), (k_ > 0.0).then_some((b * 2.0, 0.0)), -side * FRAC_PI_2 * 0.9)
    } else {
        ([home[0], lift_y, home[1]], None, PREACHER_FACING[k])
    };
    let (arms_keys, body_keys, head_keys, who) = if k == 0 { (S_ARMS, S_BODY, S_HEAD, SAMUEL) } else { (D_ARMS, D_BODY, D_HEAD, DARIUS) };
    let mut arms = track(arms_keys, b);
    let mut body = track(body_keys, b);
    let head = track(head_keys, b);
    // Darius trembles; the tablet turns to show everybody; Samuel's mock and the cupped ears.
    if k == 1 && (bb(61, 1.0)..bb(61, 2.0)).contains(&b) {
        let j = if (s / 50) % 2 == 0 { 0.015 } else { -0.015 };
        body[0] += j;
        arms[0] = arms[0].moved([j * 2.0, 0.0, 0.0]);
        arms[1] = arms[1].moved([-j * 2.0, 0.0, 0.0]);
    }
    let mut facing = facing;
    if k == 0 && (bb(59, 3.0)..bb(60, 1.0)).contains(&b) {
        facing += 0.5 - span(b, bb(59, 3.0), bb(60, 1.0));
    }
    let voice = if k == 0 { Voice::Samuel } else { Voice::Darius };
    let pose = Pose { at, facing, list: 0.0, stride: walking, body, head, arms, mouth: mouth(voice, s).max(if k == 1 && t < 116.0 { 0.5 } else { 0.0 }) };
    let mut body = body_of(&pose, true);
    body.blink = [blinking(6 + k as u32, s); 2];
    if k == 0 && (t < 113.5 || (bb(59, 1.0)..bb(59, 2.0)).contains(&b)) {
        body.blink = [1.0, 1.0];
    }
    // What's in their hands.
    body.held = match k {
        0 if (bb(59, 3.0)..bb(60, 2.0)).contains(&b) => [Some(Held::Tablet); 2],
        0 if (bb(64, 4.0)..bb(70, 4.5)).contains(&b) => [Some(Held::Plate), None],
        1 if (bb(58, 1.5)..bb(58, 2.0)).contains(&b) || (bb(61, 2.0)..bb(61, 2.5)).contains(&b) => [Some(Held::Hanky), None],
        1 if (bb(58, 2.0)..bb(59, 1.0)).contains(&b) => [Some(Held::Binder), None],
        1 if (bb(65, 2.0)..bb(66, 4.0)).contains(&b) || (bb(68, 3.0)..bb(70, 4.5)).contains(&b) => [Some(Held::Pole); 2],
        _ => [None; 2],
    };
    if cameo {
        body.hat = true;
        body.held = [Some(Held::Pickaxe); 2];
        let swing = smooth(span(t, 145.2, 145.5)) * (1.0 - smooth(span(t, 145.5, 145.8)));
        let up = arm([0.1, 0.25, -0.05], [-0.15, 0.45, -0.1], FIST);
        let down = arm([0.05, -0.1, -0.25], [-0.15, -0.05, -0.5], FIST);
        let a = up.mix(down, swing);
        let (re, rh, rg) = a.mirrored();
        body.arms_from([(re, rh), (a.e, a.h)]);
        body.grips = [rg, a.g];
    }
    // Darius flushes as he pounds.
    let mut who: Who = who;
    if k == 1 {
        let hot = span(t, 120.5, 121.5) * (1.0 - span(t, 122.5, 124.0));
        who.skin = [236, (170.0 - 30.0 * hot) as u8, (146.0 - 26.0 * hot) as u8];
    }
    let m = Mover { at: pose.at, facing: pose.facing, tip: 0.0, list: 0.0 };
    add_person(&who, &body, PREACHERS_ID + k as u16, &m, 1.0, false, out);
}
