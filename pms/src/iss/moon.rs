//! Where PTV's main program is: a skate park on the Moon, near its south pole, on the side that faces us (`PLACE`), a few degrees
//! short of where people mean to land next; and the sky over it as it really is there this minute.
//!
//! - **The Moon** (`moon_sky`) is Meeus's for it, its main terms (good to a few thousandths of a degree): where it is among the stars,
//!   seen from the Earth's middle.
//! - **The place** (`Sky`): the Moon's own axes among the stars (`axes`: the IAU's), and the park's up and north on them. The Moon
//!   keeps a face to the Earth, but it wobbles (its libration), so Earth hangs over the park's north, from a degree to fifteen up and
//!   up to eight to either side, round about once a month, and never sets.
//! - **The Sun** from there is the Sun from the Earth (they're a 400th of its distance apart): it goes round the park's sky once
//!   a month, never ten degrees up, over Earth's side of it, nor ten under, over the other. Up, it rakes the park's walls and
//!   the city; down, Earth lights it, as much as it's full then: full about when the Sun's lowest, new about when it's highest.
//! - **Eclipses** are the real ones, by the minute. When it's the Moon's that we see from here, there it's the Sun's: Earth goes across it,
//!   for hours, and all its sunrises and sunsets at once are a red ring round it (earth.rs draws that), which is all the light there is.
//!   So near the pole that's a little sooner or later than for the Moon's middle, so Earth is where it's seen from the park.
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
/// The Moon's; and the Sun's size from there, radians from its middle to its edge.
const MOON_RADIUS: f64 = 1737.4;
pub(crate) const SUN_BIG: f32 = 0.004_65;
/// How far one of the light's steps is (ms): the park's lit by where the Sun was at the last of them, as it moves a 25th of a
/// degree in that, and its shading's kept from one picture to the next till the next step (gpu3d.rs's kept faces, a set's plate).
const LIGHT_STEP: i64 = 5 * 60 * 1000;
/// And how far while Earth goes over the Sun: in the other's time that's a tenth of all the light there is.
const ECLIPSE_STEP: i64 = 20 * 1000;
/// How much of the light's everywhere by day (the park's own, as it always was) and in the night under a full Earth and a new
/// one; how strong Earth's light is when it's full (the Sun's being 1); and the Sun's height (its middle's, radians) over which
/// day turns to night: from its top edge going under to a little after its bottom edge has come up.
const AMBIENT_DAY: f32 = 0.55;
const AMBIENT_NIGHT: (f32, f32) = (0.24, 0.36);
const EARTHSHINE: f32 = 0.42;
const DUSK: (f32, f32) = (-0.005, 0.02);
/// And how strong the light of the ring round Earth is, with the Sun behind it: far more than it is, for there to be any to see.
const RINGSHINE: f32 = 0.16;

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

