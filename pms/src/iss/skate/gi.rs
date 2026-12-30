//! Global illumination in the skate park (`[iss] gi`, and the key on Number One's card): the light of
//! the park's lamps, the Sun's and Earth's, and all of it bounced round the park, worked out on the processor in the background and
//! kept as lightmaps on the park's faces, the way a game level of 2000 or so was lit by radiosity while its maker went for coffee
//! and lunch; and light probes, for what moves through it.
//!
//! - **What's lit**: each of the park's faces that takes the light (`Mat::lit`), in tiles (`TILE` across, the face's own if it's
//!   smaller), each a grid of texels as fine as it's near the park (`TEXEL`: an eighth of a metre all over it, as Quake III's were a
//!   little over a third), from edge to edge of it. A ramp's curve is drawn in flats and lit as the curve it is (`rounded`), and what's
//!   on the edge of one tile is made the same as what's on the edge of the one beside it there, on the same face or the next round a
//!   curve (`weld`): the light goes on across them, rather than in steps from flat to flat. The painted pools under the street
//!   lamps go (`Lightmaps::hidden`): the lamps light the road themselves.
//! - **The light**: the Sun by day and Earth by night (moon.rs's `Light`); the lamps, never off, though what they light shows less
//!   by day (`lamplight`), each a spot: the street's (found as the undersides of their heads) and the floodlights over the park
//!   (park.rs's `floods`); whatever glows, each bit of it a light of its own (`Glow`: whatever's drawn unlit but paint, the neon,
//!   the signs and lightboxes, the shops' rooms and the town's windows, the tubes under a ceiling, far brighter than they look); the
//!   sky, faint, for there's none; and the light off the park itself.
//! - **Bounced as light** (`decode`): what comes straight from the lights is as bright as it's drawn, but it bounces as light does,
//!   not as a picture's numbers do: what's in shade is lit by what's lit beside it as brightly as it would be, and takes its color.
//!   What's baked is made a picture's numbers again for drawing (`encode`).
//! - **In rounds**: each (`round`) has every texel look at each light once and a few ways round it (`Plan::rays`), from somewhere
//!   else round the texel (`tent`) and at somewhere else on the light each time, all of a round's picks from one sequence so that none
//!   goes in step with another (`spread8`), its ways spread evenly over all the rounds' (`spread2`), and what it sees of the park lit
//!   as the rounds before left it. So the first rounds are rough and have bounced once or twice, and each
//!   after is the finer for all those before it: shadows soft at their edges, as many bounces as there are rounds. The park and
//!   what's round it (`NEAR_OUT`) get all of them (`Plan::rounds`), worked through first; what's further off, seen small, a quarter
//!   (`Plan::far`).
//! - **Nothing's seen from behind**, by a ray as by a camera: the ground under a crate is lit as if it weren't there, rather than
//!   black, and no black comes out from under the crate's edge.
//! - **Too thin to shadow**: a rail's bar and posts and a floodlight's mast (park.rs's `THIN`), 6 to 24 cm across, would cast a
//!   smear a texel or two wide, blotchy along it. They're in no light's way here (`Tri::thin`), though what bounces off them still
//!   counts; they cast their own as a skater does, sharp, on the card's picture (shade.rs).
//! - **When**: whenever the light's moved enough to show (`Key`: the Sun or Earth a degree, day or night a step);
//!   what was baked last is drawn till the next is done, and kept on disk for the next time PimpMyShell starts (`keep`),
//!   which bakes only if the light's moved since. Out of the way of what's drawn (`Pace::gentle`): on a quarter of the threads,
//!   each resting as long as it works, below everything else and in efficiency mode, and not in the first `FIRST_WAIT` a TV
//!   draws the park, if there's light from before to show till then; the first time it's ever run there's none, and it's begun at
//!   once. What it works with (`Prep`) is made for it and let go after.
//! - **Shown as it's worked out** (`Showing`): the first time, the light goes out over the park from his spot, the lamps' straight
//!   and then what bounces, and clears; a bake there's light before turns that into its own, a little at a time. PTV has a meter up
//!   meanwhile (`working`: how far it is, and at what).
//! - **Drawn** by solid (`tri`: a texel's light, blended between four, for every pixel) and, on the card, by the graphics card
//!   (gpu3d's atlas); kept packed, a channel's nine bits under an exponent the three share, as the card reads it (light.rs's `pack`),
//!   a quarter of the room of three floats. What moves (him, the crew, the traffic) takes the light of the probe nearest his hips (`Lightmaps::probe_at`):
//!   an ambient cube, the light from each of the six ways, with the Sun's and Earth's own on top.

use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, Ordering};
use std::sync::{Arc, LazyLock, Mutex, PoisonError, RwLock, Weak};

use pms_draw::light::{self, ATLAS_W, Baked, EARTH, FaceLight, Light, Map, SUN, Tile, pack, unpack};
use pms_draw::solid::{Ctx, Face, V3, add, cross, dot, lit, mul, norm, sub};

use super::park;

mod card;

/// A texel's side, in metres, by how far its tile is out of the park (`out_of_park`): wherever a camera goes, the finest; the road and
/// the shops across it, seen close from it, the next; the city and the Moon after.
const TEXEL: [(f32, f32); 5] = [(0.0, 0.125), (15.0, 0.25), (40.0, 0.5), (90.0, 1.2), (f32::MAX, 5.0)];

/// How far `p` is out of the park, along the ground: from the backs of its walls' decks (the big wall's, the deeper), and from the
/// road's near side to the north. The lot out of the south gate is in it.
fn out_of_park(p: V3) -> f32 {
    let pl = pms_skate::park::plan();
    let ([x0, z0], [x1, z1]) = pl.lot;
    if (x0..=x1).contains(&p[0]) && (z0..=z1).contains(&p[2]) {
        return 0.0;
    }
    let back = pl.big.0 + pl.big.2;
    let dx = (pl.west - back - p[0]).max(p[0] - pl.east - back).max(0.0);
    let dz = (pl.south - back - p[2]).max(p[2] - pl.railing.2 - 1.6).max(0.0);
    dx.hypot(dz)
}
/// A tile's side, in metres, at most, for a face that comes within `TILE_NEAR` of his spot, and for one that doesn't; its texels
/// across, at most.
const TILE: (f32, f32) = (8.0, 128.0);
const TILE_NEAR: f32 = 120.0;
const TILE_MOST: usize = 64;
/// The longest a piece of a face is, for the rays (a face that's bigger is cut up for them, so that the tree can tell its parts
/// apart: the Moon's ground, hundreds of metres across, would otherwise be in the way of every ray).
const PIECE: f32 = 16.0;
/// How much a bake does: how many rounds the park and what's round it get (`NEAR_OUT`), and how many everything further off, which
/// is seen small, and only from far; how many ways each texel looks in each, and how many each probe's side does; how many times
/// what's bounced is smoothed within its tiles, the last of its noise; and, for a slow card, how long it may work (the card's own
/// time) before it's good enough, if it's been round `ENOUGH` times.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Plan {
    rounds: u32,
    far: u32,
    rays: u32,
    probe: u32,
    smooth: u32,
    most: std::time::Duration,
}
const ENOUGH: u32 = 12;

impl Plan {
    /// The graphics card's: each texel's hundreds of ways.
    const CARD: Plan = Plan { rounds: 96, far: 24, rays: 12, probe: 96, smooth: 1, most: std::time::Duration::from_secs(40) };
    /// The processor's, with no card to bake on.
    const PROCESSOR: Plan = Plan { rounds: 5, far: 3, rays: 8, probe: 48, smooth: 2, most: std::time::Duration::MAX };

    /// For a light that moves again before the last bake's cold (a made-up Sun, sped up): a few rounds, so as to keep up.
    fn quick(self) -> Plan {
        let rounds = self.rounds.div_ceil(6).max(3);
        Plan { rounds, far: self.far.div_ceil(6).max(3).min(rounds), ..self }
    }
}
/// How far out of the park (`out_of_park`) a texel is one of those that get all of a bake's rounds: as far as its texels are fine.
const NEAR_OUT: f32 = 15.0;
/// How bright the sky's light is, by day and by night (the drawing's 1 being as bright as a face gets; the Sun's and Earth's are
/// `SUN` and `EARTH`): there's no air to light it, but a picture with black where the Sun doesn't reach looks wrong.
const SKY: (f32, f32) = (0.05, 0.03);
/// What a lamp's head gives off, seen, to what's lit by it bouncing (its color's times this); and a lit room or window.
const GLOW: f32 = 1.4;
/// What neon and a sign lit from inside give off: more than they look, as a tube's far brighter than its color.
const NEON: f32 = 2.6;
/// A light in a ceiling, the smaller the brighter: this much more than `GLOW`, a canopy's worth of panels next to nothing. And a
/// tube's.
const CEILING: f32 = 12.0;
const TUBE: f32 = 24.0;
/// How near what glows is left to the rays that happen on it (it's a big part of what they see), rather than looked at.
const NEAR_GLOW: f32 = 1.2;
/// How far from his spot what glows is looked at as a light: the city's windows aren't.
const GLOWS_TO: f32 = 420.0;
/// What a light from glowing things has to come to on a tile for it to be one of the tile's.
const SHOWS: f32 = 0.0012;
/// How far across a lamp's head and the Sun are, as their shadows' edges have it (half of it: in metres; as a tangent).
const HEAD: f32 = 0.22;
const SUN_WIDE: f32 = 0.007;
/// Its probes, for what moves: a grid over the park so far apart (m), so many each way from its corner; one at a body's middle over
/// whatever's there to stand on (a ramp's curve, a deck), and one so much higher, for somebody in the air.
const PROBE_STEP: f32 = 3.0;
const PROBES: (usize, usize) = (44, 47);
const PROBE_FROM: [f32; 2] = [-63.0, -84.0];
const PROBE_HIGH: f32 = 1.0;
const PROBE_OVER: f32 = 5.0;
/// How far off a surface a ray starts, not to meet it again.
const OFF: f32 = 0.01;

/// A picture's numbers as light (`decode`), and light as a picture's numbers (`encode`): what's drawn is as bright as a picture
/// shows it, the light that lights it as bright as it adds up. sRGB's, near enough.
const GAMMA: f32 = 2.2;

fn decode(x: f32) -> f32 {
    x.max(0.0).powf(GAMMA)
}

fn encode(x: f32) -> f32 {
    x.max(0.0).powf(1.0 / GAMMA)
}

/// How much of the Sun's light a bake has, for as low as it always is over the park: a camera set for the ground in it, whose walls
/// square to it would be past white but for `film`.
pub(super) const EXPOSED: f32 = 1.35;

/// A texel's light as it's drawn, a picture's numbers: what's near white and past it brought in under it little by little, as film
/// would have it, rather than cut off there.
fn film(x: f32) -> f32 {
    if x <= SHOULDER.0 { x } else { SHOULDER.0 + SHOULDER.1 * (1.0 - (-(x - SHOULDER.0) / SHOULDER.1).exp()) }
}
/// Where `film` begins to, and how much more there is past that.
const SHOULDER: (f32, f32) = (0.8, 0.3);

/// What a bake's for: the light as it'd show, to a degree and a step. A bake's done again when this changes.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub(crate) struct Key {
    sun: [i16; 3],
    earth: [i16; 3],
    day: i16,
    full: i16,
}

impl Key {
    pub(crate) fn of(l: &Light) -> Key {
        let (day, full) = ((l.sun.1 * 40.0).round() as i16, (l.earth.1 * 40.0).round() as i16);
        // Which way one is that gives no light doesn't matter: the Sun going round under the horizon all night, Earth by day.
        let q = |v: V3, much: i16| if much == 0 { [0; 3] } else { v.map(|c| (c * 57.3).round() as i16) };
        Key { sun: q(l.sun.0, day), earth: q(l.earth.0, full), day, full }
    }
}

/// How bright a face looks in the Sun's light or Earth's, a picture's numbers, whose way is `c` of square on to it: it gets that much
/// of the light (`encode`). Over the park they're always low (moon.rs), and the ground in them is a good deal brighter than `c`.
pub(super) fn slant(c: f32) -> f32 {
    encode(c)
}

/// How much of the lamps' light shows with the Sun right overhead: they're on day and night, but a camera stops down by day, or the
/// two lights together would have the park white. And how bright the Sun has the ground when it's stopped down all the way.
const BY_DAY: f32 = 0.6;
const BRIGHT: f32 = 0.75;

/// How much of the lamps' light shows, in `l`: all of it at night, and less by day, by how much the Sun lights the ground.
pub(crate) fn lamplight(l: &Light) -> f32 {
    1.0 - (1.0 - BY_DAY) * l.sun.1 * (slant(l.sun.0[1]) / BRIGHT).min(1.0)
}

/// A lamp: where its light comes from, the way it's aimed, the cosines of the spot's edge and of its full middle, and its light
/// (as bright as it lights what faces it square on from a metre off).
#[derive(Clone, Copy, Debug)]
struct Lamp {
    p: V3,
    dir: V3,
    edge: f32,
    full: f32,
    light: [f32; 3],
}

/// A triangle of the park's (each face is two, or two for each piece it's cut into), as the rays meet it: its first corner and two
/// edges from it, its face, and where its corners are across the face (solid's `UV`); and whether it's of something too thin to
/// shadow (park.rs's `THIN`), which is in nothing's way to a light, casting its shadows itself as it's drawn, though light bounces off
/// it.
#[derive(Clone, Copy)]
struct Tri {
    v0: V3,
    e1: V3,
    e2: V3,
    face: u32,
    uv: [[f32; 2]; 3],
    thin: bool,
}

/// Whether `f` is of something too thin to shadow (park.rs's `THIN`): all of it in one of its limbs, near enough.
fn thin(f: &Face) -> bool {
    let from = |p: V3, a: V3, b: V3| {
        let ab = sub(b, a);
        let t = (dot(sub(p, a), ab) / dot(ab, ab).max(1e-12)).clamp(0.0, 1.0);
        let off = sub(p, add(a, mul(ab, t)));
        dot(off, off).sqrt()
    };
    let p0 = f.pts[0];
    park::THIN.iter().any(|t| (0..3).all(|k| (t.lo[k]..=t.hi[k]).contains(&p0[k])) && t.limbs.iter().any(|(a, b, r)| f.pts.iter().all(|p| from(*p, *a, *b) <= r * 1.5 + 0.005)))
}

/// A node of the tree the triangles are found by: its box, and its triangles (`count` of them from `first`), or, with none, its
/// children (the next node, and `first`).
#[derive(Clone, Copy)]
struct Node {
    lo: V3,
    hi: V3,
    first: u32,
    count: u32,
}

/// A node of the tree as the rays walk it (`meet`): its four children's boxes side by side, so that one instruction tries the
/// four (`b`: the lows of each way, x, y and z, then the highs), and what each child is: another node (`kid`, its place), or
/// triangles (`count` of them from `kid`). Made of `Node`s by `wide`, some levels of theirs left out. A child that isn't there has
/// a box that's nowhere (its lows infinitely high, its highs infinitely low), which no ray enters. 128 bytes.
#[derive(Clone, Copy)]
#[repr(C, align(16))]
struct Node4 {
    b: [[f32; 4]; 6],
    kid: [u32; 4],
    count: [u32; 4],
}

/// A tile on its face: the face's corners and the way it faces, which of the face's tiles it is (across, down) of how many.
#[derive(Clone, Copy)]
struct Patch {
    pts: [V3; 4],
    n: V3,
    of: [f32; 4],
}

