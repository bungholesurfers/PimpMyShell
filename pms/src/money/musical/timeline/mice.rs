//! The mice: the stage's (the chorus line, the deacon with the mic, the conductor in the pit, the bassist, the organ mouse, the
//! two hype mice by the booth, the ushers, the two volunteers the preachers heal) and the crowd in the house, posed from the mice's
//! arm poses and moves, each crowd mouse at its own phase and size. In the dark before the turn only the crowd is there, its eyes
//! shut, opening a row a beat; everybody else comes with the walls' fall.

use super::super::cast::{FUR, rest};
use super::super::{Detail, Grip, Leg, Mouse, Prop, Squeak};
use super::{Ease, Mix, Voice, bb, beats, dice, facing, groove, mouth, smooth, span, track};
use pms_draw::solid::{V3, add, lerp, sub};
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use Ease::{Glide, Hit, Over, Snap};

/// A mouse's arm pose: where its left hand goes on a standing mouse, the way its elbow bends, its grip (the right arm's the same
/// mirrored).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Paw {
    h: V3,
    p: V3,
    g: Grip,
}

const fn paw(h: V3, p: V3, g: Grip) -> Paw {
    Paw { h, p, g }
}

impl Mix for Paw {
    fn mix(self, to: Paw, k: f32) -> Paw {
        Paw { h: lerp(self.h, to.h, k), p: lerp(self.p, to.p, k), g: if k < 0.5 { self.g } else { to.g } }
    }
}

impl Mix for [Paw; 2] {
    fn mix(self, to: [Paw; 2], k: f32) -> [Paw; 2] {
        [self[0].mix(to[0], k), self[1].mix(to[1], k)]
    }
}

impl Paw {
    const fn up(self, by: V3) -> Paw {
        Paw { h: [self.h[0] + by[0], self.h[1] + by[1], self.h[2] + by[2]], ..self }
    }
}

/// The left shoulder of a standing mouse.
const SHOULDER: V3 = [0.22, 0.60, 0.0];

/// `arms` (left, right) as a mouse's: each hand from its shoulder, and its pole.
fn arms_of(q: &mut Squeak, arms: [Paw; 2]) {
    let [l, r] = arms;
    q.arms = [(sub(l.h, SHOULDER), l.p), ([-(r.h[0] - SHOULDER[0]), r.h[1] - SHOULDER[1], r.h[2]], [-r.p[0], r.p[1], r.p[2]])];
    let flip = |g: Grip| match g {
        Grip::Palm(w) => Grip::Palm([-w[0], w[1], w[2]]),
        g => g,
    };
    q.grips = [l.g, flip(r.g)];
}

const OPEN: Grip = Grip::Open;
const FIST: Grip = Grip::Fist;
const POINT: Grip = Grip::Point;
const FLAT: Grip = Grip::Palm([0.0, -1.0, 0.0]);
const STOP: Grip = Grip::Palm([0.0, 0.0, -1.0]);
const DOWNISH: V3 = [0.6, -1.0, 0.0];

// The mice's arm poses, as the left arm has them; right-only poses mirrored into it.
const REST: Paw = paw([0.27, 0.28, -0.03], [1.0, 0.0, 0.6], OPEN);
const HIPS: Paw = paw([0.30, 0.38, 0.0], [1.0, 0.2, 0.3], FIST);
const UP: Paw = paw([0.36, 0.93, -0.06], [1.0, 0.0, 0.0], FIST);
const UP_OPEN: Paw = paw([0.36, 0.93, -0.06], [1.0, 0.0, 0.0], OPEN);
const BROW: Paw = paw([0.10, 0.94, -0.10], [1.0, 0.4, 0.0], OPEN);
const FIST_MID: Paw = paw([0.30, 0.68, -0.14], [0.7, -1.0, 0.2], FIST);
const MIC: Paw = paw([0.03, 0.64, -0.28], DOWNISH, FIST);
const MIC_LOW: Paw = paw([0.03, 0.52, -0.30], DOWNISH, FIST);
const SAFE_IN: Paw = paw([-0.03, 0.60, -0.28], DOWNISH, FLAT);
const SAFE_OUT: Paw = paw([0.58, 0.62, -0.10], [0.0, -1.0, 0.4], FLAT);
const POINT_AT: Paw = paw([0.24, 0.66, -0.37], DOWNISH, POINT);
const PICK_UP: [Paw; 2] = [paw([0.0, 0.66, -0.20], DOWNISH, FIST), paw([0.30, 0.92, 0.04], [1.0, 0.3, 0.0], FIST)];
const PICK_DOWN: [Paw; 2] = [paw([0.04, 0.54, -0.28], DOWNISH, FIST), paw([0.06, 0.48, -0.30], DOWNISH, FIST)];
const HEADPHONE: Paw = paw([0.24, 0.80, 0.0], [1.0, -0.6, -0.2], OPEN);
const CALL: Paw = paw([0.24, 0.80, 0.0], [1.0, -0.6, -0.2], Grip::Call);
const CLAP: Paw = paw([0.03, 0.66, -0.30], [0.7, -1.0, 0.0], Grip::Palm([-1.0, 0.0, 0.0]));
const JAZZ: Paw = paw([0.40, 0.80, -0.15], [0.5, -1.0, 0.3], STOP);
const LINK: Paw = paw([0.48, 0.64, 0.0], [0.0, -1.0, 0.3], OPEN);
const PLATE: Paw = paw([0.10, 0.56, -0.32], DOWNISH, OPEN);
const HOLDUP: Paw = paw([0.12, 0.92, -0.18], [1.0, 0.0, 0.0], OPEN);
const BRUSH: Paw = paw([-0.14, 0.66, -0.10], [0.5, -1.0, -0.3], OPEN);
const FLICK: Paw = paw([0.48, 0.56, -0.22], [0.0, -1.0, 0.3], OPEN);
const PHONE: Paw = paw([0.16, 0.84, -0.26], DOWNISH, FIST);
const CATCH: Paw = paw([0.20, 0.86, -0.28], DOWNISH, STOP);
const CLASP: Paw = paw([0.03, 0.44, -0.28], [0.6, -1.0, 0.2], OPEN);
const CROSS: Paw = paw([-0.04, 0.54, -0.26], DOWNISH, OPEN);
const NECK: Paw = paw([0.20, 0.93, -0.19], [1.0, -0.4, 0.2], FIST);
const PLUCK_A: Paw = paw([0.31, 0.46, -0.30], DOWNISH, POINT);
const PLUCK_B: Paw = paw([0.20, 0.43, -0.28], DOWNISH, POINT);
const BATON: [Paw; 4] = [
    paw([0.31, 0.54, -0.28], DOWNISH, FIST),
    paw([0.10, 0.62, -0.26], DOWNISH, FIST),
    paw([0.48, 0.62, -0.24], DOWNISH, FIST),
    paw([0.29, 0.84, -0.20], DOWNISH, FIST),
];

const fn both(p: Paw) -> [Paw; 2] {
    [p, p]
}

/// The crowd's rows, as the sets' plan has them: how far out (z), their floor, how many, how far apart; odd rows offset by half.
use pms_livinginabox::musical::CROWD as ROWS;

/// Where crowd mouse `k` of row `r` stands.
pub(super) fn seat(r: usize, k: usize) -> V3 {
    let (z, y, n, apart) = ROWS[r];
    let x = (k as f32 - (f32::from(n) - 1.0) / 2.0) * apart + if r % 2 == 1 { apart / 2.0 } else { 0.0 };
    [x, y, z]
}

/// How many crowd mice there are on a set, and in a picture that's not (a set draws the first six rows).
#[cfg(test)]
pub(super) fn crowd_count(fine: bool) -> usize {
    ROWS.iter().take(if fine { 12 } else { 6 }).map(|r| usize::from(r.2)).sum()
}