/// The Moon's place, by Meeus's chapter 47 (the main terms of the full theory): each term's multiples of the Moon's elongation, the Sun's
/// anomaly, the Moon's, and how far it is from its node; and what it adds to its longitude (sines, millionths of a degree) and to how far
/// it is (cosines, metres).
#[allow(clippy::type_complexity)]
const ALONG: [(f64, f64, f64, f64, f64, f64); 32] = [
        (0.0, 0.0, 1.0, 0.0, 6_288_774.0, -20_905_355.0), (2.0, 0.0, -1.0, 0.0, 1_274_027.0, -3_699_111.0),
        (2.0, 0.0, 0.0, 0.0, 658_314.0, -2_955_968.0), (0.0, 0.0, 2.0, 0.0, 213_618.0, -569_925.0), (0.0, 1.0, 0.0, 0.0, -185_116.0, 48_888.0),
        (0.0, 0.0, 0.0, 2.0, -114_332.0, -3_149.0), (2.0, 0.0, -2.0, 0.0, 58_793.0, 246_158.0), (2.0, -1.0, -1.0, 0.0, 57_066.0, -152_138.0),
        (2.0, 0.0, 1.0, 0.0, 53_322.0, -170_733.0), (2.0, -1.0, 0.0, 0.0, 45_758.0, -204_586.0), (0.0, 1.0, -1.0, 0.0, -40_923.0, -129_620.0),
        (1.0, 0.0, 0.0, 0.0, -34_720.0, 108_743.0), (0.0, 1.0, 1.0, 0.0, -30_383.0, 104_755.0), (2.0, 0.0, 0.0, -2.0, 15_327.0, 10_321.0),
        (0.0, 0.0, 1.0, 2.0, -12_528.0, 0.0), (0.0, 0.0, 1.0, -2.0, 10_980.0, 79_661.0), (4.0, 0.0, -1.0, 0.0, 10_675.0, -34_782.0),
        (0.0, 0.0, 3.0, 0.0, 10_034.0, -23_210.0), (4.0, 0.0, -2.0, 0.0, 8_548.0, -21_636.0), (2.0, 1.0, -1.0, 0.0, -7_888.0, 24_208.0),
        (2.0, 1.0, 0.0, 0.0, -6_766.0, 30_824.0), (1.0, 0.0, -1.0, 0.0, -5_163.0, -8_379.0), (1.0, 1.0, 0.0, 0.0, 4_987.0, -16_675.0),
        (2.0, -1.0, 1.0, 0.0, 4_036.0, -12_831.0), (2.0, 0.0, 2.0, 0.0, 3_994.0, -10_445.0), (4.0, 0.0, 0.0, 0.0, 3_861.0, -11_650.0),
        (2.0, 0.0, -3.0, 0.0, 3_665.0, 14_403.0), (0.0, 1.0, -2.0, 0.0, -2_689.0, -7_003.0), (2.0, 0.0, -1.0, 2.0, -2_602.0, 0.0),
        (2.0, -1.0, -2.0, 0.0, 2_390.0, 10_056.0), (1.0, 0.0, 1.0, 0.0, -2_348.0, 6_322.0), (2.0, -2.0, 0.0, 0.0, 2_236.0, -9_884.0),
];
/// The same for its latitude (sines).
const ASIDE: [(f64, f64, f64, f64, f64); 22] = [
        (0.0, 0.0, 0.0, 1.0, 5_128_122.0), (0.0, 0.0, 1.0, 1.0, 280_602.0), (0.0, 0.0, 1.0, -1.0, 277_693.0), (2.0, 0.0, 0.0, -1.0, 173_237.0),
        (2.0, 0.0, -1.0, 1.0, 55_413.0), (2.0, 0.0, -1.0, -1.0, 46_271.0), (2.0, 0.0, 0.0, 1.0, 32_573.0), (0.0, 0.0, 2.0, 1.0, 17_198.0),
        (2.0, 0.0, 1.0, -1.0, 9_266.0), (0.0, 0.0, 2.0, -1.0, 8_822.0), (2.0, -1.0, 0.0, -1.0, 8_216.0), (2.0, 0.0, -2.0, -1.0, 4_324.0),
        (2.0, 0.0, 1.0, 1.0, 4_200.0), (2.0, 1.0, 0.0, -1.0, -3_359.0), (2.0, -1.0, -1.0, 1.0, 2_463.0), (2.0, -1.0, 0.0, 1.0, 2_211.0),
        (2.0, -1.0, -1.0, -1.0, 2_065.0), (0.0, 1.0, -1.0, -1.0, -1_870.0), (4.0, 0.0, -1.0, -1.0, 1_828.0), (0.0, 1.0, 0.0, 1.0, -1_794.0),
        (0.0, 0.0, 0.0, 3.0, -1_749.0), (0.0, 1.0, -1.0, 1.0, -1_565.0),
];

