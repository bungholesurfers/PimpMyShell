//! The channels' mice: round cartoon mice that sing, dance and hold things, for P&D's musical (money/musical) and pH1's places (ph1/live.rs).
//!
//! - this: how one stands at a moment (`Squeak`), what it has on (`Prop`), and how much of it's built (`Detail`);
//! - cast.rs: one built, for its pose, at a level of detail; face.rs, the finest: one whose face fills the picture;
//! - paws.rs: their arms' poses, by name;
//! - print.rs: a shirt with a picture on it;
//! - worn.rs: what a place makes for its own: a coat, a wig, something in a hand;
//! - seen.rs: which of a crowd a camera sees, each built as finely as it's big, and kept while it stays as it was.

pub(crate) mod cast;
mod face;
pub(crate) mod paws;
pub(crate) mod print;
mod seen;
pub(crate) mod worn;

pub(crate) use cast::{FUR, rest};
pub(crate) use seen::{Built, middle, seen};

use pms_draw::solid::{Rgb, V3};

/// A mouse's pose (`Squeak`), in its own space as the people's: feet at y 0, facing -z, +x its left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Squeak {
    /// Where it stands, which way it faces (0, the camera's -z; pi, upstage), how far it's tipped back and listed sideways.
    pub at: V3,
    pub facing: f32,
    pub tip: f32,
    pub list: f32,
    /// Off the floor (m), and squashed (1 at rest, under 1 wide, over 1 tall; x and z by 1 / its square root).
    pub hop: f32,
    pub squash: f32,
    /// The body about the waist: forward, sideways, turned.
    pub bend: f32,
    pub sway: f32,
    pub twist: f32,
    /// The head about the neck: its chin down, turned, to one side.
    pub nod: f32,
    pub yaw: f32,
    pub tilt: f32,
    /// Ears (+1 pricked, -1 drooped), jaw open (0 to 1), eyes shut (0 to 1).
    pub ears: f32,
    pub jaw: f32,
    pub blink: f32,
    /// Each hand's target from its shoulder, and the pole its elbow bends toward (IK); left, right.
    pub arms: [(V3, V3); 2],
    pub grips: [Grip; 2],
    pub legs: [Leg; 2],
    /// The tail's sway, and the whole mouse's size (1: 1.10 m to the ears).
    pub tail: f32,
    pub scale: f32,
}

/// A leg, by forward kinematics: swung forward, splayed out, the knee bent, the toes tapped down (radians).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Leg {
    pub swing: f32,
    pub splay: f32,
    pub knee: f32,
    pub tap: f32,
}

/// What a hand's doing: as the people's, and the mouse's own call (thumb and little finger out).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum Grip {
    #[default]
    Open,
    Fist,
    Point,
    /// Fingers up, its broad side facing this way.
    Palm(V3),
    Call,
}

/// How much of a mouse is built: a hero all of it, the crowd's back rows a cut-out. A face is a hero whose head's to fill a picture: P&D has
/// none.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Detail {
    Face,
    Hero,
    Chorus,
    Front,
    Crowd,
    CutOut,
}

/// What a mouse has on or in its hands (cast.rs may add to these).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Prop {
    Mic,
    Baton,
    Bass,
    Headphones,
    HardHat,
    BowTie,
    /// Its top hat, and how far off its head it is, in cm: tossed up, it turns over as it goes.
    TopHat(u8),
    /// The same, off, by its brim, in its right hand.
    HatHeld,
    /// The deacon's little black waistcoat; the conductor's tailcoat and shirt front.
    Waistcoat,
    Tailcoat,
    /// H2's lime cap; the organ mouse's round dark glasses.
    Cap,
    Glasses,
    /// An usher's collection plate (in its right hand), and the coal it comes back full of.
    Plate,
    Coal,
    /// The crowd's: a hand-fan, a phone filming (its screen lit), LATE's backpack, SLEEPER's nightcap, BIG's sweatband, PHONE's
    /// mini black jacket and quiff. (A sweatband's any color: pH1's Dennis has a yellow one.)
    Fan,
    Phone,
    Backpack,
    Nightcap,
    Sweatband(Rgb),
    /// A tailcoat and a flat cap, in whatever they're wanted in.
    Tails(Rgb),
    FlatCap(Rgb),
    Jacket,
    /// A miner's pick, held in its right hand (the crowd mimes with it at COAL MINES).
    Pickaxe,
    /// pH1's miners': the clean rings round its eyes that its goggles kept so, the goggles (how far up its forehead, 100 all the way), and
    /// a smile.
    Rings,
    Goggles(u8),
    Smile,
    /// A face's: its eyelids, how far down they are; its cheeks, how far up (in percent).
    Lids(u8),
    Cheeks(u8),
    /// And its country hall's: a hat with a wide brim, by its color (`cast::HATS`); a shirt that's one color in front and another behind
    /// (`cast::SHIRTS`); boots.
    Stetson(u8),
    Shirt(u8),
    Boots,
    /// A black shirt with a picture on it, front and back: which of the place's (`print`).
    Printed(u8),
    /// Something of the place's own making (`worn`).
    Worn(worn::Worn),
}

/// A mouse at a moment: its pose, its fur (the usual grey, or an odd one out's), how much of it's built, and what it has.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Mouse {
    pub pose: Squeak,
    pub fur: Rgb,
    pub detail: Detail,
    pub props: Vec<Prop>,
}
