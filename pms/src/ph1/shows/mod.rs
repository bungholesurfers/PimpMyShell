//! What's on in an ident's place now and then (show.rs), a file each.

mod behind;
mod between;
mod halftime;
mod headlines;
mod liftoff;
mod record;
mod remember;
mod temptation;
mod weather;

use super::show::Show;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Kind {
    Weather,
    Headlines,
    Between,
    Halftime,
    Remember,
    Record,
    Behind,
    Temptation,
    Liftoff,
}

impl Kind {
    /// What the card beside the remote calls it.
    pub fn name(self) -> &'static str {
        use crate::lang::ph1 as t;
        match self {
            Kind::Weather => t::SHOW_WEATHER,
            Kind::Headlines => t::SHOW_HEADLINES,
            Kind::Between => t::SHOW_BETWEEN,
            Kind::Halftime => t::SHOW_HALFTIME,
            Kind::Remember => t::SHOW_REMEMBER,
            Kind::Record => t::SHOW_RECORD,
            Kind::Behind => t::SHOW_BEHIND,
            Kind::Temptation => t::SHOW_TEMPTATION,
            Kind::Liftoff => t::SHOW_LIFTOFF,
        }
        .t()
    }

    #[cfg(test)]
    pub const ALL: [Kind; 9] = [Kind::Weather, Kind::Headlines, Kind::Between, Kind::Halftime, Kind::Remember, Kind::Record, Kind::Behind, Kind::Temptation, Kind::Liftoff];
}

/// `kind`, for a set's picture (`small`) or the pop-out's.
pub(super) fn open(kind: Kind, small: bool) -> Box<dyn Show> {
    match kind {
        Kind::Weather => Box::new(weather::new(small)),
        Kind::Headlines => Box::new(headlines::new(small)),
        Kind::Between => Box::new(between::new(small)),
        Kind::Halftime => Box::new(halftime::new(small)),
        Kind::Remember => Box::new(remember::new(small)),
        Kind::Record => Box::new(record::new(small)),
        Kind::Behind => Box::new(behind::new(small)),
        Kind::Temptation => Box::new(temptation::new(small)),
        Kind::Liftoff => Box::new(liftoff::new(small)),
    }
}
