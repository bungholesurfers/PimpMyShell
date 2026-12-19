//! Where PTV's main program is: a skate park on the Moon, at a place on it where Earth hangs low over the park's far side (the
//! skate park's `EARTH`), and the sky over it as it really is there this minute.
//!
//! - **The Moon** (`moon_sky`) is the Astronomical Almanac's short formula for it (good to a third of a degree, and to a few
//!   hundredths of an Earth radius for how far): where it is among the stars, seen from the Earth's middle.
//! - **The place** (`Sky`): the Moon keeps a face to the Earth, so from any place on it Earth stays put in its sky (the Moon's
//!   wobble, its libration, is left out: Earth's held still). The place is on the Moon's equator, as far round from the middle of
//!   the face it turns to us as Earth's height over the park says (82 degrees: near its limb). Its sky is turned into the park's
//!   directions by three of them that are the same in both: straight up, Earth, and what's square to the two. The Moon's own
//!   axis is taken to be the ecliptic's (it's a degree and a half off it).
//! - **The Sun** from there is the Sun from the Earth (they're a 400th of its distance apart): it goes round the park's sky once
//!   a month, half of it up and half down, along the Moon's equator: it sets past Earth, low on that side, and rises on the
//!   other. Up, it lights the park as the one light always did (`Light`); down, Earth does, as much as it's full then: new as
//!   the Sun sets by it, full by the time it rises again.
//! - **The stars** are the real ones (`STARS`: the Yale Bright Star Catalogue's down to magnitude 5.5, assets/stars), where
//!   they are in that sky, as bright as they are and of their own colors, and steady: there's no air to make them twinkle.
//! - **Earth** from there shows its face to the Moon (the point under the Moon), as much of it lit as is, as big as it is from
//!   that far (1.9 degrees across, give or take its distance), and turned as it really is in that sky.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use pms_draw::light::Light;
use pms_draw::solid::V3;

use super::earth::{Face, Globe, NOON_2000, greenwich, of_date, sun_sky};

type V = [f64; 3];

/// A star as a picture has it: which way it is, its color, and how big a spot.
pub(crate) type Star = (V3, [u8; 3], f32);

/// The Earth's mean radius, km: how big it looks from the Moon.
const EARTH_RADIUS: f64 = 6371.0;
/// How far one of the light's steps is (ms): the park's lit by where the Sun was at the last of them, as it moves a 25th of a
/// degree in that, and its shading's kept from one picture to the next till the next step (gpu3d.rs's kept faces, a set's plate).
const LIGHT_STEP: i64 = 5 * 60 * 1000;
/// How much of the light's everywhere by day (the park's own, as it always was) and in the night under a full Earth and a new
/// one; how strong Earth's light is when it's full (the Sun's being 1); and the Sun's height (its middle's, radians) over which
/// day turns to night: from its top edge going under to a little after its bottom edge has come up.
const AMBIENT_DAY: f32 = 0.55;
const AMBIENT_NIGHT: (f32, f32) = (0.24, 0.36);
const EARTHSHINE: f32 = 0.42;
const DUSK: (f32, f32) = (-0.005, 0.02);

/// The stars: the catalogue's (assets/stars/SOURCE.txt says how they're kept), each its way among the stars of 2000's equator
/// and equinox, how bright (V) and its color (0 blue-white to 4 red).
static STARS: std::sync::LazyLock<Vec<(V, f32, u8)>> = std::sync::LazyLock::new(|| {
    include_bytes!("../../../assets/stars/bright.bin")
        .chunks_exact(6)
        .map(|b| {
            let ra = f64::from(u16::from_le_bytes([b[0], b[1]])) / 65_536.0 * std::f64::consts::TAU;
            let dec = f64::from(i16::from_le_bytes([b[2], b[3]])) / 32_767.0 * std::f64::consts::FRAC_PI_2;
            ([dec.cos() * ra.cos(), dec.cos() * ra.sin(), dec.sin()], f32::from(b[4] as i8) / 20.0, b[5])
        })
        .collect()
});

/// A star's colors, by its color (`STARS`'s): blue-white, white, yellow-white, orange, red.
const STAR_COLORS: [[f32; 3]; 5] = [[178.0, 198.0, 255.0], [236.0, 240.0, 255.0], [255.0, 246.0, 228.0], [255.0, 218.0, 172.0], [255.0, 188.0, 150.0]];

fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn norm(a: V) -> V {
    let l = dot(a, a).sqrt();
    if l > 0.0 { a.map(|x| x / l) } else { a }
}

