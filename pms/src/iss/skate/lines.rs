//! Lines put together from legs: the back lane's (park.rs's notes), each a list of what he does there, worked out a step at a
//! time by the sim (park.rs's `Going`), then keyed pose to pose at the moments it says, as moves.rs keys the park's first lines.
//!
//! - **Legs.** Pushes to speed up; a grind (onto a rail, a ledge, a handrail, along it, off it, and a flip out of it or not); a
//!   manual across a pad; a quarter pipe's air, a grab and half a turn to come back down it nose first. Between
//!   them, round on carves to where the next begins (`Going::route`, round whatever stands); after the last, home.
//! - **Nothing faked.** Up a bank he's slower by what the climb takes, down a handrail faster by what the drop gives; a quarter
//!   pipe's air is as high as the speed he brings to it. He pushes to make up what a climb cost him.
//! - **His turn and the board's.** A line keeps count of how far round his body's turned (half a turn for each quarter pipe) and
//!   of the board's flips (a whole turn each), so every key goes on from the last; and at home it turns him the rest of the way to
//!   face the camera, as a slide to a stop does (the end's to the number, as every move's).
//! - **Nose first.** Every leg starts with him going the way his board's nose points (`Going::facing` turns the way round when a
//!   quarter pipe's sent him back down it): he pushes only then, as a skater does.

use std::f32::consts::{PI, TAU};
use std::sync::LazyLock;

use super::moves::Ease::{Back, Flow, In, InOut, Lin, Out};
use super::moves::{BACK, Clip, Ease, Kind, Poise, Stance, Take, about, crouch, hover, planted, pop, push_from_to, pushing, reach, ride, squat, touch, tuck, within, wobble};
use super::park::{self, Edge, Going, Grinded, Home, Put, Routed, Wall};
use super::rig::ch::*;
use super::rig::{AXLE, DECK, HALF_WIDE, Pose};
use super::tricks::Trick;

/// What he does along a rail or a ledge: the grinds, on his trucks (both, the back one, the front one, the board skewed this way
/// or that, its other end over one side or the other, up or hanging down); and the slides, on the deck, the board across what he
/// slides (its middle, its nose or tail, or on the tail or nose with the board stood up). As skaters set them (which truck, which way the board's skewed, nose up or down).
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Grind {
    FiftyFifty,
    FiveO,
    Nosegrind,
    Crooked,
    Boardslide,
    /// The back truck on it, the front one dipped over the near side, the deck's edge down at it.
    Smith,
    /// The back truck on it, the front one over the far side, its nose down past it.
    Feeble,
    /// A crooked grind skewed the other way, the tail over the far side.
    Overcrook,
    /// A feeble with the nose up.
    Salad,
    /// A smith with the nose up, over the near side but not down at it.
    Suski,
    /// The front truck on it, the tail hanging down the near side; and down the far side.
    Willy,
    Losi,
    /// Across it on the deck's middle, the board turned the other way round.
    Lipslide,
    /// Across it on the nose; on the tail.
    Noseslide,
    Tailslide,
    /// Across it on the tail, the back wheels over it and the nose stood up; on the nose, the tail stood up.
    Bluntslide,
    Noseblunt,
}

impl Grind {
    /// Every one, to deal from.
    pub(super) const ALL: [Grind; 17] = [
        Grind::FiftyFifty,
        Grind::FiveO,
        Grind::Nosegrind,
        Grind::Crooked,
        Grind::Boardslide,
        Grind::Smith,
        Grind::Feeble,
        Grind::Overcrook,
        Grind::Salad,
        Grind::Suski,
        Grind::Willy,
        Grind::Losi,
        Grind::Lipslide,
        Grind::Noseslide,
        Grind::Tailslide,
        Grind::Bluntslide,
        Grind::Noseblunt,
    ];

    fn trick(self) -> Trick {
        match self {
            Grind::FiftyFifty => Trick::FiftyFifty,
            Grind::FiveO => Trick::FiveO,
            Grind::Nosegrind => Trick::Nosegrind,
            Grind::Crooked => Trick::Crooked,
            Grind::Boardslide => Trick::Boardslide,
            Grind::Smith => Trick::Smith,
            Grind::Feeble => Trick::Feeble,
            Grind::Overcrook => Trick::Overcrook,
            Grind::Salad => Trick::Salad,
            Grind::Suski => Trick::Suski,
            Grind::Willy => Trick::Willy,
            Grind::Losi => Trick::Losi,
            Grind::Lipslide => Trick::Lipslide,
            Grind::Noseslide => Trick::Noseslide,
            Grind::Tailslide => Trick::Tailslide,
            Grind::Bluntslide => Trick::Bluntslide,
            Grind::Noseblunt => Trick::Noseblunt,
        }
    }

    /// How far round across what he slides the board is turned (and he with it): none for a grind, a quarter turn for a slide.
    fn turn(self) -> f32 {
        use std::f32::consts::FRAC_PI_2;
        match self {
            Grind::Boardslide | Grind::Noseslide | Grind::Noseblunt => -FRAC_PI_2,
            Grind::Lipslide | Grind::Tailslide | Grind::Bluntslide => FRAC_PI_2,
            _ => 0.0,
        }
    }

    /// How far his wheels' bottom is under the top of what he grinds: on his trucks, or on the deck.
    fn sink(self) -> f32 {
        if self.turn() != 0.0 { park::ON_DECK } else { park::ON_TRUCKS }
    }

    /// The board and him as he grinds, from any pose of him on it: on which truck, the board's nose up or down, skewed, turned
    /// across; on a slide off its nose or tail, the board slid along itself to put that over what he slides, and him with it.
    fn shape(self, p: Pose) -> Pose {
        // How far along the board a nose or tail slide's edge is from its middle, and a blunt's.
        const END: f32 = 0.33;
        const BLUNT: f32 = 0.36;
        let ended = |p: Pose, at: f32, pitch: f32| about(p, at, 0.0).with(&[(B_X, -at), (B_PITCH, pitch)]).plus(&[(HIP_X, -at * 0.8), (ROOT_YAW, self.turn())]);
        match self {
            Grind::FiftyFifty => p,
            Grind::FiveO => about(p, -AXLE, 0.0).with(&[(B_PITCH, 0.22)]),
            Grind::Nosegrind => about(p, AXLE, 0.0).with(&[(B_PITCH, -0.2)]),
            Grind::Crooked => about(p, AXLE, 0.0).with(&[(B_PITCH, -0.14)]).plus(&[(ROOT_YAW, 0.35)]),
            Grind::Overcrook => about(p, AXLE, 0.0).with(&[(B_PITCH, -0.14)]).plus(&[(ROOT_YAW, -0.35)]),
            Grind::Smith => about(p, -AXLE, 0.0).with(&[(B_PITCH, -0.12), (B_YAW, 0.28), (B_ROLL, 0.3)]),
            Grind::Feeble => about(p, -AXLE, 0.0).with(&[(B_PITCH, -0.12), (B_YAW, -0.3), (B_ROLL, -0.25)]),
            Grind::Salad => about(p, -AXLE, 0.0).with(&[(B_PITCH, 0.2), (B_YAW, -0.3)]),
            Grind::Suski => about(p, -AXLE, 0.0).with(&[(B_PITCH, 0.2), (B_YAW, 0.3)]),
            Grind::Willy => about(p, AXLE, 0.0).with(&[(B_PITCH, 0.15), (B_YAW, 0.3), (B_ROLL, 0.2)]),
            Grind::Losi => about(p, AXLE, 0.0).with(&[(B_PITCH, 0.15), (B_YAW, -0.3), (B_ROLL, -0.2)]),
            Grind::Boardslide | Grind::Lipslide => p.plus(&[(ROOT_YAW, self.turn())]),
            Grind::Noseslide => ended(p, END, 0.1),
            Grind::Tailslide => ended(p, -END, -0.1),
            Grind::Bluntslide => ended(p, -BLUNT, 0.55),
            Grind::Noseblunt => ended(p, BLUNT, -0.55),
        }
    }

