//! The sets of P&D's music video, "I'M A LIVIN' IN A CORNELL BOX" (pms/src/money/musical/): a Cornell box built as a stage, its
//! walls falling at the turn into a dark arena; their shapes, what each face is painted, and how each piece moves. And the light
//! the box is lit by, baked on the viewer's PC by NOVIDEO's tracer as the jacket's room is (`stage`), and the arena as Jetsung
//! Wang's jacket reflects it after the turn (`jacket`).
//!
//! Stage space, the people's own: metres, x to the right as the house sees it (the red wall at -2.75, the green at 2.75), y up,
//! z upstage. The box's open front and the stage's lip are at z 0, the deck at y 0, the house's floor 1 m below it. Its numbers
//! are the box's (Cornell's at ten times its size) and the arena's plan, with the marks people stand on (`J_DJ`, `BOOTH`,
//! `PULPITS`, `CROWD`) and the rig the arena's lit by (`RIG`).
//!
//! - **Pieces** (`sets`): each a part of the sets that moves as one (`Moves`), drawn in the box, in the arena or in both
//!   (`Era`), its faces each a quad (a triangle's last two corners the same), in solid's order: its normal is the way the
//!   cross of its fourth corner less its first with its second less its first goes, and (u, v) run from its first corner to its
//!   second and to its fourth.
//! - **Paint** says what a face is: matte and lit by the stage's bake (`Paint::Baked`, its lightmap a part of one of `tiles`),
//!   matte and lit live (`Lit`), glowing (`Glow`), LEDs, Lena, a crack, a place for lettering, hazard stripes.
//! - **Motion** places them: the side walls falling outward to lie face up, the back wall and the ceiling flying up, the blocks
//!   sinking, the booth rising, each pulpit's lift; as P&D's `Set` has it, each 0 to 1 (`Piece::pose`).

mod arena;
pub mod card;
mod cornell;
pub mod jacket;
pub mod stage;
mod tracer;

use std::sync::LazyLock;

pub type V = [f32; 3];