/// The crowd's grey furs, and the odd ones' own.
const GREYS: [[u8; 3]; 6] = [[134, 126, 122], [118, 112, 112], [146, 134, 124], [104, 98, 96], [156, 148, 144], [126, 110, 100]];
const LAB: [u8; 3] = [236, 232, 228];
const FIELD: [u8; 3] = [140, 96, 64];
const GOTH: [u8; 3] = [44, 40, 44];

/// The odd ones out, by row and place from camera-left.
#[derive(Clone, Copy, PartialEq)]
enum Odd {
    None,
    Believer,
    Sleeper,
    Stare,
    Phone,
    Tower,
    Big,
    Late,
}

fn odd(r: usize, k: usize) -> Odd {
    match (r, k) {
        (0, 7) => Odd::Believer,
        (0, 12) => Odd::Sleeper,
        (0, 2) => Odd::Late,
        (1, 9) => Odd::Stare,
        (1, 4) => Odd::Phone,
        (2, 10) => Odd::Tower,
        (2, 2) => Odd::Big,
        _ => Odd::None,
    }
}

// --- The crowd's moves, as keys at the crowd's beat -------------------------------------------------------------------------

/// Their arms (left, right).
const X_ARMS: &[(f32, [Paw; 2], Ease)] = &[
    (0.0, both(REST), Snap),
    (bb(51, 1.0), both(UP), Snap),
    (bb(51, 1.5), both(FIST_MID), Hit),
    (bb(51, 2.0), both(UP), Hit),
    (bb(51, 2.5), both(FIST_MID), Hit),
    (bb(51, 3.0), both(UP), Hit),
    (bb(51, 3.5), both(FIST_MID), Hit),
    (bb(51, 4.0), both(UP), Hit),
    (bb(52, 1.0), both(REST), Over(0.5)),
    (bb(52, 4.0), both(UP), Hit),
    (bb(53, 1.0), both(REST), Over(0.5)),
    (bb(54, 1.0), both(CROSS), Over(0.5)),
    (bb(55, 1.0), both(UP), Hit),
    (bb(55, 1.5), both(FIST_MID), Hit),
    (bb(55, 2.0), both(UP), Hit),
    (bb(55, 2.5), both(FIST_MID), Hit),
    (bb(55, 3.0), both(UP), Hit),
    (bb(55, 3.5), both(FIST_MID), Hit),
    (bb(55, 4.0), both(UP), Hit),
    (bb(56, 1.0), both(REST), Over(0.5)),
    (bb(56, 4.0), both(UP), Hit),
    (bb(57, 1.0), both(REST), Over(0.5)),
    (bb(58, 4.0), both(UP), Hit),
    (bb(59, 1.0), both(REST), Over(1.0)),
    (bb(60, 3.0), both(CROSS), Hit),
    (bb(61, 1.0), both(REST), Over(1.0)),
    (bb(62, 1.0), [REST, POINT_AT], Hit),
    (bb(62, 2.0), [REST, POINT_AT.up([0.0, 0.0, -0.04])], Hit),
    (bb(62, 2.25), [REST, POINT_AT], Glide),
    (bb(62, 3.0), [REST, POINT_AT.up([0.0, 0.0, -0.04])], Hit),
    (bb(62, 3.25), [REST, POINT_AT], Glide),
    (bb(62, 4.0), [REST, POINT_AT.up([0.0, 0.1, 0.0])], Hit),
    (bb(63, 1.0), both(REST), Over(1.0)),
    (bb(64, 1.0), both(BROW), Hit),
    (bb(64, 2.0), PICK_UP, Hit),
    (bb(64, 3.0), PICK_DOWN, Hit),
    (bb(64, 4.0), [CALL, REST], Hit),
    (bb(65, 2.0), both(REST), Over(1.0)),
    (bb(66, 1.0), [BRUSH, REST], Over(0.5)),
    (bb(66, 3.0), [FLICK, REST], Hit),
    (bb(67, 1.0), both(REST), Over(1.0)),
    (bb(69, 3.0), [REST, paw([0.2, 0.66, -0.37], DOWNISH, OPEN)], Hit),
    (bb(70, 1.0), [REST, POINT_AT], Hit),
    (bb(71, 1.0), both(REST), Over(1.0)),
    (bb(71, 4.0), both(UP), Hit),
    (bb(72, 2.0), both(CLAP), Hit),
    (bb(72, 3.0), both(UP), Hit),
    (bb(72, 4.0), both(CLAP), Hit),
    (bb(73, 1.0), both(REST), Over(1.0)),
    (bb(73, 3.0), PICK_UP, Hit),
    (bb(73, 4.0), PICK_DOWN, Hit),
    (bb(74, 1.0), [REST, PHONE], Over(1.0)),
    (bb(75, 1.0), both(SAFE_IN), Hit),
    (bb(75, 3.0), both(SAFE_OUT), Hit),
];

/// Their bodies and heads: squashed (1 at rest), nodded, ears, tilted; how much they bob.
const X_BODY: &[(f32, [f32; 5], Ease)] = &[
    (0.0, [1.0, 0.0, 0.0, 0.0, 0.0], Snap),
    (bb(51, 1.0), [1.0, 0.0, 0.3, 0.0, 1.0], Snap),
    (bb(54, 4.0), [1.0, 0.0, 0.0, 0.2, 1.0], Hit),
    (bb(55, 1.0), [1.0, 0.0, 0.3, 0.0, 1.0], Hit),
    (bb(59, 1.0), [1.0, 0.0, 0.0, 0.0, 0.3], Over(1.0)),
    (bb(60, 3.0), [1.0, 0.0, 0.0, 0.0, 0.0], Hit),
    (bb(61, 1.0), [1.0, 0.0, 0.0, 0.0, 0.3], Over(1.0)),
    (bb(64, 3.0), [0.92, 0.0, 0.0, 0.0, 0.3], Hit),
    (bb(64, 3.5), [1.0, 0.0, 0.0, 0.0, 0.3], Over(0.5)),
    (bb(66, 3.0), [1.0, 0.3, 0.0, 0.0, 0.0], Hit),
    (bb(67, 1.0), [1.0, 0.0, 0.0, 0.0, 0.3], Over(1.0)),
    (bb(69, 3.0), [1.0, 0.0, -0.7, 0.15, 0.0], Over(1.0)),
    (bb(70, 1.0), [1.0, 0.0, 0.0, 0.0, 0.3], Over(0.5)),
    (bb(70, 4.0), [1.0, -0.4, 0.0, 0.0, 0.3], Snap),
    (bb(71, 1.0), [1.0, 0.0, 0.0, 0.0, 1.0], Over(1.0)),
    (bb(74, 1.0), [1.0, 0.0, 0.0, 0.0, 0.0], Over(1.0)),
    (bb(75, 3.0), [1.0, 0.0, 0.0, 0.0, 0.0], Hit),
    (bb(75, 4.0), [1.0, -0.4, -1.0, 0.0, 0.0], Over(1.0)),
];

/// The jumps (the chant bars' empty beat 4, and the finale's), and the SI nods (the crowd saying yes).
const JUMPS: [f32; 5] = [bb(51, 4.0), bb(52, 4.0), bb(55, 4.0), bb(56, 4.0), bb(71, 4.0)];
const NODS: [f32; 7] = [bb(52, 1.0), bb(52, 2.0), bb(52, 3.0), bb(56, 1.0), bb(56, 2.0), bb(56, 3.0), bb(57, 4.0)];

