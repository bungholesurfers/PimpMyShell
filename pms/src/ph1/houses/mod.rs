//! pH1's design houses (house.rs), a file each: fourteen made-up studios that share nothing.

mod brackle;
mod curve;
mod harrowgate;
mod korhalter;
mod krand;
mod laboratory;
mod latewood;
mod quarrell;
mod sedge;
mod see_me;
mod stobbs;
mod tallow;
mod two_across;
mod wet_floor;

use super::house::House;
use crate::lang::ph1 as t;

pub(super) const ALL: usize = 14;

/// The `n`th of them, open for business. What it makes is made as it's wanted, and kept while it's open.
pub(super) fn open(n: usize) -> Box<dyn House> {
    match n % ALL {
        0 => Box::new(laboratory::new()),
        1 => Box::new(brackle::new()),
        2 => Box::new(korhalter::new()),
        3 => Box::new(harrowgate::new()),
        4 => Box::new(tallow::new()),
        5 => Box::new(stobbs::new()),
        6 => Box::new(see_me::new()),
        7 => Box::new(sedge::new()),
        8 => Box::new(curve::new()),
        9 => Box::new(krand::new()),
        10 => Box::new(quarrell::new()),
        11 => Box::new(wet_floor::new()),
        12 => Box::new(latewood::new()),
        _ => Box::new(two_across::new()),
    }
}

/// What it goes by, in a line: for the card beside the remote.
pub(super) fn about(n: usize) -> &'static str {
    match n % ALL {
        0 => t::ABOUT_LABORATORY,
        1 => t::ABOUT_BRACKLE,
        2 => t::ABOUT_KORHALTER,
        3 => t::ABOUT_HARROWGATE,
        4 => t::ABOUT_TALLOW,
        5 => t::ABOUT_STOBBS,
        6 => t::ABOUT_SEE_ME,
        7 => t::ABOUT_SEDGE,
        8 => t::ABOUT_CURVE,
        9 => t::ABOUT_KRAND,
        10 => t::ABOUT_QUARRELL,
        11 => t::ABOUT_WET_FLOOR,
        12 => t::ABOUT_LATEWOOD,
        _ => t::ABOUT_TWO_ACROSS,
    }
    .t()
}

/// What it calls itself.
pub(super) fn name(n: usize) -> &'static str {
    match n % ALL {
        0 => t::HOUSE_LABORATORY,
        1 => t::HOUSE_BRACKLE,
        2 => t::HOUSE_KORHALTER,
        3 => t::HOUSE_HARROWGATE,
        4 => t::HOUSE_TALLOW,
        5 => t::HOUSE_STOBBS,
        6 => t::HOUSE_SEE_ME,
        7 => t::HOUSE_SEDGE,
        8 => t::HOUSE_CURVE,
        9 => t::HOUSE_KRAND,
        10 => t::HOUSE_QUARRELL,
        11 => t::HOUSE_WET_FLOOR,
        12 => t::HOUSE_LATEWOOD,
        _ => t::HOUSE_TWO_ACROSS,
    }
    .t()
}
