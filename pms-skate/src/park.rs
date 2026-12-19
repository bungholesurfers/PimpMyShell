//! The park on the Moon: laid out as a skate game lays out a level, so that wherever he comes down there's something else in reach,
//! and big, with room to get up to speed: ramps face each other across a flat that's as long as a run at them wants and no longer
//! (on the flat whatever's past what he makes for himself runs out again), and there's a hill, to go down.
//!
//! - **The middle:** his spot (nought and nought, the flag behind it), open all round; the pyramid, the stairs up to the plaza and the
//!   bank down off it, the spines, the ledges, rails and manual pads. North of it's open but for low things: the road, the city and
//!   the Earth are that way, past everything in the picture.
//! - **Round the outside** are quarter pipes high enough to come back out of fast, curved round the corners so that he can carve
//!   along them, with gaps between to walk in by and to jump; in the south-east, bigger ones.
//! - **The west:** the big half pipe, ridden from outside too, across from the west wall; and **the crater**, most of a round bowl, open
//!   to the middle.
//! - **The east:** the speed line, from the north wall up over **the hill** and down it to **the big spine**.
//! - **The south, the valley:** the south wall, across from the backs of the divide (a long spine) and of the big spine, with the
//!   pipeline along between; and at its west end, the gap, over a rover that got parked there.
//! - **Out the south gate, the lot:** a fenced corner of the container yard that's been made a spot, DIY: through the gate and up a
//!   plywood bank onto a container's roof, over the gap (pallets piled in it) to the next one and down its bank, the roofs' edges
//!   along the gap to grind; down the other side an I-beam for a rail and a ledge of pallets; across the back a quarter pipe built
//!   against a container, its roof the deck, and containers stacked two high behind it. Nowhere in it narrower than a street.
//!
//! x grows to the east, z to the north. In metres.

use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI};
use std::sync::{LazyLock, OnceLock};

use serde::Deserialize;

use crate::foot::Ground;
use crate::level::{Kind, Level, Outline, Piece, QUARTER, Sweep, way};
use crate::math::{V3, len, on, sub};

/// The park's measures (`assets/skate/level.toml`, which says what each is): where everything is and how big.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    pub wall: (f32, f32, f32),
    pub big: (f32, f32, f32),
    pub corner: f32,
    pub west: f32,
    pub east: f32,
    pub south: f32,
    pub north: f32,
    pub big_from: [f32; 2],
    pub pipe: (f32, f32, f32, f32),
    pub pipe_at: [f32; 2],
    pub spine: (f32, f32, f32),
    pub spine_wide: f32,
    pub spines: [[f32; 2]; 2],
    pub little_quarter: ([f32; 2], f32, f32, f32, f32),
    pub divide: ([f32; 2], f32, f32),
    pub big_spine: ([f32; 2], f32, f32),
    pub hill: ([f32; 2], f32, f32, f32, f32, f32),
    pub crater: ([f32; 2], f32, f32),
    pub pyramid: ([f32; 2], f32, f32, f32),
    pub plaza: ([f32; 2], [f32; 2], f32),
    pub stairs: (f32, f32, f32),
    pub plaza_bank: (f32, f32),
    pub gap: ([f32; 2], f32, f32, f32, f32),
    pub railing: (f32, f32, f32),
    pub lot: ([f32; 2], [f32; 2]),
    #[serde(rename = "box")]
    pub boxes: (f32, f32),
    pub lot_wide: f32,
    pub angle_iron: f32,
    pub roofs: (f32, f32, f32, f32),
    pub piled: f32,
    pub lot_quarter: (f32, f32),
    pub pallets: ([f32; 2], f32, f32, f32),
    pub rail_high: f32,
    pub starts: Vec<([f32; 2], f32)>,
    pub open: Vec<[f32; 2]>,
    walls: Vec<(String, Side, f32, f32, bool)>,
    gates: Vec<(Side, f32, f32)>,
    blocks: Vec<Block>,
    rails: Vec<(String, V3, V3)>,
    props: Vec<Placed>,
}

/// A block in the park, as the level's file has it: its name, where its near end is, its heading, and its length, height and width.
type Block = (String, [f32; 2], f32, f32, f32, f32);

/// A prop, as the level's file has it: its name, where its middle is, its half sizes, its heading and how tall it is.
type Placed = (String, [f32; 2], [f32; 2], f32, f32);

/// A side of the park, as a wall along it faces: its heading, into the park.
#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
enum Side {
    South,
    West,
    East,
    North,
}

/// Where the level is: its least and greatest x, and z. Nothing outside it is in any of its squares, so nothing there would ever be
/// met: all of a level's file has to be inside.
const BOUNDS: [f32; 4] = [-72.0, 72.0, -88.0, 56.0];
/// How far from nought a number in a level's file can be (metres, or radians): ten kilometres. Further, and it's nowhere near the
/// park, and an f32 of it no longer keeps to the centimetre.
const FAR: f64 = 10_000.0;
/// The most any list in a level's file can have: the level counts its pieces, edges and lips in u16s, and what's laid out from very
/// many more would take a long while to look over at every step.
const MOST: usize = 256;
/// How much of the lot's quarter is straight up, over its curve: the rest of a container's height is the curve.
const LOT_UP: f32 = 0.29;