/// Which way the Moon is from the Earth's middle at `unix`, in the frame of the day's equator and equinox (earth.rs's `sun_sky`'s),
/// and how far, in Earth radii: good to a few thousandths of a degree, which is what an eclipse wants (`Sky::sunlit`).
pub(crate) fn moon_sky(unix: f64) -> (V, f64) {
    // By the clocks the theory's in, a little over a minute ahead of ours.
    let t = (unix + 69.0 - NOON_2000) / 86_400.0 / 36_525.0;
    let mean = 218.316_447_7 + 481_267.881_234_21 * t - 0.001_578_6 * t * t;
    let elongation = 297.850_192_1 + 445_267.111_403_4 * t - 0.001_881_9 * t * t;
    let suns = 357.529_109_2 + 35_999.050_290_9 * t - 0.000_153_6 * t * t;
    let moons = 134.963_396_4 + 477_198.867_505_5 * t + 0.008_741_4 * t * t;
    let node = 93.272_095_0 + 483_202.017_523_3 * t - 0.003_653_9 * t * t;
    // The Earth's way round the Sun's a little rounder every year, and what goes by the Sun's anomaly that much less.
    let rounder = 1.0 - 0.002_516 * t;
    let less = |m: f64| rounder.powi(m.abs() as i32);
    let s = |degrees: f64| degrees.to_radians().sin();
    let (mut lon, mut far) = (0.0, 385_000_560.0);
    for (d, m, mm, f, across, away) in ALONG {
        let at = (d * elongation + m * suns + mm * moons + f * node).to_radians();
        lon += across * less(m) * at.sin();
        far += away * less(m) * at.cos();
    }
    let mut lat: f64 = ASIDE.iter().map(|(d, m, mm, f, up)| up * less(*m) * s(d * elongation + m * suns + mm * moons + f * node)).sum();
    // Venus's pull, Jupiter's, and the Earth's not being round.
    let (venus, jupiter, flat) = (119.75 + 131.849 * t, 53.09 + 479_264.290 * t, 313.45 + 481_266.484 * t);
    lon += 3958.0 * s(venus) + 1962.0 * s(mean - node) + 318.0 * s(jupiter);
    lat += -2235.0 * s(mean) + 382.0 * s(flat) + 175.0 * s(venus - node) + 175.0 * s(venus + node) + 127.0 * s(mean - moons) - 115.0 * s(mean + moons);
    let (lon, lat) = ((mean + lon / 1e6).to_radians(), (lat / 1e6).to_radians());
    let tilt = (23.439 - 0.013 * t).to_radians();
    let (l, m, n) = (lat.cos() * lon.cos(), lat.cos() * lon.sin(), lat.sin());
    let way = [l, tilt.cos() * m - tilt.sin() * n, tilt.sin() * m + tilt.cos() * n];
    (way, far / 1000.0 / EARTH_RADIUS)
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
    /// How much of the Sun's disc Earth isn't in front of: all of it, 1, but for a few hours every year or so.
    pub sunlit: f32,
    /// The sky's directions in the park's: row `i` is the park's direction `i`'s, each a dot product with a direction of the sky's.
    pub turn: [V; 3],
}

/// Where the park is on the Moon: degrees north, and east of the middle of the face it turns to us. A little nearer the pole than
/// this, Earth would be under the horizon for part of each month.
const PLACE: (f64, f64) = (-82.0, 0.0);
/// The park's way north, along its ground: down it from his spot, past the shops.
const NORTH: V = [-0.075, 0.0, 1.0];