    /// Him held there, balancing: his weight over whatever's on it.
    fn pose(self) -> Pose {
        let back = going(ride()).with(&[(HIP_X, -0.18), (HIP_Y, 0.72), (CHEST_PITCH, 0.3), (KNEES, 0.85)]).arms(0.1, 1.3, 0.3);
        let front = going(ride()).with(&[(HIP_X, 0.15), (HIP_Y, 0.72), (CHEST_PITCH, 0.38), (KNEES, 0.9)]).arm(0, -0.3, 1.2, 0.3).arm(1, 0.5, 1.4, 0.2).on(1, 0.3);
        let across = ride().with(&[(HIP_Y, 0.66), (HIP_X, 0.0), (CHEST_PITCH, 0.45), (KNEES, 1.0)]).arm(0, 0.2, 1.4, 0.3).arm(1, 0.2, 1.4, 0.3);
        let p = match self {
            Grind::FiftyFifty => going(ride()).with(&[(HIP_Y, 0.68), (CHEST_PITCH, 0.4), (KNEES, 0.95)]).arm(0, -0.2, 1.3, 0.3).arm(1, 0.3, 1.3, 0.3),
            Grind::FiveO | Grind::Salad | Grind::Suski => back,
            // Low over it, an arm down toward it.
            Grind::Smith | Grind::Feeble => back.with(&[(HIP_Y, 0.64), (CHEST_PITCH, 0.5), (KNEES, 1.1), (CHEST_ROLL, if self == Grind::Smith { 0.15 } else { -0.15 })]).arm(0, 0.4, 0.5, 0.4),
            Grind::Nosegrind => front,
            // Lower, for the tail that's down and over: the back foot has further to go.
            Grind::Willy | Grind::Losi => front.with(&[(HIP_Y, 0.62), (KNEES, 1.05)]),
            Grind::Crooked | Grind::Overcrook => going(ride()).with(&[(HIP_X, 0.12), (HIP_Y, 0.7), (CHEST_PITCH, 0.36), (CHEST_YAW, if self == Grind::Crooked { 0.2 } else { -0.2 }), (KNEES, 0.95)]).arm(0, -0.2, 1.3, 0.3).arm(1, 0.6, 1.2, 0.3).on(1, 0.3),
            Grind::Boardslide | Grind::Lipslide => across,
            Grind::Noseslide | Grind::Noseblunt => across.with(&[(CHEST_PITCH, 0.55), (KNEES, 0.9)]).arm(1, 0.6, 1.3, 0.2),
            Grind::Tailslide | Grind::Bluntslide => across.with(&[(CHEST_PITCH, 0.3), (KNEES, 1.1)]).arm(0, -0.4, 1.4, 0.2),
        };
        self.shape(p)
    }
}

/// What he pops out of something with, or does on the flat: the board flipped about its length, spun about the vertical, both, or
/// neither.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Flip {
    Ollie,
    Kickflip,
    Heelflip,
    ShoveIt,
    Tre,
}

impl Flip {
    fn trick(self) -> Trick {
        match self {
            Flip::Ollie => Trick::Ollie,
            Flip::Kickflip => Trick::Kickflip,
            Flip::Heelflip => Trick::Heelflip,
            Flip::ShoveIt => Trick::ShoveIt,
            Flip::Tre => Trick::TreFlip,
        }
    }

    /// The board's turns: about its length, and about the vertical.
    fn turns(self) -> (f32, f32) {
        match self {
            Flip::Ollie => (0.0, 0.0),
            Flip::Kickflip => (TAU, 0.0),
            Flip::Heelflip => (-TAU, 0.0),
            Flip::ShoveIt => (0.0, TAU),
            Flip::Tre => (TAU, TAU),
        }
    }

    /// How hard he pops out of a grind or a manual for it, m/s up: harder for what needs time in the air.
    fn pop(self) -> f32 {
        if self == Flip::Ollie { 1.5 } else { 2.8 }
    }
}

/// What he grabs over a quarter pipe's coping.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Grab {
    Indy,
    Melon,
    Method,
}

impl Grab {
    fn trick(self) -> Trick {
        match self {
            Grab::Indy => Trick::Indy,
            Grab::Melon => Trick::Melon,
            Grab::Method => Trick::Method,
        }
    }

    /// Him in it: the back hand at his toes; the front hand at his heels; that, the board pulled up behind him, his knees bent hard.
    fn pose(self) -> Pose {
        match self {
            Grab::Indy => tuck(0.4).with(&[(HIP_Y, 0.8), (CHEST_PITCH, 0.95), (CHEST_ROLL, 0.25), (HEAD_NOD, -0.5), (KNEES, 1.2)]).arm(0, 0.9, 0.2, 0.5).grab(0, 1.0, [-0.05, DECK - 0.02, -HALF_WIDE]).arm(1, -0.3, 2.1, 0.2),
            Grab::Melon => tuck(0.42).with(&[(HIP_Y, 0.8), (CHEST_PITCH, 0.9), (CHEST_ROLL, -0.2), (HEAD_NOD, -0.45), (KNEES, 1.25)]).arm(1, 0.9, 0.3, 0.5).grab(1, 1.0, [0.02, DECK - 0.02, HALF_WIDE]).arm(0, -0.4, 2.0, 0.2),
            Grab::Method => tuck(0.46).with(&[(HIP_Y, 0.84), (CHEST_PITCH, 0.6), (CHEST_ROLL, -0.35), (HEAD_NOD, -0.2), (KNEES, 1.4), (B_ROLL, -0.6)]).arm(1, 1.0, 0.4, 0.4).grab(1, 1.0, [0.0, DECK - 0.02, HALF_WIDE]).arm(0, -0.6, 2.2, 0.15),
        }
    }
}