impl Patch {
    /// Where (`x`, `y`) of `w` and `h` across and down it is: just off the face.
    fn at(&self, x: f32, y: f32, w: f32, h: f32) -> V3 {
        add(self.on(x, y, w, h), mul(self.n, OFF))
    }

    /// Where (`x`, `y`) of `w` and `h` across and down it is, on the face.
    fn on(&self, x: f32, y: f32, w: f32, h: f32) -> V3 {
        let [a, b, tx, ty] = self.of;
        on_quad(&self.pts, (a + x / w) / tx, (b + y / h) / ty)
    }
}

/// A texel: which way what it's of faces there (a curve's own way, where it's on one), and its tile.
#[derive(Clone, Copy)]
struct Texel {
    n: V3,
    tile: u32,
}

/// A bit of what glows: a triangle, the way it faces, how much of its light's (`Light_`) area is in it and those before it.
#[derive(Clone, Copy)]
struct Bit {
    v0: V3,
    e1: V3,
    e2: V3,
    n: V3,
    up_to: f32,
}

/// What glows, as one light: bits of one color near each other that face the same way (a sign's letters, a wall's windows), from
/// `first` for `count`; what it gives off, its area, the middle of it, how far that goes round, and the way it faces.
#[derive(Clone, Copy)]
struct Glow {
    rgb: [f32; 3],
    area: f32,
    first: u32,
    count: u32,
    mid: V3,
    r: f32,
    n: V3,
}

/// What a face is to the light: how much it gives back (its color's, its texture's on average, as light); what it gives off itself
/// (a lamp's head, while the lamps are on, as it's drawn), and whether it's one of the lights looked at (`Glow`); or nothing (a
/// painted pool, which goes).
#[derive(Clone, Copy)]
enum Stuff {
    Gives([f32; 3]),
    Glows([f32; 3], bool),
    Gone,
}

/// How the park's light is laid out: its faces' maps and tiles, how many texels all told, the faces that aren't drawn with it, and
/// where each probe is (the low ones, `PROBES`, a row after another, then those over them). What drawing with it takes, kept.
struct Laid {
    maps: Vec<Option<Map>>,
    tiles: Vec<Tile>,
    texels: usize,
    gone: Vec<bool>,
    probes: Vec<V3>,
    /// What the park's lit as, in a number (`print`).
    print: u64,
}

static LAID: LazyLock<Laid> = LazyLock::new(|| lay_out(&park::PARK));

/// The park as the light's worked out on it: its triangles and their tree; its tiles on their faces, and its texels; what each
/// face is; its lamps' heads; and what glows. Made for a bake and let go after (`prep`): it's a score of megabytes.
struct Prep {
    tris: Vec<Tri>,
    nodes: Vec<Node4>,
    patches: Vec<Patch>,
    texels: Vec<Texel>,
    /// The texels, those of the tiles nearest his spot first, the park's and what's round it (`NEAR_OUT`) before the rest: the order
    /// they're worked through, so that the light goes out from him; and how many of them are the park's and what's round it.
    order: Vec<u32>,
    near: usize,
    stuff: Vec<Stuff>,
    lamps: Vec<Lamp>,
    /// Each tile's lamps that may light any of its texels (`reaches`): for most, a few of them.
    lamps_for: Vec<Vec<u16>>,
    bits: Vec<Bit>,
    glows: Vec<Glow>,
    /// Each tile's of those that show on it (`shows`), each with how likely it and those before it are to be looked at.
    glows_for: Vec<Vec<(u32, f32)>>,
    /// Where texels on a tile's edge are on the edge of another's too (`seams`): each such texel, and that other's light there,
    /// between two of its texels and how far from the first to the second; in order of the texels.
    seams: Vec<(u32, u32, u32, f32)>,
}

/// The park made ready, or as it still is if another bake has it.
fn prep() -> Arc<Prep> {
    static HELD: Mutex<Weak<Prep>> = Mutex::new(Weak::new());
    let mut held = HELD.lock().unwrap_or_else(PoisonError::into_inner);
    held.upgrade().unwrap_or_else(|| {
        let made = Arc::new(make_ready(&park::PARK, &LAID));
        *held = Arc::downgrade(&made);
        made
    })
}

/// The light baked: what it's for, its number (each bake's another), every texel's (as the drawing has light: 1, as lit as a face
/// gets by day), the faces that aren't drawn with it, and the probes.
pub(crate) struct Lightmaps {
    pub number: u32,
    key: Key,
    /// Each texel's light, `pack`ed: a quarter of three floats.
    light: Vec<u32>,
    probes: Vec<[[f32; 3]; 6]>,
    /// As the graphics card has it (`atlas`), made with the bake, out of the way of what's drawn.
    atlas: (usize, Vec<u32>, Vec<[f32; 4]>),
}

/// As the drawing asks for it: of the park's faces (park.rs's `PARK`), in their order.
impl Baked for Lightmaps {
    fn number(&self) -> u32 {
        self.number
    }

    fn face(&self, face: usize) -> Option<FaceLight<'_>> {
        let laid = &*LAID;
        laid.maps.get(face).copied().flatten().map(|map| FaceLight { map, tiles: &laid.tiles, light: &self.light })
    }

    fn hidden(&self, face: usize) -> bool {
        LAID.gone.get(face).copied().unwrap_or(false)
    }

    fn atlas(&self) -> (usize, &[u32], &[[f32; 4]]) {
        (self.atlas.0, &self.atlas.1, &self.atlas.2)
    }
}

impl Lightmaps {
    /// The light from each of the six ways (+x, -x, +y, -y, +z, -z) at `p`, from the probes round it: the lamps', the sky's and
    /// what the park sends back, but not the Sun's or Earth's own, which a face facing them has on top (solid's `lit3`).
    pub(crate) fn probe_at(&self, p: V3) -> [[f32; 3]; 6] {
        let fx = ((p[0] - PROBE_FROM[0]) / PROBE_STEP).clamp(0.0, (PROBES.0 - 1) as f32);
        let fz = ((p[2] - PROBE_FROM[1]) / PROBE_STEP).clamp(0.0, (PROBES.1 - 1) as f32);
        let (x0, z0) = (fx as usize, fz as usize);
        let (x1, z1) = ((x0 + 1).min(PROBES.0 - 1), (z0 + 1).min(PROBES.1 - 1));
        let (kx, kz) = (fx - x0 as f32, fz - z0 as f32);
        // At each corner, between its two probes, by how high over what's there `p` is.
        let at = |x: usize, z: usize| {
            let k = z * PROBES.0 + x;
            let (low, high) = (self.probes[k], self.probes[k + PROBES.0 * PROBES.1]);
            let up = ((p[1] - LAID.probes[k][1]) / PROBE_OVER).clamp(0.0, 1.0);
            std::array::from_fn::<[f32; 3], 6, _>(|w| std::array::from_fn(|ch| low[w][ch] * (1.0 - up) + high[w][ch] * up))
        };
        let (a, b, c, d) = (at(x0, z0), at(x1, z0), at(x0, z1), at(x1, z1));
        std::array::from_fn(|k| std::array::from_fn(|ch| (a[k][ch] * (1.0 - kx) + b[k][ch] * kx) * (1.0 - kz) + (c[k][ch] * (1.0 - kx) + d[k][ch] * kx) * kz))
    }
}

/// The texels as the graphics card has them: an atlas `ATLAS_W` across, each tile where `ATLAS.places` says (shelf by shelf, the
/// tallest first), and how tall it came out.
struct Atlas {
    places: Vec<[u16; 2]>,
    h: usize,
}

static ATLAS: LazyLock<Atlas> = LazyLock::new(|| {
    let tiles = &LAID.tiles;
    let mut order: Vec<usize> = (0..tiles.len()).collect();
    order.sort_by_key(|i| std::cmp::Reverse((tiles[*i].h, tiles[*i].w)));
    let mut places = vec![[0u16; 2]; tiles.len()];
    let (mut x, mut y, mut shelf) = (0usize, 0usize, 0usize);
    for i in order {
        let (w, h) = (usize::from(tiles[i].w), usize::from(tiles[i].h));
        if x + w > ATLAS_W {
            (x, y, shelf) = (0, y + shelf, 0);
        }
        places[i] = [x as u16, y as u16];
        x += w;
        shelf = shelf.max(h);
    }
    Atlas { places, h: y + shelf }
});

impl Lightmaps {
    /// `light` as a bake leaves it, as light, for `key`, numbered `number`: made a picture's numbers, for drawing.
    fn of(number: u32, key: Key, light: Vec<[f32; 3]>, mut probes: Vec<[[f32; 3]; 6]>) -> Lightmaps {
        let light = light.iter().map(|c| pack(c.map(|x| film(encode(x))))).collect();
        probes.iter_mut().flatten().flatten().for_each(|x| *x = encode(*x));
        Lightmaps::made(number, key, light, probes)
    }

    /// `light` as it's drawn, packed, with its atlas made.
    fn made(number: u32, key: Key, light: Vec<u32>, probes: Vec<[[f32; 3]; 6]>) -> Lightmaps {
        let atlas = atlas_of(&light);
        Lightmaps { number, key, light, probes, atlas }
    }
}

fn atlas_of(light: &[u32]) -> (usize, Vec<u32>, Vec<[f32; 4]>) {
    let (tiles, at) = (&LAID.tiles, &*ATLAS);
    let mut px = vec![0u32; ATLAS_W * at.h.max(1)];
    for (t, place) in tiles.iter().zip(&at.places) {
        let (w, h) = (usize::from(t.w), usize::from(t.h));
        for y in 0..h {
            let row = (usize::from(place[1]) + y) * ATLAS_W + usize::from(place[0]);
            px[row..row + w].copy_from_slice(&light[t.at as usize + y * w..t.at as usize + (y + 1) * w]);
        }
    }
    let table = tiles.iter().zip(&at.places).map(|(t, p)| [f32::from(p[0]), f32::from(p[1]), f32::from(t.w), f32::from(t.h)]).collect();
    (at.h.max(1), px, table)
}

/// The six ways a probe looks.
const AXES: [V3; 6] = [[1.0, 0.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0], [0.0, 0.0, -1.0]];

// --- What's baked now, and asking for another --------------------------------------------------------------------------------

static NOW: RwLock<Option<Arc<Lightmaps>>> = RwLock::new(None);

/// `baked` is the park's light now (none: none's baked), for who asks here and for the drawing.
fn put(baked: Option<Arc<Lightmaps>>) {
    light::put(baked.clone().map(|b| b as Arc<dyn Baked>));
    *NOW.write().unwrap_or_else(PoisonError::into_inner) = baked;
}

/// When the park was first asked for its light, and how long after that the first bake waits.
static FIRST: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
const FIRST_WAIT: std::time::Duration = std::time::Duration::from_secs(10);
static BAKING: AtomicBool = AtomicBool::new(false);
static GEN: AtomicU32 = AtomicU32::new(0);

/// What's going on with the park's light, for Number One's card (`state`): nothing, waiting for a TV's first seconds, or a bake
/// on the graphics card or on the processor.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Doing {
    Nothing,
    Waiting,
    OnCard,
    OnProcessor,
}
/// How the light drawn now was made: on the card, on the processor, or kept from PimpMyShell's last run.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Made {
    Card,
    Processor,
    Kept,
}
/// `Doing`, as its number (its place in the enum).
static DOING: AtomicU8 = AtomicU8::new(0);

/// What a bake's at: getting the park ready (or the card's shaders), the light straight from the lamps, the Sun and what glows, what
/// bounces off the park (the first few rounds, each a bounce more), the rounds after those, each finer (which, of how many), the
/// light round whoever moves in it; or done.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum At {
    Ready,
    Straight,
    Bounce(u8),
    Finer(u8, u8),
    Round,
    Done,
}

/// What a bake's worked out on, for the meter: the graphics card (compute shaders, Direct3D 11's), or so many of the processor's
/// threads, of how many it has.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Device {
    Card,
    Processor(u16, u16),
}

impl Device {
    /// The processor's, as the daemon bakes on it (`Pace::gentle`).
    fn processor() -> Device {
        let all = std::thread::available_parallelism().map_or(1, |t| t.get());
        Device::Processor(Pace::gentle().threads.min(usize::from(u16::MAX)) as u16, all.min(usize::from(u16::MAX)) as u16)
    }
}

/// How far the bake that's on has got.
struct Far {
    at: At,
    /// What's being worked through: from how much of the bake, to how much (0 to 1); and how much of that's done.
    from: f32,
    to: f32,
    done: f32,
}
static FAR: std::sync::Mutex<Far> = std::sync::Mutex::new(Far { at: At::Ready, from: 0.0, to: 0.0, done: 0.0 });

/// The bake's at `at` now, which takes it from `from` to `to` (0 to 1).
fn reached(at: At, from: f32, to: f32) {
    if let Ok(mut f) = FAR.lock() {
        *f = Far { at, from, to, done: 0.0 };
    }
}

/// So much (0 to 1) of what it's at is done: never less than there was.
fn on_with_it(done: f32) {
    if let Ok(mut f) = FAR.lock() {
        f.done = f.done.max(done.clamp(0.0, 1.0));
    }
}

/// How long a bake's meter stays up once it's done, in ms, for it to be seen to be: on a quick card it's all over in less.
const SEEN_DONE: u128 = 1_400;

/// The light being baked, for the channel's meter: how far, in hundredths, at what, and on what; while one's on, and a moment
/// after it. (Not in a test: another's may be baking.)
pub(crate) fn working() -> Option<(u8, At, Device)> {
    if cfg!(test) {
        return None;
    }
    let on = |card: bool| if card { Device::Card } else { Device::processor() };
    match state() {
        (doing @ (Doing::OnCard | Doing::OnProcessor), _) => FAR.lock().ok().map(|f| (((f.from + (f.to - f.from) * f.done) * 100.0) as u8, f.at, on(doing == Doing::OnCard))),
        (Doing::Nothing, Some((how, _, since))) if how != Made::Kept && since.as_millis() < SEEN_DONE => Some((100, At::Done, on(how == Made::Card))),
        _ => None,
    }
}

/// Whether the last bake was the card's.
static LAST_ON_CARD: AtomicBool = AtomicBool::new(false);
/// The light drawn now: how it was made, how long that took, and when it was done.
static MADE: std::sync::Mutex<Option<(Made, std::time::Duration, std::time::Instant)>> = std::sync::Mutex::new(None);

fn doing(d: Doing) {
    DOING.store(d as u8, Ordering::Release);
}

/// What's going on with the park's light now; and how the light drawn was made, how long that took, and how long ago.
pub(crate) fn state() -> (Doing, Option<(Made, std::time::Duration, std::time::Duration)>) {
    let doing = match DOING.load(Ordering::Acquire) {
        1 => Doing::Waiting,
        2 => Doing::OnCard,
        3 => Doing::OnProcessor,
        _ => Doing::Nothing,
    };
    let made = MADE.lock().ok().and_then(|m| *m).map(|(how, took, at)| (how, took, at.elapsed()));
    (doing, made)
}