pub(crate) fn add(a: V, b: V) -> V {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub(crate) fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub(crate) fn mul(a: V, k: f32) -> V {
    [a[0] * k, a[1] * k, a[2] * k]
}

pub(crate) fn dot(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(crate) fn cross(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

pub(crate) fn norm(a: V) -> V {
    mul(a, 1.0 / dot(a, a).sqrt().max(1e-12))
}

pub(crate) fn lerp(a: V, b: V, k: f32) -> V {
    add(a, mul(sub(b, a), k))
}

// --- The plan ---------------------------------------------------------------------------------------------------------------

/// The box inside: half its width, its height and its depth (Cornell's, ten times over); its walls' thickness.
pub const HALF: f32 = 2.75;
pub const HIGH: f32 = 5.5;
pub const DEEP: f32 = 5.5;
pub const WALL: f32 = 0.12;
/// The house's floor, under the stage's deck at 0.
pub const HOUSE: f32 = -1.0;
/// When the box's walls fall, ms into the song.
pub const TURN: i32 = 100_000;

/// Where Jetsung stands at the decks after the turn (x, z), and the height the arena's reflected in his jacket from (`jacket`).
pub const J_DJ: [f32; 2] = [0.0, 2.0];
pub const J_CHEST: f32 = 1.35;
/// The DJ booth's middle (x, z), its width, depth and height.
pub const BOOTH: [f32; 2] = [0.0, 1.55];
pub const BOOTH_SIZE: V = [1.6, 0.6, 1.06];
/// The pulpits (x, z), Samuel's (camera-left) and Darius's, each turned this far in, toward the middle; how far their lifts rise.
pub const PULPITS: [[f32; 2]; 2] = [[-4.0, 0.9], [4.0, 0.9]];
pub const PULPIT_TURN: f32 = 25.0 * std::f32::consts::PI / 180.0;
pub const LIFT_RISE: f32 = 0.6;
/// The trap cut through each side wall, which lies under its pulpit once the wall's down: from and to along the wall (z), and
/// up it (as it stands).
pub const TRAP: [f32; 4] = [0.2, 1.6, 0.55, 1.95];
/// How far the blocks sink, the back wall and the ceiling fly, and the booth and the podiums rise from (below the deck, out of
/// sight).
pub const SINK: f32 = 3.5;
pub const FLY: f32 = 14.0;
pub const BOOTH_FROM: f32 = 1.1;
pub const PODIUM_FROM: f32 = 0.55;

/// The crowd's rows, front to back: how far downstage (z), the floor they stand on (y), how many across, and how far apart; odd
/// rows are set over by half of that. The first four on the house's floor, the rest each on a riser of its own (`RISER`).
pub const CROWD: [(f32, f32, u16, f32); 12] = [
    (-1.4, HOUSE, 15, 0.7),
    (-2.2, HOUSE, 15, 0.7),
    (-3.0, HOUSE, 15, 0.7),
    (-3.8, HOUSE, 15, 0.7),
    (-4.8, HOUSE + 0.4, 17, 0.7),
    (-5.7, HOUSE + 0.8, 19, 0.7),
    (-6.6, HOUSE + 1.2, 21, 0.7),
    (-7.5, HOUSE + 1.6, 23, 0.7),
    (-8.4, HOUSE + 2.0, 25, 0.7),
    (-9.3, HOUSE + 2.4, 25, 0.7),
    (-10.2, HOUSE + 2.8, 25, 0.7),
    (-11.1, HOUSE + 3.2, 25, 0.7),
];
/// How deep each riser is, front to back, its row standing in its middle; and how wide the house is (x, either way).
pub const RISER: f32 = 0.9;
pub const HOUSE_HALF: f32 = 9.5;

/// Each place in the crowd: its row, where across it, and where the mouse there stands (its feet).
pub fn crowd() -> Vec<(usize, usize, V)> {
    let mut out = Vec::new();
    for (row, (z, y, n, apart)) in CROWD.iter().enumerate() {
        let over = if row % 2 == 1 { apart / 2.0 } else { 0.0 };
        for k in 0..usize::from(*n) {
            let x = (k as f32 - (f32::from(*n) - 1.0) / 2.0) * apart + over;
            out.push((row, k, [x, *y, *z]));
        }
    }
    out
}

/// A lamp of the arena's rig (24 of them): its name, where its light comes from, where it's
/// aimed when it's not moved, its cone's edge and its full middle (degrees), how far its light reaches and how it falls off (as
/// solid's `Spot` takes them), and whether it has a body hung on the rig (a follow spot's behind every camera; the LED walls'
/// spill has none).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fixture {
    pub name: &'static str,
    pub at: V,
    pub aim: V,
    pub edge: f32,
    pub full: f32,
    pub reach: f32,
    pub fall: f32,
    pub body: bool,
}

#[allow(clippy::too_many_arguments)]
const fn fixture(name: &'static str, at: V, aim: V, edge: f32, full: f32, reach: f32, fall: f32, body: bool) -> Fixture {
    Fixture { name, at, aim, edge, full, reach, fall, body }
}

/// The rig, aimed as it is when nothing's cued (the beams fanned out). The beams hang under the upstage
/// truss (y 9.8); the washes and the blinders on the front truss, the mid truss being cut in two halves for the ceiling to fly
/// through; the hair lights on those halves, over the pulpits; the chorus's backlights on the deck upstage of the chorus line.
/// What's aimed at the house is aimed a metre lower, the house's floor being a metre under the deck.
pub const RIG: [Fixture; 24] = [
    fixture("B1", [-7.0, 9.35, 7.6], [-21.0, 12.0, -20.0], 3.0, 1.5, 40.0, 0.004, true),
    fixture("B2", [-5.0, 9.35, 7.6], [-15.0, 12.0, -20.0], 3.0, 1.5, 40.0, 0.004, true),
    fixture("B3", [-3.0, 9.35, 7.6], [-9.0, 12.0, -20.0], 3.0, 1.5, 40.0, 0.004, true),
    fixture("B4", [-1.0, 9.35, 7.6], [-3.0, 12.0, -20.0], 3.0, 1.5, 40.0, 0.004, true),
    fixture("B5", [1.0, 9.35, 7.6], [3.0, 12.0, -20.0], 3.0, 1.5, 40.0, 0.004, true),
    fixture("B6", [3.0, 9.35, 7.6], [9.0, 12.0, -20.0], 3.0, 1.5, 40.0, 0.004, true),
    fixture("B7", [5.0, 9.35, 7.6], [15.0, 12.0, -20.0], 3.0, 1.5, 40.0, 0.004, true),
    fixture("B8", [7.0, 9.35, 7.6], [21.0, 12.0, -20.0], 3.0, 1.5, 40.0, 0.004, true),
    fixture("W1", [-4.5, 7.55, -4.0], [-4.5, 0.0, 1.5], 30.0, 18.0, 16.0, 0.05, true),
    fixture("W2", [-1.5, 7.55, -4.0], [-1.5, 0.0, 1.5], 30.0, 18.0, 16.0, 0.05, true),
    fixture("W3", [1.5, 7.55, -4.0], [1.5, 0.0, 1.5], 30.0, 18.0, 16.0, 0.05, true),
    fixture("W4", [4.5, 7.55, -4.0], [4.5, 0.0, 1.5], 30.0, 18.0, 16.0, 0.05, true),
    fixture("F1", [-3.0, 7.0, -16.0], [-4.0, 2.05, 1.25], 4.5, 3.0, 30.0, 0.01, false),
    fixture("F2", [3.0, 7.0, -16.0], [4.0, 2.05, 1.25], 4.5, 3.0, 30.0, 0.01, false),
    fixture("F3", [0.0, 7.5, -16.0], [0.0, J_CHEST, J_DJ[1]], 4.5, 3.0, 30.0, 0.01, false),
    fixture("H1", [-4.0, 7.05, 2.5], [-4.0, 2.45, 1.25], 18.0, 10.0, 10.0, 0.08, true),
    fixture("H2", [4.0, 7.05, 2.5], [4.0, 2.45, 1.25], 18.0, 10.0, 10.0, 0.08, true),
    fixture("L1", [0.0, 5.2, 7.6], [0.0, -1.25, -1.0], 70.0, 35.0, 30.0, 0.01, false),
    fixture("L2", [-8.0, 4.5, 6.6], [-5.0, HOUSE, -6.0], 60.0, 30.0, 25.0, 0.02, false),
    fixture("L3", [8.0, 4.5, 6.6], [5.0, HOUSE, -6.0], 60.0, 30.0, 25.0, 0.02, false),
    fixture("A1", [-3.0, 7.55, -4.0], [-3.0, HOUSE, -9.0], 35.0, 20.0, 20.0, 0.02, true),
    fixture("A2", [3.0, 7.55, -4.0], [3.0, HOUSE, -9.0], 35.0, 20.0, 20.0, 0.02, true),
    fixture("X1", [-2.2, 0.3, 1.2], [-1.0, 4.0, -14.0], 12.0, 6.0, 25.0, 0.01, true),
    fixture("X2", [2.2, 0.3, 1.2], [1.0, 4.0, -14.0], 12.0, 6.0, 25.0, 0.01, true),
];

/// The teapot (Newell's, without its bottom): how big a unit of its patches is, where its foot's middle stands on the short block
/// (its spout toward -x), and where it comes up with the booth after the turn: on the deck behind it, at Jetsung's right foot,
/// where he keeps it under the decks out of the house's sight.
pub const TEAPOT_UNIT: f32 = 0.12;
pub const TEAPOT_ON_BLOCK: V = [0.35, 1.65, 1.35];
pub const TEAPOT_ON_BOOTH: V = [0.5, 0.0, 2.15];

// --- What a face is -------------------------------------------------------------------------------------------------------

/// A face: its four corners (a triangle's last two the same), the way it faces, and what it's painted.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SetFace {
    pub pts: [V; 4],
    pub n: V,
    pub paint: Paint,
}

/// Where a face's light is in the stage's bake: which of `tiles`, and the part of it the face covers (from its first corner, u
/// and v 0, to its third, both 1; as parts of the tile, 0 to 1 each way).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Map {
    pub tile: u16,
    pub from: [f32; 2],
    pub to: [f32; 2],
}

