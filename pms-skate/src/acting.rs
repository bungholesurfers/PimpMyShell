//! How somebody looks doing what the skating has them doing: from where a skater is and what state they're in (body.rs), a pose for
//! their body (rig.rs), moment after moment.
//!
//! - **Nothing's played along a path.** What he's doing this instant says how he'd be stood for it: crouched as far as the button's
//!   held, leant in as hard as he's turning, his arms where his balance is. He goes toward that all the time, each part of him a little
//!   later than the one before it, so that he's always on his way from what he was doing to what he's doing now.
//! - **Tricks** are keyed (moves.rs's), and read by how far into one he is, not by a clock of their own.
//! - **What the skating does at once** (the board snapped straight as he lands, swung round in a revert, taken by an edge) is seen
//!   to take a moment: the jump is put on him the other way round, and runs out.
//! - **A fall** is one of a few, by what brought him down, played from the moment he's down till he's up.

use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::sync::LazyLock;

use crate::body::{Doing, Fell, Kick, LET_GO, Pad, Skater, State, feel};
use crate::foot::Walk;
use crate::level::Level;
use crate::math::{UP, V3, carried, cross, dot, ease, flat, len, lerp, near, norm_or, on};
use crate::moves::{self, Clip, Ease, Kind, Stance, Take, about, afoot, board_at, crouch, hover, pop, pushing, reach, ride, sat_down, squat, touch, tuck};
use crate::rig::ch::*;
use crate::rig::{AXLE, DECK, HALF_WIDE, Pose, TIP, Xf};
use crate::tricks::{Sort, Trick};

const A0: usize = ARM[0];
const A1: usize = ARM[1];
const F0: usize = FOOT[0];
const F1: usize = FOOT[1];

/// As fast as he's seen to be tipped with what he's on, in radians a second.
const TIPS: f32 = 10.0;
/// How long his pushing boot takes to come back onto the board.
const BACK_ON: f32 = 0.26;

/// How far his wheels' foot is under the top of what he grinds: on his trucks, and on his deck.
const ON_TRUCKS: f32 = 0.04;
const ON_DECK: f32 = 0.085;

// --- On his wheels ------------------------------------------------------------------------------------------------------------

/// Looking where he's going, over the shoulder that leads: toward the board's nose (`way` 1), or its tail (-1).
fn looking(p: Pose, way: f32) -> Pose {
    p.with(&[(HEAD_LOOK, -0.85 * way)]).plus(&[(CHEST_YAW, -0.15 * way)])
}

/// His hips back as far as his chest's forward, so that his weight's over his wheels and not over his toes.
fn over_it(p: Pose) -> Pose {
    p.plus(&[(HIP_Z, 0.26 * (p.0[CHEST_PITCH] + p.0[HIP_PITCH]).sin())])
}

/// Down in it, as he is whenever there's something coming: knees right up, hands low in front of him.
fn down_low(way: f32) -> Pose {
    looking(crouch().with(&[(HIP_Y, 0.53), (CHEST_PITCH, 0.6)]).on(0, -0.34), way).arms(0.15, 0.5, 0.75)
}

/// The button let go: straight up out of it.
fn popping(way: f32) -> Pose {
    looking(pop(), way).arms(0.5, 1.0, 0.4)
}

/// On two wheels: the tail's, or the nose's.
fn two_wheels(nose: bool, way: f32) -> Pose {
    if nose {
        looking(about(ride(), AXLE, 0.0).with(&[(B_PITCH, -0.27), (HIP_X, 0.2), (HIP_Y, 0.72), (CHEST_PITCH, 0.34), (KNEES, 0.9)]), way).arm(0, -0.3, 1.2, 0.3).arm(1, 0.5, 1.4, 0.2).on(1, 0.3)
    } else {
        looking(about(ride(), -AXLE, 0.0).with(&[(B_PITCH, 0.29), (HIP_X, -0.25), (HIP_Y, 0.72), (CHEST_PITCH, 0.3), (KNEES, 0.9)]), way).arms(0.1, 1.35, 0.25)
    }
}

// --- On an edge -----------------------------------------------------------------------------------------------------------------

/// How far round across what he slides the board is turned (and he with it): none for a grind, a quarter turn for a slide.
fn across(t: Trick) -> f32 {
    match t {
        Trick::Boardslide | Trick::Noseslide | Trick::Noseblunt => -FRAC_PI_2,
        Trick::Lipslide | Trick::Tailslide | Trick::Bluntslide => FRAC_PI_2,
        _ => 0.0,
    }
}

/// The board and him as he grinds, from any pose of him on it: on which truck, the board's nose up or down, skewed, turned across; on a
/// slide off its nose or tail, the board slid along itself to put that over what he slides, and him with it.
fn set_on(t: Trick, p: Pose) -> Pose {
    // How far along the board a nose or tail slide's edge is from its middle, and a blunt's.
    const END: f32 = 0.33;
    const BLUNT: f32 = 0.36;
    let ended = |p: Pose, at: f32, pitch: f32| about(p, at, 0.0).with(&[(B_X, -at), (B_PITCH, pitch)]).plus(&[(HIP_X, -at * 0.8), (ROOT_YAW, across(t))]);
    match t {
        Trick::FiveO => about(p, -AXLE, 0.0).with(&[(B_PITCH, 0.22)]),
        Trick::Nosegrind => about(p, AXLE, 0.0).with(&[(B_PITCH, -0.2)]),
        Trick::Crooked => about(p, AXLE, 0.0).with(&[(B_PITCH, -0.14)]).plus(&[(ROOT_YAW, 0.35)]),
        Trick::Overcrook => about(p, AXLE, 0.0).with(&[(B_PITCH, -0.14)]).plus(&[(ROOT_YAW, -0.35)]),
        Trick::Smith => about(p, -AXLE, 0.0).with(&[(B_PITCH, -0.12), (B_YAW, 0.28), (B_ROLL, 0.3)]),
        Trick::Feeble => about(p, -AXLE, 0.0).with(&[(B_PITCH, -0.12), (B_YAW, -0.3), (B_ROLL, -0.25)]),
        Trick::Salad => about(p, -AXLE, 0.0).with(&[(B_PITCH, 0.2), (B_YAW, -0.3)]),
        Trick::Suski => about(p, -AXLE, 0.0).with(&[(B_PITCH, 0.2), (B_YAW, 0.3)]),
        Trick::Willy => about(p, AXLE, 0.0).with(&[(B_PITCH, 0.15), (B_YAW, 0.3), (B_ROLL, 0.2)]),
        Trick::Losi => about(p, AXLE, 0.0).with(&[(B_PITCH, 0.15), (B_YAW, -0.3), (B_ROLL, -0.2)]),
        Trick::Boardslide | Trick::Lipslide => p.plus(&[(ROOT_YAW, across(t))]),
        Trick::Noseslide => ended(p, END, 0.1),
        Trick::Tailslide => ended(p, -END, -0.1),
        Trick::Bluntslide => ended(p, -BLUNT, 0.55),
        Trick::Noseblunt => ended(p, BLUNT, -0.55),
        _ => p,
    }
}