/// What's baked, if global illumination's on (`on`) and something is: the latest, whatever it's for. If it's not for `light`,
/// another bake's begun, unless one's going on. Off, what was baked is let go.
pub(crate) fn ask(light: &Light, on: bool) -> Option<Arc<Lightmaps>> {
    // In a test that hasn't asked for it, not used, and not let go either: another test may be using it.
    #[cfg(test)]
    if !TRYING.get() {
        return None;
    }
    if !on {
        put(None);
        return None;
    }
    FIRST.get_or_init(std::time::Instant::now);
    let key = Key::of(light);
    let now = current();
    if now.as_ref().is_none_or(|n| n.key != key) && !BAKING.swap(true, Ordering::AcqRel) {
        let (light, had) = (*light, now.is_some());
        let began = std::thread::Builder::new().name("gi bake".into()).spawn(move || {
            // Let go of, however it ends: a bake that panics doesn't leave the next one waiting for ever.
            struct Done;
            impl Drop for Done {
                fn drop(&mut self) {
                    doing(Doing::Nothing);
                    BAKING.store(false, Ordering::Release);
                }
            }
            let _done = Done;
            below_everything(true);
            // Begun with nothing baked: the light as it was last kept, if it's this park's, drawn while this one bakes; or, if
            // it's for this light, instead of baking at all.
            if !had && let Some(kept) = kept().and_then(|at| load(&at, GEN.fetch_add(1, Ordering::AcqRel) + 1)) {
                let done = kept.key == key;
                put(Some(Arc::new(kept)));
                if let Ok(mut made) = MADE.lock() {
                    *made = Some((Made::Kept, std::time::Duration::ZERO, std::time::Instant::now()));
                }
                if done {
                    return;
                }
            }
            // With light kept from last time to show meanwhile, not in the first seconds PimpMyShell draws the park: what else a TV
            // starting has to do goes first. With none (the first time it's ever run), straight away.
            if (had || current().is_some())
                && let Some(wait) = FIRST_WAIT.checked_sub(FIRST.get_or_init(std::time::Instant::now).elapsed())
                && !cfg!(test)
            {
                doing(Doing::Waiting);
                std::thread::sleep(wait);
            }
            let began = std::time::Instant::now();
            // A light that's moved again as soon as the last was done is one that's made up, and sped up: keep up with it.
            let hurried = MADE.lock().ok().and_then(|m| *m).is_some_and(|(how, _, at)| how != Made::Kept && at.elapsed() < std::time::Duration::from_secs(20));
            let baked = bake(key, &light, Pace::gentle(), hurried, &mut Showing::live(light, current()));
            reached(At::Done, 1.0, 1.0);
            if let Ok(mut made) = MADE.lock() {
                *made = Some((if LAST_ON_CARD.load(Ordering::Acquire) { Made::Card } else { Made::Processor }, began.elapsed(), std::time::Instant::now()));
            }
            // Said now and then: a fake Sun sped up has one bake after another.
            static SAID: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);
            if let Ok(mut said) = SAID.lock()
                && said.is_none_or(|at| at.elapsed() > std::time::Duration::from_secs(600))
            {
                *said = Some(std::time::Instant::now());
                crate::log(format!("Number One: the skate park's light baked in {:.1} s ({} texels)", began.elapsed().as_secs_f64(), LAID.texels));
            }
            let baked = Arc::new(baked);
            put(Some(baked.clone()));
            // Kept for the next time PimpMyShell starts, at most once a minute (a fake Sun sped up bakes one after another).
            static KEPT_AT: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);
            if let Some(at) = kept()
                && let Ok(mut last) = KEPT_AT.lock()
                && last.is_none_or(|t| t.elapsed() > std::time::Duration::from_secs(60))
            {
                *last = Some(std::time::Instant::now());
                if let Err(e) = keep(&at, &baked) {
                    crate::log(format!("Number One: the skate park's light couldn't be kept: {e}"));
                }
            }
        });
        if began.is_err() {
            BAKING.store(false, Ordering::Release);
        }
    }
    now
}

// --- The last bake, kept -----------------------------------------------------------------------------------------------------
//
// So that PimpMyShell started again draws the park lit straight away, and bakes only if the light's moved since (the real Sun
// moves a degree in two hours): the light of the last bake, in a file of PimpMyShell's own beside its others
// (`%LOCALAPPDATA%\PimpMyShell\skate-light.bin`, about 11 MB). What it holds: `KEPT_MAGIC`; the park's print (`print`: a park
// that's changed since doesn't take it); the bake's `Key`; its texels and probes, how many; each texel's light as it's drawn, packed
// (`pack`, 32 bits); each probe's as 32-bit floats. All little-endian. The uninstaller takes it away by its name.

const KEPT_MAGIC: &[u8; 8] = b"PMSGIL07";

/// Where the last bake's kept; never in a test (`load` and `keep` are tried on a file of the test's own).
fn kept() -> Option<std::path::PathBuf> {
    // Not in an instrumented build either (PGO training): it bakes, as it's there to be trained, and leaves yours as it was.
    if cfg!(test) || cfg!(pms_pgo) { None } else { Some(crate::studio::own_dir().join("skate-light.bin")) }
}

/// The park as it's lit, to tell a bake of another's: its tiles, how each lies and what color it's lit in, its lamps, its probes.
fn print(faces: &[Face], tiles: &[Tile], probes: &[V3]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    let mut take = |x: u32| h = (h ^ u64::from(x)).wrapping_mul(0x0000_0100_0000_01b3);
    take(faces.len() as u32);
    for t in tiles {
        take(u32::from(t.w) << 16 | u32::from(t.h));
    }
    for f in faces {
        for x in f.pts[0].iter().chain(&f.pts[2]).chain(&f.n) {
            take(x.to_bits());
        }
        take(u32::from_le_bytes([f.mat.color[0], f.mat.color[1], f.mat.color[2], u8::from(f.mat.lit)]));
    }
    for f in park::floods() {
        let beam = f.beam();
        for x in f.foot.iter().chain(&f.aim).chain([&beam.edge, &beam.full, &beam.times]).chain(&park::lamps().flood).chain(&park::lamps().street) {
            take(x.to_bits());
        }
    }
    for x in probes.iter().flatten() {
        take(x.to_bits());
    }
    h
}

/// `lm` written to `at`, by way of a file beside it that's then put in its place: one left half-written is never read.
fn keep(at: &std::path::Path, lm: &Lightmaps) -> std::io::Result<()> {
    let mut b = Vec::with_capacity(48 + lm.light.len() * 4 + lm.probes.len() * 72);
    b.extend_from_slice(KEPT_MAGIC);
    b.extend_from_slice(&LAID.print.to_le_bytes());
    let k = lm.key;
    for x in k.sun.iter().chain(&k.earth).chain([&k.day, &k.full]) {
        b.extend_from_slice(&x.to_le_bytes());
    }
    b.extend_from_slice(&(lm.light.len() as u32).to_le_bytes());
    b.extend_from_slice(&(lm.probes.len() as u32).to_le_bytes());
    for c in &lm.light {
        b.extend_from_slice(&c.to_le_bytes());
    }
    for c in lm.probes.iter().flatten().flatten() {
        b.extend_from_slice(&c.to_le_bytes());
    }
    let mut writing = at.as_os_str().to_owned();
    writing.push("-writing");
    std::fs::write(&writing, &b)?;
    std::fs::rename(&writing, at)
}

/// What `keep` wrote to `at`, numbered `number`, if it's there whole and of this park.
fn load(at: &std::path::Path, number: u32) -> Option<Lightmaps> {
    let b = std::fs::read(at).ok()?;
    let mut r = b.as_slice();
    let mut take = |n: usize| -> Option<&[u8]> {
        let (a, rest) = r.split_at_checked(n)?;
        r = rest;
        Some(a)
    };
    if take(8)? != KEPT_MAGIC || take(8)? != LAID.print.to_le_bytes() {
        return None;
    }
    let mut i16s = [0i16; 8];
    for x in &mut i16s {
        *x = i16::from_le_bytes(take(2)?.try_into().ok()?);
    }
    let key = Key { sun: [i16s[0], i16s[1], i16s[2]], earth: [i16s[3], i16s[4], i16s[5]], day: i16s[6], full: i16s[7] };
    let texels = u32::from_le_bytes(take(4)?.try_into().ok()?) as usize;
    let probes = u32::from_le_bytes(take(4)?.try_into().ok()?) as usize;
    if texels != LAID.texels || probes != LAID.probes.len() {
        return None;
    }
    let light: Vec<u32> = take(texels * 4)?.as_chunks::<4>().0.iter().map(|c| u32::from_le_bytes(*c)).collect();
    let floats: Vec<f32> = take(probes * 72)?.as_chunks::<4>().0.iter().map(|c| f32::from_le_bytes(*c)).collect();
    // One that isn't a number would be in everything it lights.
    if !r.is_empty() || floats.iter().any(|f| !f.is_finite()) {
        return None;
    }
    let probes = floats.as_chunks::<18>().0.iter().map(|p| std::array::from_fn(|a| std::array::from_fn(|c| p[a * 3 + c]))).collect();
    Some(Lightmaps::made(number, key, light, probes))
}

/// What's baked now, if anything is.
pub(crate) fn current() -> Option<Arc<Lightmaps>> {
    NOW.read().unwrap_or_else(PoisonError::into_inner).clone()
}

#[cfg(test)]
thread_local! {
    /// In a test, only where one asks for it: pictures that are compared mustn't change as a bake in the background ends.
    static TRYING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The calling thread below everything else the PC does, a bake's work never in anybody's way; and, `eco`, in efficiency mode.
fn below_everything(eco: bool) {
    use windows::Win32::System::Threading::{GetCurrentThread, SetThreadInformation, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN, THREAD_POWER_THROTTLING_CURRENT_VERSION, THREAD_POWER_THROTTLING_EXECUTION_SPEED, THREAD_POWER_THROTTLING_STATE, ThreadPowerThrottling};
    let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN) };
    if eco {
        let state = THREAD_POWER_THROTTLING_STATE { Version: THREAD_POWER_THROTTLING_CURRENT_VERSION, ControlMask: THREAD_POWER_THROTTLING_EXECUTION_SPEED, StateMask: THREAD_POWER_THROTTLING_EXECUTION_SPEED };
        let _ = unsafe { SetThreadInformation(GetCurrentThread(), ThreadPowerThrottling, (&raw const state).cast(), size_of::<THREAD_POWER_THROTTLING_STATE>() as u32) };
    }
}

// --- The park, made ready -----------------------------------------------------------------------------------------------------

/// Whether a face glows: what's drawn unlit (by its own color, whatever light's on it) is a light, a lamp's head, a sign, a
/// lightbox, a lit window, but for paint on the ground (the park's and the road's lines) and what's too dark to give off any.
fn glows(f: &Face) -> bool {
    !f.mat.lit && !park::PAINT.contains(&f.mat.color) && f.mat.color.iter().any(|c| *c >= DARK)
}

/// What's drawn unlit and darker than this all through gives off nothing to speak of: a sign's black, a board's.
const DARK: u8 = 60;

/// What the `i`th of the faces is to the light.
fn stuff(f: &Face) -> Stuff {
    if !f.mat.lit && f.mat.color == park::BLUE_POOL {
        return Stuff::Gone;
    }
    if !glows(f) {
        return Stuff::Gives(gives(f));
    }
    let area = area_of(f);
    let head = f.mat.color == park::BLUE_LAMP || f.mat.color == park::FLOOD;
    let much = if head {
        GLOW
    } else if f.mat.color == super::shops::TUBE {
        TUBE
    } else if f.n[1] < -0.9 {
        GLOW + CEILING / (1.0 + area)
    } else if [super::shops::WARM, super::shops::COOL, super::shops::LOW, super::dress::WINDOW, super::dress::WINDOW_BLUE].contains(&f.mat.color) {
        GLOW
    } else {
        NEON
    };
    let mid = mul(f.pts.iter().fold([0.0; 3], |s, p| add(s, *p)), 0.25);
    Stuff::Glows(f.mat.color.map(|c| f32::from(c) / 255.0 * much), !head && area > 1e-5 && mid[0].hypot(mid[2]) < GLOWS_TO)
}

/// A face's area: its two triangles'.
fn area_of(f: &Face) -> f32 {
    let half = |b: usize, c: usize| { let k = cross(sub(f.pts[b], f.pts[0]), sub(f.pts[c], f.pts[0])); dot(k, k).sqrt() / 2.0 };
    half(1, 2) + half(2, 3)
}

/// How long a face is across and down, at its longest.
fn long_of(f: &Face) -> (f32, f32) {
    let len = |a: usize, b: usize, c: usize, d: usize| dist(f.pts[a], f.pts[b]).max(dist(f.pts[d], f.pts[c]));
    (len(0, 1, 2, 3), len(0, 3, 2, 1))
}

/// The park's light laid out on its faces.
fn lay_out(faces: &[Face]) -> Laid {
    let (mut maps, mut tiles, mut gone, mut texels) = (Vec::with_capacity(faces.len()), Vec::new(), Vec::with_capacity(faces.len()), 0usize);
    for f in faces {
        gone.push(!f.mat.lit && f.mat.color == park::BLUE_POOL);
        if !f.mat.lit {
            maps.push(None);
            continue;
        }
        // Tiles as big as `TILE` has them, each its texels as fine as it's near his spot.
        let (lu, lv) = long_of(f);
        let nearest_corner = (0..=8).flat_map(|j| (0..=8).map(move |k| (k as f32 / 8.0, j as f32 / 8.0))).map(|(u, v)| on_quad(&f.pts, u, v)).map(|p| p[0].hypot(p[2])).fold(f32::MAX, f32::min);
        let tile = if nearest_corner <= TILE_NEAR { TILE.0 } else { TILE.1 };
        let (tx, ty) = ((lu / tile).ceil().clamp(1.0, 64.0) as usize, (lv / tile).ceil().clamp(1.0, 64.0) as usize);
        maps.push(Some(Map { tx: tx as u16, ty: ty as u16, first: tiles.len() as u32 }));
        for b in 0..ty {
            for a in 0..tx {
                let mid = on_quad(&f.pts, (a as f32 + 0.5) / tx as f32, (b as f32 + 0.5) / ty as f32);
                let far = out_of_park(mid);
                let side = TEXEL.iter().find(|(out, _)| far <= *out).map_or(5.0, |(_, s)| *s);
                // From edge to edge of it: one more than the steps between them.
                let across = |long: f32, n: usize| ((long / n as f32 / side).ceil() as usize + 1).clamp(2, TILE_MOST);
                let (w, h) = (across(lu, tx), across(lv, ty));
                tiles.push(Tile { w: w as u16, h: h as u16, at: texels as u32 });
                texels += w * h;
            }
        }
    }
    // The probes: the low ones, each over what there is there to stand on, then the high ones.
    let low: Vec<V3> = (0..PROBES.0 * PROBES.1)
        .map(|k| {
            let (x, z) = (PROBE_FROM[0] + (k % PROBES.0) as f32 * PROBE_STEP, PROBE_FROM[1] + (k / PROBES.0) as f32 * PROBE_STEP);
            [x, park::height(x, z) + PROBE_HIGH, z]
        })
        .collect();
    let probes: Vec<V3> = low.iter().copied().chain(low.iter().map(|p| [p[0], p[1] + PROBE_OVER, p[2]])).collect();
    let print = print(faces, &tiles, &probes);
    Laid { maps, tiles, texels, gone, probes, print }
}

/// The way what's skated faces at `p`, on a face of it that faces `n`: a curve's drawn in flats, and lit as it is.
fn rounded(p: V3, n: V3) -> V3 {
    if n[1] > 0.999 || n[1] < 0.02 || !pms_skate::park::inside(p) {
        return n;
    }
    pms_skate::park::PARK.look(add(p, mul(n, 0.2)), sub(p, mul(n, 0.2))).map(|h| norm(h.n)).filter(|m| dot(*m, n) > 0.93).unwrap_or(n)
}