/// Who the crowd watches at beat `b`: a point in the stage's space.
fn watched(b: f32) -> V3 {
    const HIM: V3 = [0.0, 1.65, 2.0];
    const SAMUEL: V3 = [-4.15, 2.45, 1.22];
    const DARIUS: V3 = [4.15, 2.15, 1.22];
    const DEACON: V3 = [0.0, 0.9, 0.25];
    const MIDDLE: V3 = [0.0, 1.5, 0.12];
    let t = b / 2.0;
    match t {
        t if t < 112.0 => HIM,
        t if t < 114.0 => SAMUEL,
        t if t < 116.0 => DARIUS,
        t if t < 119.0 => SAMUEL,
        t if t < 120.0 => DEACON,
        t if t < 124.0 => DARIUS,
        t if t < 128.0 => SAMUEL,
        t if t < 130.0 => DARIUS,
        t if t < 132.0 => DEACON,
        t if t < 133.0 => SAMUEL,
        t if t < 134.25 => DARIUS,
        t if t < 139.0 => MIDDLE,
        _ => HIM,
    }
}

/// Where the hatches are, which the HOLE POINT turns everybody to.
const HATCHES: [V3; 2] = [[-4.0, 0.0, 0.9], [4.0, 0.0, 0.9]];

/// An angle brought into -pi..pi.
fn wrapped(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}

/// Somebody's head turned toward `target` from `at`, as far as a neck goes.
fn yaw_to(at: V3, facing_now: f32, target: V3) -> f32 {
    wrapped(facing(at, target) - facing_now).clamp(-1.1, 1.1)
}

/// The BOB groove at `b`: squash, hop, nod, ears, `amp` of it.
fn bob(b: f32, amp: f32) -> [f32; 4] {
    if amp <= 0.0 {
        return [1.0, 0.0, 0.0, 0.0];
    }
    let squash = groove(&[(0.0, 0.89), (0.25, 1.07), (0.6, 1.0), (0.85, 0.98)], 1.0, b);
    let hop = groove(&[(0.0, 0.0), (0.4, 1.0), (0.8, 0.0)], 1.0, b) * 0.055;
    let nod = groove(&[(0.0, -0.12), (0.4, 0.02)], 1.0, b);
    // The ears a little behind the rest of it.
    let ears = groove(&[(0.0, 0.15), (0.15, -0.45), (0.55, 0.3)], 1.0, b);
    [1.0 + (squash - 1.0) * amp, hop * amp, nod * amp, ears * amp]
}

/// A jump's height (0 to 1 of its top), its squash and its ears, at beat `b`: crouched for it, long on its way up and down, flat as it
/// lands and wobbling back to itself; its ears dragged down on the way up, left behind in the air on the way down.
fn jumped(b: f32, jumps: &[f32]) -> (f32, f32, f32) {
    const CROUCH: f32 = 0.2;
    const AIR: f32 = 0.8;
    const WOBBLE: f32 = 0.8;
    for &j in jumps {
        let u = b - j;
        if (-CROUCH..0.0).contains(&u) {
            let k = smooth(1.0 + u / CROUCH);
            return (0.0, 1.0 - 0.24 * k, 0.4 * k);
        }
        if (0.0..AIR).contains(&u) {
            let p = u / AIR;
            return (4.0 * p * (1.0 - p), 1.0 + 0.26 * (1.0 - 2.0 * p).abs(), 2.0 * p - 1.0);
        }
        if (AIR..AIR + WOBBLE).contains(&u) {
            let p = (u - AIR) / WOBBLE;
            let k = (-3.2 * p).exp() * (TAU * 1.25 * p).cos() * (1.0 - p);
            return (0.0, 1.0 - 0.34 * k, k * if p < 0.1 { 1.0 - 20.0 * p } else { -1.0 });
        }
    }
    (0.0, 1.0, 0.0)
}

/// A hop's height `t` of the way through it: up and down, nothing before or after.
fn arc(t: f32) -> f32 {
    if (0.0..1.0).contains(&t) { 4.0 * t * (1.0 - t) } else { 0.0 }
}

/// The crowd surfer: where it's passed along over the crowd's heads at `t` s, between the second and third rows, right to left; over
/// the party after the walls fall, and again over the finale.
fn surfing(t: f32) -> Option<V3> {
    let x = match t {
        t if (104.0..109.6).contains(&t) => 4.2 - 1.6 * (t - 104.0),
        t if (140.0..146.0).contains(&t) => 2.8 - 1.2 * (t - 140.0),
        _ => return None,
    };
    Some([x, ROWS[1].1 + 1.2, (ROWS[1].0 + ROWS[2].0) / 2.0])
}

/// The surfer at beat `b`, on its back at `at`, its head first, kicking, waving, bounced along a push at a time.
fn surfer(at: V3, b: f32, jaw: f32, t: f32) -> Squeak {
    let mut q = rest(add(at, [0.5, 0.07 * (PI * b).sin().abs(), 0.0]), -FRAC_PI_2);
    q.tip = FRAC_PI_2 + 0.12 * (PI * b).sin();
    q.list = 0.12 * (PI * b * 0.5).sin();
    let kick = |by: f32| Leg { swing: 0.5 + 0.6 * (TAU * b + by).sin(), splay: 0.2, knee: 0.6 + 0.5 * (TAU * b + by).cos(), tap: 0.3 };
    q.legs = [kick(0.0), kick(PI)];
    let wave = |by: f32| JAZZ.mix(UP_OPEN, 0.5 + 0.5 * (PI * b + by).sin());
    arms_of(&mut q, [wave(0.0), wave(PI)]);
    q.ears = 0.5 * (TAU * b).sin();
    q.scale = 1.15;
    q.jaw = jaw.max(0.5);
    q.yaw = 0.5 * (t * 2.0).sin();
    q
}

/// When "turn to your neighbour" is put to the test: in the fourth row somebody turns too far, and down they go, left to right.
const DOMINOES: (usize, f32, f32) = (3, 136.35, 138.6);

/// How far over the mouse at `x` in the dominoes' row is at `t` s, 0 to 1; the last one, with nobody to lean on, all the way.
fn toppled(x: f32, last: bool, t: f32) -> f32 {
    let (_, from, until) = DOMINOES;
    let hit = from + 0.5 * (x + 4.9) / 10.1;
    let k = span(t, hit, hit + 0.22);
    let down = k * k * if last { 1.0 } else { 0.68 };
    // Up again all at once, as if nothing had happened.
    down * (1.0 - smooth(span(t, until, until + 0.3)))
}

/// The wave's crest at beat `b` of bar 53: crossing the house camera-left to right on 1-2, back on 3-4.
fn wave(b: f32, x: f32) -> f32 {
    let from = bb(53, 1.0);
    let q = b - from;
    if !(0.0..4.0).contains(&q) {
        return 0.0;
    }
    let crest = if q < 2.0 { -8.0 + 8.0 * q } else { 8.0 - 8.0 * (q - 2.0) };
    (1.0 - (x - crest).abs()).max(0.0)
}