/// Him on an edge, balancing: his weight over whatever's on it.
fn grinding(t: Trick, way: f32) -> Pose {
    let going = |p: Pose| looking(p, way);
    let back = going(ride()).with(&[(HIP_X, -0.18), (HIP_Y, 0.66), (CHEST_PITCH, 0.36), (KNEES, 1.0)]).arms(0.1, 1.3, 0.3);
    let front = going(ride()).with(&[(HIP_X, 0.15), (HIP_Y, 0.66), (CHEST_PITCH, 0.44), (KNEES, 1.0)]).arm(0, -0.3, 1.2, 0.3).arm(1, 0.5, 1.4, 0.2).on(1, 0.3);
    let over = ride().with(&[(HIP_Y, 0.62), (HIP_X, 0.0), (CHEST_PITCH, 0.5), (KNEES, 1.05)]).arm(0, 0.2, 1.4, 0.3).arm(1, 0.2, 1.4, 0.3);
    let p = match t {
        Trick::FiveO | Trick::Salad | Trick::Suski => back,
        // Low over it, an arm down toward it.
        Trick::Smith | Trick::Feeble => back.with(&[(HIP_Y, 0.6), (CHEST_PITCH, 0.54), (KNEES, 1.1), (CHEST_ROLL, if t == Trick::Smith { 0.15 } else { -0.15 })]).arm(0, 0.4, 0.5, 0.4),
        Trick::Nosegrind => front,
        // Lower, for the tail that's down and over: the back foot has further to go.
        Trick::Willy | Trick::Losi => front.with(&[(HIP_Y, 0.6), (KNEES, 1.05)]),
        Trick::Crooked | Trick::Overcrook => going(ride()).with(&[(HIP_X, 0.12), (HIP_Y, 0.66), (CHEST_PITCH, 0.4), (CHEST_YAW, if t == Trick::Crooked { 0.2 } else { -0.2 }), (KNEES, 1.0)]).arm(0, -0.2, 1.3, 0.3).arm(1, 0.6, 1.2, 0.3).on(1, 0.3),
        Trick::Boardslide | Trick::Lipslide => over,
        Trick::Noseslide | Trick::Noseblunt => over.with(&[(CHEST_PITCH, 0.55), (KNEES, 0.95)]).arm(1, 0.6, 1.3, 0.2),
        Trick::Tailslide | Trick::Bluntslide => over.with(&[(CHEST_PITCH, 0.34), (KNEES, 1.1)]).arm(0, -0.4, 1.4, 0.2),
        // Both trucks on it, and the same for whatever isn't said.
        _ => going(ride()).with(&[(HIP_Y, 0.63), (CHEST_PITCH, 0.46), (KNEES, 1.05)]).arm(0, -0.2, 1.3, 0.3).arm(1, 0.3, 1.3, 0.3),
    };
    set_on(t, p).with(&[(ROOT_PIVOT, 0.0)]).plus(&[(ROOT_Y, -if across(t) != 0.0 { ON_DECK } else { ON_TRUCKS })])
}

// --- In the air -----------------------------------------------------------------------------------------------------------------

/// A hand on the board: the back one at his toes; the front one at his heels; that, the board pulled up behind him; the back one on
/// its tail; and sat on it, legs crossed.
fn grabbing(t: Trick) -> Pose {
    let (toes, heels, tail) = ([-0.05, DECK - 0.02, -HALF_WIDE], [0.02, DECK - 0.02, HALF_WIDE], [-TIP.0 + 0.04, TIP.1, 0.0]);
    match t {
        Trick::Melon => tuck(0.42).with(&[(HIP_Y, 0.8), (CHEST_PITCH, 0.9), (CHEST_ROLL, -0.2), (HEAD_NOD, -0.45), (KNEES, 1.25)]).arm(1, 0.9, 0.3, 0.5).grab(1, 1.0, heels).arm(0, -0.4, 2.0, 0.2),
        Trick::Method => tuck(0.46).with(&[(HIP_Y, 0.84), (CHEST_PITCH, 0.6), (CHEST_ROLL, -0.35), (HEAD_NOD, -0.2), (KNEES, 1.4), (B_ROLL, -0.6)]).arm(1, 1.0, 0.4, 0.4).grab(1, 1.0, heels).arm(0, -0.6, 2.2, 0.15),
        Trick::Grab => tuck(0.4).with(&[(HIP_Y, 0.8), (CHEST_PITCH, 0.8), (CHEST_YAW, 0.25), (HEAD_NOD, -0.4), (KNEES, 1.1), (B_PITCH, 0.28)]).arm(0, 0.3, 0.6, 0.4).grab(0, 1.0, tail).arm(1, 0.9, 1.7, 0.2),
        Trick::HoldingIt => ride()
            .with(&[(HIP_X, 0.0), (HIP_Y, DECK + 0.47), (B_Y, 0.3), (CHEST_PITCH, 0.0), (HEAD_NOD, 0.06), (KNEES, 2.4), (F0 + TOES, -0.9), (F1 + TOES, 0.9), (A0 + TWIST, 0.5), (A1 + TWIST, 0.5)])
            .with(&[(F0 + SLOT, -0.1), (F1 + SLOT, 0.1), (F0 + SLOT_Z, -0.07), (F1 + SLOT_Z, -0.07)])
            .arms(0.5, 0.7, 1.0),
        _ => tuck(0.4).with(&[(HIP_Y, 0.8), (CHEST_PITCH, 0.95), (CHEST_ROLL, 0.25), (HEAD_NOD, -0.5), (KNEES, 1.2)]).arm(0, 0.9, 0.2, 0.5).grab(0, 1.0, toes).arm(1, -0.3, 2.1, 0.2),
    }
}

/// The tricks done in the air that are keyed, by their moves' names.
static KEYED: LazyLock<Vec<(Trick, &'static Clip)>> = LazyLock::new(|| {
    [
        (Trick::Kickflip, "kickflip"),
        (Trick::Heelflip, "heelflip"),
        (Trick::ShoveIt, "shove-it"),
        (Trick::TreFlip, "360-flip"),
        (Trick::Impossible, "impossible"),
        (Trick::Fingerflip, "fingerflip"),
        (Trick::BodyVarial, "body-varial"),
        (Trick::NumberOne, "moon-flip"),
    ]
    .into_iter()
    .filter_map(|(t, name)| Some((t, moves::named(name)?)))
    .collect()
});

