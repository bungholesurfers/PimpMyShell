//! What the skater's tricks are called and worth: what the HUD says as he does one (hud.rs), and what it adds to the score.
//! A move says which tricks are in it and when (moves.rs's `Call`s); the names are `[ptv]`'s texts, as everything a person reads is.

use crate::lang::ptv as t;

/// A trick, as the HUD names it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Trick {
    Ollie,
    Kickflip,
    Heelflip,
    ShoveIt,
    TreFlip,
    Impossible,
    Fingerflip,
    /// An ollie turned half way round, and all the way.
    Half,
    Spin,
    BodyVarial,
    NoComply,
    Revert,
    WalkTheDog,
    Grab,
    Manual,
    NoseManual,
    RailStand,
    Casper,
    Pogo,
    /// On the rail: along it on the trucks, and across it on the deck.
    FiftyFifty,
    Boardslide,
    /// On a rail or a ledge: on the back truck alone, the front one alone, and the front one with the board skewed across it.
    FiveO,
    Nosegrind,
    Crooked,
    /// The rest of what he does on a rail or a ledge (lines.rs's `Grind`).
    Smith,
    Feeble,
    Overcrook,
    Salad,
    Suski,
    Willy,
    Losi,
    Lipslide,
    Noseslide,
    Tailslide,
    Bluntslide,
    Noseblunt,
    /// Off a quarter pipe: the back hand at his toes, the front hand at his heels, and that with the board pulled up behind him.
    Indy,
    Melon,
    Method,
    // The wacky ones, PTV's own.
    Handstand,
    /// Head over heels with the board: the channel's own name.
    NumberOne,
    Moonwalk,
    /// The kickflip that doesn't come down.
    LongHang,
    /// Sat on it in the air, legs crossed.
    HoldingIt,
    /// The pogo as the special gauge has him do it, full: higher, longer, all the way round on it. PTV's own name.
    PeeGo,
}

impl Trick {
    /// Its name's text.
    fn text(self) -> t::Id {
        match self {
            Trick::Ollie => t::TRICK_OLLIE,
            Trick::Kickflip => t::TRICK_KICKFLIP,
            Trick::Heelflip => t::TRICK_HEELFLIP,
            Trick::ShoveIt => t::TRICK_SHOVE_IT,
            Trick::TreFlip => t::TRICK_360_FLIP,
            Trick::Impossible => t::TRICK_IMPOSSIBLE,
            Trick::Fingerflip => t::TRICK_FINGERFLIP,
            Trick::Half => t::TRICK_180,
            Trick::Spin => t::TRICK_360,
            Trick::BodyVarial => t::TRICK_BODY_VARIAL,
            Trick::NoComply => t::TRICK_NO_COMPLY,
            Trick::Revert => t::TRICK_REVERT,
            Trick::WalkTheDog => t::TRICK_WALK_THE_DOG,
            Trick::Grab => t::TRICK_GRAB,
            Trick::Manual => t::TRICK_MANUAL,
            Trick::NoseManual => t::TRICK_NOSE_MANUAL,
            Trick::RailStand => t::TRICK_RAIL_STAND,
            Trick::Casper => t::TRICK_CASPER,
            Trick::Pogo => t::TRICK_POGO,
            Trick::FiftyFifty => t::TRICK_50_50,
            Trick::Boardslide => t::TRICK_BOARDSLIDE,
            Trick::FiveO => t::TRICK_5_0,
            Trick::Nosegrind => t::TRICK_NOSEGRIND,
            Trick::Crooked => t::TRICK_CROOKED,
            Trick::Smith => t::TRICK_SMITH,
            Trick::Feeble => t::TRICK_FEEBLE,
            Trick::Overcrook => t::TRICK_OVERCROOK,
            Trick::Salad => t::TRICK_SALAD,
            Trick::Suski => t::TRICK_SUSKI,
            Trick::Willy => t::TRICK_WILLY,
            Trick::Losi => t::TRICK_LOSI,
            Trick::Lipslide => t::TRICK_LIPSLIDE,
            Trick::Noseslide => t::TRICK_NOSESLIDE,
            Trick::Tailslide => t::TRICK_TAILSLIDE,
            Trick::Bluntslide => t::TRICK_BLUNTSLIDE,
            Trick::Noseblunt => t::TRICK_NOSEBLUNT,
            Trick::Indy => t::TRICK_INDY,
            Trick::Melon => t::TRICK_MELON,
            Trick::Method => t::TRICK_METHOD,
            Trick::Handstand => t::TRICK_HANDSTAND,
            Trick::NumberOne => t::TRICK_NUMBER_ONE,
            Trick::Moonwalk => t::TRICK_MOONWALK,
            Trick::LongHang => t::TRICK_LONG_HANG,
            Trick::HoldingIt => t::TRICK_HOLDING_IT,
            Trick::PeeGo => t::TRICK_PEE_GO,
        }
    }

