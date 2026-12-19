//! The shots: the box's 28 (A01-A28) and the arena's 34 (B01-B34), each
//! a camera move between poses over its time, with where its words go and what it does to the finished picture. On a taskbar's
//! set a shot marked `set: false` is skipped and the one before it runs on, its move held at its end.

use super::super::Place;
use super::{ms, smooth, span};
use pms_draw::solid::{Cam, V3, add, lerp, mul};
use crate::money::mograph::{ease_back, ease_expo, ease_out};
use std::f32::consts::{FRAC_PI_2, PI};

/// A camera's pose: where it is, where it looks, its field of view up and down (degrees), and its roll (radians, clockwise).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Pose {
    pub eye: V3,
    pub at: V3,
    pub fov: f32,
    pub roll: f32,
}

const fn pose(eye: V3, at: V3, fov: f32) -> Pose {
    Pose { eye, at, fov, roll: 0.0 }
}

const fn dutch(eye: V3, at: V3, fov: f32, roll: f32) -> Pose {
    Pose { eye, at, fov, roll }
}

/// How a move gets from one end to the other: slow in and out, steadily, fast then settling, past the end and back (a jib's
/// landing), a crash zoom's rush, or faster and faster (a whip tilt).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    Smooth,
    Linear,
    Out,
    Back,
    Expo,
    In,
}

impl Way {
    fn of(self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Way::Smooth => smooth(t),
            Way::Linear => t,
            Way::Out => ease_out(t),
            Way::Back => ease_back(t),
            Way::Expo => ease_expo(t),
            Way::In => t * t,
        }
    }
}

/// How a shot's camera moves.
#[derive(Clone, Copy, Debug)]
enum Move {
    Hold(Pose),
    /// From one pose to the other over the shot (or its first `long` ms, if not 0).
    Line(Pose, Pose, Way, i64),
    /// Round `mid` at `r` metres, from azimuth `a.0` to `a.1` (0 in front of it, toward -z; + toward +x), the eye rising from
    /// `y.0` to `y.1`.
    Orbit { mid: V3, r: f32, a: (f32, f32), y: (f32, f32), fov: f32 },
    /// Straight down from `eye`, the picture's top turning from `turn.0` to `turn.1` (0 upstage, pi the house).
    Down { eye: V3, turn: (f32, f32), fov: f32 },
    /// A dolly zoom: the eye from `d.0` to `d.1` metres in front of `at`, its field of view keeping `tall` metres at `at`.
    Vertigo { at: V3, d: (f32, f32), tall: f32 },
    /// A camera a beat, dealt from `DECK`, looking at his head.
    Dealt,
    /// Hand-held, walked round `mid` at `r` metres from azimuth `a.0` to `a.1`: a step's rise and fall, a drift, a roll.
    OnFoot { mid: V3, r: f32, a: (f32, f32), fov: f32 },
}

/// A snap inside a shot: `at` ms in, to `to` over `long` ms, the way `way` goes; back at `back` ms in, if it goes back; its
/// progress in thirds, if it `stutters` (a record scratched back).
#[derive(Clone, Copy, Debug)]
struct Snap {
    to: Pose,
    at: i64,
    long: i64,
    back: Option<i64>,
    way: Way,
    stutter: bool,
}

/// Where a shot wants its words: at the bottom, at the top, on the censor bar (centred on where the bar is in the picture), or
/// none.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Words {
    Bottom,
    Top,
    Bar,
    None,
}

/// What a shot does to the finished picture, besides its camera.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(in crate::money) struct Fx {
    /// A jolt of the whole picture (mograph's `shake`, 2u over 140 ms): how long ago it started, if it's going.
    pub shake: Option<i64>,
    /// A whip pan's smear (mograph's `whip`: how hard, 0 to 1, and which way, -1 or 1).
    pub whip: (f32, i32),
    /// A whip tilt's smear down the picture, 0 to 1.
    pub tilt: f32,
    /// The picture washed toward white (mograph's `flash`), 0 to 1.
    pub white: f32,
    /// A fisheye lens's bend (solid's `Effect::Lens` k), 0 none.
    pub lens: f32,
    /// Fog for depth (solid's `Effect::Fog` thickness), 0 none.
    pub fog: f32,
    /// The camera's matrix gone wrong: its picture sheared this much (A25's fault on the beat's 1).
    pub shear: f32,
    /// The call's block glitch, tiles a step out of place (A25's fault on the 2).
    pub blocks: bool,
    /// The Monte Carlo grain over the picture: its samples a pixel (0, none).
    pub spp: u32,
    /// The whole shot drawn in one depth pass with the set (a wall or the deck's edge in front of somebody, the fisheye).
    pub all: bool,
}

