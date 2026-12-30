//! Earth, wherever PTV shows it: the real one, turned so that the point under the station is the middle of the face we see, lit by
//! where the Sun is this minute, its cities lit on its night side and the Sun glinting off its seas.
//!
//! - **Where the station is** comes with the tank's readings (tlcp.rs's `POSITION` and `VELOCITY`: no other request, no other
//!   server): where it was and how it moved, in the frame of the stars of 2000, when it was last heard from. From there it's
//!   carried on to any moment by its own orbit, a step of ten seconds at a time, pulled by the Earth and the bulge at its equator
//!   (`carried`): against NASA's own published course, the ground under it is a 200th of a degree off after an hour (half a
//!   kilometre), a twentieth after half a day and a sixth after two days (a test has the figures); as a plain ellipse it would
//!   be a degree and a half off by half a day. Through a loss of signal it goes on from what was last heard. Before anything's been heard, or
//!   with nothing for two days (or Number One switched off), a made-up station goes round as the real one does (`made_up`: a round
//!   orbit tilted 51.64 degrees, 93 minutes a turn, its plane swinging west five degrees a day, where on it by the clock alone),
//!   so that Earth always turns as it would.
//! - **The ground under it** (`ground`) is that place turned from the stars' frame to the Earth's own: the equinox's drift
//!   since 2000, then the Earth's turning (Greenwich's sidereal time), then its flattening. **The Sun** (`sun`) is the
//!   Astronomical Almanac's short formula, good to a hundredth of a degree.
//! - **The map** is NASA's, made into four small cube maps by `cargo xtask earth` (xtask/src/earth.rs says how, and
//!   assets/earth/SOURCE.txt whose they are): the land's colors and the sea's (Blue Marble: Next Generation), how much of each
//!   texel is land (so the shore can be drawn sharp however big it's drawn, and the Sun's glint keeps to the water), and the
//!   lights at night (Black Marble). Block-compressed, and read as they lie: a block is taken apart when one of its texels is
//!   first wanted (`Looks` keeps the last few hundred, 35 KB a thread that draws), so nothing of them is ever unpacked into
//!   memory; the graphics card is handed the same bytes (`maps`), 4.5 MB of its memory while a sky with Earth in it is on.
//! - **One drawing** (`lit`, and gpu/earth.hlsl's twin of it, `earth_ground`, to the same arithmetic): the land or the sea by how much of the
//!   texel is land; the day's light fading over the terminator; the Sun's glint where the sea mirrors it to the eye; the air,
//!   thicker toward the limb; and the lights where it's dark. No clouds: a map of them would be weather that isn't there.
//!   Through a camera, as a sphere seen from as near as its size says (`Globe`): every sky PTV has is bumps.rs's
//!   `Paint::Sky`, the main program's, the bumps', the shows' and the ads'. A look for each pixel of the picture, both by the
//!   processor and by the graphics card, so the two agree to the last bit or so.
//! - **On a set, where it's small** (under 24 pixels across: the main program's sky, eleven pixels of it on a set at 100%),
//!   it's the same globe, the same face and the same Sun told in a set's few flat colors (`Drawing::small`): each pixel what
//!   most of it is, the map averaged over it, sea, ice, desert or green land, in three steps of light, a town's glow in its
//!   night. Drawn as the big ones are, eleven pixels of it are a dim smear of navy and olive in a halo. From 24 pixels across
//!   to 40 it's some of each, so that nothing jumps when a camera closes in.
//! - **North is up** wherever Earth is: toward the scene's up as seen at the middle of its face (toward the way the camera first
//!   looks, where Earth is straight down). In orbit, that has the ground go by under the station at its real pace and heading.
//!
//! - **Ringworld** hangs over Illinois wherever Earth is drawn (`ring_seen`, and gpu/earth.hlsl's twin): a ring as big as Halo's
//!   lore has them, its axis the line up through Illinois, turning with the Earth, in front of the globe or behind it as it is,
//!   lit by the same Sun and dark in its shadow.
//!
//! When it is, is the clock's; a test or a preview pins it (`at`).

use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{LazyLock, Mutex, PoisonError, RwLock};

use super::Orbit;
use pms_draw::solid::{Rgb, V3};

// solid.rs's own sums, here so that they're worked out in line: a look at Earth is a few dozen of them, and the everyday build
// calls another unit's one at a time.
#[inline(always)]
fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[inline(always)]
fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

#[inline(always)]
fn norm(a: V3) -> V3 {
    let l = dot(a, a).sqrt();
    let k = if l > 0.0 { 1.0 / l } else { 1.0 };
    [a[0] * k, a[1] * k, a[2] * k]
}

/// The whole number at or under `x` (which is never far from nothing here): without the call the everyday build makes of
/// `floor`.
#[inline(always)]
fn floor(x: f32) -> i32 {
    let i = x as i32;
    i - i32::from(x < i as f32)
}

// --- Where the station is -----------------------------------------------------------------------------------------------------

type V = [f64; 3];

/// The Earth's pull (its mass times the constant of gravity, km^3/s^2), the bulge at its equator as its pull shows it (J2), how
/// far out its equator is (km), and how flat it is (the square of its ellipsoid's eccentricity, WGS 84).
const MU: f64 = 398_600.441_8;
const BULGE: f64 = 1.082_63e-3;
const EQUATOR: f64 = 6378.137;
const FLAT: f64 = 0.006_694_379_990_14;
/// How fast it turns, in radians a second.
const TURNING: f64 = 7.292_115_9e-5;
/// The first of January 2000 at noon, in seconds since 1970: where the tables count from.
pub(super) const NOON_2000: f64 = 946_728_000.0;
/// How long a step of the orbit is, in seconds; and how long what was last heard is carried on before the made-up station takes
/// over: by then a reboost or the air's drag may have it anywhere.
const STEP: f64 = 10.0;
const GOOD_FOR: f64 = 2.0 * 86_400.0;

fn dot3(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// `a * x + b * y`.
fn plus(a: V, x: f64, b: V, y: f64) -> V {
    [a[0] * x + b[0] * y, a[1] * x + b[1] * y, a[2] * x + b[2] * y]
}

/// How the station's pulled at `r` (km from the Earth's middle, z along its axis), in km/s^2: by the Earth as a point, and by
/// its bulge.
pub(super) fn pull(r: V) -> V {
    let far2 = dot3(r, r);
    let more = 1.5 * BULGE * EQUATOR * EQUATOR / far2;
    let north = 5.0 * r[2] * r[2] / far2;
    let k = -MU / (far2 * far2.sqrt());
    [k * r[0] * (1.0 + more * (1.0 - north)), k * r[1] * (1.0 + more * (1.0 - north)), k * r[2] * (1.0 + more * (3.0 - north))]
}

/// The station `h` seconds on from being at `r` moving at `v`: one step (Runge and Kutta's fourth-order one).
fn step(r: V, v: V, h: f64) -> (V, V) {
    let sixths = |a: V, b: V, c: V, d: V| plus(plus(a, 1.0 / 6.0, b, 1.0 / 3.0), 1.0, plus(c, 1.0 / 3.0, d, 1.0 / 6.0), 1.0);
    let (v1, a1) = (v, pull(r));
    let (v2, a2) = (plus(v, 1.0, a1, h / 2.0), pull(plus(r, 1.0, v1, h / 2.0)));
    let (v3, a3) = (plus(v, 1.0, a2, h / 2.0), pull(plus(r, 1.0, v2, h / 2.0)));
    let (v4, a4) = (plus(v, 1.0, a3, h), pull(plus(r, 1.0, v3, h)));
    (plus(r, 1.0, sixths(v1, v2, v3, v4), h), plus(v, 1.0, sixths(a1, a2, a3, a4), h))
}

/// What was last heard of the station, and where it had got to a whole number of steps on from then, for the last few that were
/// asked for: the next is a step or two from one of them, not all the way from the start.
struct Carried {
    fix: Orbit,
    steps: Vec<(i64, V, V)>,
}

static CARRIED: Mutex<Option<Carried>> = Mutex::new(None);

/// Where the station is `k` steps on from `fix` (back, if it's less than none). Always by whole steps from the fix itself, the
/// same way round, so that it's the same to the bit whatever was asked for before.
fn stepped(fix: &Orbit, k: i64) -> (V, V) {
    let mut held = CARRIED.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if held.as_ref().is_none_or(|c| c.fix != *fix) {
        *held = Some(Carried { fix: *fix, steps: Vec::new() });
    }
    let Some(carried) = held.as_mut() else { return (fix.r, fix.v) };
    let on_the_way = |j: i64| if k >= 0 { (0..=k).contains(&j) } else { (k..=0).contains(&j) };
    let (mut j, mut r, mut v) = carried.steps.iter().filter(|(j, ..)| on_the_way(*j)).max_by_key(|(j, ..)| j.abs()).copied().unwrap_or((0, fix.r, fix.v));
    while j != k {
        (r, v) = step(r, v, if k > j { STEP } else { -STEP });
        j += if k > j { 1 } else { -1 };
    }
    if carried.steps.iter().all(|(at, ..)| *at != k) {
        if carried.steps.len() >= 4 {
            carried.steps.remove(0);
        }
        carried.steps.push((k, r, v));
    }
    (r, v)
}

/// Where the station is at `unix` (seconds since 1970) and how it's moving, carried on from `fix`: km and km/s, in the frame the
/// fix is in.
fn carried(fix: &Orbit, unix: f64) -> (V, V) {
    let since = unix - fix.at as f64;
    let k = (since / STEP).floor();
    let (r, v) = stepped(fix, k as i64);
    step(r, v, since - k * STEP)
}

/// The station's course from `from` till `until` (seconds since 1970), a step at a time: when, and where it is then (km, in the
/// Earth's own frame, `of_earth`'s). Worked out beside what's kept for the drawing (`CARRIED`), which hours of it would throw out.
pub(super) fn walk(fix: &Orbit, from: i64, until: i64, mut each: impl FnMut(i64, V)) {
    let (mut at, mut r, mut v) = (fix.at, fix.r, fix.v);
    while at > from {
        (r, v) = step(r, v, -STEP);
        at -= STEP as i64;
    }
    while at <= until {
        if at >= from {
            each(at, of_earth(r, at as f64));
        }
        (r, v) = step(r, v, STEP);
        at += STEP as i64;
    }
}

/// Somewhere on the ground, for looking up from: where it is (km from the Earth's middle, in the Earth's own frame), and which ways
/// up, east and north are there.
pub(super) struct Spot {
    at: V,
    up: V,
    east: V,
    north: V,
}

impl Spot {
    pub(super) fn new(lat: f64, lon: f64) -> Spot {
        let ((sin_lat, cos_lat), (sin_lon, cos_lon)) = (lat.to_radians().sin_cos(), lon.to_radians().sin_cos());
        let curve = EQUATOR / (1.0 - FLAT * sin_lat * sin_lat).sqrt();
        Spot {
            at: [curve * cos_lat * cos_lon, curve * cos_lat * sin_lon, curve * (1.0 - FLAT) * sin_lat],
            up: [cos_lat * cos_lon, cos_lat * sin_lon, sin_lat],
            east: [-sin_lon, cos_lon, 0.0],
            north: [-sin_lat * cos_lon, -sin_lat * sin_lon, cos_lat],
        }
    }

    /// How high something at `r` is in the sky from there, and which way it is, round from north through east: degrees.
    pub(super) fn look(&self, r: V) -> (f64, f64) {
        let d = plus(r, 1.0, self.at, -1.0);
        let up = dot3(d, self.up) / dot3(d, d).sqrt();
        (up.clamp(-1.0, 1.0).asin().to_degrees(), dot3(d, self.east).atan2(dot3(d, self.north)).to_degrees().rem_euclid(360.0))
    }

    /// How high the Sun is in its sky at `unix`: degrees.
    pub(super) fn sun(&self, unix: f64) -> f64 {
        dot3(sun(unix), self.up).clamp(-1.0, 1.0).asin().to_degrees()
    }
}

/// Whether what's at `r` (the Earth's own frame) is in sunlight at `unix`: not in the Earth's shadow, as deep as a cylinder of it is
/// (the ten kilometres it narrows by, that far behind the Earth, are a second or two of the station's way).
pub(super) fn sunlit(r: V, unix: f64) -> bool {
    let s = sun(unix);
    let along = dot3(r, s);
    along > 0.0 || dot3(r, r) - along * along > EQUATOR * EQUATOR
}

/// A station that was never heard from, at `unix`: on a round orbit like the real one's (6795 km from the Earth's middle, tilted
/// 51.64 degrees, its plane swinging round as the Earth's bulge swings the real one's), where on it by the clock alone.
fn made_up(unix: f64) -> (V, V) {
    const FAR: f64 = 6795.0;
    let tilt = 51.64f64.to_radians();
    let rate = (MU / (FAR * FAR * FAR)).sqrt();
    let swing = -1.5 * rate * BULGE * (EQUATOR / FAR).powi(2) * tilt.cos();
    let since = unix - NOON_2000;
    let ((sin_u, cos_u), (sin_node, cos_node)) = ((0.6 + rate * since).sin_cos(), (2.1 + swing * since).sin_cos());
    // Where it crosses the equator going north, and a quarter turn on from there.
    let (node, quarter) = ([cos_node, sin_node, 0.0], [-tilt.cos() * sin_node, tilt.cos() * cos_node, tilt.sin()]);
    (plus(node, FAR * cos_u, quarter, FAR * sin_u), plus(node, -FAR * rate * sin_u, quarter, FAR * rate * cos_u))
}

/// What was last heard of the station, if anything was: in a test, only what the test says (`TEST_FIX`), as the tests run
/// together and one's reading mustn't turn another's Earth.
fn fix() -> Option<Orbit> {
    #[cfg(test)]
    return TEST_FIX.get();
    #[cfg(not(test))]
    super::FEED.lock().ok()?.now.reading.as_ref()?.orbit
}

/// The last that was heard of where the station is, if it's still good at `unix`: for its passes, which a made-up one has none of.
pub(super) fn heard(unix: f64) -> Option<Orbit> {
    fix().filter(|f| (unix - f.at as f64).abs() < GOOD_FOR)
}

#[cfg(test)]
thread_local! {
    static TEST_FIX: Cell<Option<Orbit>> = const { Cell::new(None) };
}

/// Where the station is at `unix`, and how it's moving: carried on from what was last heard, or the made-up one.
fn station(unix: f64) -> (V, V) {
    match fix() {
        Some(fix) if (-600.0..=GOOD_FOR).contains(&(unix - fix.at as f64)) => carried(&fix, unix),
        _ => made_up(unix),
    }
}

/// How far Greenwich's meridian has turned from the March equinox at `unix`, in radians: its mean sidereal time (the IAU's
/// formula of 1982), taking UTC for the Earth's own time, which it's within a second of.
pub(super) fn greenwich(unix: f64) -> f64 {
    let days = (unix - NOON_2000) / 86_400.0;
    let t = days / 36_525.0;
    (280.460_618_37 + 360.985_647_366_29 * days + 0.000_387_933 * t * t - t * t * t / 38_710_000.0).rem_euclid(360.0).to_radians()
}

/// A direction in the frame of 2000's equator and equinox, in the day's own: the equinox has drifted since (precession, the
/// IAU's angles of 1976), a third of a degree by 2026. The Earth's nodding (a hundredth of that) is left out.
pub(super) fn of_date(v: V, unix: f64) -> V {
    let t = (unix - NOON_2000) / 86_400.0 / 36_525.0;
    let arc = |seconds: f64| (seconds / 3600.0).to_radians();
    let zeta = arc(2306.2181 * t + 0.301_88 * t * t + 0.017_998 * t * t * t);
    let z = arc(2306.2181 * t + 1.094_68 * t * t + 0.018_203 * t * t * t);
    let theta = arc(2004.3109 * t - 0.426_65 * t * t - 0.041_833 * t * t * t);
    let ((sz, cz), (st, ct), (sa, ca)) = (z.sin_cos(), theta.sin_cos(), zeta.sin_cos());
    [
        (cz * ct * ca - sz * sa) * v[0] + (-cz * ct * sa - sz * ca) * v[1] - cz * st * v[2],
        (sz * ct * ca + cz * sa) * v[0] + (-sz * ct * sa + cz * ca) * v[1] - sz * st * v[2],
        st * ca * v[0] - st * sa * v[1] + ct * v[2],
    ]
}

/// A direction in the frame the station's place comes in, in the Earth's own at `unix`: x from its middle to where the equator
/// meets Greenwich's meridian, y to where it meets 90 east, z to the north pole.
fn of_earth(v: V, unix: f64) -> V {
    let v = of_date(v, unix);
    let (sin, cos) = greenwich(unix).sin_cos();
    [cos * v[0] + sin * v[1], -sin * v[0] + cos * v[1], v[2]]
}

/// The ground under the station: its latitude and longitude there (degrees, north and east), how high over it the station is
/// (km), and which way it's going over it (degrees round from north through east).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Ground {
    pub lat: f64,
    pub lon: f64,
    pub height: f64,
    pub heading: f64,
}

/// The ground under a station at `r` (km) moving at `v` (km/s), in the frame the telemetry has them, at `unix`. The latitude is
/// a map's (the angle of straight up there, not of the line to the Earth's middle: the Earth's flattened, and the two are up
/// to a fifth of a degree apart).
fn ground(r: V, v: V, unix: f64) -> Ground {
    let (r, v) = (of_earth(r, unix), of_earth(v, unix));
    // Over ground that turns with the Earth.
    let v = [v[0] + TURNING * r[1], v[1] - TURNING * r[0], v[2]];
    let across = r[0].hypot(r[1]);
    let lon = r[1].atan2(r[0]);
    let mut lat = r[2].atan2(across * (1.0 - FLAT));
    let mut height = 0.0;
    for _ in 0..6 {
        let curve = EQUATOR / (1.0 - FLAT * lat.sin().powi(2)).sqrt();
        height = across / lat.cos().max(1e-9) - curve;
        lat = r[2].atan2(across * (1.0 - FLAT * curve / (curve + height)));
    }
    let ((sin_lat, cos_lat), (sin_lon, cos_lon)) = (lat.sin_cos(), lon.sin_cos());
    let (east, north) = (dot3(v, [-sin_lon, cos_lon, 0.0]), dot3(v, [-sin_lat * cos_lon, -sin_lat * sin_lon, cos_lat]));
    Ground { lat: lat.to_degrees(), lon: lon.to_degrees(), height, heading: east.atan2(north).to_degrees().rem_euclid(360.0) }
}

/// Which way the Sun is from the Earth's middle at `unix`, in the Earth's own frame (`of_earth`'s): the point of the ground
/// it's straight over. The Astronomical Almanac's short formula: a hundredth of a degree, from 1950 to 2050.
fn sun(unix: f64) -> V {
    let s = sun_sky(unix);
    let (sin, cos) = greenwich(unix).sin_cos();
    [cos * s[0] + sin * s[1], -sin * s[0] + cos * s[1], s[2]]
}

/// Which way the Sun is from the Earth's middle at `unix`, among the stars: in the frame of the day's equator and equinox (x to the
/// equinox, z to the north pole), not turned with the Earth (`sun`'s formula, before that).
pub(super) fn sun_sky(unix: f64) -> V {
    let days = (unix - NOON_2000) / 86_400.0;
    let mean = (280.460 + 0.985_647_4 * days).to_radians();
    let from_nearest = (357.528 + 0.985_600_3 * days).to_radians();
    let along = mean + (1.915 * from_nearest.sin() + 0.020 * (2.0 * from_nearest).sin()).to_radians();
    let tilt = (23.439 - 0.000_000_4 * days).to_radians();
    let (ascension, declination) = ((tilt.cos() * along.sin()).atan2(along.cos()), (tilt.sin() * along.sin()).asin());
    [declination.cos() * ascension.cos(), declination.cos() * ascension.sin(), declination.sin()]
}