/// A leg of a line.
#[derive(Clone, Copy, Debug)]
pub(super) enum Leg {
    /// Pushes on the flat, straight on, to this speed.
    Push(f32),
    /// Onto this, along it, and off it with a flip or not.
    Grind(Edge, Grind, Flip),
    /// Up onto a pad, a manual along it (on the nose, or not), and off it with a flip or not.
    Manual(Edge, bool, Flip),
    /// Up a quarter pipe (its foot, rising along its heading; its radius), a grab over its coping, half a turn.
    Quarter(Put, f32, Grab),
}

/// What happened, as the sim had it, for the keys.
enum Event {
    Pushes(Vec<(f32, f32)>),
    /// A way round to the next leg, and the pushes on its straight.
    Route(Routed, Vec<(f32, f32)>),
    Grind(Grinded, Grind, Flip),
    Manual(Grinded, bool, Flip),
    Quarter(Wall, Grab),
}

/// A line worked out: its way, what happened along it, and the way home.
pub(super) struct Composed {
    pub way: park::Way,
    events: Vec<Event>,
    home: Home,
    manual: bool,
    /// Whether a way round anywhere on it went through what stands (`Going::stuck`).
    stuck: bool,
}

/// How far a line's carves between its legs go round, at the least.
const TURN: f32 = 5.0;

/// How fast he pushes up to for what's next on a line, in m/s (about 25 mph, a skate game's pace more than a park's);
/// and how fast he may come at a quarter pipe's foot at the most, its air as big as that makes it (a skate game's, three metres
/// or so over the coping of the back lane's, not five; the street's smaller ones, steeper at their lip, about as much).
const PUSHED: f32 = 11.0;
const QUARTER_MOST: f32 = 9.0;

/// The legs worked out, one after the other: pushed off to the right to begin, as the park's first line is; home from `side`
/// (as `Going::home` has it), with `manual` seconds of a manual on the run in. `seed` is the hand on the stick's (`Going::seed`):
/// each line steered a little differently.
fn compose(legs: &[Leg], side: f32, manual: f32, seed: i64) -> Composed {
    compose_round(legs, side, manual, seed, &park::line_pieces())
}

/// The same, round `pieces` besides what stands.
fn compose_round(legs: &[Leg], side: f32, manual: f32, seed: i64, pieces: &[park::Piece]) -> Composed {
    let pieces = pieces.to_vec();
    let mut g = Going::default();
    g.seed = seed;
    let mut pushes = g.pushed(1.0, 2.05);
    let mut events = vec![Event::Pushes(pushes.clone())];
    // How far round his body's turned: half a turn for each quarter pipe.
    let mut yaw = 0.0f32;
    for leg in legs {
        let (off, back) = g.own_turn();
        debug_assert!((yaw + off).cos() * if back { -1.0 } else { 1.0 } > 0.99, "{leg:?}: his nose first");
        match *leg {
            Leg::Push(to) => {
                // Not the moment he lands: up out of the landing first (out of a quarter pipe, a little longer: its last key's
                // half a second after its foot).
                let roll = match events.last() {
                    Some(Event::Pushes(_)) => 0.0,
                    Some(Event::Quarter(..)) => 0.6,
                    _ => 0.45,
                };
                // And only as many pushes (each worth 0.8 m/s at most, three quarters of a second's roll each) as the run they
                // take has room for, straight on the way he's going: the way round to the next goes round what's ahead.
                let v = g.v.abs();
                let going = g.h + if g.v < 0.0 { PI } else { 0.0 };
                let each = to.max(v) * 0.75;
                let room = (1..=((to - v) / 0.8).max(0.0).ceil() as usize).rev().find(|n| park::clear_ahead([g.x, g.z], going, v * roll + *n as f32 * each + 1.0, &pieces));
                let Some(n) = room else { continue };
                if roll > 0.0 {
                    g.roll_for(0.0, roll);
                }
                let p = g.push_to(to.min(v + 0.8 * n as f32));
                pushes.extend(p.iter().copied());
                events.push(Event::Pushes(p));
            }
            Leg::Grind(e, kind, out) => {
                coming_at(&mut g, e, &pieces, &mut events);
                // A boardslide down a handrail a little higher on it than along a flat one: the deck's middle on its top, as the
                // board comes down onto it across its slope.
                let sink = if kind.turn() != 0.0 && e.slope().abs() > 0.05 { park::ON_TRUCKS } else { kind.sink() };
                let m = g.grind(e, sink, out.pop(), 0.6, &park::lane_ground);
                // Off a handrail, fast and down its slope, there's no time in the air for a flip: an ollie.
                let out = if m.down - m.off < 0.5 { Flip::Ollie } else { out };
                events.push(Event::Grind(m, kind, out));
            }
            Leg::Manual(e, nose, out) => {
                coming_at(&mut g, e, &pieces, &mut events);
                let m = g.grind(e, 0.0, out.pop(), 0.0, &park::lane_ground);
                events.push(Event::Manual(m, nose, out));
            }
            Leg::Quarter(foot, r, grab) => {
                let [dx, dz] = park::dir(foot.h);
                let lead = 4.0;
                lined_up(&mut g, [foot.at[0] - dx * lead, foot.at[1] - dz * lead], foot.h, &pieces, &mut events);
                // Down to what a quarter pipe takes, before its foot: as gently as there's room for.
                let left = (foot.at[0] - g.x) * dx + (foot.at[1] - g.z) * dz;
                let long = ((left - 1.0) / g.v.abs()).min(0.6);
                if g.v.abs() > QUARTER_MOST && long > 0.05 {
                    g.speed_to(QUARTER_MOST, long);
                }
                let w = g.quarter(foot.at, r);
                yaw += PI;
                g.facing();
                events.push(Event::Quarter(w, grab));
            }
        }
    }
    for e in &events {
        if let Event::Route(_, p) = e {
            pushes.extend(p.iter().copied());
        }
    }
    pushes.sort_by(|a, b| a.0.total_cmp(&b.0));
    let stuck = g.stuck;
    let (way, home) = g.home(side, manual, 0.6, pushes, &pieces);
    Composed { way, events, home, manual: manual > 0.0, stuck }
}

/// Round to where he comes straight at `e`, far enough out to pop onto it; and further, off whatever ground leads up to it (a
/// bank and a plaza), so that he climbs it straight.
fn coming_at(g: &mut Going, e: Edge, pieces: &[park::Piece], events: &mut Vec<Event>) {
    let mut lead = 7.0f32;
    let mut climbs = false;
    while park::lane_ground(e.lead(lead)[0], e.lead(lead)[1]) > 1e-3 {
        lead += 0.5;
        climbs = true;
    }
    if climbs {
        lead += 2.6;
    }
    lined_up(g, e.lead(lead), e.heading(), pieces, events);
}

/// Round to `to`, heading `h`; unless he's already on the line through it that way, short of it or nearly.
fn lined_up(g: &mut Going, to: [f32; 2], h: f32, pieces: &[park::Piece], events: &mut Vec<Event>) {
    g.facing();
    let [dx, dz] = park::dir(h);
    let (px, pz) = (to[0] - g.x, to[1] - g.z);
    let (ahead, across) = (px * dx + pz * dz, -px * dz + pz * dx);
    let turned = (g.h - h + PI).rem_euclid(TAU) - PI;
    // (Straight on only if nothing stands between: the back lane's flat bar, between its handrail and its pad, does.)
    if turned.abs() < 0.03 && across.abs() < 0.05 && ahead > -3.0 && park::clear_ahead([g.x, g.z], h, ahead.max(0.0), pieces) {
        return;
    }
    let v = g.v.abs();
    let r = g.route(to, h, TURN, v, pieces);
    events.push(Event::Route(r, g.made()));
}