fn make_ready(faces: &[Face], laid: &Laid) -> Prep {
    let mut tris = Vec::new();
    let mut patches = Vec::with_capacity(laid.tiles.len());
    let mut texels = Vec::with_capacity(laid.texels);
    let all: Vec<Stuff> = faces.iter().map(stuff).collect();
    for (i, f) in faces.iter().enumerate() {
        if matches!(all[i], Stuff::Gone) {
            continue;
        }
        let thin = thin(f);
        // For the rays: in pieces no bigger than `PIECE`, each two triangles, as solid draws the face, each wound to face as it does.
        let (lu, lv) = long_of(f);
        let (pu, pv) = ((lu / PIECE).ceil().clamp(1.0, 64.0) as usize, (lv / PIECE).ceil().clamp(1.0, 64.0) as usize);
        for b in 0..pv {
            for a in 0..pu {
                let (u0, u1, v0, v1) = (a as f32 / pu as f32, (a + 1) as f32 / pu as f32, b as f32 / pv as f32, (b + 1) as f32 / pv as f32);
                let corner = [[u0, v0], [u1, v0], [u1, v1], [u0, v1]];
                for (x, y, z) in [(0, 1, 2), (0, 2, 3)] {
                    let mut uv = [corner[x], corner[y], corner[z]];
                    let mut p = uv.map(|c| on_quad(&f.pts, c[0], c[1]));
                    if dot(cross(sub(p[1], p[0]), sub(p[2], p[0])), f.n) < 0.0 {
                        uv.swap(1, 2);
                        p.swap(1, 2);
                    }
                    let (e1, e2) = (sub(p[1], p[0]), sub(p[2], p[0]));
                    if dot(cross(e1, e2), cross(e1, e2)) > 1e-12 {
                        tris.push(Tri { v0: p[0], e1, e2, face: i as u32, uv, thin });
                    }
                }
            }
        }
        let Some(map) = laid.maps[i] else { continue };
        for b in 0..map.ty {
            for a in 0..map.tx {
                let patch = Patch { pts: f.pts, n: f.n, of: [f32::from(a), f32::from(b), f32::from(map.tx), f32::from(map.ty)] };
                let tile = patches.len();
                let Tile { w, h, .. } = laid.tiles[tile];
                patches.push(patch);
                for y in 0..h {
                    for x in 0..w {
                        let p = patch.at(f32::from(x), f32::from(y), f32::from(w - 1), f32::from(h - 1));
                        texels.push(Texel { n: rounded(p, f.n), tile: tile as u32 });
                    }
                }
            }
        }
    }
    let lamps = lamps_of(faces);
    let nodes = wide(&tree(&mut tris));
    let (bits, glows) = what_glows(faces, &all);
    let seams = seams(laid, &patches, &texels);
    let mut p = Prep { tris, nodes, patches, texels, order: Vec::new(), near: 0, stuff: all, lamps, lamps_for: Vec::new(), bits, glows, glows_for: Vec::new(), seams };
    // A lamp on a taller pole than the street's is the brighter: a car park's lights all it stands over.
    for k in 0..p.lamps.len() {
        if p.lamps[k].light == park::lamps().street && let Some((_, high, ..)) = meet(&p, p.lamps[k].p, [0.0, -1.0, 0.0], 40.0, false) && high > 7.0 {
            p.lamps[k].light = mul(park::lamps().street, (high / 6.5).powi(4));
        }
    }
    // Each tile's lights: round the middle of it, as far as it goes.
    let round: Vec<(V3, f32)> = p
        .patches
        .iter()
        .map(|p| {
            let mid = p.at(0.5, 0.5, 1.0, 1.0);
            (mid, [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)].iter().map(|&(x, y)| dist(p.at(x, y, 1.0, 1.0), mid)).fold(0.0, f32::max))
        })
        .collect();
    p.lamps_for = p.patches.iter().zip(&round).map(|(on, &(mid, r))| (0..p.lamps.len() as u16).filter(|k| reaches(&p.lamps[usize::from(*k)], mid, r, on.n)).collect()).collect();
    let reach: Vec<f32> = p.glows.iter().map(|g| (g.rgb[0].max(g.rgb[1]).max(g.rgb[2]) * g.area / std::f32::consts::PI / SHOWS).sqrt() + g.r).collect();
    p.glows_for = p.patches.iter().zip(&round).map(|(on, &(mid, r))| shown_on(&p.glows, &reach, mid, r, on.n)).collect();
    let mut by: Vec<(bool, f32, u32)> = round.iter().enumerate().map(|(t, (mid, _))| (out_of_park(*mid) > NEAR_OUT, mid[0].hypot(mid[2]), t as u32)).collect();
    by.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let texels_of = |t: u32| { let t = &laid.tiles[t as usize]; t.at..t.at + u32::from(t.w) * u32::from(t.h) };
    p.order = by.iter().flat_map(|(_, _, t)| texels_of(*t)).collect();
    p.near = by.iter().filter(|(far, ..)| !far).map(|(_, _, t)| texels_of(*t).len()).sum();
    p
}

/// The park's lamps: the street's, each found as its head's underside (its bar's, not the cap's on its pole), its light down; and
/// the floodlights over the park, each a spot down on it, its light from out in front of its heads, clear of the others' on the same
/// pole, which would be in its way.
fn lamps_of(faces: &[Face]) -> Vec<Lamp> {
    let mut lamps = Vec::new();
    for f in faces {
        let k = cross(sub(f.pts[1], f.pts[0]), sub(f.pts[3], f.pts[0]));
        if !f.mat.lit && f.mat.color == park::BLUE_LAMP && f.n[1] < -0.9 && dot(k, k).sqrt() > 0.3 {
            let mid = mul(f.pts.iter().fold([0.0; 3], |s, p| add(s, *p)), 0.25);
            lamps.push(Lamp { p: add(mid, [0.0, -0.05, 0.0]), dir: [0.0, -1.0, 0.0], edge: 0.05, full: 0.6, light: park::lamps().street });
        }
    }
    for f in park::floods() {
        let (foot, beam) = (f.foot, f.beam());
        let top = [foot[0], park::lamps().high - 0.3, foot[1]];
        let dir = norm(sub(f.aim, top));
        lamps.push(Lamp { p: add(top, mul(dir, 1.5)), dir, edge: beam.edge, full: beam.full, light: mul(park::lamps().flood, beam.times) });
    }
    lamps
}

/// The park's lamps, for the shadows of what moves (shade.rs), as a bake has them.
static LAMPS: LazyLock<Vec<Lamp>> = LazyLock::new(|| lamps_of(&park::PARK));

/// How big a lamp's head looks, from its middle to its edge.
pub(super) const LAMP_HEAD: f32 = HEAD;

/// Where each of the park's lamps is.
pub(super) fn lamps() -> impl Iterator<Item = V3> {
    LAMPS.iter().map(|l| l.p)
}

/// How much the park's lamp `i` (as `lamps` has them) lights a face facing `n` at `at` in `l`, as a bake has it with nothing in the
/// way: as a picture's numbers, in each of red, green and blue.
pub(super) fn lamp_on(i: usize, at: V3, n: V3, l: &Light) -> [f32; 3] {
    let Some(lamp) = LAMPS.get(i) else { return [0.0; 3] };
    let to = sub(lamp.p, at);
    let d2 = dot(to, to);
    let d = d2.sqrt();
    if dot(n, to) <= 0.0 || -dot(to, lamp.dir) <= lamp.edge * d {
        return [0.0; 3];
    }
    let w = mul(to, 1.0 / d.max(1e-6));
    let spot = ((-dot(w, lamp.dir) - lamp.edge) / (lamp.full - lamp.edge)).clamp(0.0, 1.0);
    let k = spot * spot * (3.0 - 2.0 * spot) * dot(n, w) / d2.max(0.5) * lamplight(l);
    lamp.light.map(|c| c * k)
}

/// What glows and is looked at as a light, in lights: each of the faces that do a bit or two of one, with those before it in the
/// park's order while they're of its color, face its way and are all in a few metres.
fn what_glows(faces: &[Face], all: &[Stuff]) -> (Vec<Bit>, Vec<Glow>) {
    const ACROSS: f32 = 7.0;
    let (mut bits, mut glows): (Vec<Bit>, Vec<Glow>) = (Vec::new(), Vec::new());
    let mut round = ([0.0f32; 3], [0.0f32; 3]);
    for (f, s) in faces.iter().zip(all) {
        let Stuff::Glows(rgb, true) = *s else { continue };
        let (lo, hi) = f.pts.iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi), p| (std::array::from_fn(|k| lo[k].min(p[k])), std::array::from_fn(|k| hi[k].max(p[k]))));
        let both: (V3, V3) = (std::array::from_fn(|k| round.0[k].min(lo[k])), std::array::from_fn(|k| round.1[k].max(hi[k])));
        let with = glows.last().is_some_and(|g| g.rgb == rgb && dot(g.n, f.n) > 0.95 && dist(both.0, both.1) < ACROSS);
        if with {
            round = both;
        } else {
            round = (lo, hi);
            glows.push(Glow { rgb, area: 0.0, first: bits.len() as u32, count: 0, mid: [0.0; 3], r: 0.0, n: f.n });
        }
        let Some(g) = glows.last_mut() else { continue };
        for (b, c) in [(1, 2), (2, 3)] {
            let (e1, e2) = (sub(f.pts[b], f.pts[0]), sub(f.pts[c], f.pts[0]));
            let k = cross(e1, e2);
            let area = dot(k, k).sqrt() / 2.0;
            if area > 1e-6 {
                g.area += area;
                g.count += 1;
                bits.push(Bit { v0: f.pts[0], e1, e2, n: f.n, up_to: g.area });
            }
        }
        g.mid = mul(add(round.0, round.1), 0.5);
        g.r = dist(round.0, round.1) / 2.0;
    }
    glows.retain(|g| g.count > 0);
    (bits, glows)
}

/// Of `glows`, those that show on a tile all within `r` of `mid` and facing `n`, each with how likely it and those before it are to
/// be looked at, as much as each would light it.
fn shown_on(glows: &[Glow], reach: &[f32], mid: V3, r: f32, n: V3) -> Vec<(u32, f32)> {
    let mut out: Vec<(u32, f32)> = Vec::new();
    let mut sum = 0.0;
    for ((k, g), reach) in glows.iter().enumerate().zip(reach) {
        let to = sub(g.mid, mid);
        // Further than it could show from (`reach`, how far off it's too dim, past its edge), with room to spare: not looked at.
        let most = (reach + r) * 1.001 + 0.01;
        if dot(to, to) > most * most {
            continue;
        }
        let d = dot(to, to).sqrt();
        let near = (d - r - g.r).max(0.6);
        let much = g.rgb[0].max(g.rgb[1]).max(g.rgb[2]) * g.area / std::f32::consts::PI;
        // Too far off to show at all, or the one all behind the other.
        if much / (near * near) < SHOWS || dot(n, to) < -g.r || dot(g.n, to) > r {
            continue;
        }
        let l = mul(to, 1.0 / d.max(1e-3));
        let faces = |c: f32, over: f32| (c + over / d.max(0.5)).clamp(0.08, 1.0);
        sum += much * faces(dot(n, l), g.r) * faces(-dot(g.n, l), r) / (d * d).max(0.6);
        out.push((k as u32, sum));
    }
    for o in &mut out {
        o.1 /= sum;
    }
    out
}

/// Whether `lamp` may light any of a tile's texels, all within `r` of `mid`, on a face facing `n`: as `direct` has it, unless
/// they're all behind it, too far off for its light to show, or out of its spot.
fn reaches(lamp: &Lamp, mid: V3, r: f32, n: V3) -> bool {
    let from = sub(mid, lamp.p);
    // The face's plane, which they're all on: as far in front of the lamp as its middle is.
    if dot(n, from) >= 1e-3 {
        return false;
    }
    let near = (dot(from, from).sqrt() - r).max(0.0) * 0.999;
    let brightest = lamp.light[0].max(lamp.light[1]).max(lamp.light[2]);
    if (near * near).max(0.5) * 0.003 > brightest * 1.001 {
        return false;
    }
    near <= 0.0 || dot(from, lamp.dir) + r > lamp.edge * near
}

fn dist(a: V3, b: V3) -> f32 {
    let d = sub(a, b);
    dot(d, d).sqrt()
}

/// Where (`u`, `v`) across a face with these corners is (0 to 1 each, as solid's `UV`), as solid draws it: two triangles, 0 1 2 and
/// 0 2 3.
fn on_quad(pts: &[V3; 4], u: f32, v: f32) -> V3 {
    let [p0, p1, p2, p3] = *pts;
    if v <= u { add(add(p0, mul(sub(p1, p0), u - v)), mul(sub(p2, p0), v)) } else { add(add(p0, mul(sub(p2, p0), u)), mul(sub(p3, p0), v - u)) }
}

/// What a face gives back of the light, 0 to 1 each: its color, or its texture's, on average over it, as light.
fn gives(f: &Face) -> [f32; 3] {
    let c = match f.mat.tex {
        None => f.mat.color.map(f32::from),
        Some(tex) => {
            let ctx = Ctx::default();
            let mut sum = [0.0f32; 3];
            for j in 0..4 {
                for i in 0..4 {
                    let (u, v) = ((i as f32 + 0.5) / 4.0, (j as f32 + 0.5) / 4.0);
                    let o = on_quad(&f.obj, u, v);
                    let c = tex(&ctx, f.mat.param, u, v, o);
                    for (s, x) in sum.iter_mut().zip(c) {
                        *s += f32::from(x) / 16.0;
                    }
                }
            }
            sum
        }
    };
    c.map(|x| (decode(x / 255.0) * BOOST).min(GIVES_MOST))
}

/// How much more a face gives back of the light than its color says (a baker's diffuse boost), and the most it gives back: the
/// park's grey and its ramps' colors are dull, and light that's bounced more shows the more, what's in shade taking the color of
/// what's lit beside it. Never all of it, or it'd bounce for ever.
const BOOST: f32 = 2.0;
const GIVES_MOST: f32 = 0.9;