#[derive(Clone, Copy, Debug)]
struct Shot {
    from: i64,
    to: i64,
    how: Move,
    snap: Option<Snap>,
    words: Words,
    set: bool,
}

const fn shot(from: f32, to: f32, how: Move, words: Words) -> Shot {
    Shot { from: ms(from), to: ms(to), how, snap: None, words, set: true }
}

const fn snapped(from: f32, to: f32, how: Move, snap: Snap, words: Words) -> Shot {
    Shot { from: ms(from), to: ms(to), how, snap: Some(snap), words, set: true }
}

const fn not_on_sets(s: Shot) -> Shot {
    Shot { set: false, ..s }
}

const fn snap(to: Pose, at: i64, long: i64, back: Option<i64>, way: Way) -> Snap {
    Snap { to, at, long, back, way, stutter: false }
}

/// Cornell's own camera (A02, and B30's callback): 35 mm on a 25 mm gate.
const CORNELL: Pose = pose([0.0, 2.73, -8.0], [0.0, 2.73, 0.0], 39.3);

/// Where the box's last shot is at the turn, which the arena's first carries on from.
pub(super) const HANDOFF: Pose = pose([0.0, 4.6, -9.0], [0.0, 1.8, 2.75], 52.0);

/// The fisheye's camera (A21), held through A22's whip.
const FISHEYE: Pose = pose([-1.0, 1.65, 0.5], [-1.35, 1.7, 1.15], 80.0);

/// B01a's end, held through B01b and swooped from in B01c.
const FELL: Pose = pose([0.0, 4.83, -9.5], [0.0, 3.0, 4.0], 54.0);

/// P&D's own camera out in the house (B10, B11, B21, B25), and the deacon's close-up from the pit (B13, B32).
const HOUSE: Pose = pose([0.0, 1.8, -6.9], [0.0, 1.9, 1.0], 60.0);
const DEACON: Pose = pose([-0.35, 0.45, -0.85], [0.0, 0.85, 0.25], 40.0);

/// Where the camera tracks Darius's face up on his lift, and Jetsung's at the decks.
const DARIUS_UP: V3 = [4.15, 2.15, 1.22];
const HIM_AT_DECKS: V3 = [0.0, 1.5, 2.0];

/// The middle of the censor bar over Lena's eyes on the red wall (A14).
pub(super) const CENSOR_BAR: V3 = [-2.74, 3.25, 1.6];

/// A16's cameras, each looking at his head where the deck's dealt (`DEALT_AT`): eye, fov, roll.
const DECK: [(V3, f32, f32); 12] = [
    ([0.0, 0.3, -1.2], 60.0, 0.0),
    ([-2.3, 2.5, 0.2], 40.0, -0.2),
    ([2.3, 1.0, 0.2], 50.0, 0.25),
    ([0.0, 5.2, 0.9], 45.0, 0.0),
    ([-1.0, 1.7, -0.2], 30.0, 0.0),
    ([1.2, 1.9, -0.5], 28.0, 0.1),
    ([0.0, 1.7, -4.0], 12.0, 0.0),
    ([-2.4, 0.4, 0.9], 55.0, 0.0),
    ([2.4, 3.5, 2.6], 48.0, 0.0),
    ([-0.75, 1.2, 2.3], 45.0, 0.0),
    ([-1.6, 0.15, 0.0], 70.0, -0.3),
    ([1.0, 2.6, -1.8], 35.0, 0.35),
];
const DEALT_AT: V3 = [0.0, 1.7, 0.7];

use Words::{Bar, Bottom, Top};