/// The first number in `v` (the setting `at`'s) that isn't one, or that's further from nought than `FAR`: which setting it's in.
fn wild<'a>(at: &'a str, v: &toml::Value) -> Option<&'a str> {
    match v {
        toml::Value::Float(f) => (!f.is_finite() || f.abs() > FAR).then_some(at),
        toml::Value::Integer(i) => (i.unsigned_abs() as f64 > FAR).then_some(at),
        toml::Value::Array(all) => all.iter().find_map(|v| wild(at, v)),
        toml::Value::Table(all) => all.values().find_map(|v| wild(at, v)),
        _ => None,
    }
}

impl Plan {
    /// What's wrong with it that the level can't be laid out from: why, if anything is. Its numbers are all numbers, and none of them
    /// is further from nought than `FAR` (`parsed` sees to that first).
    fn wrong(&self) -> Option<String> {
        let lists = [("starts", self.starts.len()), ("open", self.open.len()), ("walls", self.walls.len()), ("gates", self.gates.len()), ("blocks", self.blocks.len()), ("rails", self.rails.len()), ("props", self.props.len())];
        if let Some((name, _)) = lists.iter().find(|l| l.1 > MOST) {
            return Some(format!("{name}: more than {MOST} of them"));
        }
        if self.starts.is_empty() || self.open.is_empty() {
            return Some("nowhere to start, or no open ground".into());
        }
        // Sizes: what has to be more than nought; what can be nought (the straight up over a curve, a spine's deck), but no less; and
        // what has to be a metre or more, to be anything to skate.
        let (wall, big, pipe, spine) = (self.wall, self.big, self.pipe, self.spine);
        let (_, q_r, q_turn, q_deck, q_wide) = self.little_quarter;
        let ((_, divide_wide, divide_deck), (_, big_wide, big_deck)) = (self.divide, self.big_spine);
        let (_, rise, top, down, hill_high, hill_wide) = self.hill;
        let (_, foot, round) = self.crater;
        let (_, pyramid_run, pyramid_top, pyramid_high) = self.pyramid;
        let ([px0, pz0], [px1, pz1], plaza_high) = self.plaza;
        let ((_, stairs_wide, stairs_deep), (bank_run, bank_wide)) = (self.stairs, self.plaza_bank);
        let ([xa, xb], gap_run, gap_high, gap_wide, _) = self.gap;
        let ((box_wide, box_high), (_, _, roof_run, roof_gap)) = (self.boxes, self.roofs);
        let (_, pallets_long, pallets_high, pallets_wide) = self.pallets;
        let more: [(&str, &[f32]); 18] = [
            ("wall", &[wall.0, wall.2]),
            ("big", &[big.0, big.2]),
            ("corner", &[self.corner]),
            ("pipe", &[pipe.0, pipe.2]),
            ("spine", &[spine.0, spine.1]),
            ("little_quarter", &[q_r, q_turn, q_deck]),
            ("hill", &[rise, top, down, hill_high]),
            ("crater", &[foot, round]),
            ("pyramid", &[pyramid_run, pyramid_high]),
            ("plaza", &[plaza_high]),
            ("stairs", &[stairs_deep]),
            ("plaza_bank", &[bank_run]),
            ("gap", &[gap_run, gap_high, xb - xa]),
            ("box", &[box_wide, box_high]),
            ("roofs", &[roof_run, roof_gap]),
            ("piled", &[self.piled]),
            ("pallets", &[pallets_high, pallets_wide]),
            ("rail_high", &[self.rail_high]),
        ];
        if let Some((name, _)) = more.iter().find(|(_, all)| all.iter().any(|v| *v <= 0.0)) {
            return Some(format!("{name}: a size that's nought or less"));
        }
        let none: [(&str, f32); 6] = [("wall", wall.1), ("big", big.1), ("pipe", pipe.1), ("spine", spine.2), ("divide", divide_deck), ("big_spine", big_deck)];
        if let Some((name, _)) = none.iter().find(|(_, v)| *v < 0.0) {
            return Some(format!("{name}: a size that's less than nought"));
        }
        let metre: [(&str, &[f32]); 14] = [
            ("spine_wide", &[self.spine_wide]),
            ("pipe", &[pipe.3]),
            ("little_quarter", &[q_wide]),
            ("divide", &[divide_wide]),
            ("big_spine", &[big_wide]),
            ("hill", &[hill_wide]),
            // All round its foot.
            ("crater", &[2.0 * foot * round]),
            ("pyramid", &[pyramid_top]),
            ("plaza", &[px1 - px0, pz1 - pz0]),
            ("stairs", &[stairs_wide]),
            ("plaza_bank", &[bank_wide]),
            ("gap", &[gap_wide]),
            ("lot_wide", &[self.lot_wide, self.angle_iron]),
            ("pallets", &[pallets_long]),
        ];
        if let Some((name, _)) = metre.iter().find(|(_, all)| all.iter().any(|v| *v < 1.0)) {
            return Some(format!("{name}: less than a metre, too little to skate"));
        }
        if let Some((name, _)) = [("spine", spine.1), ("little_quarter", q_turn)].iter().find(|(_, turn)| *turn > QUARTER) {
            return Some(format!("{name}: round more than a quarter turn"));
        }
        if round > PI {
            return Some("crater: round more than a half turn either side of the west".into());
        }
        if self.angle_iron > self.lot_wide {
            return Some("angle_iron: longer than the roofs are wide (lot_wide)".into());
        }
        if box_high < LOT_UP + 0.1 {
            return Some(format!("box: too low for the quarter against it, which is {LOT_UP} m straight up over its curve"));
        }
        // The walls round, room for their corners, and each wall and gate between its side's corners.
        let (w, e, s, n) = (self.west + self.corner, self.east - self.corner, self.south + self.corner, self.north - self.corner);
        if !(w < e && s < n) {
            return Some("walls round nothing".into());
        }
        for (what, side, from, to) in self.walls.iter().map(|w| ("walls", w.1, w.2, w.3)).chain(self.gates.iter().map(|g| ("gates", g.0, g.1, g.2))) {
            let (lo, hi) = if matches!(side, Side::South | Side::North) { (w, e) } else { (s, n) };
            if to - from < 1.0 {
                return Some(format!("{what}: one that ends before it begins, or less than a metre long"));
            }
            if !(lo <= from && to <= hi) {
                return Some(format!("{what}: one past its side's corners"));
            }
        }
        let (back, big_back) = (wall.0 + wall.2, big.0 + big.2);
        let ((rx0, rx1, road), ([lx0, lz0], [lx1, lz1])) = (self.railing, self.lot);
        if !(rx0 < rx1 && road > self.north + back) {
            return Some("railing: one that ends before it begins, or not past the backs of the walls".into());
        }
        if !(lx0 < lx1 && lz0 < lz1) {
            return Some("lot: its least corner past its greatest".into());
        }
        if let Some(b) = self.blocks.iter().find(|b| !(b.3 >= 1.0 && b.4 > 0.0 && b.5 > 0.0)) {
            return Some(format!("blocks: {:?} less than a metre long, or nought high or wide", b.0));
        }
        if let Some(r) = self.rails.iter().find(|r| len(sub(r.2, r.1)) < 1.0) {
            return Some(format!("rails: {:?} less than a metre long", r.0));
        }
        if let Some(p) = self.props.iter().find(|p| !(p.2[0] > 0.0 && p.2[1] > 0.0 && p.4 > 0.0)) {
            return Some(format!("props: {:?} nought across or high", p.0));
        }
        // Everything inside the level's bounds: what it is, where it's put, which way it faces, how far it goes that way, and how far
        // either side.
        let deepest = back.max(big_back);
        let (spine_long, quarter_long) = (|r, turn, up, deck| Outline::spine(r, turn, up, deck).long(), |r, turn, up, deck| Outline::quarter(r, turn, up, deck).long());
        let ([x, z], [qx, qz], [lqx, lqz], [pax, paz]) = (self.pipe_at, [self.lot_quarter.0, self.lot_quarter.1], self.little_quarter.0, self.pallets.0);
        let (roofs, mid) = (self.roofs, self.stairs.0);
        let pipe_long = spine_long(pipe.0, QUARTER, pipe.1, 1.2);
        let crater = foot + back;
        let mut all: Vec<(String, [f32; 2], f32, f32, f32)> = vec![
            ("west and south".into(), [self.west - deepest, self.south - deepest], 0.0, 0.0, 0.0),
            ("east and north".into(), [self.east + deepest, self.north + deepest], 0.0, 0.0, 0.0),
            ("railing".into(), [rx0, road], 0.0, rx1 - rx0, 0.0),
            ("lot".into(), [lx0 - 0.3, lz0], 0.0, lx1 - lx0 + 0.6, 0.0),
            ("lot".into(), [lx0 - 0.3, lz1], 0.0, lx1 - lx0 + 0.6, 0.0),
            ("pipe".into(), [x - pipe.2 / 2.0 - pipe_long, z], 0.0, pipe.2 + 2.0 * pipe_long, pipe.3 / 2.0),
            ("little_quarter".into(), [lqx, lqz], PI, quarter_long(q_r, q_turn, 0.0, q_deck), q_wide / 2.0),
            ("divide".into(), self.divide.0, FRAC_PI_2, spine_long(wall.0, QUARTER, wall.1, divide_deck), divide_wide / 2.0),
            ("big_spine".into(), self.big_spine.0, FRAC_PI_2, spine_long(big.0, QUARTER, big.1, big_deck), big_wide / 2.0),
            // Its rail goes on a little past its foot.
            ("hill".into(), self.hill.0, FRAC_PI_2, rise + top + down + 0.4, hill_wide / 2.0),
            ("crater".into(), [self.crater.0[0] - crater, self.crater.0[1]], 0.0, 2.0 * crater, crater),
            ("pyramid".into(), [self.pyramid.0[0] - pyramid_top / 2.0 - pyramid_run, self.pyramid.0[1]], 0.0, pyramid_top + 2.0 * pyramid_run, pyramid_top / 2.0 + pyramid_run),
            ("plaza".into(), [px0, (pz0 + pz1) / 2.0], 0.0, px1 - px0, (pz1 - pz0) / 2.0),
            // Its hubbas beside it.
            ("stairs".into(), [px0 - stairs_deep, mid], 0.0, stairs_deep, stairs_wide / 2.0 + 0.6),
            ("plaza_bank".into(), [px1, mid], 0.0, bank_run, bank_wide / 2.0),
            ("gap".into(), [xa - gap_run, self.gap.4], 0.0, xb - xa + 2.0 * gap_run, gap_wide / 2.0),
            ("roofs".into(), [roofs.0, roofs.1], FRAC_PI_2, 2.0 * (roof_run + box_wide) + roof_gap, self.lot_wide / 2.0),
            ("lot_quarter".into(), [qx, qz], FRAC_PI_2, quarter_long(box_high - LOT_UP, QUARTER, LOT_UP, box_wide), self.lot_wide / 2.0),
            ("pallets".into(), [pax, paz], FRAC_PI_2, pallets_long, pallets_wide / 2.0),
        ];
        all.extend(self.spines.iter().map(|at| ("spines".into(), *at, 0.0, spine_long(spine.0, spine.1, 0.0, spine.2), self.spine_wide / 2.0)));
        all.extend(self.blocks.iter().map(|b| (format!("blocks: {:?}", b.0), b.1, b.2, b.3, b.5 / 2.0)));
        all.extend(self.rails.iter().flat_map(|r| [r.1, r.2].map(|p| (format!("rails: {:?}", r.0), [p[0], p[2]], 0.0, 0.0, 0.0))));
        all.extend(self.props.iter().map(|p| (format!("props: {:?}", p.0), [p.1[0] - way(p.3)[0] * p.2[0], p.1[1] - way(p.3)[2] * p.2[0]], p.3, 2.0 * p.2[0], p.2[1])));
        all.extend(self.starts.iter().map(|s| ("starts".into(), s.0, 0.0, 0.0, 0.0)).chain(self.open.iter().map(|at| ("open".into(), *at, 0.0, 0.0, 0.0))));
        let [x0, x1, z0, z1] = BOUNDS;
        let outside = |(_, at, h, long, half): &&(String, [f32; 2], f32, f32, f32)| {
            let u = way(*h);
            [(0.0, -half), (0.0, *half), (*long, -half), (*long, *half)].iter().any(|(a, s)| {
                let p = [at[0] + u[0] * a - u[2] * s, at[1] + u[2] * a + u[0] * s];
                !(x0 < p[0] && p[0] < x1 && z0 < p[1] && p[1] < z1)
            })
        };
        if let Some((what, ..)) = all.iter().find(outside) {
            return Some(format!("{what}: outside the level (x {x0} to {x1}, z {z0} to {z1})"));
        }
        None
    }