/// The tree over `tris` (sorted into its leaves' order): each node's triangles split in two where the split costs least as the
/// surface area heuristic has it (in 16 bins along each way), till splitting costs more than not, or there are two or fewer.
fn tree(tris: &mut [Tri]) -> Vec<Node> {
    const BINS: usize = 16;
    fn grow(b: &mut (V3, V3), p: V3) {
        for (k, v) in p.iter().enumerate() {
            b.0[k] = b.0[k].min(*v);
            b.1[k] = b.1[k].max(*v);
        }
    }
    fn empty() -> (V3, V3) {
        ([f32::MAX; 3], [f32::MIN; 3])
    }
    fn of(t: &Tri) -> (V3, V3) {
        let mut b = empty();
        for p in [t.v0, add(t.v0, t.e1), add(t.v0, t.e2)] {
            grow(&mut b, p);
        }
        b
    }
    fn area(b: &(V3, V3)) -> f32 {
        let d = sub(b.1, b.0);
        if d[0] < 0.0 { 0.0 } else { d[0] * d[1] + d[1] * d[2] + d[2] * d[0] }
    }
    fn mid(t: &Tri, k: usize) -> f32 {
        t.v0[k] + (t.e1[k] + t.e2[k]) / 3.0
    }
    fn build(tris: &mut [Tri], from: usize, nodes: &mut Vec<Node>) {
        let mut all = empty();
        let mut mids = empty();
        for t in tris.iter() {
            let b = of(t);
            grow(&mut all, b.0);
            grow(&mut all, b.1);
            grow(&mut mids, [mid(t, 0), mid(t, 1), mid(t, 2)]);
        }
        let at = nodes.len();
        nodes.push(Node { lo: all.0, hi: all.1, first: from as u32, count: tris.len() as u32 });
        if tris.len() <= 2 {
            return;
        }
        // The cheapest split: each way, each of the bins' edges.
        let mut best: Option<(f32, usize, f32)> = None;
        for k in 0..3 {
            let (lo, hi) = (mids.0[k], mids.1[k]);
            if hi - lo < 1e-6 {
                continue;
            }
            let mut boxes = [empty(); BINS];
            let mut counts = [0usize; BINS];
            for t in tris.iter() {
                let i = (((mid(t, k) - lo) / (hi - lo) * BINS as f32) as usize).min(BINS - 1);
                counts[i] += 1;
                let b = of(t);
                grow(&mut boxes[i], b.0);
                grow(&mut boxes[i], b.1);
            }
            for cut in 1..BINS {
                let (mut l, mut r) = (empty(), empty());
                let (mut nl, mut nr) = (0, 0);
                for i in 0..BINS {
                    if counts[i] == 0 {
                        continue;
                    }
                    let side = if i < cut { (&mut l, &mut nl) } else { (&mut r, &mut nr) };
                    grow(side.0, boxes[i].0);
                    grow(side.0, boxes[i].1);
                    *side.1 += counts[i];
                }
                if nl == 0 || nr == 0 {
                    continue;
                }
                let cost = area(&l) * nl as f32 + area(&r) * nr as f32;
                if best.is_none_or(|(c, ..)| cost < c) {
                    best = Some((cost, k, lo + (hi - lo) * cut as f32 / BINS as f32));
                }
            }
        }
        let leaf = area(&all) * tris.len() as f32;
        let Some((cost, k, split)) = best else { return };
        if tris.len() <= 4 && cost >= leaf {
            return;
        }
        // Those with their middles before the split first.
        let mut left = 0;
        for i in 0..tris.len() {
            if mid(&tris[i], k) < split {
                tris.swap(i, left);
                left += 1;
            }
        }
        if left == 0 || left == tris.len() {
            return;
        }
        let (l, r) = tris.split_at_mut(left);
        build(l, from, nodes);
        let second = nodes.len() as u32;
        build(r, from + left, nodes);
        nodes[at].first = second;
        nodes[at].count = 0;
    }
    let mut nodes = Vec::with_capacity(tris.len());
    if !tris.is_empty() {
        build(tris, 0, &mut nodes);
    }
    nodes
}

/// `nodes` (`tree`'s), four children to a node: of a node's children, the biggest that has children of its own is let go for
/// its two, till there are four, or only leaves.
fn wide(nodes: &[Node]) -> Vec<Node4> {
    fn area(n: &Node) -> f32 {
        let d = sub(n.hi, n.lo);
        d[0] * d[1] + d[1] * d[2] + d[2] * d[0]
    }
    fn kids(nodes: &[Node], at: usize) -> Vec<usize> {
        let mut kids = vec![at + 1, nodes[at].first as usize];
        while kids.len() < 4 {
            let Some((i, _)) = kids.iter().enumerate().filter(|(_, k)| nodes[**k].count == 0).max_by(|a, b| area(&nodes[*a.1]).total_cmp(&area(&nodes[*b.1]))) else { break };
            let k = kids.remove(i);
            kids.extend([k + 1, nodes[k].first as usize]);
        }
        kids
    }
    fn make(nodes: &[Node], these: &[usize], out: &mut Vec<Node4>) -> u32 {
        let at = out.len();
        let mut b = [[f32::INFINITY; 4]; 6];
        for side in &mut b[3..] {
            *side = [f32::NEG_INFINITY; 4];
        }
        out.push(Node4 { b, kid: [0; 4], count: [0; 4] });
        for (c, &k) in these.iter().enumerate() {
            let n = &nodes[k];
            for ax in 0..3 {
                out[at].b[ax][c] = n.lo[ax];
                out[at].b[ax + 3][c] = n.hi[ax];
            }
            out[at].count[c] = n.count;
            out[at].kid[c] = if n.count > 0 { n.first } else { make(nodes, &kids(nodes, k), out) };
        }
        at as u32
    }
    let mut out = Vec::with_capacity(nodes.len() / 2);
    match nodes.first() {
        None => {}
        Some(root) if root.count > 0 => {
            make(nodes, &[0], &mut out);
        }
        Some(_) => {
            make(nodes, &kids(nodes, 0), &mut out);
        }
    }
    out
}

/// How far along a ray (`Way`) it enters each of a node's four boxes, and which it enters at all before `near` (a bit each): as
/// the tree of two did a box at a time, each side's distance its own difference from where the ray starts, times the way's
/// inverse, which a box's near side and far side are by which way the ray goes.
#[cfg(target_arch = "x86_64")]
#[inline]
fn enters(n: &Node4, way: &Way, near: f32) -> ([f32; 4], u32) {
    use std::arch::x86_64::{_mm_cmple_ps, _mm_load_ps, _mm_max_ps, _mm_min_ps, _mm_movemask_ps, _mm_mul_ps, _mm_set1_ps, _mm_setzero_ps, _mm_storeu_ps, _mm_sub_ps};
    // SAFETY: SSE2 is every x86-64 processor's; each of `b`'s rows is four f32s, 16 bytes aligned (`Node4`'s `repr`).
    unsafe {
        let side = |ax: usize, far: bool| _mm_load_ps(n.b[if way.flip[ax] != far { ax + 3 } else { ax }].as_ptr());
        let t = |ax: usize, far: bool| _mm_mul_ps(_mm_sub_ps(side(ax, far), _mm_set1_ps(way.o[ax])), _mm_set1_ps(way.inv[ax]));
        let t0 = _mm_max_ps(_mm_max_ps(t(0, false), t(1, false)), _mm_max_ps(t(2, false), _mm_setzero_ps()));
        let t1 = _mm_min_ps(_mm_min_ps(t(0, true), t(1, true)), _mm_min_ps(t(2, true), _mm_set1_ps(near)));
        let mut at = [0.0f32; 4];
        _mm_storeu_ps(at.as_mut_ptr(), t0);
        (at, _mm_movemask_ps(_mm_cmple_ps(t0, t1)) as u32)
    }
}

/// `enters` as it is elsewhere, a box at a time.
#[cfg(not(target_arch = "x86_64"))]
fn enters(n: &Node4, way: &Way, near: f32) -> ([f32; 4], u32) {
    let mut at = [0.0f32; 4];
    let mut hit = 0;
    for c in 0..4 {
        let (mut t0, mut t1) = (0.0f32, near);
        for ax in 0..3 {
            let (lo, hi) = ((n.b[ax][c] - way.o[ax]) * way.inv[ax], (n.b[ax + 3][c] - way.o[ax]) * way.inv[ax]);
            t0 = t0.max(lo.min(hi));
            t1 = t1.min(lo.max(hi));
        }
        at[c] = t0;
        if t0 <= t1 {
            hit |= 1 << c;
        }
    }
    (at, hit)
}

/// A ray as the tree's walked: where it starts, its way's inverse each axis, and whether that's backwards (so a box's high side is
/// the nearer).
struct Way {
    o: V3,
    inv: V3,
    flip: [bool; 3],
}

/// What the ray from `o` along `d` (of length 1) meets the front of first before `most`: the triangle, how far, and where on its face (`u`,
/// `v`); or, `any`, whether it meets anything at all (the first it finds). Each node's four boxes are tried at once (`enters`),
/// their children walked the nearest first; a box further than what's been met already is passed by.
fn meet(p: &Prep, o: V3, d: V3, most: f32, any: bool) -> Option<(u32, f32, f32, f32)> {
    if p.nodes.is_empty() {
        return None;
    }
    let inv = d.map(|c| if c.abs() < 1e-12 { 1e12_f32.copysign(c) } else { 1.0 / c });
    let way = Way { o, inv, flip: inv.map(|c| c < 0.0) };
    let mut near = most;
    let mut best: Option<(u32, f32, f32)> = None;
    // What's still to be walked: a node, or triangles (as `Node4` has them: `kid`, and `count`, none for a node), and how far along
    // the ray it's entered.
    let mut stack = [(0u32, 0u32, 0.0f32); 128];
    let mut top = 1;
    while top > 0 {
        top -= 1;
        let (kid, count, t) = stack[top];
        if t > near {
            continue;
        }
        if count == 0 {
            let (at, mut hit) = enters(&p.nodes[kid as usize], &way, near);
            let n = &p.nodes[kid as usize];
            // Those it enters onto the stack, the nearest last (on top).
            let from = top;
            while hit != 0 && top < stack.len() {
                let c = hit.trailing_zeros() as usize;
                hit &= hit - 1;
                let mut i = top;
                while i > from && stack[i - 1].2 < at[c] {
                    stack[i] = stack[i - 1];
                    i -= 1;
                }
                stack[i] = (n.kid[c], n.count[c], at[c]);
                top += 1;
            }
            continue;
        }
        for i in kid..kid + count {
            let t = &p.tris[i as usize];
            if any && t.thin {
                continue;
            }
            let q = cross(d, t.e2);
            let det = dot(t.e1, q);
            // Edge on, or from behind: nothing's seen from there, nor in the way.
            if det < 1e-12 {
                continue;
            }
            let s = sub(o, t.v0);
            let b1 = dot(s, q) / det;
            if !(0.0..=1.0).contains(&b1) {
                continue;
            }
            let r = cross(s, t.e1);
            let b2 = dot(d, r) / det;
            if b2 < 0.0 || b1 + b2 > 1.0 {
                continue;
            }
            let along = dot(t.e2, r) / det;
            if along > 1e-4 && along < near {
                near = along;
                best = Some((i, b1, b2));
                if any {
                    break;
                }
            }
        }
        if any && best.is_some() {
            break;
        }
    }
    // Where on the face, of the one met.
    best.map(|(i, b1, b2)| {
        let uv = p.tris[i as usize].uv;
        let (u, v) = (uv[0][0] + b1 * (uv[1][0] - uv[0][0]) + b2 * (uv[2][0] - uv[0][0]), uv[0][1] + b1 * (uv[1][1] - uv[0][1]) + b2 * (uv[2][1] - uv[0][1]));
        (i, near, u, v)
    })
}

// --- The bake -----------------------------------------------------------------------------------------------------------------

/// How hard a bake works: on how many threads, how long each rests after each stretch of work (as a part of the stretch), and
/// whether they're in efficiency mode.
#[derive(Clone, Copy, Debug)]
struct Pace {
    threads: usize,
    rest: f32,
    eco: bool,
}

impl Pace {
    /// Every thread but one, flat out: for trying it, and the pictures.
    #[cfg(test)]
    fn flat_out() -> Pace {
        Pace { threads: std::thread::available_parallelism().map_or(1, |t| t.get().saturating_sub(1).max(1)), rest: 0.0, eco: false }
    }

    /// Out of the way of what's drawn, the park among it: a quarter of the threads (one at least), each resting as long as it
    /// worked, below everything else and in efficiency mode (on a processor with efficient cores, there).
    fn gentle() -> Pace {
        Pace { threads: (std::thread::available_parallelism().map_or(1, |t| t.get()) / 4).max(1), rest: 1.0, eco: true }
    }
}

/// `f` for each of `0..n`, at `pace`, in order: each thread takes `RUN` of them at a time, the next not yet taken.
fn each<T: Send + Default + Clone>(n: usize, pace: Pace, f: &(dyn Fn(usize) -> T + Sync)) -> Vec<T> {
    const RUN: usize = 96;
    let next = std::sync::atomic::AtomicUsize::new(0);
    let runs: Vec<Vec<(usize, Vec<T>)>> = std::thread::scope(|scope| {
        let hands: Vec<_> = (0..pace.threads.max(1))
            .map(|_| {
                scope.spawn(|| {
                    below_everything(pace.eco);
                    let mut done = Vec::new();
                    loop {
                        let from = next.fetch_add(RUN, Ordering::Relaxed);
                        if from >= n {
                            break done;
                        }
                        let began = std::time::Instant::now();
                        done.push((from, (from..(from + RUN).min(n)).map(f).collect()));
                        on_with_it((from + RUN).min(n) as f32 / n as f32);
                        if pace.rest > 0.0 {
                            std::thread::sleep(began.elapsed().mul_f32(pace.rest));
                        }
                    }
                })
            })
            .collect();
        hands.into_iter().map(|h| h.join().unwrap_or_else(|e| std::panic::resume_unwind(e))).collect()
    });
    let mut out = vec![T::default(); n];
    for (from, got) in runs.into_iter().flatten() {
        for (o, x) in out[from..].iter_mut().zip(got) {
            *o = x;
        }
    }
    out
}

/// A number from 0 to 1, the same for the same three (a texel's, a ray's, a bounce's).
fn dice(a: u32, b: u32, c: u32) -> f32 {
    let mut h = a.wrapping_mul(0x9E37_79B9) ^ b.wrapping_mul(0x85EB_CA6B) ^ c.wrapping_mul(0xC2B2_AE35);
    h ^= h >> 16;
    h = h.wrapping_mul(0x7FEB_352D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x846C_A68B);
    h ^= h >> 16;
    (h >> 8) as f32 / (1u32 << 24) as f32
}

/// Two ways square to `n`, and to each other.
fn frame(n: V3) -> (V3, V3) {
    let other = if n[0].abs() > 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] };
    let t = norm(cross(other, n));
    (t, cross(n, t))
}

/// What's left of `x` past its whole part.
fn frac(x: f32) -> f32 {
    x - x.floor()
}

/// The `k`th of numbers from 0 to 1 spread evenly however many of them are taken, from `from`: in one of them, in two or in three
/// (the golden ratio's, and those like it for more than one way at once).
fn spread1(from: f32, k: u32) -> f32 {
    frac(from + (k + 1) as f32 * 0.618_034)
}
fn spread2(from: [f32; 2], k: u32) -> [f32; 2] {
    let n = (k + 1) as f32;
    [frac(from[0] + n * 0.754_877_7), frac(from[1] + n * 0.569_840_3)]
}

/// Eight numbers from 0 to 1 spread evenly together however many are taken (the R-sequence in eight dimensions, of the root of
/// x^9 = x + 1): all that one texel's round picks at once (where in the texel it looks from, where on a light it looks at, which
/// glowing bit and where on it). Taken from sequences of their own, two of them can go in step for a texel, round after round: one
/// where it looks from and the other where on the Sun it looks at, its light at a shadow's edge is then off by as much as a third,
/// another texel's another way, however many rounds there are.
const SPREAD8: [f32; 8] = [0.921_599_3, 0.849_345_3, 0.782_756_1, 0.721_387_4, 0.664_830_2, 0.612_707, 0.564_670_4, 0.520_399_9];
fn spread8(from: [f32; 8], k: u32) -> [f32; 8] {
    let n = (k + 1) as f32;
    std::array::from_fn(|d| frac(from[d] + n * SPREAD8[d]))
}

/// The way out of a surface facing `n` at `r` (0 to 1 each: round it, and out from straight up), as likely as the surface faces it
/// (cosine-weighted).
fn out_of(n: V3, r: [f32; 2]) -> V3 {
    let (t, s) = frame(n);
    let phi = std::f32::consts::TAU * r[0];
    let out = r[1].sqrt();
    let z = (1.0 - r[1]).max(0.0).sqrt();
    norm(add(add(mul(t, out * phi.cos()), mul(s, out * phi.sin())), mul(n, z)))
}

/// The light a bake works with: the Sun's and Earth's, how much of the lamps' shows, the sky's, and about how lit a face with no
/// map is.
#[derive(Clone, Copy)]
struct Over {
    sun: (V3, f32),
    earth: (V3, f32),
    lamps: f32,
    sky: f32,
    no_map: f32,
}