/// Every shot, in order, from 0 to 152 s.
const SHOTS: [Shot; 65] = [
    // The cold open: Cornell's camera, dark; the light coming on; the walk in through the open front.
    shot(0.0, 2.0, Move::Hold(CORNELL), Words::None),
    shot(2.0, 4.0, Move::Hold(CORNELL), Words::None),
    shot(4.0, 8.0, Move::Line(CORNELL, pose([-0.5, 1.6, -2.4], [-0.75, 1.1, 1.2], 42.0), Way::Smooth, 0), Bottom),
    // Verse 1.
    shot(8.0, 12.0, Move::Line(pose([-0.6, 1.65, -6.5], [-0.75, 1.5, 1.2], 13.0), pose([-0.62, 1.65, -6.2], [-0.75, 1.5, 1.2], 11.0), Way::Linear, 0), Bottom),
    shot(12.0, 16.0, Move::Line(pose([0.0, 5.3, 2.75], [-0.75, 1.7, 1.2], 36.0), dutch([0.0, 4.7, 2.55], [-0.75, 1.7, 1.2], 36.0, 0.35), Way::Smooth, 0), Bottom),
    shot(16.0, 20.0, Move::Line(pose([1.45, 2.05, 1.1], [-0.75, 1.65, 1.25], 52.0), pose([1.25, 2.0, 1.12], [-0.75, 1.65, 1.25], 52.0), Way::Smooth, 0), Top),
    shot(20.0, 24.0, Move::OnFoot { mid: [-0.75, 1.55, 1.2], r: 0.0, a: (0.0, 0.0), fov: 62.0 }, Bottom),
    snapped(24.0, 28.0, Move::Hold(pose([1.5, 1.85, -1.0], [1.15, 1.62, 3.75], 26.0)), snap(pose([1.5, 1.85, -1.0], [1.15, 1.62, 3.75], 10.0), 2000, 150, None, Way::Expo), Bottom),
    shot(28.0, 32.0, Move::Line(pose([-2.2, 1.15, -2.4], [-2.2, 0.85, 0.6], 42.0), pose([2.2, 1.15, -2.4], [2.2, 0.85, 0.6], 42.0), Way::Linear, 0), Bottom),
    // Hook 1.
    snapped(32.0, 36.0, Move::Hold(pose([0.0, 2.0, -8.6], [0.0, 2.0, 2.75], 45.0)), snap(pose([0.0, 2.0, -8.6], [0.0, 1.65, 0.7], 8.0), 1500, 150, None, Way::Expo), Bottom),
    shot(36.0, 40.0, Move::Line(pose([-2.5, 1.05, -1.3], [-1.9, 1.15, 0.5], 46.0), pose([2.5, 1.05, -1.3], [3.1, 1.15, 0.5], 46.0), Way::Linear, 0), Bottom),
    shot(40.0, 44.0, Move::Line(pose([0.0, 0.5, -1.6], [0.0, 1.45, 0.7], 50.0), pose([0.0, 4.9, -2.6], [0.0, 0.6, 1.2], 56.0), Way::Smooth, 0), Bottom),
    shot(44.0, 48.0, Move::Hold(pose([2.25, 4.6, 5.0], [-0.2, 0.9, -1.2], 62.0)), Bottom),
    // Verse 2.
    snapped(48.0, 52.0, Move::Hold(pose([2.3, 1.75, -2.3], [-0.75, 1.55, 1.2], 30.0)), snap(pose([2.3, 1.75, -2.3], CENSOR_BAR, 2.7), 2000, 150, Some(3500), Way::Expo), Bar),
    shot(52.0, 56.0, Move::Line(dutch([0.0, 1.72, -0.3], [0.0, 1.66, 0.7], 34.0, 0.12), dutch([0.0, 1.72, -0.1], [0.0, 1.66, 0.7], 34.0, 0.12), Way::Smooth, 0), Bottom),
    shot(56.0, 60.0, Move::Dealt, Bottom),
    shot(60.0, 64.0, Move::OnFoot { mid: [0.0, 1.5, 0.7], r: 1.6, a: (-70.0, 70.0), fov: 52.0 }, Bottom),
    shot(64.0, 68.0, Move::Line(pose([-1.35, 1.72, 0.55], [2.32, 1.55, 2.13], 50.0), pose([-1.05, 1.72, 0.5], [2.45, 1.55, 2.3], 50.0), Way::Smooth, 0), Bottom),
    snapped(
        68.0,
        72.0,
        Move::Line(pose([-0.75, 1.0, -0.9], [-0.75, 1.75, 1.2], 40.0), pose([-0.75, 1.05, -0.4], [-0.75, 1.75, 1.2], 40.0), Way::Smooth, 0),
        snap(pose([-0.75, 1.05, -0.4], [0.0, 5.49, 2.75], 40.0), 3500, 350, None, Way::In),
        Bottom,
    ),
    // Hook 2.
    shot(72.0, 76.0, Move::Down { eye: [-1.4, 5.25, 1.25], turn: (0.0, FRAC_PI_2), fov: 60.0 }, Bottom),
    shot(76.0, 78.0, Move::Hold(FISHEYE), Bottom),
    not_on_sets(snapped(78.0, 80.0, Move::Hold(FISHEYE), snap(pose([-1.0, 1.65, 0.5], [-0.45, 1.6, 0.95], 80.0), 0, 250, None, Way::Expo), Bottom)),
    shot(80.0, 84.0, Move::Orbit { mid: [-1.4, 1.5, 1.25], r: 3.1, a: (-40.0, 55.0), y: (1.4, 2.2), fov: 40.0 }, Bottom),
    shot(84.0, 88.0, Move::Line(pose([-0.6, 2.2, -4.2], [-1.2, 1.6, 1.25], 46.0), pose([0.0, 9.5, -24.0], [0.0, 2.75, 2.75], 30.0), Way::Out, 0), Bottom),
    // The bridge.
    shot(88.0, 92.0, Move::Line(pose([0.4, 1.6, -2.8], [0.0, 1.35, 0.7], 44.0), dutch([0.2, 1.55, -2.2], [0.0, 1.35, 0.7], 44.0, 0.35), Way::Linear, 0), Bottom),
    shot(92.0, 94.0, Move::Hold(pose([-0.5, 0.5, 2.2], [0.3, 1.4, -5.0], 58.0)), Top),
    shot(94.0, 98.0, Move::Vertigo { at: [0.0, 1.5, 0.7], d: (4.5, 1.1), tall: 1.2 }, Bottom),
    shot(98.0, 100.0, Move::Line(pose([0.0, 3.2, -6.0], [0.0, 2.2, 2.75], 52.0), HANDOFF, Way::Linear, 0), Bottom),
    // The drop.
    shot(100.0, 101.0, Move::Line(HANDOFF, FELL, Way::Out, 0), Bottom),
    shot(101.0, 102.0, Move::Hold(FELL), Bottom),
    shot(102.0, 104.0, Move::Line(FELL, pose([1.2, 0.9, -4.3], [0.0, 3.0, 4.0], 56.0), Way::Back, 0), Bottom),
    shot(104.0, 106.0, Move::Line(pose([0.0, 3.3, 3.75], [-0.3, -2.6, -8.0], 62.0), pose([0.0, 3.0, 3.45], [-0.3, -2.6, -8.0], 62.0), Way::Linear, 0), Bottom),
    shot(106.0, 107.0, Move::Down { eye: [0.0, 2.86, 1.55], turn: (PI, PI + 0.35), fov: 40.0 }, Bottom),
    shot(107.0, 108.0, Move::Hold(pose([-1.45, 0.95, 1.2], [-1.2, 0.9, 2.0], 38.0)), Bottom),
    shot(108.0, 110.0, Move::Line(dutch([0.25, 1.0, 1.08], [0.0, 2.3, 4.0], 44.0, -0.05), dutch([0.12, 0.97, 1.12], [0.0, 2.3, 4.0], 40.0, -0.05), Way::Smooth, 0), Bottom),
    shot(110.0, 111.0, Move::Line(pose([3.0, 0.42, 0.35], [-4.0, 0.4, 0.9], 30.0), pose([2.7, 0.42, 0.4], [-4.0, 0.4, 0.9], 30.0), Way::Linear, 0), Bottom),
    snapped(111.0, 112.0, Move::Hold(pose([1.6, 3.4, 0.6], [1.0, -0.4, -4.0], 40.0)), snap(pose([1.6, 3.4, 0.6], [3.5, -0.25, -1.4], 9.0), 250, 150, None, Way::Expo), Bottom),
    shot(112.0, 114.0, Move::Line(pose([-2.6, -0.15, -2.6], [-4.15, 0.6, 1.2], 34.0), pose([-2.6, -0.15, -2.6], [-4.15, 2.3, 1.2], 34.0), Way::Smooth, 1500), Bottom),
    snapped(114.0, 115.5, Move::Hold(dutch([2.6, 0.0, -2.6], [4.15, 1.95, 1.2], 30.0, -0.2)), snap(dutch([2.6, 0.0, -2.6], [0.0, 1.5, 2.0], 30.0, -0.2), 1350, 150, None, Way::Expo), Bottom),
    shot(115.5, 116.0, Move::Hold(HOUSE), Bottom),
    // The sermon.
    shot(116.0, 118.0, Move::Line(HOUSE, pose([0.0, 1.8, -6.9], [-4.1, 2.65, 1.2], 9.0), Way::Smooth, 0), Bottom),
    shot(118.0, 119.5, Move::Line(pose([-5.7, 3.3, 2.9], [-1.0, -0.6, -5.0], 50.0), pose([-5.5, 3.2, 2.7], [-1.0, -0.6, -5.0], 50.0), Way::Linear, 0), Bottom),
    shot(119.5, 120.0, Move::Hold(DEACON), Bottom),
    snapped(120.0, 122.0, Move::Hold(dutch([3.4, 1.45, -0.3], [3.95, 1.82, 0.5], 40.0, -0.12)), snap(dutch([3.4, 1.45, -0.3], DARIUS_UP, 40.0, -0.12), 1500, 200, None, Way::Expo), Bottom),
    shot(122.0, 124.0, Move::Down { eye: [3.8, 6.4, 0.2], turn: (0.0, 0.12), fov: 46.0 }, Bottom),
    shot(124.0, 126.0, Move::Line(pose([-4.2, 0.6, -0.5], [-1.6, -0.2, -1.6], 46.0), pose([-1.4, 0.6, -0.5], [1.2, -0.2, -1.6], 46.0), Way::Linear, 0), Bottom),
    shot(126.0, 127.5, Move::Line(pose([1.5, 2.9, -11.6], [-1.0, 1.0, 1.0], 46.0), pose([1.4, 2.8, -11.0], [-1.0, 1.0, 1.0], 46.0), Way::Linear, 0), Bottom),
    shot(127.5, 128.0, Move::Hold(pose([-2.6, 1.6, -5.8], [-4.1, 2.4, 1.2], 11.0)), Bottom),
    shot(128.0, 130.0, Move::Hold(pose([2.6, -0.1, -3.6], [3.95, 2.1, 0.9], 56.0)), Bottom),
    shot(130.0, 132.0, Move::Hold(pose([3.2, 0.12, 0.45], [-1.5, 0.45, 0.85], 44.0)), Bottom),
    snapped(132.0, 133.5, Move::Hold(pose([0.0, 1.8, -6.9], [-4.15, 2.2, 1.2], 13.0)), snap(pose([0.0, 1.8, -6.9], DARIUS_UP, 13.0), 1000, 150, None, Way::Expo), Bottom),
    Shot {
        from: 133_500,
        to: 134_000,
        how: Move::Hold(pose([0.0, 1.8, -6.9], DARIUS_UP, 13.0)),
        snap: Some(Snap { to: pose([0.0, 1.8, -6.9], HIM_AT_DECKS, 13.0), at: 0, long: 250, back: None, way: Way::Expo, stutter: true }),
        words: Bottom,
        set: true,
    },
    shot(134.0, 136.0, Move::Line(pose([0.0, 1.0, -0.9], [0.0, 1.5, 1.0], 50.0), pose([0.0, 1.05, -0.6], [0.0, 1.5, 1.0], 50.0), Way::Smooth, 0), Bottom),
    shot(136.0, 137.0, Move::Down { eye: [0.0, 9.0, -5.6], turn: (0.0, 0.0), fov: 62.0 }, Bottom),
    shot(137.0, 138.0, Move::Hold(pose([-1.75, 0.45, -0.7], [-1.75, -0.25, -1.45], 56.0)), Bottom),
    shot(138.0, 139.75, Move::Hold(HOUSE), Bottom),
    shot(139.75, 140.0, Move::Down { eye: [4.0, 2.6, 0.9], turn: (0.0, 0.0), fov: 50.0 }, Bottom),
    // The finale.
    shot(140.0, 142.0, Move::Line(pose([2.4, 3.2, -11.5], [0.2, 0.9, 0.7], 18.0), pose([2.4, 4.2, -11.5], [0.2, 1.0, 0.7], 18.0), Way::Smooth, 0), Bottom),
    shot(142.0, 144.0, Move::Line(pose([-1.6, 0.9, -0.4], [-2.5, 0.9, 0.8], 44.0), pose([-1.75, 0.85, -0.55], [-2.5, 0.9, 0.8], 44.0), Way::Linear, 0), Bottom),
    shot(144.0, 146.0, Move::Line(pose([0.0, 3.8, -12.5], [0.0, 2.6, 2.0], 48.0), pose([0.0, 3.8, -12.5], [0.0, 2.6, 2.0], 44.0), Way::Linear, 0), Bottom),
    shot(146.0, 148.0, Move::Hold(CORNELL), Bottom),
    shot(148.0, 149.0, Move::Line(pose([0.0, 4.0, 4.4], [0.0, 4.0, 8.0], 40.0), pose([0.0, 4.0, 4.4], [0.0, 4.0, 8.0], 34.0), Way::Out, 0), Bottom),
    shot(149.0, 149.5, Move::Hold(DEACON), Bottom),
    shot(149.5, 151.0, Move::Line(pose([0.0, 0.59, -0.5], [0.0, 1.65, 2.0], 16.0), pose([0.0, 0.59, -0.5], [0.0, 1.65, 2.0], 7.0), Way::Linear, 0), Words::None),
    shot(151.0, 152.0, Move::Hold(pose([-3.0, 0.6, -0.5], [-3.5, -0.25, -1.4], 40.0)), Words::None),
];