    /// Its name, in the language that's on.
    pub(super) fn name(self) -> &'static str {
        self.text().t()
    }

    /// Its name in `language`, for the tests that hold every language's to its space.
    #[cfg(test)]
    pub(super) fn name_in(self, language: usize) -> &'static str {
        self.text().of(language)
    }

    /// What it's worth, done once.
    pub(super) fn points(self) -> i64 {
        match self {
            Trick::Ollie | Trick::Revert | Trick::Manual => 100,
            Trick::NoseManual => 150,
            Trick::Half | Trick::FiftyFifty | Trick::Boardslide => 200,
            Trick::FiveO | Trick::Nosegrind => 250,
            Trick::Crooked | Trick::Smith | Trick::Feeble | Trick::Willy => 350,
            Trick::Lipslide | Trick::Noseslide | Trick::Tailslide => 300,
            Trick::Overcrook | Trick::Salad | Trick::Suski | Trick::Losi => 400,
            Trick::Bluntslide => 450,
            Trick::Noseblunt => 550,
            Trick::Indy | Trick::Melon => 400,
            Trick::Method => 500,
            Trick::Kickflip | Trick::Heelflip | Trick::Pogo => 300,
            Trick::NoComply | Trick::Fingerflip => 350,
            Trick::Grab | Trick::WalkTheDog | Trick::BodyVarial | Trick::RailStand => 400,
            Trick::ShoveIt | Trick::Spin | Trick::Casper => 500,
            Trick::Impossible => 600,
            Trick::TreFlip => 900,
            Trick::Handstand | Trick::Moonwalk => 1_500,
            Trick::HoldingIt => 1_800,
            Trick::NumberOne => 2_000,
            Trick::LongHang | Trick::PeeGo => 2_500,
        }
    }

    /// Whether it's one of the special ones: the wacky ones, PTV's own, and the pogo. With the special gauge full (mod.rs's
    /// `special`) he's dealt them more often, and each is worth `SPECIAL_TIMES` as much.
    pub(super) fn special(self) -> bool {
        matches!(self, Trick::Pogo | Trick::PeeGo | Trick::Handstand | Trick::NumberOne | Trick::Moonwalk | Trick::LongHang | Trick::HoldingIt)
    }

    /// What it's worth done once, held `held` seconds, with the special gauge `lit` or not.
    pub(super) fn worth(self, held: f32, lit: bool) -> i64 {
        let worth = self.points() + (self.a_second() as f32 * held.max(0.0)) as i64;
        if lit && self.special() { worth * SPECIAL_TIMES } else { worth }
    }

    /// What it's worth besides for each second it's held (a manual, a grind, a stand): none, for what isn't held.
    pub(super) fn a_second(self) -> i64 {
        match self {
            Trick::Manual | Trick::NoseManual | Trick::Grab | Trick::RailStand | Trick::Casper | Trick::Pogo | Trick::FiftyFifty | Trick::Boardslide => 100,
            Trick::FiveO | Trick::Nosegrind | Trick::Crooked | Trick::Indy | Trick::Melon | Trick::Method => 100,
            Trick::Smith | Trick::Feeble | Trick::Overcrook | Trick::Salad | Trick::Suski | Trick::Willy | Trick::Losi => 100,
            Trick::Lipslide | Trick::Noseslide | Trick::Tailslide | Trick::Bluntslide | Trick::Noseblunt => 100,
            Trick::Handstand | Trick::Moonwalk | Trick::HoldingIt | Trick::PeeGo => 200,
            _ => 0,
        }
    }

    /// Every trick: for the tests, and for the HUD to set their names ahead (hud.rs).
    pub(super) const ALL: &'static [Trick] = &[
        Trick::Ollie,
        Trick::Kickflip,
        Trick::Heelflip,
        Trick::ShoveIt,
        Trick::TreFlip,
        Trick::Impossible,
        Trick::Fingerflip,
        Trick::Half,
        Trick::Spin,
        Trick::BodyVarial,
        Trick::NoComply,
        Trick::Revert,
        Trick::WalkTheDog,
        Trick::Grab,
        Trick::Manual,
        Trick::NoseManual,
        Trick::RailStand,
        Trick::Casper,
        Trick::Pogo,
        Trick::FiftyFifty,
        Trick::Boardslide,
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
        Trick::Lipslide,
        Trick::Noseslide,
        Trick::Tailslide,
        Trick::Bluntslide,
        Trick::Noseblunt,
        Trick::Indy,
        Trick::Melon,
        Trick::Method,
        Trick::Handstand,
        Trick::NumberOne,
        Trick::Moonwalk,
        Trick::LongHang,
        Trick::HoldingIt,
        Trick::PeeGo,
    ];
}

/// How many times as much a special trick's worth with the special gauge full.
pub(super) const SPECIAL_TIMES: i64 = 2;

/// A trick in a move: when it's called (its name goes up), until when it's held (the same moment, for what isn't), and which.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Call {
    pub t: f32,
    pub until: f32,
    pub trick: Trick,
}