impl Over {
    fn of(l: &Light) -> Over {
        let sky = SKY.0 * l.sun.1 + SKY.1 * (1.0 - l.sun.1);
        Over { sun: (l.sun.0, EXPOSED * SUN * l.sun.1), earth: (l.earth.0, EARTH * l.earth.1), lamps: lamplight(l), sky: decode(sky), no_map: decode(sky + SUN * l.sun.1 * 0.5 + EARTH * l.earth.1 * 0.5) }
    }
}

/// What's lit at `at`, facing `n`, straight from the Sun or Earth and from `lamps`: each looked at somewhere on it dealt by `r`, and
/// lighting it if nothing's in the way there.
fn direct<'a>(p: &Prep, over: &Over, lamps: impl IntoIterator<Item = (u32, &'a Lamp)>, at: V3, n: V3, r: [f32; 2], heavens: bool) -> [f32; 3] {
    let mut sum = [0.0f32; 3];
    if heavens {
        for (way, much) in [over.sun, over.earth] {
            if much <= 0.002 || dot(n, way) <= 0.0 {
                continue;
            }
            let (t, s) = frame(way);
            let (a, out) = (std::f32::consts::TAU * r[0], SUN_WIDE * r[1].sqrt());
            let way = norm(add(way, add(mul(t, out * a.cos()), mul(s, out * a.sin()))));
            let c = dot(n, way);
            if c > 0.0 && meet(p, at, way, 5000.0, true).is_none() {
                let on = much * slant(c);
                for s in &mut sum {
                    *s += on;
                }
            }
        }
    }
    for (li, lamp) in lamps {
        let to = sub(lamp.p, at);
        let d2 = dot(to, to);
        let bright = lamp.light[0].max(lamp.light[1]).max(lamp.light[2]);
        // What it can't light, found before the sums that cost (a root, divisions), as most lamps can't light most texels: behind
        // the face, too far off for its light to show (at most its brightest, square on, in its spot's middle), or outside its spot.
        if dot(n, to) <= 0.0 || d2.max(0.5) * 0.003 > bright {
            continue;
        }
        let d = d2.sqrt();
        if -dot(to, lamp.dir) <= lamp.edge * d {
            continue;
        }
        let l = mul(to, 1.0 / d.max(1e-6));
        let c = dot(n, l);
        let spot = ((-dot(l, lamp.dir) - lamp.edge) / (lamp.full - lamp.edge)).clamp(0.0, 1.0);
        let k = spot * spot * (3.0 - 2.0 * spot) * c / d2.max(0.5);
        if c <= 0.0 || k * bright < 0.003 {
            continue;
        }
        // Somewhere across its head as it's seen from here, stopped short of it: what's just in front of a lamp is its own housing.
        let (t, s) = frame(l);
        let (a, out) = (std::f32::consts::TAU * spread1(r[0], li), HEAD * r[1].sqrt());
        let to = add(to, add(mul(t, out * a.cos()), mul(s, out * a.sin())));
        let d = dot(to, to).sqrt();
        if meet(p, at, mul(to, 1.0 / d.max(1e-6)), d - 0.25, true).is_none() {
            for (s, x) in sum.iter_mut().zip(lamp.light) {
                *s += k * x * over.lamps;
            }
        }
    }
    sum
}

/// What's lit at `at`, facing `n`, by one of `glows` (a tile's, `Prep::glows_for`), dealt by `which`: somewhere on it, dealt by `r`,
/// if nothing's in the way there, and for all of them the more the less likely it was to be the one.
fn glowing(p: &Prep, over: &Over, glows: &[(u32, f32)], at: V3, n: V3, which: f32, r: [f32; 3]) -> [f32; 3] {
    let k = glows.partition_point(|g| g.1 <= which).min(glows.len().wrapping_sub(1));
    let Some(&(g, up_to)) = glows.get(k) else { return [0.0; 3] };
    let likely = up_to - if k > 0 { glows[k - 1].1 } else { 0.0 };
    let g = &p.glows[g as usize];
    let bits = &p.bits[g.first as usize..(g.first + g.count) as usize];
    let bit = &bits[bits.partition_point(|b| b.up_to <= r[0] * g.area).min(bits.len() - 1)];
    // Anywhere on it as likely as anywhere else.
    let (a, b) = if r[1] + r[2] > 1.0 { (1.0 - r[1], 1.0 - r[2]) } else { (r[1], r[2]) };
    let to = sub(add(bit.v0, add(mul(bit.e1, a), mul(bit.e2, b))), at);
    let d2 = dot(to, to);
    let d = d2.sqrt();
    if d < NEAR_GLOW || likely <= 0.0 {
        return [0.0; 3];
    }
    let l = mul(to, 1.0 / d);
    let (c, from) = (dot(n, l), -dot(bit.n, l));
    if c <= 0.0 || from <= 0.0 || meet(p, at, l, d - 0.02, true).is_some() {
        return [0.0; 3];
    }
    mul(g.rgb, over.lamps * c * from * g.area / (std::f32::consts::PI * d2 * likely))
}

/// The light coming to `at` along `d`, as light: what it meets gives back of the light on it (as `lit` has it), or gives off; the
/// sky's, if it meets nothing. What's looked at as a light (`glowing`) isn't counted again here, but `all`.
fn seen(p: &Prep, over: &Over, lit: &[[f32; 3]], at: V3, d: V3, all: bool) -> [f32; 3] {
    let Some((tri, far, u, v)) = meet(p, at, d, 5000.0, false) else { return [over.sky; 3] };
    let face = p.tris[tri as usize].face as usize;
    match p.stuff[face] {
        Stuff::Glows(c, looked_at) => if looked_at && !all && far >= NEAR_GLOW { [0.0; 3] } else { c.map(|x| decode(x * over.lamps)) },
        Stuff::Gone => [over.sky; 3],
        Stuff::Gives(c) => {
            // A face that's never lit by a map (one that glows by its own color, a sign): about as lit as a face facing the light.
            let there = LAID.maps[face].map_or([over.no_map; 3], |map| nearest(map, lit, u, v));
            std::array::from_fn(|k| c[k] * there[k])
        }
    }
}

/// The texel of `map` nearest (`u`, `v`), as `lit` has it.
fn nearest(map: Map, lit: &[[f32; 3]], u: f32, v: f32) -> [f32; 3] {
    let (fu, fv) = (u.clamp(0.0, 0.9999) * f32::from(map.tx), v.clamp(0.0, 0.9999) * f32::from(map.ty));
    let (a, b) = (fu as usize, fv as usize);
    let tile = LAID.tiles[map.first as usize + b * usize::from(map.tx) + a];
    let x = (((fu - a as f32) * f32::from(tile.w - 1)).round() as usize).min(usize::from(tile.w) - 1);
    let y = (((fv - b as f32) * f32::from(tile.h - 1)).round() as usize).min(usize::from(tile.h) - 1);
    lit.get(tile.at as usize + y * usize::from(tile.w) + x).copied().unwrap_or([0.0; 3])
}

/// `r` (0 to 1, evenly) spread round a texel's middle as a tent is: most near it, none `TENT` texels off.
fn tent(r: f32) -> f32 {
    TENT * if r < 0.5 { (2.0 * r).sqrt() - 1.0 } else { 1.0 - (2.0 - 2.0 * r).sqrt() }
}

/// How far from a texel's middle the light it holds is found, in texels (`tent`).
const TENT: f32 = 1.2;

/// Texel `i`'s round `round`: the light straight to it, as it's drawn, and what's bounced to it along `rays` ways off what's lit as
/// `lit` has it (none of it with no rays), as light (`lit_of` adds them up). Card.hlsl's `round_cs` is the same, number for number.
fn round(p: &Prep, over: &Over, lit: &[[f32; 3]], i: u32, round: u32, rays: u32) -> ([f32; 3], [f32; 3]) {
    let t = &p.texels[i as usize];
    let tile = &LAID.tiles[t.tile as usize];
    let here = i - tile.at;
    let from = |k: u32| dice(i, k, 7);
    let s = spread8(std::array::from_fn(|d| from(d as u32)), round);
    let in_it = [s[0], s[1]];
    let (w, h) = (f32::from(tile.w - 1), f32::from(tile.h - 1));
    // From round the texel, more of them nearer it, out past halfway to the next (`tent`), in its tile: what's drawn blends four
    // texels, and a sharp shadow's edge across them is a line then, not steps a texel high.
    let about = |k: u32, r: f32, most: f32| (k as f32 + tent(r)).clamp(0.02, most - 0.02);
    let at = p.patches[t.tile as usize].at(about(here % u32::from(tile.w), in_it[0], w), about(here / u32::from(tile.w), in_it[1], h), w, h);
    let lamps = p.lamps_for[t.tile as usize].iter().map(|k| (u32::from(*k), &p.lamps[usize::from(*k)]));
    let straight = direct(p, over, lamps, at, t.n, [s[2], s[3]], true);
    let glow = glowing(p, over, &p.glows_for[t.tile as usize], at, t.n, s[4], [s[5], s[6], s[7]]);
    let ways = [from(8), from(9)];
    let mut sum = [0.0f32; 3];
    for k in 0..rays {
        let c = seen(p, over, lit, at, out_of(t.n, spread2(ways, round * rays + k)), false);
        for (s, x) in sum.iter_mut().zip(c) {
            *s += x;
        }
    }
    (add(straight, glow), mul(sum, 1.0 / rays.max(1) as f32))
}

/// The light on a texel, as light: what comes straight, as it's drawn, and what's bounced (card.hlsl's `sum_cs`).
fn lit_of(straight: [f32; 3], bounced: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|c| decode(straight[c]) + bounced[c])
}

/// How much round `round`'s counts among those before it: of what comes straight, as much as each; of what's bounced, more, for
/// the first have hardly bounced.
fn counts(round: u32) -> (f32, f32) {
    (1.0 / (round + 1) as f32, 2.0 / (round + 2) as f32)
}

/// What of a bake is seen while it's at work (the module's own words): nothing, for a test's.
struct Showing {
    live: bool,
    light: Light,
    /// The light there was before it, if there was any.
    old: Option<Arc<Lightmaps>>,
    last: std::time::Instant,
}

/// How often what's been worked out is shown: the first time ever, while it goes out over the park, then while it clears; and after
/// that, as one light turns into the next.
const SHOWN_EVERY: [std::time::Duration; 3] = [std::time::Duration::from_millis(110), std::time::Duration::from_millis(300), std::time::Duration::from_millis(700)];
/// How many of the first passes go out over the park in steps that can be followed, the lights' own and the first bounces, and in how
/// many steps each: a quick card has them done before anybody's seen what it's at.
const SPREAD: [usize; 4] = [14, 8, 8, 8];
/// How much of a bake is done before any of it's taken up, where there's light to show meanwhile: it's too rough till then.
const TAKEN_UP: f32 = 0.2;

impl Showing {
    fn live(light: Light, old: Option<Arc<Lightmaps>>) -> Showing {
        Showing { live: true, light, old, last: std::time::Instant::now() }
    }

    #[cfg(test)]
    fn none(light: Light) -> Showing {
        Showing { live: false, light, old: None, last: std::time::Instant::now() }
    }

    /// The light to begin from, as light: what there was; or, with none, a face's as it's drawn without any of this.
    fn before(&self, p: &Prep) -> Vec<[f32; 3]> {
        if let Some(old) = &self.old {
            return old.light.iter().map(|l| unpack(*l).map(decode)).collect();
        }
        let ctx = Ctx { light: Some(self.light), ..Ctx::default() };
        p.texels.iter().map(|t| [decode(lit(t.n, self.light.ambient, &ctx)); 3]).collect()
    }

    /// How many steps pass `turn` goes out over the park in (`SPREAD`), if it's one that does.
    fn steps(&self, turn: usize) -> Option<usize> {
        if self.live && self.old.is_none() { SPREAD.get(turn).copied() } else { None }
    }

    /// Whether it's time to show what there is, `done` of the bake (0 to 1) being done in pass `turn`. One that goes out in steps
    /// waits for its time.
    fn due(&self, turn: usize, done: f32) -> bool {
        let stepped = self.steps(turn).is_some();
        let every = SHOWN_EVERY[if self.old.is_some() { 2 } else { usize::from(!stepped) }];
        if stepped && let Some(wait) = every.checked_sub(self.last.elapsed()) {
            std::thread::sleep(wait);
        }
        self.live && self.last.elapsed() >= every && (self.old.is_none() || done > TAKEN_UP)
    }

    /// How much of the way from the light there was to the new what's shown is, `done` of the bake being done.
    fn blend(&self, done: f32) -> f32 {
        ((done - TAKEN_UP) / (1.0 - TAKEN_UP)).clamp(0.0, 1.0)
    }

    /// What there is shown: `light`, its probes if there are any yet, `done` of the bake being done.
    fn show(&mut self, mut light: Vec<[f32; 3]>, probes: Option<Vec<[[f32; 3]; 6]>>, done: f32) {
        if !self.live {
            return;
        }
        // As it's drawn: the new as a picture's numbers, as the old are.
        light.iter_mut().flatten().for_each(|x| *x = film(encode(*x)));
        if let Some(old) = &self.old {
            let k = self.blend(done);
            light.iter_mut().zip(&old.light).for_each(|(a, b)| for (x, y) in a.iter_mut().zip(unpack(*b)) { *x = y + (*x - y) * k });
        }
        self.show_packed(light.into_iter().map(pack).collect(), probes, done);
    }

    /// The same, with `light` as it's drawn and packed already, and over the light there was (the card's `pack_cs`).
    fn show_packed(&mut self, light: Vec<u32>, probes: Option<Vec<[[f32; 3]; 6]>>, done: f32) {
        if !self.live {
            return;
        }
        let probes = probes.map(|mut p| { p.iter_mut().flatten().flatten().for_each(|x| *x = encode(*x)); p });
        let ctx = Ctx { light: Some(self.light), ..Ctx::default() };
        let mut probes = probes.or_else(|| self.old.as_ref().map(|o| o.probes.clone())).unwrap_or_else(|| vec![AXES.map(|n| [lit(n, self.light.ambient, &ctx); 3]); LAID.probes.len()]);
        if let Some(old) = &self.old {
            let k = self.blend(done);
            probes.iter_mut().flatten().zip(old.probes.iter().flatten()).for_each(|(a, b)| for (x, y) in a.iter_mut().zip(b) { *x = y + (*x - y) * k });
        }
        // For no light there is: whoever asks next still has one to bake.
        let none = Key { sun: [i16::MAX; 3], earth: [i16::MAX; 3], day: -1, full: -1 };
        put(Some(Arc::new(Lightmaps::made(GEN.fetch_add(1, Ordering::AcqRel) + 1, none, light, probes))));
        self.last = std::time::Instant::now();
    }
}

/// What round `round` of `of` is called on the meter, and from how much of the bake to how much it takes it: the first `BOUNCES`, where
/// it's begun from nothing (`bounces`), are each a bounce more, and take the longer to show (`SPREAD`).
fn at_round(round: u32, of: u32, bounces: bool) -> (At, f32, f32) {
    const BOUNCES: u32 = 3;
    let first = if bounces { BOUNCES.min(of) } else { 0 };
    let much = |r: u32| if r <= first { 0.1 + 0.06 * r as f32 } else { let there = 0.1 + 0.06 * first as f32; there + (0.96 - there) * (r - first) as f32 / (of - first).max(1) as f32 };
    let at = if round < first { At::Bounce(round as u8 + 1) } else { At::Finer((round + 1).min(255) as u8, of.min(255) as u8) };
    (at, much(round), much(round + 1))
}