/// The camera at a moment, and what goes with it.
pub(super) struct Taken {
    pub cam: Cam,
    pub eye: V3,
    pub words: Place,
    pub fx: Fx,
}

/// Which shot is up at `s`, on a set or not: its index.
pub(super) fn which(s: i64, fine: bool) -> usize {
    let mut i = SHOTS.iter().rposition(|k| k.from <= s).unwrap_or(0);
    if !fine {
        while i > 0 && !SHOTS[i].set {
            i -= 1;
        }
    }
    i
}

/// When each shot starts, in ms: for the tests.
#[cfg(test)]
pub(super) fn cuts() -> Vec<i64> {
    SHOTS.iter().map(|k| k.from).collect()
}

/// The camera at `s` for a picture `w` by `h`.
pub(super) fn camera(s: i64, seed: u32, w: usize, h: usize, fine: bool) -> Taken {
    let i = which(s, fine);
    let k = &SHOTS[i];
    // A shot held on a set runs on past its end: clamped there.
    let end = SHOTS.get(i + 1).map_or(super::LONG, |n| n.from);
    let local = (s - k.from).min(k.to - k.from).min(end - k.from);
    let mut p = posed(k, local, s, seed, fine);
    let mut fx = Fx::default();
    if let Some(snap) = k.snap {
        let go = span(local as f32, snap.at as f32, (snap.at + snap.long) as f32);
        let mut q = snap.way.of(go);
        if snap.stutter {
            q = (go * 3.0).floor() / 3.0;
            q = snap.way.of(q);
        }
        if let Some(back) = snap.back {
            q *= 1.0 - Way::Expo.of(span(local as f32, back as f32, (back + snap.long) as f32));
        }
        p = mixed(p, snap.to, q);
    }
    effects(i, local, s, fine, &mut p, &mut fx);
    let Pose { eye, at, fov, roll } = p;
    let cam = match k.how {
        Move::Down { turn, .. } => {
            let t = turn.0 + (turn.1 - turn.0) * span(local as f32, 0.0, (k.to - k.from) as f32);
            Cam::up(eye, add(eye, [0.0, -1.0, 0.0]), [t.sin(), 0.0, t.cos()], fov, w, h)
        }
        _ => Cam::new(eye, at, fov, w, h),
    };
    let cam = if roll != 0.0 { cam.rolled(roll) } else { cam };
    let words = match k.words {
        Words::Bottom => Place::Bottom,
        Words::Top => Place::Top,
        Words::None => Place::Hidden,
        Words::Bar => {
            let snapped = k.snap.is_some_and(|snap| (snap.at + snap.long / 2..snap.back.unwrap_or(i64::MAX)).contains(&local));
            if snapped {
                let q = cam.screen(CENSOR_BAR);
                if q[2] > 0.0 { Place::At((q[1] / h as f32).clamp(0.1, 0.9)) } else { Place::Bottom }
            } else {
                Place::Bottom
            }
        }
    };
    Taken { cam, eye, words, fx }
}