impl Map {
    /// All of tile `tile`.
    pub const fn whole(tile: u16) -> Map {
        Map { tile, from: [0.0, 0.0], to: [1.0, 1.0] }
    }

    /// (`u`, `v`) of the face as a part of its tile.
    pub fn uv(&self, u: f32, v: f32) -> [f32; 2] {
        [self.from[0] + (self.to[0] - self.from[0]) * u, self.from[1] + (self.to[1] - self.from[1]) * v]
    }
}

/// What a light that glows is, for how bright it's drawn: each follows its own light's level.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glow {
    /// The box's ceiling light (the KD layer's).
    Key,
    /// A footlight's lens, the left half's or the right's (FL, FR).
    Foot(u8),
    /// A lamp of the rig's lens, `RIG`'s number: its color when it's on, dark when it's off.
    Lens(u8),
    /// A pulpit's string of bulbs (0 Samuel's, 1 Darius's), and which bulb.
    Bulb(u8, u8),
    /// The coal glowing at the foot of a pulpit's shaft.
    Ember(u8),
    /// NOVID's lime, as bright always: the booth's and the podiums' edge strips.
    Lime,
    /// The booth's mixer's meters: which (0 the left, 1 the right) and which of its six, from the foot.
    Meter(u8, u8),
    /// Darius's banker's lamp, under its shade.
    Banker,
}