/// The light everywhere on the park for `light` (`key`, as it'd show), baked at `pace`, a few rounds of it if it's `hurried`, and
/// shown meanwhile as `showing` has it.
fn bake(key: Key, light: &Light, pace: Pace, hurried: bool, showing: &mut Showing) -> Lightmaps {
    // On the graphics card the TVs draw with, where there is one: more light, sooner (gi/card.rs). The processor's, if not.
    reached(At::Ready, 0.0, 0.03);
    doing(Doing::OnCard);
    let p = &*prep();
    let of = |plan: Plan| if hurried { plan.quick() } else { plan };
    if let Some(lm) = card::bake(p, key, light, of(Plan::CARD), if pace.rest > 0.0 { card::REST } else { 0.0 }, showing) {
        LAST_ON_CARD.store(true, Ordering::Release);
        return lm;
    }
    doing(Doing::OnProcessor);
    LAST_ON_CARD.store(false, Ordering::Release);
    bake_on_processor(p, key, light, of(Plan::PROCESSOR), pace, showing)
}

/// The bake on the processor (`bake`'s, where there's no graphics card to bake on).
fn bake_on_processor(p: &Prep, key: Key, light: &Light, plan: Plan, pace: Pace, showing: &mut Showing) -> Lightmaps {
    /// Texels at a time, between one look at whether to show them and the next.
    const SLICE: usize = 32_768;
    let over = Over::of(light);
    let mut lit = showing.before(p);
    let fresh = showing.old.is_none();
    let (mut straight, mut bounced) = (vec![[0.0f32; 3]; lit.len()], vec![[0.0f32; 3]; lit.len()]);
    let probes = |lit: &[[f32; 3]], rays: u32| each(LAID.probes.len(), pace, &|k| std::array::from_fn(|axis| probe(p, &over, lit, k as u32, axis, rays)));
    let mut meanwhile = None;
    // With no light from before, the lights' own first, out over the park; then the rounds.
    let first = usize::from(fresh);
    for turn in 0..plan.rounds as usize + first {
        let alone = turn < first;
        let r = (turn - if alone { 0 } else { first }) as u32;
        let (at, from, to) = if alone { (At::Straight, 0.03, 0.1) } else { at_round(r, plan.rounds, fresh) };
        reached(at, from, to);
        let (much, more) = counts(r);
        // The rounds past `plan.far`, the park's and what's round it alone.
        let order = if alone || r < plan.far { &p.order[..] } else { &p.order[..p.near.min(p.order.len())] };
        for (slice, these) in order.chunks(SLICE).enumerate() {
            let got = each(these.len(), pace, &|k| round(p, &over, &lit, these[k], r, if alone { 0 } else { plan.rays }));
            for (i, (s, b)) in these.iter().zip(got) {
                let i = *i as usize;
                straight[i] = std::array::from_fn(|c| straight[i][c] + (s[c] - straight[i][c]) * much);
                if !alone {
                    bounced[i] = std::array::from_fn(|c| bounced[i][c] + (b[c] - bounced[i][c]) * more);
                }
                lit[i] = lit_of(straight[i], bounced[i]);
            }
            let part = ((slice + 1) * SLICE).min(order.len()) as f32 / order.len().max(1) as f32;
            on_with_it(part);
            let done = from + (to - from) * part;
            if showing.due(turn, done) {
                showing.show(lit.clone(), meanwhile.clone(), done);
            }
        }
        if showing.live {
            meanwhile = Some(probes(&lit, plan.probe / 4));
        }
    }
    for _ in 0..plan.smooth {
        smooth(&mut bounced);
    }
    let mut lit: Vec<[f32; 3]> = straight.iter().zip(&bounced).map(|(a, b)| lit_of(*a, *b)).collect();
    weld(p, &mut lit);
    reached(At::Round, 0.96, 1.0);
    let probes = probes(&lit, plan.probe);
    Lightmaps::of(GEN.fetch_add(1, Ordering::AcqRel) + 1, key, lit, probes)
}

/// Probe `k`'s light from the `axis`th of its six ways, as a face facing that way has it: what it sees along `rays` ways, and the
/// lamps' straight (the Sun's and Earth's own, whatever's lit by a probe has on top).
fn probe(p: &Prep, over: &Over, lit: &[[f32; 3]], k: u32, axis: usize, rays: u32) -> [f32; 3] {
    let (at, n) = (LAID.probes[k as usize], AXES[axis]);
    let ways = [dice(k, axis as u32, 40), dice(k, axis as u32, 50)];
    let mut sum = [0.0f32; 3];
    for r in 0..rays {
        let c = seen(p, over, lit, at, out_of(n, spread2(ways, r)), true);
        for (s, x) in sum.iter_mut().zip(c) {
            *s += x;
        }
    }
    let lamps = direct(p, over, p.lamps.iter().enumerate().map(|(i, l)| (i as u32, l)), at, n, [0.0; 2], false);
    lit_of(lamps, mul(sum, 1.0 / rays.max(1) as f32))
}

/// How far apart two texels on the edges of two tiles may be to be on the same spot (m); and how near the ways they face, for the
/// light to go on across them: the faces of a curve, each a little round from the last, but not a crease.
const SEAM_NEAR: f32 = 0.01;
const SEAM_FACING: f32 = 0.99;

/// The texels on the edges of tiles that meet another's edge (`Prep::seams`): beside it on the same face, or on the face beside it,
/// facing the same way there, as a curve's faces do where they meet; and where on the other's edge each is, between two of its
/// texels. A tile's texels go from edge to edge of it, so that both are on the same spot.
fn seams(laid: &Laid, patches: &[Patch], texels: &[Texel]) -> Vec<(u32, u32, u32, f32)> {
    const CELL: f32 = 0.5;
    // A cell, as one number (21 bits a way, which is room for ±500 km); and the one a spot's in.
    let key = |c: [i32; 3]| c.iter().fold(0u64, |key, c| key << 21 | u64::from(c.wrapping_add(1 << 20) as u32 & 0x1f_ffff));
    let cell = |p: V3| key(p.map(|x| (x / CELL).floor() as i32));
    // Each tile's edges, each its texels in order: along the bottom, the top, the left and the right.
    let edges_of = |t: usize| {
        let Tile { w, h, at } = laid.tiles[t];
        let (w, h) = (u32::from(w), u32::from(h));
        [(at, 1, w), (at + (h - 1) * w, 1, w), (at, w, h), (at + w - 1, w, h)]
    };
    let spot = |t: usize, i: u32| {
        let Tile { w, h, at } = laid.tiles[t];
        let here = i - at;
        patches[t].on((here % u32::from(w)) as f32, (here / u32::from(w)) as f32, f32::from(w - 1), f32::from(h - 1))
    };
    // Each step along each edge, from one texel to the next, in each cell it's near: as (cell, step), sorted, each cell's steps together
    // in the order they were made.
    let mut steps: Vec<(u32, u32, u32, V3, V3)> = Vec::new();
    let mut cells: Vec<(u64, u32)> = Vec::new();
    for t in 0..laid.tiles.len() {
        for (first, step, n) in edges_of(t) {
            for k in 0..n - 1 {
                let (i, j) = (first + k * step, first + (k + 1) * step);
                let (a, b) = (spot(t, i), spot(t, j));
                let (lo, hi) = (std::array::from_fn::<_, 3, _>(|c| ((a[c].min(b[c]) - SEAM_NEAR) / CELL).floor() as i32), std::array::from_fn::<_, 3, _>(|c| ((a[c].max(b[c]) + SEAM_NEAR) / CELL).floor() as i32));
                for x in lo[0]..=hi[0] {
                    for y in lo[1]..=hi[1] {
                        for z in lo[2]..=hi[2] {
                            cells.push((key([x, y, z]), steps.len() as u32));
                        }
                    }
                }
                steps.push((t as u32, i, j, a, b));
            }
        }
    }
    cells.sort_unstable();
    let mut out = Vec::new();
    let mut done = vec![false; texels.len()];
    for t in 0..laid.tiles.len() {
        for (first, step, n) in edges_of(t) {
            for k in 0..n {
                let i = first + k * step;
                // A corner's on two edges: once.
                if std::mem::replace(&mut done[i as usize], true) {
                    continue;
                }
                let q = spot(t, i);
                let here = cell(q);
                let from = cells.partition_point(|c| c.0 < here);
                let near = cells[from..].iter().take_while(|c| c.0 == here).map(|c| c.1);
                // The nearest spot on each other tile's edges, if it's on it.
                let mut best: Vec<(u32, u32, u32, f32, f32)> = Vec::new();
                for s in near {
                    let (o, a, b, pa, pb) = steps[s as usize];
                    if o as usize == t {
                        continue;
                    }
                    let ab = sub(pb, pa);
                    let k = (dot(sub(q, pa), ab) / dot(ab, ab).max(1e-12)).clamp(0.0, 1.0);
                    let off = dist(add(pa, mul(ab, k)), q);
                    let facing = texels[(if k < 0.5 { a } else { b }) as usize].n;
                    if off > SEAM_NEAR || dot(facing, texels[i as usize].n) < SEAM_FACING {
                        continue;
                    }
                    match best.iter_mut().find(|x| x.0 == o) {
                        Some(x) if x.4 <= off => {}
                        Some(x) => *x = (o, a, b, k, off),
                        None => best.push((o, a, b, k, off)),
                    }
                }
                out.extend(best.iter().map(|&(_, a, b, k, _)| (i, a, b, k)));
            }
        }
    }
    out.sort_by_key(|x| x.0);
    out
}

/// `light` (as light) made the same across the tiles' edges where they meet (`seams`): each texel there, the middle of its own and
/// the others' there. What's lit goes on across a curve's faces, rather than in steps from one to the next.
fn weld(p: &Prep, light: &mut [[f32; 3]]) {
    let was = |i: u32| light[i as usize];
    let mut made = Vec::new();
    for run in p.seams.chunk_by(|a, b| a.0 == b.0) {
        let mut sum = was(run[0].0);
        for &(_, a, b, k) in run {
            for ((s, x), y) in sum.iter_mut().zip(was(a)).zip(was(b)) {
                *s += x + (y - x) * k;
            }
        }
        made.push((run[0].0, sum.map(|x| x / (run.len() + 1) as f32)));
    }
    for (i, c) in made {
        light[i as usize] = c;
    }
}

/// Each tile's texels a little smoothed: each the middle of its own (twice) and its four neighbors' (in its tile).
fn smooth(light: &mut [[f32; 3]]) {
    for tile in &LAID.tiles {
        let (w, h, at) = (usize::from(tile.w), usize::from(tile.h), tile.at as usize);
        let was: Vec<[f32; 3]> = light[at..at + w * h].to_vec();
        for y in 0..h {
            for x in 0..w {
                let mut sum = was[y * w + x].map(|c| c * 2.0);
                let mut n = 2.0;
                for (dx, dy) in [(-1i64, 0i64), (1, 0), (0, -1), (0, 1)] {
                    let (nx, ny) = (x as i64 + dx, y as i64 + dy);
                    if (0..w as i64).contains(&nx) && (0..h as i64).contains(&ny) {
                        let c = was[ny as usize * w + nx as usize];
                        for (s, v) in sum.iter_mut().zip(c) {
                            *s += v;
                        }
                        n += 1.0;
                    }
                }
                light[at + y * w + x] = sum.map(|c| c / n);
            }
        }
    }
}

