//! What he can do, how long each takes and what it's worth. (What each is called is for whoever draws the HUD to say, in the
//! language that's on.)

use std::f32::consts::PI;

/// A trick.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Trick {
    Ollie,
    NoComply,
    Kickflip,
    Heelflip,
    ShoveIt,
    TreFlip,
    Impossible,
    Fingerflip,
    BodyVarial,
    Indy,
    Melon,
    Method,
    /// The tail grabbed.
    Grab,
    FiftyFifty,
    FiveO,
    Nosegrind,
    Crooked,
    Smith,
    Feeble,
    Overcrook,
    Salad,
    Suski,
    Willy,
    Losi,
    Boardslide,
    Lipslide,
    Noseslide,
    Tailslide,
    Bluntslide,
    Noseblunt,
    Manual,
    NoseManual,
    Revert,
    /// On a ramp's coping, stood on its edge.
    Stall,
    // PTV's own, with the special gauge lit.
    /// Head over heels with the board.
    NumberOne,
    /// The kickflip that doesn't come down.
    LongHang,
    /// Sat on it in the air, legs crossed.
    HoldingIt,
    // What he does on the spot, between runs (moves.rs).
    /// An ollie turned half way round, and all the way.
    Half,
    Spin,
    WalkTheDog,
    RailStand,
    Casper,
    Pogo,
    Handstand,
    Moonwalk,
    /// The pogo as the special gauge has him do it, full: higher, longer, all the way round on it.
    PeeGo,
}

/// What sort of trick one is: how it's done, and what ends it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sort {
    /// A pop: over as soon as it's done.
    Pop,
    /// The board turned under him: done when it's round, and nothing to land on before.
    Flip,
    /// A hand on the board for as long as he likes.
    Grab,
    /// Along an edge, on the trucks; or across it, on the deck.
    Grind,
    Slide,
    /// On two wheels.
    Manual,
    /// On the ground, round half a turn.
    Revert,
    /// On a ramp's coping.
    Lip,
    /// Stood where he is.
    Spot,
}

impl Trick {
    pub const FLIPS: [Trick; 7] = [Trick::Kickflip, Trick::Heelflip, Trick::ShoveIt, Trick::TreFlip, Trick::Impossible, Trick::Fingerflip, Trick::BodyVarial];
    pub const GRABS: [Trick; 4] = [Trick::Indy, Trick::Melon, Trick::Method, Trick::Grab];
    pub const SPECIALS: [Trick; 3] = [Trick::NumberOne, Trick::LongHang, Trick::HoldingIt];
    pub const GRINDS: [Trick; 11] = [
        Trick::FiftyFifty,
        Trick::FiveO,
        Trick::Nosegrind,
        Trick::Crooked,
        Trick::Smith,
        Trick::Feeble,
        Trick::Overcrook,
        Trick::Salad,
        Trick::Suski,
        Trick::Willy,
        Trick::Losi,
    ];
    pub const SLIDES: [Trick; 6] = [Trick::Boardslide, Trick::Lipslide, Trick::Noseslide, Trick::Tailslide, Trick::Bluntslide, Trick::Noseblunt];

    /// Every one, each in its own place.
    pub const ALL: [Trick; 46] = [
        Trick::Ollie,
        Trick::NoComply,
        Trick::Kickflip,
        Trick::Heelflip,
        Trick::ShoveIt,
        Trick::TreFlip,
        Trick::Impossible,
        Trick::Fingerflip,
        Trick::BodyVarial,
        Trick::Indy,
        Trick::Melon,
        Trick::Method,
        Trick::Grab,
        Trick::FiftyFifty,
        Trick::FiveO,
        Trick::Nosegrind,
        Trick::Crooked,
        Trick::Smith,
        Trick::Feeble,
        Trick::Overcrook,
        Trick::Salad,
        Trick::Suski,
        Trick::Willy,
        Trick::Losi,
        Trick::Boardslide,
        Trick::Lipslide,
        Trick::Noseslide,
        Trick::Tailslide,
        Trick::Bluntslide,
        Trick::Noseblunt,
        Trick::Manual,
        Trick::NoseManual,
        Trick::Revert,
        Trick::Stall,
        Trick::NumberOne,
        Trick::LongHang,
        Trick::HoldingIt,
        Trick::Half,
        Trick::Spin,
        Trick::WalkTheDog,
        Trick::RailStand,
        Trick::Casper,
        Trick::Pogo,
        Trick::Handstand,
        Trick::Moonwalk,
        Trick::PeeGo,
    ];