// --- His body ---------------------------------------------------------------------------------------------------------------------

/// His arms' channels.
const A0: usize = ARM[0];
const A1: usize = ARM[1];

/// Looking where he's going: over his front shoulder.
fn going(p: Pose) -> Pose {
    p.with(&[(HEAD_LOOK, -0.8)])
}

fn rolling() -> Pose {
    going(ride()).with(&[(CHEST_YAW, -0.15)])
}

/// Into a carve, low, looking round it, arms out for it.
fn carving(way: f32) -> Pose {
    going(ride()).with(&[(HIP_Y, 0.66), (CHEST_PITCH, 0.32), (KNEES, 0.75), (CHEST_YAW, -0.25 * way)]).arms(0.2, 0.75, 0.45)
}

fn low(p: Pose) -> Pose {
    p.arms(-0.2, 0.45, 0.4)
}

fn sprung(p: Pose) -> Pose {
    p.plus(&[(HIP_Y, -0.02)]).arms(0.1, 0.6, 0.4)
}

fn popping(p: Pose) -> Pose {
    p.arms(0.4, 0.9, 0.45)
}

/// Feet off the board and over it while it turns under him, arms up.
fn waiting() -> Pose {
    hover(tuck(0.2), 0.52).with(&[(HIP_Y, 0.84), (CHEST_PITCH, 0.45), (HEAD_NOD, 0.1)]).arms(0.2, 1.45, 0.3)
}

/// A manual's balance: on the back wheels, or the front.
fn manual_pose(nose: bool) -> Pose {
    if nose {
        about(going(ride()), AXLE, 0.0).with(&[(B_PITCH, -0.25), (HIP_X, 0.2), (HIP_Y, 0.74), (CHEST_PITCH, 0.34), (CHEST_ROLL, -0.14), (KNEES, 0.9)]).arm(0, -0.3, 1.2, 0.3).arm(1, 0.5, 1.4, 0.2).on(1, 0.3)
    } else {
        about(going(ride()), -AXLE, 0.0).with(&[(B_PITCH, 0.27), (HIP_X, -0.25), (HIP_Y, 0.74), (CHEST_PITCH, 0.3), (CHEST_ROLL, 0.12), (KNEES, 0.9)]).arms(0.1, 1.35, 0.25)
    }
}

/// Turned `k` half turns round his own way.
fn turned(p: Pose, k: f32) -> Pose {
    p.plus(&[(ROOT_YAW, k * PI)])
}

/// The keys as they're made: how far round his body's turned by now, and the board's flips and spins, which every key has on top
/// of its pose; when the last was (a key too soon after it is left out, as the way home's are); and when he'd be back up rolling
/// after a landing, if nothing comes first (the crouch for the next pop can).
struct Body {
    take: Option<Take>,
    yaw: f32,
    roll: f32,
    spin: f32,
    last: f32,
    settle: Option<f32>,
}

impl Body {
    fn key(&mut self, t: f32, ease: Ease, p: Pose) {
        if let Some(s) = self.settle.take().filter(|s| *s + 0.15 < t) {
            self.key(s, InOut, rolling());
        }
        if t > self.last + 0.02 {
            let p = p.plus(&[(ROOT_YAW, self.yaw), (B_ROLL, self.roll), (B_YAW, self.spin)]);
            self.take = self.take.take().map(|k| k.key(t, ease, p));
            self.last = t;
        }
    }

    /// Pushes on the flat, from when to when each foot's down (`p`), on way `w`; rolling after the last.
    fn pushes(&mut self, w: &park::Way, p: &[(f32, f32)]) {
        for (i, &(from, until)) in p.iter().enumerate() {
            let (down, up) = push_from_to(w.along(until) - w.along(from));
            self.key(from, InOut, pushing(1.0, [down, 0.0], 1.0));
            self.key(until, Lin, pushing(1.0, [up, 0.0], -1.0));
            self.key(until + 0.13, Out, pushing(1.0, [up - 0.06, 0.24], -0.6).with(&[(FOOT[0] + POINT, 0.7), (HIP_Y, 0.66)]));
            if i == p.len() - 1 {
                self.key(until + 0.34, InOut, rolling());
            }
        }
    }

    fn then(&mut self, f: impl FnOnce(Take) -> Take) {
        self.take = self.take.take().map(f);
    }

    /// The crouch and the pop at `t`.
    fn popped(&mut self, t: f32) {
        // (Not if he's only just come out of a carve: straight into the spring.)
        if t - 0.2 > self.last + 0.08 {
            self.key(t - 0.2, InOut, low(going(crouch())));
        }
        self.key(t - 0.1, Lin, sprung(going(crouch())));
        self.key(t, InOut, popping(going(pop())));
    }

    /// In the air from `t0` to `t1`, `flip` done in it or nothing, and down: legs out for the ground, the wheels touch, right down,
    /// and up again. When he's down.
    fn air(&mut self, t0: f32, t1: f32, flip: Flip) -> f32 {
        let hang = t1 - t0;
        let (roll, spin) = flip.turns();
        if flip == Flip::Ollie {
            self.key(t0 + 0.14, Out, going(tuck(0.24)).with(&[(B_PITCH, 0.12)]));
            self.key(t0 + hang * 0.6, Flow, going(tuck(0.16)));
        } else {
            self.then(|k| k.call(t0 + 0.06, flip.trick()));
            self.key(t0 + 0.1, Out, hover(going(tuck(0.2)), 0.5).plus(&[(B_ROLL, 0.05 * roll), (B_YAW, 0.05 * spin)]).foot(1, [0.5, 0.42, -0.24]));
            self.key(t0 + hang * 0.42, InOut, waiting().plus(&[(B_ROLL, 0.45 * roll), (B_YAW, 0.45 * spin)]));
            self.key(t0 + hang * 0.74, Lin, waiting().plus(&[(B_ROLL, roll), (B_YAW, spin)]));
            self.roll += roll;
            self.spin += spin;
        }
        self.down(t1);
        t1
    }

    fn down(&mut self, t: f32) {
        self.key(t - 0.1, InOut, going(reach()));
        self.key(t, In, going(touch()));
        self.key(t + 0.1, Out, going(squat()));
        self.settle = Some(t + 0.4);
        self.then(|k| k.puff(t, 0.0, 0.5));
    }
}