/// The crowd at `s`.
fn crowd(s: i64, fine: bool, eye: V3, out: &mut Vec<Mouse>) {
    let t = s as f32 / 1000.0;
    if t < 92.0 {
        return;
    }
    let b_now = beats(s);
    let jaw = if fine { mouth(Voice::Mice, s) * 0.8 } else { 0.0 };
    let rows = if fine { ROWS.len() } else { 6 };
    let carried = surfing(t);
    if let Some(at) = carried {
        let detail = if fine { Detail::Front } else { Detail::Crowd };
        out.push(Mouse { pose: surfer(at, b_now, jaw, t), fur: LAB, detail, props: vec![Prop::Glasses] });
    }
    for (r, &(_, _, n, _)) in ROWS.iter().enumerate().take(rows) {
        for k in 0..usize::from(n) {
            let at = seat(r, k);
            let id = (r * 32 + k) as i64;
            // A mouse right at the camera would fill the picture: it's left out.
            let head = add(at, [0.0, 0.85, 0.0]);
            let d = sub(head, eye);
            if d[0] * d[0] + d[1] * d[1] + d[2] * d[2] < 0.36 {
                continue;
            }
            let who = odd(r, k);
            let lateness = match who {
                Odd::Late => -1.0,
                _ => (dice(&[id, 1]) - 0.5) * 2.0 * (0.08 + 0.03 * r as f32),
            };
            let b = b_now + lateness;
            let amp = 0.6 + 0.6 * dice(&[id, 2]);
            let manner = dice(&[id, 3]);
            let (big, shy) = (manner > 0.9 || who == Odd::Big, (0.8..0.9).contains(&manner));
            let base = facing(at, [0.0, 0.0, 2.0]) + (dice(&[id, 4]) - 0.5) * 0.3;
            let mut q = rest(at, base);
            q.scale = 0.95 + 0.1 * dice(&[id, 5]);
            if t < 100.0 {
                // In the dark: still, eyes shut, a row's opening on its beat.
                q.blink = if t < 92.0 + 0.5 * r as f32 { 1.0 } else { 0.0 };
                q.ears = -0.2;
                out.push(dressed(q, r, k, who, fine, t));
                continue;
            }
            let mut arms = track(X_ARMS, b);
            let [squash, nod, ears, tilt, bobbing] = track(X_BODY, b);
            let [bs, bh, bn, be] = bob(b, bobbing * amp * if shy { 0.5 } else { 1.0 });
            let (jump, land, flung) = jumped(b, &JUMPS);
            let skip = dice(&[id, b as i64, 6]) < 0.05;
            q.hop = bh * f32::from(u8::from(!skip)) + jump * (0.15 + 0.15 * (amp - 0.6) / 0.6) * if big { 2.0 } else { 1.0 };
            q.squash = squash * bs * land;
            q.nod = nod + bn;
            q.ears = (ears + be + flung).clamp(-1.0, 1.0);
            q.tilt = tilt;
            // The heavy one's landings throw its neighbours up.
            let heavy = { let d = sub(at, seat(2, 2)); (d[0] * d[0] + d[2] * d[2]).sqrt() };
            if who != Odd::Big && heavy < 1.8 {
                q.hop += JUMPS.iter().map(|j| arc((b - j - 0.85) / 0.45)).sum::<f32>() * 0.2 * (1.0 - heavy / 1.8);
            }
            // The SI nods: deep, squashed, the ears flapping.
            for &j in &NODS {
                let u = b - j;
                if (0.0..0.6).contains(&u) {
                    let k_ = (PI * u / 0.6).sin();
                    q.nod -= 0.5 * k_;
                    q.squash *= 1.0 - 0.14 * k_;
                    q.ears -= 0.9 * k_;
                }
            }
            // The wave, running across.
            let w = wave(b, at[0]);
            if w > 0.0 {
                arms = arms.mix(both(UP_OPEN), w);
                q.hop += 0.16 * w;
                q.squash *= 1.0 + 0.15 * w;
            }
            // Hands up for whoever's being passed along, and a look at them.
            if let Some(over) = carried.filter(|_| r < 4) {
                let d = sub(over, at);
                let near = smooth(1.0 - (d[0].abs() - 0.35).max(0.0) / 0.5) * smooth(1.6 - d[2].abs());
                if who == Odd::Phone {
                    // His picture first: he ducks.
                    q.squash *= 1.0 - 0.35 * near;
                } else {
                    arms = arms.mix(both(UP_OPEN.up([0.0, 0.03 * (TAU * b).sin(), 0.0])), near);
                    q.nod += 0.5 * near;
                }
            }
            // Heads on whoever's speaking; the HOLE POINT turning them all to the hatches; the neighbours' ripple of turns.
            let mut turned = base;
            let bar = (b / 4.0).floor() as u32 + 1;
            if bar == 62 || bar == 70 {
                let hatch = if bar == 62 || at[0] > 0.0 { HATCHES[1] } else { HATCHES[0] };
                turned = base + wrapped(facing(at, hatch) - base) * smooth(span(b, bb(bar, 1.0) - 0.2, bb(bar, 1.0)));
            }
            if bar == 69 {
                let start = bb(69, 1.0) + 2.0 * (at[0] + 8.0) / 16.0;
                let way = if k % 2 == 0 { FRAC_PI_2 } else { -FRAC_PI_2 };
                turned = base + way * smooth(span(b, start - 0.5, start));
            }
            q.facing = turned;
            if bar != 69 && bar != 75 && bar != 76 {
                q.yaw = yaw_to(head, turned, watched(b - 0.5 * dice(&[id, 7])));
            }
            if bar == 64 && (bb(64, 3.0)..bb(65, 2.0)).contains(&b) {
                q.yaw = if r % 2 == 0 { 0.5 } else { -0.5 } * smooth(span(b, bb(64, 3.0), bb(65, 2.0)));
            }
            if bar == 66 && b >= bb(66, 3.0) {
                q.yaw = if k % 2 == 0 { 0.6 } else { -0.6 };
            }
            // The slow blink of the flat IT'S OVER, all at once.
            if bar == 60 && b >= bb(60, 4.0) {
                q.blink = (PI * (b - bb(60, 4.0))).sin().max(0.0);
            }
            // The phones held up in the slow song, swaying.
            if bar == 74 {
                q.tilt += 0.06 * (b * TAU / 4.0).sin();
            }
            if shy && bar != 51 && carried.is_none() {
                arms = arms.mix(both(REST), 0.5);
            }
            // The camera going by along the front: each of them finds it's on TV. One waves, one shows off, one hides, and one looks
            // twice; and in the row behind, somebody jumps to be in it.
            if (124.0..126.0).contains(&t) && r < 2 {
                let seen = smooth(1.7 - (at[0] - eye[0] - 1.9).abs());
                let onto = yaw_to(head, turned, eye);
                if r == 1 {
                    if k % 3 == 1 {
                        q.hop += 0.4 * arc((b * 1.3 + 0.4 * dice(&[id, 8])).fract()) * seen;
                        arms = arms.mix(both(UP_OPEN), seen);
                        q.yaw += (onto - q.yaw) * seen;
                    }
                } else {
                    q.yaw += (onto - q.yaw) * seen;
                    q.ears += (1.0 - q.ears) * seen;
                    match k % 4 {
                        0 => {
                            let way = 0.12 * (TAU * 2.0 * b).sin();
                            arms = arms.mix([REST, UP_OPEN.up([way, 0.02, 0.0])], seen);
                            q.tilt += 0.2 * seen;
                        }
                        1 => {
                            arms = arms.mix(both(JAZZ.up([0.0, 0.05 * (TAU * 2.0 * b).sin(), 0.0])), seen);
                            q.hop += 0.12 * arc((b * 2.0).fract()) * seen;
                            q.jaw = seen;
                        }
                        2 => {
                            arms = arms.mix(both(BROW), seen);
                            q.squash *= 1.0 - 0.3 * seen;
                            q.ears = -seen;
                        }
                        _ => {
                            // A glance, away, and round again with its mouth open.
                            let away = smooth(span(seen, 0.2, 0.4)) * (1.0 - smooth(span(seen, 0.55, 0.7)));
                            q.yaw *= 1.0 - 1.6 * away;
                            q.squash *= 1.0 + 0.25 * smooth(span(seen, 0.6, 0.75));
                        }
                    }
                }
            }
            // Turned to their neighbours, the dominoes' row goes down, each onto the next.
            if r == DOMINOES.0 && (DOMINOES.1..DOMINOES.2 + 0.3).contains(&t) {
                let over = toppled(at[0], k + 1 == usize::from(n), t);
                let way = if k % 2 == 0 { 1.0 } else { -1.0 };
                if over > 0.0 {
                    q.facing = base + way * FRAC_PI_2;
                    (q.tip, q.yaw, q.nod, q.hop, q.ears) = (-way * FRAC_PI_2 * over, 0.0, 0.0, 0.0, 1.0);
                    arms = arms.mix(both(UP_OPEN), over);
                }
            }
            // The two in the close-up, nose to nose: one's told it's over and goes over, stiff; the other looks at us.
            if (137.0..138.0).contains(&t) && r == 0 {
                if k == 5 {
                    let over = span(t, 137.35, 137.6);
                    q.tip = 1.2 * over * over;
                    q.squash = 1.0 + 0.12 * (1.0 - over) * span(t, 137.2, 137.35);
                    (q.yaw, q.nod, q.hop, q.tilt) = (0.0, 0.0, 0.0, 0.0);
                    q.ears = 1.0;
                    q.blink = over;
                    arms = both(REST);
                } else if k == 4 {
                    let round = smooth(span(t, 137.62, 137.74));
                    q.yaw = yaw_to(head, turned, eye) * round;
                    q.tilt *= 1.0 - round;
                    q.ears = -0.7 + 1.7 * round;
                    q.squash = 1.0 + 0.16 * (PI * span(t, 137.62, 137.9)).sin();
                    arms = [REST, paw([0.2, 0.66, -0.37], DOWNISH, OPEN)].mix(both(paw([0.38, 0.5, -0.2], [0.0, -1.0, 0.3], STOP)), round);
                }
            }
            if big {
                arms = both(UP);
                q.hop += 0.03 * groove(&[(0.0, 0.0), (0.25, 1.0), (0.5, 0.0), (0.75, 1.0)], 1.0, b);
            }
            arms_of(&mut q, arms);
            q.jaw = q.jaw.max(jaw);
            match who {
                Odd::Believer => {
                    // He flops with the first volunteer, straight back, and is up again for the neighbours.
                    let k_ = span(t, 132.5, 132.75);
                    if (132.5..136.0).contains(&t) {
                        q.tip = FRAC_PI_2 * k_ * k_;
                        q.blink = 1.0;
                    }
                }
                Odd::Sleeper if t < 140.0 => {
                    // Asleep on his feet, jolted awake by the pounds and the jumps, drooping again.
                    let jolts = [121.0, 121.5, 101.5, 103.5, 109.5, 111.5];
                    let since = jolts.iter().map(|&j| t - j).filter(|d| *d >= 0.0).fold(f32::MAX, f32::min);
                    let awake = if since < 0.1 { 1.0 } else { 1.0 - smooth(span(since, 0.1, 1.6)) };
                    q.nod = -0.5 * (1.0 - awake);
                    q.ears = -1.0 + awake;
                    q.blink = 1.0 - awake;
                    q.hop = 0.0;
                    q.squash = 1.0;
                    arms_of(&mut q, both(REST));
                    // In his close-up: further and further over, till everybody's jump comes up through the floor at him.
                    if (110.6..112.0).contains(&t) {
                        let (over, up) = (span(t, 111.2, 111.68), t - 111.68);
                        if up < 0.0 {
                            q.tip = -0.55 * over * over;
                            (q.nod, q.ears, q.blink) = (-0.45, -1.0, 1.0);
                        } else {
                            q.hop = 0.3 * arc(up / 0.3);
                            q.squash = 1.0 + 0.3 * (1.0 - span(up, 0.0, 0.3));
                            q.list = 0.2 * (up * 40.0).sin() * (1.0 - span(up, 0.0, 0.45));
                            q.ears = 1.0 - 2.0 * smooth(span(up, 0.3, 0.5));
                            arms_of(&mut q, both(REST).mix(both(UP_OPEN), 1.0 - smooth(span(up, 0.2, 0.45))));
                        }
                    }
                }
                Odd::Stare => {
                    // Facing the back of the house; nothing moves through the drop; the sweep at the end, done perfectly.
                    q.facing = base + PI;
                    q.yaw = 0.0;
                    if t < 116.0 || (140.0..148.0).contains(&t) {
                        q.hop = 0.0;
                        q.squash = 1.0;
                        q.nod = 0.0;
                        arms_of(&mut q, both(REST));
                    }
                }
                Odd::Phone => {
                    // Filming from the drop on, never dancing.
                    q.hop = 0.0;
                    q.squash = 1.0;
                    arms_of(&mut q, [REST, PHONE]);
                }
                Odd::Late if t >= 150.0 => {
                    // Alone at the end. Everybody's done the last move, so he does it, up on his toes to be seen over the barrier; and
                    // the light finds him at it. A look at us, his ears down, and down he goes after them.
                    let (swept, caught, gone) = (smooth(span(t, 151.16, 151.24)), smooth(span(t, 151.24, 151.29)), smooth(span(t, 151.36, 151.5)));
                    q.hop = 0.12 * (1.0 - gone);
                    q.squash = 1.08 - 0.08 * gone;
                    q.yaw = yaw_to(head, turned, eye) * caught;
                    q.nod = 0.0;
                    q.ears = 1.0 - 2.0 * smooth(span(t, 151.28, 151.36));
                    q.at[1] -= 0.8 * gone;
                    arms_of(&mut q, both(SAFE_IN).mix(both(SAFE_OUT), swept));
                }
                _ => {}
            }
            if who == Odd::Tower {
                // The bottom one only bobs, carefully; the top one, smaller, on its shoulders, does it all at half speed.
                // What's up top leans, and what's under it staggers to stay there.
                let lean = (b * TAU / 4.0).sin() * (1.0 + 0.5 * (b * TAU / 14.0).sin());
                let under = add(at, [0.12 * (b * TAU / 4.0 - 0.6).sin(), 0.0, 0.0]);
                let mut bottom = rest(under, base);
                bottom.squash = 0.94 + (q.squash - 1.0) * 0.3;
                bottom.list = 0.08 * lean;
                let step = (b * 2.0).floor() as i64;
                bottom.legs[(step.rem_euclid(2)) as usize].swing = 0.5 * arc((b * 2.0).fract());
                q.list = 0.16 * lean;
                arms_of(&mut bottom, both(paw([0.18, 0.95, -0.12], [1.0, 0.0, 0.0], FIST)));
                out.push(dressed(bottom, r, k, Odd::None, fine, t));
                q.at = add(under, [0.0, 0.66, 0.0]);
                q.scale = 0.7;
                q.hop *= 0.5;
            }
            if who == Odd::Big {
                q.scale = 1.2;
            }
            out.push(dressed(q, r, k, who, fine, t));
        }
    }
}

