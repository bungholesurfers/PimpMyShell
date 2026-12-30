//! Who's in the park, drawn as the skating game has them (pms-skate's `Figure`s: who they are, how they're posed and where): the crew
//! on their boards, and those on foot. And people far off, walking along the road, small, so that the place is lived in past its
//! fences too: those go by the hour's clock, as the traffic does.

use std::f32::consts::FRAC_PI_2;

use pms_skate::acting::walking;
use pms_skate::foot::{STRIDE, Walk};
use pms_skate::world::{Figure, mid};

use pms_draw::solid::{Mesh, Rgb, Side, V3, all, color, cube};
use super::park;
use super::rig::{Rig, Xf, other, put};

/// Their suits (his own's white), and the undersides of the crew's boards.
/// (As many as aren't a whole number of the boards' colours, so that two of them in one color have different boards.)
pub(super) const SUITS: [Rgb; 13] = [[236, 96, 168], [92, 196, 96], [70, 160, 230], [214, 46, 58], [244, 226, 186], [120, 140, 200], [246, 160, 60], [176, 132, 222], [62, 66, 80], [40, 178, 164], [198, 220, 66], [148, 98, 62], [44, 74, 158]];
const BOARDS: [Rgb; 4] = [[46, 160, 214], [246, 210, 46], [214, 46, 58], [92, 206, 176]];

/// How far from the camera somebody's drawn whole: further, a few pixels tall on a set, as a few boxes (`far_off`). The card's
/// picture is big enough to see boxes for what they are anywhere in the park or across the road, so there it's everybody whole.
fn whole() -> f32 {
    if super::super::fine::fine() { f32::INFINITY } else { 20.0 }
}

/// One of them onto `out`, if there's anything of them to see from `eye`: them, and their board if they've one (their shadow's
/// shade.rs's).
pub(super) fn draw(f: &Figure, eye: V3, seen: &dyn Fn(V3, f32) -> bool, out: &mut Mesh) {
    let at = mid(f);
    if f.hidden || !seen(at, 1.4) {
        return;
    }
    let who = usize::from(f.who) + SUITS.len() - 1;
    one(&Rig::of(&f.pose).placed(&f.at), at, SUITS[who % SUITS.len()], f.board.then(|| BOARDS[who % BOARDS.len()]), eye, out);
}

pub(super) fn one(rig: &Rig, at: V3, suit: Rgb, under: Option<Rgb>, eye: V3, out: &mut Mesh) {
    if (at[0] - eye[0]).hypot(at[2] - eye[2]) > whole() {
        far_off(rig, suit, under, out);
    } else {
        other(rig, suit, under, out);
    }
}

/// Anything from 0 to 1, the same each time for the same `k`.
fn unit(k: &[i64]) -> f32 {
    (super::super::hash(k) % 10_000) as f32 / 10_000.0
}

/// Past the park's railing: people walking along the road, on its near side and its far one, small and few. Nobody sets off along the near
/// one who'd meet a school trip there.
pub(super) fn walkers(t: f32, ms: i64, eye: V3, seen: &dyn Fn(V3, f32) -> bool, out: &mut Mesh) {
    for k in 0..6i64 {
        let speed = 1.1 + 0.4 * unit(&[k, 84]);
        let span = 120.0;
        let side = if k % 2 == 0 { 1.0 } else { -1.0 };
        let along = t * speed + unit(&[k, 85]) * span;
        let x = (along.rem_euclid(span) - span / 2.0) * side;
        // The far sidewalk, past the strip's shops, going one way and the other; and the near one, along its kerb, past what's stood
        // there (bought.rs).
        let z = if k < 4 { park::ROAD_FAR + 1.4 + 1.1 * (k % 2) as f32 } else { park::ROAD_NEAR - 0.8 + 0.4 * (k % 2) as f32 };
        // When they set off, from the end they come from, and when they're at the other: in this time and that, no trip's as long as both.
        let end = |of: f32| ms + ((of - along.rem_euclid(span)) / speed * 1000.0) as i64;
        if (k >= 4 && (super::trip::about(end(0.0)) || super::trip::about(end(span)))) || !seen([x, 0.9, z], 1.0) {
            continue;
        }
        let mut walk = Walk::at([x, z], 0.0);
        (walk.v, walk.phase) = (speed, (along / STRIDE).rem_euclid(1.0));
        let rig = Rig::of(&walking(&walk)).placed(&Xf::at([x, 0.0, z]).then(Xf::ry(-FRAC_PI_2 * side)));
        one(&rig, [x, 0.9, z], SUITS[(k as usize) % SUITS.len()], None, eye, out);
    }
}

/// Somebody far off, as a few boxes where their hips, chest, helmet, legs and board are: as much as a few pixels show.
fn far_off(rig: &Rig, suit: Rgb, under: Option<Rgb>, out: &mut Mesh) {
    put(&cube([-0.23, -0.85, -0.13], [0.23, 0.05, 0.13], all(color(suit)), false), &rig.pelvis, out);
    put(&cube([-0.25, 0.0, -0.17], [0.25, 0.6, 0.3], all(color(suit)), false), &rig.chest, out);
    put(&cube([-0.21, 0.0, -0.21], [0.21, 0.44, 0.21], pms_draw::solid::one(Side::Front, color([210, 170, 60]), color(suit)), false), &rig.head, out);
    if let Some(under) = under {
        put(&cube([-0.4, 0.0, -0.11], [0.4, 0.05, 0.11], all(color(under)), false), &rig.board, out);
    }
}