/// The kickflip that doesn't come down, while he's up there with it: it goes on up without him, turning; he looks up after it, waits,
/// arms folded out; puts his hands up; and has it back under him.
static LONG_HANG: LazyLock<Clip> = LazyLock::new(|| {
    let wait = hover(tuck(0.2), 0.36).with(&[(HIP_Y, 0.84), (HIP_X, 0.0), (CHEST_PITCH, 0.0), (HEAD_NOD, -0.7), (KNEES, 0.5)]);
    let (l, r) = ([0.2, 0.0, 0.0], [-0.2, 0.0, 0.0]);
    let at = |y: f32, roll: f32| tuck(y).with(&[(B_ROLL, roll)]);
    Take::new("hang", Kind::Wacky, Stance::OnBoard, Stance::OnBoard)
        .key(0.0, Ease::Lin, hover(tuck(0.2), 0.5).foot(1, [0.5, 0.42, 0.2]))
        .key(0.16, Ease::InOut, wait.arms(0.2, 1.45, 0.3))
        .key(0.42, Ease::InOut, wait.with(&[(A0 + TWIST, -1.2), (A1 + TWIST, -1.2)]).arms(0.5, 0.75, 1.5))
        .key(0.66, Ease::InOut, wait.arms(2.6, 0.3, 0.3))
        .key(0.82, Ease::Lin, wait.arms(3.0, 0.2, 0.15).grab(0, 1.0, r).grab(1, 1.0, l))
        .key(1.02, Ease::InOut, hover(tuck(0.3), 0.5).with(&[(HIP_Y, 0.84), (CHEST_PITCH, 0.5)]).arms(0.9, 0.4, 0.6).grab(0, 0.6, r).grab(1, 0.6, l))
        .key(1.2, Ease::In, tuck(0.22).arms(0.3, 1.1, 0.4))
        .deck(0.0, Ease::Lin, at(0.3, 0.2))
        .deck(0.4, Ease::Out, at(2.0, TAU + 0.6))
        .deck(0.82, Ease::InOut, at(1.75, 3.0 * TAU))
        .deck(1.04, Ease::InOut, at(0.5, 4.0 * TAU))
        .deck(1.2, Ease::In, at(0.22, 4.0 * TAU))
        .done()
});

/// What he looks like `t` into a keyed trick.
fn turning(d: &Doing) -> Option<Pose> {
    let u = (d.t / d.trick.takes()).clamp(0.0, 1.0);
    if d.trick == Trick::LongHang {
        return Some(LONG_HANG.pose(u * 1.2));
    }
    KEYED.iter().find(|(t, _)| *t == d.trick).map(|(_, c)| c.aloft(u))
}

// --- Falls ------------------------------------------------------------------------------------------------------------------------

/// How he goes down: onto his front, sliding on it; over his shoulder and round; onto his back, the board gone from under him; and
/// flat against something, and back off it. Each for going toward the board's nose, and toward its tail.
static FALLS: LazyLock<[[Clip; 2]; 4]> = LazyLock::new(|| [dive, tumble, slam, splat].map(|f| [f(1.0), f(-1.0)]));

const UP_AT: f32 = feel::DOWN;
const DONE_AT: f32 = feel::DOWN + feel::UP_AGAIN;

/// The end of every fall, from `at` along the way he went, gone `over` by then: up onto his feet, the board back to him, and a hop
/// onto it.
fn back_up(take: Take, way: f32, at: f32, over: f32, board: [f32; 3]) -> Take {
    let over = -over * way;
    let face = |p: Pose, x: f32, yaw: f32| p.with(&[(ROOT_X, x * way), (ROOT_YAW, -yaw * way), (ROOT_TILT, over)]);
    let bent = afoot().with(&[(HIP_Y, 0.42), (CHEST_PITCH, 0.95), (HEAD_NOD, -0.5), (KNEES, 0.9)]).foot(0, [-0.16, 0.0, -0.12]).foot(1, [0.16, 0.0, -0.1]).arms(0.9, 0.3, 0.3);
    let hop = DONE_AT - 0.42;
    let gone = |x: f32, y: f32, z: f32, yaw: f32, roll: f32| ride().with(&[(B_FREE, 1.0), (B_X, x * way), (B_Y, y), (B_Z, z), (B_YAW, yaw), (B_ROLL, roll)]);
    let [bx, bz, by] = board;
    take.key(UP_AT + 0.18, Ease::InOut, face(bent, at, FRAC_PI_2))
        .key(hop - 0.14, Ease::InOut, face(afoot().with(&[(HIP_Y, 0.62), (CHEST_PITCH, 0.35), (KNEES, 0.7)]).arms(-0.4, 0.3, 0.3), at * 0.7, 1.1))
        .key(hop + 0.04, Ease::Out, face(hover(ride(), 0.2).with(&[(ROOT_PIVOT, 0.0), (HIP_Y, 0.84), (KNEES, 0.8)]).arms(0.5, 1.1, 0.4), at * 0.35, 0.4))
        .key(hop + 0.2, Ease::In, touch().with(&[(ROOT_PIVOT, 0.0), (ROOT_TILT, over)]))
        .key(hop + 0.3, Ease::Out, squat().with(&[(ROOT_PIVOT, 0.0), (HIP_Y, 0.55), (ROOT_TILT, over)]))
        // His board: off on its own, over, righted with a hop, and back under him.
        .deck(0.0, Ease::Lin, ride().with(&[(B_FREE, 1.0)]))
        .deck(0.3, Ease::Out, gone(bx * 0.5, 0.3, bz * 0.5, by * 0.4, 0.6 * PI))
        .deck(0.62, Ease::In, gone(bx * 0.85, 0.03, bz * 0.85, by * 0.8, PI))
        .deck(1.0, Ease::Out, gone(bx, 0.03, bz, by, PI))
        .deck(UP_AT, Ease::Lin, gone(bx, 0.03, bz, by, PI))
        .deck(UP_AT + 0.16, Ease::Out, gone(bx * 0.8, 0.3, bz * 0.8, by * 0.6, 1.5 * PI))
        .deck(UP_AT + 0.3, Ease::In, gone(bx * 0.55, 0.0, bz * 0.55, by * 0.2, TAU))
        .deck(hop + 0.1, Ease::InOut, gone(0.0, 0.0, 0.0, 0.0, TAU))
        .deck(hop + 0.2, Ease::Lin, gone(0.0, 0.0, 0.0, 0.0, TAU))
}

fn falling(name: &'static str) -> Take {
    Take::new(name, Kind::Bail, Stance::OnBoard, Stance::OnBoard)
}

/// Turned the way he's going (`way`: toward the board's nose or its tail), `over` that far forward, his feet `up` off the ground.
fn forward(p: Pose, way: f32, over: f32, up: f32) -> Pose {
    p.with(&[(ROOT_YAW, -FRAC_PI_2 * way), (ROOT_TILT, -over * way), (ROOT_Y, up), (ROOT_PIVOT, 0.0)])
}