/// A line's clip: its body keyed at the moments its way has (`compose`), his pushing foot planted, his balance where he grinds or
/// manuals.
fn keyed(name: &'static str, c: &'static Composed) -> Clip {
    let w = &c.way;
    let mut b = Body { take: Some(Take::new(name, Kind::Line, Stance::OnBoard, Stance::OnBoard).key(0.0, Lin, ride())), yaw: 0.0, roll: 0.0, spin: 0.0, last: 0.0, settle: None };
    // Where he balances: a grind's (its wobble a little quicker) and a manual's.
    let mut grinds: Vec<(f32, f32)> = Vec::new();
    let mut manuals: Vec<(f32, f32, bool)> = Vec::new();
    let mut landed = 0.0f32;
    for e in &c.events {
        match e {
            Event::Pushes(p) => b.pushes(w, p),
            Event::Route(r, p) => {
                b.key((r.turn1 + r.straight) / 2.0, InOut, carving(r.sides[0]));
                b.key(r.straight, InOut, rolling());
                b.pushes(w, p);
                b.key((r.turn2 + r.end) / 2.0, InOut, carving(r.sides[1]));
                b.key(r.end, InOut, rolling());
            }
            Event::Grind(m, kind, out) => {
                let k = *kind;
                // A slide's quarter turn: some of it as he goes up, all of it as he comes down on it.
                let part = |p: Pose, u: f32| p.plus(&[(ROOT_YAW, k.turn() * u)]);
                b.popped(m.pop);
                b.key(m.pop + 0.14, Out, part(going(tuck(0.24)).with(&[(B_PITCH, 0.12)]), 0.4));
                b.key(m.on - 0.12, Flow, k.shape(going(tuck(0.12))));
                b.key(m.on, In, k.shape(going(touch())).arms(0.3, 1.0, 0.4));
                b.key(m.on + 0.1, Out, k.pose().plus(&[(HIP_Y, -0.1)]));
                if m.on + 0.32 < m.off - 0.12 {
                    b.key(m.on + 0.32, Back, k.pose());
                }
                // (Held to a tenth of a second before he pops out, but on one that short: out of it all the while.)
                if m.off - 0.1 > m.on + 0.2 {
                    b.key(m.off - 0.1, Lin, k.pose());
                }
                b.key(m.off, Out, part(going(pop()).with(&[(B_PITCH, 0.2)]), 0.5));
                b.then(|t| t.held(m.on, m.off, k.trick()));
                if m.off - m.on > 0.7 {
                    grinds.push((m.on + 0.3, m.off - 0.1));
                }
                landed = b.air(m.off, m.down, *out);
            }
            Event::Manual(m, nose, out) => {
                let (pitch, hips) = if *nose { (-1.0, 1.0) } else { (1.0, -1.0) };
                let wheels = |p: Pose| if *nose { about(p, AXLE, 0.0) } else { about(p, -AXLE, 0.0) };
                b.popped(m.pop);
                b.key(m.pop + 0.14, Out, going(tuck(0.24)).with(&[(B_PITCH, 0.12)]));
                b.key(m.on - 0.12, Lin, going(tuck(0.1)).with(&[(B_PITCH, 0.1 * pitch)]));
                b.key(m.on, In, wheels(going(touch())).with(&[(B_PITCH, 0.2 * pitch), (HIP_X, 0.16 * hips)]));
                b.key(m.on + 0.14, Out, manual_pose(*nose));
                b.key(m.off - 0.1, Lin, manual_pose(*nose));
                b.key(m.off, InOut, popping(going(pop())));
                b.then(|t| t.held(m.on, m.off, if *nose { Trick::NoseManual } else { Trick::Manual }));
                manuals.push((m.on + 0.14, m.off - 0.1, *nose));
                landed = b.air(m.off, m.down, *out);
            }
            Event::Quarter(wl, grab) => {
                let hang = wl.back_in - wl.lip;
                b.key(wl.up + 0.05, InOut, going(crouch()).with(&[(HIP_Y, 0.58)]).on(0, BACK));
                b.key(wl.lip - 0.12, Out, going(ride()).with(&[(HIP_Y, 0.82), (CHEST_PITCH, 0.15)]).arms(0.4, 1.1, 0.4));
                b.key(wl.lip + 0.14, Out, turned(tuck(0.3).with(&[(HIP_Y, 0.82)]).arms(0.3, 1.2, 0.5), 0.12));
                b.key(wl.lip + hang * 0.4, InOut, turned(grab.pose(), 0.45));
                b.key(wl.lip + hang * 0.7, Flow, turned(grab.pose(), 0.8));
                b.key(wl.back_in - 0.1, InOut, turned(reach().with(&[(HEAD_NOD, -0.3)]), 1.0));
                b.key(wl.back_in, In, turned(touch(), 1.0));
                b.key(wl.back_in + 0.12, Out, turned(squat().with(&[(HIP_Y, 0.5)]), 1.0));
                b.yaw += PI;
                b.key(wl.flat + 0.12, InOut, going(crouch()).with(&[(HIP_Y, 0.6)]).on(0, BACK));
                b.key(wl.flat + 0.5, InOut, rolling());
                b.then(|t| t.call(wl.lip + 0.05, Trick::Half).held(wl.lip + 0.2, wl.back_in - 0.15, grab.trick()).puff(wl.flat, 0.0, 0.3));
                landed = wl.back_in;
            }
        }
    }
    // Home: round on the carves, low into each, the run in (a manual on it, if it has one), and slid to a stop facing the camera.
    let h = &c.home;
    b.key((h.turn1 + h.straight) / 2.0, InOut, carving(h.sides[0]));
    b.key(h.straight, InOut, rolling());
    let homeward: Vec<(f32, f32)> = w.pushes.iter().copied().filter(|(f, _)| (h.straight..h.turn2).contains(f)).collect();
    b.pushes(w, &homeward);
    b.key((h.turn2 + h.run_in) / 2.0, InOut, carving(h.sides[1]));
    b.key(h.run_in, InOut, rolling());
    if c.manual {
        b.key(h.manual, InOut, about(going(ride()), -AXLE, 0.0).with(&[(B_PITCH, 0.1), (HIP_Y, 0.72)]));
        b.key(h.manual + 0.22, InOut, manual_pose(false));
        b.key(h.manual_end, Lin, manual_pose(false));
        b.key(h.manual_end + 0.1, In, about(going(ride()), -AXLE, 0.0).with(&[(HIP_Y, 0.72)]).arms(0.3, 0.9, 0.5));
        b.then(|t| t.held(h.manual + 0.22, h.manual_end, Trick::Manual));
        manuals.push((h.manual + 0.22, h.manual_end, false));
        landed = h.manual_end + 0.1;
    }
    // What's left of a turn to face us: none (the board slid across his way and back), or half of one (slid round).
    let need = -(w.turn_at(w.len()) + b.yaw);
    let rest = (need + PI).rem_euclid(TAU) - PI;
    let crouched = || going(crouch()).with(&[(HIP_Y, 0.62)]).on(0, BACK);
    if rest.abs() < 0.5 {
        let sliding = |turn: f32| crouched().with(&[(HIP_Y, 0.58), (HIP_Z, 0.14), (HIP_PITCH, -0.2), (CHEST_PITCH, 0.3), (HEAD_LOOK, 0.9)]).arms(0.9, 0.9, 0.4).plus(&[(ROOT_YAW, turn)]);
        b.key(h.slide - 0.12, InOut, crouched());
        b.key(h.slide + 0.16, InOut, sliding(-1.2));
        b.key(h.stop - 0.1, Lin, sliding(-1.3));
        b.key(h.stop + 0.2, InOut, crouched().with(&[(HEAD_LOOK, 0.0)]).arms(0.3, 1.0, 0.4));
    } else {
        let way = rest.signum();
        b.key(h.slide - 0.04, Out, going(ride()).with(&[(HIP_Y, 0.66), (CHEST_PITCH, 0.35)]).arms(0.5, 0.6, 0.6));
        b.key(h.slide + 0.1, InOut, crouch().with(&[(HIP_Y, 0.6), (CHEST_YAW, 0.5 * way), (HEAD_LOOK, 0.3)]).on(0, BACK).arm(0, 0.7, 0.9, 0.5).arm(1, -0.5, 0.9, 0.5).plus(&[(ROOT_YAW, 0.4 * way)]));
        b.key(h.slide + 0.45, InOut, crouch().with(&[(HIP_Y, 0.56), (HIP_X, 0.12), (HIP_ROLL, -0.2), (CHEST_ROLL, -0.15)]).on(0, BACK).arm(0, -0.3, 1.4, 0.3).arm(1, 0.4, 1.4, 0.3).plus(&[(ROOT_YAW, rest)]));
        b.key(h.stop, InOut, crouch().with(&[(HIP_Y, 0.6), (HIP_X, 0.06), (HIP_ROLL, -0.1)]).on(0, BACK).arm(0, -0.2, 1.2, 0.3).arm(1, 0.3, 1.2, 0.3).plus(&[(ROOT_YAW, rest)]));
    }
    b.yaw += rest;
    b.key(h.stop + 0.5, Back, ride());
    let wobbling = (grinds.clone(), manuals.clone());
    let mut take = b.take.take().expect("keyed").way(w).puff(h.slide + 0.1, 0.0, 1.0).puff(h.slide + 0.24, 0.0, 0.7).extra(move |t, _, p| {
        planted(&c.way, t, p);
        for &(from, until) in &wobbling.0 {
            let w = wobble(t * 1.15) * within(t, from, until, 0.15);
            p.0[HIP_Z] += 0.03 * w;
            p.0[CHEST_PITCH] += 0.1 * w;
            p.0[A0 + SWING] -= 0.4 * w;
            p.0[A1 + SWING] -= 0.4 * w;
        }
        for &(from, until, nose) in &wobbling.1 {
            let (w, way) = (wobble(t) * within(t, from, until, 0.15), if nose { -1.0 } else { 1.0 });
            p.0[B_PITCH] += 0.06 * w;
            p.0[CHEST_ROLL] += 0.08 * w * way;
            p.0[A0 + RAISE] += 0.3 * w * way;
            p.0[A1 + RAISE] -= 0.3 * w * way;
        }
    });
    // The same balances, for the HUD's meter: keep them as the wobbles above are.
    for (from, until) in grinds {
        take = take.poise(Poise::new(from, until, 0.15, 1.15));
    }
    for (from, until, _) in manuals {
        take = take.poise(Poise::manual(from, until, 0.15, 1.0));
    }
    take.lands(landed).done()
}