/// The Moon's own axes at `unix`, in the day's equator and equinox: to the middle of the face it turns to us (its prime meridian, on
/// its equator), a quarter of the way round it to its east, and its north pole. The IAU's series for them (its working group on
/// cartographic coordinates' report of 2009): the pole's place in the sky and how far round the Moon's turned, each with its terms
/// for how it nods.
fn axes(unix: f64) -> [V; 3] {
    let d = (unix - NOON_2000) / 86_400.0;
    let t = d / 36_525.0;
    // The angles E1 to E13 (the first here's none of them, so that each is at its own number).
    let e: [f64; 14] = [
        (0.0, 0.0),
        (125.045, -0.052_992_1),
        (250.089, -0.105_984_2),
        (260.008, 13.012_000_9),
        (176.625, 13.340_715_4),
        (357.529, 0.985_600_3),
        (311.589, 26.405_708_4),
        (134.963, 13.064_993_0),
        (276.617, 0.328_714_6),
        (34.226, 1.748_487_7),
        (15.134, -0.158_976_3),
        (119.743, 0.003_609_6),
        (239.961, 0.164_357_3),
        (25.053, 12.959_008_8),
    ]
    .map(|(a, b): (f64, f64)| (a + b * d).to_radians());
    let sum = |terms: &[(usize, f64)], f: fn(f64) -> f64| -> f64 { terms.iter().map(|(i, much)| much * f(e[*i])).sum() };
    let right_ascension = 269.9949 + 0.0031 * t + sum(&[(1, -3.8787), (2, -0.1204), (3, 0.0700), (4, -0.0172), (6, 0.0072), (10, -0.0052), (13, 0.0043)], f64::sin);
    let declination = 66.5392 + 0.0130 * t + sum(&[(1, 1.5419), (2, 0.0239), (3, -0.0278), (4, 0.0068), (6, -0.0029), (7, 0.0009), (10, 0.0008), (13, -0.0009)], f64::cos);
    let round = 38.3213 + 13.176_358_15 * d - 1.4e-12 * d * d
        + sum(&[(1, 3.5610), (2, 0.1208), (3, -0.0642), (4, 0.0158), (5, 0.0252), (6, -0.0066), (7, -0.0047), (8, -0.0046), (9, 0.0028), (10, 0.0052), (11, 0.0040), (12, 0.0019), (13, -0.0044)], f64::sin);
    let ((sa, ca), (sd, cd), (sw, cw)) = (right_ascension.to_radians().sin_cos(), declination.to_radians().sin_cos(), round.to_radians().sin_cos());
    let pole = [cd * ca, cd * sa, sd];
    // From where its equator comes up through ours, round it.
    let node = [-sa, ca, 0.0];
    let face = plus(scale(node, cw), scale(cross(pole, node), sw));
    [face, cross(pole, face), pole].map(|way| of_date(way, unix))
}