    pub fn sort(self) -> Sort {
        match self {
            Trick::Ollie | Trick::NoComply => Sort::Pop,
            Trick::Indy | Trick::Melon | Trick::Method | Trick::Grab | Trick::HoldingIt => Sort::Grab,
            Trick::Manual | Trick::NoseManual => Sort::Manual,
            Trick::Revert => Sort::Revert,
            Trick::Stall => Sort::Lip,
            Trick::Half | Trick::Spin | Trick::WalkTheDog | Trick::RailStand | Trick::Casper | Trick::Pogo | Trick::Handstand | Trick::Moonwalk | Trick::PeeGo => Sort::Spot,
            t if Trick::GRINDS.contains(&t) => Sort::Grind,
            t if Trick::SLIDES.contains(&t) => Sort::Slide,
            _ => Sort::Flip,
        }
    }

    /// How long it takes in the air, in seconds: the whole of a flip; the least a grab's held, on and off.
    pub fn takes(self) -> f32 {
        match self {
            Trick::Kickflip | Trick::Heelflip => 0.46,
            Trick::ShoveIt | Trick::TreFlip | Trick::Impossible => 0.52,
            Trick::Fingerflip => 0.64,
            Trick::BodyVarial => 0.66,
            Trick::Indy | Trick::Melon | Trick::Grab | Trick::Method => 0.6,
            Trick::NumberOne => 1.06,
            Trick::LongHang => 1.28,
            Trick::HoldingIt => 0.9,
            _ => 0.0,
        }
    }

    /// How long it's held before it counts, in seconds: for what's held on an edge, on two wheels or on a coping.
    pub fn counts_after(self) -> f32 {
        match self.sort() {
            Sort::Grind | Sort::Slide => 0.2,
            Sort::Manual => 0.35,
            Sort::Lip => 0.6,
            _ => 0.0,
        }
    }

    /// What it's worth, done once.
    pub fn points(self) -> i64 {
        match self {
            Trick::Ollie => 75,
            Trick::Manual | Trick::NoseManual | Trick::Revert | Trick::NoComply => 100,
            Trick::FiftyFifty | Trick::Boardslide | Trick::Lipslide => 100,
            Trick::FiveO | Trick::Nosegrind | Trick::Crooked | Trick::Smith | Trick::Feeble | Trick::Willy => 125,
            Trick::Noseslide | Trick::Tailslide => 150,
            Trick::Overcrook | Trick::Salad | Trick::Suski | Trick::Losi => 175,
            Trick::Bluntslide | Trick::Noseblunt => 250,
            Trick::Kickflip | Trick::Heelflip | Trick::ShoveIt | Trick::Impossible => 100,
            Trick::TreFlip => 500,
            Trick::BodyVarial => 700,
            Trick::Fingerflip => 800,
            Trick::Indy | Trick::Melon => 300,
            Trick::Grab => 350,
            Trick::Method => 400,
            Trick::Stall => 500,
            Trick::HoldingIt => 4_000,
            Trick::NumberOne => 5_000,
            Trick::LongHang => 6_500,
            Trick::Half => 150,
            Trick::Spin | Trick::WalkTheDog | Trick::RailStand => 400,
            Trick::Casper | Trick::Pogo => 500,
            Trick::Handstand | Trick::Moonwalk => 1_500,
            Trick::PeeGo => 2_500,
        }
    }

    /// What it's worth besides for each second it's held, past what it takes at least.
    pub fn a_second(self) -> i64 {
        match self.sort() {
            Sort::Grab => 1_000,
            Sort::Lip => 500,
            Sort::Grind | Sort::Slide => 250,
            Sort::Manual => 50,
            Sort::Spot if !matches!(self, Trick::Half | Trick::Spin | Trick::WalkTheDog) => 100,
            _ => 0,
        }
    }

    pub fn special(self) -> bool {
        Trick::SPECIALS.contains(&self)
    }
}

/// How many times as much what's done in an air is worth, for how far round he turned in it.
pub fn spun(radians: f32) -> f32 {
    match (radians.abs() / PI).round() as i32 {
        0 => 1.0,
        1 => 1.5,
        2 => 2.0,
        3 => 3.0,
        4 => 4.0,
        5 => 6.0,
        _ => 8.0,
    }
}

/// How much of its worth a trick has that's been landed `times` already: the same again is worth less each time.
pub fn again(times: u32) -> f32 {
    [1.0, 0.75, 0.5, 0.25].get(times as usize).copied().unwrap_or(0.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_is_in_its_own_place() {
        for (i, t) in Trick::ALL.iter().enumerate() {
            assert_eq!(*t as usize, i, "{t:?}");
            assert!(t.points() > 0);
            assert_eq!(t.takes() > 0.0, matches!(t.sort(), Sort::Flip | Sort::Grab), "{t:?}");
        }
    }
}