/// A place on the ground as a direction from the Earth's middle, on the round Earth the map is laid on.
fn place(lat: f64, lon: f64) -> V3 {
    let (lat, lon) = (lat.to_radians(), lon.to_radians());
    [(lat.cos() * lon.cos()) as f32, (lat.cos() * lon.sin()) as f32, lat.sin() as f32]
}

// --- When, and the face it shows then -------------------------------------------------------------------------------------------

/// What Earth's drawn from at a moment: the point of it under the station, and where the Sun is, each a direction from its
/// middle in its own frame (`of_earth`'s).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Face {
    pub under: V3,
    pub sun: V3,
}

thread_local! {
    /// The moment Earth's drawn for on this thread, in ms since 1970, if it's pinned (`at`).
    static AT: Cell<Option<i64>> = const { Cell::new(None) };
    /// The blocks of the map lately taken apart on this thread.
    static LOOKS: RefCell<Option<Box<Looks>>> = const { RefCell::new(None) };
}

/// A test's Earth, unless it says when: 16 December 2026 at 14:28:10 UTC, when the made-up station is over the Sahara (21.7
/// north, 12.4 east) in its afternoon, the Sun low in the south-west: land, sea and a long day's light in every picture.
#[cfg(test)]
const TEST_AT: i64 = 1_797_431_290_000;

/// `draw`, its Earth as of `unix_ms` (ms since 1970): for a test, a preview, or two pictures that have to be of one moment.
#[cfg(test)]
pub(crate) fn at<T>(unix_ms: i64, draw: impl FnOnce() -> T) -> T {
    let was = AT.replace(Some(unix_ms));
    let out = draw();
    AT.set(was);
    out
}

/// When Earth's drawn for, in ms since 1970: the clock's, unless it's pinned. In a test, the moment the test's clock is pinned
/// to (mod.rs's `TEST_UNIX`), or `TEST_AT`: never the clock, so that a picture is the same picture every run.
pub(crate) fn when() -> i64 {
    if let Some(at) = AT.get() {
        return at;
    }
    #[cfg(test)]
    return super::TEST_UNIX.with(Cell::get).map_or(TEST_AT, |unix| unix * 1000);
    #[cfg(not(test))]
    return pms_screen::now_ms() as i64;
}

/// The face Earth shows at `unix_ms`.
pub(crate) fn face_at(unix_ms: i64) -> Face {
    let unix = unix_ms as f64 / 1000.0;
    let (r, v) = station(unix);
    let under = ground(r, v, unix);
    Face { under: place(under.lat, under.lon), sun: sun(unix).map(|x| x as f32) }
}

/// The face Earth shows now (`when`).
pub(crate) fn face() -> Face {
    face_at(when())
}

// --- The map ------------------------------------------------------------------------------------------------------------------

/// One of the maps (assets/earth, made by `cargo xtask earth`): a cube map in a DDS file, `size` texels across each of its six
/// faces, each face's `levels` sizes after one another from the biggest, in blocks of four texels by four, eight bytes each:
/// colors (BC1), or single numbers (BC4).
struct Map {
    blocks: &'static [u8],
    size: u32,
    levels: u32,
    numbers: bool,
    /// Where each size's blocks start in a face's bytes, and how many bytes a face is.
    starts: Vec<u32>,
    face: u32,
    /// The power of two half its size is: a texel at the middle of a face spans two over its size of the sky.
    half_log: f32,
}

static LAND: LazyLock<Map> = LazyLock::new(|| Map::of(include_bytes!("../../../assets/earth/land.dds")));
static SEA: LazyLock<Map> = LazyLock::new(|| Map::of(include_bytes!("../../../assets/earth/sea.dds")));
static SHORE: LazyLock<Map> = LazyLock::new(|| Map::of(include_bytes!("../../../assets/earth/shore.dds")));
static LIGHTS: LazyLock<Map> = LazyLock::new(|| Map::of(include_bytes!("../../../assets/earth/lights.dds")));
/// Not Earth's: the room Jetsung Wang's jacket reflects (pms-livinginabox), traced on this PC once Lena's here (novideo.rs keeps it and
/// hands it over, `set_room`); till then, the checks a game shows where a texture's missing. It's here because these are the
/// maps there's a drawing for. Each one it's given is kept for good (a map's bytes are `'static`): it's given one a session, or a
/// few at most.
static ROOM: RwLock<Option<&'static Map>> = RwLock::new(None);
static CHECKERED: LazyLock<Map> = LazyLock::new(|| Map::of(Box::leak(pms_livinginabox::checkers().into_boxed_slice())));
/// How many times the room's been given: what's kept of the one before (each thread's blocks, the graphics card's copy) goes when
/// this moves on.
static ROOM_GENERATION: AtomicU64 = AtomicU64::new(0);

thread_local! {
    /// The blocks of the room's map lately taken apart, on this thread, and which of its generations they're of.
    static ROOM_KEPT: RefCell<(u64, Kept<[f32; 3], 16>)> = RefCell::new((u64::MAX, Kept::new()));
}

/// The room's map now: the traced one, or the checks.
fn room_map() -> &'static Map {
    ROOM.read().unwrap_or_else(PoisonError::into_inner).unwrap_or(&CHECKERED)
}

/// The room as traced (pms-livinginabox's file, as pms-novideo's tracer hands it back), or the checks again (None): whether it was
/// taken. One that isn't what pms-livinginabox writes isn't.
pub(crate) fn set_room(file: Option<Vec<u8>>) -> bool {
    let map = match file {
        None => None,
        Some(file) => {
            if !pms_livinginabox::musical::jacket::is_whole(&file) {
                return false;
            }
            let map = Map::of(Box::leak(file.into_boxed_slice()));
            if map.size as usize != pms_livinginabox::SIZE_ACROSS || map.numbers {
                return false;
            }
            Some(&*Box::leak(Box::new(map)))
        }
    };
    *ROOM.write().unwrap_or_else(PoisonError::into_inner) = map;
    ROOM_GENERATION.fetch_add(1, Ordering::SeqCst);
    true
}

/// Which of the room's generations it is: a graphics card's copy of an earlier one is the old room.
pub(crate) fn room_generation() -> u64 {
    ROOM_GENERATION.load(Ordering::SeqCst)
}

/// The room Jetsung's jacket reflects, seen along `d`, at its `level`th size (0, the biggest; clamped to its smallest), between
/// the four texels round it, as a graphics card's `SampleLevel` takes it: its colors as kept, 0 to 255.
pub(crate) fn room(d: V3, level: u32) -> [f32; 3] {
    // Its generation first: a map read after it is as new as it.
    let generation = room_generation();
    let map = room_map();
    if map.levels == 0 {
        return [0.0; 3];
    }
    ROOM_KEPT.with_borrow_mut(|(of, kept)| {
        if *of != generation {
            (*of, *kept) = (generation, Kept::new());
        }
        map.at_level(kept, face_of(d), level.min(map.levels - 1))
    })
}

thread_local! {
    /// The arena's map (`crate::novideo::arena`), by its file's address, and the blocks of it lately taken apart, on this thread.
    #[allow(clippy::type_complexity)]
    static ARENA_KEPT: RefCell<Option<(usize, Map, Kept<[f32; 3], 16>)>> = const { RefCell::new(None) };
}

/// The arena Jetsung's jacket reflects once the box's walls have fallen (NOVIDEO's trace of P&D's musical, a map in the room's
/// form), seen along `d` at its `level`th size, as `room` sees the room: None while it isn't traced.
pub(crate) fn arena(d: V3, level: u32) -> Option<[f32; 3]> {
    let file = crate::novideo::arena()?;
    let at = file.as_ptr() as usize;
    ARENA_KEPT.with_borrow_mut(|kept| {
        if kept.as_ref().is_none_or(|k| k.0 != at) {
            *kept = Some((at, Map::of(file), Kept::new()));
        }
        let (_, map, blocks) = kept.as_mut()?;
        (map.levels > 0 && !map.numbers).then(|| map.at_level(blocks, face_of(d), level.min(map.levels - 1)))
    })
}

/// The room's map as the graphics card takes it, at register t5 (money/studio/gpu.hlsl's `Room`).
pub(crate) fn room_maps() -> Vec<pms_draw::gpu3d::Map> {
    [room_map()].into_iter().filter(|m| m.size > 0).map(on_card).collect()
}

/// DXGI's numbers for the two formats.
const BC1: u32 = 71;
const BC4: u32 = 80;
/// How long a DDS file's headers are, with the newer one.
const HEADERS: usize = 148;

impl Map {
    /// A file's map. One that isn't what `cargo xtask earth` writes (a test holds each to that) is a map of nothing, not a crash.
    fn of(file: &'static [u8]) -> Map {
        let word = |at: usize| file.get(at..at + 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
        let (size, levels, format) = (word(16), word(28), word(128));
        let mut starts = Vec::new();
        let mut face = 0u32;
        for level in 0..levels.min(16) {
            starts.push(face);
            let across = (size >> level).max(1).div_ceil(4);
            face = face.saturating_add(across * across * 8);
        }
        let sound = word(0) == 0x2053_4444 && word(84) == u32::from_le_bytes(*b"DX10") && word(12) == size && (format == BC1 || format == BC4) && size >= 4 && (1..=16).contains(&levels) && file.len() == HEADERS + 6 * face as usize;
        if !sound {
            return Map { blocks: &[], size: 0, levels: 0, numbers: false, starts: Vec::new(), face: 0, half_log: 0.0 };
        }
        Map { blocks: &file[HEADERS..], size, levels, numbers: format == BC4, starts, face, half_log: (size as f32 * 0.5).log2() }
    }

    /// Where the block with texel (`x`, `y`) of a face's `level` starts in `blocks`, and which of its sixteen the texel is.
    #[inline]
    fn block(&self, face: u32, level: u32, x: u32, y: u32) -> (usize, usize) {
        let across = (self.size >> level).max(1).div_ceil(4);
        ((face * self.face + self.starts[level as usize] + ((y / 4) * across + x / 4) * 8) as usize, ((y % 4) * 4 + x % 4) as usize)
    }
}

/// The maps as the graphics card takes them (gpu3d.rs's `Map`), in the order gpu/earth.hlsl has its registers: the land, the sea,
/// the shore, the lights.
pub(crate) fn maps() -> Vec<pms_draw::gpu3d::Map> {
    [&*LAND, &*SEA, &*SHORE, &*LIGHTS].into_iter().filter(|m| m.size > 0).map(on_card).collect()
}

/// A map as the graphics card takes it.
fn on_card(m: &Map) -> pms_draw::gpu3d::Map {
    use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_BC1_UNORM, DXGI_FORMAT_BC4_UNORM};
    pms_draw::gpu3d::Map { size: m.size, levels: m.levels, format: if m.numbers { DXGI_FORMAT_BC4_UNORM } else { DXGI_FORMAT_BC1_UNORM }, bytes: m.blocks }
}

/// `N` blocks of a map lately taken apart, each where its place in its map's bytes puts it (so the one that was there goes).
struct Kept<T: Texel, const N: usize> {
    at: [u32; N],
    blocks: [T::Block; N],
}

impl<T: Texel, const N: usize> Kept<T, N> {
    fn new() -> Kept<T, N> {
        Kept { at: [u32::MAX; N], blocks: [T::Block::default(); N] }
    }
}

/// What the drawing keeps of the maps while it draws: a couple of rows of blocks of each as a picture crosses them, 35 KB in
/// all, which a thread that's drawn Earth keeps for the next time.
struct Looks {
    land: Kept<[f32; 3], 256>,
    sea: Kept<[f32; 3], 32>,
    shore: Kept<f32, 256>,
    lights: Kept<f32, 256>,
    /// Earth's clouds as they were when these were taken for a picture (clouds.rs's): none till they've come.
    clouds: Option<std::sync::Arc<super::clouds::Clouds>>,
}

impl Looks {
    /// This thread's, made the first time and kept for the next picture.
    fn take() -> Box<Looks> {
        let mut looks = LOOKS.take().unwrap_or_else(|| Box::new(Looks { land: Kept::new(), sea: Kept::new(), shore: Kept::new(), lights: Kept::new(), clouds: None }));
        looks.clouds = super::clouds::now();
        looks
    }

    fn keep(self: Box<Looks>) {
        LOOKS.set(Some(self));
    }
}

/// A BC1 block taken apart: its four colors (0 to 255 each: two of five, six and five bits, and the two between them, a third
/// and two thirds of the way, cut down to whole numbers as Direct3D's own software device has them: a graphics card may keep
/// the fraction, and the last bit of a color is its own), and which of the four each of its sixteen texels is, two bits each.
/// (One whose first color isn't the greater has three and a hole, which xtask never writes: taken as black.)
#[derive(Clone, Copy, Default)]
struct Colors {
    four: [[f32; 3]; 4],
    which: u32,
}

/// A BC4 block taken apart: its eight numbers (0 to 1: two of eight bits, and the six between them), and which of the eight
/// each of its sixteen texels is, three bits each. (One whose first isn't the greater has four between, and none and all.)
#[derive(Clone, Copy, Default)]
struct Numbers {
    eight: [f32; 8],
    which: u64,
}

fn colors(b: &[u8]) -> Colors {
    let (c0, c1) = (u16::from_le_bytes([b[0], b[1]]), u16::from_le_bytes([b[2], b[3]]));
    let wide = |c: u16| -> [f32; 3] {
        let (r, g, b) = (c >> 11, c >> 5 & 63, c & 31);
        [f32::from(r << 3 | r >> 2), f32::from(g << 2 | g >> 4), f32::from(b << 3 | b >> 2)]
    };
    let (p0, p1) = (wide(c0), wide(c1));
    let four: [[f32; 3]; 4] = if c0 > c1 {
        [p0, p1, std::array::from_fn(|i| ((2.0 * p0[i] + p1[i]) / 3.0).floor()), std::array::from_fn(|i| ((p0[i] + 2.0 * p1[i]) / 3.0).floor())]
    } else {
        [p0, p1, std::array::from_fn(|i| (p0[i] + p1[i]) / 2.0), [0.0; 3]]
    };
    Colors { four, which: u32::from_le_bytes([b[4], b[5], b[6], b[7]]) }
}

fn numbers(b: &[u8]) -> Numbers {
    let (r0, r1) = (f32::from(b[0]), f32::from(b[1]));
    let eight: [f32; 8] = std::array::from_fn(|k| match k {
        0 => r0 / 255.0,
        1 => r1 / 255.0,
        k if b[0] > b[1] => (r0 * (8 - k) as f32 + r1 * (k - 1) as f32) / (7.0 * 255.0),
        6 => 0.0,
        7 => 1.0,
        k => (r0 * (6 - k) as f32 + r1 * (k - 1) as f32) / (5.0 * 255.0),
    });
    Numbers { eight, which: b[2..8].iter().enumerate().fold(0u64, |all, (i, byte)| all | u64::from(*byte) << (8 * i)) }
}

/// Which face of the cube a direction is on (Direct3D's: +x, -x, +y, -y, +z, -z), and where on it: across and down, each from
/// -1 to 1. xtask/src/earth.rs's `way` is this the other way about, and the graphics card's own lookup is the same.
#[inline]
fn face_of(d: V3) -> (u32, f32, f32) {
    let (ax, ay, az) = (d[0].abs(), d[1].abs(), d[2].abs());
    if ax >= ay && ax >= az {
        if d[0] > 0.0 { (0, -d[2] / ax, -d[1] / ax) } else { (1, d[2] / ax, -d[1] / ax) }
    } else if ay >= az {
        if d[1] > 0.0 { (2, d[0] / ay, d[2] / ay) } else { (3, d[0] / ay, -d[2] / ay) }
    } else if d[2] > 0.0 {
        (4, d[0] / az, -d[1] / az)
    } else {
        (5, -d[0] / az, -d[1] / az)
    }
}

/// The direction of a point of a face: `face_of`, the other way about.
fn way(face: u32, u: f32, v: f32) -> V3 {
    match face {
        0 => [1.0, -v, -u],
        1 => [-1.0, -v, u],
        2 => [u, 1.0, v],
        3 => [u, -1.0, -v],
        4 => [u, -v, 1.0],
        _ => [-u, -v, -1.0],
    }
}

/// What a map's texels are: a block of them taken apart, one of its sixteen, and how they're mixed. (Each in line, said so:
/// the everyday build keeps what's made for a type in a unit of its own, and would call them one texel at a time.)
trait Texel: Copy + Default {
    type Block: Copy + Default;
    fn apart(block: &[u8]) -> Self::Block;
    fn of(block: &Self::Block, which: usize) -> Self;
    fn mixed(a: Self, b: Self, k: f32) -> Self;
}

impl Texel for [f32; 3] {
    type Block = Colors;

    #[inline]
    fn apart(block: &[u8]) -> Colors {
        colors(block)
    }

    #[inline(always)]
    fn of(block: &Colors, which: usize) -> Self {
        block.four[(block.which >> (2 * which) & 3) as usize]
    }

    #[inline(always)]
    fn mixed(a: Self, b: Self, k: f32) -> Self {
        [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k]
    }
}

impl Texel for f32 {
    type Block = Numbers;

    #[inline]
    fn apart(block: &[u8]) -> Numbers {
        numbers(block)
    }

    #[inline(always)]
    fn of(block: &Numbers, which: usize) -> Self {
        block.eight[(block.which >> (3 * which) & 7) as usize]
    }

    #[inline(always)]
    fn mixed(a: Self, b: Self, k: f32) -> Self {
        a + (b - a) * k
    }
}

impl Map {
    /// The block that starts at `at` of the map's bytes, taken apart: from `kept` if it's there.
    #[inline(always)]
    fn kept<'k, T: Texel, const N: usize>(&self, kept: &'k mut Kept<T, N>, at: u32) -> &'k T::Block {
        let slot = (at / 8) as usize % N;
        if kept.at[slot] != at {
            kept.at[slot] = at;
            kept.blocks[slot] = T::apart(&self.blocks[at as usize..at as usize + 8]);
        }
        &kept.blocks[slot]
    }

    /// The texel (`x`, `y`) of a face's `level`.
    #[inline]
    fn texel<T: Texel, const N: usize>(&self, kept: &mut Kept<T, N>, face: u32, level: u32, x: u32, y: u32) -> T {
        let (at, which) = self.block(face, level, x, y);
        T::of(self.kept(kept, at as u32), which)
    }

    /// The texel (`x`, `y`) of a face's `level`, where it may be off the face's edge: the texel of the face next door that's
    /// there, so that nothing shows where two faces meet.
    fn texel_over<T: Texel, const N: usize>(&self, kept: &mut Kept<T, N>, face: u32, level: u32, x: i32, y: i32) -> T {
        let size = (self.size >> level).max(1) as i32;
        if x >= 0 && y >= 0 && x < size && y < size {
            return self.texel(kept, face, level, x as u32, y as u32);
        }
        let (u, v) = ((x as f32 + 0.5) / size as f32 * 2.0 - 1.0, (y as f32 + 0.5) / size as f32 * 2.0 - 1.0);
        let (face, u, v) = face_of(way(face, u, v));
        let on = |t: f32| (((t + 1.0) * 0.5 * size as f32) as i32).clamp(0, size - 1) as u32;
        self.texel(kept, face, level, on(u), on(v))
    }

    /// The map at a point of a face, at one size: between the four texels round it.
    #[inline]
    fn at_level<T: Texel, const N: usize>(&self, kept: &mut Kept<T, N>, (face, u, v): (u32, f32, f32), level: u32) -> T {
        let size = (self.size >> level).max(1) as i32;
        let (fx, fy) = ((u + 1.0) * 0.5 * size as f32 - 0.5, (v + 1.0) * 0.5 * size as f32 - 0.5);
        let (x0, y0) = (floor(fx), floor(fy));
        let (ax, ay) = (fx - x0 as f32, fy - y0 as f32);
        let (a, b, c, d) = if x0 >= 0 && y0 >= 0 && x0 + 1 < size && y0 + 1 < size {
            let (x, y) = (x0 as u32, y0 as u32);
            let (across, first) = ((size as u32).div_ceil(4), face * self.face + self.starts[level as usize]);
            if x & 3 != 3 && y & 3 != 3 {
                // All four in one block, as they are nine times in sixteen: taken apart (or found) once.
                let block = self.kept(kept, first + ((y >> 2) * across + (x >> 2)) * 8);
                let i = ((y & 3) * 4 + (x & 3)) as usize;
                (T::of(block, i), T::of(block, i + 1), T::of(block, i + 4), T::of(block, i + 5))
            } else {
                let mut one = |x: u32, y: u32| T::of(self.kept(kept, first + ((y >> 2) * across + (x >> 2)) * 8), ((y & 3) * 4 + (x & 3)) as usize);
                (one(x, y), one(x + 1, y), one(x, y + 1), one(x + 1, y + 1))
            }
        } else {
            (self.texel_over(kept, face, level, x0, y0), self.texel_over(kept, face, level, x0 + 1, y0), self.texel_over(kept, face, level, x0, y0 + 1), self.texel_over(kept, face, level, x0 + 1, y0 + 1))
        };
        T::mixed(T::mixed(a, b, ax), T::mixed(c, d, ax), ay)
    }

    /// The map at a point of a face where a look spans two to the `span` of the sky across (the base-2 log of it): between the
    /// two sizes whose texels are just finer and just coarser than that, and between each one's texels: as a graphics card's
    /// sampler takes it. `quick`: from the nearer of the two sizes alone, for a set's picture, which is too small to show
    /// where one size gives way to the next, and is drawn by the processor every time.
    #[inline]
    fn smooth<T: Texel, const N: usize>(&self, kept: &mut Kept<T, N>, at: (u32, f32, f32), span: f32, quick: bool) -> T {
        if self.levels == 0 {
            return T::default();
        }
        let level = (span + self.half_log).clamp(0.0, (self.levels - 1) as f32);
        if quick {
            return self.at_level(kept, at, (level + 0.5) as u32);
        }
        let low = level as u32;
        let part = level - low as f32;
        let fine = self.at_level(kept, at, low);
        if part <= 0.0 { fine } else { T::mixed(fine, self.at_level(kept, at, low + 1), part) }
    }
}