/// How much a bake is: texels, triangles and lamps (for trying it).
#[cfg(test)]
pub(crate) fn size() -> (usize, usize, usize) {
    let p = prep();
    (p.texels.len(), p.tris.len(), p.lamps.len())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// What's too thin to shadow is the rails' bars and posts and the floodlights' masts, all of them, and nothing else: six faces for
    /// each of their limbs (a box's).
    #[test]
    fn only_rails_and_masts_are_too_thin_to_shadow() {
        let faces: &[Face] = &park::PARK;
        let marked = faces.iter().filter(|f| thin(f)).count();
        let limbs: usize = park::THIN.iter().map(|t| t.limbs.len()).sum();
        let masts = park::THIN.iter().filter(|t| t.mast).count();
        println!("{marked} faces marked for {limbs} limbs of {} rails and {masts} masts", park::THIN.len() - masts);
        assert!(marked == limbs * 6 && masts == 13, "{marked} faces for {limbs} limbs, {masts} masts");
    }

    /// How noisy the card's bake is: each texel near his spot against a bake of many more rounds (`PMS_NOISE_ROUNDS`, the last the
    /// best: 64 and 1024), on thin faces (rails, copings), on curves and on the flat; and how rough each bake is along its tiles (a
    /// texel against the middle of the two beside it, which a shadow's edge is too). Of 255, half of them, 90% and 99%, by night and
    /// by day. `cargo test --release -p pms --lib how_noisy -- --ignored --nocapture`.
    #[test]
    #[ignore = "measures"]
    fn how_noisy() {
        let gpu = pms_draw::straight::hardware().expect("a graphics card");
        let p = prep();
        let rounds: Vec<u32> = std::env::var("PMS_NOISE_ROUNDS").ok().map_or(vec![64, 1024], |r| r.split(',').map(|x| x.parse().unwrap()).collect());
        for (name, light) in [("night", night()), ("day", day())] {
            let bakes: Vec<Vec<[f32; 3]>> = rounds.iter().map(|&rounds| {
                let plan = Plan { rounds, far: rounds, most: std::time::Duration::from_secs(900), ..Plan::CARD };
                card::bake_on(&gpu, &p, Key::of(&light), &light, plan, 0.0, &mut Showing::none(light)).expect("baked").0.light.iter().map(|l| unpack(*l)).collect()
            }).collect();
            let best = bakes.last().unwrap();
            // Each texel's kind: on a thin face (a rail, a coping), on a curve, or flat; near his spot only.
            let mut kinds: Vec<Option<usize>> = vec![None; p.texels.len()];
            for (t, tile) in LAID.tiles.iter().enumerate() {
                let patch = &p.patches[t];
                if dist(patch.at(0.5, 0.5, 1.0, 1.0), [0.0, 0.0, 0.0]) > 45.0 { continue; }
                let thin = dist(patch.pts[0], patch.pts[1]).min(dist(patch.pts[0], patch.pts[3])) < 0.2;
                for i in tile.at..tile.at + u32::from(tile.w) * u32::from(tile.h) {
                    let curve = dot(p.texels[i as usize].n, patch.n) < 0.999;
                    kinds[i as usize] = Some(if thin { 0 } else if curve { 1 } else { 2 });
                }
            }
            for (b, r) in bakes.iter().zip(&rounds) {
                let mut off: [Vec<f32>; 3] = Default::default();
                let mut rough: [Vec<f32>; 3] = Default::default();
                for tile in &LAID.tiles {
                    let (w, h) = (usize::from(tile.w), usize::from(tile.h));
                    for y in 0..h {
                        for x in 0..w {
                            let i = tile.at as usize + y * w + x;
                            let Some(k) = kinds[i] else { continue };
                            off[k].push((0..3).map(|c| (b[i][c] - best[i][c]).abs()).fold(0.0, f32::max) * 255.0);
                            if x > 0 && x + 1 < w {
                                let (l, m, rr) = (b[i - 1], b[i], b[i + 1]);
                                rough[k].push((0..3).map(|c| (m[c] - (l[c] + rr[c]) / 2.0).abs()).fold(0.0, f32::max) * 255.0);
                            }
                        }
                    }
                }
                for (k, kind) in ["thin", "curve", "flat"].iter().enumerate() {
                    let pct = |v: &mut Vec<f32>, q: f32| { v.sort_by(f32::total_cmp); v.get(((v.len() as f32 - 1.0) * q) as usize).copied().unwrap_or(0.0) };
                    let n = off[k].len();
                    let (o50, o90, o99) = (pct(&mut off[k], 0.5), pct(&mut off[k], 0.9), pct(&mut off[k], 0.99));
                    let (r50, r90, r99) = (pct(&mut rough[k], 0.5), pct(&mut rough[k], 0.9), pct(&mut rough[k], 0.99));
                    println!("{name} {r:4} rounds, {kind:5} ({n:7} texels): off the best {o50:5.2} {o90:5.2} {o99:5.2} | rough {r50:5.2} {r90:5.2} {r99:5.2} (of 255: half, 90%, 99%)");
                }
            }
        }
    }

    /// Baking in a test (off unless a test asks).
    pub(crate) fn trying(on: bool) {
        TRYING.set(on);
    }

    /// `baked` as what's baked now, as a bake that's ended leaves it.
    pub(crate) fn install(lm: Lightmaps) {
        put(Some(Arc::new(lm)));
    }

    /// A rough bake of the park for `light`, good enough for a test, timed.
    pub(crate) fn baked(light: &Light) -> (std::time::Duration, Lightmaps) {
        let began = std::time::Instant::now();
        // `PMS_GI_KEEP`, a folder: each bake kept there, for this park, this light and how it was baked, and the next test that asks
        // for the same takes it from there (pictures of what isn't lit by it, the city's, the traffic's, the people's, come quicker).
        let card = std::env::var("PMS_GI_CARD").is_ok();
        let keep_at = std::env::var_os("PMS_GI_KEEP").map(|dir| {
            let k = Key::of(light);
            let how: Vec<String> = ["PMS_GI_RAYS", "PMS_GI_ROUNDS", "PMS_GI_SMOOTH"].iter().map(|v| std::env::var(v).unwrap_or_default()).collect();
            let name = format!("{}-{:016x}-{:?}-{:?}-{}-{}-{}.bin", if card { "card" } else { "processor" }, LAID.print, k.sun, k.earth, k.day, k.full, how.join("-"));
            std::path::PathBuf::from(dir).join(name.replace([' ', '[', ']', ','], ""))
        });
        if let Some(lm) = keep_at.as_ref().and_then(|at| load(at, GEN.fetch_add(1, Ordering::AcqRel) + 1)) {
            println!("the light taken from {}", keep_at.as_ref().map_or_else(String::new, |p| p.display().to_string()));
            return (began.elapsed(), lm);
        }
        let (took, lm) = baked_anew(light, card, began);
        if let Some(at) = &keep_at {
            keep(at, &lm).expect("the light kept");
        }
        (took, lm)
    }

    fn baked_anew(light: &Light, card: bool, began: std::time::Instant) -> (std::time::Duration, Lightmaps) {
        // `PMS_GI_CARD`: on this PC's graphics card, as the daemon bakes there (gi/card.rs), its plan and all, for pictures of what it
        // makes, as it makes it; with
        // `PMS_GI_RAYS` ways each texel looks each round (none: nothing bounced), for pictures with and without.
        if card {
            let gpu = pms_draw::straight::hardware().expect("a graphics card");
            let plan = std::env::var("PMS_GI_RAYS").ok().and_then(|r| r.parse().ok()).map_or(Plan::CARD, |rays| Plan { rays, ..Plan::CARD });
            // `PMS_GI_ROUNDS` and `PMS_GI_SMOOTH`: as many rounds, and smoothed as many times, however long it takes.
            let num = |k: &str| std::env::var(k).ok().and_then(|r| r.parse::<u32>().ok());
            let plan = Plan { rounds: num("PMS_GI_ROUNDS").unwrap_or(plan.rounds), smooth: num("PMS_GI_SMOOTH").unwrap_or(plan.smooth), ..plan };
            let (lm, worked) = card::bake_on(&gpu, &prep(), Key::of(light), light, plan, 0.0, &mut Showing::none(*light)).expect("baked on the card");
            println!("baked on the card: {} ms of its time, {} ms all told", worked.as_millis(), began.elapsed().as_millis());
            return (began.elapsed(), lm);
        }
        let rough = Plan { rounds: 2, far: 2, rays: 2, probe: 12, smooth: 2, most: std::time::Duration::MAX };
        let lm = bake_on_processor(&prep(), Key::of(light), light, rough, Pace::flat_out(), &mut Showing::none(*light));
        (began.elapsed(), lm)
    }

    /// A bake of the park for `light` as the daemon bakes it (`gentle`) or flat out, timed.
    pub(crate) fn baked_at(light: &Light, gentle: bool) -> std::time::Duration {
        let began = std::time::Instant::now();
        let _ = bake(Key::of(light), light, if gentle { Pace::gentle() } else { Pace::flat_out() }, false, &mut Showing::none(*light));
        began.elapsed()
    }

    /// A night's light (Earth half full) and a day's (the Sun well up).
    pub(crate) fn night() -> Light {
        Light { ambient: 0.3, sun: ([0.0, -1.0, 0.0], 0.0), earth: (norm([-0.075, 0.143, 1.0]), 0.25) }
    }

    /// The card's bake (gi/card.rs), on Windows' software device, is the processor's light: the same on average, and tile by tile
    /// within a little (each lights what it's done as it goes, and they go in steps of their own). The park nearest his spot, under
    /// the Sun, Earth and the lamps at once.
    #[test]
    fn the_card_bakes_the_light_the_processor_does() {
        let warp = pms_draw::straight::warp().expect("Windows' software device");
        let plan = Plan { rounds: 2, far: 2, rays: 3, probe: 6, smooth: 1, most: std::time::Duration::MAX };
        let mut p = make_ready(&park::PARK, &LAID);
        p.order.truncate(p.order.len() / 16);
        let light = Light { sun: (day().sun.0, 0.4), ..night() };
        let key = Key::of(&light);
        let cpu = bake_on_processor(&p, key, &light, plan, Pace::flat_out(), &mut Showing::none(light));
        let (card, _) = card::bake_on(&warp, &p, key, &light, plan, 0.0, &mut Showing::none(light)).expect("baked on the card");
        let mean = |l: &[u32]| l.iter().map(|p| unpack(*p)).map(|c| f64::from(c[0] + c[1] + c[2])).sum::<f64>() / l.len() as f64;
        let mut near: Vec<u32> = p.order.iter().map(|i| p.texels[*i as usize].tile).collect();
        near.dedup();
        let (mut all, mut off) = ((0.0, 0.0), 0);
        for t in near.iter().map(|t| &LAID.tiles[*t as usize]) {
            let range = t.at as usize..t.at as usize + usize::from(t.w) * usize::from(t.h);
            let (x, y) = (mean(&cpu.light[range.clone()]), mean(&card.light[range]));
            all = (all.0 + x, all.1 + y);
            off += usize::from((x - y).abs() > 0.06 + 0.1 * x);
        }
        eprintln!("{:.4} and {:.4} on average; {off} of {} tiles off by more than a little", all.0 / near.len() as f64, all.1 / near.len() as f64, near.len());
        assert!((all.0 - all.1).abs() < 0.01 * all.0, "the card's light on average {:.4}, the processor's {:.4}", all.1 / near.len() as f64, all.0 / near.len() as f64);
        assert!(off * 100 < near.len(), "{off} of {} tiles' light off by more than a little", near.len());
        let (pa, pb) = (cpu.probes.iter().flatten().map(|c| f64::from(c[0] + c[1] + c[2])).sum::<f64>(), card.probes.iter().flatten().map(|c| f64::from(c[0] + c[1] + c[2])).sum::<f64>());
        assert!((pa - pb).abs() < 0.02 * pa.max(1.0), "the probes: the card's {pb:.2}, the processor's {pa:.2}");
    }

    pub(crate) fn day() -> Light {
        Light { ambient: 0.55, sun: (norm([0.45, 0.55, 0.3]), 1.0), earth: (norm([-0.075, 0.143, 1.0]), 0.0) }
    }

    /// This process's private memory now and at most, in MB.
    fn private() -> (f64, f64) {
        use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX};
        use windows::Win32::System::Threading::GetCurrentProcess;
        let mut c = PROCESS_MEMORY_COUNTERS_EX { cb: size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32, ..Default::default() };
        let _ = unsafe { GetProcessMemoryInfo(GetCurrentProcess(), (&raw mut c).cast::<PROCESS_MEMORY_COUNTERS>(), c.cb) };
        (c.PrivateUsage as f64 / 1048576.0, c.PeakPagefileUsage as f64 / 1048576.0)
    }

    /// How long a bake takes, on the card with `PMS_GI_CARD` (as the pop-out's) and on the processor flat out without, and the memory
    /// it takes: night and day.
    #[test]
    #[ignore = "bakes the park twice, for timing it"]
    fn a_bake_takes() {
        for (name, light) in [("night", night()), ("day", day())] {
            let (took, lm) = if std::env::var_os("PMS_GI_CARD").is_some() {
                baked(&light)
            } else {
                let began = std::time::Instant::now();
                let lm = bake(Key::of(&light), &light, Pace::flat_out(), false, &mut Showing::none(light));
                (began.elapsed(), lm)
            };
            let (texels, tris, lamps) = size();
            let most = lm.light.iter().map(|p| unpack(*p)).fold(0.0f32, |a, c| a.max(c[0]).max(c[1]).max(c[2]));
            let mean: f32 = lm.light.iter().map(|p| unpack(*p)).map(|c| (c[0] + c[1] + c[2]) / 3.0).sum::<f32>() / lm.light.len() as f32;
            eprintln!("{name}: {:.2} s; {texels} texels, {tris} triangles, {lamps} lamps; light {mean:.3} on average, {most:.2} at most", took.as_secs_f64());
            let (now, peak) = private();
            eprintln!("  this test's memory: {now:.0} MB, {peak:.0} MB at most");
            let began = std::time::Instant::now();
            let atlas = atlas_of(&lm.light);
            eprintln!("  its atlas made in {:.1} ms ({} by {})", began.elapsed().as_secs_f64() * 1000.0, ATLAS_W, atlas.0);
            let began = std::time::Instant::now();
            let _ = print(&park::PARK, &LAID.tiles, &LAID.probes);
            eprintln!("  the park's print in {:.1} ms", began.elapsed().as_secs_f64() * 1000.0);
            if let Some(dir) = std::env::var_os("PMS_GI_DUMP") {
                let bytes: Vec<u8> = lm.light.iter().flat_map(|p| unpack(*p)).flat_map(|x| x.to_le_bytes()).collect();
                std::fs::write(std::path::Path::new(&dir).join(format!("{name}.f32")), bytes).unwrap();
            }
        }
    }

    /// How fast a bake goes, the park's tree made first: the best of three, night and day, flat out, in time and in the processor's
    /// cycles, all this test's threads' (which what other programs do doesn't change, as it does the time); and one gently, as the daemon bakes. With `PMS_GI_DUMP`, the light's written there too, to compare.
    #[test]
    #[ignore = "bakes the park seven times, for timing it"]
    fn how_fast_a_bake_goes() {
        fn cycles() -> u64 {
            use windows::Win32::System::{Threading::GetCurrentProcess, WindowsProgramming::QueryProcessCycleTime};
            let mut c = 0u64;
            // SAFETY: the process's own pseudo handle, and a u64 to write to.
            let _ = unsafe { QueryProcessCycleTime(GetCurrentProcess(), &mut c) };
            c
        }
        let began = std::time::Instant::now();
        let held = prep();
        eprintln!("made ready in {:.0} ms; {} lamps a tile and {} glowing lights of {}, on average", began.elapsed().as_secs_f64() * 1000.0, held.lamps_for.iter().map(Vec::len).sum::<usize>() / held.lamps_for.len(), held.glows_for.iter().map(Vec::len).sum::<usize>() / held.glows_for.len(), held.glows.len());
        eprintln!("gently, at night: {:.1} s", baked_at(&night(), true).as_secs_f64());
        for (name, light) in [("night", night()), ("day", day())] {
            let mut took = std::time::Duration::MAX;
            let mut spent = u64::MAX;
            let mut lm = None;
            for _ in 0..3 {
                let began = std::time::Instant::now();
                let before = cycles();
                lm = Some(bake(Key::of(&light), &light, Pace::flat_out(), false, &mut Showing::none(light)));
                spent = spent.min(cycles() - before);
                took = took.min(began.elapsed());
            }
            eprintln!("{name}: {:.0} ms and {:.2} G cycles at best, of {} texels", took.as_secs_f64() * 1000.0, spent as f64 / 1e9, LAID.texels);
            if let (Some(dir), Some(lm)) = (std::env::var_os("PMS_GI_DUMP"), lm) {
                let bytes: Vec<u8> = lm.light.iter().flat_map(|p| unpack(*p)).flat_map(|x| x.to_le_bytes()).collect();
                std::fs::write(std::path::Path::new(&dir).join(format!("{name}.f32")), bytes).unwrap();
            }
        }
    }

    /// A bake kept and read back is the same light; a file cut short, of another park's, or not one at all, isn't read.
    #[test]
    fn a_bake_kept_is_read_back_and_nothing_else_is() {
        let dir = std::env::temp_dir().join(format!("pms-gi-kept-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let at = dir.join("skate-light.bin");
        // No bake's: anything that isn't the same everywhere, bright here and there.
        let any = |k: usize| std::array::from_fn(|c| dice(k as u32, c as u32, 3) * if k.is_multiple_of(97) { 12.0 } else { 1.5 });
        let lm = Lightmaps::of(7, Key::of(&night()), (0..LAID.texels).map(any).collect(), (0..LAID.probes.len()).map(|k| std::array::from_fn(|axis| any(k * 6 + axis))).collect());
        keep(&at, &lm).unwrap();
        let back = load(&at, 8).expect("read back");
        assert_eq!((back.key, back.number), (lm.key, 8));
        assert!(lm.light == back.light);
        assert!(lm.probes.iter().zip(&back.probes).all(|(a, b)| a == b));
        assert!(back.atlas().1 == lm.atlas().1, "the atlas as it was");
        let whole = std::fs::read(&at).unwrap();
        for (name, bytes) in [("cut", whole[..whole.len() - 1].to_vec()), ("long", [whole.as_slice(), &[0]].concat()), ("other park", [&whole[..8], &[0u8; 8][..], &whole[16..]].concat()), ("not a number", [&whole[..whole.len() - 4], &f32::NAN.to_le_bytes()].concat()), ("not one", b"hello".to_vec())] {
            std::fs::write(&at, bytes).unwrap();
            assert!(load(&at, 9).is_none(), "{name}");
        }
        std::fs::remove_file(&at).unwrap();
        assert!(load(&at, 9).is_none(), "none there");
        std::fs::remove_dir(&dir).unwrap();
    }

    #[test]
    fn a_ray_meets_the_park_where_it_is_and_the_lamps_are_found() {
        let p = &*prep();
        // Straight down from over his spot: the ground, at his feet.
        let hit = meet(p, [0.3, 10.0, 0.3], [0.0, -1.0, 0.0], 100.0, false);
        assert!(hit.is_some_and(|(_, t, _, _)| (t - 10.0).abs() < 0.05), "{hit:?}");
        // Straight up from there: the sky.
        assert!(meet(p, [0.3, 0.2, 0.3], [0.0, 1.0, 0.0], 1000.0, true).is_none());
        let (texels, tris, lamps) = size();
        assert!(texels > 10_000 && tris > 10_000 && lamps >= park::floods().len() + 20, "{texels} texels, {tris} triangles, {lamps} lamps");
        // Every texel's on its face, every map's tiles are there, and each face is two triangles' worth of its own.
        assert_eq!(LAID.maps.len(), park::PARK.len());
        assert!(LAID.tiles.iter().all(|t| t.w >= 2 && t.h >= 2 && t.at as usize + usize::from(t.w) * usize::from(t.h) <= p.texels.len()));
    }
}