// --- The back lane's lines --------------------------------------------------------------------------------------------------------

/// Down the back lane and back: pushed off to the right, faster, round onto the lane, up the bank and down the handrail, the flat
/// bar, the pad, a push for the quarter pipe at its far end and a big air there; back along the pad and the bar, and home round
/// from the right. Three ways through it, by what he does on each.
fn back_lane(rail: Grind, bar: (Grind, Flip), pad: (bool, Flip), grab: Grab, back: (Flip, Grind, Flip), manual: f32, seed: i64) -> Composed {
    let (handrail, flat_bar, the_pad) = (park::back_rail(), park::back_bar(), park::back_pad());
    let legs = [
        Leg::Push(PUSHED),
        Leg::Grind(handrail, rail, Flip::Ollie),
        Leg::Grind(flat_bar, bar.0, bar.1),
        Leg::Manual(the_pad, pad.0, pad.1),
        Leg::Push(PUSHED),
        Leg::Quarter(park::BACK_QP.0, park::BACK_QP.1, grab),
        Leg::Manual(the_pad.back(), !pad.0, back.0),
        Leg::Grind(flat_bar.back(), back.1, back.2),
    ];
    compose(&legs, -1.0, manual, seed)
}

static LANE_1: LazyLock<Composed> = LazyLock::new(|| back_lane(Grind::FiftyFifty, (Grind::FiveO, Flip::Kickflip), (false, Flip::Heelflip), Grab::Indy, (Flip::Ollie, Grind::Boardslide, Flip::Ollie), 1.0, 1));
static LANE_2: LazyLock<Composed> = LazyLock::new(|| back_lane(Grind::Boardslide, (Grind::Crooked, Flip::Heelflip), (true, Flip::Kickflip), Grab::Method, (Flip::Ollie, Grind::FiftyFifty, Flip::ShoveIt), 0.0, 2));
static LANE_3: LazyLock<Composed> = LazyLock::new(|| back_lane(Grind::Nosegrind, (Grind::FiftyFifty, Flip::Tre), (false, Flip::Kickflip), Grab::Melon, (Flip::Ollie, Grind::FiveO, Flip::Ollie), 1.0, 3));

// --- Out on the street -----------------------------------------------------------------------------------------------------------

/// Out of the park onto the sidewalk along the road and back: pushed off, round and out to the sidewalk, along it under the blue
/// lamps, the first ledge, pushes, the second, and home round from the right. Two ways through it.
fn sidewalk(first: (Grind, Flip), second: (Grind, Flip), seed: i64) -> Composed {
    let [a, b] = park::ledges();
    // (At the pace they were laid out at, round the mini ramp and the vert's deck: faster, their way round goes through them.)
    let legs = [Leg::Push(8.8), Leg::Grind(a, first.0, first.1), Leg::Push(8.6), Leg::Grind(b, second.0, second.1)];
    compose(&legs, -1.0, 0.0, seed)
}

static WALK_1: LazyLock<Composed> = LazyLock::new(|| sidewalk((Grind::FiftyFifty, Flip::Ollie), (Grind::Boardslide, Flip::Kickflip), 4));
static WALK_2: LazyLock<Composed> = LazyLock::new(|| sidewalk((Grind::Crooked, Flip::ShoveIt), (Grind::FiveO, Flip::Heelflip), 5));

/// The back lane's lines and the sidewalk's, as moves.
pub(super) fn back_lanes() -> [Clip; 5] {
    [keyed("back-lane", &LANE_1), keyed("back-lane-2", &LANE_2), keyed("back-lane-3", &LANE_3), keyed("sidewalk", &WALK_1), keyed("sidewalk-2", &WALK_2)]
}