/// A crowd mouse `q` with its fur, its level of detail and what it has at `t`.
fn dressed(q: Squeak, r: usize, k: usize, who: Odd, fine: bool, t: f32) -> Mouse {
    let id = (r * 32 + k) as i64;
    let fur = match who {
        Odd::Believer => LAB,
        Odd::Sleeper => FIELD,
        Odd::Stare => GOTH,
        _ => GREYS[(dice(&[id, 9]) * 6.0) as usize % 6],
    };
    let detail = match (fine, r) {
        (true, 0) => Detail::Front,
        (true, 1..=3) => Detail::Crowd,
        (false, 0..=1) => Detail::Crowd,
        _ => Detail::CutOut,
    };
    let mut props = Vec::new();
    let modelled = detail != Detail::CutOut;
    if modelled {
        match who {
            Odd::Late => props.push(Prop::Backpack),
            Odd::Sleeper if fine => props.push(Prop::Nightcap),
            Odd::Big => props.push(Prop::Sweatband),
            Odd::Phone if t >= 100.5 => props.extend([Prop::Jacket, Prop::Phone]),
            _ => {}
        }
        if (126.0..128.5).contains(&t) || (144.0..146.0).contains(&t) {
            props.push(Prop::HardHat);
        }
        if (126.0..128.5).contains(&t) {
            props.push(Prop::Pickaxe);
        }
        if (146.0..148.0).contains(&t) && who != Odd::Phone {
            props.push(Prop::Phone);
        }
        if fine && r <= 1 && (128.5..130.0).contains(&t) {
            props.push(Prop::Fan);
        }
    }
    Mouse { pose: q, fur, detail, props }
}