    /// A side's heading (which way its wall faces, into the park), its wall's foot, and the way out of the park from it.
    fn side(&self, side: Side) -> (f32, f32, f32) {
        match side {
            Side::South => (FRAC_PI_2, self.south, -1.0),
            Side::West => (PI, self.west, -1.0),
            Side::East => (0.0, self.east, 1.0),
            Side::North => (-FRAC_PI_2, self.north, 1.0),
        }
    }
}

/// The level as it's built: assets/skate/level.toml.
pub const LEVEL: &str = include_str!("../../assets/skate/level.toml");

/// The park's: the one it's been given (`take_plan`), or the file `PMS_SKATE_LEVEL` names, if it names one (`cargo xtask look`'s,
/// so that a change to it shows without building anything), or the one it's built with.
pub fn plan() -> &'static Plan {
    PLAN.get_or_init(|| match std::env::var_os("PMS_SKATE_LEVEL") {
        Some(path) => parsed(&std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", std::path::Path::new(&path).display()))).unwrap_or_else(|why| panic!("{why}")),
        None => parsed(LEVEL).unwrap_or_else(|why| panic!("{why}")),
    })
}

static PLAN: OnceLock<Plan> = OnceLock::new();

/// The level as `text` has it, from now on, if nothing's been asked of it yet: whether it was taken. Why it can't be, if it can't.
pub fn take_plan(text: &str) -> Result<bool, String> {
    let plan = parsed(text)?;
    Ok(PLAN.set(plan).is_ok())
}