// --- Roaming ----------------------------------------------------------------------------------------------------------------------
//
// Not a line laid out by hand: wherever he likes in the park, a few of what's there to ride, each near where the last left him,
// dealt from a number, and the way round between them found (`Going::route`, round whatever stands, never the road). A roam that
// can't find its way round something, or runs too long, is never dealt: the numbers that make good ones are kept (`ROAM_SEEDS`).

/// Something in the park to ride on a roam: a grind or a manual along an edge, or a quarter pipe's air.
#[derive(Clone, Copy, Debug)]
enum Spot {
    Grind(Edge),
    Manual(Edge),
    Quarter(Put, f32),
}

impl Spot {
    /// Whether he can come at it straight, from far enough out to pop onto it, and come down clear past it (`park::clear_run`).
    fn clear(&self) -> bool {
        match self {
            Spot::Grind(e) | Spot::Manual(e) => {
                let [dx, dz] = park::dir(e.heading());
                let past = |k: f32| [e.b[0] + dx * k, e.b[2] + dz * k];
                // (Not the last few metres before it, nor the first after: he's in the air there, over whatever its ends stand
                // on, a funbox's banks. After, as far as he rolls straight on at the speeds he goes now, before he can turn.)
                park::clear_run(e.lead(10.0), e.lead(3.0)) && park::clear_run(past(2.5), past(13.0))
            }
            Spot::Quarter(p, _) => {
                let [dx, dz] = park::dir(p.h);
                park::clear_run([p.at[0] - dx * 9.0, p.at[1] - dz * 9.0], [p.at[0] - dx * 0.6, p.at[1] - dz * 0.6])
            }
        }
    }

    /// Where he comes at it, and where it leaves him.
    fn ends(&self) -> ([f32; 2], [f32; 2]) {
        match self {
            Spot::Grind(e) | Spot::Manual(e) => ([e.a[0], e.a[2]], [e.b[0], e.b[2]]),
            Spot::Quarter(p, _) => (p.at, p.at),
        }
    }
}

/// Everything a roam may take in, each with the thing it is (a roam rides each thing once at most): the back lane's handrail (down
/// it only), its flat bar and pad and its quarter pipe; the sidewalk's ledges; the first lines' rail, pad and quarter pipes; and
/// the edges of what stands in the park (the funbox, the ledges). An edge either way along it.
fn spots() -> Vec<(usize, Spot)> {
    // (The handrail's come at up its bank, which `Spot::clear` can't say: the back lane's lines show it can.)
    let mut all = vec![(0, Spot::Grind(park::back_rail())), (1, Spot::Quarter(park::BACK_QP.0, park::BACK_QP.1))];
    let both = |all: &mut Vec<(usize, Spot)>, e: Edge, manual: bool| {
        let thing = all.iter().map(|(k, _)| k + 1).max().unwrap_or(0);
        for e in [e, e.back()] {
            all.push((thing, if manual { Spot::Manual(e) } else { Spot::Grind(e) }));
        }
    };
    both(&mut all, park::back_bar(), false);
    both(&mut all, park::back_pad(), true);
    for e in park::ledges() {
        both(&mut all, e, false);
    }
    let ([rail, pad], quarters) = park::line_spots();
    both(&mut all, rail, false);
    both(&mut all, pad, true);
    for q in quarters {
        let thing = all.iter().map(|(k, _)| k + 1).max().unwrap_or(0);
        all.push((thing, Spot::Quarter(q, park::LINE_QP)));
    }
    for e in park::street_edges() {
        both(&mut all, e, false);
    }
    all.retain(|(k, s)| *k == 0 || s.clear());
    all
}

/// How far the next spot of a roam may be from where the last left him, in metres.
const ROAM_NEAR: f32 = 34.0;
/// How fast he pushes up to before each spot of a roam.
const ROAM_PUSH: f32 = PUSHED;
/// How long a roam may be, in seconds.
const ROAM_MOST: f32 = 44.0;

/// The roam numbered `seed`, the `nth` of them: three to five spots, each dealt from those near where the last left him (the first
/// from near his spot, pushed off to the right), what he does on each dealt too, but the grinds, which go round them all in turn
/// (two on from the last roam's first), so that every one's done somewhere; home from a side dealt, with a manual on the run in
/// or not.
fn roam(seed: i64, first: usize) -> Composed {
    let h = |i: i64, k: i64| super::super::hash(&[seed, i, k, 4111]) as usize;
    let all = spots();
    // The ones the park's own lines don't do first, so that every one's done somewhere.
    let grinds = {
        let (mut seldom, often): (Vec<Grind>, Vec<Grind>) = Grind::ALL.into_iter().partition(|g| !matches!(g, Grind::FiftyFifty | Grind::FiveO | Grind::Nosegrind | Grind::Crooked | Grind::Boardslide));
        seldom.extend(often);
        seldom
    };
    let flips = [Flip::Ollie, Flip::Ollie, Flip::Kickflip, Flip::Heelflip, Flip::ShoveIt, Flip::Tre];
    let grabs = [Grab::Indy, Grab::Melon, Grab::Method];
    let (mut legs, mut used, mut at, mut ground) = (Vec::new(), Vec::new(), [6.0f32, 0.0], 0);
    for i in 0..(3 + h(0, 0) % 3) as i64 {
        let near: Vec<&(usize, Spot)> = all.iter().filter(|(k, s)| !used.contains(k) && (s.ends().0[0] - at[0]).hypot(s.ends().0[1] - at[1]) < ROAM_NEAR).collect();
        let Some(&&(k, s)) = near.get(h(i, 1) % near.len().max(1)) else { break };
        used.push(k);
        legs.push(Leg::Push(ROAM_PUSH));
        legs.push(match s {
            Spot::Grind(e) => {
                ground += 1;
                Leg::Grind(e, grinds[(first + ground - 1) % grinds.len()], flips[h(i, 3) % flips.len()])
            }
            Spot::Manual(e) => Leg::Manual(e, h(i, 2) % 2 == 0, flips[h(i, 3) % flips.len()]),
            Spot::Quarter(p, r) => Leg::Quarter(p, r, grabs[h(i, 2) % grabs.len()]),
        });
        at = s.ends().1;
    }
    let side = if h(-1, 0) % 2 == 0 { 1.0 } else { -1.0 };
    let mut pieces = park::line_pieces();
    pieces.extend([super::street::band_piece(), park::steps_piece()]);
    compose_round(&legs, side, if h(-1, 1) % 3 == 0 { 1.0 } else { 0.0 }, seed, &pieces)
}

impl Composed {
    /// How many grinds it has.
    fn grinds(&self) -> usize {
        self.events.iter().filter(|e| matches!(e, Event::Grind(..))).count()
    }
}

/// Whether a roam's good to deal: never through what stands, never off where a way may go, and not too long.
fn sound(c: &Composed) -> bool {
    let len = c.way.len();
    !c.stuck && len < ROAM_MOST && (0..(len * 10.0) as usize).all(|k| {
        let at = c.way.motion(k as f32 / 10.0).at;
        park::inside(at[0], at[2])
    }) && through_nothing(&c.way)
}

