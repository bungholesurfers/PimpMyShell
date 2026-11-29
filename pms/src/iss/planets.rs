//! The planets in the sky of somebody standing right under the station, for the card that's a window on space: which of them are
//! up, and where on the card each one goes.
//!
//! Three things make that: which way each planet is from the Earth (`direction`), where the station has got to since it was last
//! heard from (`later`), and the sky of the spot under it, laid on the card (`sky`). All of it is in the frame the station's
//! position comes in: from the Earth's centre, x towards the March equinox and z towards the sky's north pole, as they were at
//! the start of 2000 ("J2000"). That frame is fixed to the stars, so the Earth's turning doesn't come into it: straight up, for
//! whoever's under the station, is the way from the Earth's centre to the station.
//!
//! All of it is rough, and right to a fraction of a degree, where a degree is about three pixels at the most on a card 400 wide:
//!
//! - The planets go round on JPL's "Approximate Positions of the Planets" (<https://ssd.jpl.nasa.gov/planets/approx_pos.html>,
//!   Table 1): ellipses that change at a steady rate, good from 1800 to 2050. JPL gives their worst errors, seen from the Sun, as
//!   0.17 degrees for Saturn, 0.11 for Jupiter and 0.015 or less for the others. Seen from the Earth, against JPL's Horizons
//!   at four dates from 2020 to 2049, the directions here are within 0.13 degrees (Saturn's the worst, then Jupiter; the
//!   others within 0.04), and Saturn's is still within 0.22 in 2100: a test has the figures.
//! - The Earth is put at the centre it shares with the Moon, about 4,700 km from its own: at most 0.007 degrees, for Venus at
//!   its nearest. Standing on the ground rather than at the Earth's centre is 6,400 km more, 0.01 degrees likewise.
//! - Left out: the time the planets' light takes to get here and the lean the Earth's own speed gives it (0.02 degrees together,
//!   at most), the nodding of the Earth's axis (0.005), and the 69 seconds between UTC and the tables' own time (0.002).
//! - If the station's frame should turn out to be the equator of the day rather than 2000's, that's 0.4 degrees in 2026.
//! - The station goes round on a plain ellipse, as if the Earth were a point and there were no air. The Earth's bulge (J2) turns
//!   the real orbit and changes how long a turn takes: over half an hour that moves the spot under the station by an eighth of
//!   a degree at the worst (a test measures it against an orbit with the bulge in). The air's drag is some metres in that time.

use std::f64::consts::TAU;

/// The Earth's pull: its mass times the constant of gravity, in km^3/s^2.
const MU: f64 = 398600.4418;
/// The tilt of the Earth's equator to its path round the Sun at the start of 2000, in degrees.
const OBLIQUITY: f64 = 23.43928;
/// The start of 2000 as the tables count it, 1 January at noon: in seconds since 1970.
const J2000: f64 = 946_728_000.0;
/// The planets stop this many centuries from 2000, either side: further than that the tables' steady rates stop making sense.
const CENTURIES: f64 = 30.0;

/// How far from straight up a planet may be and still be in the sky, in degrees.
pub const RADIUS: f64 = 90.0;
/// How far from the middle of the card the horizon is: ahead and behind, as a part of the card's width.
const ACROSS: f64 = 0.46;
/// How far from the middle of the card the horizon is: to either side of the track, as a part of the card's height.
const DOWN: f64 = 0.38;

/// The planets there are to see: all but the one that's stood on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Planet {
    Mercury,
    Venus,
    Mars,
    Jupiter,
    Saturn,
    Uranus,
    Neptune,
}

impl Planet {
    /// Every planet, from the Sun outwards.
    pub const ALL: [Planet; 7] =
        [Planet::Mercury, Planet::Venus, Planet::Mars, Planet::Jupiter, Planet::Saturn, Planet::Uranus, Planet::Neptune];

    /// Its name in small letters, as a key: "mercury" ... "neptune".
    pub fn name(self) -> &'static str {
        match self {
            Planet::Mercury => "mercury",
            Planet::Venus => "venus",
            Planet::Mars => "mars",
            Planet::Jupiter => "jupiter",
            Planet::Saturn => "saturn",
            Planet::Uranus => "uranus",
            Planet::Neptune => "neptune",
        }
    }
}

/// A planet's path round the Sun, as JPL's table has it: a row of numbers for the start of 2000, and a row of how much each
/// changes in a century. In each row: half the ellipse's length in au (the table's a), how far it is from round (e), its tilt to
/// the Earth's path in degrees (I), then three places on it in degrees round from the March equinox: where the planet would
/// be if it went at a steady speed (L), where it comes nearest the Sun (long.peri.), and where it crosses the Earth's path
/// going north (long.node.).
type Orbit = [[f64; 6]; 2];

/// The planets' paths, in `Planet::ALL`'s order: Table 1 of <https://ssd.jpl.nasa.gov/planets/approx_pos.html>, digit for digit.
const ORBITS: [Orbit; 7] = [
    [[0.38709927, 0.20563593, 7.00497902, 252.25032350, 77.45779628, 48.33076593],
     [0.00000037, 0.00001906, -0.00594749, 149472.67411175, 0.16047689, -0.12534081]],
    [[0.72333566, 0.00677672, 3.39467605, 181.97909950, 131.60246718, 76.67984255],
     [0.00000390, -0.00004107, -0.00078890, 58517.81538729, 0.00268329, -0.27769418]],
    [[1.52371034, 0.09339410, 1.84969142, -4.55343205, -23.94362959, 49.55953891],
     [0.00001847, 0.00007882, -0.00813131, 19140.30268499, 0.44441088, -0.29257343]],
    [[5.20288700, 0.04838624, 1.30439695, 34.39644051, 14.72847983, 100.47390909],
     [-0.00011607, -0.00013253, -0.00183714, 3034.74612775, 0.21252668, 0.20469106]],
    [[9.53667594, 0.05386179, 2.48599187, 49.95424423, 92.59887831, 113.66242448],
     [-0.00125060, -0.00050991, 0.00193609, 1222.49362201, -0.41897216, -0.28867794]],
    [[19.18916464, 0.04725744, 0.77263783, 313.23810451, 170.95427630, 74.01692503],
     [-0.00196176, -0.00004397, -0.00242939, 428.48202785, 0.40805281, 0.04240589]],
    [[30.06992276, 0.00859048, 1.77004347, -55.12002969, 44.96476227, 131.78422574],
     [0.00026291, 0.00005105, 0.00035372, 218.45945325, -0.32241464, -0.00508664]],
];

