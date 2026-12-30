//! What's set by hand of PTV's world, in files of its own (`assets/skate/`) rather than in its code: compiled into the program; in a
//! test read from the file each time the test's run, so that a change to one shows without building anything again (`cargo xtask
//! look`). What the graphics card's twins of the textures need of it is handed to their shaders as constants (`hlsl`).

use pms_draw::solid::{Rgb, V3};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use std::sync::OnceLock;

/// The city's (`assets/skate/city.toml`, which says what each is).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct City {
    pub(super) layout: Layout,
    #[serde(rename = "cluster")]
    pub(super) clusters: Vec<Cluster>,
    #[serde(rename = "supertall")]
    pub(super) supertalls: Vec<Supertall>,
    #[serde(rename = "style")]
    pub(super) styles: Vec<Style>,
    pub(super) glass: Glass,
    pub(super) districts: Districts,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Layout {
    pub(super) near: f32,
    pub(super) far: f32,
    pub(super) widest: f32,
    pub(super) boxes_from: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Cluster {
    pub(super) at: [f32; 2],
    pub(super) reach: f32,
    pub(super) peak: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Supertall {
    pub(super) at: [f32; 2],
    pub(super) high: f32,
    pub(super) style: u8,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Style {
    pub(super) name: String,
    pub(super) wall: Rgb,
    pub(super) glass: Rgb,
    pub(super) floor: f32,
    pub(super) bay: f32,
    pub(super) across: f32,
    pub(super) up: f32,
    pub(super) glow: Rgb,
    pub(super) mirror: f32,
    #[serde(default)]
    pub(super) metal: f32,
    #[serde(default)]
    pub(super) tints: Vec<[f32; 3]>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Glass {
    pub(super) tilt: f32,
    pub(super) brushed: f32,
    pub(super) sheen: f32,
    pub(super) glare: f32,
    pub(super) canyon: f32,
    pub(super) cell: f32,
    pub(super) shade_from: f32,
    pub(super) seen_in: [f32; 3],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Districts {
    pub(super) west: f32,
    pub(super) east: f32,
    pub(super) western: [u8; 4],
    pub(super) middle: [u8; 4],
    pub(super) eastern: [u8; 4],
}

/// How many styles the city's code knows by number (city.rs's `SETTLERS`, `GLASS`, `SHEDS`, `HOMES`).
pub(super) const STYLES: usize = 8;

impl Wrong for City {
    fn wrong(&self) -> Option<String> {
        let styles = self.styles.len();
        if styles != STYLES {
            return Some(format!("{styles} styles, not {STYLES}"));
        }
        if let Some(s) = self.styles.iter().find(|s| !s.tints.is_empty() && s.tints.len() != 4) {
            return Some(format!("{}: {} tints, not none or 4", s.name, s.tints.len()));
        }
        let d = &self.districts;
        if self.supertalls.iter().map(|s| s.style).chain(d.western).chain(d.middle).chain(d.eastern).any(|s| usize::from(s) >= STYLES) {
            return Some(format!("a style past the {STYLES}"));
        }
        if self.glass.cell <= 0.0 || self.glass.brushed <= 0.0 {
            return Some("a cell or a brushing of nothing".into());
        }
        // What's built is laid out row by row out to `far` and `widest`: bounded, or a file could ask for more than the PC has.
        let l = &self.layout;
        if l.near < 0.0 || l.near >= l.far || l.far > 30_000.0 || l.widest <= 0.0 || l.widest > 30_000.0 {
            return Some("the city ending before it begins, or going on past 30 km".into());
        }
        if self.clusters.len() > 64 || self.supertalls.len() > 64 || self.clusters.iter().any(|c| c.reach <= 0.0) {
            return Some("more than 64 clusters or supertalls, or a cluster of no size".into());
        }
        if let Some(s) = self.styles.iter().find(|s| s.floor <= 0.0 || s.bay <= 0.0) {
            return Some(format!("{}: a floor or a bay of no size", s.name));
        }
        None
    }
}

impl City {
    /// The four styles to pick from for the buildings round one at `x` (west to east).
    pub(super) fn district(&self, x: f32) -> &[u8; 4] {
        let d = &self.districts;
        if x < d.west {
            &d.western
        } else if x < d.east {
            &d.middle
        } else {
            &d.eastern
        }
    }

    /// The constants the shaders' twins of the city's textures take from it (`skate.hlsl`'s `skate_city_*`).
    pub(crate) fn hlsl(&self) -> String {
        let f = |v: f32| format!("{v:?}");
        let rgb = |c: Rgb| format!("float3({}, {}, {})", c[0], c[1], c[2]);
        let list = |name: &str, kind: &str, all: Vec<String>| format!("static const {kind} {name}[{}] = {{ {} }};\n", all.len(), all.join(", "));
        let s = &self.styles;
        let mut out = String::from("// The city's, from assets/skate/city.toml (skate/data.rs).\n");
        out += &list("SKATE_CITY_WALL", "float3", s.iter().map(|s| rgb(s.wall)).collect());
        out += &list("SKATE_CITY_GLASS", "float3", s.iter().map(|s| rgb(s.glass)).collect());
        out += &list("SKATE_CITY_GLOW", "float3", s.iter().map(|s| rgb(s.glow)).collect());
        out += &list("SKATE_CITY_GRID", "float4", s.iter().map(|s| format!("float4({}, {}, {}, {})", f(s.floor), f(s.bay), f(s.across), f(s.up))).collect());
        out += &list("SKATE_CITY_MIRROR", "float", s.iter().map(|s| f(s.mirror)).collect());
        out += &list("SKATE_CITY_METAL", "float", s.iter().map(|s| f(s.metal)).collect());
        out += &list("SKATE_CITY_TINTS", "float3", s.iter().flat_map(|s| (0..4).map(|k| s.tints.get(k).map_or("float3(1.0, 1.0, 1.0)".into(), |t| format!("float3({}, {}, {})", f(t[0]), f(t[1]), f(t[2]))))).collect());
        let d = &self.districts;
        out += &list("SKATE_CITY_SIDES", "int", d.western.iter().chain(&d.middle).chain(&d.eastern).map(u8::to_string).collect());
        out += &list("SKATE_CITY_SEEN_IN", "float", self.glass.seen_in.iter().map(|v| f(*v)).collect());
        let g = &self.glass;
        for (name, v) in [("WEST", d.west), ("EAST", d.east), ("TILT", g.tilt), ("BRUSHED", g.brushed), ("SHEEN", g.sheen), ("GLARE", g.glare), ("CANYON", g.canyon), ("CELL", g.cell), ("SHADE_FROM", g.shade_from), ("NEAR", self.layout.near)] {
            out += &format!("static const float SKATE_CITY_{name} = {};\n", f(v));
        }
        out
    }
}

/// The traffic's (`assets/skate/traffic.toml`, which says what each is).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Traffic {
    pub(super) driving: Driving,
    pub(super) lights: Lights,
    pub(super) sky: Sky,
    pub(super) paint: Paint,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Driving {
    pub(super) look: f32,
    pub(super) look_slow: f32,
    pub(super) grip: f32,
    pub(super) road_most: f32,
    pub(super) side_most: f32,
    pub(super) change: f32,
    pub(super) polite: f32,
    pub(super) gain: f32,
    pub(super) keep_right: f32,
    pub(super) safe: f32,
    pub(super) spare: f32,
    pub(super) quiet: f32,
    pub(super) rush: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Lights {
    pub(super) road_green: [f32; 2],
    pub(super) side_green: [f32; 2],
    pub(super) amber: f32,
    pub(super) all_red: f32,
    pub(super) amber_brake: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Sky {
    pub(super) routes: usize,
    pub(super) lowest: f32,
    pub(super) apart: f32,
    pub(super) out: f32,
    pub(super) gap: f32,
    pub(super) far_car: [f32; 2],
    pub(super) dot_full: [f32; 2],
    pub(super) dot_gone: f32,
    pub(super) dot_fade: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Paint {
    pub(super) hover: Vec<(Rgb, Rgb)>,
    pub(super) glows: Vec<Rgb>,
    pub(super) glass: Rgb,
    pub(super) glass_dark: Rgb,
    pub(super) jet: Rgb,
    pub(super) wedge: Vec<(Rgb, Rgb)>,
    pub(super) hatch: Vec<(Rgb, Rgb)>,
    pub(super) hog: Vec<(Rgb, Rgb)>,
    pub(super) pickup: Vec<(Rgb, Rgb)>,
    pub(super) tint: Rgb,
    pub(super) tyre: Rgb,
    pub(super) rim: Rgb,
}

impl Wrong for Traffic {
    fn wrong(&self) -> Option<String> {
        let p = &self.paint;
        if [&p.hover, &p.wedge, &p.hatch, &p.hog, &p.pickup].iter().any(|all| all.is_empty()) || p.glows.is_empty() {
            return Some("a paint or a glow with none to pick from".into());
        }
        let d = &self.driving;
        if d.quiet > d.rush || d.look <= 0.0 || d.look_slow < d.look || d.change <= 0.0 || d.grip <= 0.0 {
            return Some("a road quieter in a rush, or a driver who can't look, turn or move over".into());
        }
        let l = &self.lights;
        if l.road_green[0] > l.road_green[1] || l.side_green[0] > l.side_green[1] || l.amber <= 0.0 || l.all_red < 0.0 {
            return Some("a green shortest after it's longest, or no amber".into());
        }
        let s = &self.sky;
        if s.routes == 0 || s.dot_fade <= 0.0 || s.out < s.dot_gone {
            return Some("no routes in the sky, or a dot that's seen to end".into());
        }
        // Each route is a point every 2 m out and back, walked every picture: bounded, or a file could ask for more than the PC has.
        if s.routes > 256 || !(500.0..=20_000.0).contains(&s.out) || s.gap <= 0.0 {
            return Some("more than 256 routes in the sky, routes shorter than 500 m or longer than 20 km, or no gap between cars".into());
        }
        None
    }
}

/// The park's (`assets/skate/park.toml`).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Park {
    pub(super) lights: Lamps,
    #[serde(rename = "flood")]
    pub(super) floods: Vec<Flood>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Lamps {
    pub(super) high: f32,
    pub(super) flood: [f32; 3],
    pub(super) street: [f32; 3],
    pub(super) wide: Beam,
    pub(super) long: Beam,
}

/// A floodlight's beam: its edge and where it's as bright as it gets, as the cosines of how far off its middle; and how many times as
/// bright as a floodlight's light it is.
#[derive(Deserialize, Clone, Copy)]
#[serde(deny_unknown_fields)]
pub(super) struct Beam {
    pub(super) edge: f32,
    pub(super) full: f32,
    pub(super) times: f32,
}

/// A floodlight's head: its pole's foot, the point on the park it's aimed at, and its beam.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Flood {
    pub(super) foot: [f32; 2],
    pub(super) aim: V3,
    #[serde(rename = "beam")]
    reach: Reach,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum Reach {
    Wide,
    Long,
}

impl Flood {
    pub(super) fn beam(&self) -> Beam {
        match self.reach {
            Reach::Wide => park().lights.wide,
            Reach::Long => park().lights.long,
        }
    }
}

impl Wrong for Park {
    fn wrong(&self) -> Option<String> {
        let ok = |b: &Beam| b.edge < b.full && b.full <= 1.0 && b.times > 0.0;
        if !ok(&self.lights.wide) || !ok(&self.lights.long) {
            return Some("a beam whose edge isn't outside where it's full".into());
        }
        if self.lights.high < 2.0 {
            return Some("floodlights too short to stand over anyone".into());
        }
        if self.floods.len() > 128 {
            return Some("more than 128 floodlights".into());
        }
        None
    }
}

/// What's wrong with a file that its code can't take: why, if anything is.
trait Wrong {
    fn wrong(&self) -> Option<String>;
}

/// The city's.
pub(crate) fn city() -> &'static City {
    CITY.get_or_init(|| parsed("city.toml", &own("city.toml")))
}

/// The traffic's.
pub(crate) fn traffic() -> &'static Traffic {
    TRAFFIC.get_or_init(|| parsed("traffic.toml", &own("traffic.toml")))
}

/// The park's.
pub(crate) fn park() -> &'static Park {
    PARK.get_or_init(|| parsed("park.toml", &own("park.toml")))
}

/// What's built in: assets/skate's, as they were when it was built.
pub(crate) const CITY_TOML: &str = include_str!("../../../../assets/skate/city.toml");
pub(crate) const TRAFFIC_TOML: &str = include_str!("../../../../assets/skate/traffic.toml");
pub(crate) const PARK_TOML: &str = include_str!("../../../../assets/skate/park.toml");

/// Each as it's been given (`take`: what's built in with yours laid over it, yours.rs), or else as it's built.
static CITY: OnceLock<City> = OnceLock::new();
static TRAFFIC: OnceLock<Traffic> = OnceLock::new();
static PARK: OnceLock<Park> = OnceLock::new();

/// What's built in, or in a test, assets/skate's as it is now.
#[cfg(not(test))]
fn own(name: &str) -> String {
    match name {
        "city.toml" => CITY_TOML,
        "traffic.toml" => TRAFFIC_TOML,
        _ => PARK_TOML,
    }
    .to_string()
}

#[cfg(test)]
fn own(name: &str) -> String {
    from_disk(name)
}

/// `name` (city, traffic or park) as `text` has it, from now on, if nothing's been asked of it yet: `Some` if it was taken. Why
/// it can't be, if it can't.
pub(crate) fn take(name: &str, text: &str) -> Result<Option<()>, String> {
    fn set<T: DeserializeOwned + Wrong>(cell: &OnceLock<T>, text: &str) -> Result<Option<()>, String> {
        let read = read(text)?;
        Ok(cell.set(read).is_ok().then_some(()))
    }
    match name {
        "city" => set(&CITY, text),
        "traffic" => set(&TRAFFIC, text),
        "park" => set(&PARK, text),
        other => Err(format!("no file `{other}`")),
    }
}

/// `name` as it is in `assets/skate` now: a test's read of it, not the one compiled in, which would have the test built again for
/// every change to it.
#[cfg(test)]
fn from_disk(name: &str) -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../assets/skate").join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn parsed<T: DeserializeOwned + Wrong>(name: &str, text: &str) -> T {
    read(text).unwrap_or_else(|why| panic!("assets/skate/{name}: {why}"))
}

/// What `text` says, if it reads and is something that can be.
fn read<T: DeserializeOwned + Wrong>(text: &str) -> Result<T, String> {
    // Every number one: not NaN, not infinite, and not one past a million, which nothing here is near and which an f32 can't
    // even hold past 3.4e38. A comparison with NaN is never true, so `wrong` couldn't catch it, and the graphics card's shaders
    // can't be written with one.
    fn numbers(v: &toml::Value) -> bool {
        match v {
            toml::Value::Float(f) => f.is_finite() && f.abs() <= 1e6,
            toml::Value::Integer(i) => i.unsigned_abs() <= 1_000_000,
            toml::Value::Array(all) => all.iter().all(numbers),
            toml::Value::Table(t) => t.values().all(numbers),
            _ => true,
        }
    }
    let table: toml::Table = toml::from_str(text).map_err(|e| e.to_string())?;
    if !table.values().all(numbers) {
        return Err("a number that isn't one (nan, inf), or one past a million".into());
    }
    let read: T = toml::from_str(text).map_err(|e| e.to_string())?;
    match read.wrong() {
        Some(why) => Err(why),
        None => Ok(read),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What's compiled in is read whole and is what the code can take: the program would stop at its first look at the city else.
    #[test]
    fn the_citys_file_is_one_the_city_takes() {
        let city: City = parsed("city.toml", &from_disk("city.toml"));
        assert_eq!(city.styles.len(), STYLES);
        assert!(city.hlsl().contains("SKATE_CITY_WALL[8]"));
    }

    /// And so are the traffic's and the park's.
    #[test]
    fn the_traffics_and_the_parks_files_are_ones_they_take() {
        let _: Traffic = parsed("traffic.toml", &from_disk("traffic.toml"));
        let park: Park = parsed("park.toml", &from_disk("park.toml"));
        assert!(!park.floods.is_empty());
    }

    /// One the city can't take is refused, saying why.
    #[test]
    fn a_file_the_city_cant_take_says_why() {
        let text = from_disk("city.toml").replacen("style = 2", "style = 9", 1);
        let city: City = toml::from_str(&text).unwrap();
        assert!(city.wrong().is_some_and(|why| why.contains("a style past")));
    }

    /// A file of yours that asks for more than a PC has, or has a number that isn't one, is refused, not taken: it would run the
    /// studio out of memory, or never end laying the city out, or break the graphics card's shaders.
    #[test]
    fn a_file_asking_too_much_or_with_no_number_is_refused() {
        let city = from_disk("city.toml");
        let traffic = from_disk("traffic.toml");
        let park = from_disk("park.toml");
        for (text, says) in [
            (city.replacen("far = 14000.0", "far = 1e8", 1), "past a million"),
            (city.replacen("far = 14000.0", "far = 90000.0", 1), "past 30 km"),
            (city.replacen("widest = 8200.0", "widest = inf", 1), "isn't one"),
            (city.replacen("tilt = 0.02", "tilt = nan", 1), "isn't one"),
            (city.replacen("brushed = 0.07", "brushed = 0.0", 1), "brushing of nothing"),
        ] {
            assert!(read::<City>(&text).is_err_and(|why| why.contains(says)), "{says}");
        }
        for (text, says) in [(traffic.replacen("routes = 80", "routes = 100000000", 1), "past a million"), (traffic.replacen("routes = 80", "routes = 5000", 1), "256 routes"), (traffic.replacen("out = 3600.0", "out = 1e7", 1), "past a million"), (traffic.replacen("gap = 28.0", "gap = 0.0", 1), "no gap")] {
            assert!(read::<Traffic>(&text).is_err_and(|why| why.contains(says)), "{says}");
        }
        let many = park.clone() + &"\n[[flood]]\nfoot = [0.0, 0.0]\naim = [0.0, 0.0, 0.0]\nbeam = \"wide\"\n".repeat(130);
        assert!(read::<Park>(&many).is_err_and(|why| why.contains("128 floodlights")));
        assert!(read::<City>(&city).is_ok() && read::<Traffic>(&traffic).is_ok() && read::<Park>(&park).is_ok());
    }
}