/// Whether nothing of the park's is ever where he and his board are along `way`, every thirtieth of a second: his deck (a little
/// over his wheels, end to end) and him (from his knees to his head), tipped as the ground under him is; anything as thin as a
/// rail included, which a point inside something can't say.
pub(super) fn through_nothing(way: &park::Way) -> bool {
    use park::{H, TILT, X, Y, Z};
    (0..(way.len() * 30.0) as usize).all(|k| {
        let a = way.read(k as f32 / 30.0);
        let [dx, dz] = park::dir(a[H]);
        let (c, s) = (a[TILT].cos(), a[TILT].sin());
        let at = |along: f32, up: f32| {
            let (fwd, rise) = (along * c - up * s, along * s + up * c);
            [a[X] + dx * fwd, a[Y] + rise, a[Z] + dz * fwd]
        };
        [(at(-0.38, 0.15), at(0.38, 0.15)), (at(0.0, 0.4), at(0.0, 1.5))].iter().all(|(p, q)| super::cam::first_hit(*p, *q).is_none_or(|s| !(0.03..0.97).contains(&s)))
    })
}

/// The numbers whose roams are sound (`sound`; the test `the_roams_are_sound` finds them), and their names as moves.
const ROAM_SEEDS: [i64; 16] = [17, 18, 22, 26, 39, 67, 89, 95, 145, 151, 162, 173, 174, 175, 176, 200];
const ROAM_NAMES: [&str; 16] = ["roam", "roam-2", "roam-3", "roam-4", "roam-5", "roam-6", "roam-7", "roam-8", "roam-9", "roam-10", "roam-11", "roam-12", "roam-13", "roam-14", "roam-15", "roam-16"];

static ROAMS: LazyLock<Vec<Composed>> = LazyLock::new(|| {
    let mut dealt = 0;
    ROAM_SEEDS
        .iter()
        .map(|s| {
            let c = roam(*s, dealt);
            dealt += c.grinds();
            c
        })
        .collect()
});

/// The roams, as moves.
pub(super) fn roams() -> Vec<Clip> {
    ROAMS.iter().zip(ROAM_NAMES).map(|(c, name)| {
        debug_assert!(sound(c), "{name}");
        keyed(name, c)
    }).collect()
}

/// The roams' ways, for the tests and the map.
#[cfg(test)]
pub(super) fn roam_ways() -> Vec<&'static park::Way> {
    ROAMS.iter().map(|c| &c.way).collect()
}

/// Their ways, for the tests.
#[cfg(test)]
pub(super) fn ways() -> [(&'static str, &'static park::Way); 5] {
    [("back-lane", &LANE_1.way), ("back-lane-2", &LANE_2.way), ("back-lane-3", &LANE_3.way), ("sidewalk", &WALK_1.way), ("sidewalk-2", &WALK_2.way)]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Prints the first numbers whose roams are sound, for `ROAM_SEEDS`; and how each goes.
    #[test]
    #[ignore = "prints"]
    fn find_roams() {
        let (mut found, mut tried) = (Vec::new(), 0);
        let t0 = std::time::Instant::now();
        let (mut good_time, mut dealt) = (0.0f32, 0);
        for seed in 1..900i64 {
            tried += 1;
            let t1 = std::time::Instant::now();
            let c = roam(seed, dealt);
            let took = t1.elapsed().as_secs_f32();
            // (Only those quick to work out: all of them are, as the program starts.)
            if sound(&c) && took < 0.1 {
                good_time += took;
                dealt += c.grinds();
                println!("{seed}: {:.1} s, {} legs, {took:.2} s to work out", c.way.len(), c.events.len());
                found.push(seed);
                if found.len() == ROAM_NAMES.len() {
                    break;
                }
            } else {
                println!("  {seed}: no ({:.1} s, stuck {})", c.way.len(), c.stuck);
            }
        }
        println!("{found:?}, of {tried}, {:.2} s each, the good ones {:.3} s each", t0.elapsed().as_secs_f32() / tried as f32, good_time / found.len().max(1) as f32);
    }

    /// Which spots a roam can come at, for looking at.
    #[test]
    #[ignore = "prints"]
    fn what_a_roam_can_ride() {
        for (k, s) in spots() {
            println!("{k}: {s:?}");
        }
    }

    /// The back lane's lines and the sidewalk's each found its way round everything (none stuck, through what stands), and none
    /// goes through anything, a rail included.
    #[test]
    fn the_lines_go_round_everything() {
        for (name, c) in [("back-lane", &*LANE_1), ("back-lane-2", &*LANE_2), ("back-lane-3", &*LANE_3), ("sidewalk", &*WALK_1), ("sidewalk-2", &*WALK_2)] {
            assert!(!c.stuck && through_nothing(&c.way), "{name}: stuck {}", c.stuck);
        }
    }

    #[test]
    fn the_roams_are_sound() {
        assert_eq!(ROAM_SEEDS.len(), ROAM_NAMES.len());
        for (c, name) in ROAMS.iter().zip(ROAM_NAMES) {
            assert!(sound(c), "{name}: {:.1} s, stuck {}", c.way.len(), c.stuck);
        }
    }

    /// For looking at: when each part of each of the back lane's lines happens, how fast he's going there, and how long it is.
    #[test]
    #[ignore = "prints"]
    fn what_the_lines_do() {
        let named: Vec<(&str, &Composed)> = [("back-lane", &*LANE_1), ("back-lane-2", &*LANE_2), ("back-lane-3", &*LANE_3), ("sidewalk", &*WALK_1), ("sidewalk-2", &*WALK_2)].into_iter().chain(ROAM_NAMES.into_iter().zip(ROAMS.iter())).collect();
        let only = std::env::var("PMS_SKATE_ONLY").ok();
        for (name, c) in named {
            if only.as_ref().is_some_and(|o| !o.split(',').any(|n| n == name)) {
                continue;
            }
            println!("{name}: {:.2} s, pushes {:?}", c.way.len(), c.way.pushes);
            let speed = |t: f32| c.way.motion(t).speed();
            for e in &c.events {
                match e {
                    Event::Pushes(p) => println!("  pushes {p:?}"),
                    Event::Route(r, p) => println!("  route {:.2} {:.2} {:.2} {:.2} at {:.1} m/s, {} pushes", r.turn1, r.straight, r.turn2, r.end, speed(r.end), p.len()),
                    Event::Grind(m, k, f) => println!("  {k:?} {m:?}, {f:?}; {:.1} m/s on, {:.1} off", speed(m.on + 0.05), speed(m.off - 0.05)),
                    Event::Manual(m, n, f) => println!("  manual (nose {n}) {m:?}, {f:?}; {:.1} m/s", speed(m.on + 0.05)),
                    Event::Quarter(w, g) => println!("  quarter {w:?}, {g:?}; {:.1} m/s at its foot", speed(w.up - 0.05)),
                }
            }
            println!("  home {:?}", c.home);
        }
    }
}