/// The Earth's path, from the same table: the path of the centre the Earth and the Moon turn about, strictly, which is about
/// 4,700 km from the Earth's own centre. That's close enough: seen from the nearest a planet comes, it's 0.007 degrees.
const EARTH: Orbit = [
    [1.00000261, 0.01671123, -0.00001531, 100.46457166, 102.93768193, 0.0],
    [0.00000562, -0.00004392, -0.01294668, 35999.37244981, 0.32327364, 0.0],
];

/// The sum of two vectors, each taken so many times: `a * x + b * y`.
fn mix(a: [f64; 3], x: f64, b: [f64; 3], y: f64) -> [f64; 3] {
    [a[0] * x + b[0] * y, a[1] * x + b[1] * y, a[2] * x + b[2] * y]
}

/// How much of one vector lies along another (their dot product).
fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// The vector square to both (their cross product).
fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// Whether all three are numbers.
fn finite(v: [f64; 3]) -> bool {
    v.iter().all(|x| x.is_finite())
}

/// The same way as `v` and one long: unless `v` has no length, or isn't numbers. However long or short `v` is.
fn unit(v: [f64; 3]) -> Option<[f64; 3]> {
    let most = v.iter().fold(0.0f64, |most, x| most.max(x.abs()));
    if !finite(v) || most <= 0.0 {
        return None;
    }
    // By its longest part first, so that squaring what's left can't run out of room.
    let v = [v[0] / most, v[1] / most, v[2] / most];
    let length = dot(v, v).sqrt();
    Some([v[0] / length, v[1] / length, v[2] / length])
}

/// The angle between two directions, each one long, in degrees.
fn apart(a: [f64; 3], b: [f64; 3]) -> f64 {
    dot(a, b).clamp(-1.0, 1.0).acos().to_degrees()
}

/// Centuries since the start of 2000, at `unix`: as the tables count time, and no further than they can be asked about.
fn centuries(unix: i64) -> f64 {
    ((unix as f64 - J2000) / 86_400.0 / 36_525.0).clamp(-CENTURIES, CENTURIES)
}

/// Where something on `orbit` is from the Sun, `t` centuries after the start of 2000, in au: x towards the March equinox of
/// 2000, z square to the Earth's path of then (the ecliptic), to its north.
fn around_sun(orbit: &Orbit, t: f64) -> [f64; 3] {
    let now = |column: usize| orbit[0][column] + orbit[1][column] * t;
    let (a, e) = (now(0), now(1));
    let (tilt, node) = (now(2).to_radians(), now(5).to_radians());
    // From where it crosses the Earth's path to where it's nearest the Sun, along its own.
    let nearest = now(4).to_radians() - node;
    // How far round it would be from its nearest point if it went at a steady speed: between a half turn back and a half on.
    let steady = ((now(3) - now(4) + 180.0).rem_euclid(360.0) - 180.0).to_radians();
    // How far round it is: Kepler's equation, `steady = round - e * sin(round)`, by Newton's method. With paths as round as
    // these (e is 0.21 at most) four or five steps get all the digits there are.
    let mut round = steady + e * steady.sin();
    for _ in 0..12 {
        let step = (steady - (round - e * round.sin())) / (1.0 - e * round.cos());
        round += step;
        if step.abs() < 1e-13 {
            break;
        }
    }
    // In the path's own plane, x towards its nearest point to the Sun; then turned to where the path lies.
    let (x, y) = (a * (round.cos() - e), a * (1.0 - e * e).sqrt() * round.sin());
    let ((sin_near, cos_near), (sin_node, cos_node), (sin_tilt, cos_tilt)) = (nearest.sin_cos(), node.sin_cos(), tilt.sin_cos());
    [
        (cos_near * cos_node - sin_near * sin_node * cos_tilt) * x + (-sin_near * cos_node - cos_near * sin_node * cos_tilt) * y,
        (cos_near * sin_node + sin_near * cos_node * cos_tilt) * x + (-sin_near * sin_node + cos_near * cos_node * cos_tilt) * y,
        sin_near * sin_tilt * x + cos_near * sin_tilt * y,
    ]
}

/// A vector measured against the Earth's path round the Sun, measured against its equator instead: both of 2000.
fn equatorial(v: [f64; 3]) -> [f64; 3] {
    let (sin, cos) = OBLIQUITY.to_radians().sin_cos();
    [v[0], cos * v[1] - sin * v[2], sin * v[1] + cos * v[2]]
}

/// Which way `planet` is from the Earth's centre at `unix` (seconds since 1970, UTC): a unit vector, J2000 mean equator and
/// equinox.
///
/// Where the planet is this minute, not where its light of some minutes ago shows it, and with the other small things the top
/// of this file lists left out: right to 0.1 degrees or so until 2050.
pub fn direction(planet: Planet, unix: i64) -> [f64; 3] {
    let t = centuries(unix);
    let from_earth = mix(around_sun(&ORBITS[planet as usize], t), 1.0, around_sun(&EARTH, t), -1.0);
    // A planet is never where the Earth is: the fallback is there so that nothing can come out that isn't a direction.
    unit(equatorial(from_earth)).unwrap_or([1.0, 0.0, 0.0])
}