// --- The stage's mice -------------------------------------------------------------------------------------------------------

/// The stage's mice's marks: the chorus line, the deacon, the conductor (in the pit, on a box), the bassist, the organ mouse, the
/// hype mice, the ushers.
const CHORUS_Z: f32 = 0.7;
const DEACON_AT: V3 = [0.0, 0.0, 0.25];
const CONDUCTOR_AT: V3 = [0.0, -0.7, -0.6];
const BASS_AT: V3 = [-2.5, 0.0, 0.8];
const ORGAN_AT: V3 = [-7.0, 0.0, 6.2];
const HYPE_AT: [V3; 2] = [[-1.2, 0.0, 2.0], [1.2, 0.0, 2.0]];
const USHERS_AT: [V3; 4] = [[-4.8, 0.0, 2.2], [-3.2, 0.0, 2.2], [4.8, 0.0, 2.2], [3.2, 0.0, 2.2]];
/// When the chorus line and the hype mice pop up through their traps (after the singers have walked past).
const POP: f32 = 103.5;

/// The bars the mice answer in (the deacon's mic up, the conductor turned to the crowd): from, to, in s.
const ANSWERS: [(f32, f32); 8] = [(102.0, 104.0), (110.0, 112.0), (119.0, 120.0), (122.0, 124.0), (126.0, 128.0), (130.0, 132.0), (136.0, 140.0), (148.0, 150.0)];

fn answering(t: f32, ahead: f32) -> bool {
    ANSWERS.iter().any(|&(a, z)| (a - ahead..z).contains(&t))
}

fn stage_mouse(q: Squeak, detail: Detail, fine: bool, props: &[Prop]) -> Mouse {
    let detail = if fine { detail } else { Detail::Front };
    Mouse { pose: q, fur: FUR, detail, props: props.to_vec() }
}

/// Which of the chorus line is new: up after the others and the wrong way round, off the beat, flat on its face at its biggest kick,
/// pointing at the wrong hole, and dizzy after the pirouette.
const NEW: usize = 4;

/// A kick line's legs at beat `b`: the kicking leg alternating, chugged on the &, kicked on the beat.
fn kicking(q: &mut Squeak, b: f32) {
    let side = (b.floor() as i64).rem_euclid(2) as usize;
    let u = b.rem_euclid(1.0);
    let stand = Leg { swing: -0.05, splay: 0.06, knee: 0.15, tap: 0.0 };
    let (kick, chug) = (Leg { swing: 1.2, splay: 0.0, knee: 0.0, tap: 0.3 }, Leg { swing: 0.9, splay: 0.0, knee: 1.4, tap: 0.3 });
    let leg = if u < 0.35 { kick } else if u < 0.6 { Leg { swing: 0.1, splay: 0.06, knee: 0.25, tap: 0.0 } } else { chug };
    q.legs[side] = leg;
    q.legs[1 - side] = stand;
    if u < 0.35 {
        q.bend = -0.15;
        q.hop = 0.02;
    }
}