/// Thrown forward off it onto his front, arms out, and along the ground on it.
fn dive(way: f32) -> Clip {
    let free = afoot();
    let flat_out = |legs: f32| forward(free, way, FRAC_PI_2, 0.2).with(&[(HEAD_NOD, -0.55), (CHEST_PITCH, -0.12), (F0 + POINT, 0.9), (F1 + POINT, 0.9)]).foot(0, [-0.2, 0.03, 0.04 + legs]).foot(1, [0.18, 0.05, 0.02 + legs * 0.6]).arm(0, 2.7, 0.45, 0.35).arm(1, 2.9, 0.3, 0.2);
    let take = falling("dive")
        .key(0.0, Ease::Lin, looking(ride(), way).with(&[(HIP_Y, 0.8), (ROOT_PIVOT, 0.0)]).arms(0.6, 1.6, 0.2))
        .key(0.13, Ease::Out, forward(free, way * 0.6, 0.3, 0.06).with(&[(CHEST_PITCH, 0.35), (HIP_Y, 0.72), (KNEES, 0.6)]).foot(0, [-0.2, 0.12, 0.18]).foot(1, [0.2, 0.05, -0.1]).arm(0, 1.9, 1.0, 0.2).arm(1, 1.2, 1.4, 0.3))
        .key(0.3, Ease::Lin, forward(free, way, 1.15, 0.26).with(&[(CHEST_PITCH, 0.2), (HEAD_NOD, -0.3)]).foot(0, [-0.2, 0.1, 0.4]).foot(1, [0.2, 0.0, 0.15]).arm(0, 2.5, 0.7, 0.2).arm(1, 2.2, 0.6, 0.3))
        .key(0.42, Ease::In, flat_out(0.45))
        .key(0.54, Ease::Out, flat_out(0.3).with(&[(ROOT_Y, 0.28), (ROOT_TILT, -(FRAC_PI_2 - 0.1) * way)]))
        .key(0.68, Ease::In, flat_out(0.1))
        .key(0.95, Ease::InOut, flat_out(0.0).with(&[(HEAD_TILT, 0.25)]))
        .key(UP_AT - 0.06, Ease::InOut, flat_out(0.0).with(&[(CHEST_PITCH, -0.3), (HEAD_NOD, -0.4)]).arm(0, 1.6, 0.6, 1.5).arm(1, 1.6, 0.6, 1.5));
    back_up(take, way, 0.75, 0.0, [-1.3, 0.7, 1.9]).puff(0.42, 0.6, 1.2).puff(0.68, 0.7, 0.5).done()
}

/// Over his shoulder and right round, tucked, and out of it sitting.
fn tumble(way: f32) -> Clip {
    let free = afoot();
    let ball = |over: f32, up: f32| forward(free, way, over, up).with(&[(ROOT_PIVOT, 0.42), (HIP_Y, 0.42), (CHEST_PITCH, 1.05), (HEAD_NOD, 0.5), (KNEES, 0.5)]).foot(0, [-0.16, 0.12, -0.25]).foot(1, [0.16, 0.18, -0.2]).arms(1.2, 0.4, 1.2);
    let sat = |p: Pose| forward(sat_down(p), way, TAU, 0.0);
    let take = falling("tumble")
        .key(0.0, Ease::Lin, looking(ride(), way).with(&[(HIP_Y, 0.78), (ROOT_PIVOT, 0.0)]).arms(0.6, 1.7, 0.2))
        .key(0.13, Ease::Out, forward(free, way, 0.5, 0.08).with(&[(CHEST_PITCH, 0.5), (KNEES, 0.7), (HIP_Y, 0.66)]).foot(0, [-0.2, 0.18, 0.2]).foot(1, [0.2, 0.0, -0.1]).arm(0, 1.8, 1.0, 0.3).arm(1, 1.4, 1.2, 0.3))
        .key(0.3, Ease::Lin, ball(1.9, -0.02))
        .key(0.48, Ease::Lin, ball(3.5, -0.08))
        .key(0.66, Ease::Lin, ball(5.0, -0.06))
        .key(0.82, Ease::Out, sat(free).with(&[(ROOT_TILT, -(TAU - 0.25) * way)]).arms(0.6, 1.3, 0.3))
        .key(0.96, Ease::InOut, sat(free).with(&[(HIP_PITCH, -0.34), (CHEST_PITCH, 0.12), (HEAD_NOD, -0.3)]).arms(-0.75, 0.4, 0.15))
        .key(UP_AT - 0.02, Ease::InOut, sat(free).with(&[(HEAD_TILT, 0.3), (HEAD_NOD, 0.3)]));
    back_up(take, way, 0.1, TAU, [-1.0, -1.0, -2.4]).puff(0.3, 0.3, 1.0).puff(0.66, 0.2, 0.8).puff(0.82, 0.0, 0.5).done()
}

/// The board away from under him, ahead; and down on his back.
fn slam(way: f32) -> Clip {
    let free = afoot();
    let lying = forward(free, way, -FRAC_PI_2, 0.39).with(&[(HEAD_NOD, 0.15), (F0 + POINT, -0.3), (F1 + POINT, -0.3)]).foot(0, [-0.2, 0.02, -0.02]).foot(1, [0.22, 0.25, -0.3]).arm(0, 0.2, 1.3, 0.3).arm(1, 0.1, 1.5, 0.2);
    let sat = forward(sat_down(free), way, 0.0, 0.0).with(&[(ROOT_X, -0.73 * way)]);
    let take = falling("slam")
        .key(0.0, Ease::Lin, looking(ride(), way).with(&[(HIP_Y, 0.78), (ROOT_PIVOT, 0.0)]).arms(0.9, 1.5, 0.2))
        .key(0.12, Ease::Out, forward(free, way, -0.3, 0.05).with(&[(CHEST_PITCH, 0.25), (HEAD_NOD, 0.3), (KNEES, 0.6)]).foot(0, [-0.18, 0.05, -0.2]).foot(1, [0.2, 0.3, -0.45]).arm(0, 0.6, 1.4, 0.3).arm(1, 2.2, 1.2, 0.2))
        .key(0.25, Ease::Lin, forward(free, way, -0.95, 0.2).with(&[(CHEST_PITCH, 0.3), (HEAD_NOD, 0.35), (KNEES, 0.6)]).foot(0, [-0.2, 0.15, -0.3]).foot(1, [0.2, 0.2, -0.2]).arm(0, 1.6, 1.3, 0.2).arm(1, 1.0, 1.5, 0.3))
        .key(0.38, Ease::In, lying.with(&[(CHEST_PITCH, 0.15)]).foot(0, [-0.2, 0.2, -0.45]).foot(1, [0.2, 0.3, -0.35]).arm(0, 0.6, 1.6, 0.3).arm(1, 1.2, 1.4, 0.2))
        .key(0.5, Ease::Out, lying.with(&[(ROOT_TILT, (FRAC_PI_2 - 0.14) * way), (ROOT_Y, 0.46), (CHEST_PITCH, 0.3)]).foot(0, [-0.25, 0.3, -0.6]).foot(1, [0.25, 0.35, -0.5]).arm(0, 0.9, 1.5, 0.2).arm(1, 0.9, 1.5, 0.2))
        .key(0.62, Ease::In, lying)
        .key(0.86, Ease::InOut, lying.plus(&[(HEAD_NOD, 0.25), (A0 + RAISE, -0.2)]))
        .key(UP_AT - 0.04, Ease::InOut, sat);
    back_up(take, way, -0.55, 0.0, [1.9, 0.35, 0.7]).puff(0.38, -0.8, 1.2).puff(0.62, -0.8, 0.5).done()
}