/// The LED screens: the main wall, the columns (left and right as the house sees them), and the strip on the booth's front.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Wall,
    Column(u8),
    Strip,
}

impl Screen {
    /// Its LEDs across and down.
    pub fn leds(self) -> (u16, u16) {
        match self {
            Screen::Wall => (40, 32),
            Screen::Column(_) => (16, 64),
            Screen::Strip => (36, 12),
        }
    }
}

/// What a face is painted.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Paint {
    /// Matte, lit by the stage's bake while the box stands (its lightmap, `map`), live once it's fallen: its color, sRGB.
    Baked { rgb: [u8; 3], map: Map },
    /// Matte, lit live: by a probe in the box, by the arena's light out of it.
    Lit([u8; 3]),
    /// As bright however it's lit: its color, and whose light it is.
    Glow { rgb: [u8; 3], of: Glow },
    /// LEDs of a screen: the first across and the first down (counted from the screen's top) that this face shows, and how many
    /// each way. Its u runs across the screen as the house sees it, its v up it.
    Led { screen: Screen, x: u16, y: u16, w: u16, h: u16 },
    /// Lena's picture in frame `frame` (0 on the red wall, 1 on the green): her bottom left at its first corner, her bottom right at
    /// its second, her top left at its fourth. Lit by its lightmap, in which she's baked a flat mid-gray.
    Lena { frame: u8, map: Map },
    /// A crack's segment, or a seam: the layer whose light it is (`stage::CB` or `CS`), and when it's drawn in (ms into the song).
    Crack { layer: u8, at: i32 },
    /// One of GEMM's matrices on the walls, for the digits to be lettered on: which, and when it starts.
    Matrix { k: u8, at: i32 },
    /// A pulpit's name panel, for its name to be lettered on: whose (0 Samuel's, 1 Darius's), its color, the letters'.
    Name { who: u8, rgb: [u8; 3], ink: [u8; 3] },
    /// NOVID's eye, unlit lime, on the back of the booth's laptop's lid.
    Eye,
    /// Hazard stripes, yellow and black, at 45 degrees.
    Hazard,
}

impl Paint {
    /// Its color, as near as it has one (the stripes' yellow; Lena and the LEDs gray).
    pub fn rgb(&self) -> [u8; 3] {
        match *self {
            Paint::Baked { rgb, .. } | Paint::Lit(rgb) | Paint::Glow { rgb, .. } | Paint::Name { rgb, .. } => rgb,
            Paint::Crack { .. } | Paint::Matrix { .. } | Paint::Eye => LIME,
            Paint::Hazard => HAZARD,
            Paint::Led { .. } | Paint::Lena { .. } => [128, 128, 128],
        }
    }
}