/// The chorus line, the deacon, the conductor, the bassist, the organ mouse, the hype mice, the ushers and the volunteers at `s`.
fn stage(s: i64, fine: bool, out: &mut Vec<Mouse>) {
    let t = s as f32 / 1000.0;
    if t < 100.5 {
        return;
    }
    let b = beats(s);
    let bar = (b / 4.0).floor() as u32 + 1;
    let q4 = b - bb(bar, 1.0);
    let still = t >= 150.0 || (bb(60, 3.0)..bb(61, 1.0)).contains(&b);
    let speaker = watched(b);
    // The chorus line, popping up through its traps in top hats and bow ties.
    if t >= POP - 0.15 {
        for c in 0..6 {
            let x = -1.75 + 0.7 * c as f32;
            let mut q = rest([x, 0.0, CHORUS_Z], 0.0);
            let new = c == NEW;
            let up = if new { POP + 0.5 } else { POP };
            let pop = span(t, up - 0.15, up);
            q.at[1] = -1.1 * (1.0 - pop);
            q.squash = if t < up + 0.15 && pop >= 1.0 { 0.78 } else if pop < 1.0 { 1.2 } else { 1.0 };
            let mut hat = 0.0f32;
            let mut arms = both(HIPS);
            let [sq, hop, nod, ears] = bob(b, if still { 0.0 } else if (116.0..140.0).contains(&t) { 0.3 } else { 0.8 });
            q.squash *= sq;
            q.hop = hop;
            q.nod = nod;
            q.ears = ears;
            match bar {
                53 | 73 => {
                    q.at[0] += groove(&[(0.0, -0.1), (0.25, -0.1), (0.5, 0.0), (0.75, 0.0)], 4.0, b);
                    q.tilt = groove(&[(0.0, 0.12), (0.25, 0.12), (0.5, -0.12), (0.75, -0.12)], 4.0, b);
                    if bar == 73 && q4 >= 2.0 {
                        arms = if q4 < 3.0 { PICK_UP } else { PICK_DOWN };
                    }
                    if new && bar == 53 {
                        // With its back to the house, stepping the other way; till it looks round, and is round.
                        let about = smooth(span(t, 105.2, 105.45));
                        q.at[0] = x - (q.at[0] - x) * (1.0 - about);
                        q.facing = PI * (1.0 - about);
                        q.yaw = 1.1 * smooth(span(t, 104.8, 104.95)) * (1.0 - about);
                        q.squash *= 1.0 + 0.2 * (PI * span(t, 105.1, 105.5)).sin();
                        q.hop += 0.15 * arc(span(t, 105.2, 105.5));
                    }
                }
                54 => arms = both(CROSS),
                55 | 56 => {
                    arms = [if c == 5 { HIPS } else { LINK }, if c == 0 { HIPS } else { LINK }];
                    kicking(&mut q, if new { b + 0.5 } else { b });
                    hat = 0.07 * arc(b.fract() / 0.6);
                    // The new one, kicked from behind by the line's beat: flat on its face, its legs coming on over after it.
                    if new && bar == 56 && q4 >= 0.5 {
                        let (off, down) = (span(q4, 0.5, 1.05), (q4 - 1.05).max(0.0));
                        let again = smooth(span(q4, 3.4, 3.9));
                        q.tip = -(FRAC_PI_2 * off * off - 0.12 * (-4.0 * down).exp() * (PI * 2.5 * down).sin().abs()) * (1.0 - again);
                        (q.bend, q.hop) = (0.0, (0.25 * arc(off) + 0.2 * off) * (1.0 - again) + 0.12 * arc(span(q4, 3.4, 3.9)));
                        let over = (PI * span(down, 0.0, 1.5).sqrt()).sin() * 1.9 + 0.1;
                        let leg = Leg { swing: -over * (1.0 - again), splay: 0.2, knee: 0.5 * over * (1.0 - again), tap: 0.0 };
                        q.legs = [leg, Leg { swing: leg.swing * 0.8, ..leg }];
                        arms = both(UP_OPEN).mix(both(HIPS), again);
                        (q.ears, q.jaw, q.squash) = (1.0 - 2.0 * smooth(down / 0.4), 1.0 - again, 1.0);
                        hat = 0.9 * arc(span(q4, 0.7, 2.2));
                    }
                }
                57 => {
                    q.at[0] -= 0.1 * q4.floor() + 0.1 * smooth(q4.fract());
                    q.yaw = yaw_to(q.at, 0.0, speaker);
                }
                58 => {
                    q.at[0] -= 0.4 - (0.1 * q4.floor() + 0.1 * smooth(q4.fract()));
                    if q4 >= 3.0 {
                        arms = both(UP);
                    }
                }
                62 | 70 => {
                    arms = [HIPS, POINT_AT];
                    let hatch = if bar == 62 || x > 0.0 { HATCHES[1] } else { HATCHES[0] };
                    q.facing = facing(q.at, hatch);
                    if new {
                        // The other hole, with all its heart; a look over its shoulder; and round, as if it had been all along.
                        let wrong = facing(q.at, if hatch == HATCHES[1] { HATCHES[0] } else { HATCHES[1] });
                        let about = smooth(span(q4, 2.3, 2.6));
                        q.yaw = 1.1 * smooth(span(q4, 1.7, 1.9)) * (1.0 - about) * wrapped(q.facing - wrong).signum();
                        q.squash *= 1.0 + 0.22 * (PI * span(q4, 2.2, 2.7)).sin();
                        q.facing = wrong + wrapped(q.facing - wrong) * about;
                    }
                }
                64 => arms = track(X_ARMS, b),
                66 => {
                    let k_ = smooth(span(q4, 0.0, 1.0)) * (1.0 - smooth(span(q4, 2.0, 3.0)));
                    q.at[0] -= 0.6 * k_;
                    q.legs = [Leg { swing: 0.0, splay: 0.0, knee: 0.2, tap: 0.0 }; 2];
                }
                69 => {
                    let way = if c % 2 == 0 { FRAC_PI_2 } else { -FRAC_PI_2 };
                    q.facing = way * smooth(span(q4, 0.0, 1.0));
                    q.tilt = 0.15 * smooth(span(q4, 2.0, 2.5));
                }
                71 | 72 => {
                    kicking(&mut q, if new { b + 0.5 } else { b });
                    hat = 0.07 * arc(b.fract() / 0.6);
                }
                74 => {
                    // Once round; the new one three times, the other way.
                    q.facing = TAU * span(q4, 0.0, 4.0) * if new { -3.0 } else { 1.0 };
                    let k_ = smooth(span(q4, 0.0, 2.0)) * (1.0 - smooth(span(q4, 2.0, 4.0)));
                    arms = both(HIPS).mix(both(JAZZ), k_);
                    q.hop *= 0.5;
                }
                75 | 76 => {
                    arms = if q4 < 2.0 && bar == 75 { both(SAFE_IN) } else { both(SAFE_OUT) };
                    if bar == 76 || q4 >= 3.0 {
                        q.nod = -0.4;
                        q.ears = -1.0;
                    }
                    q.hop = 0.0;
                    if new {
                        let dizzy = 1.0 - smooth(span(t, 149.5, 151.0));
                        (q.list, q.tilt) = (0.22 * (t * 7.0).sin() * dizzy, 0.4 * (t * 7.0 - 0.8).sin() * dizzy);
                        q.nod = 0.4 * (t * 7.0 - 0.8).cos() * dizzy + q.nod * (1.0 - dizzy);
                        arms = both(LINK).mix(arms, 1.0 - dizzy);
                    }
                }
                _ => {
                    if (116.0..140.0).contains(&t) {
                        q.yaw = yaw_to(q.at, 0.0, speaker);
                    }
                }
            }
            arms_of(&mut q, arms);
            out.push(stage_mouse(q, Detail::Chorus, fine, &[Prop::BowTie, Prop::TopHat((hat * 100.0).clamp(0.0, 200.0) as u8)]));
        }
    }
    // The deacon: still and earnest in the party, the mic held low; it catches the mic he tosses, leads the chants with it up.
    {
        let mut q = rest(DEACON_AT, 0.0);
        let rise = span(t, 100.5, 100.8);
        q.at[1] = -1.1 * (1.0 - rise);
        q.ears = -0.3;
        let caught = t >= 102.0;
        let arms = if t < 101.7 {
            both(CLASP)
        } else if t < 102.15 {
            both(CATCH)
        } else if answering(t, 0.5) && t < 150.0 {
            both(MIC)
        } else if bar == 75 {
            [MIC_LOW, if q4 < 2.0 { SAFE_IN } else { SAFE_OUT }]
        } else {
            both(MIC_LOW)
        };
        if (102.0..102.5).contains(&t) {
            q.squash = 0.9;
            q.blink = 1.0;
            q.ears = -1.0;
        }
        if answering(t, 0.0) {
            // Shouted with the whole of it: up on its toes, longer than it is, its ears blown back.
            let loud = mouth(Voice::Mice, s);
            q.jaw = loud;
            q.ears = 0.4 - 1.3 * loud;
            q.squash = 0.94 + 0.3 * loud;
            q.nod = 0.35 * loud;
            q.list = 0.05 * (t * 75.0).sin() * loud;
        }
        arms_of(&mut q, arms);
        let props: &[Prop] = if caught { &[Prop::Mic, Prop::Waistcoat, Prop::BowTie] } else { &[Prop::Waistcoat, Prop::BowTie] };
        out.push(stage_mouse(q, Detail::Hero, fine, props));
    }
    // The conductor in the pit: conducting the line, turned to the crowd to cue each answer; cut off at the end.
    {
        let cue = answering(t, 0.5) || (101.0..102.0).contains(&t) && ((b * 2.0) as i64) % 2 == 0;
        let mut q = rest(CONDUCTOR_AT, if cue { 0.0 } else { PI });
        let beat = (b.rem_euclid(4.0)) as usize;
        let into = b.fract();
        let mut right = BATON[beat].mix(BATON[(beat + 1) % 4], smooth(span(into, 0.3, 1.0)));
        if into < 0.15 {
            right = right.up([0.0, 0.06 * (1.0 - into / 0.15), 0.0]);
        }
        if t >= 149.5 {
            right = paw([0.29, 0.84, -0.20], DOWNISH, FIST);
        }
        let left = if cue { UP } else { REST };
        arms_of(&mut q, [left, right]);
        if into < 0.2 && beat == 0 {
            q.nod = -0.1;
        }
        // Carried away: off its box on every one, the whole of it in every beat.
        if t < 149.5 {
            q.hop = if beat == 0 { 0.22 * arc(into / 0.7) } else { 0.05 * arc(into / 0.6) };
            q.sway = 0.22 * (b * TAU / 4.0).sin();
            q.twist = 0.25 * (b * TAU / 4.0).cos();
            q.squash = if beat == 0 { 1.0 + 0.2 * arc(into / 0.7) } else { 1.0 - 0.06 * (1.0 - into) };
        }
        out.push(stage_mouse(q, Detail::Chorus, fine, &[Prop::Tailcoat, Prop::BowTie, Prop::Baton]));
    }
    // The bassist, plucking on every beat, walking down the neck and up, nodding on 2 and 4; stopped dead at the cut-off.
    {
        let mut q = rest(BASS_AT, facing(BASS_AT, [0.0, 0.0, -4.0]));
        let pluck = if t >= 149.5 || still { 0.5 } else { b.fract() };
        let right = PLUCK_B.mix(PLUCK_A, smooth(span(pluck, 0.15, 0.9)));
        let walk = groove(&[(0.0, 0.0), (0.25, -0.03), (0.5, -0.06), (0.75, -0.03)], 4.0, b);
        arms_of(&mut q, [NECK.up([0.0, walk, 0.0]), right]);
        if !still && ((b as i64) % 2 == 1) {
            q.nod = -0.1 * (PI * b.fract()).sin();
        }
        q.twist = 0.03 * (b * TAU / 4.0).sin();
        if bar == 72 {
            // Its close-up: down into it, and round, bass and all.
            let round = span(q4, 1.9, 2.75);
            q.squash = 1.0 - 0.2 * smooth(span(q4, 1.2, 1.9)) * (1.0 - smooth(span(q4, 1.9, 2.1))) - 0.14 * (PI * span(q4, 2.75, 3.15)).sin();
            q.facing += TAU * smooth(round);
            q.hop = 0.16 * arc(round);
            q.ears = if round > 0.0 && round < 1.0 { -1.0 } else { 0.5 * (1.0 - round) + round };
        }
        out.push(stage_mouse(q, Detail::Chorus, fine, &[Prop::Bass]));
    }
    // The organ mouse at its Hammond, stabbing on the pounds.
    {
        let mut q = rest(ORGAN_AT, facing(ORGAN_AT, [0.0, 0.0, 2.0]));
        let keys = PLATE.up([0.0, -0.01, 0.0]);
        let side = 0.03 * (b * PI).sin();
        let stab = [100.0, 121.0, 121.5, 128.0].iter().any(|&j| (j - 0.25..j + 0.15).contains(&t));
        let lift = if stab && (t * 4.0).fract() < 0.5 { 0.06 } else { 0.0 };
        arms_of(&mut q, [keys.up([side, lift, 0.0]), keys.up([-side, lift, 0.0])]);
        q.nod = -0.08 * (1.0 - smooth(b.fract() / 0.4));
        out.push(stage_mouse(q, Detail::Chorus, fine, &[Prop::Glasses, Prop::BowTie]));
    }
    // The hype mice by the booth.
    if t >= POP - 0.15 {
        for (h, &at) in HYPE_AT.iter().enumerate() {
            let mut q = rest(at, 0.0);
            q.at[1] = -1.1 * (1.0 - span(t, POP - 0.15, POP));
            let one_or_three = (b.floor() as i64) % 2 == 0;
            let mut arms = if h == 0 { [HEADPHONE, if one_or_three { UP } else { FIST_MID }] } else { [HIPS, if b.fract() < 0.5 { UP } else { FIST_MID }] };
            let [sq, hop, nod, ears] = bob(b, if still { 0.0 } else if (116.0..140.0).contains(&t) { 0.3 } else { 1.2 });
            q.squash = sq;
            q.hop = hop + if h == 1 && one_or_three && b.fract() < 0.4 { 0.05 * (PI * b.fract() / 0.4).sin() } else { 0.0 };
            q.nod = nod;
            q.ears = ears;
            if bar == 53 && q4 >= 2.0 {
                q.facing = facing(at, [0.0, 0.0, 2.0]);
                arms = [POINT_AT, POINT_AT];
            } else if bar == 56 {
                q.bend = 0.3;
                let c = b * TAU;
                arms = [PLATE.up([0.02 * c.cos(), 0.0, 0.02 * c.sin()]), PLATE.up([-0.02 * c.cos(), 0.0, 0.02 * c.sin()])];
            } else if (116.0..140.0).contains(&t) {
                arms = both(HIPS);
                q.yaw = yaw_to(at, 0.0, speaker);
            } else if bar >= 75 {
                arms = if bar == 75 && q4 < 2.0 { both(SAFE_IN) } else { both(SAFE_OUT) };
                q.hop = 0.0;
            }
            if h == 1 {
                q.scale = 0.8;
            }
            arms_of(&mut q, arms);
            let props: &[Prop] = if h == 0 { &[Prop::Headphones] } else { &[Prop::Cap] };
            out.push(stage_mouse(q, Detail::Chorus, fine, props));
        }
    }
    // The ushers: waiting, hands clasped; the plates passed round and back full of coal; two lead the volunteers up; two shut the
    // gates on the preachers' shafts.
    for (u, &home) in USHERS_AT.iter().enumerate() {
        let side = if u < 2 { -1.0 } else { 1.0 };
        let mut at = home;
        let mut arms = both(CLASP);
        let mut props: Vec<Prop> = vec![Prop::BowTie];
        if u < 2 && (124.0..126.5).contains(&t) {
            arms = [CLASP, HOLDUP];
            props.push(Prop::Plate);
            if t >= 125.5 {
                props.push(Prop::Coal);
            }
        }
        if (u == 0 || u == 2) && (130.0..140.0).contains(&t) {
            // Leading a volunteer up, then standing by.
            let goal = [side * 3.0, 0.0, 1.75];
            at = lerp(home, goal, smooth(span(t, 130.0, 131.75)));
        }
        if (u == 0 || u == 3) && t >= 138.0 {
            let gate = [side * 3.3, 0.0, 0.5];
            at = lerp(if u == 0 { [side * 3.0, 0.0, 1.75] } else { home }, gate, smooth(span(t, 138.0, 139.5)));
            if t >= 139.9 {
                arms = [paw([0.24, 0.66, -0.37], DOWNISH, STOP), paw([0.24, 0.66, -0.37], DOWNISH, STOP)];
            }
        }
        let look = if t >= 138.0 && (u == 0 || u == 3) { HATCHES[usize::from(u == 3)] } else { [at[0], 0.0, at[2] - 1.0] };
        let mut q = rest(at, facing(at, look));
        if (140.0..140.3).contains(&t) && (u == 0 || u == 3) {
            q.squash = 0.9;
        }
        if bar >= 75 {
            arms = if bar == 75 && q4 < 2.0 { both(SAFE_IN) } else { both(SAFE_OUT) };
        }
        arms_of(&mut q, arms);
        let detail = if fine { Detail::Chorus } else { Detail::Front };
        out.push(Mouse { pose: q, fur: FUR, detail, props });
    }
    // The volunteers, led up to the preachers: the first flops at a palm on its brow, the second is lowered onto a mat; both sit
    // up to face each other.
    if t >= 130.0 {
        for v in 0..2 {
            let side = if v == 0 { -1.0 } else { 1.0 };
            let from = [side * 2.9, 0.0, 0.2];
            let to = [side * 3.3, 0.0, 1.35];
            let at = lerp(from, to, smooth(span(t, 130.0, 131.75)));
            let mut q = rest(at, if t < 131.75 { facing(from, to) } else { -side * FRAC_PI_2 });
            q.legs = [Leg { swing: 0.0, splay: 0.03, knee: 0.0, tap: 0.0 }; 2];
            let down = (t - 132.75).max(0.0);
            let tip = if v == 0 {
                // Stiff as a board, and it bounces.
                let k_ = span(t, 132.5, 132.75);
                FRAC_PI_2 * k_ * k_ - 0.3 * (-5.0 * down).exp() * (PI * 3.0 * down).sin().abs()
            } else {
                FRAC_PI_2 * smooth(span(t, 133.5, 135.5))
            };
            let sit = smooth(span(t, 136.0, 136.5));
            q.tip = tip + (0.5 - tip) * sit * f32::from(u8::from(tip > 0.0));
            if sit > 0.0 {
                q.facing += side * FRAC_PI_2 * sit;
            }
            if tip > 0.0 && sit <= 0.0 {
                q.blink = 1.0;
                let kicked = if v == 0 { 1.3 * (PI * span(down, 0.0, 0.9)).sin() } else { 0.0 };
                q.legs = [Leg { swing: kicked, splay: 0.0, knee: 0.0, tap: 0.4 }; 2];
            }
            arms_of(&mut q, both(REST));
            out.push(stage_mouse(q, Detail::Chorus, fine, &[]));
        }
    }
}

/// The mice at `s` (`eye` the camera's: a crowd mouse that close is left out). On a set, the crowd's first six rows only.
pub(super) fn mice(s: i64, fine: bool, eye: V3) -> Vec<Mouse> {
    let mut out = Vec::with_capacity(if fine { 270 } else { 120 });
    stage(s, fine, &mut out);
    crowd(s, fine, eye, &mut out);
    out
}

/// Where the stage's mice stand, for the tests: the chorus line, the deacon, the conductor, the bassist, the organ mouse.
#[cfg(test)]
pub(super) const MARKS: [V3; 5] = [[0.0, 0.0, CHORUS_Z], DEACON_AT, CONDUCTOR_AT, BASS_AT, ORGAN_AT];