fn scale(a: V, k: f64) -> V {
    a.map(|x| x * k)
}

fn plus(a: V, b: V) -> V {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

/// Which way the Moon is from the Earth's middle at `unix`, in the frame of the day's equator and equinox (earth.rs's `sun_sky`'s),
/// and how far, in Earth radii. The Astronomical Almanac's low-precision formula (its section D): longitude and latitude on the
/// ecliptic, and its horizontal parallax for how far.
pub(crate) fn moon_sky(unix: f64) -> (V, f64) {
    let t = (unix - NOON_2000) / 86_400.0 / 36_525.0;
    let s = |a: f64, b: f64| (a + b * t).to_radians().sin();
    let c = |a: f64, b: f64| (a + b * t).to_radians().cos();
    let lon = 218.32 + 481_267.881 * t + 6.29 * s(135.0, 477_198.87) - 1.27 * s(259.3, -413_335.36) + 0.66 * s(235.7, 890_534.22) + 0.21 * s(269.9, 954_397.74)
        - 0.19 * s(357.5, 35_999.05)
        - 0.11 * s(186.5, 966_404.03);
    let lat = 5.13 * s(93.3, 483_202.02) + 0.28 * s(228.2, 960_400.89) - 0.28 * s(318.3, 6003.15) - 0.17 * s(217.6, -407_332.21);
    let parallax = 0.9508 + 0.0518 * c(135.0, 477_198.87) + 0.0095 * c(259.3, -413_335.36) + 0.0078 * c(235.7, 890_534.22) + 0.0028 * c(269.9, 954_397.74);
    let (lon, lat) = (lon.to_radians(), lat.to_radians());
    let tilt = (23.439 - 0.013 * t).to_radians();
    let (l, m, n) = (lat.cos() * lon.cos(), lat.cos() * lon.sin(), lat.sin());
    let way = [l, tilt.cos() * m - tilt.sin() * n, tilt.sin() * m + tilt.cos() * n];
    (way, 1.0 / parallax.to_radians().sin())
}

/// The sky over the park at a moment: which way Earth is (the park's directions) and how big (radians from its middle to its
/// limb), which way the Sun is, Earth as it's seen from there, and how the sky's own directions (the day's equator and equinox)
/// turn into the park's.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Sky {
    pub earth: V3,
    pub erad: f32,
    pub sun: V3,
    pub globe: Globe,
    /// How much of Earth that's turned to the Moon is lit, 0 (new) to 1 (full).
    pub full: f32,
    /// The sky's directions in the park's: row `i` is the park's direction `i`'s, each a dot product with a direction of the sky's.
    pub turn: [V; 3],
}

impl Sky {
    /// The sky over the park at `unix` (s since 1970), Earth the way `earth` (the park's directions) from it.
    pub(crate) fn at(unix: f64, earth: V3) -> Sky {
        let e = norm(earth.map(f64::from));
        let (moon, far) = moon_sky(unix);
        // From the Moon: Earth's way, the Moon's axis (the ecliptic's pole), and the place's straight up, as far round its equator
        // from under Earth as Earth's down from overhead in the park.
        let to_earth = scale(moon, -1.0);
        let tilt = (23.439f64).to_radians();
        let pole = [0.0, -tilt.sin(), tilt.cos()];
        let side = norm(cross(pole, to_earth));
        let down = e[1].clamp(-1.0, 1.0).acos();
        let up = plus(scale(to_earth, down.cos()), scale(side, down.sin()));
        // Three of the sky's directions and the same three of the park's: up, toward Earth along the ground, and square to both.
        let frame = |up: V, toward: V| {
            let along = norm(plus(toward, scale(up, -dot(up, toward))));
            [up, along, cross(up, along)]
        };
        let (a, b) = (frame(up, to_earth), frame([0.0, 1.0, 0.0], e));
        let turn: [V; 3] = std::array::from_fn(|i| std::array::from_fn(|j| (0..3).map(|k| b[k][i] * a[k][j]).sum()));
        let sun = sun_sky(unix);
        // The sky's directions in the Earth's own frame, turning with it: for Earth's face, and how it's turned in the park's sky.
        let (sin, cos) = greenwich(unix).sin_cos();
        let of_earth = |d: V| -> V { [cos * d[0] + sin * d[1], -sin * d[0] + cos * d[1], d[2]] };
        let f32s = |d: V| -> V3 { d.map(|x| x as f32) };
        let face = Face { under: f32s(of_earth(moon)), sun: f32s(of_earth(sun)) };
        // A direction of the park's in the Earth's frame: back to the sky's (the turn's columns), then turned with the Earth.
        let park_to_earth: [V3; 3] = std::array::from_fn(|i| {
            let column = |j: usize| -> V { std::array::from_fn(|k| turn[j][k]) };
            let rows = [of_earth(column(0)), of_earth(column(1)), of_earth(column(2))];
            [rows[0][i] as f32, rows[1][i] as f32, rows[2][i] as f32]
        });
        let erad = (EARTH_RADIUS / (far * EARTH_RADIUS)).asin() as f32;
        let earth = f32s(e);
        Sky {
            earth,
            erad,
            sun: std::array::from_fn(|i| dot(turn[i], sun) as f32),
            globe: Globe::framed(&face, earth, erad, park_to_earth),
            full: ((1.0 + dot(sun, moon)) / 2.0) as f32,
            turn,
        }
    }