/// Which piece it is, for outlines (each its own number from 1) and for whoever draws it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u16)]
pub enum Id {
    Floor = 1,
    RedWall,
    GreenWall,
    BackWall,
    Ceiling,
    LightPanel,
    TallBlock,
    ShortBlock,
    Teapot,
    LenaRed,
    LenaGreen,
    Footlights,
    CracksBack,
    CracksCeiling,
    CracksRed,
    CracksGreen,
    Seam0,
    Seam1,
    Seam2,
    Seam3,
    Seam4,
    MatrixGreen,
    MatrixBack,
    MatrixBlock,
    MatrixRed,
    LidRed,
    LidGreen,
    Deck,
    DeckHatches,
    Lip,
    House,
    Barrier,
    KPodium,
    Risers,
    LedWall,
    LedColumns,
    Booth,
    BoothStrip,
    Podiums,
    PulpitSamuel,
    PulpitDarius,
    LiftSamuel,
    LiftDarius,
    ShaftSamuel,
    ShaftDarius,
    BulbsSamuel,
    BulbsDarius,
    Trusses,
    Lamps,
    Organ,
}

/// When a piece is drawn: always, till a moment (ms into the song: the box's back wall and ceiling till they've flown out,
/// `BOX_GONE`), or from one (the booth, the LED walls and the lifts from the turn).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Era {
    Always,
    Till(i32),
    From(i32),
}

impl Era {
    /// Whether it's drawn at `ms` into the song.
    pub fn at(self, ms: i32) -> bool {
        match self {
            Era::Always => true,
            Era::Till(end) => ms < end,
            Era::From(start) => ms >= start,
        }
    }
}

/// When what flies or sinks at the turn is gone: the back wall and the ceiling flown out of every shot, the blocks sunk.
pub const BOX_GONE: i32 = TURN + 1_000;

/// How a piece moves (`Piece::pose`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moves {
    Still,
    /// A side wall (-1 the red, 1 the green), hinged at its foot's inner edge, falling outward to lie face up on the deck.
    Falls(i8),
    /// A side wall's trap (0 the red's, under Samuel; 1 the green's): it falls with its wall, and once that's down it's the lid of
    /// pulpit `k`'s lift, and rides it.
    Lid(u8),
    /// The back wall and the ceiling (with its light), flying up.
    FliesBack,
    FliesCeiling,
    /// The blocks, sinking through the floor.
    Sinks,
    /// The teapot: on the short block, sinking with it; once that's gone, on the booth's top, coming up with it.
    Teapot,
    /// The booth, and the podiums, rising from under the deck.
    Rises,
    Podiums,
    /// What rides pulpit `k`'s lift: the pulpit, the platform, its gate, its string of bulbs.
    Lift(u8),
    /// Seam `k` (`SEAMS`), opening.
    Seam(u8),
}

/// Where the set's moving parts are: P&D's `Set` (pms/src/money/musical/mod.rs), field for field. Each 0 to 1 (1 the side walls
/// down, the back wall and ceiling flown, the blocks sunk, the booth risen, the cracks' seams open); past either end overshoots.
/// A pulpit's 1 is its lift up (`LIFT_RISE` over the flat), 0 its lift's top level with the flat, under 0 down its shaft (-5
/// at the shaft's foot): its lid falls with its wall and rides the lift only once the wall's down (`sides` 0.9 or more).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Motion {
    pub sides: f32,
    pub back: f32,
    pub ceiling: f32,
    pub blocks: f32,
    pub booth: f32,
    pub pulpits: [f32; 2],
    pub cracks: f32,
}

/// Where a piece is: what its points are turned (and, for a seam, stretched) by, and moved by after.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub m: [V; 3],
    pub t: V,
}