/// Which way the Sun is from the Earth's centre at `unix`, as `direction` has the planets: the tests tell by it when a planet is
/// behind the Earth or in front of the Sun.
#[cfg(test)]
fn sun(unix: i64) -> [f64; 3] {
    unit(equatorial(around_sun(&EARTH, centuries(unix)).map(|x| -x))).unwrap_or([1.0, 0.0, 0.0])
}

/// The two functions (Stumpff's c2 and c3) that let one formula carry a body along any kind of orbit: of `z`, which is the
/// square of the angle it's gone round, for an ellipse.
fn stumpff(z: f64) -> (f64, f64) {
    if z.abs() < 0.1 {
        // Near nothing the formulas below take two nearly equal numbers from each other: their sums, term by term, don't.
        let (mut c, mut s, mut c_term, mut s_term) = (0.0, 0.0, 0.5, 1.0 / 6.0);
        for k in 1..=8 {
            let k = f64::from(k);
            c += c_term;
            s += s_term;
            c_term *= -z / ((2.0 * k + 1.0) * (2.0 * k + 2.0));
            s_term *= -z / ((2.0 * k + 2.0) * (2.0 * k + 3.0));
        }
        (c, s)
    } else if z > 0.0 {
        let root = z.sqrt();
        ((1.0 - root.cos()) / z, (root - root.sin()) / (root * z))
    } else {
        let root = (-z).sqrt();
        ((root.cosh() - 1.0) / -z, (root.sinh() - root) / (root * -z))
    }
}

/// `later`, when there's an answer.
fn carried(r0: [f64; 3], v0: [f64; 3], dt: f64) -> Option<([f64; 3], [f64; 3])> {
    if dt == 0.0 {
        return Some((r0, v0));
    }
    if !finite(r0) || !finite(v0) || !dt.is_finite() {
        return None;
    }
    let far = dot(r0, r0).sqrt();
    // How hard it turns about the Earth, squared: none at all is a fall straight through the Earth's centre.
    let turning = dot(cross(r0, v0), cross(r0, v0));
    if !(far > 0.0 && far.is_finite() && turning > 0.0 && turning.is_finite()) {
        return None;
    }
    let root_mu = MU.sqrt();
    // Its speed away from the Earth, and one over half the length of its ellipse: nothing for an orbit that just gets away,
    // less for one that gets away with speed to spare.
    let outward = dot(r0, v0) / far;
    let alpha = 2.0 / far - dot(v0, v0) / MU;
    // The nearest it comes to the Earth's centre.
    let width = turning / MU;
    let nearest = width / (1.0 + (1.0 - width * alpha).max(0.0).sqrt());
    // Whole turns of an ellipse bring it back where it was: only what's left over matters.
    let dt = if alpha > 0.0 { dt % (TAU / (root_mu * alpha.powf(1.5))) } else { dt };

    // Kepler's equation in its universal form: how far along it's got, `along`, grows with time by its distance from the
    // Earth, which is never less than `nearest`. So the answer's between none and `most` (a hair more, for the sums' sake),
    // and on a circle it's the first guess. Newton's method; and half of what's left of that range instead, whenever a step
    // would leave it or isn't half the size of the one before: so it always gets there, and in a step or two for the station.
    let most = root_mu * dt / nearest * (1.0 + 1e-9);
    if !most.is_finite() {
        return None;
    }
    let (mut low, mut high) = (most.min(0.0), most.max(0.0));
    let mut along = root_mu * dt / far;
    let close = 1e-13 * most.abs();
    let (swing, bend) = (far * outward / root_mu, 1.0 - alpha * far);
    let (mut last, mut found) = (f64::INFINITY, false);
    for _ in 0..200 {
        let (c, s) = stumpff(alpha * along * along);
        // The time this much takes, less `dt`; and how fast that changes with it, which is its distance from the Earth there.
        let short = swing * along * along * c + bend * along.powi(3) * s + far * along - root_mu * dt;
        let slope = swing * along * (1.0 - alpha * along * along * s) + bend * along * along * c + far;
        // On a way out, far too much makes numbers too big to hold.
        let sound = short.is_finite() && slope.is_finite();
        let step = short / slope;
        if sound && step.abs() <= close {
            along -= step;
            found = true;
            break;
        }
        if if sound { short > 0.0 } else { dt > 0.0 } {
            high = along;
        } else {
            low = along;
        }
        let newton = sound && along - step > low && along - step < high && step.abs() < 0.5 * last;
        let next = if newton { along - step } else { 0.5 * (low + high) };
        last = (next - along).abs();
        along = next;
        if last <= close {
            found = true;
            break;
        }
    }
    if !found {
        return None;
    }

    // Where it is and how it moves are each so much of where it was and how it moved.
    let z = alpha * along * along;
    let (c, s) = stumpff(z);
    let r = mix(r0, 1.0 - along * along / far * c, v0, dt - along.powi(3) / root_mu * s);
    let now_far = dot(r, r).sqrt();
    let v = mix(r0, root_mu / (now_far * far) * along * (z * s - 1.0), v0, 1.0 - along * along / now_far * c);
    (finite(r) && finite(v) && now_far > 0.0).then_some((r, v))
}

/// Where the station is, and how it's moving, `dt` seconds after it was at `r` (km) moving at `v` (km/s): the same frame.
///
/// For a reading that's some minutes old: `dt` before now is where it was, if it's negative. The orbit is the ellipse (or the
/// way out, for something going fast enough to leave) that a point for an Earth and no air would give: see the top of this
/// file for what that leaves out. Where there's no telling (a reading that isn't numbers, something at the Earth's centre or
/// falling straight to it, a time without end), what was given comes back as it was.
pub fn later(r: [f64; 3], v: [f64; 3], dt: f64) -> ([f64; 3], [f64; 3]) {
    carried(r, v, dt).unwrap_or((r, v))
}