impl Sky {
    /// The sky over the park at `unix` (s since 1970).
    pub(crate) fn at(unix: f64) -> Sky {
        let (moon, far) = moon_sky(unix);
        // The place's straight up, and north along its ground; and the same two in the park, and what's square to them in each.
        let [face, east, pole] = axes(unix);
        let ((sin_lat, cos_lat), (sin_lon, cos_lon)) = (PLACE.0.to_radians().sin_cos(), PLACE.1.to_radians().sin_cos());
        let up = plus(plus(scale(face, cos_lat * cos_lon), scale(east, cos_lat * sin_lon)), scale(pole, sin_lat));
        // From there, and not from the Moon's middle.
        let to_earth = plus(scale(moon, -far), scale(up, -MOON_RADIUS / EARTH_RADIUS));
        let gap = dot(to_earth, to_earth).sqrt();
        let to_earth = norm(to_earth);
        let frame = |up: V, toward: V| {
            let along = norm(plus(toward, scale(up, -dot(up, toward))));
            [up, along, cross(up, along)]
        };
        let (a, b) = (frame(up, pole), frame([0.0, 1.0, 0.0], NORTH));
        let turn: [V; 3] = std::array::from_fn(|i| std::array::from_fn(|j| (0..3).map(|k| b[k][i] * a[k][j]).sum()));
        let e: V = std::array::from_fn(|i| dot(turn[i], to_earth));
        let sun = sun_sky(unix);
        // The sky's directions in the Earth's own frame, turning with it: for Earth's face, and how it's turned in the park's sky.
        let (sin, cos) = greenwich(unix).sin_cos();
        let of_earth = |d: V| -> V { [cos * d[0] + sin * d[1], -sin * d[0] + cos * d[1], d[2]] };
        let f32s = |d: V| -> V3 { d.map(|x| x as f32) };
        let face = Face { under: f32s(of_earth(scale(to_earth, -1.0))), sun: f32s(of_earth(sun)) };
        // A direction of the park's in the Earth's frame: back to the sky's (the turn's columns), then turned with the Earth.
        let park_to_earth: [V3; 3] = std::array::from_fn(|i| {
            let column = |j: usize| -> V { std::array::from_fn(|k| turn[j][k]) };
            let rows = [of_earth(column(0)), of_earth(column(1)), of_earth(column(2))];
            [rows[0][i] as f32, rows[1][i] as f32, rows[2][i] as f32]
        });
        let erad = (1.0 / gap).asin() as f32;
        let aside = cross(to_earth, sun);
        let apart = dot(aside, aside).sqrt().atan2(dot(to_earth, sun)) as f32;
        let earth = f32s(e);
        Sky {
            earth,
            erad,
            sun: std::array::from_fn(|i| dot(turn[i], sun) as f32),
            globe: Globe::framed(&face, earth, erad, park_to_earth),
            full: ((1.0 + dot(sun, moon)) / 2.0) as f32,
            sunlit: 1.0 - covered(erad, SUN_BIG, apart),
            turn,
        }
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
        let day = smooth(DUSK.0, DUSK.1, self.sun[1]) * self.sunlit;
        Light {
            ambient: AMBIENT_DAY * day + (AMBIENT_NIGHT.0 + (AMBIENT_NIGHT.1 - AMBIENT_NIGHT.0) * self.full) * (1.0 - day),
            sun: (self.sun, day),
            earth: (self.earth, (EARTHSHINE * self.full).max(RINGSHINE * (1.0 - self.sunlit)) * (1.0 - day)),
        }
    }
}

/// How much of a disc `small` round is behind one `big` round, their middles `apart`: 0 to 1.
fn covered(big: f32, small: f32, apart: f32) -> f32 {
    if apart >= big + small {
        return 0.0;
    }
    if apart <= big - small {
        return 1.0;
    }
    // The two pieces the discs' common chord cuts off them.
    let (r, s, d) = (f64::from(big), f64::from(small), f64::from(apart));
    let (a, b) = (((d * d + r * r - s * s) / (2.0 * d * r)).clamp(-1.0, 1.0).acos(), ((d * d + s * s - r * r) / (2.0 * d * s)).clamp(-1.0, 1.0).acos());
    let both = r * r * (a - a.sin() * a.cos()) + s * s * (b - b.sin() * b.cos());
    (both / (std::f64::consts::PI * s * s)).clamp(0.0, 1.0) as f32
}

/// How long the park's eclipse camera is on the sky for, and how often it goes back to it, in seconds: twice as often with the Sun all
/// gone.
const WATCHED: (i64, i64) = (16, 480);

/// How far the park is into a look at an eclipse at `real`, in seconds, if there's one on: and whether the Sun's all gone. The sky's by its
/// own clock (`sky_ms`), which the fake Sun's keys may have going at any speed; a look at it's as long as ever.
pub(crate) fn watching(real: i64) -> Option<(f32, bool)> {
    watched(sky_ms(real), real)
}

fn watched(sky: i64, real: i64) -> Option<(f32, bool)> {
    let every = WATCHED.1 * 1000;
    // Worked out only where there'd be a look at it, if there were one.
    let into = real.rem_euclid(every / 2);
    if into >= WATCHED.0 * 1000 {
        return None;
    }
    let sunlit = Sky::at((sky - into) as f64 / 1000.0).sunlit;
    let gone = sunlit <= 0.0;
    (sunlit < 0.97 && (gone || real.rem_euclid(every) < every / 2)).then_some((into as f32 / 1000.0, gone))
}