impl Pose {
    pub const STILL: Pose = Pose { m: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], t: [0.0; 3] };

    /// Where point `p` goes.
    pub fn at(&self, p: V) -> V {
        add([dot(self.m[0], p), dot(self.m[1], p), dot(self.m[2], p)], self.t)
    }

    /// Which way a face facing `n` faces.
    pub fn way(&self, n: V) -> V {
        norm([dot(self.m[0], n), dot(self.m[1], n), dot(self.m[2], n)])
    }

    /// Moved by `by`.
    fn moved(self, by: V) -> Pose {
        Pose { t: add(self.t, by), ..self }
    }

    /// Turned about the axis along z through `pivot` (x, y) by `a`, then moved by `by`.
    fn rolled(a: f32, pivot: [f32; 2], by: V) -> Pose {
        let (s, c) = a.sin_cos();
        let m = [[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]];
        let p = [pivot[0], pivot[1], 0.0];
        let turned = [dot(m[0], p), dot(m[1], p), dot(m[2], p)];
        Pose { m, t: add(sub(p, turned), by) }
    }

    /// Stretched `k` times along `a` (a direction), about the plane through `at` square to it.
    fn stretched(a: V, at: V, k: f32) -> Pose {
        let a = norm(a);
        let m = std::array::from_fn(|i| std::array::from_fn(|j| f32::from(u8::from(i == j)) + (k - 1.0) * a[i] * a[j]));
        Pose { m, t: mul(a, -(k - 1.0) * dot(at, a)) }
    }
}

/// A piece of the sets: which, when it's drawn, how it moves, and its faces where it is at rest (the box standing, the booth, the
/// podiums and the lifts down, the seams fully open).
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub id: Id,
    pub era: Era,
    pub moves: Moves,
    pub faces: Vec<SetFace>,
}

impl Piece {
    /// Where it is for `m`.
    pub fn pose(&self, m: &Motion) -> Pose {
        let fall = |side: f32| Pose::rolled(-side * std::f32::consts::FRAC_PI_2 * m.sides, [side * HALF, 0.0], [0.0, WALL * (std::f32::consts::FRAC_PI_2 * m.sides).sin().abs(), 0.0]);
        let up = |dy: f32| Pose::STILL.moved([0.0, dy, 0.0]);
        match self.moves {
            Moves::Still => Pose::STILL,
            Moves::Falls(side) => fall(f32::from(side)),
            Moves::Lid(k) => {
                let pose = fall(if k == 0 { -1.0 } else { 1.0 });
                if m.sides >= 0.9 { pose.moved([0.0, LIFT_RISE * m.pulpits[usize::from(k)], 0.0]) } else { pose }
            }
            Moves::FliesBack => up(FLY * m.back),
            Moves::FliesCeiling => up(FLY * m.ceiling),
            Moves::Sinks => up(-SINK * m.blocks),
            Moves::Teapot if m.blocks < 1.0 => up(-SINK * m.blocks),
            Moves::Teapot => up(BOOTH_FROM * (m.booth - 1.0)).moved(sub(TEAPOT_ON_BOOTH, TEAPOT_ON_BLOCK)),
            Moves::Rises => up(BOOTH_FROM * (m.booth - 1.0)),
            Moves::Podiums => up(PODIUM_FROM * (m.booth - 1.0)),
            Moves::Lift(k) => up(LIFT_RISE * m.pulpits[usize::from(k)]),
            Moves::Seam(k) => {
                let (at, across) = cornell::seam_line(usize::from(k));
                Pose::stretched(across, at, (SEAM_SHUT + (SEAM_OPEN - SEAM_SHUT) * m.cracks.clamp(0.0, 1.0)) / SEAM_OPEN)
            }
        }
    }

    /// Its faces where `m` puts them.
    pub fn placed(&self, m: &Motion) -> Vec<SetFace> {
        let pose = self.pose(m);
        self.faces.iter().map(|f| SetFace { pts: f.pts.map(|p| pose.at(p)), n: pose.way(f.n), ..*f }).collect()
    }
}

/// How wide the seams are, shut (as they start to open) and open (as they're built).
pub const SEAM_SHUT: f32 = 0.02;
pub const SEAM_OPEN: f32 = 0.06;

/// A lightmap tile of the stage's bake: the face it's laid over as the box stands (its corners, as a face's, the light's (u, v)
/// with them), its texels across (u) and down (v), what it gives back (the face's color), and its piece.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tile {
    pub pts: [V; 4],
    pub n: V,
    pub w: u16,
    pub h: u16,
    pub rgb: [u8; 3],
    pub id: Id,
}

impl Tile {
    /// Where texel (`x`, `y`)'s middle is.
    pub fn texel(&self, x: u16, y: u16) -> V {
        cornell::bilinear(&self.pts, (f32::from(x) + 0.5) / f32::from(self.w), (f32::from(y) + 0.5) / f32::from(self.h))
    }
}