/// Flat against it, arms and legs out; a moment stuck there; and back off it onto his backside.
fn splat(way: f32) -> Clip {
    let free = afoot();
    let flat_on = |over: f32, up: f32| forward(free, way, over, up).with(&[(CHEST_PITCH, -0.1), (HEAD_NOD, -0.25), (KNEES, 1.2), (HIP_Y, 0.72)]).foot(0, [-0.34, 0.12, -0.02]).foot(1, [0.34, 0.2, 0.02]).arm(0, 0.5, 2.0, 0.5).arm(1, 0.5, 2.2, 0.5);
    let sat = forward(sat_down(free), way, 0.0, 0.0).with(&[(ROOT_X, -0.45 * way)]);
    let take = falling("splat")
        .key(0.0, Ease::Lin, looking(ride(), way).with(&[(ROOT_PIVOT, 0.0)]).arms(1.4, 1.2, 0.4))
        .key(0.07, Ease::Snap, flat_on(0.12, 0.16))
        .key(0.34, Ease::InOut, flat_on(0.06, 0.06))
        .key(0.5, Ease::Lin, forward(free, way, -0.3, 0.0).with(&[(HIP_Y, 0.6), (KNEES, 0.9), (HEAD_NOD, 0.2)]).foot(0, [-0.18, 0.0, -0.1]).foot(1, [0.18, 0.12, -0.3]).arms(0.9, 1.3, 0.3))
        .key(0.66, Ease::In, sat)
        .key(0.74, Ease::Out, sat.with(&[(HIP_PITCH, -0.34), (CHEST_PITCH, 0.12)]).arms(-0.75, 0.4, 0.15))
        .key(0.95, Ease::InOut, sat.with(&[(HEAD_TILT, 0.35)]))
        .key(UP_AT - 0.05, Ease::InOut, sat.with(&[(HEAD_TILT, -0.3)]));
    back_up(take, way, -0.4, 0.0, [-0.9, 0.8, -1.2]).puff(0.07, 0.3, 0.6).puff(0.66, -0.4, 0.9).done()
}

/// Which fall, for why; now and then the other one.
fn which_fall(why: Fell, seed: u32) -> usize {
    match why {
        Fell::Wall => 3,
        Fell::Balance => 2,
        Fell::Hard | Fell::Turning => [1, 0, 1][(seed % 3) as usize],
        Fell::Crooked | Fell::Somebody => [0, 1, 0][(seed % 3) as usize],
    }
}

/// What dust a fall raises, when, and where along the way he's going: for whoever draws it.
pub fn fall_dust(why: Fell, seed: u32) -> &'static [moves::Puff] {
    &FALLS[which_fall(why, seed)][0].puffs
}

// --- On foot ----------------------------------------------------------------------------------------------------------------------

/// Carrying his board under his left arm, its deck against him.
pub fn carrying(p: Pose) -> Pose {
    let [x, y, z] = [p.0[HIP_X] + 0.33, p.0[HIP_Y] + 0.06, p.0[HIP_Z] - 0.02];
    board_at(p, [x, y, z], FRAC_PI_2, 0.12, FRAC_PI_2 + 0.12).arm(1, 0.1, 0.3, 0.5).grab(1, 1.0, [0.02, 0.06, HALF_WIDE])
}

/// Walking, or running: a boot on the ground stays where it's put while he goes on over it; his hips go down and up twice a stride,
/// and over the boot that's down; his arms and his shoulders go against his legs; he leans into going faster, and into a turn.
pub fn walking(w: &Walk) -> Pose {
    let stride = w.stride();
    let hurry = ((w.v - 1.5) / 1.5).clamp(0.0, 1.0);
    let going = (w.v / 0.6).clamp(0.0, 1.0);
    // How much of a stride each boot's down for: more than half of it at a walk, less at a run.
    let down = 0.6 - 0.2 * hurry;
    let mut p = afoot();
    for (foot, boot) in FOOT.into_iter().enumerate() {
        let u = (w.phase + foot as f32 * 0.5).fract();
        let reach = stride * down / 2.0 * going.max(0.15);
        let side = if foot == 0 { -1.0 } else { 1.0 };
        let (z, y, point) = if u < down {
            // Down, heel first, and off its toes.
            let k = u / down;
            (-reach + 2.0 * reach * k, 0.0, if k < 0.15 { -0.35 * (1.0 - k / 0.15) } else if k > 0.75 { 0.5 * (k - 0.75) / 0.25 } else { 0.0 })
        } else {
            let k = (u - down) / (1.0 - down);
            let s = k * k * (3.0 - 2.0 * k);
            (reach - 2.0 * reach * s, (k * PI).sin() * (0.09 + 0.16 * hurry) * going.max(0.4), 0.5 * (1.0 - k) - 0.35 * k)
        };
        p = p.foot(foot, [side * (0.13 - 0.04 * going), y + point.max(0.0) * 0.06 * going, z]).with(&[(boot + POINT, point * going)]);
        let swing = -((w.phase + foot as f32 * 0.5) * TAU - 0.35).cos();
        p = p.arm(foot, swing * (0.42 + 0.5 * hurry) * going + 0.06, 0.13 + 0.08 * hurry, 0.28 + 1.0 * hurry);
    }
    let twice = (w.phase * 2.0 * TAU + 0.5).cos();
    let side = (w.phase * TAU - 0.6).sin();
    p.plus(&[
        (HIP_Y, (-0.018 * twice - 0.02 - 0.05 * hurry) * going),
        (HIP_X, -0.022 * side * going),
        (HIP_ROLL, 0.05 * side * going),
        (HIP_YAW, 0.12 * (w.phase * TAU).cos() * going),
        (CHEST_YAW, -0.22 * (w.phase * TAU).cos() * going),
        (CHEST_ROLL, -0.05 * side * going - (w.turning * w.v * 0.06).clamp(-0.2, 0.2)),
        (CHEST_PITCH, 0.04 + 0.26 * hurry),
        (HEAD_NOD, -0.12 * hurry),
        (HEAD_LOOK, (w.turning * 0.35).clamp(-0.5, 0.5)),
    ])
}

// --- From moment to moment ----------------------------------------------------------------------------------------------------------

/// Whoever's acting it: what's kept of them from one moment to the next.
#[derive(Clone, Debug)]
pub struct Actor {
    /// Where every part of him's got to.
    pub pose: Pose,
    /// Which way's up as it's seen; and which way was up, and his board pointed, a moment ago.
    up: V3,
    was_up: V3,
    nose: V3,
    /// What's left of a jump round that the skating made at once, and of a revert's half turn.
    round: f32,
    reverting: f32,
    /// How hard he's turning, in radians a second; and how far he's leant into it.
    turning: f32,
    lean: f32,
    /// How long he's been at it: for what's never quite still of him.
    t: f32,
    /// The push he's in, to the end of it: till his boot's back on the board.
    push: Option<Kick>,
    /// How long since he came down, and how hard.
    down: (f32, f32),
    /// How long till he does, if it's soon.
    ground_in: f32,
    /// How far his wheels have gone round.
    wheels: f32,
    /// Which fall he's in, and which way he was going on his board.
    fall: (usize, f32),
    seed: u32,
    was: std::mem::Discriminant<State>,
    grabbed: f32,
    last_grab: Trick,
}