    /// A direction of the sky's (the day's equator and equinox), in the park's.
    #[cfg(test)]
    fn in_park(&self, d: V) -> V3 {
        std::array::from_fn(|i| dot(self.turn[i], d) as f32)
    }

    /// The stars that are up over the park and not behind Earth, at `unix`: each its way in the park's directions, and its color
    /// as bright as it's seen (a star of magnitude 1 and brighter in its whole color, and fainter ones less, by a third of a
    /// power of how much less light they give, so that the faintest are still seen: a picture hasn't the eye's range), and how
    /// big a spot (in the picture's pixels, before it's halved: more for the brightest).
    pub(crate) fn stars(&self, unix: f64) -> Rc<Vec<Star>> {
        // They go round once in a month: worked out again every ten seconds, and kept for the pictures between.
        let key = ((unix / 10.0).floor() as i64, self.earth.map(f32::to_bits));
        STARS_NOW.with_borrow_mut(|now| {
            if now.as_ref().is_none_or(|(k, _)| *k != key) {
                *now = Some((key, Rc::new(self.stars_at(key.0 as f64 * 10.0))));
            }
            now.as_ref().map_or_else(Rc::default, |(_, s)| s.clone())
        })
    }

    fn stars_at(&self, unix: f64) -> Vec<Star> {
        let behind = f64::from(self.erad * 1.05).cos();
        let e = norm(self.earth.map(f64::from));
        // Precession turns them all alike: worked out for the frame's three ways once, rather than for each star.
        let turn: [V; 3] = std::array::from_fn(|i| {
            let way = of_date(std::array::from_fn(|k| if k == i { 1.0 } else { 0.0 }), unix);
            std::array::from_fn(|r| dot(self.turn[r], way))
        });
        STARS
            .iter()
            .filter_map(|(d, magnitude, color)| {
                let p: V = std::array::from_fn(|r| turn[0][r] * d[0] + turn[1][r] * d[1] + turn[2][r] * d[2]);
                if p[1] < -0.01 || dot(p, e) > behind {
                    return None;
                }
                let bright = 10f32.powf(-0.4 * 0.36 * (magnitude - 1.0)).min(1.0);
                let col = STAR_COLORS[usize::from(*color).min(4)].map(|c| (c * bright).round() as u8);
                Some((p.map(|x| x as f32), col, 1.4 + 0.5 * (1.5 - magnitude).max(0.0)))
            })
            .collect()
    }

    /// The park's light then: the Sun's while it's up, Earth's while it isn't, from one to the other as the Sun's disc crosses the
    /// horizon.
    pub(crate) fn light(&self) -> Light {
        let day = smooth(DUSK.0, DUSK.1, self.sun[1]);
        Light {
            ambient: AMBIENT_DAY * day + (AMBIENT_NIGHT.0 + (AMBIENT_NIGHT.1 - AMBIENT_NIGHT.0) * self.full) * (1.0 - day),
            sun: (self.sun, day),
            earth: (self.earth, EARTHSHINE * self.full * (1.0 - day)),
        }
    }
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let k = ((x - a) / (b - a)).clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

/// The Sun as Number One's card's DEBOOG keys have it, for trying the light: the sky's own clock, not the real one, from the
/// moment it was last set (real ms, and the sky's then), going `speed` times as fast as the real one, or stopped. None: the real
/// Sun.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Fake {
    set_at: i64,
    sky_at: i64,
    speed: f64,
    frozen: bool,
}

static FAKE: std::sync::Mutex<Option<Fake>> = std::sync::Mutex::new(None);

