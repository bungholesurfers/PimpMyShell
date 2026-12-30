//! When the station next goes over your own house where it can be seen: worked out here, from the orbit that comes with the tank's
//! readings (earth.rs) and THC's place (weather/place.rs). Nothing's asked of anybody for it; and neither the place nor when the
//! station's over it, which says where it is, is ever logged.
//!
//! - **To be seen** it has to be up (`UP`), in sunlight itself, and the sky dark where you are when it's highest (`DARK`): evenings and
//!   before dawn, some weeks of the year and not others.
//! - **Worth going out for** (`WORTH`) is one that gets well up over the trees, for a minute at the least.
//! - **How far ahead.** The orbit's good to a twentieth of a degree after half a day (earth.rs), a few seconds of a pass; `AHEAD`
//!   is as far as it's looked for. Before the station's been heard from there are none: a made-up station's go over nobody.
//! - **The clouds** are the forecast's, for the hour it's in (`clouded`).

use std::sync::Mutex;

use super::Orbit;
use super::earth;
use crate::weather::{Sky, Weather};

/// How far over the horizon it counts as up, in degrees; how far under it the Sun has to be; and how high it has to get to be worth
/// going out for, and for how many seconds.
const UP: f64 = 10.0;
const DARK: f64 = -6.0;
const WORTH: (f32, i64) = (20.0, 60);
/// How far ahead it's looked for, in seconds; how long what was found is gone by before it's looked for again; and how long before a
/// pass its card comes: time to find your shoes.
const AHEAD: i64 = 30 * 3600;
const AGAIN: i64 = 10 * 60;
const BEFORE: i64 = 2 * 60;

/// The station over a place, from when it can be seen there till it can't: seconds since 1970; which way to look for it as it comes
/// up, at its highest and as it goes (degrees round from north through east); and how high it gets (degrees).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pass {
    pub begins: i64,
    pub highest: i64,
    pub ends: i64,
    pub from: f32,
    pub facing: f32,
    pub to: f32,
    pub high: f32,
}

impl Pass {
    /// How long it's to be seen for, in minutes, as it's said: never none.
    pub fn minutes(&self) -> i64 {
        ((self.ends - self.begins + 30) / 60).max(1)
    }

    /// Whether the forecast has the sky too full of cloud for it. None if it says nothing of that hour.
    pub fn clouded(&self, w: &Weather) -> Option<bool> {
        let hour = w.hourly.iter().rev().find(|h| h.at <= self.highest).filter(|h| self.highest < h.at + 3600)?;
        Some(!matches!(hour.sky, Sky::Clear | Sky::MostlyClear | Sky::PartlyCloudy))
    }
}

/// What was found last: where for, by which of the station's fixes, when it was looked for, and the passes; and the highest moment of
/// the last one a card was given for.
#[derive(Default)]
struct Found {
    place: (f64, f64),
    looked: i64,
    all: Vec<Pass>,
    told: i64,
}

impl Found {
    /// The pass that's to be told of at `now`, if there's one: once each.
    fn due(&mut self, now: i64) -> Option<Pass> {
        let p = *self.all.iter().find(|p| (p.begins - BEFORE..p.begins + 30).contains(&now))?;
        // Worked out again since, it's the same pass a second or two either way.
        if (self.told - p.highest).abs() < 600 {
            return None;
        }
        self.told = p.highest;
        Some(p)
    }
}

static FOUND: Mutex<Option<Found>> = Mutex::new(None);

/// Looks for the passes over THC's place, if it's time to: every second or so, with the rest of what `iss::follow` does.
pub(super) fn look_out() {
    let now = super::unix();
    let (place, fix) = (crate::weather::whereabouts(), earth::heard(now as f64));
    let Ok(mut found) = FOUND.lock() else { return };
    let (Some(place), Some(fix)) = (place, fix) else {
        // Nowhere to look up from, or nothing to look for. What's been told stays told.
        if let Some(f) = found.as_mut() {
            (f.looked, f.all) = (0, Vec::new());
        }
        return;
    };
    let f = found.get_or_insert_with(Found::default);
    if f.place != place || !(0..AGAIN).contains(&(now - f.looked)) {
        (f.place, f.looked, f.all) = (place, now, over(&fix, place.0, place.1, now));
    }
}

/// The next pass worth going out for, or the one that's going on. None with no place for THC, before the station's been heard from,
/// or when there's none in the next day or so.
pub fn next() -> Option<Pass> {
    let now = super::unix();
    FOUND.lock().ok()?.as_ref()?.all.iter().find(|p| p.ends > now).copied()
}

/// The pass that's just about to begin, for its card (`[iss] notify_pass`): once, `BEFORE` it does, and not when the forecast says
/// there'd be nothing but cloud to look at.
pub fn take_due() -> Option<Pass> {
    let p = FOUND.lock().ok()?.as_mut()?.due(super::unix())?;
    let wanted = super::WANTED.lock().is_ok_and(|w| w.notify_pass);
    (wanted && crate::weather::latest().and_then(|w| p.clouded(&w)) != Some(true)).then_some(p)
}