impl Actor {
    pub fn new(s: &Skater, seed: u32) -> Actor {
        Actor {
            pose: ride().with(&[(ROOT_PIVOT, 0.0)]),
            up: s.up,
            was_up: s.up,
            nose: s.nose,
            round: 0.0,
            reverting: 0.0,
            turning: 0.0,
            lean: 0.0,
            t: seed as f32 % 97.0,
            push: None,
            down: (9.0, 0.0),
            ground_in: 9.0,
            wheels: 0.0,
            fall: (0, 1.0),
            seed,
            was: std::mem::discriminant(&s.state),
            grabbed: 0.0,
            last_grab: Trick::Indy,
        }
    }

    /// Him as he's seen: his pose, and where the ground under it is.
    pub fn seen(&self, s: &Skater) -> (Pose, Xf) {
        (self.pose.plus(&[(ROOT_YAW, self.round + self.reverting)]), Xf::stood([s.p[0] + s.slip[0], s.p[1] + s.slip[1], s.p[2] + s.slip[2]], carried(s.nose, s.up, self.up), self.up))
    }

    /// Down on his wheels this moment, `hard` down.
    pub fn landed(&mut self, hard: f32) {
        self.down = (0.0, (hard / 9.0).clamp(0.25, 1.0));
    }

    /// Which fall he's in: for its dust.
    pub fn seed(&self) -> u32 {
        self.seed
    }

    /// On by `dt`, from how he's skating (`s`) and what he's pressing.
    pub fn step(&mut self, l: &Level, s: &Skater, pad: &Pad, dt: f32) {
        // What the board did at once, he's still on his way through.
        let turned = {
            let was = norm_or(flat(carried(self.nose, self.was_up, s.up), s.up), s.nose);
            dot(cross(was, s.nose), s.up).atan2(dot(was, s.nose))
        };
        let spinning = matches!(s.state, State::Air { .. });
        let mut by = turned / dt;
        if matches!(s.state, State::Ground { revert: Some(_), .. }) && turned.abs() > 2.0 {
            // Round the way he was turning already, if he was.
            (self.reverting, by) = (if self.turning >= 0.0 { -PI } else { PI }, 0.0);
        } else if turned.abs() > if spinning { 0.3 } else { 0.12 } {
            (self.round, by) = (near(self.round - turned), 0.0);
        }
        (self.nose, self.was_up) = (s.nose, s.up);
        self.round *= 1.0 - ease(dt, 0.085);
        self.reverting = if self.reverting.abs() < 0.02 { 0.0 } else { self.reverting - (self.reverting.signum() * (PI / 0.3) * dt).clamp(-self.reverting.abs(), self.reverting.abs()) };
        self.turning += (by.clamp(-14.0, 14.0) - self.turning) * ease(dt, 0.07);
        // Tipped at once, over a lip, he takes a moment to go over.
        let off = dot(self.up, s.up).clamp(-1.0, 1.0).acos();
        self.up = norm_or(lerp(self.up, s.up, ease(dt, if spinning { 0.03 } else { 0.045 }).min(TIPS * dt / off.max(1e-3))), s.up);
        // Both kept small: counted up in f32 for as long as the world's kept, a clock stops moving in a couple of days. Only the
        // first half second after coming down counts, and the wobble's clock comes round each hour (one step in its sway).
        self.down.0 = (self.down.0 + dt).min(9.0);
        self.t = (self.t + dt) % 3600.0;
        self.wheels = (self.wheels + dot(s.v, s.nose) / 0.045 * dt) % TAU;
        let sort = std::mem::discriminant(&s.state);
        if sort != self.was {
            self.was = sort;
            if let State::Down { why, .. } = s.state {
                self.seed = self.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                self.fall = (which_fall(why, self.seed >> 8), if s.nose_first() { 1.0 } else { -1.0 });
            }
        }
        // How soon he's down, looked for along where he's going.
        self.ground_in = match s.state {
            State::Air { vert: Some(i), .. } => {
                let (up, over) = (s.v[1], s.p[1] - l.lips[i].a[1]);
                (up + (up * up + 2.0 * feel::FALL_VERT * over.max(0.0)).sqrt()) / feel::FALL_VERT
            }
            State::Air { .. } => {
                let (mut p, mut v, mut t) = (on(s.p, UP, 0.05), s.v, 0.0);
                let mut found = 9.0;
                while t < 0.3 {
                    let q = on(p, v, 0.06);
                    if let Some(h) = l.look(p, q) {
                        found = t + 0.06 * (h.far / len([q[0] - p[0], q[1] - p[1], q[2] - p[2]]).max(1e-3));
                        break;
                    }
                    (p, t) = (q, t + 0.06);
                    v[1] -= feel::FALL * 0.06;
                }
                found
            }
            _ => 9.0,
        };
        let (target, quick) = self.target(s, pad, dt);
        self.toward(&target, quick, dt);
        if self.push.is_some_and(|k| k.down()) {
            // On the ground, his boot goes by with it: not a little after it.
            for f in FOOT.into_iter().filter(|f| target.0[f + ON] < 0.05) {
                (self.pose.0[f + FX], self.pose.0[f + FY], self.pose.0[f + FZ]) = (target.0[f + FX], target.0[f + FY], target.0[f + FZ]);
            }
        }
        self.pose.0[WHEELS] = self.wheels;
    }

    /// How he'd be stood for what he's doing now; and how quickly he gets there (1: as he does most things; more, quicker).
    fn target(&mut self, s: &Skater, pad: &Pad, dt: f32) -> (Pose, f32) {
        let way = if s.nose_first() { 1.0 } else { -1.0 };
        let speed = s.speed();
        if !s.rolling() {
            self.push = None;
        }
        if matches!(s.state, State::Air { .. }) && s.doing.is_some_and(|d| d.trick.sort() == Sort::Grab) {
            self.grabbed = 1.0;
        }
        let (p, quick) = match s.state {
            State::Ground { manual, .. } => match manual {
                Some((t, b)) => (self.balanced(two_wheels(t == Trick::NoseManual, way).with(&[(ROOT_PIVOT, 0.0)]), b.x, b.v, true), 1.0),
                None => (self.rolling(s, pad, way, speed, dt), 1.0),
            },
            State::Air { since, vert, spin, .. } => self.flying(s, pad, since, vert.is_some(), spin, way),
            State::Grind { trick, balance, .. } => {
                let low = grinding(trick, way).plus(&[(HIP_Y, -0.12 * s.crouch), (CHEST_PITCH, 0.15 * s.crouch)]);
                (self.balanced(low, balance.x * way, balance.v * way, false), 1.2)
            }
            State::Lip { balance, .. } => {
                // Stood on the coping, the board's middle on it, his back to the ramp.
                let p = ride().with(&[(ROOT_PIVOT, 0.0), (HIP_Y, 0.66), (CHEST_PITCH, 0.4), (KNEES, 0.9), (HEAD_NOD, 0.25)]).arms(0.3, 1.4, 0.25);
                (self.balanced(p, balance.x, balance.v, false), 1.0)
            }
            State::Down { since, .. } => (FALLS[self.fall.0][usize::from(self.fall.1 < 0.0)].pose(since), 1.5 + 1.4 * ((since - 0.05) / 0.12).clamp(0.0, 1.0)),
        };
        (p, quick)
    }