/// The fake Sun's speeds, the real one's times so many.
const SPEEDS: [f64; 7] = [1.0, 10.0, 100.0, 1_000.0, 10_000.0, 100_000.0, 1_000_000.0];
/// A lunar hour: a 24th of a lunar day (from noon to noon, 29.53 of ours), in which the Sun goes 15 degrees round the park's sky.
const LUNAR_HOUR: i64 = 106_314_000;

/// The sky's time at `real` (ms since 1970): the real time, or the fake Sun's clock's.
pub(crate) fn sky_ms(real: i64) -> i64 {
    clock(*FAKE.lock().unwrap_or_else(std::sync::PoisonError::into_inner), real)
}

fn clock(fake: Option<Fake>, real: i64) -> i64 {
    match fake {
        None => real,
        Some(f) => f.sky_at + if f.frozen { 0 } else { ((real - f.set_at) as f64 * f.speed) as i64 },
    }
}

/// One of the card's keys for the Sun, at `real` (ms since 1970): the fake Sun on (from where the real one is) or off; its clock a
/// lunar hour back or on; slower or faster (`SPEEDS`); stopped, or going again.
pub(crate) fn sun_key(key: pms_screen::SkyKey, real: i64) {
    let mut fake = FAKE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    *fake = keyed(*fake, key, real);
}

fn keyed(fake: Option<Fake>, key: pms_screen::SkyKey, real: i64) -> Option<Fake> {
    use pms_screen::SkyKey as K;
    // Where it is now, kept as the clock's new start: what changes goes on from there.
    let now = fake.map(|f| Fake { set_at: real, sky_at: clock(Some(f), real), ..f });
    match (key, now) {
        (K::FakeSun, Some(_)) => None,
        (K::FakeSun, None) => Some(Fake { set_at: real, sky_at: real, speed: 1.0, frozen: false }),
        (K::Earlier, Some(f)) => Some(Fake { sky_at: f.sky_at - LUNAR_HOUR, ..f }),
        (K::Later, Some(f)) => Some(Fake { sky_at: f.sky_at + LUNAR_HOUR, ..f }),
        (K::Slower | K::Faster, Some(f)) => {
            let at = SPEEDS.iter().position(|s| *s >= f.speed).unwrap_or(0);
            let to = if key == K::Faster { (at + 1).min(SPEEDS.len() - 1) } else { at.saturating_sub(1) };
            Some(Fake { speed: SPEEDS[to], ..f })
        }
        (K::Freeze, Some(f)) => Some(Fake { frozen: !f.frozen, ..f }),
        // The keys for it do nothing to the real Sun; global illumination isn't the Sun's.
        (_, now) => now,
    }
}

/// Whether the fake Sun's on.
pub(crate) fn faked() -> bool {
    FAKE.lock().is_ok_and(|f| f.is_some())
}

/// The fake Sun, for the card, if it's on: how high it is (degrees, under 0 under the horizon), how much faster its clock goes
/// than the real one, and whether it's stopped.
pub(crate) fn fake_said(real: i64, earth: V3) -> Option<(f32, f64, bool)> {
    let f = (*FAKE.lock().ok()?)?;
    let sky = Sky::at(sky_ms(real) as f64 / 1000.0, earth);
    Some((sky.sun[1].clamp(-1.0, 1.0).asin().to_degrees(), f.speed, f.frozen))
}

thread_local! {
    /// The stars as they were last worked out: for when, with Earth where, and them.
    #[allow(clippy::type_complexity)]
    static STARS_NOW: RefCell<Option<((i64, [u32; 3]), Rc<Vec<Star>>)>> = const { RefCell::new(None) };
    /// The light last worked out on this thread, and the step it's for.
    static LIT: Cell<Option<(i64, Light)>> = const { Cell::new(None) };
}