/// The eclipse that begins in the `within` seconds after `unix`, if one does over the park: when any of the Sun first goes, when all of it
/// has, if it does, when that's over, and when it's all back. To the minute.
pub(crate) fn eclipse_soon(unix: i64, within: i64) -> Option<[i64; 4]> {
    let sunlit = |at: i64| { let s = Sky::at(at as f64); if s.sun[1] > -SUN_BIG { s.sunlit } else { 1.0 } };
    let from = unix.div_euclid(60) * 60;
    if sunlit(from) < 1.0 {
        return None;
    }
    let begins = (0..=within / 60).map(|k| from + k * 60).find(|at| sunlit(*at) < 1.0)?;
    // None's as long as seven hours.
    let on = |at: &i64| sunlit(*at) > 0.0;
    let over = (0..7 * 60).map(|k| begins + k * 60).find(|at| sunlit(*at) >= 1.0)?;
    let gone: Vec<i64> = (begins..over).step_by(60).filter(|at| !on(at)).collect();
    Some([begins, gone.first().copied().unwrap_or(0), gone.last().map_or(0, |at| at + 60), over])
}

/// When the next eclipse over the park begins, if that's in the next three hours: looked for once in ten minutes.
pub(crate) fn eclipse_ahead(unix: i64) -> Option<i64> {
    type Looked = Option<(i64, Option<i64>)>;
    static LOOKED: std::sync::Mutex<Looked> = std::sync::Mutex::new(None);
    let step = unix.div_euclid(600);
    let mut looked = LOOKED.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let begins = match *looked {
        Some((was, begins)) if was == step => begins,
        _ => {
            let begins = eclipse_soon(step * 600, 3 * 3600).map(|e| e[0]);
            *looked = Some((step, begins));
            begins
        }
    };
    begins.filter(|at| *at > unix)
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
pub(crate) fn fake_said(real: i64) -> Option<(f32, f64, bool)> {
    let f = (*FAKE.lock().ok()?)?;
    let sky = Sky::at(sky_ms(real) as f64 / 1000.0);
    Some((sky.sun[1].clamp(-1.0, 1.0).asin().to_degrees(), f.speed, f.frozen))
}

thread_local! {
    /// The stars as they were last worked out: for when, with Earth where, and them.
    #[allow(clippy::type_complexity)]
    static STARS_NOW: RefCell<Option<((i64, [u32; 3]), Rc<Vec<Star>>)>> = const { RefCell::new(None) };
    /// The lights last worked out on this thread, by each of the two steps, how much of the Sun was to be seen, and the step it's for.
    static LIT: Cell<[Option<(i64, Light, f32)>; 2]> = const { Cell::new([None; 2]) };
}

/// The park's light at `unix_ms`: where the Sun was at the start of the light's step then (`LIGHT_STEP`), so that it holds still
/// between steps.
pub(crate) fn light_at(unix_ms: i64) -> Light {
    stepped(unix_ms, 0).0
}

/// The same for a picture: in an eclipse, while there's more or less of the Sun from one moment to the next, by steps too small to see.
pub(crate) fn light_now(unix_ms: i64) -> Light {
    let ((light, was), (now, is)) = (stepped(unix_ms, 0), stepped(unix_ms, 1));
    if is == was { light } else { now }
}

/// The light at the start of the step `unix_ms` is in, and how much of the Sun's to be seen: `LIGHT_STEP`'s, or `ECLIPSE_STEP`'s (`which`).
fn stepped(unix_ms: i64, which: usize) -> (Light, f32) {
    let each = [LIGHT_STEP, ECLIPSE_STEP][which];
    let step = unix_ms.div_euclid(each);
    let mut kept = LIT.get();
    if let Some((_, light, sunlit)) = kept[which].filter(|(was, ..)| *was == step) {
        return (light, sunlit);
    }
    let sky = Sky::at((step * each) as f64 / 1000.0);
    let light = sky.light();
    kept[which] = Some((step, light, sky.sunlit));
    LIT.set(kept);
    (light, sky.sunlit)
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

    /// The Moon where the almanac has it (its own worked example: 1992 April 12, 0h TT, longitude 133.17, latitude -3.23,
    /// 368,410 km (Meeus's, from the full theory, 133.163, -3.229, 368,409.7)), and turned as Meeus has it then (his example of the
    /// Moon's libration: Earth overhead 1.23 west and 4.20 north on it, and the Sun 67.89 east and 1.46 north); Earth as big from
    /// there as it is; and Earth full when the Sun's the other way from it, new when the Sun's by it.
    #[test]
    fn the_moon_and_its_sky() {
        let unix = 703_036_800.0 - 59.0;
        // (By its own clock, which is what the example goes by.)
        let (way, far) = moon_sky(unix - 10.0);
        let tilt = 23.440_636f64.to_radians();
        let ecl = [way[0], tilt.cos() * way[1] + tilt.sin() * way[2], -tilt.sin() * way[1] + tilt.cos() * way[2]];
        let (lon, lat) = (ecl[1].atan2(ecl[0]).to_degrees().rem_euclid(360.0), ecl[2].asin().to_degrees());
        assert!((lon - 133.163).abs() < 0.01 && (lat + 3.229).abs() < 0.01, "{lon} {lat}");
        assert!((far * EARTH_RADIUS - 368_409.7).abs() < 100.0, "{}", far * EARTH_RADIUS);
        let axes = axes(unix);
        let under = |d: V| (dot(d, axes[1]).atan2(dot(d, axes[0])).to_degrees(), dot(d, axes[2]).asin().to_degrees());
        let (earth, sun) = (under(scale(way, -1.0)), under(sun_sky(unix)));
        assert!((earth.0 + 1.23).abs() < 0.3 && (earth.1 - 4.20).abs() < 0.3, "Earth over {earth:?}");
        assert!((sun.0 - 67.89).abs() < 0.3 && (sun.1 - 1.46).abs() < 0.3, "the Sun over {sun:?}");
        let sky = Sky::at(1_796_441_890.0);
        assert!((1.75..2.05).contains(&(2.0 * sky.erad).to_degrees()), "{}", (2.0 * sky.erad).to_degrees());
        for h in 0..30 * 24 {
            let s = Sky::at(1_796_441_890.0 + f64::from(h) * 3600.0);
            let apart = s.sun.iter().zip(s.earth).map(|(a, b)| a * b).sum::<f32>();
            if apart < -0.97 {
                assert!(s.full > 0.95, "{h}: the Sun opposite Earth and Earth {} full", s.full);
            } else if apart > 0.97 {
                assert!(s.full < 0.05, "{h}: the Sun by Earth and Earth {} full", s.full);
            }
        }
    }

    /// The eclipse of the 31st of December 2028, greatest at 16:52 (NASA's), with the Moon's middle in the Earth's shadow from 16:16 to
    /// 17:27; and from the park, further into it than that, for longer. And the ones after it, and none between.
    #[test]
    fn eclipses_are_when_they_are() {
        const NEW_YEARS_EVE: i64 = 1_861_833_600;
        let at = |h: i64, m: i64| Sky::at((NEW_YEARS_EVE + h * 3600 + m * 60) as f64);
        assert_eq!((at(13, 0).sunlit, at(16, 52).sunlit, at(21, 0).sunlit), (1.0, 0.0, 1.0));
        assert!((0.05..0.95).contains(&at(15, 0).sunlit) && (0.05..0.95).contains(&at(18, 40).sunlit), "{} {}", at(15, 0).sunlit, at(18, 40).sunlit);
        let deepest = (0..24 * 60).min_by(|a, b| { let k = |m: &i64| { let s = at(0, *m); -s.sun.iter().zip(s.earth).map(|(a, b)| f64::from(*a) * f64::from(b)).sum::<f64>() }; k(a).total_cmp(&k(b)) }).unwrap();
        assert!((16 * 60 + 40..17 * 60).contains(&deepest), "{deepest}");
        let [begins, gone, back, over] = eclipse_soon(NEW_YEARS_EVE + 14 * 3600, 3600).expect("it's within the hour");
        assert!(begins < gone && gone < back && back < over, "{begins} {gone} {back} {over}");
        assert!((140 * 60..170 * 60).contains(&(back - gone)), "{} minutes of it", (back - gone) / 60);
        assert_eq!(eclipse_soon(NEW_YEARS_EVE + 16 * 3600, 3600), None, "it's on already");
        // Every day of the two years after it.
        let days: Vec<i64> = (2..735).filter(|d| (0..48).any(|k| at(d * 24, k * 30).sunlit < 0.5)).collect();
        assert_eq!(days, [177, 354, 355, 531], "the 26th of June and the 20th of December 2029 (past midnight, there), and the 15th of June 2030");
    }

    /// The light in a picture goes and comes back with no step to be seen in it; and a look at it is as long however fast the sky goes.
    #[test]
    fn an_eclipse_takes_the_light_little_by_little() {
        const NEW_YEARS_EVE: i64 = 1_861_833_600_000;
        let (mut was, mut least, mut most) = (light_now(NEW_YEARS_EVE + 14 * 3_600_000).sun.1, 1.0f32, 0.0f32);
        for ms in (NEW_YEARS_EVE + 14 * 3_600_000..NEW_YEARS_EVE + 20 * 3_600_000).step_by(5000) {
            let now = light_now(ms).sun.1;
            (least, most) = (least.min(now), most.max((now - was).abs()));
            was = now;
        }
        assert!(least == 0.0 && most < 0.012, "down to {least}, by {most} at the most");
        let real = 1_800_000_000_000i64.div_euclid(480_000) * 480_000;
        for speed in [0, 1, 100] {
            let looks = (0..480).filter(|s| watched(NEW_YEARS_EVE + 16 * 3_600_000 + s * 1000 * speed, real + s * 1000).is_some()).count();
            assert_eq!(looks, if speed == 100 { 16 } else { 32 }, "{speed} times as fast: twice in that time, while it's on");
        }
    }

    /// Over the park, through nineteen years (the Moon's nodes once round): Earth never sets, nor gets far from its north nor far up;
    /// the Sun's never high, up about half the time, and on Earth's side of the sky when it is.
    #[test]
    fn earth_never_sets_over_the_park_and_the_suns_never_high() {
        let (mut earth, mut aside, mut sun, mut up, mut n) = ((90.0f32, -90.0f32), 0.0f32, (90.0f32, -90.0f32), 0u32, 0u32);
        let north = (NORTH[0] as f32).atan2(NORTH[2] as f32);
        for k in 0..19 * 365 * 4 {
            let s = Sky::at(1_796_441_890.0 + f64::from(k) * 6.0 * 3600.0);
            let high = |v: V3| v[1].asin().to_degrees();
            let len = s.earth.iter().map(|x| x * x).sum::<f32>();
            assert!((len - 1.0).abs() < 1e-4, "Earth's way is {len} long");
            earth = (earth.0.min(high(s.earth)), earth.1.max(high(s.earth)));
            sun = (sun.0.min(high(s.sun)), sun.1.max(high(s.sun)));
            aside = aside.max((s.earth[0].atan2(s.earth[2]) - north).to_degrees().abs());
            n += 1;
            up += u32::from(s.sun[1] > 0.0);
            assert!(high(s.sun) < 2.0 || s.sun[0] * north.sin() + s.sun[2] * north.cos() > 0.0, "the Sun up {} away from Earth's side", high(s.sun));
        }
        assert!(earth.0 > 0.65 && earth.1 < 15.8, "Earth from {} to {} up", earth.0, earth.1);
        assert!(aside < 8.5, "Earth {aside} from north");
        assert!(sun.0 > -9.8 && sun.1 < 9.8, "the Sun from {} to {} up", sun.0, sun.1);
        assert!((0.45..0.55).contains(&(f64::from(up) / f64::from(n))), "the Sun up {up} of {n}");
    }
}