    fn rolling(&mut self, s: &Skater, pad: &Pad, way: f32, speed: f32, dt: f32) -> Pose {
        let crouch = s.crouch;
        // Up to speed he's never quite upright: half way down already.
        let fast = ((speed - 3.0) / 6.0).clamp(0.0, 1.0) * 0.35;
        let mut p = looking(ride(), way).mix(&down_low(way), crouch.max(fast));
        // A push: one boot on the deck, the other down beside it, back along it as the ground goes, and round. Broken off, it runs on to
        // its end by itself, from wherever the boot was.
        self.push = match (s.kick, self.push) {
            (Some(k), _) if !k.done() => Some(k),
            // Broken off before it was down: it just goes back.
            (_, Some(k)) if k.t < feel::KICK_SWING => None,
            (_, push) => push.map(|k| Kick { t: k.t + dt, ..k }),
        };
        self.push = self.push.filter(|k| k.t < feel::KICK_SWING + k.down + BACK_ON);
        if let Some(kick) = self.push {
            let (t, down) = (kick.t - feel::KICK_SWING, kick.down);
            // From in front of his hip to behind it, with his weight going forward over it.
            let half = speed.min(feel::KICK_FAR / down) * down / 2.0;
            let u = (t / down).clamp(0.0, 1.0);
            let (x, y, point) = if t < 0.0 {
                let u = -t / feel::KICK_SWING;
                (half * (1.0 - 0.7 * u * u), 0.17 * (u * PI * 0.62).sin(), -0.25 * (1.0 - u))
            } else if t <= down {
                (half * (1.0 - 2.0 * u), 0.0, 0.75 * ((u - 0.55) / 0.45).max(0.0))
            } else {
                let u = ((t - down) / BACK_ON).min(1.0);
                (-half * (1.0 - u * u * 1.2), 0.3 * (u * PI).sin().powf(0.8) + 0.12 * u, 0.75 * (1.0 - u))
            };
            let pusher = if way > 0.0 { 0 } else { 1 };
            let q = pushing(way, [(x - 0.02) * way, y], 1.0 - 2.0 * u).with(&[(HIP_Y, 0.56 + 0.06 * (t / feel::KICK_SWING).min(0.0).abs()), (HEAD_LOOK, -0.4 * way), (FOOT[pusher] + POINT, point)]).plus(&[(HIP_X, 0.1 * (0.5 - u) * way)]);
            let k = ((t + feel::KICK_SWING) / 0.12).min((down + BACK_ON - t) / 0.16).clamp(0.0, 1.0) * (1.0 - crouch * 3.0).max(0.0);
            p = p.mix(&q, k * k * (3.0 - 2.0 * k));
        }
        // Down from something: right down in it, and up.
        let (t, hard) = self.down;
        if t < 0.5 {
            let k = if t < 0.07 { t / 0.07 } else { 1.0 - ((t - 0.07) / 0.38).clamp(0.0, 1.0) };
            p = p.mix(&looking(squat(), way), k * k * (3.0 - 2.0 * k) * (0.35 + 0.65 * hard));
        }
        // Braking, the board slid across the way he's going, and him leant back off it.
        if pad.brake && speed > 1.2 {
            p = p.mix(&ride().with(&[(HIP_Y, 0.58), (HIP_Z, 0.14), (HIP_PITCH, -0.2), (CHEST_PITCH, 0.3), (HEAD_LOOK, 0.9 * way), (KNEES, 0.8)]).arms(0.9, 0.9, 0.4).plus(&[(ROOT_YAW, -1.25 * way)]), 0.9);
        }
        let p = self.alive(p, (speed / 5.0).min(1.0));
        self.leant(p, way, speed, dt)
    }

    /// Never quite still: his weight going a little from one foot to the other, his arms after it, `k` of the way.
    fn alive(&self, p: Pose, k: f32) -> Pose {
        let w = |from: f32| moves::wobble(self.t * 0.62 + from) * k;
        p.plus(&[
            (HIP_X, 0.014 * w(0.0)),
            (HIP_Y, 0.01 * w(2.1)),
            (CHEST_PITCH, 0.03 * w(2.3)),
            (CHEST_YAW, 0.04 * w(5.0)),
            (A0 + RAISE, 0.08 * w(0.3)),
            (A1 + RAISE, -0.08 * w(0.3)),
            (A0 + SWING, 0.07 * w(7.0)),
            (A1 + SWING, 0.07 * w(9.0)),
            (HEAD_LOOK, 0.05 * w(11.0)),
        ])
    }

    /// Leant into his turn, from his wheels up, the tighter and the faster the more; into it and out of it in his own time, so that a
    /// touch of the stick hardly shows. The inside of it's the other side of his board if he's going tail first (`way` -1). Toward his
    /// toes he goes over them, chest down; toward his heels he sits back. The board under him tips on its trucks, a little, and its
    /// wheels stay down.
    fn leant(&mut self, p: Pose, way: f32, speed: f32, dt: f32) -> Pose {
        let want = (self.turning * way * 0.21).clamp(-0.36, 0.36) * (speed / 6.0).min(1.0);
        self.lean += (want - self.lean) * ease(dt, 0.13);
        let lean = self.lean;
        let k = lean.abs() / 0.4;
        over_it(p.with(&[(ROOT_PIVOT, 0.0)]).plus(&[(CHEST_PITCH, 0.55 * lean)])).plus(&[
            (ROOT_ROLL, -lean),
            (B_ROLL, lean * 0.85),
            (HIP_Y, -0.06 * k),
            (A0 + RAISE, 0.35 * k),
            (A1 + RAISE, 0.35 * k),
            (A0 + SWING, 0.5 * lean),
            (A1 + SWING, 0.5 * lean),
            // A boot that's off the board's on the ground, which hasn't tipped.
            (F0 + FY, -p.0[F0 + FZ] * lean.tan()),
            (F1 + FY, -p.0[F1 + FZ] * lean.tan()),
        ])
    }