// --- The drawing --------------------------------------------------------------------------------------------------------------

/// The Sun's light, the air's blue, a city's glow, and the night side with no lights on it.
const SUNLIGHT: [f32; 3] = [255.0, 246.0, 226.0];
const AIR: [f32; 3] = [104.0, 164.0, 255.0];
/// The ring round Earth with the Sun behind it, all its sunrises and sunsets at once: at its limb, and at the top of its air.
const SUNSETS_LOW: [f32; 3] = [255.0, 172.0, 96.0];
const SUNSETS_HIGH: [f32; 3] = [196.0, 34.0, 10.0];
const CITY: [f32; 3] = [255.0, 206.0, 132.0];
const NIGHT: [f32; 3] = [2.0, 3.0, 8.0];
/// How much brighter than the map's own colors the ground's drawn at noon: the map is a satellite's, dark for a TV picture.
const EXPOSE: f32 = 1.25;
/// The clouds' color, in the Sun.
const CLOUD: [f32; 3] = [232.0, 236.0, 242.0];

/// `x` from `e0` to `e1`, eased: 0 below, 1 above.
#[inline]
fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline(always)]
fn mixf(a: [f32; 3], b: [f32; 3], k: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k]
}

/// The power of two a look's span is (its base-2 log), for choosing the map's size by. `quick`: from the float's own exponent,
/// and its fraction for the rest: within a tenth of a size, which is nothing to a choice of the nearest size.
#[inline]
fn span_of(foot: f32, quick: bool) -> f32 {
    let foot = foot.max(1e-9);
    if !quick {
        return foot.log2();
    }
    let bits = foot.to_bits();
    ((bits >> 23) as i32 - 127) as f32 + (bits & 0x7F_FFFF) as f32 / 8_388_608.0
}

/// What the maps say of a point of the Earth (a direction from its middle, in its own frame), where a look spans `foot` of a
/// radian of it across: the land's color and the sea's there (0 to 255), and how much of it is land.
#[inline]
fn surface(looks: &mut Looks, at: (u32, f32, f32), foot: f32, quick: bool) -> ([f32; 3], [f32; 3], f32) {
    let span = span_of(foot, quick);
    let land = LAND.smooth(&mut looks.land, at, span, quick);
    let sea = SEA.smooth(&mut looks.sea, at, span, quick);
    let shore = SHORE.smooth(&mut looks.shore, at, span, quick);
    // Drawn bigger than its texels, the shore's as sharp as the picture's own pixels, not as soft as the map's: up to eight
    // times as big.
    let bigger = (1.0 / (foot.max(1e-9) * SHORE.size.max(1) as f32 * 0.5)).clamp(1.0, 8.0);
    (land, sea, (0.5 + (shore - 0.5) * bigger).clamp(0.0, 1.0))
}

/// The lights at a point, 0 to 1: the map keeps the square root of how bright.
#[inline]
fn lights(looks: &mut Looks, at: (u32, f32, f32), foot: f32, quick: bool) -> f32 {
    let l = LIGHTS.smooth(&mut looks.lights, at, span_of(foot, quick), quick);
    l * l
}

/// The Earth at a point of it: `n`, straight up there, `sun`, the way to the Sun, and `eye`, the way to whoever's looking, all
/// in its own frame and one long; where a look spans `foot` of a radian of it across (`quick`: as `Map::smooth` has it). 0 to
/// 255 and over (the Sun's glint). gpu/earth.hlsl's `earth_ground` is this, to the same arithmetic.
fn lit(looks: &mut Looks, n: V3, sun: V3, eye: V3, foot: f32, quick: bool) -> [f32; 3] {
    let at = face_of(n);
    let (to_sun, up) = (dot(n, sun), dot(n, eye).max(0.0));
    // The clouds over it, as they are this hour, if they've come.
    let cloud = looks.clouds.as_deref().map_or(0.0, |c| super::clouds::at(c, n, foot));
    // The day, fading over the terminator; and the ground under it, brighter the higher the Sun.
    let day = smooth(-0.1, 0.2, to_sun);
    let mut c = [0.0f32; 3];
    // (In the night there's none of it to work out: the graphics card works it out all the same, and multiplies it by nothing.)
    if day > 0.0 {
        let (land, sea, is_land) = surface(looks, at, foot, quick);
        let light = day * (0.3 + 0.7 * to_sun.max(0.0).sqrt()) * EXPOSE;
        c = mixf(sea, land, is_land).map(|v| v * light);
        // The Sun on the water, where the sea would mirror it to the eye: small and bright, with a wider sheen round it.
        let half = norm([sun[0] + eye[0], sun[1] + eye[1], sun[2] + eye[2]]);
        let mirror = dot(n, half).max(0.0);
        let m4 = mirror * mirror * mirror * mirror;
        let m8 = m4 * m4;
        let m32 = m8 * m8 * m8 * m8;
        let m64 = m32 * m32;
        let glint = (m64 * m64 * 0.85 + m8 * m8 * 0.12) * (1.0 - is_land) * day * (1.0 - cloud);
        c = std::array::from_fn(|i| c[i] + SUNLIGHT[i] * glint);
        // The clouds over it, as lit as it is.
        c = mixf(c, CLOUD.map(|v| v * light), cloud * 0.92);
        // The air between, more of it toward the limb, as lit as the ground under it.
        let air = (1.0 - up) * (1.0 - up) * (1.0 - up);
        c = mixf(c, AIR.map(|v| v * light.min(1.0)), 0.12 + 0.58 * air);
    }
    // And where it's dark, the lights.
    let dark = 1.0 - smooth(-0.2, 0.0, to_sun);
    let glow = if dark > 0.0 { lights(looks, at, foot, quick) * dark * 1.5 * (1.0 - 0.85 * cloud) } else { 0.0 };
    std::array::from_fn(|i| c[i] + NIGHT[i] * (1.0 - day) + CITY[i] * glow)
}

/// Earth through a camera: which way its middle is and its angle from there to its limb (so how near it is), how the scene's
/// directions turn into its own, and the Sun in its own frame.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Globe {
    pub e: V3,
    pub erad: f32,
    /// A direction of the scene's, in the Earth's frame: each row's dot product with it.
    pub turn: [V3; 3],
    pub sun: V3,
}

impl Globe {
    /// Earth showing `face`, its middle the way `e` from the camera and its limb `erad` from that: the point under the station
    /// at the middle of what's seen, north toward the scene's up there (toward +z, the way a camera first looks, where Earth is
    /// straight down or up), east to the right of that as the camera sees it.
    pub(crate) fn seen(face: &Face, e: V3, erad: f32) -> Globe {
        let e = norm(e);
        let above = if e[1].abs() > 0.99 { [0.0, 0.0, 1.0] } else { [0.0, 1.0, 0.0] };
        let k = dot(above, e);
        let up = norm([above[0] - e[0] * k, above[1] - e[1] * k, above[2] - e[2] * k]);
        let right = cross(up, e);
        // East and north on the ground at the point under the station.
        let under = norm(face.under);
        let east = if under[0].abs() + under[1].abs() > 1e-6 { norm(cross([0.0, 0.0, 1.0], under)) } else { [0.0, 1.0, 0.0] };
        let north = cross(under, east);
        let turn = std::array::from_fn(|i| std::array::from_fn(|j| east[i] * right[j] + north[i] * up[j] - under[i] * e[j]));
        Globe { e, erad: erad.clamp(0.01, 1.45), turn, sun: norm(face.sun) }
    }

    /// Ready to draw it on a picture whose pixels each span `px` of a radian of the sky across, a look for every `each` of them
    /// across (one; or two, where a look stands for two by two of a frame that's halved). `set`: for a set's picture: from the
    /// map's nearer size alone (`Map::smooth`), and, where Earth is less than `SMALL` looks from its middle to its limb, told
    /// in a set's few flat colors (`Drawing::small`); from there up to `DRAWN` looks, some of each.
    pub(crate) fn drawing(&self, px: f32, each: f32, set: bool) -> Drawing {
        let (sin, cos) = self.erad.sin_cos();
        // The air past the limb: a fiftieth of the Earth's radius of it, a little more than there is, so that it shows; three
        // pixels wide at the least.
        let behind = self.behind();
        let reach = ((0.02 + 0.04 * behind) * self.erad.tan()).max(3.0 * px);
        let look = px * each;
        // A look that stands for `each` pixels across is taken from the map as if it spanned the square root of that: the
        // graphics card's `each` by `each` looks, each a pixel wide and averaged after, come to a little sharper than one look
        // as wide as all of them would be, and this is nearest them.
        let told = if set { 1.0 - smooth(SMALL, DRAWN, self.erad.tan() / look) } else { 0.0 };
        let (far, own) = (1.0 / sin, (self.erad + reach + 2.0 * look).min(std::f32::consts::PI).cos());
        // Ringworld: where the camera is in the Earth's own frame, and the cone of looks that can meet the ring (all of them, from
        // within reach of it), which way its middle is in the scene's.
        let eye = self.turned(self.e).map(|x| -x * far);
        let to = [RING_MIDDLE[0] - eye[0], RING_MIDDLE[1] - eye[1], RING_MIDDLE[2] - eye[2]];
        let (gap, reach_ring) = (dot(to, to).sqrt(), RING_RADIUS + RING_WIDTH);
        let ring_way = norm(std::array::from_fn(|i| self.turn[0][i] * to[0] + self.turn[1][i] * to[1] + self.turn[2][i] * to[2]));
        let ring_cos = if gap > reach_ring * 1.01 { ((reach_ring / gap).asin() + 2.0 * look).min(std::f32::consts::PI).cos() } else { -2.0 };
        // And what can show anything at all: Earth and its air, or the ring.
        let least = if ring_cos < -1.0 { -1.0 } else { own.min((dot(ring_way, self.e).clamp(-1.0, 1.0).acos() + ring_cos.acos()).min(std::f32::consts::PI).cos()) };
        Drawing { globe: *self, sin, cos, far, behind, reach, least, own, eye, ring_way, ring_cos, look, span: px * each.sqrt(), quick: set, told, looks: Some(Looks::take()) }
    }

    /// Earth showing `face`, its middle the way `e` from the camera and its limb `erad` from that, turned as `turn` has it (a
    /// direction of the scene's in the Earth's frame: each row's dot product with it), where that's known: as it really hangs in
    /// the sky of a place on the Moon (moon.rs), its north wherever that is from there.
    pub(crate) fn framed(face: &Face, e: V3, erad: f32, turn: [V3; 3]) -> Globe {
        Globe { e: norm(e), erad: erad.clamp(0.01, 1.45), turn, sun: norm(face.sun) }
    }

    /// Where the Sun glints off its seas, as seen: which way that is from the camera, and how bright, 0 to 1 (none on land, or
    /// on its night side). For the glare round it (moon.rs's flare), as the glint itself is drawn (`lit`) a pixel or two across.
    pub(crate) fn glint(&self) -> Option<(V3, f32)> {
        // To the eye, from the Earth: back the way it's seen. And the point that mirrors the Sun to it.
        let eye = self.turned([-self.e[0], -self.e[1], -self.e[2]]);
        let n = norm([self.sun[0] + eye[0], self.sun[1] + eye[1], self.sun[2] + eye[2]]);
        let day = smooth(-0.1, 0.2, dot(n, self.sun));
        if day <= 0.0 || dot(n, eye) <= 0.05 {
            return None;
        }
        let mut looks = Looks::take();
        let (_, _, is_land) = surface(&mut looks, face_of(n), 0.02, true);
        let cloud = looks.clouds.as_deref().map_or(0.0, |c| super::clouds::at(c, n, 0.02));
        looks.keep();
        // Back to the scene's directions (the turn's transpose), and out from Earth's middle as far as the point is.
        let seen: V3 = std::array::from_fn(|i| self.turn[0][i] * n[0] + self.turn[1][i] * n[1] + self.turn[2][i] * n[2]);
        let across = self.erad.sin();
        let way = norm(std::array::from_fn(|i| self.e[i] + seen[i] * across));
        Some((way, day * (1.0 - is_land) * (1.0 - cloud)))
    }

    /// How nearly the Sun's behind it, seen from as far off as the Moon: 0, but for an eclipse there; 1, once it's all gone.
    fn behind(&self) -> f32 {
        if self.erad > 0.1 { 0.0 } else { smooth(0.999_77, 0.999_925, dot(self.turned(self.e), self.sun)) }
    }

    #[inline(always)]
    fn turned(&self, d: V3) -> V3 {
        [dot(self.turn[0], d), dot(self.turn[1], d), dot(self.turn[2], d)]
    }
}

/// A `Globe` being drawn (`Globe::drawing`): what's the same for every look worked out once, and the map's blocks it's using.
pub(crate) struct Drawing {
    globe: Globe,
    sin: f32,
    cos: f32,
    /// How far its middle is, in its radii.
    far: f32,
    /// How nearly the Sun's behind it (`Globe::behind`).
    behind: f32,
    reach: f32,
    /// The cosine of how far from its middle anything shows: of it and its air (`own`), or of it, its air and Ringworld.
    least: f32,
    own: f32,
    /// Ringworld (`ring`): the camera in the Earth's own frame, in its radii; the way to the ring's middle in the scene's, and
    /// the cosine of how far from that a look can meet it (under -1, any look can).
    eye: V3,
    ring_way: V3,
    ring_cos: f32,
    /// How much of the sky a look spans, across: its limb is smooth over that. And how much it's taken to span of the map.
    look: f32,
    span: f32,
    quick: bool,
    /// How much of it is told in a set's colors (`small`), from none to all: the rest is drawn.
    told: f32,
    looks: Option<Box<Looks>>,
}

impl Drop for Drawing {
    fn drop(&mut self) {
        if let Some(looks) = self.looks.take() {
            looks.keep();
        }
    }
}

impl Drawing {
    /// What Earth does to the look along `d` (one long): how much of what's behind it still shows, and what's added to that.
    /// All of it and nothing, off the Earth, its air and Ringworld. gpu/earth.hlsl's `earth_over` is this.
    pub(crate) fn through(&mut self, d: V3) -> (f32, [f32; 3]) {
        let earth = self.globe_through(d);
        if dot(d, self.ring_way) < self.ring_cos {
            return earth;
        }
        // Where Earth covers the whole look, nothing of the ring past its middle shows.
        let middle = self.far * dot(d, self.globe.e);
        let [mut h0, mut h1] = self.ring(d, if earth.0 <= 0.0 { middle } else { f32::MAX });
        if h0.0 <= 0.0 && h1.0 <= 0.0 {
            return earth;
        }
        // The two halves of the ring and Earth, the furthest first, each over what's behind it: the halves by how far along the
        // look they are, Earth by how far its middle is (the ring is never inside it).
        if h1.2 > h0.2 {
            std::mem::swap(&mut h0, &mut h1);
        }
        let (mut keep, mut add) = (1.0f32, [0.0f32; 3]);
        let mut over = |(k, a): (f32, [f32; 3])| {
            add = std::array::from_fn(|i| add[i] * k + a[i]);
            keep *= k;
        };
        let layer = |h: (f32, [f32; 3], f32)| (1.0 - h.0, h.1.map(|v| v * h.0));
        for h in [h0, h1] {
            if h.0 > 0.0 && h.2 > middle {
                over(layer(h));
            }
        }
        over(earth);
        for h in [h0, h1] {
            if h.0 > 0.0 && h.2 <= middle {
                over(layer(h));
            }
        }
        (keep, add)
    }

    /// Ringworld along `d` (one long, the scene's): what each half of it shows there, its near half and its far one (they're
    /// apart where it's seen edge on, and the same ring elsewhere): how much of the look it covers, its color, and how far along
    /// the look it is. gpu/earth.hlsl's `ring_over` is this.
    /// Nothing further along the look than `limit` is wanted.
    fn ring(&self, d: V3, limit: f32) -> [(f32, [f32; 3], f32); 2] {
        let dd = self.globe.turned(d);
        ring_seen(self.eye, dd, self.globe.sun, self.look, limit)
    }

    /// `through`, of Earth and its air alone; and round it, with the Sun behind it, the ring that is: brightest where it's nearest the Sun.
    fn globe_through(&mut self, d: V3) -> (f32, [f32; 3]) {
        let (keep, add) = self.globe_lit(d);
        if self.behind <= 0.0 {
            return (keep, add);
        }
        let along = dot(d, self.globe.e);
        let past = (1.0 - along * along).max(0.0).sqrt() * self.cos - along * self.sin;
        let thin = (1.0 - past.max(0.0) / self.reach).clamp(0.0, 1.0);
        if along < self.own || thin <= 0.0 {
            return (keep, add);
        }
        let near = (1.0 - (1.0 - dot(self.globe.turned(d), self.globe.sun)) / (2.0 * self.sin * self.sin)).clamp(0.0, 1.0);
        let k = self.behind * thin * (0.25 + 0.75 * near) * (1.0 - (0.5 - past / self.look).clamp(0.0, 1.0));
        let c = mixf(SUNSETS_HIGH, SUNSETS_LOW, thin * thin);
        (keep * (1.0 - k), std::array::from_fn(|i| add[i] * (1.0 - k) + c[i] * k))
    }