/// A level as `text` has it, if it's one: whoever's it is, nothing in it can stop the game, or have it go round for ever.
pub fn parsed(text: &str) -> Result<Plan, String> {
    let plan: Plan = toml::from_str(text).map_err(|e| format!("the level: {e}"))?;
    let all: toml::Table = toml::from_str(text).map_err(|e| format!("the level: {e}"))?;
    if let Some(at) = all.iter().find_map(|(name, v)| wild(name, v)) {
        return Err(format!("the level: {at}: a number that isn't one, or that's further from nought than ten kilometres"));
    }
    match plan.wrong() {
        Some(why) => Err(format!("the level: {why}")),
        None => Ok(plan),
    }
}

/// How many steps the stairs up to the plaza have.
pub const STEPS: usize = 7;

/// Something that isn't for skating but that stands in the way: where its middle is, how far it goes along x and z, how it's turned,
/// and how high.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Prop {
    pub name: &'static str,
    pub at: [f32; 2],
    pub half: [f32; 2],
    pub h: f32,
    pub high: f32,
}

/// What people have put in the park (`plan`'s): along the north, where they sit and watch. Whoever draws them draws them here.
pub fn props() -> &'static [Prop] {
    &PROPS
}

static PROPS: LazyLock<Vec<Prop>> = LazyLock::new(|| plan().props.iter().map(|(name, at, half, h, high)| Prop { name: name.as_str(), at: *at, half: *half, h: *h, high: *high }).collect());

fn at(x: f32, z: f32) -> V3 {
    [x, 0.0, z]
}

/// The level; and where somebody can walk in it.
pub static PARK: LazyLock<Level> = LazyLock::new(lay_out);
pub static GROUND: LazyLock<Ground> = LazyLock::new(|| Ground::of(&PARK));