/// Part of the way from one pose to another (the field of view as a zoom lens moves, in its logarithm).
fn mixed(a: Pose, b: Pose, k: f32) -> Pose {
    Pose { eye: lerp(a.eye, b.eye, k), at: lerp(a.at, b.at, k), fov: (a.fov.ln() + (b.fov.ln() - a.fov.ln()) * k).exp(), roll: a.roll + (b.roll - a.roll) * k }
}

/// Shot `k`'s pose `local` ms in (`s` in the song).
fn posed(k: &Shot, local: i64, s: i64, seed: u32, fine: bool) -> Pose {
    let long = (k.to - k.from) as f32;
    let t = local as f32 / long.max(1.0);
    match k.how {
        Move::Hold(p) => p,
        Move::Line(a, b, way, part) => {
            let t = if part > 0 { span(local as f32, 0.0, part as f32) } else { t };
            mixed(a, b, way.of(t))
        }
        Move::Orbit { mid, r, a, y, fov } => {
            let az = (a.0 + (a.1 - a.0) * t).to_radians();
            let eye = [mid[0] + r * az.sin(), y.0 + (y.1 - y.0) * t, mid[2] - r * az.cos()];
            pose(eye, mid, fov)
        }
        Move::Down { eye, fov, .. } => pose(eye, add(eye, [0.0, -1.0, 0.0]), fov),
        Move::Vertigo { at, d, tall } => {
            let d = d.0 + (d.1 - d.0) * smooth(t);
            pose([at[0], at[1], at[2] - d], at, 2.0 * (tall / (2.0 * d)).atan().to_degrees())
        }
        Move::Dealt => {
            // A new camera on every beat, eight of the twelve, dealt afresh each loop; on a set, every other beat.
            let beat = (local / super::BEAT).clamp(0, 7) as usize;
            let beat = if fine { beat } else { beat & !1 };
            let hand = crate::money::calls::hand(DECK.len(), seed ^ 0x4d43, 0, 8);
            let (eye, fov, roll) = DECK[hand[beat]];
            dutch(eye, DEALT_AT, fov, roll)
        }
        Move::OnFoot { mid, r, a, fov } => {
            // A step every 600 ms: the eye bobbing 2 cm and swaying a little, the picture rolling with it; drifting.
            let step = s as f32 / 600.0 * std::f32::consts::TAU;
            let drift = [0.02 * (s as f32 / 1700.0).sin(), 0.012 * (s as f32 / 1300.0).cos(), 0.0];
            if r == 0.0 {
                // A07: held on the floor, only the drift, halved.
                return pose(add([0.4, 0.22, 0.3], mul(drift, 0.5)), mid, fov);
            }
            let az = (a.0 + (a.1 - a.0) * t).to_radians();
            let eye = [mid[0] + r * az.sin(), 1.55 + 0.02 * step.sin().abs(), mid[2] - r * az.cos()];
            dutch(add(eye, drift), [mid[0], mid[1] + 0.15, mid[2]], fov, 0.03 * (step * 0.5).sin())
        }
    }
}