/// Colors that come up again and again: Cornell's white, red and green as P&D draws them; the box's outer faces; NOVID's lime;
/// hazard yellow; the arena's blacks.
pub const WHITE: [u8; 3] = [221, 219, 215];
pub const RED: [u8; 3] = [208, 72, 63];
pub const GREEN: [u8; 3] = [105, 179, 85];
pub const OUTER: [u8; 3] = [14, 14, 16];
pub const LIME: [u8; 3] = [150, 214, 44];
pub const HAZARD: [u8; 3] = [250, 200, 40];
pub const DECK: [u8; 3] = [26, 24, 32];
pub const BLACK: [u8; 3] = [20, 20, 24];

/// The sets: every piece, and the stage's lightmap tiles.
struct Sets {
    pieces: Vec<Piece>,
    tiles: Vec<Tile>,
}

static SETS: LazyLock<Sets> = LazyLock::new(|| {
    let mut tiles = Vec::new();
    let mut pieces = cornell::pieces(&mut tiles);
    pieces.extend(arena::pieces());
    Sets { pieces, tiles }
});

/// Every piece of the sets, the box's first, at rest.
pub fn sets() -> &'static [Piece] {
    &SETS.pieces
}

/// The piece `id`.
pub fn piece(id: Id) -> &'static Piece {
    SETS.pieces.iter().find(|p| p.id == id).expect("every Id has its piece")
}

/// The stage's lightmap tiles, in the bake's order: each face that's `Paint::Baked` (or Lena) lies over a part of one.
pub fn tiles() -> &'static [Tile] {
    &SETS.tiles
}

/// The teapot cut `cuts` by `cuts` a patch, standing on the short block (`TEAPOT_ON_BLOCK`), each face painted `rgb`: 4 for the
/// pop-out, 8 close up, 2 on a set. Its patches don't all wind the same way, so its faces each face out of it as near as its middle
/// says (`Teapot`'s, in `sets`, is cut 4 by 4).
pub fn teapot(cuts: usize, rgb: [u8; 3]) -> Vec<SetFace> {
    let patches = crate::patches(crate::TEAPOT).expect("the teapot's patches are as they were posted");
    let mid = [0.0, 1.5 * TEAPOT_UNIT, 0.0];
    let at = |p: [f64; 3]| -> V {
        // Turned half round: its spout, which the patches have toward +x, toward -x.
        add([-(p[0] as f32) * TEAPOT_UNIT, p[1] as f32 * TEAPOT_UNIT, -(p[2] as f32) * TEAPOT_UNIT], TEAPOT_ON_BLOCK)
    };
    let mut out = Vec::new();
    for p in &patches {
        let pt = |i: usize, j: usize| at(crate::on_patch(p, j as f64 / cuts as f64, i as f64 / cuts as f64));
        for i in 0..cuts {
            for j in 0..cuts {
                let (a, b, c, d) = (pt(i, j), pt(i, j + 1), pt(i + 1, j + 1), pt(i + 1, j));
                for t in [[a, b, c], [a, c, d]] {
                    let n = cross(sub(t[2], t[0]), sub(t[1], t[0]));
                    if dot(n, n) < 1e-12 {
                        continue;
                    }
                    let centre = mul(add(add(t[0], t[1]), t[2]), 1.0 / 3.0);
                    let out_of = sub(centre, add(TEAPOT_ON_BLOCK, mid));
                    let (t, n) = if dot(n, out_of) < 0.0 { ([t[0], t[2], t[1]], mul(n, -1.0)) } else { (t, n) };
                    out.push(SetFace { pts: [t[0], t[1], t[2], t[2]], n: norm(n), paint: Paint::Lit(rgb) });
                }
            }
        }
    }
    out
}

// --- Builders ---------------------------------------------------------------------------------------------------------------

/// A face from its corners, facing the way they say (solid's order).
pub(crate) fn face(pts: [V; 4], paint: Paint) -> SetFace {
    let n = cross(sub(pts[3], pts[0]), sub(pts[1], pts[0]));
    let n = if dot(n, n) > 1e-12 { n } else { cross(sub(pts[2], pts[0]), sub(pts[1], pts[0])) };
    SetFace { pts, n: norm(n), paint }
}