    fn flying(&mut self, s: &Skater, pad: &Pad, since: f32, vert: bool, spin: f32, way: f32) -> (Pose, f32) {
        // Up out of the pop, knees up under him; and legs down for the ground as it comes.
        let high = if vert { 0.3 } else { 0.22 };
        let mut p = looking(tuck(high), way);
        if vert {
            // Out over it he opens up; on the way down, his eyes on where he's going in.
            p = p.with(&[(HIP_Y, 0.82), (CHEST_PITCH, 0.3), (HEAD_NOD, if s.v[1] < 0.0 { 0.1 } else { -0.3 })]).arms(0.3, 1.2, 0.5);
        }
        p = self.alive(p, 1.6);
        let mut quick = 1.0;
        if since < 0.15 && !vert {
            let k = 1.0 - (since / 0.15);
            p = p.mix(&popping(way), k);
            quick = 1.8;
        }
        // Spinning, his arms come in, and his shoulders lead.
        let k = (spin.abs() / 7.0).clamp(0.0, 1.0);
        if k > 0.05 {
            p = p.mix(&p.with(&[(CHEST_YAW, 0.45 * spin.signum()), (HEAD_LOOK, 0.75 * spin.signum()), (CHEST_PITCH, 0.45)]).arms(0.8, 0.5, 1.4), k);
        }
        // What he's going to slide, he's turned across before he's on it.
        if let Some(t) = pad.trick.filter(|t| pad.grind && t.sort() == Sort::Slide) {
            p = p.with(&[(ROOT_YAW, across(t))]);
        }
        let coming = 1.0 - ((self.ground_in - 0.05) / 0.17).clamp(0.0, 1.0);
        let legs = reach().with(&[(CHEST_YAW, 0.2 * spin.signum() * k), (HEAD_LOOK, p.0[HEAD_LOOK]), (HEAD_NOD, 0.05)]);
        match &s.doing {
            Some(d) if d.trick.sort() == Sort::Grab => {
                self.last_grab = d.trick;
                let g = grabbing(d.trick);
                let g = if d.trick == Trick::HoldingIt { g } else { g.with(&[(HEAD_LOOK, g.0[HEAD_LOOK] + 0.4 * spin.signum() * k)]) };
                let on = (d.t / 0.16).clamp(0.0, 1.0) * d.off.map_or(1.0, |o| 1.0 - ((d.t - o) / LET_GO).clamp(0.0, 1.0));
                (p.mix(&g, on * on * (3.0 - 2.0 * on)), 1.6)
            }
            Some(d) => match turning(d) {
                // The trick's own keys, and into them and out of them quickly; his head round where he's spinning to.
                Some(t) => (t.plus(&[(HEAD_LOOK, 0.5 * spin.signum() * k), (B_Y, high - 0.2)]), 1.0 + 4.0 * (d.t / 0.12).min(1.0)),
                None => (p, quick),
            },
            None => (p.mix(&legs, coming * coming), quick + coming),
        }
    }

    /// `p`, with his balance as far over as `x` (and going `v`): the board tipped with it, his arms and his hips the other way.
    fn balanced(&self, p: Pose, x: f32, v: f32, lengthways: bool) -> Pose {
        let x = x.clamp(-1.0, 1.0);
        let wave = (v * 0.5).clamp(-0.6, 0.6);
        if lengthways {
            p.plus(&[
                (B_PITCH, -0.16 * x),
                (HIP_X, 0.07 * x),
                (CHEST_ROLL, -0.14 * x),
                (A0 + RAISE, 0.5 * x + wave),
                (A1 + RAISE, -0.5 * x - wave),
                (A0 + SWING, 0.35 * wave),
                (A1 + SWING, -0.35 * wave),
                (HEAD_TILT, 0.1 * x),
            ])
        } else {
            // Which way's over, across the board: toward his front, for a balance gone that way.
            p.plus(&[
                (ROOT_ROLL, -0.34 * x),
                (B_ROLL, 0.2 * x),
                (HIP_Z, 0.06 * x),
                (CHEST_PITCH, -0.32 * x),
                (A0 + SWING, 0.9 * x + wave),
                (A1 + SWING, 0.9 * x - wave),
                (A0 + RAISE, 0.25 * x.abs()),
                (A1 + RAISE, 0.25 * x.abs()),
                (HEAD_NOD, 0.12 * x),
            ])
        }
    }

    /// Every part of him on toward `to`, for `dt`: the board and his hips at once, his chest, head and arms each a little after.
    fn toward(&mut self, to: &Pose, quick: f32, dt: f32) {
        self.pose = after(&self.pose, to, quick, dt);
    }
}

/// `p` on toward `to` for `dt`, each part of him in its own time (`quick`: how many times as fast as usual). What turns goes the
/// short way round.
pub fn after(p: &Pose, to: &Pose, quick: f32, dt: f32) -> Pose {
    let mut out = *p;
    for c in 0..N {
        let mut from = p.0[c];
        if matches!(c, ROOT_YAW | ROOT_TILT | ROOT_ROLL | B_YAW | B_PITCH | B_ROLL) {
            from = to.0[c] - near(to.0[c] - from);
        }
        let tau = match c {
            // Where it is that the board turns about is said, not gone to; and so's what's in his hand.
            B_PX | B_PY | B_FREE | PROP | ROOT_HEAD | WHEELS => 0.0,
            _ if BOARD.contains(&c) => 0.028,
            _ if (F0..F0 + 8).contains(&c) || (F1..F1 + 8).contains(&c) => 0.026,
            // Round to a slide and back, in the same time whatever else he's quick at; but a trick's own turns as it has them.
            ROOT_YAW if quick < 3.0 => 0.095 * quick,
            HEAD_NOD | HEAD_LOOK | HEAD_TILT => 0.09,
            CHEST_PITCH | CHEST_YAW | CHEST_ROLL => 0.05,
            _ if c == A0 + ELBOW || c == A1 + ELBOW => 0.085,
            _ if (A0..A0 + 8).contains(&c) || (A1..A1 + 8).contains(&c) => 0.065,
            _ => 0.042,
        };
        out.0[c] = if tau == 0.0 { to.0[c] } else { from + (to.0[c] - from) * ease(dt, tau / quick) };
    }
    // The board's middle isn't where it was if what it turns about has just changed: kept where it's seen to be.
    if (p.0[B_PX] - to.0[B_PX]).abs() > 1e-4 {
        let (s, c) = p.0[B_PITCH].sin_cos();
        let d = to.0[B_PX] - p.0[B_PX];
        out.0[B_X] += d * (c - 1.0) * 0.5;
        out.0[B_Y] += d * s * 0.5;
    }
    out
}

/// How far up a pose has the middle of him: for where to look.
pub fn middle(p: &Pose, at: &Xf) -> V3 {
    at.pt([p.0[HIP_X], p.0[HIP_Y] + 0.15, p.0[HIP_Z]])
}

/// Where somebody stood upright at `at` is, facing `h`.
pub fn facing(at: V3, h: f32) -> Xf {
    Xf::stood(at, crate::level::way(h - FRAC_PI_2), UP)
}
