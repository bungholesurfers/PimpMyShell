//! What the skater's tricks are called: what the HUD says as he does one (hud.rs). What each is, and what it's worth, is the skating
//! game's (pms-skate); the names are `[ptv]`'s texts, as everything a person reads is.

pub(super) use pms_skate::tricks::Trick;

use crate::lang::ptv as t;

/// Its name's text.
fn text(trick: Trick) -> t::Id {
    match trick {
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
        Trick::Stall => t::TRICK_STALL,
    }
}

/// Its name, in the language that's on.
pub(super) fn name(trick: Trick) -> &'static str {
    text(trick).t()
}

/// Its name in `language`, for the tests that hold every language's to its space.
#[cfg(test)]
pub(super) fn name_in(trick: Trick, language: usize) -> &'static str {
    text(trick).of(language)
}