/// `sky`, for things that are each in a given direction (of any length): planets, and the stars too (stars.rs), which are
/// placed the same way so that each planet's among the stars it's really among.
pub(super) fn placed<T: Copy>(r: [f64; 3], v: [f64; 3], planets: &[(T, [f64; 3])]) -> Vec<(T, f32, f32)> {
    let (Some(up), Some(going)) = (unit(r), unit(v)) else { return Vec::new() };
    // The way the station's going over the ground: none, for one going straight up or down.
    let level = mix(going, 1.0, up, -dot(going, up));
    let Some(ahead) = Some(level).filter(|level| dot(*level, *level) > 1e-18).and_then(unit) else { return Vec::new() };
    // To the left of somebody on the ground who faces the way the station goes.
    let left = cross(up, ahead);
    let place = |(planet, way): &(T, [f64; 3])| {
        let way = unit(*way).filter(|way| apart(*way, up) <= RADIUS)?;
        let (across, down) = (0.5 + ACROSS * dot(way, ahead), 0.5 - DOWN * dot(way, left));
        Some((*planet, across.clamp(0.0, 1.0) as f32, down.clamp(0.0, 1.0) as f32))
    };
    planets.iter().filter_map(place).collect()
}

/// The sky of somebody standing under the station, which is at `r` (km) moving at `v` (km/s) at `unix`: each planet that's no
/// further than RADIUS from straight up, and where it is on a card: across it (0 at the left edge to 1 at the right) and down
/// it (0 at the top to 1 at the bottom).
///
/// Straight up is the middle of the card, and the horizon an ellipse that just fits inside it. What the station's flying
/// towards is at the right and what it's leaving at the left; what's to the left of its track, for somebody facing the way it
/// goes, is at the top. The planets come in `Planet::ALL`'s order. A reading that isn't numbers, or has no length, or a
/// station going straight up or down, gives an empty sky.
pub fn sky(r: [f64; 3], v: [f64; 3], unix: i64) -> Vec<(Planet, f32, f32)> {
    placed(r, v, &Planet::ALL.map(|planet| (planet, direction(planet, unix))))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Seconds since 1970 of a date and a time, UTC.
    fn utc(year: i64, month: i64, day: i64, hour: i64, minute: i64) -> i64 {
        // Years from March, so that February's odd day is the last of one.
        let year = if month <= 2 { year - 1 } else { year };
        let (era, of_era) = (year.div_euclid(400), year.rem_euclid(400));
        let of_year = (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5 + day - 1;
        let days = era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468;
        days * 86_400 + hour * 3600 + minute * 60
    }

    /// The direction of a place in the sky given the astronomers' way: right ascension and declination, in degrees.
    fn ra_dec(ra: f64, dec: f64) -> [f64; 3] {
        let (ra, dec) = (ra.to_radians(), dec.to_radians());
        [dec.cos() * ra.cos(), dec.cos() * ra.sin(), dec.sin()]
    }

    /// How long a vector is.
    fn length(v: [f64; 3]) -> f64 {
        dot(v, v).sqrt()
    }

    /// A round orbit like the station's, 6800 km from the Earth's centre and tilted 51.6 degrees: where it starts, how it moves
    /// there, and how long a turn takes.
    fn round_orbit() -> ([f64; 3], [f64; 3], f64) {
        let speed = (MU / 6800.0).sqrt();
        let tilt = 51.6f64.to_radians();
        ([6800.0, 0.0, 0.0], [0.0, speed * tilt.cos(), speed * tilt.sin()], TAU * (6800.0f64.powi(3) / MU).sqrt())
    }

    #[test]
    fn dates_come_out_right() {
        assert_eq!(utc(1970, 1, 1, 0, 0), 0);
        assert_eq!(utc(2000, 1, 1, 12, 0), 946_728_000);
        assert_eq!(utc(2000, 2, 29, 0, 0), 951_782_400);
        assert_eq!(utc(2026, 11, 27, 0, 0), 1_795_737_600);
    }

    #[test]
    fn names_are_keys() {
        assert_eq!(Planet::ALL.map(Planet::name), ["mercury", "venus", "mars", "jupiter", "saturn", "uranus", "neptune"]);
        // The table's rows are found by a planet's place in ALL.
        assert!(Planet::ALL.iter().enumerate().all(|(i, planet)| *planet as usize == i));
    }

    #[test]
    fn jupiter_and_saturn_meet_in_december_2020() {
        // The great conjunction of 21 December 2020, closest at about 18:20 UTC: a tenth of a degree apart.
        let at = utc(2020, 12, 21, 18, 0);
        let gap = apart(direction(Planet::Jupiter, at), direction(Planet::Saturn, at));
        println!("Jupiter to Saturn, 2020-12-21 18:00: {gap:.3} degrees (0.102 by Horizons)");
        assert!(gap < 0.3, "{gap}");
        // A month either side they're degrees apart: it's a meeting, not two planets that are always together.
        assert!(apart(direction(Planet::Jupiter, at - 40 * 86_400), direction(Planet::Saturn, at - 40 * 86_400)) > 2.0);
        assert!(apart(direction(Planet::Jupiter, at + 40 * 86_400), direction(Planet::Saturn, at + 40 * 86_400)) > 2.0);
    }

    #[test]
    fn mars_is_opposite_the_sun_in_october_2020() {
        let at = utc(2020, 10, 13, 23, 0);
        let from_sun = apart(direction(Planet::Mars, at), sun(at));
        println!("Mars to the Sun, 2020-10-13 23:00: {from_sun:.2} degrees");
        assert!(from_sun > 170.0, "{from_sun}");
    }

    #[test]
    fn venus_passes_the_sun_in_january_2022() {
        // Between us and the Sun on 9 January 2022, passing about 5 degrees to its north.
        let at = utc(2022, 1, 9, 0, 0);
        let from_sun = apart(direction(Planet::Venus, at), sun(at));
        println!("Venus to the Sun, 2022-01-09 00:00: {from_sun:.2} degrees");
        assert!(from_sun < 6.0, "{from_sun}");
        // And it's never far from it: 47 degrees or so at the most.
        let from_sun = |at: i64| apart(direction(Planet::Venus, at), sun(at));
        let widest = (0..600).map(|day| from_sun(at + day * 86_400)).fold(0.0, f64::max);
        assert!(widest > 44.0 && widest < 48.5, "{widest}");
    }

    #[test]
    fn every_direction_is_one_long_and_near_the_earths_path() {
        // The Earth's path round the Sun (the ecliptic) seen from the Earth: square to this.
        let north = equatorial([0.0, 0.0, 1.0]);
        let mut furthest = [0.0f64; 7];
        // Every 5 days and 7 hours from 2020 to 2040.
        let mut at = utc(2020, 1, 1, 0, 0);
        while at < utc(2040, 1, 1, 0, 0) {
            for (i, planet) in Planet::ALL.into_iter().enumerate() {
                let way = direction(planet, at);
                assert!((length(way) - 1.0).abs() < 1e-12, "{planet:?} at {at}: {way:?}");
                furthest[i] = furthest[i].max((90.0 - apart(way, north)).abs());
            }
            at += 5 * 86_400 + 7 * 3600;
        }
        println!("furthest from the Earth's path, 2020-2040, Mercury to Neptune: {furthest:.2?}");
        // Venus gets furthest, when it passes close to us far from where its path crosses ours: 8.56 degrees on 19 March 2025,
        // by Horizons. The others keep within 8 (Mars gets to 6, in these years).
        for (planet, furthest) in Planet::ALL.into_iter().zip(furthest) {
            assert!(furthest < if planet == Planet::Venus { 9.0 } else { 8.0 }, "{planet:?}: {furthest}");
        }
        assert!((furthest[1] - 8.56).abs() < 0.1, "Venus, March 2025: {}", furthest[1]);
    }

    /// Where JPL's Horizons has each planet seen from the Earth's centre (<https://ssd.jpl.nasa.gov/api/horizons.api>, asked on
    /// 27 November 2026: COMMAND 199 to 899, CENTER 500@399, QUANTITIES 1, which is the astrometric right ascension and
    /// declination, ICRF, in degrees) at 2020-12-21 18:00, 2026-11-27 00:00, 2035-06-15 12:00 and 2049-07-01 12:00 UTC, and
    /// at 2100-01-01 00:00, fifty years after the table's last good one.
    const HORIZONS: [[(f64, f64); 5]; 7] = [
        [(271.06390, -25.01017), (224.16882, -14.75866), (60.45970, 16.66837), (94.80134, 24.16814), (288.29832, -24.49068)],
        [(245.67899, -20.48069), (204.04748, -9.08156), (67.08094, 21.02844), (55.37073, 17.07590), (321.70407, -16.98092)],
        [(20.95912, 9.50419), (152.90970, 13.52703), (341.09709, -11.41812), (111.83063, 22.99077), (25.77959, 11.68973)],
        [(302.49780, -20.57496), (148.74377, 13.51269), (37.96930, 13.81084), (102.53683, 22.96358), (198.77495, -6.55953)],
        [(302.47626, -20.47520), (8.12294, 0.67379), (125.11857, 20.06249), (296.35757, -21.20324), (203.34026, -7.13730)],
        [(34.48999, 13.30962), (61.24466, 20.65722), (100.08376, 23.43819), (163.62747, 7.78199), (15.30245, 5.84065)],
        [(349.41319, -5.73346), (1.75418, -0.76692), (22.48938, 7.65469), (52.61454, 17.26135), (167.38830, 6.45153)],
    ];

    #[test]
    fn the_planets_are_where_horizons_has_them() {
        let dates = [(2020, 12, 21, 18), (2026, 11, 27, 0), (2035, 6, 15, 12), (2049, 7, 1, 12), (2100, 1, 1, 0)];
        let dates = dates.map(|(year, month, day, hour)| utc(year, month, day, hour, 0));
        for (planet, places) in Planet::ALL.into_iter().zip(HORIZONS) {
            let off: Vec<f64> = dates.iter().zip(places).map(|(at, (ra, dec))| apart(direction(planet, *at), ra_dec(ra, dec))).collect();
            println!("{:8} off Horizons by {off:.3?} degrees", planet.name());
            // Half a degree would do for the card. What's ignored and the table's own errors come to a quarter of that until
            // 2050, and to a quarter of a degree in 2100.
            assert!(off[..4].iter().all(|off| *off < 0.15) && off[4] < 0.25, "{planet:?}: {off:?}");
        }
    }

    #[test]
    fn any_time_at_all_gives_a_direction() {
        for at in [i64::MIN, -1_000_000_000_000, 0, 1_000_000_000_000, i64::MAX] {
            for planet in Planet::ALL {
                let way = direction(planet, at);
                assert!(finite(way) && (length(way) - 1.0).abs() < 1e-12, "{planet:?} at {at}: {way:?}");
            }
            assert!(sky([6800.0, 0.0, 0.0], [0.0, 4.75, 5.99], at).len() <= 7);
        }
    }

    #[test]
    fn a_round_orbit_comes_back_to_where_it_started() {
        let (r, v, turn) = round_orbit();
        let (back, moving) = later(r, v, turn);
        assert!(length(mix(back, 1.0, r, -1.0)) < 1e-3, "within a metre: {back:?}");
        assert!(length(mix(moving, 1.0, v, -1.0)) < 1e-6, "{moving:?}");
        // A quarter of the way round, it's where it was heading, and heading back the way it came.
        let (quarter, moving) = later(r, v, turn / 4.0);
        let speed = length(v);
        assert!(length(mix(quarter, 1.0, v, -6800.0 / speed)) < 1e-6, "{quarter:?}");
        assert!(length(mix(moving, 1.0, r, speed / 6800.0)) < 1e-9, "{moving:?}");
        // And it's as far from the Earth, and as fast, all the way round and for days after.
        for step in -200..3000 {
            let (r, v) = later(r, v, f64::from(step) * 97.3);
            assert!((length(r) - 6800.0).abs() < 1e-6 && (length(v) - speed).abs() < 1e-9, "after {step} steps: {r:?} {v:?}");
        }
    }

    #[test]
    fn no_time_is_no_change_and_time_runs_both_ways() {
        let (r, v) = ([6800.0, 12.5, -3.25], [0.5, 4.75, 5.99]);
        assert_eq!(later(r, v, 0.0), (r, v));
        assert_eq!(later(r, v, -0.0), (r, v));
        let (before, moving) = later(r, v, -1234.5);
        assert!(length(mix(before, 1.0, r, -1.0)) > 5000.0, "it was somewhere else: {before:?}");
        let (again, moving) = later(before, moving, 1234.5);
        assert!(length(mix(again, 1.0, r, -1.0)) < 1e-6 && length(mix(moving, 1.0, v, -1.0)) < 1e-9, "{again:?} {moving:?}");
        // A short while back is behind it: about where it was, less how far it goes in that time.
        let (just_before, _) = later(r, v, -1.0);
        assert!(length(mix(just_before, 1.0, mix(r, 1.0, v, -1.0), -1.0)) < 0.01, "{just_before:?}");
        // On the round orbit, a quarter turn back is opposite a quarter turn on.
        let (r, v, turn) = round_orbit();
        assert!(length(mix(later(r, v, -turn / 4.0).0, 1.0, later(r, v, turn / 4.0).0, 1.0)) < 1e-6);
    }

    /// The two things an orbit keeps, whatever its shape: its energy (for each kg) and how it turns about the Earth.
    fn kept(r: [f64; 3], v: [f64; 3]) -> (f64, [f64; 3]) {
        (dot(v, v) / 2.0 - MU / length(r), cross(r, v))
    }

    #[test]
    fn a_long_orbit_keeps_its_energy_and_its_turning() {
        // From 7000 km out to 31,000 and back: an ellipse well off round (e is 0.64), and a turn takes 7 hours and a half.
        let (r, v) = ([7000.0, 0.0, 0.0], [1.0, 6.0, 7.5]);
        let (energy, turning) = kept(r, v);
        for step in -40..400 {
            let dt = f64::from(step) * 613.7;
            let (r, v) = later(r, v, dt);
            let (energy_now, turning_now) = kept(r, v);
            assert!((energy_now / energy - 1.0).abs() < 1e-9, "energy after {dt} s: {energy_now} for {energy}");
            assert!(length(mix(turning_now, 1.0, turning, -1.0)) / length(turning) < 1e-9, "turning after {dt} s: {turning_now:?}");
        }
        // A second at a time, the slow way, it gets to where `later` says: two hours on, to within a centimetre.
        let ((slow_r, slow_v), (said_r, said_v)) = (stepped(r, v, 7200, 0.0), later(r, v, 7200.0));
        assert!(length(mix(slow_r, 1.0, said_r, -1.0)) < 1e-5 && length(mix(slow_v, 1.0, said_v, -1.0)) < 1e-8, "{slow_r:?} {said_r:?}");
        // From its nearest point, half a turn later it's at its furthest, on the other side, going the other way.
        let (near, fast) = (7000.0, 9.0);
        let half_length = 1.0 / (2.0 / near - fast * fast / MU);
        let (r, v) = later([near, 0.0, 0.0], [0.0, fast, 0.0], TAU * (half_length.powi(3) / MU).sqrt() / 2.0);
        let far = 2.0 * half_length - near;
        assert!(length(mix(r, 1.0, [-far, 0.0, 0.0], -1.0)) < 1e-6, "{r:?}, for {far} km out");
        assert!(length(mix(v, 1.0, [0.0, -fast * near / far, 0.0], -1.0)) < 1e-9, "{v:?}");
        // And it gets round by the clock: a quarter of the time is much more than a quarter of the way from the near end.
        let (r, _) = later([near, 0.0, 0.0], [0.0, fast, 0.0], TAU * (half_length.powi(3) / MU).sqrt() / 4.0);
        assert!(r[0] < -half_length / 2.0 && r[1] > 0.0, "{r:?}");
    }

    #[test]
    fn what_leaves_the_earth_is_carried_too() {
        // Faster than anything stays: 12 km/s at 7000 km, where 10.7 gets away. And 9.4 at 18,500, where 6.6 does: a week of
        // that one took more of Newton's steps than there were, before the halving.
        for (r, v) in [([7000.0, 0.0, 0.0], [2.0, 11.0, 4.4]), ([18450.0, -495.0, 1337.0], [5.5566, 5.3482, 5.3835])] {
            let (energy, turning) = kept(r, v);
            assert!(energy > 0.0);
            for dt in [-5000.0, 10.0, 600.0, 86_400.0, 664_377.0, 1e7] {
                let (r, v) = later(r, v, dt);
                let (energy_now, turning_now) = kept(r, v);
                assert!((energy_now / energy - 1.0).abs() < 1e-9, "energy after {dt} s: {energy_now} for {energy}");
                assert!(length(mix(turning_now, 1.0, turning, -1.0)) / length(turning) < 1e-9, "turning after {dt} s: {turning_now:?}");
            }
            assert!(length(later(r, v, 86_400.0).0) > 500_000.0);
        }
    }

    #[test]
    fn what_cant_be_carried_comes_back_as_it_was() {
        let (r, v) = ([6800.0, 0.0, 0.0], [0.0, 4.75, 5.99]);
        // The same bits: a NaN isn't equal to itself.
        let bits = |(r, v): ([f64; 3], [f64; 3])| (r.map(f64::to_bits), v.map(f64::to_bits));
        let same = |a: ([f64; 3], [f64; 3]), b: ([f64; 3], [f64; 3])| bits(a) == bits(b);
        for dt in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert!(same(later(r, v, dt), (r, v)));
        }
        // Nowhere, not moving, falling straight down, not numbers, and numbers too big to work with.
        let lost = [
            ([0.0; 3], v),
            (r, [0.0; 3]),
            (r, [3.0, 0.0, 0.0]),
            ([f64::NAN, 0.0, 0.0], v),
            (r, [0.0, f64::INFINITY, 0.0]),
            ([1e200, 0.0, 0.0], [0.0, 1e200, 0.0]),
        ];
        for (r, v) in lost {
            assert!(same(later(r, v, 600.0), (r, v)), "{r:?} {v:?}");
        }
        // Anything else that's numbers gives numbers, however odd.
        let odd = [
            ([1e-3, 0.0, 0.0], [0.0, 1e-3, 0.0], 1e9),
            ([6800.0, 0.0, 0.0], [0.0, 7.6, 0.0], 1e300),
            ([1e9, 0.0, 0.0], [0.0, 1e-9, 1e-9], -1e12),
            (r, [0.0, 300.0, 0.0], 1e15),
            ([1e-150, 0.0, 0.0], [0.0, 1e-150, 0.0], 5.0),
        ];
        for (r, v, dt) in odd {
            let (r, v) = later(r, v, dt);
            assert!(finite(r) && finite(v), "{r:?} {v:?}");
        }
    }

    /// The Earth's bulge at its equator, as its pull shows it (J2), and how far out its equator is, in km.
    const BULGE: f64 = 1.08263e-3;
    const EQUATOR: f64 = 6378.137;

    /// How the station is pulled at `r`, in km/s^2, by an Earth that bulges by `bulge`: by none, it's the pull `later` knows.
    fn pull(r: [f64; 3], bulge: f64) -> [f64; 3] {
        let far = length(r);
        let more = 1.5 * bulge * (EQUATOR / far).powi(2);
        let north = 5.0 * (r[2] / far).powi(2);
        let k = -MU / far.powi(3);
        [k * r[0] * (1.0 + more * (1.0 - north)), k * r[1] * (1.0 + more * (1.0 - north)), k * r[2] * (1.0 + more * (3.0 - north))]
    }

    /// The station `seconds` later, under that pull: a second at a time (Runge and Kutta's fourth-order step).
    fn stepped(mut r: [f64; 3], mut v: [f64; 3], seconds: usize, bulge: f64) -> ([f64; 3], [f64; 3]) {
        type V = [f64; 3];
        let sixths = |a: V, b: V, c: V, d: V| mix(mix(a, 1.0 / 6.0, b, 1.0 / 3.0), 1.0, mix(c, 1.0 / 3.0, d, 1.0 / 6.0), 1.0);
        for _ in 0..seconds {
            let (v1, a1) = (v, pull(r, bulge));
            let (v2, a2) = (mix(v, 1.0, a1, 0.5), pull(mix(r, 1.0, v1, 0.5), bulge));
            let (v3, a3) = (mix(v, 1.0, a2, 0.5), pull(mix(r, 1.0, v2, 0.5), bulge));
            let (v4, a4) = (mix(v, 1.0, a3, 1.0), pull(mix(r, 1.0, v3, 1.0), bulge));
            (r, v) = (mix(r, 1.0, sixths(v1, v2, v3, v4), 1.0), mix(v, 1.0, sixths(a1, a2, a3, a4), 1.0));
        }
        (r, v)
    }

    #[test]
    fn the_earths_bulge_is_a_small_thing_in_half_an_hour() {
        // From 24 places, 4 minutes apart round an orbit with the bulge in: where half an hour of it gets to, against where
        // `later` says, as angles from the Earth's centre. And the same without the bulge, where the two should agree.
        let (mut r, mut v) = ([6800.0, 0.0, 0.0], [0.0, 4.75, 5.99]);
        let (mut worst, mut worst_without) = (0.0f64, 0.0f64);
        for _ in 0..24 {
            let said = unit(later(r, v, 1800.0).0).unwrap();
            worst = worst.max(apart(unit(stepped(r, v, 1800, BULGE).0).unwrap(), said));
            worst_without = worst_without.max(length(mix(unit(stepped(r, v, 1800, 0.0).0).unwrap(), 1.0, said, -1.0)).to_degrees());
            (r, v) = stepped(r, v, 240, BULGE);
        }
        println!("half an hour without the Earth's bulge: {worst:.3} degrees off at the worst ({worst_without:.1e} with none)");
        assert!(worst < 0.15, "{worst}");
        assert!(worst_without < 1e-7, "{worst_without}");
    }

    #[test]
    fn straight_up_is_the_middle_and_ahead_is_the_right() {
        // Over the north pole, heading along x (and climbing a little, which makes no difference): y is to its left.
        let (r, v) = ([0.0, 0.0, 6800.0], [7.6, 0.0, 0.3]);
        let all = |way: [f64; 3]| placed(r, v, &Planet::ALL.map(|planet| (planet, way)));
        let one = |way: [f64; 3]| all(way)[0];
        assert_eq!(all([0.0, 0.0, 1.0]), Planet::ALL.map(|planet| (planet, 0.5, 0.5)));
        // Ahead, 30 degrees up: at the right. Behind: at the left. To the left of the track: at the top.
        let (low, high) = (30f64.to_radians().cos(), 30f64.to_radians().sin());
        let (_, across, down) = one([low, 0.0, high]);
        assert!((across - (0.5 + 0.46 * low as f32)).abs() < 1e-6 && down == 0.5, "{across} {down}");
        let (_, across, down) = one([-low, 0.0, high]);
        assert!((across - (0.5 - 0.46 * low as f32)).abs() < 1e-6 && down == 0.5, "{across} {down}");
        let (_, across, down) = one([0.0, low, high]);
        assert!(across == 0.5 && (down - (0.5 - 0.38 * low as f32)).abs() < 1e-6, "{across} {down}");
        // On the horizon it's still in the sky, at the card's edge less its margin; a degree under, it's gone.
        assert_eq!(one([1.0, 0.0, 0.0]), (Planet::Mercury, 0.96, 0.5));
        assert_eq!(one([0.0, -1.0, 0.0]), (Planet::Mercury, 0.5, 0.88));
        let under = 1f64.to_radians();
        assert!(all([under.cos(), 0.0, -under.sin()]).is_empty());
        assert!(all([0.0, 0.0, -1.0]).is_empty());
        // The direction's length is nothing to it; one that isn't a direction is left out.
        assert_eq!(one([0.0, 0.0, 1e-200]), (Planet::Mercury, 0.5, 0.5));
        assert_eq!(one([1e300, 0.0, 1e300]).2, 0.5);
        assert!(all([0.0; 3]).is_empty() && all([f64::NAN, 0.0, 1.0]).is_empty() && all([0.0, f64::INFINITY, 1.0]).is_empty());
        // Each planet by its own direction, in ALL's order.
        let three = [(Planet::Venus, [0.0, 0.0, -1.0]), (Planet::Mars, [0.0, 0.0, 1.0]), (Planet::Neptune, [1.0, 0.0, 1.0])];
        let some = placed(r, v, &three);
        assert_eq!(some.iter().map(|(planet, ..)| *planet).collect::<Vec<_>>(), [Planet::Mars, Planet::Neptune]);
    }

    #[test]
    fn the_real_sky_fits_the_card() {
        let (r, v, _) = round_orbit();
        let dates = [utc(2020, 12, 21, 18, 0), utc(2026, 11, 27, 19, 30), utc(2031, 3, 3, 3, 3), utc(2049, 7, 1, 12, 0)];
        for (i, at) in dates.into_iter().enumerate() {
            // Somewhere else round the orbit each time.
            let (r, v) = later(r, v, 1000.0 * i as f64);
            let up = sky(r, v, at);
            println!("{at}: {up:?}");
            assert!(up.len() <= 7);
            let on_card = |x: &f32| x.is_finite() && (0.0..=1.0).contains(x);
            assert!(up.iter().all(|(_, across, down)| on_card(across) && on_card(down)));
            // In ALL's order, and each one once.
            assert!(up.windows(2).all(|pair| (pair[0].0 as usize) < pair[1].0 as usize));
            // The ones that are up are the ones on the station's side of the Earth.
            let above: Vec<Planet> = Planet::ALL.into_iter().filter(|planet| dot(direction(*planet, at), r) >= 0.0).collect();
            assert_eq!(up.iter().map(|(planet, ..)| *planet).collect::<Vec<_>>(), above);
        }
    }

    #[test]
    fn every_planet_rises_and_sets_in_one_turn() {
        // Roughly the station's orbit: 6800 km out, tilted 51.6 degrees. A turn takes 93 minutes.
        let (r, v) = ([6800.0, 0.0, 0.0], [0.0, 4.75, 5.99]);
        let start = utc(2026, 11, 27, 19, 30);
        let mut seen = [0usize; 7];
        let minutes: Vec<i64> = (0..=93).step_by(5).collect();
        for minute in &minutes {
            let (r, v) = later(r, v, (minute * 60) as f64);
            for (planet, across, down) in sky(r, v, start + minute * 60) {
                assert!((0.0..=1.0).contains(&across) && (0.0..=1.0).contains(&down));
                seen[planet as usize] += 1;
            }
        }
        println!("steps in the sky, of {}, Mercury to Neptune: {seen:?}", minutes.len());
        assert!(seen.iter().all(|steps| *steps > 0 && *steps < minutes.len()), "{seen:?}");
    }

    #[test]
    fn a_bad_reading_is_an_empty_sky() {
        let at = utc(2026, 11, 27, 19, 30);
        let (r, v) = ([6800.0, 0.0, 0.0], [0.0, 4.75, 5.99]);
        assert!(!sky(r, v, at).is_empty(), "a good one isn't");
        let bad = [
            ([0.0; 3], v),
            (r, [0.0; 3]),
            ([0.0; 3], [0.0; 3]),
            ([f64::NAN, 0.0, 0.0], v),
            (r, [0.0, f64::NAN, 5.99]),
            ([f64::INFINITY, 0.0, 0.0], v),
            (r, [0.0, 4.75, f64::NEG_INFINITY]),
            // Straight up, and straight down.
            (r, [7.6, 0.0, 0.0]),
            (r, [-0.001, 0.0, 0.0]),
            ([1.0, 2.0, 3.0], [-2e-5, -4e-5, -6e-5]),
        ];
        for (r, v) in bad {
            assert!(sky(r, v, at).is_empty(), "{r:?} {v:?}");
            assert!(sky(r, v, i64::MAX).is_empty() && sky(r, v, i64::MIN).is_empty());
        }
        // Numbers too big or too small to square are still a place and a way.
        assert_eq!(sky([1e300, 0.0, 0.0], [0.0, 4.75e-300, 5.99e-300], at), sky(r, v, at));
    }
}