/// What shot `i` does besides moving, `local` ms in: shakes on its beats, whips, flashes, the fisheye, the bridge's faults, the
/// grain; some of it changes the pose itself (A10's tremble, A13's drift, A25's faults).
fn effects(i: usize, local: i64, s: i64, fine: bool, p: &mut Pose, fx: &mut Fx) {
    let jolt = |at: i64| (at..at + 140).contains(&s).then_some(s - at);
    match SHOTS[i].from {
        // A10: the hook's jolt on 32.0; after the snap zoom, a long lens's tremble.
        32_000 => {
            fx.shake = jolt(32_000);
            if local > 1650 {
                let k = (s as f32 / 37.0).sin() * 0.03_f32.to_radians();
                p.at = add(p.at, [9.3 * k, 9.3 * (s as f32 / 53.0).cos() * 0.03_f32.to_radians(), 0.0]);
            }
        }
        // A13: a security camera's drift.
        44_000 => p.at = add(p.at, [0.02 * (s as f32 / 900.0).sin(), 0.02 * (s as f32 / 1100.0).cos(), 0.0]),
        // A16: the grain falls sample by sample.
        56_000 => fx.spp = 1 << ((local / super::BEAT).clamp(0, 7) as u32),
        // A19: the whip tilt into the light, smeared down the picture; white as it lands.
        68_000 => {
            fx.tilt = span(local as f32, 3500.0, 3850.0) * (1.0 - span(local as f32, 3850.0, 3900.0));
            fx.white = span(local as f32, 3800.0, 3850.0);
        }
        // A21, A22: the fisheye, a little shake; A22's whip pan.
        76_000 => {
            fx.lens = 0.6;
            fx.all = true;
            p.eye = add(p.eye, [0.006 * (s as f32 / 70.0).sin(), 0.006 * (s as f32 / 90.0).cos(), 0.0]);
        }
        78_000 => {
            fx.lens = 0.6;
            fx.all = true;
            fx.whip = ((1.0 - span(local as f32, 0.0, 400.0)) * span(local as f32, 0.0, 60.0), 1);
        }
        // A23: the orbit has the red wall in front of somebody.
        80_000 => fx.all = true,
        // A25: the camera's own matrix going wrong, a fault on every beat for a frame or so.
        88_000 => {
            let in_beat = local % super::BEAT;
            let beat = (local / super::BEAT) % 4;
            let on = in_beat < 100;
            match beat {
                0 if on => fx.shear = 0.15,
                1 if on => fx.blocks = true,
                2 if in_beat < 50 => p.fov = 70.0,
                3 if in_beat < 50 => p.roll += 0.2,
                _ => {}
            }
        }
        // A28: the cracks, each with a jolt.
        98_000 => fx.shake = [98_000, 98_500, 99_000, 99_500].into_iter().find_map(jolt),
        // B01: the flash at the turn; the walls landing; the crowd landing.
        100_000 => fx.white = white_flash(s - 100_000),
        101_000 => fx.shake = jolt(100_500).or(jolt(101_500)),
        102_000 => fx.shake = jolt(102_000),
        // B09: the binder's slam; the whip out.
        114_000 => {
            fx.shake = jolt(115_000);
            fx.whip = (0.9 * span(local as f32, 1350.0, 1500.0), -1);
        }
        // B10: the whip's smear settling.
        115_500 => fx.whip = (0.9 * (1.0 - span(local as f32, 0.0, 100.0)), -1),
        // B13 and B32: the deck's edge in front of the deacon's feet.
        119_500 | 149_000 => fx.all = true,
        // B14: the pounds.
        120_000 => fx.shake = jolt(121_000).or(jolt(121_500)),
        // B16: depth.
        124_000 => fx.fog = 0.08,
        // B20: the deacon beyond the apron's edge.
        130_000 => fx.all = true,
        // B21: the whips, the second one running backwards.
        132_000 => fx.whip = (0.9 * span(local as f32, 1000.0, 1150.0) * (1.0 - span(local as f32, 1150.0, 1450.0)), 1),
        133_500 => fx.whip = (0.9 * (1.0 - span(local as f32, 0.0, 300.0)), -1),
        // B24: the row behind them goes soft.
        137_000 => {
            fx.fog = 0.18;
            fx.all = true;
        }
        // B26: down the shaft, the gate slammed on 140.0.
        139_750 => fx.all = true,
        140_000 => fx.shake = jolt(140_000),
        _ => {}
    }
    if !fine {
        // On a set: no grain, no blocks.
        fx.spp = 0;
        fx.blocks = false;
    }
}

/// The turn's flash: white 0.85, then 0.35, then gone.
fn white_flash(ms: i64) -> f32 {
    match ms {
        0..50 => 0.85,
        50..100 => 0.35,
        _ => 0.0,
    }
}