/// The park's light at `unix_ms`: where the Sun was at the start of the light's step then (`LIGHT_STEP`), so that it holds still
/// between steps, Earth the way `earth` from the park.
pub(crate) fn light_at(unix_ms: i64, earth: V3) -> Light {
    let step = unix_ms.div_euclid(LIGHT_STEP);
    if let Some((_, light)) = LIT.get().filter(|(was, _)| *was == step) {
        return light;
    }
    let light = Sky::at((step * LIGHT_STEP) as f64 / 1000.0, earth).light();
    LIT.set(Some((step, light)));
    light
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fake_suns_clock_goes_as_its_keys_say() {
        use pms_screen::SkyKey as K;
        let t = 1_800_000_000_000i64;
        // Off: the real time; its keys do nothing.
        assert_eq!((clock(None, t), keyed(None, K::Later, t)), (t, None));
        // On, from where the real one is; a lunar hour on, then back; ten times as fast; stopped; going again; off.
        let on = keyed(None, K::FakeSun, t);
        assert_eq!(clock(on, t + 1000), t + 1000);
        let later = keyed(on, K::Later, t + 1000);
        assert_eq!(clock(later, t + 2000), t + 2000 + LUNAR_HOUR);
        let back = keyed(later, K::Earlier, t + 2000);
        assert_eq!(clock(back, t + 2000), t + 2000);
        let fast = keyed(back, K::Faster, t + 2000);
        assert_eq!(clock(fast, t + 3000), t + 2000 + 10_000);
        let stopped = keyed(fast, K::Freeze, t + 3000);
        assert_eq!((clock(stopped, t + 3000), clock(stopped, t + 60_000)), (t + 12_000, t + 12_000));
        let going = keyed(stopped, K::Freeze, t + 60_000);
        assert_eq!(clock(going, t + 61_000), t + 12_000 + 10_000);
        assert_eq!(keyed(keyed(going, K::Slower, t), K::Slower, t).map(|f| f.speed), Some(1.0), "never slower than the real one");
        assert_eq!((0..20).fold(going, |f, _| keyed(f, K::Faster, t)).map(|f| f.speed), Some(SPEEDS[SPEEDS.len() - 1]));
        assert_eq!(keyed(going, K::FakeSun, t), None);
        // A lunar hour's the Sun 15 degrees on.
        assert!((LUNAR_HOUR as f64 * 24.0 / 86_400_000.0 - 29.53).abs() < 0.01);
    }

    const EARTH: V3 = [-0.075, 0.143, 1.0];

    /// The Moon where the almanac has it (its own worked example: 1992 April 12, 0h TT, longitude 133.17, latitude -3.23,
    /// 368,410 km (Meeus's, from the full theory, 133.163, -3.229, 368,409.7)); Earth as big from there as it is; the park's
    /// sky turned so that Earth is where the park has it and up is up; the Sun up for about half of a month, down the rest; and
    /// Earth full when the Sun's the other way from it, new when the Sun's by it.
    #[test]
    fn the_moon_and_its_sky() {
        let unix = 703_036_800.0 - 59.0;
        let (way, far) = moon_sky(unix);
        let tilt = 23.440_636f64.to_radians();
        let ecl = [way[0], tilt.cos() * way[1] + tilt.sin() * way[2], -tilt.sin() * way[1] + tilt.cos() * way[2]];
        let (lon, lat) = (ecl[1].atan2(ecl[0]).to_degrees().rem_euclid(360.0), ecl[2].asin().to_degrees());
        assert!((lon - 133.17).abs() < 0.3 && (lat + 3.23).abs() < 0.3, "{lon} {lat}");
        assert!((far * EARTH_RADIUS - 368_410.0).abs() < 1500.0, "{}", far * EARTH_RADIUS);
        let sky = Sky::at(1_796_441_890.0, EARTH);
        let e = norm(EARTH.map(f64::from));
        let back = sky.in_park(scale(moon_sky(1_796_441_890.0).0, -1.0));
        assert!(back.iter().zip(e).all(|(a, b)| (f64::from(*a) - b).abs() < 1e-4), "{back:?} {e:?}");
        assert!((1.75..2.05).contains(&(2.0 * sky.erad).to_degrees()), "{}", (2.0 * sky.erad).to_degrees());
        let up = (0..30 * 24).filter(|h| Sky::at(1_796_441_890.0 + f64::from(*h) * 3600.0, EARTH).sun[1] > 0.0).count();
        assert!((300..420).contains(&up), "{up} hours of 720 with the Sun up");
        for h in 0..30 * 24 {
            let s = Sky::at(1_796_441_890.0 + f64::from(h) * 3600.0, EARTH);
            let apart = s.sun.iter().zip(s.earth).map(|(a, b)| a * b).sum::<f32>() / s.earth.iter().map(|x| x * x).sum::<f32>().sqrt();
            if apart < -0.97 {
                assert!(s.full > 0.95, "{h}: the Sun opposite Earth and Earth {} full", s.full);
            } else if apart > 0.97 {
                assert!(s.full < 0.05, "{h}: the Sun by Earth and Earth {} full", s.full);
            }
        }
    }
}