/// The passes worth going out for over (`lat`, `lon`) from `now` on, one that's going on among them.
pub fn over(fix: &Orbit, lat: f64, lon: f64, now: i64) -> Vec<Pass> {
    let spot = earth::Spot::new(lat, lon);
    let mut all: Vec<Pass> = Vec::new();
    let mut on: Option<Pass> = None;
    earth::walk(fix, now - 15 * 60, now + AHEAD, |at, r| {
        let (high, round) = spot.look(r);
        let seen = (high >= UP && earth::sunlit(r, at as f64)).then_some((high as f32, round as f32));
        match (seen, &mut on) {
            (Some((high, round)), None) => on = Some(Pass { begins: at, highest: at, ends: at, from: round, facing: round, to: round, high }),
            (Some((high, round)), Some(p)) => {
                (p.ends, p.to) = (at, round);
                if high > p.high {
                    (p.highest, p.high, p.facing) = (at, high, round);
                }
            }
            (None, _) => all.extend(on.take()),
        }
    });
    all.retain(|p| p.ends > now && p.high >= WORTH.0 && p.ends - p.begins >= WORTH.1 && spot.sun(p.highest as f64) < DARK);
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The midnight (UTC) that `COURSE` begins at, the 27th's.
    const MIDNIGHT: i64 = 1_798_329_600;

    /// NASA's own course for the station (ISS.OEM_J2K_EPH.txt), digit for digit: at `MIDNIGHT`, and 36 hours on.
    #[allow(clippy::excessive_precision)]
    const COURSE: [Orbit; 2] = [
        Orbit { r: [-670.485312002539, 5630.793553110180, 3740.391157158660], v: [-5.30367430496911, -3.49205713626933, 4.28654360206869], at: MIDNIGHT },
        Orbit { r: [-5041.668001137410, -3014.117333227500, 3400.737708135830], v: [0.50572348780635, -6.08689628027659, -4.63658918048542], at: MIDNIGHT + 36 * 3600 },
    ];

    /// A time on day `day` of that month, UTC.
    fn at(day: i64, h: i64, m: i64, s: i64) -> i64 {
        MIDNIGHT + (day - 27) * 86_400 + h * 3600 + m * 60 + s
    }

    #[test]
    fn each_is_told_once_two_minutes_before() {
        let p = Pass { begins: at(27, 6, 27, 40), highest: at(27, 6, 28, 59), ends: at(27, 6, 31, 56), from: 247.5, facing: 202.5, to: 157.5, high: 29.0 };
        let after = Pass { begins: p.begins + 86_400, highest: p.highest + 86_400, ends: p.ends + 86_400, ..p };
        let mut f = Found { all: vec![p, after], ..Found::default() };
        assert_eq!(f.due(p.begins - BEFORE - 1), None);
        assert_eq!(f.due(p.begins - BEFORE), Some(p));
        assert_eq!(f.due(p.begins - BEFORE + 1), None);
        // Looked for again in between, and a second or two off what it was: it's been told.
        f.all[0].highest += 2;
        assert_eq!(f.due(p.begins - 30), None);
        assert_eq!(f.due(after.begins - 60), Some(after));
        // Begun already, it's too late to be told of it.
        let mut late = Found { all: vec![p], ..Found::default() };
        assert_eq!(late.due(p.begins + 60), None);
        assert_eq!((p.minutes(), Pass { ends: p.begins + 10, ..p }.minutes()), (4, 1));
    }

    #[test]
    fn a_pass_is_when_and_where_its_published() {
        // Heavens-Above's for three cities, worked out its own way, from the station's orbital elements: when it can first be seen,
        // when it's highest, how high and which way, and when it's last seen.
        let (houston, london, sydney) = ((29.7604, -95.3698), (51.5074, -0.1278), (-33.8688, 151.2093));
        let published = [
            (london, 0, at(27, 6, 27, 40), at(27, 6, 28, 59), 29.0, 202.5, at(27, 6, 31, 56)),
            (london, 0, at(28, 5, 41, 17), at(28, 5, 41, 17), 36.0, 180.0, at(28, 5, 43, 52)),
            (sydney, 0, at(27, 10, 25, 51), at(27, 10, 28, 37), 23.0, 315.0, at(27, 10, 30, 27)),
            (sydney, 1, at(28, 9, 37, 3), at(28, 9, 40, 20), 44.0, 315.0, at(28, 9, 43, 35)),
            (houston, 1, at(29, 12, 40, 47), at(29, 12, 43, 29), 22.0, 45.0, at(29, 12, 46, 11)),
        ];
        for ((lat, lon), fix, begins, highest, high, facing, ends) in published {
            let fix = &COURSE[fix];
            let all = over(fix, lat, lon, begins - 3600);
            let p = all.iter().find(|p| (p.highest - highest).abs() < 600).unwrap_or_else(|| panic!("none at {highest}: {all:?}"));
            println!("{:+} s, highest {:+} s, gone {:+} s; {:.1} degrees up (published {high}), facing {:.0} (published {facing})", p.begins - begins, p.highest - highest, p.ends - ends, p.high, p.facing);
            assert!((p.begins - begins).abs() <= 20 && (p.highest - highest).abs() <= 20 && (p.ends - ends).abs() <= 20);
            assert!((p.high - high).abs() < 1.5 && (p.facing - facing).abs() <= 22.5);
        }
    }
}