/// Whether `p` is in the park: inside the backs of the walls' decks, and the railing; or in the lot.
pub fn inside(p: [f32; 3]) -> bool {
    let pl = plan();
    let (x0, x1, road) = pl.railing;
    if p[2] > pl.north && (x0..=x1).contains(&p[0]) {
        return p[2] < road;
    }
    let ([lx0, lz0], [lx1, lz1]) = pl.lot;
    if (lx0..=lx1).contains(&p[0]) && (lz0..=lz1).contains(&p[2]) {
        return true;
    }
    // How far out past the walls' feet, round the corners too.
    let (west, east, south, north, corner) = (pl.west, pl.east, pl.south, pl.north, pl.corner);
    let mid = [(west + east) / 2.0, (south + north) / 2.0];
    let d = [(p[0] - mid[0]).abs() - (east - west) / 2.0 + corner, (p[2] - mid[1]).abs() - (north - south) / 2.0 + corner];
    let out = d[0].max(0.0).hypot(d[1].max(0.0)) + d[0].max(d[1]).min(0.0) - corner;
    let wall = if p[0] > pl.big_from[0] && p[2] < pl.big_from[1] { pl.big } else { pl.wall };
    out < wall.0 + wall.2
}

fn lay_out() -> Level {
    let pl = plan();
    let (west, east, south, north, corner, tall_wall, rail) = (pl.west, pl.east, pl.south, pl.north, pl.corner, pl.big, pl.rail_high);
    let mut l = Level::new(BOUNDS);
    let (r, up, deck) = pl.wall;
    let wall = || Outline::quarter(r, QUARTER, up, deck);
    let big = || Outline::quarter(tall_wall.0, QUARTER, tall_wall.1, tall_wall.2);
    let (back, big_back) = (r + deck, tall_wall.0 + tall_wall.2);
    // The walls, from where to where along each, and behind each one's deck a fence: nobody goes off the back.
    // A fence behind a deck stands on its back edge, not past it: from beside a deck, as the crater's is, anyone along its back meets
    // the deck's own back first, which is solid all the way through, and never a thin fence on its own.
    const FENCE: f32 = 1.1;
    const THICK: f32 = 0.08;
    let fence = |high: f32| Outline::block(THICK, high + FENCE);
    let (w, e, s, n) = (west + corner, east - corner, south + corner, north - corner);
    let spot = |h: f32, foot: f32, mid: f32| if way(h)[0].abs() > 0.5 { at(foot, mid) } else { at(mid, foot) };
    for (name, side, from, to, tall) in &pl.walls {
        let ((h, foot, _), from, to, tall) = (pl.side(*side), *from, *to, *tall);
        let (mid, half, d) = ((from + to) / 2.0, (to - from) / 2.0, if tall { big_back } else { back });
        l.put(Piece::wide(name.as_str(), Kind::Ramp, spot(h, foot, mid), h, if tall { big() } else { wall() }, half));
        l.put(Piece::wide("fence", Kind::Wall, on(spot(h, foot, mid), way(h), d - THICK), h, fence(if tall { tall_wall.0 + tall_wall.1 } else { r + up }), half));
    }
    // Their corners round.
    for (name, mid, h, tall) in [("south-west bowl", at(w, s), 3.0 * FRAC_PI_4, false), ("south-east bowl", at(e, s), FRAC_PI_4, true), ("north-east bowl", at(e, n), -FRAC_PI_4, false), ("north-west bowl", at(w, n), -3.0 * FRAC_PI_4, false)] {
        let (d, high) = if tall { (big_back, tall_wall.0 + tall_wall.1) } else { (back, r + up) };
        l.put(Piece::new(name, Kind::Ramp, on(mid, way(h), corner), h, if tall { big() } else { wall() }, Sweep::Round { r: corner, half: FRAC_PI_4 }));
        l.put(Piece::new("fence", Kind::Wall, on(mid, way(h), corner + d - THICK), h, fence(high), Sweep::Round { r: corner + d - THICK, half: FRAC_PI_4 }));
    }
    // A gate across each gap that people come in by, behind the decks, too high to go over off the walls' ends beside it; a fence across
    // the crater's.
    for &(side, from, to) in &pl.gates {
        let (h, foot, out) = pl.side(side);
        l.put(Piece::wide("gate", Kind::Wall, spot(h, foot + out * back, (from + to) / 2.0), h, fence(r + up), (to - from) / 2.0));
    }
    // Where a tall wall's deck, the deeper, ends at a gap: its fence round the end of the deck to the gate, or there'd be a way out
    // off the end of it, past the gate.
    let tall = tall_wall.0 + tall_wall.1;
    for (_, side, from, to, _) in pl.walls.iter().filter(|wall| wall.4).rev() {
        let (h, foot, out) = pl.side(*side);
        let ends = if way(h)[0].abs() > 0.5 { (s, n) } else { (w, e) };
        for end in [*from, *to].into_iter().filter(|end| *end != ends.0 && *end != ends.1) {
            l.put(Piece::wide("fence", Kind::Wall, spot(h, foot + out * (back + big_back) / 2.0, end), FRAC_PI_2 - h, fence(tall), (big_back - back) / 2.0));
        }
    }
    // Along the road a railing; and at each end of it, up to the walls' backs, a fence too high to go over off what's along there.
    let (x0, x1, road) = pl.railing;
    l.put(Piece::wide("railing", Kind::Wall, at((x0 + x1) / 2.0, road), -FRAC_PI_2, Outline::block(0.08, 1.0), (x1 - x0) / 2.0));
    for (x, h) in [(x0, PI), (x1, 0.0)] {
        l.put(Piece::wide("fence", Kind::Wall, at(x, (north + back + road) / 2.0), h, fence(2.0), (road - north - back) / 2.0));
    }
    // The crater, its back to the west, and a fence behind its deck.
    let ([x, z], foot, round) = pl.crater;
    l.put(Piece::new("crater", Kind::Ramp, at(x - foot, z), PI, wall(), Sweep::Round { r: foot, half: round }));
    l.put(Piece::new("fence", Kind::Wall, at(x - foot - back + THICK, z), PI, fence(r + up), Sweep::Round { r: foot + back - THICK, half: round }));
    // The divide, and the big spine: each a spine down its whole length.
    let ([x, z], wide, deck) = pl.divide;
    l.put(Piece::wide("divide", Kind::Ramp, at(x, z), FRAC_PI_2, Outline::spine(r, QUARTER, up, deck), wide / 2.0));
    let ([x, z], wide, deck) = pl.big_spine;
    l.put(Piece::wide("big spine", Kind::Ramp, at(x, z), FRAC_PI_2, Outline::spine(tall_wall.0, QUARTER, tall_wall.1, deck), wide / 2.0));
    // The hill, with a rail down it.
    let ([x, z], rise, top, down, high, wide) = pl.hill;
    l.put(Piece::wide("hill", Kind::Ramp, at(x, z), FRAC_PI_2, Outline::banks(rise, top, down, high), wide / 2.0));
    let (rx, rz) = (x - wide / 2.0 + 1.2, z - rise - top);
    l.rail("hill rail", [rx, high + 0.45, rz + 1.6], [rx, high + 0.45, rz]);
    l.rail("hill rail", [rx, high + 0.45, rz], [rx, 0.45, rz - down - 0.4]);
    // The gap: two banks, each other's landing; and the pipeline, along the valley.
    let ([xa, xb], run, high, wide, z) = pl.gap;
    l.put(Piece::wide("gap", Kind::Ramp, at(xa - run, z), 0.0, Outline::banks(run, 0.4, 0.0, high), wide / 2.0));
    l.put(Piece::wide("gap", Kind::Ramp, at(xb + run, z), PI, Outline::banks(run, 0.4, 0.0, high), wide / 2.0));
    for (name, a, b) in pl.rails.iter().filter(|r| r.0 == "pipeline") {
        l.rail(name.as_str(), *a, *b);
    }
    // The half pipe: each side of it a spine, over to the park one way and to the west wall's flat the other.
    let (r, up, flat, wide) = pl.pipe;
    let [x, z] = pl.pipe_at;
    l.put(Piece::wide("pipe", Kind::Ramp, at(x - flat / 2.0, z), PI, Outline::spine(r, QUARTER, up, 1.2), wide / 2.0));
    l.put(Piece::wide("pipe spine", Kind::Ramp, at(x + flat / 2.0, z), 0.0, Outline::spine(r, QUARTER, up, 1.2), wide / 2.0));
    // The two spines.
    let (r, turn, deck) = pl.spine;
    for ([x, z], name) in pl.spines.into_iter().zip(["spine", "far spine"]) {
        l.put(Piece::wide(name, Kind::Ramp, at(x, z), 0.0, Outline::spine(r, turn, 0.0, deck), pl.spine_wide / 2.0));
    }
    // The pyramid: a bank over each way, a corner each way between; a rail over it, along its side.
    let ([x, z], run, top, high) = pl.pyramid;
    let half = top / 2.0;
    l.put(Piece::wide("pyramid", Kind::Ramp, at(x - half - run, z), 0.0, Outline::banks(run, top, run, high), half));
    l.put(Piece::wide("pyramid", Kind::Ramp, at(x, z + half + run), FRAC_PI_2, Outline::banks(run, top, run, high), half));
    for k in 0..4 {
        let h = FRAC_PI_4 + k as f32 * FRAC_PI_2;
        let c = way(h);
        l.put(Piece::new("pyramid", Kind::Ramp, at(x + c[0].signum() * half, z + c[2].signum() * half), h, Outline::hip(run, high), Sweep::Round { r: 0.0, half: FRAC_PI_4 }));
    }
    let (zr, yr) = (z + half - 0.25, high + 0.42);
    l.rail("pyramid rail", [x - half + 0.1, yr, zr], [x + half, yr, zr]);
    l.rail("pyramid rail", [x + half, yr, zr], [x + half + run + 0.5, 0.42, zr]);
    // The plaza, up its stairs: a handrail down the middle, a ledge down each side, an edge all round it; and a bank down its far side.
    let ([x0, z0], [x1, z1], high) = pl.plaza;
    let (mid, wide, deep) = pl.stairs;
    l.put(Piece::wide("plaza", Kind::Block, at(x0, (z0 + z1) / 2.0), 0.0, Outline::block(x1 - x0, high), (z1 - z0) / 2.0));
    l.put(Piece::wide("stairs", Kind::Stairs, at(x0 - deep, mid), 0.0, Outline::banks(deep, 0.02, 0.0, high), wide / 2.0));
    let (run, bank) = (pl.plaza_bank.0, pl.plaza_bank.1 / 2.0);
    l.put(Piece::wide("bank", Kind::Ramp, at(x1 + run, mid), PI, Outline::banks(run, 0.02, 0.0, high), bank));
    l.rail("handrail", [x0 + 0.5, high + rail, mid], [x0, high + rail, mid]);
    l.rail("handrail", [x0, high + rail, mid], [x0 - deep - 0.5, rail - 0.12, mid]);
    for side in [-1.0f32, 1.0] {
        let z = mid + side * (wide / 2.0 + 0.3);
        l.put(Piece::wide("hubba", Kind::Block, at(x0 - deep, z), 0.0, Outline::hubba(deep, high, 0.42, 1.2), 0.3));
        let (low, top, end) = ([x0 - deep, 0.42, z], [x0, high + 0.42, z], [x0 + 1.2, high + 0.42, z]);
        for s in [-0.3f32, 0.3] {
            let off = |p: V3| [p[0], p[1], p[2] + s];
            let open = [0.0, 0.0, s.signum()];
            l.edge("hubba", off(end), off(top), open);
            l.edge("hubba", off(top), off(low), open);
        }
    }
    for (z, open) in [(z0, -1.0), (z1, 1.0)] {
        l.edge("plaza ledge", [x0, high, z], [x1, high, z], [0.0, 0.0, open]);
    }
    for (za, zb) in [(z0, mid - wide / 2.0 - 0.6), (mid + wide / 2.0 + 0.6, z1)] {
        l.edge("plaza ledge", [x0, high, za], [x0, high, zb], [-1.0, 0.0, 0.0]);
    }
    for (za, zb) in [(z0, mid - bank), (mid + bank, z1)] {
        l.edge("plaza ledge", [x1, high, za], [x1, high, zb], [1.0, 0.0, 0.0]);
    }
    // Boxes to grind and pads to manual: from their near end, how long and how high, how wide.
    for (name, [x, z], h, long, high, wide) in &pl.blocks {
        let i = l.put(Piece::wide(name.as_str(), Kind::Block, at(*x, *z), *h, Outline::block(*long, *high), wide / 2.0));
        l.ledges(i);
    }
    // Rails: a flat one, a round bar, a kinked one; and one out toward the crater, at a slant; and out in the open, where they are on the way from one ramp to another.
    for (name, a, b) in pl.rails.iter().filter(|r| r.0 != "pipeline" && r.0 != "beam rail") {
        l.rail(name.as_str(), *a, *b);
    }
    // The lot, out the south gate: its fences each side and the containers along its back; the line over the roofs; the quarter on
    // the east fence; a rail and a ledge.
    let ([lx0, lz0], [lx1, _]) = pl.lot;
    let (wide, high) = pl.boxes;
    // Its fences as high over the containers' roofs as a deck's are over it: the roofs and the quarter's deck come right up to them.
    // Thick, out past the lot, so that nobody riding along one can ever be in it: a thin one, met side on, can be gone into a step.
    for (x, from) in [(lx0 - 0.26, south - back), (lx1 - 0.04, south - big_back)] {
        l.put(Piece::wide("lot fence", Kind::Wall, at(x, (lz0 + wide + from) / 2.0), 0.0, Outline::block(0.3, high + FENCE), (from - lz0 - wide) / 2.0));
    }
    l.put(Piece::wide("stacked", Kind::Prop, at((lx0 + lx1) / 2.0, lz0 + wide), FRAC_PI_2, Outline::block(wide, 2.0 * high), (lx1 - lx0) / 2.0));
    let (x, z, run, gap) = pl.roofs;
    let (first, across) = (z - run, pl.lot_wide / 2.0);
    l.put(Piece::wide("container bank", Kind::Ramp, at(x, z), FRAC_PI_2, Outline::banks(run, wide, 0.0, high), across));
    l.put(Piece::wide("gap pallets", Kind::Prop, at(x, first - wide), FRAC_PI_2, Outline::block(gap, pl.piled), across));
    l.put(Piece::wide("container bank", Kind::Ramp, at(x, first - wide - gap), FRAC_PI_2, Outline::banks(0.0, wide, run, high), across));
    // The roofs' edges along the gap, angle iron on them, to grind.
    let (ea, eb) = (x - pl.angle_iron / 2.0, x + pl.angle_iron / 2.0);
    l.edge("container edge", [ea, high, first - wide], [eb, high, first - wide], [0.0, 0.0, -1.0]);
    l.edge("container edge", [eb, high, first - wide - gap], [ea, high, first - wide - gap], [0.0, 0.0, 1.0]);
    let (qx, qz) = pl.lot_quarter;
    l.put(Piece::wide("container quarter", Kind::Ramp, at(qx, qz), FRAC_PI_2, Outline::quarter(high - LOT_UP, QUARTER, LOT_UP, wide), across));
    for (name, a, b) in pl.rails.iter().filter(|r| r.0 == "beam rail") {
        l.rail(name.as_str(), *a, *b);
    }
    let ([x, z], long, high, wide) = pl.pallets;
    let i = l.put(Piece::wide("pallets", Kind::Block, at(x, z), FRAC_PI_2, Outline::block(long, high), wide / 2.0));
    l.ledges(i);
    // A low quarter pipe to turn round in, in the north-west.
    let ([x, z], r, turn, deck, wide) = pl.little_quarter;
    l.put(Piece::wide("little quarter", Kind::Ramp, at(x, z), PI, Outline::quarter(r, turn, 0.0, deck), wide / 2.0));
    for p in props() {
        let foot = on(at(p.at[0], p.at[1]), way(p.h), -p.half[0]);
        l.put(Piece::wide(p.name, Kind::Prop, foot, p.h, Outline::block(2.0 * p.half[0], p.high), p.half[1]));
    }
    l.done()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How long the way to somewhere takes to work out.
    #[test]
    #[ignore = "measures"]
    fn what_a_lie_costs() {
        LazyLock::force(&GROUND);
        for to in [[0.0, 0.0], [-3.2, 41.4], [27.0, -14.0]] {
            let t = std::time::Instant::now();
            let lie = GROUND.lie(to);
            println!("{to:?}: {:.2} ms; {:.1} m from the hill", t.elapsed().as_secs_f64() * 1e3, lie.left([39.0, 25.0]));
        }
    }

    /// A level's file that would stop the game, or have it go on for ever, isn't taken, and says why: what isn't a number, or is one
    /// too big; a size of nought or less, or too little to skate; a curve round too far; something outside the level; too many of
    /// something. The one it's built with is taken.
    #[test]
    fn a_wrong_level_is_refused() {
        if let Err(why) = parsed(LEVEL) {
            panic!("{why}");
        }
        // As it's written here, whatever its lines end in where it's checked out: Windows' ends would leave the edits below unmatched.
        let level = LEVEL.replace("\r\n", "\n");
        let many = format!("rails = [\n{}", "    [\"bar\", [0.0, 0.5, -20.0], [4.0, 0.5, -20.0]],\n".repeat(MOST));
        let wrong = [
            ("hill = [[39.0, 22.0], 7.0, 8.0, 8.0, 3.0, 12.0]", "hill = [[39.0, 22.0], 7.0, 8.0, 8.0, 3.0, -12.0]", "hill"),
            ("gap = [[-38.0, -32.0], 4.0, 1.4, 5.0, -30.0]", "gap = [[-38.0, -32.0], 4.0, 1.4, nan, -30.0]", "gap"),
            ("pyramid = [[-4.0, 15.0], 2.8, 3.4, 1.1]", "pyramid = [[-4.0, 15.0], 2.8, -3.4, 1.1]", "pyramid"),
            ("stairs = [13.0, 6.0, 3.6]", "stairs = [13.0, -6.0, 3.6]", "stairs"),
            ("crater = [[-37.0, -2.0], 10.0, 2.25]", "crater = [[-37.0, -2.0], 10.0, -0.5]", "crater"),
            ("crater = [[-37.0, -2.0], 10.0, 2.25]", "crater = [[-37.0, -2.0], 10.0, 4.0]", "crater"),
            ("crater = [[-37.0, -2.0], 10.0, 2.25]", "crater = [[-37.0, -2.0], 1e30, 2.25]", "crater"),
            ("wall = [3.0, 0.4, 2.0]", "wall = [3.0, inf, 2.0]", "wall"),
            ("spine_wide = 8.0", "spine_wide = 0.1", "spine_wide"),
            ("[\"flat rail\", [-22.0, 0.5, 1.0]", "[\"flat rail\", [nan, 0.5, 1.0]", "rails"),
            ("[\"flat rail\", [-22.0, 0.5, 1.0]", "[\"flat rail\", [-1e8, 0.5, 1.0]", "rails"),
            ("[\"round bar\", [12.0, 0.38, 0.0], [21.0, 0.38, 0.0]]", "[\"round bar\", [12.0, 0.38, 0.0], [12.1, 0.38, 0.0]]", "round bar"),
            ("[\"south wall\", \"south\", -43.0, -17.0, false]", "[\"south wall\", \"south\", -43.0, -42.9, false]", "walls"),
            ("[\"south wall\", \"south\", -43.0, -17.0, false]", "[\"south wall\", \"south\", -60.0, -17.0, false]", "walls"),
            ("[\"south pad\", [-24.0, -8.0]", "[\"south pad\", [-240.0, -8.0]", "south pad"),
            ("little_quarter = [[-26.5, 43.0]", "little_quarter = [[-26.5, 143.0]", "little_quarter"),
            ("east = 56.0", "east = 70.0", "east and north"),
            ("rails = [\n", &many, "rails"),
        ];
        for (was, to, said) in wrong {
            assert!(level.contains(was), "{was}");
            match parsed(&level.replacen(was, to, 1)) {
                Ok(_) => panic!("taken: {to}"),
                Err(why) => assert!(why.contains(said), "{to}: {why}"),
            }
        }
    }

    /// Every edge has nothing standing in its way, and nobody starts inside anything; the spines carry over, and the corners' lips go
    /// on into the walls'.
    #[test]
    fn it_all_fits_together() {
        let l = &*PARK;
        for r in &l.rails {
            for k in 1..10 {
                let mut p = r.at(r.long() * k as f32 / 10.0);
                p[1] += 0.12;
                let (d, _, i) = l.apart(p);
                assert!(d > 0.05, "{} ({:?}): {d} from {:?}", r.name, p, i.map(|i| l.pieces[i].name));
            }
        }
        for &([x, z], _) in &plan().starts {
            assert!(l.apart([x, 0.8, z]).0 > 0.7, "a start at {x}, {z}");
        }
        let open = &plan().open;
        for &[x, z] in open {
            assert!(l.apart([x, 0.8, z]).0 > 0.7, "open ground at {x}, {z}");
        }
        // From anywhere open to anywhere else there's a way, on foot, and so for him.
        for &a in open {
            assert!(GROUND.way(a, open[0]).is_some(), "no way from {a:?}, from {}", GROUND.stands(a));
        }
        let over = l.lips.iter().filter(|p| p.over.is_some()).count();
        assert_eq!(over, 12, "lips to carry over");
        assert!(l.lips.len() > 30 && l.rails.len() > 50, "{} lips, {} edges", l.lips.len(), l.rails.len());
    }
}