    /// The same, but for the ring.
    fn globe_lit(&mut self, d: V3) -> (f32, [f32; 3]) {
        let g = &self.globe;
        let along = dot(d, g.e);
        if along < self.own {
            return (1.0, [0.0; 3]);
        }
        let Some(looks) = self.looks.as_mut() else { return (1.0, [0.0; 3]) };
        let aside = (1.0 - along * along).max(0.0).sqrt();
        // How far past the limb, in radians (near it, where that's wanted).
        let past = aside * self.cos - along * self.sin;
        if self.told >= 1.0 {
            return self.small(d, past);
        }
        let b = self.far * along;
        let (mut keep, mut add) = (1.0, [0.0f32; 3]);
        if past > 0.0 && past < self.reach {
            // The air over the limb: lit as the ground the look passes nearest is, and a good way into its night.
            let near = g.turned(norm([d[0] * b - g.e[0] * self.far, d[1] * b - g.e[1] * self.far, d[2] * b - g.e[2] * self.far]));
            let thin = 1.0 - past / self.reach;
            let k = thin * thin * (0.04 + 0.66 * smooth(-0.3, 0.3, dot(near, g.sun)));
            (keep, add) = (1.0 - k, AIR.map(|v| v * k));
        }
        let cover = (0.5 - past / self.look).clamp(0.0, 1.0);
        if cover <= 0.0 {
            return self.settled(d, past, (keep, add));
        }
        // Where the look meets the ground: straight up there (one long already, but at the very limb, where the look only
        // nearly meets it), and the way back to the eye.
        let under = b * b - (self.far * self.far - 1.0);
        let t = b - under.max(0.0).sqrt();
        let up = [d[0] * t - g.e[0] * self.far, d[1] * t - g.e[1] * self.far, d[2] * t - g.e[2] * self.far];
        let n = g.turned(if under > 0.0 { up } else { norm(up) });
        let eye = g.turned([-d[0], -d[1], -d[2]]);
        // A look spans its width of the ground at that distance across, and more along, the lower it skims.
        let foot = self.span * t / dot(n, eye).max(0.05).sqrt();
        let c = lit(looks, n, g.sun, eye, foot, self.quick);
        self.settled(d, past, (keep * (1.0 - cover), std::array::from_fn(|i| add[i] * (1.0 - cover) + c[i] * cover)))
    }

    /// A look as it's `drawn`, with as much of what it's told as mixed in as Earth's size says: none, but on a set where it's
    /// between `SMALL` and `DRAWN` looks from its middle to its limb, so that a camera closing in on it (an ad's crash zoom)
    /// has it turn from the one to the other and not jump.
    #[inline(always)]
    fn settled(&mut self, d: V3, past: f32, drawn: (f32, [f32; 3])) -> (f32, [f32; 3]) {
        if self.told <= 0.0 {
            return drawn;
        }
        let told = self.small(d, past);
        (drawn.0 + (told.0 - drawn.0) * self.told, mixf(drawn.1, told.1, self.told))
    }

    /// `through`, where Earth is only a handful of a set's pixels across: the same globe, the same face and the same Sun, told
    /// in a set's few flat colors, as a set's little Earth always was. A look is what most of it is: the map averaged over it
    /// (four looks across it, each as wide as its share, each from the size of the map whose texels are that wide), sea, ice,
    /// desert or green land (`told`); in three steps of light, with a town's glow where its dark side has its most lights; its
    /// limb smooth, and no air round it, which there isn't room for. Only solid draws this: a set's picture is never the
    /// graphics card's.
    fn small(&mut self, d: V3, past: f32) -> (f32, [f32; 3]) {
        let cover = (0.5 - past / self.look).clamp(0.0, 1.0);
        let g = self.globe;
        let Some(looks) = self.looks.as_mut().filter(|_| cover > 0.0) else { return (1.0, [0.0; 3]) };
        // Two ways across the look, square to it and to each other.
        let across = cross(d, g.e);
        let side = norm(if dot(across, across) > 1e-12 { across } else { cross(d, [0.0, 1.0, 0.0]) });
        let rise = cross(d, side);
        let (mut land, mut is_land, mut glow, mut met, mut up) = ([0.0f32; 3], 0.0f32, 0.0f32, 0.0f32, [0.0f32; 3]);
        for (a, b) in [(-0.25f32, -0.25f32), (0.25, -0.25), (-0.25, 0.25), (0.25, 0.25)] {
            let (a, b) = (a * self.look, b * self.look);
            let v = norm([d[0] + side[0] * a + rise[0] * b, d[1] + side[1] * a + rise[1] * b, d[2] + side[2] * a + rise[2] * b]);
            let along = self.far * dot(v, g.e);
            let under = along * along - (self.far * self.far - 1.0);
            if under < 0.0 {
                continue;
            }
            let t = along - under.sqrt();
            let n = g.turned([v[0] * t - g.e[0] * self.far, v[1] * t - g.e[1] * self.far, v[2] * t - g.e[2] * self.far]);
            let (at, foot) = (face_of(n), self.look * 0.5 * t / dot(n, g.turned([-v[0], -v[1], -v[2]])).max(0.1).sqrt());
            // Only what's wanted of the maps: how much of it is land (as the map has it: a look this wide is far wider than
            // its texels), the land's color where there's any, and the lights where it isn't day.
            let span = span_of(foot, true);
            let part = SHORE.smooth(&mut looks.shore, at, span, true);
            if part > 0.0 {
                let color = LAND.smooth(&mut looks.land, at, span, true);
                land = [land[0] + color[0] * part, land[1] + color[1] * part, land[2] + color[2] * part];
                is_land += part;
            }
            if dot(n, g.sun) < 0.2 {
                glow += lights(looks, at, foot, true);
            }
            up = [up[0] + n[0], up[1] + n[1], up[2] + n[2]];
            met += 1.0;
        }
        if met == 0.0 {
            return (1.0, [0.0; 3]);
        }
        let col = told(land, is_land, glow, met, dot(norm(up), g.sun));
        (1.0 - cover, col.map(|v| f32::from(v) * cover))
    }

    /// The same, told in a set's colors or not, whatever its size: for a picture of the two side by side.
    #[cfg(test)]
    fn told_small(mut self, small: bool) -> Drawing {
        self.told = if small { 1.0 } else { 0.0 };
        self
    }

    /// `through`, for a look along `v` of any length: most looks at a sky miss Earth, and are told so before anything's worked
    /// out of them.
    pub(crate) fn toward(&mut self, v: V3) -> (f32, [f32; 3]) {
        if self.misses(v, self.least) {
            return (1.0, [0.0; 3]);
        }
        self.through(norm(v))
    }

    /// Whether a look along `v`, of any length, is further from Earth's middle than the angle whose cosine is `least`: its own
    /// (all that shows of it and its air), or `wider`'s.
    #[inline(always)]
    pub(crate) fn misses(&self, v: V3, least: f32) -> bool {
        let (along, long) = (dot(v, self.globe.e), dot(v, v));
        let edge = least * least * long;
        if least >= 0.0 { along <= 0.0 || along * along < edge } else { along < 0.0 && along * along > edge }
    }

    /// The cosine of how far from Earth's middle a look can be, for any look within `spread` of a radian of it to show
    /// anything of Earth: for `misses` to say of a whole part of a picture at once that it has none.
    pub(crate) fn wider(&self, spread: f32) -> f32 {
        (self.least.clamp(-1.0, 1.0).acos() + spread).min(std::f32::consts::PI).cos()
    }

    /// The look along `d` with `c` behind it.
    #[cfg(test)]
    pub(crate) fn over(&mut self, c: [f32; 3], d: V3) -> [f32; 3] {
        let (keep, add) = self.through(d);
        std::array::from_fn(|i| c[i] * keep + add[i])
    }
}

/// How many looks from its middle to its limb Earth is on a set's picture, at the most, to be told in a set's own colors and
/// nothing else (`Drawing::small`): 24 pixels across, which is the main program's sky on any set up to 200%, and the Moon's
/// sky of a bump or an ad on a set at 100%.
const SMALL: f32 = 12.0;
/// And at the least, to be drawn as it is everywhere else: 40 pixels across. Looked at side by side at every size between,
/// telling is the clearer of the two up to `SMALL`, and drawing from here on.
const DRAWN: f32 = 20.0;

/// What a look at a small Earth is told as, in a set's colors: of `met` looks across it, `land` is the sum of the land's colors
/// they found (each as much as it was land), `is_land` of how much of each was land, and `glow` of their lights; `to_sun` is how
/// far up the Sun is there.
fn told(land: [f32; 3], is_land: f32, glow: f32, met: f32, to_sun: f32) -> Rgb {
    // Land, if nearly half of it is: there's less of it than of sea, and a coast that's all sea is no coast.
    let col: Rgb = if is_land / met < 0.42 {
        TINY_SEA
    } else {
        let c = land.map(|v| v / is_land.max(1e-6));
        let (most, least) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
        if least > 150.0 {
            TINY_ICE
        } else if c[0] > c[1] * 1.04 && most > 90.0 {
            TINY_SAND
        } else {
            TINY_GREEN
        }
    };
    let shade = |k: f32| col.map(|v| (f32::from(v) * k) as u8);
    if to_sun < -0.12 {
        // A whole look at the night is a few hundred km: lit where a tenth of that is towns.
        if glow / met > TINY_LIT { TINY_TOWN } else { shade(0.36) }
    } else if to_sun < 0.12 {
        shade(0.62)
    } else {
        col
    }
}

/// A set's small Earth's colors: the sea, green land, desert, ice, and a town at night.
const TINY_SEA: Rgb = [40, 96, 200];
const TINY_GREEN: Rgb = [60, 150, 80];
const TINY_SAND: Rgb = [206, 170, 104];
const TINY_ICE: Rgb = [226, 232, 240];
const TINY_TOWN: Rgb = [232, 190, 96];
/// How much of a look at its night is lit, for the look to be a town.
const TINY_LIT: f32 = 0.045;

// --- Ringworld ----------------------------------------------------------------------------------------------------------------

/// Ringworld: a ring world of our own hung over Illinois (Bungie, who made Halo, is from Chicago), as big as Halo's lore has its
/// rings: Halopedia's Installation 04 is 10,000 km across, its band 318 km wide, and 22.3 km thick is the figure commonly given.
/// In the Earth's radii (6,371 km, its mean): 0.785 of its diameter across. Its axis is the line from the Earth's middle up
/// through the middle of Illinois (40.0 north, 89.2 west), and its middle `RING_HIGH` up that line, so it turns with the Earth,
/// over Illinois always: face on when Illinois faces us, edge on over the limb, behind the globe when Illinois is on the far side.
const RING_RADIUS: f32 = 5000.0 / 6371.0;
const RING_WIDTH: f32 = 318.0 / 6371.0;
/// How deep its band is, from its walls' tops to its hull: its 22.3 km, and walls as high again over its land (our own guess).
const RING_DEEP: f32 = 2.0 * 22.3 / 6371.0;
/// The middle of Illinois as a direction from the Earth's middle (`place(40.0, -89.2)`), and east and north there: the ring's
/// axis, and the two ways its land is counted round from.
const RING_AXIS: V3 = [0.010_695_7, -0.765_969_8, 0.642_787_6];
const RING_EAST: V3 = [0.999_902_5, 0.013_962_2, 0.0];
const RING_NORTH: V3 = [-0.008_974_7, 0.642_725, 0.766_044_4];
/// How high over Illinois its middle is, in the Earth's radii (a radius and a fifth, 7,600 km): near enough to read as the
/// Earth's own, far enough that seen edge on it stands well clear of the globe.
const RING_HIGH: f32 = 1.2;
const RING_MIDDLE: V3 = [RING_AXIS[0] * (1.0 + RING_HIGH), RING_AXIS[1] * (1.0 + RING_HIGH), RING_AXIS[2] * (1.0 + RING_HIGH)];
/// How many patches of land it has round it, each 44 km along; and their mean color, for where a look spans many of them (a test
/// checks it's theirs).
const RING_CELLS: i32 = 720;
const RING_MEAN: [f32; 3] = [104.55, 133.31, 117.23];
/// Its land's colors (water, grass, forest, dry ground, rock), its clouds', its hull's and its walls'.
const RING_WATER: [f32; 3] = [38.0, 84.0, 150.0];
const RING_GRASS: [f32; 3] = [72.0, 130.0, 60.0];
const RING_FOREST: [f32; 3] = [40.0, 88.0, 48.0];
const RING_DRY: [f32; 3] = [156.0, 132.0, 88.0];
const RING_ROCK: [f32; 3] = [176.0, 172.0, 164.0];
const RING_CLOUD: [f32; 3] = [236.0, 238.0, 242.0];
const RING_HULL: [f32; 3] = [132.0, 136.0, 148.0];
const RING_WALL: [f32; 3] = [176.0, 178.0, 188.0];
/// How many steps each look takes toward the nearest point of the ring.
const RING_STEPS: usize = 4;
/// How much of the Sun's light its shadowed faces have, from the Earth's day side and its own land across the ring.
const RING_DIM: f32 = 0.1;
/// How faint a line it is at the least, where it passes through a look, however thinner than the look it is: it shows, as
/// thin as it is, where at a set's size it would be a tenth of a pixel.
const RING_FAINT: f32 = 0.3;

/// A patch of the ring's land: water, grass, forest, dry ground or rock, a cloud over some.
fn ring_cell(i: i32) -> [f32; 3] {
    let i = i64::from(i.rem_euclid(RING_CELLS));
    let n = pms_draw::solid::noise(&[i, 0x5249]);
    let ground = if n < 64 {
        RING_WATER
    } else if n < 150 {
        RING_GRASS
    } else if n < 196 {
        RING_FOREST
    } else if n < 236 {
        RING_DRY
    } else {
        RING_ROCK
    };
    if pms_draw::solid::noise(&[i, 0x4E47]) > 190 { mixf(ground, RING_CLOUD, 0.6) } else { ground }
}

/// Ringworld along `dd` (one long) from `eye`, both in the Earth's own frame (in its radii), its Sun `sun`, a look `look` of a
/// radian across: its two halves, as `Drawing::ring` has them. Most looks through a ring seen edge on pass near both halves,
/// one in front of the other; seen from more over its axis, the nearest is the only one near.
/// Nothing of it further along the look than `limit` need be (but may be) told of: the graphics card works out what's behind Earth
/// too, and covers it.
fn ring_seen(eye: V3, dd: V3, sun: V3, look: f32, limit: f32) -> [(f32, [f32; 3], f32); 2] {
    const NONE: (f32, [f32; 3], f32) = (0.0, [0.0; 3], 0.0);
    let a = RING_AXIS;
    let w = [RING_MIDDLE[0] - eye[0], RING_MIDDLE[1] - eye[1], RING_MIDDLE[2] - eye[2]];
    if ring_far_from(w, dd, dot(dd, a), look, limit) {
        return [NONE; 2];
    }
    ring_halves(eye, dd, sun, look)
}