/// A face from its corners, the other way round: facing away from the way they say.
pub(crate) fn back_of(f: SetFace) -> SetFace {
    SetFace { pts: [f.pts[1], f.pts[0], f.pts[3], f.pts[2]], n: mul(f.n, -1.0), ..f }
}

/// A box's sides as solid has them (`SIDES`): front (-z), back, left (-x), right, top, bottom, each as `paint` says (None: no
/// face there), its corners in its own space (`lo` to `hi`) put where `place` says.
pub(crate) fn cuboid(lo: V, hi: V, place: &dyn Fn(V) -> V, paint: &dyn Fn(usize) -> Option<Paint>) -> Vec<SetFace> {
    const SIDES: [[usize; 4]; 6] = [[0, 1, 3, 2], [5, 4, 6, 7], [4, 0, 2, 6], [1, 5, 7, 3], [2, 3, 7, 6], [4, 5, 1, 0]];
    let corner = |c: usize| place([if c & 1 != 0 { hi[0] } else { lo[0] }, if c & 2 != 0 { hi[1] } else { lo[1] }, if c & 4 != 0 { hi[2] } else { lo[2] }]);
    SIDES.iter().enumerate().filter_map(|(k, idx)| paint(k).map(|p| face(idx.map(corner), p))).collect()
}

/// A box, all its sides `paint`, from `lo` to `hi` where it stands.
pub(crate) fn block(lo: V, hi: V, paint: Paint) -> Vec<SetFace> {
    cuboid(lo, hi, &|p| p, &|_| Some(paint))
}

/// A box standing with its foot's middle at `foot`, `half` its width (x) and depth (z), `high` tall, turned `turn` about the
/// upright (toward +x from facing -z, as a person is), each side as `paint` says.
pub(crate) fn turned_block(foot: V, half: [f32; 2], high: f32, turn: f32, paint: &dyn Fn(usize) -> Option<Paint>) -> Vec<SetFace> {
    cuboid([-half[0], 0.0, -half[1]], [half[0], high, half[1]], &|p| add(foot, spun(p, turn)), paint)
}

/// `p` turned `turn` about the upright through the origin: what faced -z then faces as far toward +x.
pub(crate) fn spun(p: V, turn: f32) -> V {
    let (s, c) = turn.sin_cos();
    [p[0] * c - p[2] * s, p[1], p[0] * s + p[2] * c]
}

/// A beam of square section `thick`, from `a` to `b`.
pub(crate) fn beam(a: V, b: V, thick: f32, paint: Paint) -> Vec<SetFace> {
    let along = norm(sub(b, a));
    let other = if along[1].abs() > 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
    let s = norm(cross(along, other));
    let t = cross(s, along);
    let h = thick / 2.0;
    let len = dot(sub(b, a), along);
    let place = |p: V| add(a, add(add(mul(s, p[0]), mul(t, p[1])), mul(along, p[2])));
    cuboid([-h, -h, 0.0], [h, h, len], &place, &|_| Some(paint))
}

/// An upright prism of `sides` sides round (`x`, `z`), its radius `r`, from `y0` to `y1`: its sides, its top and (`foot`) its foot.
#[allow(clippy::too_many_arguments)]
pub(crate) fn prism(x: f32, z: f32, r: f32, y0: f32, y1: f32, sides: usize, paint: Paint, foot: bool) -> Vec<SetFace> {
    let at = |k: usize, y: f32| {
        let a = std::f32::consts::TAU * k as f32 / sides as f32;
        [x + r * a.cos(), y, z + r * a.sin()]
    };
    let mut out = Vec::new();
    for k in 0..sides {
        out.push(face([at(k + 1, y0), at(k, y0), at(k, y1), at(k + 1, y1)], paint));
        out.push(face([[x, y1, z], at(k + 1, y1), at(k, y1), at(k, y1)], paint));
        if foot {
            out.push(face([[x, y0, z], at(k, y0), at(k + 1, y0), at(k + 1, y0)], paint));
        }
    }
    out
}

#[cfg(test)]
mod tests;