/// `ring_seen`, worked out for any look.
fn ring_halves(eye: V3, dd: V3, sun: V3, look: f32) -> [(f32, [f32; 3], f32); 2] {
    const NONE: (f32, [f32; 3], f32) = (0.0, [0.0; 3], 0.0);
    let a = RING_AXIS;
    let w = [RING_MIDDLE[0] - eye[0], RING_MIDDLE[1] - eye[1], RING_MIDDLE[2] - eye[2]];
    let da = dot(dd, a);
    if da.abs() > 0.7 {
        // Seen from over its axis: from where the look crosses its plane.
        let t = dot(w, a) / da;
        let q = [eye[0] + dd[0] * t - RING_MIDDLE[0], eye[1] + dd[1] * t - RING_MIDDLE[1], eye[2] + dd[2] * t - RING_MIDDLE[2]];
        let qa = dot(q, a);
        let flat = [q[0] - a[0] * qa, q[1] - a[1] * qa, q[2] - a[2] * qa];
        let u = if dot(flat, flat) > 1e-12 { norm(flat) } else { RING_EAST };
        let near = ring_half(eye, dd, (u, cross(a, u)), 0.0, sun, look);
        return [(near.0, near.1, near.2), NONE];
    }
    // From the side: across, along its plane, square to the look; and on, the way the look goes along its plane. Where the look
    // crosses the plane through its middle square to that, how far across: each half's point that far across is the first guess.
    let v = norm([dd[0] - a[0] * da, dd[1] - a[1] * da, dd[2] - a[2] * da]);
    let u = cross(v, a);
    let t = dot(w, v) / dot(dd, v);
    let x = dot([eye[0] + dd[0] * t - RING_MIDDLE[0], eye[1] + dd[1] * t - RING_MIDDLE[1], eye[2] + dd[2] * t - RING_MIDDLE[2]], u);
    let seed = (x / RING_RADIUS).clamp(-1.0, 1.0).acos();
    let near = ring_half(eye, dd, (u, v), -seed, sun, look);
    let far = ring_half(eye, dd, (u, v), seed, sun, look);
    // Where both came to the same point (its ends, seen edge on), it's one.
    let apart = (far.3 - near.3 + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    let same = near.0 > 0.0 && apart.abs() * RING_RADIUS < look * near.2;
    [(near.0, near.1, near.2), if same { NONE } else { (far.0, far.1, far.2) }]
}

/// Whether a look along `dd` (`da` along the ring's axis), the ring's middle `w` from the eye, passes nowhere near the ring: from
/// anywhere, near or far. Anything of the ring a look can show is within a little of its plane (half its width, its depth, and
/// half again a look's width as far off as the ring's furthest point), and that little of its middle circle: where the look is
/// that near the plane, it's never that near the circle, or it isn't near the plane at all.
#[inline]
fn ring_far_from(w: V3, dd: V3, da: f32, look: f32, limit: f32) -> bool {
    let r = RING_RADIUS;
    let furthest = dot(w, w).sqrt() + r + RING_WIDTH;
    let near = 0.5 * RING_WIDTH + RING_DEEP + 1.5 * look * furthest;
    // Where along the look it's that near the plane.
    let up = -dot(w, RING_AXIS);
    let (mut from, mut to) = if da.abs() < 1e-6 {
        if up.abs() > near {
            return true;
        }
        (0.0, furthest)
    } else {
        let (t1, t2) = ((-near - up) / da, (near - up) / da);
        (t1.min(t2), t1.max(t2))
    };
    from = from.max(0.0);
    to = to.min(furthest).min(limit);
    if from > to {
        return true;
    }
    // How far from the ring's middle, along its plane, the look is there: nearest and furthest.
    let flat_eye = [-w[0] - RING_AXIS[0] * up, -w[1] - RING_AXIS[1] * up, -w[2] - RING_AXIS[2] * up];
    let flat_dd = [dd[0] - RING_AXIS[0] * da, dd[1] - RING_AXIS[1] * da, dd[2] - RING_AXIS[2] * da];
    let at = |t: f32| {
        let p = [flat_eye[0] + flat_dd[0] * t, flat_eye[1] + flat_dd[1] * t, flat_eye[2] + flat_dd[2] * t];
        dot(p, p)
    };
    let nearest = -dot(flat_eye, flat_dd) / dot(flat_dd, flat_dd).max(1e-12);
    let (low, high) = (at(nearest.clamp(from, to)), at(from).max(at(to)));
    let (inner, outer) = ((r - near).max(0.0), r + near);
    low > outer * outer || high < inner * inner
}

/// One half of Ringworld along `dd` from `eye`: from the point of its middle circle `seed` round from `u` toward `v` (both
/// along its plane), a few steps to the point nearest the look, as the picture has it (in the plane square to the look, a
/// radian's length off: so each step, and what's measured after, is in the picture's own angles); then how wide its band is
/// across the picture there, how much of the look that covers, its color, how far along the look it is, and where round it
/// was (for telling the halves apart). gpu/earth.hlsl's `ring_half` is this.
fn ring_half(eye: V3, dd: V3, (u, v): (V3, V3), seed: f32, sun: V3, look: f32) -> (f32, [f32; 3], f32, f32) {
    let none = (0.0, [0.0; 3], 0.0, seed);
    let r = RING_RADIUS;
    let w = [RING_MIDDLE[0] - eye[0], RING_MIDDLE[1] - eye[1], RING_MIDDLE[2] - eye[2]];
    // The point `phi` round, from the eye, and how it moves round: and where the picture has each, off the look.
    let at = |phi: f32| {
        let (s, c) = phi.sin_cos();
        let k: V3 = std::array::from_fn(|i| w[i] + r * (c * u[i] + s * v[i]));
        let k1: V3 = std::array::from_fn(|i| r * (c * v[i] - s * u[i]));
        let dk = dot(dd, k);
        let sig: V3 = std::array::from_fn(|i| k[i] / dk - dd[i]);
        let dk1 = dot(dd, k1) / dk;
        let sig1: V3 = std::array::from_fn(|i| (k1[i] - k[i] * dk1) / dk);
        (k, dk, sig, sig1, [c * u[0] + s * v[0], c * u[1] + s * v[1], c * u[2] + s * v[2]])
    };
    let mut phi = seed;
    for _ in 0..RING_STEPS {
        let (_, dk, sig, sig1, _) = at(phi);
        if dk <= 1e-3 {
            return none;
        }
        phi -= (dot(sig, sig1) / dot(sig1, sig1).max(1e-12)).clamp(-0.5, 0.5);
    }
    let (k, dk, sig, sig1, out) = at(phi);
    if dk <= 1e-3 {
        return none;
    }
    // How far the look is from it, square to the way it runs across the picture; and how wide its band is that way: its width
    // along the axis and its depth outward, each as the picture has them there.
    let run = dot(sig1, sig1).sqrt().max(1e-9);
    let tt = sig1.map(|x| x / run);
    let along = dot(sig, tt);
    let perp = [sig[0] - tt[0] * along, sig[1] - tt[1] * along, sig[2] - tt[2] * along];
    let across = dot(perp, perp).sqrt();
    let m = if across > 1e-9 { perp.map(|x| x / across) } else { norm(cross(dd, tt)) };
    // (All the way to the point, not only across: where the steps didn't quite get there, past its end, it's further.)
    let off = dot(sig, sig).sqrt();
    let a = RING_AXIS;
    let (ka, ko) = (dot(dd, a) / dk, dot(dd, out) / dk);
    let ga: V3 = std::array::from_fn(|i| (a[i] - k[i] * ka) / dk);
    let go: V3 = std::array::from_fn(|i| (out[i] - k[i] * ko) / dk);
    let half = 0.5 * (RING_WIDTH * dot(ga, m).abs() + RING_DEEP * dot(go, m).abs());
    let cover = (((off + 0.5 * look).min(half) - (off - 0.5 * look).max(-half)) / look).clamp(0.0, 1.0);
    let cover = cover.max(RING_FAINT * (1.0 - off / look).max(0.0));
    if cover <= 0.0 {
        return none;
    }
    // Lit by the Sun, but where it's in the Earth's shadow.
    let far = dot(k, k).sqrt();
    let kh = k.map(|x| x / far);
    let point: V3 = std::array::from_fn(|i| RING_MIDDLE[i] + r * out[i]);
    let toward = dot(point, sun);
    let lit = if toward < 0.0 { smooth(0.97, 1.03, (dot(point, point) - toward * toward).max(0.0).sqrt()) } else { 1.0 };
    // Its band: the land on its inside, where the look goes outward to it; or its hull, grey metal with the Sun's glint on it.
    let facing = dot(out, kh);
    let band = if facing > 0.0 {
        let round = dot(out, RING_NORTH).atan2(dot(out, RING_EAST));
        let x = (round / std::f32::consts::TAU + 0.5) * RING_CELLS as f32;
        let i = floor(x);
        let f = x - i as f32;
        let ground = mixf(ring_cell(i), ring_cell(i + 1), f * f * (3.0 - 2.0 * f));
        // As many patches as a look spans, averaged.
        let spans = look / run * RING_CELLS as f32 / std::f32::consts::TAU;
        let ground = mixf(ground, RING_MEAN, smooth(0.6, 2.5, spans));
        let light = RING_DIM + 1.1 * (-dot(out, sun)).max(0.0) * lit;
        ground.map(|c| c * light)
    } else {
        let on = dot(out, sun).max(0.0) * lit;
        let mirror = norm([sun[0] - kh[0], sun[1] - kh[1], sun[2] - kh[2]]);
        let g = dot(out, mirror).max(0.0);
        let (g2, g4) = (g * g, g * g * g * g);
        let g16 = g4 * g4 * g4 * g4;
        let glint = g16 * g16 * g2 * 0.6 * f32::from(u8::from(on > 0.0)) * lit;
        std::array::from_fn(|i| RING_HULL[i] * (RING_DIM + 0.95 * on) + SUNLIGHT[i] * glint)
    };
    // Its walls' edges: the one toward the look.
    let wall_n = if dot(a, kh) < 0.0 { a } else { a.map(|x| -x) };
    let wall_light = RING_DIM + 0.95 * dot(wall_n, sun).max(0.0) * lit;
    let (wb, ww) = (RING_WIDTH * facing.abs(), RING_DEEP * dot(a, kh).abs());
    let sum = (wb + ww).max(1e-9);
    let color = std::array::from_fn(|i| (band[i] * wb + RING_WALL[i] * wall_light * ww) / sum);
    (cover, color, dk, phi)
}

/// A moment (ms since 1970, from the first of December 2026 on) when the made-up station is within three degrees of a place, in
/// its daylight or its night (the Sun that far up there, or that far down, at the least): for a test's picture of a known face.
#[cfg(test)]
pub(crate) fn when_over(lat: f64, lon: f64, day: bool) -> i64 {
    let start = (super::tlcp::days(2026, 12, 1) * 86_400) as f64;
    let here = place(lat, lon);
    (0..40 * 8640)
        .map(|k| start + f64::from(k) * 10.0)
        .find(|at| {
            let (r, v) = made_up(*at);
            let g = ground(r, v, *at);
            let up = dot(here, sun(*at).map(|x| x as f32));
            dot(place(g.lat, g.lon), here) > 0.998_63 && if day { up > 0.35 } else { up < -0.35 }
        })
        .map_or(0, |at| (at * 1000.0) as i64)
}

/// A moment the day's edge is under the made-up station, the Sun to its east.
#[cfg(test)]
pub(crate) fn when_at_the_edge() -> i64 {
    let start = (super::tlcp::days(2026, 12, 1) * 86_400) as f64;
    (0..8640)
        .map(|k| start + f64::from(k) * 10.0)
        .find(|at| {
            let (r, v) = made_up(*at);
            let g = ground(r, v, *at);
            let (under, s) = (place(g.lat, g.lon), sun(*at).map(|x| x as f32));
            dot(under, s).abs() < 0.05 && dot(norm(cross([0.0, 0.0, 1.0], under)), s) > 0.9
        })
        .map_or(0, |at| (at * 1000.0) as i64)
}

#[cfg(test)]
mod tests {
    use super::super::feed::{Feeder, Moment, tests_recipe};
    use super::super::{Due, Now, bumps, look};
    use super::*;
    use std::sync::Arc;

    /// Seconds since 1970 of a date and a time, UTC.
    fn utc(year: i64, month: i64, day: i64, hour: i64, minute: i64, second: i64) -> f64 {
        (super::super::tlcp::days(year, month, day) * 86_400 + hour * 3600 + minute * 60 + second) as f64
    }

    /// Ringworld's land, where a look spans many of its patches, is their mean (the graphics card has the same number written
    /// in), and it's as big as Halo's lore has it, over Illinois.
    #[test]
    fn ringworld_is_halos_size_over_illinois_and_its_lands_mean_is_its_own() {
        let sum = (0..RING_CELLS).map(ring_cell).fold([0.0f32; 3], |s, c| std::array::from_fn(|i| s[i] + c[i]));
        let mean = sum.map(|v| v / RING_CELLS as f32);
        assert!((0..3).all(|i| (mean[i] - RING_MEAN[i]).abs() < 0.5), "RING_MEAN is {mean:?}");
        assert!((RING_RADIUS * 2.0 * 6371.0 - 10_000.0).abs() < 1.0 && (RING_WIDTH * 6371.0 - 318.0).abs() < 0.1);
        let illinois = place(40.0, -89.2);
        assert!((0..3).all(|i| (illinois[i] - RING_AXIS[i]).abs() < 1e-6), "{illinois:?}");
        assert!(dot(RING_EAST, RING_AXIS).abs() < 1e-6 && dot(RING_NORTH, RING_AXIS).abs() < 1e-6 && dot(RING_EAST, RING_NORTH).abs() < 1e-6);
    }

    /// A look Ringworld's quick test says passes nowhere near it doesn't meet it: from near and far, from all round it.
    #[test]
    fn a_look_said_to_miss_ringworld_misses_it() {
        let (mut skipped, mut met) = (0, 0);
        for (i, far) in [1.1f32, 1.6, 3.0, 5.0, 9.0, 18.0, 40.0].iter().enumerate() {
            for j in 0..24 {
                // The eye somewhere round the Earth, as far as `far` from its middle, and looks round the ring's middle.
                let h = |n: i64| pms_draw::solid::noise(&[i as i64, j, n]) as f32 / 255.0 * 2.0 - 1.0;
                let eye = norm([h(0), h(1), h(2)]).map(|x| x * far);
                let to = norm([RING_MIDDLE[0] - eye[0], RING_MIDDLE[1] - eye[1], RING_MIDDLE[2] - eye[2]]);
                let side = norm(cross(to, [0.3, 0.5, 0.8]));
                let up = cross(side, to);
                let look = 0.02 / far;
                for y in -60..=60 {
                    for x in -60..=60 {
                        let spread = 0.6 / far;
                        let dd = norm(std::array::from_fn(|k| to[k] + side[k] * x as f32 / 60.0 * spread + up[k] * y as f32 / 60.0 * spread));
                        let w = [RING_MIDDLE[0] - eye[0], RING_MIDDLE[1] - eye[1], RING_MIDDLE[2] - eye[2]];
                        let halves = ring_halves(eye, dd, [0.0, 0.0, 1.0], look);
                        let meets = halves.iter().any(|h| h.0 > 0.0);
                        met += usize::from(meets);
                        if ring_far_from(w, dd, dot(dd, RING_AXIS), look, f32::MAX) {
                            skipped += 1;
                            assert!(!meets, "from {far} radii, look {x},{y}: said to miss and meets it: {halves:?}, eye {eye:?}, dd {dd:?}, look {look}");
                        }
                    }
                }
            }
        }
        assert!(skipped > 300_000 && met > 10_000, "{skipped} skipped, {met} met");
    }

    /// The angle between two places, in degrees.
    fn apart(a: (f64, f64), b: (f64, f64)) -> f64 {
        let ((lat_a, lon_a), (lat_b, lon_b)) = ((a.0.to_radians(), a.1.to_radians()), (b.0.to_radians(), b.1.to_radians()));
        let h = ((lat_b - lat_a) / 2.0).sin().powi(2) + lat_a.cos() * lat_b.cos() * ((lon_b - lon_a) / 2.0).sin().powi(2);
        (2.0 * h.sqrt().min(1.0).asin()).to_degrees()
    }

    /// NASA's own course for the station (the trajectory its flight controllers publish, ISS.OEM_J2K_EPH.txt: where
    /// it'll be and how it'll move, km and km/s, in the frame of 2000's equator, the telemetry's): seconds after
    /// 1 December 2026, 12:19:00 UTC, and the six numbers, digit for digit.
    #[allow(clippy::excessive_precision)]
    const COURSE: [(f64, V, V); 7] = [
        (0.0, [-4720.210649005060, 2463.602206139670, -4235.288389257460], [-5.37301448645675, -4.04453049902889, 3.64479464940576]),
        (3600.0, [6659.935078219110, 1358.743490386010, -27.759237799772], [-0.96284627510312, 4.65772261513802, -6.00539712262615]),
        (10_800.0, [-2532.645621075240, 3665.882578623050, -5143.788960519280], [-7.00396563012721, -2.62677921846033, 1.57971728862023]),
        (21_600.0, [46.825025593682, 4275.767185814870, -5294.302394392070], [-7.56891923236355, -0.80144006690966, -0.71514513960373]),
        (43_200.0, [4808.441302349720, 3456.483065512620, -3348.264661269400], [-5.32375341672592, 2.89515648963200, -4.67149890251732]),
        (86_370.0, [4550.421691827450, -2808.750093885410, 4179.405547257430], [5.65409429673903, 3.61238494469163, -3.71212199309497]),
        (172_770.0, [-4510.355050183030, 3084.026597787710, -4053.935651985390], [-5.72079219019669, -3.25195331037994, 3.90032981184406]),
    ];

    #[test]
    fn the_ground_under_a_known_place_of_the_station_is_where_its_published() {
        // wheretheiss.at (which works it out another way, from the station's orbital elements) for that second, 1796127540:
        // latitude -38.811302, longitude -102.399082, 433.74 km up.
        let at = utc(2026, 12, 1, 12, 19, 0);
        assert_eq!(at, 1_796_127_540.0);
        let (_, r, v) = COURSE[0];
        let under = ground(r, v, at);
        let off = apart((under.lat, under.lon), (-38.811_302, -102.399_082));
        println!("under the station: {:.3}, {:.3}, {:.1} km up, heading {:.1}; {off:.3} degrees from where it's published", under.lat, under.lon, under.height, under.heading);
        assert!(off < 0.1, "{off}");
        assert!((under.height - 433.74).abs() < 3.0, "{}", under.height);
        // Coming up from its southernmost over the South Pacific: north-east.
        assert!((45.0..55.0).contains(&under.heading), "{}", under.heading);
        // Without the equinox's drift since 2000 it would be a third of a degree out.
        let (sin, cos) = greenwich(at).sin_cos();
        let plain = [cos * r[0] + sin * r[1], -sin * r[0] + cos * r[1], r[2]];
        let there = (plain[2].atan2(plain[0].hypot(plain[1]) * (1.0 - FLAT)).to_degrees(), plain[1].atan2(plain[0]).to_degrees());
        assert!(apart(there, (-38.811_302, -102.399_082)) > 0.2);
    }

    /// A real answer of the server's (the station's place and how it's moving), as it was sent.
    const LOOK: &str = "CONOK,S0123456789abcdefMab1T0000001,50000,0,*\r\nSUBOK,1,11,3\r\nU,1,1,12|8070.720250000027|24\r\nU,1,2,32|8068.697750000027|24\r\nU,1,3,68.80999755859375|8073.582973888848|24\r\nU,1,4,67.37000274658203125|8073.577418333292|24\r\nU,1,5,29064908617|8073.585726944407|24\r\nU,1,6,5260.3499681302228054846636950969696044921875|8073.584334444404|24\r\nU,1,7,3076.193059476996495504863560199737548828125|8073.584334444404|24\r\nU,1,8,-3022.733089047795147052966058254241943359375|8073.584334444404|24\r\nU,1,9,-4787.559978422659696661867201328277587890625|8073.584334444404|24\r\nU,1,10,3344.1732763821046319208107888698577880859375|8073.584334444404|24\r\nU,1,11,-4945.8446077682683608145453035831451416015625|8073.584334444404|24\r\nLOOP,0\r\n";

    #[test]
    #[allow(clippy::excessive_precision)]
    fn a_real_look_has_the_station_where_its_published() {
        use super::super::tlcp::{self, Known, Line};
        let mut known = Known::default();
        for line in tlcp::parse(LOOK) {
            if let Line::Update { sub, item, fields } = line {
                known.take(&tlcp::subscriptions(false), sub, item, &fields);
            }
        }
        let fix = super::super::orbit(&known, 1_796_204_112).expect("its place and how it moves");
        // Stamped 09:35:03.6: brought to the whole second, 09:35:04.
        assert_eq!(fix.at, 1_796_204_104);
        let far = dot3(fix.r, fix.r).sqrt();
        assert!((far - 6802.3).abs() < 0.5 && (dot3(fix.v, fix.v).sqrt() - 7.653).abs() < 0.005, "km, and km/s: {far}");
        let under = ground(fix.r, fix.v, fix.at as f64);
        // wheretheiss.at for that second: -26.47348, 175.69296, 428.3 km up, in the Earth's shadow.
        let off = apart((under.lat, under.lon), (-26.473_479, 175.692_959));
        println!("a real look: over {:.3}, {:.3}, {:.1} km up, heading {:.1}; {off:.3} degrees from where it's published", under.lat, under.lon, under.height, under.heading);
        assert!(off < 0.25 && (under.height - 428.3).abs() < 3.0, "{off} {}", under.height);
        assert!(dot(place(under.lat, under.lon), sun(fix.at as f64).map(|x| x as f32)) < -0.3, "at night");
        // And NASA's own course for it, published before (carried on to the same moment): the same
        // frame, the same units, some kilometres along its track apart.
        let course = Orbit { r: [5412.117613367950, 2965.746646337240, -2860.292763301180], v: [-4.56827875967168, 3.46829126358498, -5.06705356367412], at: 1_796_204_070 };
        let (r, _) = carried(&course, fix.at as f64);
        let gap = plus(fix.r, 1.0, r, -1.0);
        let along = dot3(gap, fix.v) / dot3(fix.v, fix.v).sqrt();
        println!("from NASA's course: {:.1} km, {along:.1} of it along its track", dot3(gap, gap).sqrt());
        assert!(dot3(gap, gap).sqrt() < 25.0 && (dot3(gap, gap) - along * along).max(0.0).sqrt() < 3.0);
        // With that for what was last heard, that's where Earth is drawn from; a day on it's still that orbit, and with nothing
        // heard it's the made-up station's.
        TEST_FIX.set(Some(fix));
        let face = face_at(fix.at * 1000);
        assert!(dot(face.under, place(-26.473_479, 175.692_959)) > 0.999_99);
        assert!(station(fix.at as f64 + 86_400.0) != made_up(fix.at as f64 + 86_400.0));
        TEST_FIX.set(None);
        assert!(dot(face_at(fix.at * 1000).under, face.under) < 0.99);
    }

    #[test]
    fn the_station_carried_on_is_where_nasa_has_it() {
        // From the first of the course's places to each of the others: how far off NASA's own the ground under it is.
        let start = utc(2026, 12, 1, 12, 19, 0);
        let (_, r, v) = COURSE[0];
        let fix = Orbit { r, v, at: start as i64 };
        let mut worst_by = Vec::new();
        for (after, r, v) in &COURSE[1..] {
            let (cr, cv) = carried(&fix, start + after);
            let (said, real) = (ground(cr, cv, start + after), ground(*r, *v, start + after));
            let off = apart((said.lat, said.lon), (real.lat, real.lon));
            println!("{:5.1} hours on: {off:.3} degrees off ({:.1} km), heading {:.1} for {:.1}", after / 3600.0, off * 111.2, said.heading, real.heading);
            worst_by.push((*after, off));
        }
        // An hour without a look: a hundredth of a degree, half a kilometre. Half a day: a twentieth. Two days, where the made-up
        // station takes over: a sixth, 17 km (the air's drag, which isn't in it, and the rest of the Earth's shape).
        for (after, off) in worst_by {
            let most = if after <= 3600.0 { 0.02 } else if after <= 43_200.0 { 0.1 } else { 0.4 };
            assert!(off < most, "{after} s on: {off}");
        }
        // The same to the bit whatever was asked for before, and backward as well as forward.
        let once = carried(&fix, start + 12_345.6);
        let _ = carried(&fix, start + 99_999.0);
        let _ = carried(&fix, start - 300.0);
        assert_eq!(carried(&fix, start + 12_345.6), once);
        let (back, _) = carried(&fix, start - 240.0);
        assert!(dot3(plus(back, 1.0, r, -1.0), plus(back, 1.0, r, -1.0)).sqrt() > 1000.0, "four minutes before, it was somewhere else");
        // The orbit as a plain ellipse (planets.rs's, which the stars' sky is laid out by) is a good deal further off by then.
        let (er, ev) = super::super::planets::later(r, v, 43_200.0);
        let (said, real) = (ground(er, ev, start + 43_200.0), ground(COURSE[4].1, COURSE[4].2, start + 43_200.0));
        println!("half a day on, as a plain ellipse: {:.2} degrees off", apart((said.lat, said.lon), (real.lat, real.lon)));
    }

    #[test]
    fn the_sun_is_over_where_the_almanac_has_it() {
        let over = |unix: f64| {
            let s = sun(unix);
            (s[2].asin().to_degrees(), s[1].atan2(s[0]).to_degrees())
        };
        // The same second as the station's: wheretheiss.at has the Sun over -21.845, 352.503 east.
        let (lat, lon) = over(utc(2026, 12, 1, 12, 19, 0));
        println!("the Sun, 2026-12-01 12:19: over {lat:.3}, {lon:.3}");
        assert!(apart((lat, lon), (-21.845_158, -7.497_388)) < 0.05, "{lat} {lon}");
        let (lat, lon) = over(utc(2026, 12, 1, 0, 0, 0));
        assert!(apart((lat, lon), (-21.765_490, 177.204_883)) < 0.05, "{lat} {lon}");
        // The solstices and equinoxes of 2026: 20 March 14:46, 21 June 08:24, 23 September 00:05, 21 December 20:50.
        assert!(over(utc(2026, 3, 20, 14, 46, 0)).0.abs() < 0.02);
        assert!((over(utc(2026, 6, 21, 8, 24, 0)).0 - 23.437).abs() < 0.02);
        assert!(over(utc(2026, 9, 23, 0, 5, 0)).0.abs() < 0.02);
        assert!((over(utc(2026, 12, 21, 20, 50, 0)).0 + 23.437).abs() < 0.02);
        // At noon in Greenwich it's within four degrees of Greenwich's meridian (the equation of time: 16 minutes at the most,
        // early in November), and west of it then.
        let (_, lon) = over(utc(2026, 11, 3, 12, 0, 0));
        assert!((-4.3..-3.9).contains(&lon), "{lon}");
        for day in 0..365 {
            let (lat, lon) = over(utc(2026, 1, 1, 12, 0, 0) + f64::from(day) * 86_400.0);
            assert!(lat.abs() < 23.45 && lon.abs() < 4.3, "day {day}: {lat} {lon}");
        }
    }

    #[test]
    fn the_made_up_station_goes_round_as_the_real_one_does() {
        let start = utc(2026, 12, 2, 0, 0, 0);
        let (mut north, mut south) = (f64::MIN, f64::MAX);
        let mut crossings = Vec::new();
        let mut last: Option<Ground> = None;
        for second in (0..86_400).step_by(10) {
            let at = start + f64::from(second);
            let (r, v) = made_up(at);
            let far = dot3(r, r).sqrt();
            let speed = dot3(v, v).sqrt();
            assert!((far - 6795.0).abs() < 1e-6 && (speed - 7.659).abs() < 0.01 && dot3(r, v).abs() < 1e-6, "{far} {speed}");
            let g = ground(r, v, at);
            (north, south) = (north.max(g.lat), south.min(g.lat));
            assert!((395.0..445.0).contains(&g.height), "{}", g.height);
            // Always eastward: between north-east and south-east.
            assert!((35.0..145.0).contains(&g.heading), "{}", g.heading);
            if let Some(was) = last {
                // Over the ground at the station's pace: 7.2 km/s or so, 0.65 degrees in ten seconds.
                let moved = apart((was.lat, was.lon), (g.lat, g.lon));
                assert!((0.6..0.7).contains(&moved), "{moved}");
                if was.lat < 0.0 && g.lat >= 0.0 {
                    crossings.push((second, g.lon));
                }
            }
            last = Some(g);
        }
        println!("the made-up station: from {south:.2} to {north:.2}, {} times round in a day", crossings.len());
        // As far north and south as its tilt (a little further, by a map's latitude), fifteen or sixteen times a day, each pass
        // some 23 degrees west of the last.
        assert!((51.5..52.0).contains(&north) && (-52.0..-51.5).contains(&south));
        assert!((15..=16).contains(&crossings.len()));
        for pair in crossings.windows(2) {
            let (turn, west) = (pair[1].0 - pair[0].0, (pair[0].1 - pair[1].1).rem_euclid(360.0));
            assert!((5560..5590).contains(&turn) && (22.5..24.0).contains(&west), "{turn} s, {west} degrees");
        }
        // The same for the same moment, whenever it's asked; and nothing heard means the made-up one.
        assert_eq!(made_up(start + 1234.5), made_up(start + 1234.5));
        assert_eq!(station(start), made_up(start));
        // Something heard is gone by until it's two days old (or from the future).
        let (r, v) = made_up(start);
        TEST_FIX.set(Some(Orbit { r: [r[0], r[1], -r[2]], v: [v[0], v[1], -v[2]], at: start as i64 }));
        assert!(station(start + 60.0) != made_up(start + 60.0) && station(start + GOOD_FOR - 1.0) != made_up(start + GOOD_FOR - 1.0));
        assert_eq!(station(start + GOOD_FOR + 60.0), made_up(start + GOOD_FOR + 60.0));
        assert_eq!(station(start - 3600.0), made_up(start - 3600.0));
        TEST_FIX.set(None);
    }

    /// What the maps say of a place, close up: the land's color, the sea's, how much of it is land, and its lights.
    fn mapped(lat: f64, lon: f64) -> ([f32; 3], [f32; 3], f32, f32) {
        let mut looks = Looks::take();
        let at = face_of(place(lat, lon));
        let (land, sea, is_land) = surface(&mut looks, at, 0.004, false);
        let glow = lights(&mut looks, at, 0.004, false);
        looks.keep();
        (land, sea, is_land, glow)
    }

    #[test]
    fn the_maps_have_the_world_where_it_is() {
        for map in [&*LAND, &*SEA, &*SHORE, &*LIGHTS] {
            assert!(map.size >= 64 && map.levels == map.size.ilog2() + 1 && map.blocks.len() == 6 * map.face as usize, "as xtask writes it");
        }
        assert!(!LAND.numbers && !SEA.numbers && SHORE.numbers && LIGHTS.numbers);
        assert_eq!(maps().len(), 4);
        // And the room Jetsung's jacket reflects, before it's traced: the missing texture's checks, magenta and black, all of it.
        let checks = &*CHECKERED;
        assert!(checks.size as usize == pms_livinginabox::SIZE_ACROSS && checks.levels == checks.size.ilog2() + 1 && checks.blocks.len() == 6 * checks.face as usize && !checks.numbers, "as pms-livinginabox writes it");
        let mut kept: Kept<[f32; 3], 16> = Kept::new();
        let seen: Vec<[f32; 3]> = (0..64).map(|i| checks.at_level(&mut kept, face_of([(i % 8) as f32 - 3.5, 1.0, (i / 8) as f32 - 3.5]), 0)).collect();
        assert!(seen.iter().any(|c| c[0] > 250.0 && c[1] < 5.0 && c[2] > 250.0) && seen.iter().any(|c| c.iter().all(|v| *v < 5.0)), "magenta and black: {seen:?}");
        // A file that isn't the room's isn't taken.
        assert!(!set_room(Some(vec![0; 100])) && !set_room(Some(pms_livinginabox::checkers()[..1000].to_vec())));
        // The Sahara: land, sand-colored, and dark at night.
        let (land, _, is_land, glow) = mapped(23.0, 12.0);
        assert!(is_land > 0.99 && land[0] > 170.0 && land[0] > land[1] && land[1] > land[2] + 30.0 && glow < 0.01, "the Sahara: {land:?} {is_land} {glow}");
        // The Amazon: land, dark green.
        let (land, _, is_land, _) = mapped(-4.0, -63.0);
        assert!(is_land > 0.9 && land[1] > land[0] && land[1] > land[2] && land[1] < 110.0, "the Amazon: {land:?} {is_land}");
        // The middle of the Pacific, and of the Atlantic: sea, navy, no lights.
        for (lat, lon) in [(0.0, -150.0), (30.0, -45.0), (-40.0, 90.0)] {
            let (_, sea, is_land, glow) = mapped(lat, lon);
            assert!(is_land < 0.01 && sea[2] > sea[0] + 15.0 && sea[2] < 90.0 && glow < 0.01, "{lat} {lon}: {sea:?} {is_land} {glow}");
        }
        // Antarctica and Greenland: land, white.
        for (lat, lon) in [(-82.0, 60.0), (74.0, -41.0)] {
            let (land, _, is_land, _) = mapped(lat, lon);
            assert!(is_land > 0.99 && land.iter().all(|v| *v > 200.0), "{lat} {lon}: {land:?}");
        }
        // Big cities are lit: Tokyo, New York, Paris, Cairo, Sao Paulo, Delhi. The Outback and the Sahara aren't.
        for (name, lat, lon) in [("Tokyo", 35.68, 139.76), ("New York", 40.71, -74.0), ("Paris", 48.86, 2.35), ("Cairo", 30.05, 31.24), ("Sao Paulo", -23.55, -46.63), ("Delhi", 28.61, 77.21)] {
            let (.., glow) = mapped(lat, lon);
            assert!(glow > 0.5, "{name}: {glow}");
        }
        assert!(mapped(-25.0, 130.0).3 < 0.02 && mapped(75.0, -40.0).3 < 0.02);
        // East is east: Madagascar is off Africa's east coast, Florida at America's south-east, Italy's boot kicks Sicily west,
        // and Japan is north-east of Korea. A map laid on mirrored or upside down has none of these.
        for (name, lat, lon, land) in [("Madagascar", -19.0, 46.5, true), ("west of it", -19.0, 41.0, false), ("Florida", 27.5, -81.3, true), ("the Gulf", 26.0, -90.0, false), ("Sicily", 37.6, 14.2, true), ("the Tyrrhenian", 39.8, 12.5, false), ("Honshu", 36.5, 139.0, true), ("the Sea of Japan", 39.5, 134.5, false), ("Tasmania", -42.0, 146.5, true), ("Iceland", 64.9, -18.5, true), ("Sri Lanka", 7.6, 80.7, true)] {
            let (.., is_land, _) = mapped(lat, lon);
            assert_eq!(is_land > 0.5, land, "{name}: {is_land}");
        }
        // The big lakes are water: Superior, Victoria, the Caspian.
        for (lat, lon) in [(47.7, -87.5), (-1.0, 33.0), (42.0, 50.5)] {
            assert!(mapped(lat, lon).2 < 0.1, "{lat} {lon}");
        }
        // No seam where the faces meet, nor at the date line or the poles: either side of each, a hair apart, is the same.
        let mut looks = Looks::take();
        let mut worst = 0.0f32;
        for i in 0..2000 {
            let (a, b) = (i as f32 * 0.003, i as f32 * 0.0171);
            // Along a face's edge (where two of x, y and z are as big), and across the date line.
            for d in [[1.0, 1.0 - 1e-4, a.sin()], [a.cos(), 1.0, 1.0 - 1e-4], [1.0 - 1e-4, b.sin(), 1.0], [-1.0, 1e-4, b.sin()]] {
                let e = [d[0] * (1.0 - 2e-4) + 1e-5, d[1] * (1.0 + 2e-4), d[2] * (1.0 - 1e-4)];
                for foot in [0.002, 0.02] {
                    let ((l0, s0, p0), (l1, s1, p1)) = (surface(&mut looks, face_of(norm(d)), foot, false), surface(&mut looks, face_of(norm(e)), foot, false));
                    worst = worst.max((0..3).map(|i| (l0[i] - l1[i]).abs().max((s0[i] - s1[i]).abs())).fold(0.0, f32::max) / 255.0).max((p0 - p1).abs());
                }
            }
        }
        looks.keep();
        assert!(worst < 0.2, "{worst}");
    }

    #[test]
    fn a_direction_finds_its_face_and_back() {
        for i in 0..5000 {
            let d = norm([(i as f32 * 0.37).sin(), (i as f32 * 0.91).cos(), (i as f32 * 0.123).sin() * 1.3]);
            let (face, u, v) = face_of(d);
            assert!(face < 6 && u.abs() <= 1.0 && v.abs() <= 1.0);
            let back = norm(way(face, u, v));
            assert!(dot(back, d) > 0.999_99, "{d:?} {back:?}");
        }
        // A block of each kind, taken apart as Direct3D does: its ends and what's between.
        let block = colors(&[0x00, 0xF8, 0x1F, 0x00, 0b1110_0100, 0, 0, 0]);
        let c: [[f32; 3]; 5] = std::array::from_fn(|i| Texel::of(&block, i));
        assert_eq!((c[0], c[1]), ([255.0, 0.0, 0.0], [0.0, 0.0, 255.0]));
        assert!((c[2][0] - 170.0).abs() < 0.01 && (c[2][2] - 85.0).abs() < 0.01 && (c[3][0] - 85.0).abs() < 0.01 && c[4] == c[0]);
        let block = numbers(&[255, 0, 0b1000_1000, 0b0000_0110, 0, 0, 0, 0]);
        let n: [f32; 6] = std::array::from_fn(|i| Texel::of(&block, i));
        assert!(n[0] == 1.0 && n[1] == 0.0 && (n[2] - 6.0 / 7.0).abs() < 1e-6 && (n[3] - 5.0 / 7.0).abs() < 1e-6 && n[5] == 1.0, "{n:?}");
    }

    /// Earth alone on black, `size` across, through a camera that looks straight at it: BGRA.
    fn portrait(face: &Face, size: usize, erad: f32) -> Vec<u8> {
        let globe = Globe::seen(face, [0.0, 0.0, 1.0], erad);
        let k = (erad * 1.15).tan() / (size as f32 / 2.0);
        let mut drawing = globe.drawing(k, 1.0, false);
        let mut px = vec![0u8; size * size * 4];
        for y in 0..size {
            for x in 0..size {
                let d = norm([(x as f32 + 0.5 - size as f32 / 2.0) * k, (size as f32 / 2.0 - y as f32 - 0.5) * k, 1.0]);
                let c = drawing.over([4.0, 6.0, 16.0], d);
                px[(y * size + x) * 4..][..4].copy_from_slice(&[c[2].clamp(0.0, 255.0) as u8, c[1].clamp(0.0, 255.0) as u8, c[0].clamp(0.0, 255.0) as u8, 255]);
            }
        }
        px
    }

    #[test]
    fn the_same_moment_is_the_same_picture_and_another_is_another() {
        let moment = TEST_AT;
        let (a, b) = (portrait(&face_at(moment), 96, 0.5), portrait(&face_at(moment), 96, 0.5));
        assert!(a == b);
        assert!(portrait(&face_at(moment + 60_000), 96, 0.5) != a, "a minute on, the ground's gone by");
        // A bump's sky on a set, and a sky like the main program's, where Earth is small: each the same for the same moment,
        // whatever was drawn between.
        let (w, h) = (85, 48);
        let sky = |ms: i64| at(ms, || bumps::picture(bumps::Kind::Orbit, 30, w, h, 0.4));
        let small = |ms: i64| at(ms, || small_sky(w, h, true));
        let (sky0, small0) = (sky(moment), small(moment));
        assert!(sky(moment + 600_000) != sky0 && small(moment + 1_500_000) != small0, "another moment is another picture");
        assert!(sky(moment) == sky0 && small(moment) == small0);
        // Unpinned, a test's Earth is of the test's moment, never the clock's.
        assert_eq!(when(), TEST_AT);
        assert_eq!(at(5, when), 5);
    }

    #[test]
    fn the_day_is_toward_the_sun_and_the_lights_are_in_the_dark() {
        // Over the Sahara at noon there, and at midnight.
        let under = place(23.0, 12.0);
        let mut looks = Looks::take();
        let noon = lit(&mut looks, under, under, under, 0.01, false);
        let midnight = lit(&mut looks, under, under.map(|x| -x), under, 0.01, false);
        assert!(noon[0] > 180.0 && noon[0] > noon[2] && midnight.iter().all(|v| *v < 16.0), "{noon:?} {midnight:?}");
        // Over Paris at midnight: lit, warm. At noon the lights don't show.
        let paris = place(48.86, 2.35);
        let (night, day) = (lit(&mut looks, paris, paris.map(|x| -x), paris, 0.004, false), lit(&mut looks, paris, paris, paris, 0.004, false));
        assert!(night[0] > 120.0 && night[0] > night[2] * 1.4 && day[1] > day[0] * 0.8, "{night:?} {day:?}");
        // The Sun in the sea: straight down on the Pacific with the Sun overhead it's the Sun's own white; with the Sun off to
        // one side it's the sea's blue; and on land there's no glint at all.
        let sea = place(0.0, -150.0);
        let aside = norm([sea[0] + 0.9, sea[1] - 0.2, sea[2] + 0.6]);
        let (glint, plain) = (lit(&mut looks, sea, sea, sea, 0.01, false), lit(&mut looks, sea, aside, sea, 0.01, false));
        assert!(glint.iter().all(|v| *v > 230.0) && plain[2] > plain[0] * 2.0 && plain[2] < 140.0, "{glint:?} {plain:?}");
        assert!(noon[2] < 200.0, "no glint on sand: {noon:?}");
        looks.keep();
        // The terminator's soft: from day to night over some fifteen degrees, with no step in it.
        let mut looks = Looks::take();
        let mut last = f32::MAX;
        for step in 0..60 {
            let a = (80.0 + step as f32 * 0.5).to_radians();
            let sun = norm([sea[0] * a.cos() + aside[0] * 0.0 - sea[1] * a.sin(), sea[1] * a.cos() + sea[0] * a.sin(), sea[2] * a.cos()]);
            let c = lit(&mut looks, sea, sun, sea, 0.01, false);
            let bright = c[0] + c[1] + c[2];
            assert!(bright <= last + 0.5 && last - bright < 12.0 || last == f32::MAX, "{step}: {bright} after {last}");
            last = bright;
        }
        looks.keep();
    }

    /// A set's picture of a sky like the main program's (its camera, and Earth where and as big as it has it, 11 pixels across
    /// on a set 48 tall), `w` by `h`: the frame painted at twice that and halved, as solid has it.
    fn small_sky(w: usize, h: usize, earth: bool) -> Vec<Rgb> {
        let sc = bumps::Sc::new(w, h);
        let cam = sc.cam([0.35, 1.3, -7.0], [-0.9, 1.12, 0.0], 27.0);
        pms_draw::solid::Frame::new(sc.rw, sc.rh, bumps::sky(&cam, earth.then(|| norm([-0.037, 0.143, 1.0])), 0.055)).halved(w, h)
    }

    /// Earth showing `face`, `r` looks from its middle to its limb, as a set has it (told in its colors, if it's small enough
    /// for that and `small` doesn't say otherwise): each look of a square of them, `2 * reach + 1` across, as what of the sky
    /// behind it still shows and what's added.
    fn looks_at(face: &Face, r: f32, reach: i32, small: Option<bool>) -> Vec<(f32, [f32; 3])> {
        let globe = Globe::seen(face, [0.0, 0.0, 1.0], 0.055);
        let look = globe.erad.tan() / r;
        let mut drawing = globe.drawing(look / 2.0, 2.0, true);
        if let Some(small) = small {
            drawing = drawing.told_small(small);
        }
        (-reach..=reach).flat_map(|y| (-reach..=reach).map(move |x| (x, y))).map(|(x, y)| drawing.through(norm([x as f32 * look, -y as f32 * look, 1.0]))).collect()
    }

    #[test]
    fn a_sets_small_earth_has_a_lit_side_a_dark_side_and_the_world_on_it() {
        // Eleven looks across, as the main program's is on a set at 100%: over Africa at its noon.
        let (r, reach) = (5.5f32, 6i32);
        // (What a look's told as, where all of it is Earth, to a hair.)
        let told = |face: &Face| -> Vec<Option<Rgb>> { looks_at(face, r, reach, None).into_iter().map(|(keep, add)| (keep < 0.01).then(|| add.map(|v| (v / (1.0 - keep)).round() as u8))).collect() };
        let at = |looks: &[Option<Rgb>], x: i32, y: i32| looks[((y + reach) * (2 * reach + 1) + x + reach) as usize];
        let africa = told(&Face { under: place(5.0, 20.0), sun: place(0.0, 60.0) });
        let mut seen = std::collections::HashMap::new();
        for c in africa.iter().flatten() {
            *seen.entry(*c).or_insert(0) += 1;
        }
        println!("{seen:?}");
        // Told in a set's colors, and no others: the sea, the desert and green land, each as it is, dimmer, or in the dark.
        assert!(seen.contains_key(&TINY_SEA) && seen.contains_key(&TINY_SAND) && seen.contains_key(&TINY_GREEN), "sea, desert and green: {seen:?}");
        let shades = |c: Rgb| [1.0, 0.62, 0.36].map(|k| c.map(|v| (f32::from(v) * k) as u8));
        let all: Vec<Rgb> = [TINY_SEA, TINY_SAND, TINY_GREEN, TINY_ICE].into_iter().flat_map(shades).chain([TINY_TOWN]).collect();
        assert!(seen.keys().all(|c| all.contains(c)), "{seen:?}");
        assert!(seen.values().sum::<i32>() > 60 && at(&africa, 7, 0).is_none() && at(&africa, 0, 0).is_some(), "a disc of them");
        // Its east is in the Sun (the Arabian Sea, as it is) and its west in the dark (the Atlantic, a third as bright).
        let bright = |c: Option<Rgb>| c.map_or(0, |c| c.iter().map(|v| u32::from(*v)).sum::<u32>());
        assert_eq!(at(&africa, 4, 0), Some(TINY_SEA));
        assert!(bright(at(&africa, -5, 0)) * 2 < bright(at(&africa, 4, 0)) && at(&africa, -5, 0).is_some(), "{:?}", at(&africa, -5, 0));
        // Over the south pole's ice, it's ice; and Europe's night has towns, a few.
        assert_eq!(at(&told(&Face { under: place(-85.0, 0.0), sun: place(-20.0, 0.0) }), 0, 0), Some(TINY_ICE));
        let towns = told(&Face { under: place(49.0, 6.0), sun: place(-10.0, -170.0) }).into_iter().filter(|c| *c == Some(TINY_TOWN)).count();
        assert!((1..16).contains(&towns), "{towns}");
        // `DRAWN` looks to its limb and more, it's drawn as it is everywhere else: no two looks the same color.
        let face = Face { under: place(5.0, 20.0), sun: place(0.0, 60.0) };
        let big = looks_at(&face, DRAWN + 1.0, 6, None);
        let colors: std::collections::HashSet<[u8; 3]> = big.iter().map(|(_, add)| add.map(|v| v as u8)).collect();
        assert!(colors.len() > 60, "{}", colors.len());
        // And halfway between the two sizes, half of each.
        let halfway = |small: Option<bool>| looks_at(&face, (SMALL + DRAWN) / 2.0, 0, small)[0].1;
        let (told, drawn, both) = (halfway(Some(true)), halfway(Some(false)), halfway(None));
        assert!(told != drawn && (0..3).all(|i| (both[i] - (told[i] + drawn[i]) / 2.0).abs() < 0.01), "{told:?} {drawn:?} {both:?}");
    }

    #[test]
    fn a_reading_whose_numbers_are_of_different_seconds_is_brought_to_one() {
        use super::super::tlcp::{self, Field, Known, POSITION, VELOCITY};
        // NASA's course at 1 December 2026, 12:19:00, as the telemetry would say it: each number as it is `late` seconds after
        // that, with its own stamp (the hours of the year, the first of January from 24).
        let at = utc(2026, 12, 1, 12, 19, 0);
        let (_, r, v) = COURSE[0];
        let fix = Orbit { r, v, at: at as i64 };
        let stamp = |unix: f64| 24.0 + (unix - utc(2026, 1, 1, 0, 0, 0)) / 3600.0;
        let said = |late: [f64; 6]| {
            let mut known = Known::default();
            let subs = tlcp::subscriptions(false);
            let mut raw = ([0.0; 3], [0.0; 3]);
            for (i, late) in late.into_iter().enumerate() {
                let (then_r, then_v) = carried(&fix, at + late);
                let (item, value) = if i < 3 { (POSITION[i], then_r[i]) } else { (VELOCITY[i - 3], then_v[i - 3] * 1000.0) };
                if i < 3 { raw.0[i] = then_r[i] } else { raw.1[i - 3] = then_v[i - 3] }
                let place = tlcp::ITEMS.iter().position(|known| *known == item).unwrap() + 1;
                known.take(&subs, 1, place, &[Field::Value(format!("{value}")), Field::Value(format!("{}", stamp(at + late))), Field::Value("24".into())]);
            }
            (known, raw)
        };
        let off = |a: V, b: V| dot3(plus(a, 1.0, b, -1.0), plus(a, 1.0, b, -1.0)).sqrt();
        let now = at as i64 + 30;
        let (known, _) = said([0.0; 6]);
        let one = super::super::orbit(&known, now).unwrap();
        assert!(one.at == at as i64 && off(one.r, r) < 1e-6 && off(one.v, v) < 1e-9, "all of one second: as it came");
        // Two of them a second late, and one four tenths early: within ten metres, and a centimetre a second.
        let (known, raw) = said([0.0, 1.0, 0.0, 1.0, -0.4, 0.0]);
        let mixed = super::super::orbit(&known, now).unwrap();
        println!("brought to one second: {:.1} m and {:.2} mm/s off (as it came, {:.0} m and {:.0} mm/s)", off(mixed.r, r) * 1000.0, off(mixed.v, v) * 1e6, off(raw.0, r) * 1000.0, off(raw.1, v) * 1e6);
        assert!(mixed.at == at as i64 && off(mixed.r, r) < 0.01 && off(mixed.v, v) < 1e-5, "{} {}", off(mixed.r, r), off(mixed.v, v));
        // An hour on, that's the same ground; as it came, it would be most of a degree away.
        let ground_after = |r: V, v: V| {
            let (r, v) = carried(&Orbit { r, v, at: at as i64 }, at + 3600.0);
            let g = ground(r, v, at + 3600.0);
            (g.lat, g.lon)
        };
        let (real, brought, raw) = (ground_after(r, v), ground_after(mixed.r, mixed.v), ground_after(raw.0, raw.1));
        println!("an hour on: {:.4} degrees off brought to one second, {:.2} as it came", apart(real, brought), apart(real, raw));
        assert!(apart(real, brought) < 0.01 && apart(real, raw) > 0.3);
        // Numbers a long way apart in time aren't a reading; nor are five of the six.
        assert!(super::super::orbit(&said([0.0, 9.0, 0.0, 0.0, 0.0, 0.0]).0, now).is_none());
        let mut five = Known::default();
        five.take(&tlcp::subscriptions(false), 1, 6, &[Field::Value("6800".into()), Field::Value(format!("{}", stamp(at))), Field::Value("24".into())]);
        assert!(super::super::orbit(&five, now).is_none());
    }

    #[test]
    fn a_sets_small_earth_is_lit_from_where_the_sun_is() {
        // A sky like the main program's on a set 64 by 48: Earth is the pixels that aren't the bare sky's.
        let (w, h) = (64usize, 48usize);
        let bare = small_sky(w, h, false);
        // A moment the Sun's to the east of the ground under the made-up station, low: the day's edge is under it.
        let moment = when_at_the_edge();
        assert!(moment > 0, "the day's edge goes under it sixteen times a day");
        let half = at(moment, || small_sky(w, h, true));
        let on: Vec<(usize, usize)> = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).filter(|(x, y)| half[y * w + x] != bare[y * w + x]).collect();
        let (left, right) = (on.iter().map(|p| p.0).min().unwrap(), on.iter().map(|p| p.0).max().unwrap());
        let (top, foot) = (on.iter().map(|p| p.1).min().unwrap(), on.iter().map(|p| p.1).max().unwrap());
        println!("Earth on a set 64 by 48: {} pixels, {} across and {} down", on.len(), right - left + 1, foot - top + 1);
        assert!((10..=13).contains(&(right - left + 1)) && (10..=13).contains(&(foot - top + 1)) && on.len() > 70, "a handful of pixels: eleven across");
        // Half an Earth: lit on its east, which is the right of the picture, its night on its west.
        let middle = (left + right) as f32 / 2.0;
        let bright = |px: &[Rgb], east: bool| on.iter().filter(|p| if east { p.0 as f32 > middle + 1.0 } else { (p.0 as f32) < middle - 1.0 }).map(|p| px[p.1 * w + p.0].iter().map(|v| u32::from(*v)).sum::<u32>()).sum::<u32>();
        assert!(2 * bright(&half, true) > 3 * bright(&half, false), "{} {}", bright(&half, true), bright(&half, false));
        // Half a turn of the station later it's the other way about.
        let other = at(moment + 46 * 60_000, || small_sky(w, h, true));
        assert!(2 * bright(&other, false) > 3 * bright(&other, true), "{} {}", bright(&other, false), bright(&other, true));
        // Its disc is where it was, and nothing else of the picture is Earth's.
        assert!((0..h).flat_map(|y| (0..w).map(move |x| (x, y))).filter(|(x, y)| half[y * w + x] != other[y * w + x]).all(|p| on.contains(&p)));
    }

    #[test]
    fn north_is_up_and_east_is_right_through_any_camera() {
        // Over the Gulf of Guinea (0, 0): Europe's above, the Americas to the left, India to the right.
        let face = Face { under: place(0.0, 0.0), sun: place(0.0, 0.0) };
        for (e, up, right) in [([0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]), ([0.0, -1.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]), ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, -1.0])] {
            let g = Globe::seen(&face, e, 0.3);
            let toward_us = e.map(|x: f32| -x);
            assert!(dot(g.turned(toward_us), place(0.0, 0.0)) > 0.999, "the point under the station faces us");
            let tilted = |a: V3, b: V3| norm([a[0] + b[0], a[1] + b[1], a[2] + b[2]]);
            assert!(dot(g.turned(tilted(toward_us, up)), place(45.0, 0.0)) > 0.999, "north is up: {e:?}");
            assert!(dot(g.turned(tilted(toward_us, right)), place(0.0, 45.0)) > 0.999, "east is to the right: {e:?}");
        }
        // Straight at it, as near as the station: the look at its middle meets the ground under the station, and its limb is
        // where its size says.
        let g = Globe::seen(&Face { under: place(23.0, 12.0), sun: place(23.0, 12.0) }, [0.0, 0.0, 1.0], 1.2);
        let mut d = g.drawing(0.001, 1.0, false);
        let (keep, c) = d.through([0.0, 0.0, 1.0]);
        assert!(keep == 0.0 && c[0] > 150.0 && c[0] > c[2], "the Sahara at noon: {c:?}");
        let mut off = |a: f32| d.through([a.sin(), 0.0, a.cos()]).0;
        assert!(off(1.19) == 0.0 && off(1.3) == 1.0 && off(1.205) > 0.0 && off(1.205) < 1.0, "its limb, and the air past it");
    }

    fn write_png(path: &std::path::Path, w: usize, h: usize, rgb: &[u8]) {
        let file = std::fs::File::create(path).unwrap();
        let mut e = png::Encoder::new(file, w as u32, h as u32);
        e.set_color(png::ColorType::Rgb);
        e.write_header().unwrap().write_image_data(rgb).unwrap();
    }

    /// A picture: its pixels (R, G, B), its width and its height.
    type Pic = (Vec<[u8; 3]>, usize, usize);

    fn rgb(bgra: &[u8], w: usize) -> Pic {
        (bgra.chunks(4).map(|p| [p[2], p[1], p[0]]).collect(), w, bgra.len() / 4 / w)
    }

    /// `k` times as big, each pixel a square.
    fn bigger((px, w, h): &Pic, k: usize) -> Pic {
        ((0..h * k).flat_map(|y| (0..w * k).map(move |x| (x, y))).map(|(x, y)| px[(y / k) * w + x / k]).collect(), w * k, h * k)
    }

    /// A part of it.
    fn cut((px, w, _): &Pic, (x, y, cw, ch): (usize, usize, usize, usize)) -> Pic {
        ((0..ch).flat_map(|j| (0..cw).map(move |i| (i, j))).map(|(i, j)| px[(y + j) * w + x + i]).collect(), cw, ch)
    }

    /// Made `ow` by `oh`, each pixel the average of what it covers.
    fn sized((px, w, h): &Pic, ow: usize, oh: usize) -> Pic {
        let (kx, ky) = (*w as f32 / ow as f32, *h as f32 / oh as f32);
        let mut out = Vec::with_capacity(ow * oh);
        for j in 0..oh {
            for i in 0..ow {
                let (x0, y0) = (i as f32 * kx, j as f32 * ky);
                let (mut sum, mut n) = ([0f32; 3], 0f32);
                for yy in y0.floor() as usize..((y0 + ky).ceil() as usize).min(*h) {
                    for xx in x0.floor() as usize..((x0 + kx).ceil() as usize).min(*w) {
                        let a = (((xx + 1) as f32).min(x0 + kx) - (xx as f32).max(x0)).max(0.0) * (((yy + 1) as f32).min(y0 + ky).min(*h as f32) - (yy as f32).max(y0)).max(0.0);
                        let c = px[yy * w + xx];
                        (0..3).for_each(|i| sum[i] += f32::from(c[i]) * a);
                        n += a;
                    }
                }
                out.push(sum.map(|v| (v / n.max(1e-6)).round() as u8));
            }
        }
        (out, ow, oh)
    }

    /// Side by side, their tops level, on dark grey.
    fn beside(parts: &[Pic]) -> Pic {
        let gap = 6;
        let (w, h) = (parts.iter().map(|p| p.1).sum::<usize>() + gap * parts.len().saturating_sub(1), parts.iter().map(|p| p.2).max().unwrap_or(0));
        let mut px = vec![[30u8; 3]; w * h];
        let mut x0 = 0;
        for (p, pw, ph) in parts {
            for y in 0..*ph {
                px[y * w + x0..y * w + x0 + pw].copy_from_slice(&p[y * pw..(y + 1) * pw]);
            }
            x0 += pw + gap;
        }
        (px, w, h)
    }

    /// One under another, on dark grey, into a PNG.
    fn stacked(path: &std::path::Path, parts: &[Pic]) {
        let gap = 6;
        let w = parts.iter().map(|p| p.1).max().unwrap_or(1) + 2 * gap;
        let h = parts.iter().map(|p| p.2 + gap).sum::<usize>() + gap;
        let mut out = vec![30u8; w * h * 3];
        let mut y0 = gap;
        for (px, pw, ph) in parts {
            let x0 = (w - pw) / 2;
            for y in 0..*ph {
                for x in 0..*pw {
                    out[((y0 + y) * w + x0 + x) * 3..][..3].copy_from_slice(&px[y * pw + x]);
                }
            }
            y0 += ph + gap;
        }
        write_png(path, w, h, &out);
    }

    /// A set's little Earth as it was before it was the real one (look.rs's, as it stood): for a picture of the two side by side.
    fn tiny_as_it_was(x: f32, y: f32, turn: f32, phase: f32) -> Option<Rgb> {
        let r2 = x * x + y * y;
        if r2 > 1.0 {
            return None;
        }
        let z = (1.0 - r2).sqrt();
        let (lon, lat) = (x.atan2(z) + turn, y.clamp(-1.0, 1.0).asin());
        let land = (3.0 * lon).sin() * (2.0 * lat).cos() + 0.7 * (5.0 * lon + 1.3).sin() * (3.0 * lat + 0.4).sin() > 0.45;
        let col: Rgb = if lat.abs() > 1.1 { [226, 232, 240] } else if land { [60, 150, 80] } else { [40, 96, 200] };
        let lit = x * phase.sin() + z * phase.cos();
        let shade = |k: f32| col.map(|v| (f32::from(v) * k) as u8);
        Some(if lit < -0.12 { shade(0.36) } else if lit < 0.12 { shade(0.62) } else { col })
    }

    /// A feed's screen (BGRA, 640 by 480) through the broadcast signal as it's usually set, as a TV shows it: 640 by 480.
    fn through_signal(screen: &[u8]) -> Pic {
        use crate::feed::{FEED_H, FEED_W, Rect, SCREEN_H, SCREEN_W};
        let mut s = crate::feed::signal::Signal::new();
        s.encode(screen, &[Rect::new(0, 0, SCREEN_W, SCREEN_H)]);
        sized(&rgb(&s.raster()[..FEED_W * FEED_H * 4], FEED_W), SCREEN_W, SCREEN_H)
    }

    /// A bump's frame as the feed draws it, 640 by 480 (BGRA): by the processor, or by `gpu`.
    fn feed_frame(kind: bumps::Kind, f: usize, gpu: &mut Option<Box<super::super::gpu::Renderer>>) -> Vec<u8> {
        let px = super::super::gpu::drawing_with(gpu, || super::super::fine::drawing(Some((85, 48)), || bumps::graphics_within(80, || bumps::picture(kind, f, 640, 480, 0.4))));
        px.iter().flat_map(|c| [c[2], c[1], c[0], 255]).collect()
    }

    /// For looking at, into `PMS_PREVIEW_OUT` (`PMS_EARTH_ONLY` picks): `earth-globe`, the globe alone at several faces and
    /// hours; `earth-edges`, it over the date line and over each pole; `earth-photo`, it beside a photograph of the real
    /// one at the same moment from the same side (DSCOVR's EPIC camera, a million miles sunward, from
    /// the folder `PMS_EARTH_REFS` names, if it's set); `earth-set`, a set's small one at the sizes the main program's sky has it, as
    /// it's told in a set's colors, as it would be drawn like everywhere else, and as a set's little Earth was; `earth-bump`,
    /// `earth-orbit` and `earth-main`, it in a bump's sky far off, under the station, and in the main program's sky,
    /// each on the card through the signal (half as big, and a part of it as it is) over the set's; `earth-twins`, a part
    /// of an orbit shot as the processor draws it beside the graphics card's.
    #[test]
    #[ignore = "writes pictures somewhere to look at"]
    fn earth_previews() {
        let Some(out) = std::env::var_os("PMS_PREVIEW_OUT").map(std::path::PathBuf::from) else { return };
        let only = std::env::var("PMS_EARTH_ONLY").unwrap_or_default();
        let wanted = |name: &str| only.is_empty() || only.split(',').any(|o| o == name);
        // With clouds, if `PMS_CLOUDS_GRAY` is a picture of them (1440 by 576, a byte a texel, as clouds.rs fetches it).
        if let Some(gray) = std::env::var_os("PMS_CLOUDS_GRAY").and_then(|p| std::fs::read(p).ok()) {
            let rgb: Vec<u8> = gray.iter().flat_map(|v| [*v; 3]).collect();
            super::super::clouds::set(super::super::clouds::of_picture(&rgb, 1440, 576).ok());
        }
        if wanted("photo")
            && let Some(refs) = std::env::var_os("PMS_EARTH_REFS").map(std::path::PathBuf::from)
        {
            // EPIC's picture of 21 June 2025, 10:30:12 UTC, the camera over 18.28 north, 17.69 east.
            let file = std::fs::File::open(refs.join("epic_1b_20250621103501.png")).unwrap();
            let mut reader = png::Decoder::new(std::io::BufReader::new(file)).read_info().unwrap();
            let mut buffer = vec![0u8; reader.output_buffer_size().unwrap()];
            let info = reader.next_frame(&mut buffer).unwrap();
            let n = info.color_type.samples();
            let photo: Pic = (buffer[..info.width as usize * info.height as usize * n].chunks(n).map(|p| [p[0], p[1], p[2]]).collect(), info.width as usize, info.height as usize);
            let photo = sized(&photo, 236, 236);
            let moment = utc(2025, 6, 21, 10, 30, 12);
            let face = Face { under: place(18.281_25, 17.687_988), sun: sun(moment).map(|x| x as f32) };
            // As far off as the camera: the Earth's a quarter of a degree from its middle to its limb. Its disc fills four
            // fifths of EPIC's picture.
            let globe = Globe::seen(&face, [0.0, 0.0, 1.0], 0.01);
            let size = 236usize;
            let k = 0.01 / (size as f32 * 0.405);
            let mut drawing = globe.drawing(k, 1.0, false);
            let mut mine = vec![[0u8; 3]; size * size];
            for y in 0..size {
                for x in 0..size {
                    let d = norm([(x as f32 + 0.5 - size as f32 / 2.0) * k, (size as f32 / 2.0 - y as f32 - 0.5) * k, 1.0]);
                    mine[y * size + x] = drawing.over([0.0; 3], d).map(|v| v.clamp(0.0, 255.0) as u8);
                }
            }
            stacked(&out.join("earth-photo.png"), &[beside(&[(mine, size, size), photo])]);
        }
        if wanted("bump") || wanted("orbit") {
            let mut gpu = pms_draw::straight::warp().ok().map(|warp| Box::new(super::super::gpu::renderer_on(warp)));
            // Which picture it's for, the bump and its frame, where the station is and whether it's day there, and where the
            // part shown as it is starts.
            type Shot = (&'static str, bumps::Kind, usize, (f64, f64), bool, (usize, usize));
            let shots: [Shot; 6] = [
                ("bump", bumps::Kind::Squash, 8, (20.0, 15.0), true, (0, 60)),
                ("bump", bumps::Kind::Squash, 40, (38.0, -95.0), false, (0, 60)),
                ("orbit", bumps::Kind::Orbit, 40, (25.0, 15.0), true, (160, 240)),
                ("orbit", bumps::Kind::Spacewalk, 20, (5.0, 100.0), true, (160, 240)),
                ("orbit", bumps::Kind::Orbit, 62, (36.0, 0.0), false, (160, 240)),
                ("orbit", bumps::Kind::Spacewalk, 110, (30.0, -100.0), true, (160, 240)),
            ];
            for name in ["bump", "orbit"].into_iter().filter(|n| wanted(n)) {
                let mut rows = Vec::new();
                for (_, kind, f, over, day, crop) in shots.iter().filter(|s| s.0 == name) {
                    let moment = when_over(over.0, over.1, *day);
                    let card = at(moment, || through_signal(&feed_frame(*kind, *f, &mut gpu)));
                    let set = at(moment, || bumps::picture(*kind, *f, 85, 48, 0.4));
                    rows.push(beside(&[sized(&card, 320, 240), cut(&card, (crop.0, crop.1, 160, 240))]));
                    if name == "orbit" {
                        let big = at(moment, || bumps::picture(*kind, *f, 170, 96, 0.4));
                        rows.push(beside(&[bigger(&(set, 85, 48), 3), bigger(&(big, 170, 96), 1)]));
                    } else {
                        rows.push(bigger(&(set, 85, 48), 4));
                    }
                }
                stacked(&out.join(format!("earth-{name}.png")), &rows);
            }
            // The processor's beside the graphics card's, as they are: the same moment, the same frame.
            if wanted("orbit") {
                let moment = when_over(25.0, 15.0, true);
                let (cpu, card) = at(moment, || (feed_frame(bumps::Kind::Orbit, 40, &mut None), feed_frame(bumps::Kind::Orbit, 40, &mut gpu)));
                stacked(&out.join("earth-twins.png"), &[beside(&[cut(&rgb(&cpu, 640), (200, 240, 240, 240)), cut(&rgb(&card, 640), (200, 240, 240, 240))])]);
            }
        }
        if wanted("main") {
            // The main program as it is now, Earth in its sky: on the card through the signal (half as big, and the part with
            // Earth in it as it is), over a set's at 100% and at 200% (three times and twice as big).
            let scene = look::Scene::default();
            let mut rows = Vec::new();
            for (over, day) in [((20.0, 15.0), true), ((35.0, -100.0), false), ((30.0, 110.0), true)] {
                let moment = when_over(over.0, over.1, day);
                let card = at(moment, || {
                    let mut f = Feeder::new();
                    f.draw(&Moment::Main(Box::new(scene.clone()), 0));
                    through_signal(f.pixels())
                });
                rows.push(beside(&[sized(&card, 320, 240), cut(&card, (330, 0, 160, 240))]));
                let sets = [(64usize, 48usize, 3usize), (128, 96, 2)].map(|(w, h, k)| at(moment, || bigger(&rgb(&look::tests::drawn(&scene, w, h), w), k)));
                rows.push(beside(&sets));
            }
            stacked(&out.join("earth-main.png"), &rows);
        }
        if wanted("ringtwins") {
            // A bump's sky with Ringworld in it, the processor's over the graphics card's, half as big; and the part with the ring
            // in it as it is, the processor's beside the card's.
            let mut gpu = pms_draw::straight::warp().ok().map(|warp| Box::new(super::super::gpu::renderer_on(warp)));
            let moment = when_over(32.0, -72.0, true);
            let (cpu, card) = at(moment, || (feed_frame(bumps::Kind::Squash, 8, &mut None), feed_frame(bumps::Kind::Squash, 8, &mut gpu)));
            let (cpu, card) = (rgb(&cpu, 640), rgb(&card, 640));
            let crop = std::env::var("PMS_RING_CROP").ok().and_then(|s| s.split(',').map(|v| v.parse().ok()).collect::<Option<Vec<usize>>>()).unwrap_or(vec![0, 0, 240, 240]);
            let crop = (crop[0], crop[1], crop[2], crop[3]);
            stacked(&out.join("ring-twins.png"), &[beside(&[sized(&cpu, 240, 180), sized(&card, 240, 180)]), beside(&[cut(&cpu, crop), cut(&card, crop)])]);
        }
        if wanted("ringmain") {
            // The same, with Ringworld in its sky: the station over the Atlantic by day (the ring a third of the way round), over
            // Illinois by day (face on), and over the Gulf of Guinea (edge on, over the limb).
            let scene = look::Scene::default();
            let mut rows = Vec::new();
            for (over, day) in [((30.0, -40.0), true), ((40.0, -89.0), true), ((5.0, -5.0), true)] {
                let moment = when_over(over.0, over.1, day);
                let card = at(moment, || {
                    let mut f = Feeder::new();
                    f.draw(&Moment::Main(Box::new(scene.clone()), 0));
                    through_signal(f.pixels())
                });
                rows.push(beside(&[sized(&card, 320, 240), cut(&card, (330, 0, 160, 240))]));
                let sets = [(64usize, 48usize, 3usize), (128, 96, 2)].map(|(w, h, k)| at(moment, || bigger(&rgb(&look::tests::drawn(&scene, w, h), w), k)));
                rows.push(beside(&sets));
            }
            stacked(&out.join("ring-main.png"), &rows);
        }
        if wanted("globe") {
            // Where the station is, and where the Sun.
            let faces = [
                ("the Pacific's glint", (10.0, -140.0), (5.0, -120.0)),
                ("Africa and Europe at noon", (18.0, 18.0), (20.0, 25.0)),
                ("the Americas, the day's edge", (15.0, -80.0), (-15.0, -20.0)),
                ("Asia, evening", (30.0, 100.0), (0.0, 40.0)),
                ("Europe at night", (47.0, 10.0), (-20.0, -170.0)),
                ("the Far East at night", (30.0, 125.0), (-20.0, -40.0)),
            ];
            let globes: Vec<Pic> = faces.iter().map(|(_, under, sun)| rgb(&portrait(&Face { under: place(under.0, under.1), sun: place(sun.0, sun.1) }, 236, 0.35), 236)).collect();
            let rows: Vec<Pic> = globes.chunks(2).map(beside).collect();
            stacked(&out.join("earth-globe.png"), &rows);
        }
        if wanted("edges") {
            // Where a map laid on badly would show it: the date line (the Bering Strait, and the Pacific south of it), and the
            // two poles, each at its midsummer noon.
            let faces = [((64.0, -172.0), (23.0, -172.0)), ((-17.0, 179.0), (0.0, 170.0)), ((88.0, 0.0), (23.4, 0.0)), ((-88.0, 0.0), (-23.4, 0.0))];
            let globes: Vec<Pic> = faces.iter().map(|(under, sun)| rgb(&portrait(&Face { under: place(under.0, under.1), sun: place(sun.0, sun.1) }, 236, 0.35), 236)).collect();
            let rows: Vec<Pic> = globes.chunks(2).map(beside).collect();
            stacked(&out.join("earth-edges.png"), &rows);
        }
        if wanted("ring") {
            // Ringworld over Illinois, the Sun over the Atlantic (Illinois's morning): with Illinois facing us, a third of the way round, at the limb, and
            // on the far side; each near (Earth a sixth of a radian from its middle to its limb), as the main program's sky has
            // it on the card (45 pixels across, twice as big), and on a set (12 pixels across, five times as big).
            let sun_at = place(10.0, -60.0);
            let unders = [(40.0, -89.2), (30.0, -40.0), (10.0, -5.0), (-40.0, 90.8), (60.0, -170.0)];
            let shot = |face: &Face, erad: f32, size: usize, k: f32, set: bool| -> Pic {
                let globe = Globe::seen(face, [0.0, 0.0, 1.0], erad);
                let each = if set { 2.0 } else { 1.0 };
                let mut drawing = globe.drawing(k / each, each, set);
                let px = (0..size * size)
                    .map(|at| {
                        let d = [((at % size) as f32 + 0.5 - size as f32 / 2.0) * k, (size as f32 / 2.0 - (at / size) as f32 - 0.5) * k, 1.0];
                        let (keep, add) = drawing.toward(d);
                        std::array::from_fn(|i| ([4.0, 6.0, 16.0][i] * keep + add[i] + 0.5).clamp(0.0, 255.0) as u8)
                    })
                    .collect();
                (px, size, size)
            };
            let rows: Vec<Pic> = unders
                .iter()
                .map(|under| {
                    let face = Face { under: place(under.0, under.1), sun: sun_at };
                    let near = shot(&face, 0.17, 160, 0.17f32.tan() * 3.6 / 80.0, false);
                    let card = shot(&face, 0.055, 95, 0.055f32.tan() / 22.5, false);
                    let set = shot(&face, 0.055, 30, 0.055f32.tan() / 6.0, true);
                    beside(&[near, bigger(&card, 2), bigger(&set, 4)])
                })
                .collect();
            stacked(&out.join("ring-globe.png"), &rows);
            // Close: a part of it a third of the way round, by morning and by evening there, twice as big.
            let close: Vec<Pic> = [place(10.0, -40.0), place(15.0, -150.0)]
                .iter()
                .map(|sun| {
                    let big = shot(&Face { under: place(30.0, -40.0), sun: *sun }, 0.17, 600, 0.17f32.tan() * 3.6 / 300.0, false);
                    bigger(&cut(&big, (110, 120, 240, 200)), 2)
                })
                .collect();
            stacked(&out.join("ring-close.png"), &close);
        }
        if wanted("set") {
            let moments = [((10.0, 20.0), (0.0, 40.0)), ((40.0, -90.0), (0.0, -20.0)), ((48.0, 8.0), (-15.0, 170.0)), ((-50.0, 30.0), (-20.0, 60.0)), ((0.0, -150.0), (10.0, -120.0)), ((30.0, 105.0), (10.0, 80.0))];
            // Six faces of it (Africa by day, America at the day's edge, Europe by night, the south, the Pacific, Asia), at the
            // three sizes the main program's has on a set (48, 64 and 96 pixels tall: 11, 15 and 22 pixels across): a row as
            // it's told in a set's colors, over a row as it would be drawn like everywhere else.
            let mut rows = Vec::new();
            for (r, k) in [(5.5f32, 5usize), (7.3, 4), (11.0, 3)] {
                let reach = r.ceil() as i32 + 1;
                let n = (2 * reach + 1) as usize;
                for small in [true, false] {
                    let row: Vec<Pic> = moments
                        .iter()
                        .map(|(under, sun)| {
                            let looks = looks_at(&Face { under: place(under.0, under.1), sun: place(sun.0, sun.1) }, r, reach, Some(small));
                            bigger(&(looks.iter().map(|(keep, add)| std::array::from_fn(|i| ([4.0, 6.0, 16.0][i] * keep + add[i] + 0.5).clamp(0.0, 255.0) as u8)).collect(), n, n), k)
                        })
                        .collect();
                    rows.push(beside(&row));
                }
            }
            // And as a set's little Earth was before it was the real one, at its two sizes.
            for s in [1usize, 2] {
                let (r, n) = (4.06 * s as f32, 9 * s + 1);
                let was: Vec<Pic> = (0..moments.len())
                    .map(|i| {
                        let px = (0..n * n).map(|at| tiny_as_it_was(((at % n) as f32 + 0.5 - n as f32 / 2.0) / r, ((at / n) as f32 + 0.5 - n as f32 / 2.0) / r, i as f32 * 1.1, [0.2, 1.2, 2.6, 0.6, 0.0, 0.9][i]).unwrap_or([4, 6, 16])).collect();
                        bigger(&(px, n, n), if s == 1 { 7 } else { 4 })
                    })
                    .collect();
                rows.push(beside(&was));
            }
            stacked(&out.join("earth-set.png"), &rows);
        }
    }

    /// What a picture with Earth in it costs the thread that draws it, in its own cycles (`QueryThreadCycleTime`), the best of three
    /// runs: a set's bumps with a sky (Earth far off, and close under the station) beside one with none, the main program's sky
    /// with Earth in it and without, and the bumps on the Media Pimper's feed, by the processor and by the graphics card (this
    /// PC's, through a surface made for the test; WARP where there's none). Built optimized: `cargo test --release -p pms --lib -- --ignored what_earth_costs --nocapture --test-threads=1`.
    #[test]
    #[ignore = "measures"]
    fn what_earth_costs() {
        use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX};
        use windows::Win32::System::Threading::GetCurrentProcess;
        let cycles = super::super::gpu::cycles;
        // The least of three runs, each saying what a picture cost it, in M cycles.
        let best = |run: &mut dyn FnMut() -> f64| (0..3).map(|_| run()).fold(f64::MAX, f64::min);
        // What the process holds, in KB: its own (private bytes), and what of everything it's touched is in memory (its working
        // set, the maps' pages among it: they're the exe's own, read where they lie, and nobody's private bytes).
        let held = || {
            let mut c = PROCESS_MEMORY_COUNTERS_EX { cb: size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32, ..Default::default() };
            let _ = unsafe { GetProcessMemoryInfo(GetCurrentProcess(), (&raw mut c).cast::<PROCESS_MEMORY_COUNTERS>(), c.cb) };
            (c.PrivateUsage as f64 / 1024.0, c.WorkingSetSize as f64 / 1024.0)
        };
        // Earth's own drawing, before anything else has touched the maps: a set's orbit shot (170 by 96 looks of it), then the
        // feed's by the processor (640 by 480). The first time (the maps' pages read in, the blocks' room made), and again.
        let globe = Globe::seen(&face(), norm([0.1, -0.9, 0.45]), 0.95);
        for (what, w, h, quick) in [("a set's looks at Earth close under the station", 170usize, 96usize, true), ("the feed's, by the processor", 640, 480, false)] {
            let was = held();
            let px = 0.93 / h as f32;
            let looked = || {
                let c = cycles();
                let mut drawing = globe.drawing(px / 2.0, 2.0, quick);
                let (mut met, mut missed) = (0u64, 0u64);
                for y in 0..h {
                    for x in 0..w {
                        let d = norm([(x as f32 - w as f32 / 2.0) * px, (h as f32 / 2.0 - y as f32) * px - 0.1, 1.0]);
                        if drawing.through(d).0 < 1.0 { met += 1 } else { missed += 1 }
                    }
                }
                ((cycles() - c) as f64 / met.max(1) as f64, met, missed)
            };
            let (first, met, missed) = looked();
            let now = held();
            let again = (0..5).map(|_| looked().0).fold(f64::MAX, f64::min);
            println!("{what}: {again:.0} cycles a look that meets it ({met} of {}; {first:.0} the first time), {:+.0} KB of private bytes, {:+.0} KB of working set", met + missed, now.0 - was.0, now.1 - was.1);
        }
        let kinds = [("squash (Earth far off)", bumps::Kind::Squash), ("spacewalk (in orbit)", bumps::Kind::Spacewalk), ("orbit (in orbit)", bumps::Kind::Orbit), ("tumble (no sky)", bumps::Kind::Tumble)];
        for (name, kind) in kinds {
            for (w, h) in [(85, 48), (170, 96)] {
                let per = best(&mut || {
                    let c = cycles();
                    let mut n = 0;
                    for f in (0..kind.frames()).step_by(3) {
                        std::hint::black_box(bumps::picture(kind, f, w, h, 0.4));
                        n += 1;
                    }
                    (cycles() - c) as f64 / 1e6 / f64::from(n)
                });
                println!("a set {w}x{h}, {name:24} {per:7.3} M cycles a picture");
            }
        }
        // The main program's sky (its camera, and Earth where and as big as it has it), on a set and on the feed by the
        // processor: with Earth in it, and without. (The skater keeps a set's for eight seconds.)
        for (what, w, h, fine) in [("a set 64x48", 64usize, 48usize, false), ("a set 128x96", 128, 96, false), ("the feed by the processor", 640, 480, true)] {
            use pms_draw::solid::Background;
            let sc = bumps::Sc::new(w, h);
            let cam = sc.cam([0.35, 1.3, -7.0], [-0.9, 1.12, 0.0], 27.0);
            let per = |earth: bool| {
                best(&mut || {
                    let c = cycles();
                    for _ in 0..20 {
                        let sky = || bumps::sky(&cam, earth.then(|| norm([-0.037, 0.143, 1.0])), 0.055);
                        let paint = if fine { super::super::fine::drawing(None, sky) } else { sky() };
                        let mut out = Vec::with_capacity(sc.rw * sc.rh);
                        paint.fill(sc.rw, sc.rh, &mut out);
                        std::hint::black_box(out);
                    }
                    (cycles() - c) as f64 / 1e6 / 20.0
                })
            };
            let (with, without) = (per(true), per(false));
            println!("{what}, the main program's sky: {with:7.3} M cycles with Earth in it, {without:7.3} without");
        }
        // The feed: by the processor, then by the graphics card.
        let surface = pms_draw::straight::Straight::new(720, 480).ok();
        let hardware = surface.as_ref().and_then(|_| pms_draw::straight::held());
        let device = hardware.clone().or_else(|| pms_draw::straight::warp().ok());
        println!("graphics card: {}", if hardware.is_some() { "this PC's" } else { "WARP" });
        let now = Now { online: true, ..Now::default() };
        for (label, dev) in [("the processor", None), ("the graphics card", device.clone())] {
            pms_draw::gpu::give(dev.clone());
            for (name, kind) in kinds {
                let recipe = Arc::new(tests_recipe(Due::Bump(kind), &now));
                let per = best(&mut || {
                    let mut f = Feeder::new();
                    if dev.is_some() {
                        assert!(f.warm(), "the graphics card's ready");
                    }
                    // The first few, as its letters and what it draws on are made, aren't counted.
                    for i in 0..3 {
                        f.draw(&Moment::Bump { serial: 1, recipe: recipe.clone(), ms: i * 67, set: (85, 48) });
                    }
                    let c = cycles();
                    let drawn = (2..kind.frames() as i64 / 2).filter(|i| f.draw(&Moment::Bump { serial: 1, recipe: recipe.clone(), ms: i * 133, set: (85, 48) }).is_some()).count();
                    (cycles() - c) as f64 / 1e6 / drawn.max(1) as f64
                });
                println!("the feed by {label:18} {name:24} {per:7.3} M cycles a picture");
            }
        }
        pms_draw::gpu::give(None);
        drop(surface);
    }
}
