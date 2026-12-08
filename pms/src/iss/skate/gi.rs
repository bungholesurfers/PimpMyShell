//! Global illumination in the skate park (`[iss] gi`, and the key on Number One's card): the light of
//! the park's lamps, the Sun's and Earth's, and all of it bounced round the park, worked out on the processor in the background and
//! kept as lightmaps on the park's faces, the way a game level of 2000 or so was lit by radiosity while its maker went for coffee
//! and lunch; and light probes, for what moves through it.
//!
//! - **What's lit**: each of the park's faces that takes the light (`Mat::lit`), in tiles (`TILE` across, the face's own if it's
//!   smaller), each a grid of texels as fine as it's near his spot (`TEXEL`: a quarter of a metre round him, as Quake III's were a
//!   little over a third). The painted pools under the street lamps go (`Lightmaps::hidden`): the lamps light the road themselves.
//! - **The light**: the Sun by day and Earth by night (moon.rs's `Light`), each shadowed by the park; the lamps, from dusk till
//!   dawn (`lamps_on`, a photocell), each a spot, shadowed: the street's (found as the undersides of their heads) and the
//!   floodlights over the park (park.rs's `FLOODS`); the sky, faint, for there's none; and the light off the park itself, bounced
//!   twice (texels a grid apart gather what their half of the world sends them, cosine-weighted and stratified, from the pass
//!   before: every fourth each way, and every other where the light those four have differs, a corner or a shadow's edge in what's
//!   bounced (`fill_in`); each tile far off only once, `LONE`; the rest blended from theirs), smoothed within each tile.
//! - **When**: whenever the light's moved enough to show (`Key`: the Sun or Earth a degree, day or night a step, the lamps on or
//!   off); what was baked last is drawn till the next is done, and kept on disk for the next time PimpMyShell starts (`keep`),
//!   which bakes only if the light's moved since. Out of the way of what's drawn (`Pace::gentle`): on a quarter of the threads,
//!   each resting as long as it works, below everything else and in efficiency mode, and never in the first `FIRST_WAIT` a TV
//!   draws the park. A bake's about a seventh of a second flat out, a second and a half gently; the real Sun moves a degree in two
//!   hours.
//! - **Drawn** by solid (`tri`: a texel's light, blended between four, for every pixel) and, on the card, by the graphics card
//!   (gpu3d's atlas). What moves (him, the crew, the traffic) takes the light of the probe nearest his hips (`Lightmaps::probe_at`):
//!   an ambient cube, the light from each of the six ways, with the Sun's and Earth's own on top.

use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, Ordering};
use std::sync::{Arc, LazyLock, PoisonError, RwLock};

use super::super::moon::Light;
use super::super::solid::{Ctx, Face, Rgb, V3, add, cross, dot, mul, norm, sub};
use super::park;

mod card;

/// A texel's side, in metres, by how far its tile is from his spot.
const TEXEL: [(f32, f32); 3] = [(36.0, 0.25), (90.0, 0.8), (f32::MAX, 8.0)];
/// A tile whose texels are this big or bigger gathers what's bounced once, for all of them (`Tile::lone`): the far city, where
/// two texels by two, the least a tile has, would otherwise gather four times for a few pixels.
const LONE: f32 = 8.0;
/// A tile's side, in metres, at most, for a face that comes within `TILE_NEAR` of his spot, and for one that doesn't; its texels
/// across, at most.
const TILE: (f32, f32) = (8.0, 128.0);
const TILE_NEAR: f32 = 90.0;
const TILE_MOST: usize = 64;
/// The longest a piece of a face is, for the rays (a face that's bigger is cut up for them, so that the tree can tell its parts
/// apart: the Moon's ground, hundreds of metres across, would otherwise be in the way of every ray).
const PIECE: f32 = 16.0;
/// How a texel gathers each bounce: so many ways round, by so many out from its normal, one ray in each (`.0 * .1` of them);
/// the second bounce, fainter, with half as many: few, for the first bounce's light comes off big, smooth faces (twice as many
/// rays come to the same light, within a thousandth), and what's left of their noise is smoothed out. Only some texels gather (`fill_in`), the rest blended from theirs: what's
/// bounced changes slowly across a face, and what comes straight, the shadows' edges, is every texel's own.
const GATHER: &[(usize, usize)] = &[(3, 4), (2, 3)];
/// How bright the Sun's and Earth's light is on what faces them square on (the drawing's 1 being as bright as a face gets); and
/// the sky's, by day and by night: there's no air to light it, but a picture with black where the Sun doesn't reach looks wrong.
const SUN: f32 = 0.92;
const EARTH: f32 = 0.95;
const SKY: (f32, f32) = (0.05, 0.03);
/// What a lamp's head gives off, seen, to what's lit by it bouncing (its color's times this); and how bright it's drawn while the
/// lamps are off.
const GLOW: f32 = 1.4;
pub(crate) const OFF_GLOW: f32 = 0.4;
/// Its probes, for what moves: a grid over the park so far apart (m), so many each way from its corner, at a body's middle.
const PROBE_STEP: f32 = 2.0;
const PROBES: (usize, usize) = (46, 37);
const PROBE_FROM: [f32; 2] = [-45.0, -15.0];
const PROBE_HIGH: f32 = 1.0;
const PROBE_RAYS: usize = 24;
/// How far off a surface a ray starts, not to meet it again.
const OFF: f32 = 0.01;

/// What a bake's for: the light as it'd show, to a degree and a step. A bake's done again when this changes.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub(crate) struct Key {
    sun: [i16; 3],
    earth: [i16; 3],
    day: i16,
    full: i16,
    lamps: bool,
}

impl Key {
    pub(crate) fn of(l: &Light) -> Key {
        let q = |v: V3| v.map(|c| (c * 57.3).round() as i16);
        Key { sun: q(l.sun.0), earth: q(l.earth.0), day: (l.sun.1 * 40.0).round() as i16, full: (l.earth.1 * 40.0).round() as i16, lamps: lamps_on(l) }
    }
}

/// The lamps' photocell: on as the Sun's light goes, off once it's back.
pub(crate) fn lamps_on(l: &Light) -> bool {
    l.sun.1 < 0.5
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
/// edges from it, its face, and where its corners are across the face (solid's `UV`).
#[derive(Clone, Copy)]
struct Tri {
    v0: V3,
    e1: V3,
    e2: V3,
    face: u32,
    uv: [[f32; 2]; 3],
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

/// A tile of a face's: its texels across and down, and where its first is.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Tile {
    pub w: u16,
    pub h: u16,
    pub at: u32,
    /// Far off (`LONE`), what's bounced to it gathered once for the whole tile, a few pixels on the screen.
    pub lone: bool,
}

/// A face's lightmap: its tiles across and down, and where its first is.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Map {
    tx: u16,
    ty: u16,
    first: u32,
}

/// A texel: where on the park it is, and which way it faces.
#[derive(Clone, Copy)]
struct Texel {
    p: V3,
    n: V3,
    /// Its tile (`Prep::tiles`).
    tile: u32,
}

/// What a face is to the light: how much it gives back (its color's, its texture's on average); what it gives off itself (a
/// lamp's head, while the lamps are on); or nothing (a painted pool, which goes).
#[derive(Clone, Copy)]
enum Stuff {
    Gives([f32; 3]),
    Glows([f32; 3]),
    Gone,
}

/// The park as the light's worked out on it, once: its triangles and their tree; its faces' maps, tiles and texels; what each
/// face is; and its lamps' heads.
struct Prep {
    tris: Vec<Tri>,
    nodes: Vec<Node4>,
    maps: Vec<Option<Map>>,
    tiles: Vec<Tile>,
    texels: Vec<Texel>,
    /// The texels that gather what's bounced first: every fourth one across and down each tile of those that may (`fine`), and
    /// its last row and column (`coarse`).
    gathers: Vec<u32>,
    stuff: Vec<Stuff>,
    lamps: Vec<Lamp>,
    /// Each tile's lamps that may light any of its texels (`reaches`): for most, a few of them.
    lamps_for: Vec<Vec<u16>>,
}

static PREP: LazyLock<Prep> = LazyLock::new(|| prep(&park::PARK));

/// The light baked: what it's for, its number (each bake's another), every texel's (as the drawing has light: 1, as lit as a face
/// gets by day), the faces that aren't drawn with it, and the probes.
pub(crate) struct Lightmaps {
    pub number: u32,
    key: Key,
    light: Vec<[f32; 3]>,
    probes: Vec<[[f32; 3]; 6]>,
    /// As the graphics card has it (`atlas`), made with the bake, out of the way of what's drawn.
    atlas: (usize, Vec<[u16; 4]>, Vec<[f32; 4]>),
}

/// A face's light, for drawing it: its map, the tiles and the light.
#[derive(Clone, Copy)]
pub(crate) struct FaceLight<'a> {
    map: Map,
    tiles: &'a [Tile],
    light: &'a [[f32; 3]],
}

impl FaceLight<'_> {
    /// The face's map as the graphics card's corners carry it (gpu3d.hlsl's `face_ps`): its first tile, plus one, from bit 12; its
    /// tiles across and down, less one, six bits each.
    pub(crate) fn packed(&self) -> u32 {
        ((self.map.first + 1) << 12) | (u32::from(self.map.tx - 1) << 6) | u32::from(self.map.ty - 1)
    }

    /// The light at (`u`, `v`) across the face (0 to 1 each, as solid's `UV`), between the four texels nearest.
    #[inline]
    pub(crate) fn at(&self, u: f32, v: f32) -> [f32; 3] {
        let (tx, ty) = (f32::from(self.map.tx), f32::from(self.map.ty));
        let (fu, fv) = (u.clamp(0.0, 0.9999) * tx, v.clamp(0.0, 0.9999) * ty);
        let (a, b) = (fu as usize, fv as usize);
        let tile = self.tiles[self.map.first as usize + b * usize::from(self.map.tx) + a];
        let (w, h) = (usize::from(tile.w), usize::from(tile.h));
        let x = ((fu - a as f32) * w as f32 - 0.5).clamp(0.0, (w - 1) as f32);
        let y = ((fv - b as f32) * h as f32 - 0.5).clamp(0.0, (h - 1) as f32);
        let (x0, y0) = (x as usize, y as usize);
        let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
        let (kx, ky) = (x - x0 as f32, y - y0 as f32);
        let at = |x: usize, y: usize| self.light[tile.at as usize + y * w + x];
        let (p, q, r, s) = (at(x0, y0), at(x1, y0), at(x0, y1), at(x1, y1));
        std::array::from_fn(|c| (p[c] * (1.0 - kx) + q[c] * kx) * (1.0 - ky) + (r[c] * (1.0 - kx) + s[c] * kx) * ky)
    }
}

impl Lightmaps {
    /// Face `face`'s light, of the park's (park.rs's `PARK`, in its order), if it's lit by a map.
    pub(crate) fn face(&self, face: usize) -> Option<FaceLight<'_>> {
        let prep = &*PREP;
        prep.maps.get(face).copied().flatten().map(|map| FaceLight { map, tiles: &prep.tiles, light: &self.light })
    }

    /// Whether face `face` of the park's isn't drawn, the lamps lighting what it was painted to look lit.
    pub(crate) fn hidden(&self, face: usize) -> bool {
        matches!(PREP.stuff.get(face), Some(Stuff::Gone))
    }

    /// Whether face `face` of the park's is a lamp's head with the lamps off (by day): drawn as dim as `OFF_GLOW`, not glowing.
    pub(crate) fn dark(&self, face: usize) -> bool {
        !self.key.lamps && matches!(PREP.stuff.get(face), Some(Stuff::Glows(_)))
    }

    /// The light from each of the six ways (+x, -x, +y, -y, +z, -z) at `p`, from the probes round it: the lamps', the sky's and
    /// what the park sends back, but not the Sun's or Earth's own, which a face facing them has on top (solid's `lit3`).
    pub(crate) fn probe_at(&self, p: V3) -> [[f32; 3]; 6] {
        let fx = ((p[0] - PROBE_FROM[0]) / PROBE_STEP).clamp(0.0, (PROBES.0 - 1) as f32);
        let fz = ((p[2] - PROBE_FROM[1]) / PROBE_STEP).clamp(0.0, (PROBES.1 - 1) as f32);
        let (x0, z0) = (fx as usize, fz as usize);
        let (x1, z1) = ((x0 + 1).min(PROBES.0 - 1), (z0 + 1).min(PROBES.1 - 1));
        let (kx, kz) = (fx - x0 as f32, fz - z0 as f32);
        let at = |x: usize, z: usize| self.probes[z * PROBES.0 + x];
        let (a, b, c, d) = (at(x0, z0), at(x1, z0), at(x0, z1), at(x1, z1));
        std::array::from_fn(|k| std::array::from_fn(|ch| (a[k][ch] * (1.0 - kx) + b[k][ch] * kx) * (1.0 - kz) + (c[k][ch] * (1.0 - kx) + d[k][ch] * kx) * kz))
    }
}

/// The Sun's and Earth's own light on a face facing `n`, as a bake has it (`direct`), but with nothing in their way: for what
/// moves, lit by a probe (solid's `lit3`).
#[inline]
pub(crate) fn straight(l: &Light, n: V3) -> f32 {
    SUN * l.sun.1 * dot(n, l.sun.0).max(0.0) + EARTH * l.earth.1 * dot(n, l.earth.0).max(0.0)
}

/// The texels as the graphics card has them: an atlas `ATLAS_W` across, each tile where `ATLAS.places` says (shelf by shelf, the
/// tallest first), and how tall it came out.
pub(crate) const ATLAS_W: usize = 2048;

struct Atlas {
    places: Vec<[u16; 2]>,
    h: usize,
}

static ATLAS: LazyLock<Atlas> = LazyLock::new(|| {
    let tiles = &PREP.tiles;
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
    /// The atlas for the graphics card: how tall it is (`ATLAS_W` across), its texels (each the light over 4, as 16 bits a channel,
    /// red, green, blue and nothing, a row after another), and each tile's place in it and size (x, y, across, down).
    pub(crate) fn atlas(&self) -> (usize, &[[u16; 4]], &[[f32; 4]]) {
        (self.atlas.0, &self.atlas.1, &self.atlas.2)
    }

    /// `light` as a bake leaves it, for `key`, numbered `number`, with its atlas made.
    fn of(number: u32, key: Key, light: Vec<[f32; 3]>, probes: Vec<[[f32; 3]; 6]>) -> Lightmaps {
        let atlas = atlas_of(&light);
        Lightmaps { number, key, light, probes, atlas }
    }
}

fn atlas_of(light: &[[f32; 3]]) -> (usize, Vec<[u16; 4]>, Vec<[f32; 4]>) {
    let (tiles, at) = (&PREP.tiles, &*ATLAS);
    let mut px = vec![[0u16; 4]; ATLAS_W * at.h.max(1)];
    let to16 = |k: f32| ((k / 4.0).clamp(0.0, 1.0) * 65535.0).round() as u16;
    for (t, place) in tiles.iter().zip(&at.places) {
        let (w, h) = (usize::from(t.w), usize::from(t.h));
        for y in 0..h {
            for x in 0..w {
                let k = light[t.at as usize + y * w + x];
                px[(usize::from(place[1]) + y) * ATLAS_W + usize::from(place[0]) + x] = [to16(k[0]), to16(k[1]), to16(k[2]), 0];
            }
        }
    }
    let table = tiles.iter().zip(&at.places).map(|(t, p)| [f32::from(p[0]), f32::from(p[1]), f32::from(t.w), f32::from(t.h)]).collect();
    (at.h.max(1), px, table)
}

/// The six ways a probe looks.
const AXES: [V3; 6] = [[1.0, 0.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0], [0.0, 0.0, -1.0]];

/// The light from `cube` (a probe's) on a face facing `n`: each way's, as much as the face faces it.
#[inline]
pub(crate) fn cubed(cube: &[[f32; 3]; 6], n: V3) -> [f32; 3] {
    let w = [n[0].max(0.0), (-n[0]).max(0.0), n[1].max(0.0), (-n[1]).max(0.0), n[2].max(0.0), (-n[2]).max(0.0)].map(|x| x * x);
    std::array::from_fn(|c| (0..6).map(|k| cube[k][c] * w[k]).sum())
}

// --- What's baked now, and asking for another --------------------------------------------------------------------------------

static NOW: RwLock<Option<Arc<Lightmaps>>> = RwLock::new(None);
/// When the park was first asked for its light, and how long after that the first bake waits.
static FIRST: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
const FIRST_WAIT: std::time::Duration = std::time::Duration::from_secs(10);
static BAKING: AtomicBool = AtomicBool::new(false);
static GEN: AtomicU32 = AtomicU32::new(0);
/// How many texels gathered each bounce, the last bake (for trying it).
static GATHERED: [AtomicU32; 2] = [AtomicU32::new(0), AtomicU32::new(0)];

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
        *NOW.write().unwrap_or_else(PoisonError::into_inner) = None;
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
                *NOW.write().unwrap_or_else(PoisonError::into_inner) = Some(Arc::new(kept));
                if let Ok(mut made) = MADE.lock() {
                    *made = Some((Made::Kept, std::time::Duration::ZERO, std::time::Instant::now()));
                }
                if done {
                    return;
                }
            }
            // Not in the first seconds PimpMyShell draws the park: what else a TV starting has to do goes first.
            if let Some(wait) = FIRST_WAIT.checked_sub(FIRST.get_or_init(std::time::Instant::now).elapsed())
                && !cfg!(test)
            {
                doing(Doing::Waiting);
                std::thread::sleep(wait);
            }
            let number = GEN.fetch_add(1, Ordering::AcqRel) + 1;
            let began = std::time::Instant::now();
            let baked = bake(key, &light, number, Pace::gentle());
            if let Ok(mut made) = MADE.lock() {
                *made = Some((if LAST_ON_CARD.load(Ordering::Acquire) { Made::Card } else { Made::Processor }, began.elapsed(), std::time::Instant::now()));
            }
            // Said now and then: a fake Sun sped up has one bake after another.
            static SAID: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);
            if let Ok(mut said) = SAID.lock()
                && said.is_none_or(|at| at.elapsed() > std::time::Duration::from_secs(600))
            {
                *said = Some(std::time::Instant::now());
                let (texels, tris, lamps) = size();
                let gathered = GATHERED[0].load(Ordering::Relaxed);
                crate::log(format!("Number One: the skate park's light baked in {:.1} s ({texels} texels, {gathered} of them gathering, {tris} triangles, {} lamps lit)", began.elapsed().as_secs_f64(), if key.lamps { lamps } else { 0 }));
            }
            let baked = Arc::new(baked);
            *NOW.write().unwrap_or_else(PoisonError::into_inner) = Some(baked.clone());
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
// (`%LOCALAPPDATA%\PimpMyShell\skate-light.bin`, about 1.5 MB). What it holds: `KEPT_MAGIC`; the park's print (`print`: a park
// that's changed since doesn't take it); the bake's `Key`; its texels and probes, how many; each texel's light as 16 bits a channel,
// over `KEPT_MOST`; each probe's as 32-bit floats. All little-endian. The uninstaller takes it away by its name.

const KEPT_MAGIC: &[u8; 8] = b"PMSGIL01";
const KEPT_MOST: f32 = 8.0;

/// Where the last bake's kept; never in a test (`load` and `keep` are tried on a file of the test's own).
fn kept() -> Option<std::path::PathBuf> {
    // Not in an instrumented build either (PGO training): it bakes, as it's there to be trained, and leaves yours as it was.
    if cfg!(test) || cfg!(pms_pgo) { None } else { Some(pms_tap::data_dir().join("skate-light.bin")) }
}

/// The park as it's lit, to tell a bake of another's: its texels where they are and which way they face, its tiles, its probes.
fn print() -> u64 {
    let p = &*PREP;
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    let mut take = |x: u32| {
        for b in x.to_le_bytes() {
            h = (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3);
        }
    };
    take(p.texels.len() as u32);
    take(p.tiles.len() as u32);
    take((PROBES.0 * PROBES.1) as u32);
    for t in &p.tiles {
        take(u32::from(t.w) << 16 | u32::from(t.h));
    }
    for t in p.texels.iter().step_by(7) {
        for x in t.p.iter().chain(&t.n) {
            take(x.to_bits());
        }
    }
    h
}

/// `lm` written to `at`, by way of a file beside it that's then put in its place: one left half-written is never read.
fn keep(at: &std::path::Path, lm: &Lightmaps) -> std::io::Result<()> {
    let mut b = Vec::with_capacity(48 + lm.light.len() * 6 + lm.probes.len() * 72);
    b.extend_from_slice(KEPT_MAGIC);
    b.extend_from_slice(&print().to_le_bytes());
    let k = lm.key;
    for x in k.sun.iter().chain(&k.earth).chain([&k.day, &k.full]) {
        b.extend_from_slice(&x.to_le_bytes());
    }
    b.push(u8::from(k.lamps));
    b.extend_from_slice(&(lm.light.len() as u32).to_le_bytes());
    b.extend_from_slice(&(lm.probes.len() as u32).to_le_bytes());
    for c in lm.light.iter().flatten() {
        b.extend_from_slice(&(((c / KEPT_MOST).clamp(0.0, 1.0) * 65535.0).round() as u16).to_le_bytes());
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
    if take(8)? != KEPT_MAGIC || take(8)? != print().to_le_bytes() {
        return None;
    }
    let mut i16s = [0i16; 8];
    for x in &mut i16s {
        *x = i16::from_le_bytes(take(2)?.try_into().ok()?);
    }
    let lamps = take(1)?[0] != 0;
    let key = Key { sun: [i16s[0], i16s[1], i16s[2]], earth: [i16s[3], i16s[4], i16s[5]], day: i16s[6], full: i16s[7], lamps };
    let texels = u32::from_le_bytes(take(4)?.try_into().ok()?) as usize;
    let probes = u32::from_le_bytes(take(4)?.try_into().ok()?) as usize;
    if texels != PREP.texels.len() || probes != PROBES.0 * PROBES.1 {
        return None;
    }
    let light: Vec<[f32; 3]> = take(texels * 6)?.as_chunks::<6>().0.iter().map(|c| std::array::from_fn(|k| f32::from(u16::from_le_bytes([c[2 * k], c[2 * k + 1]])) / 65535.0 * KEPT_MOST)).collect();
    let floats: Vec<f32> = take(probes * 72)?.as_chunks::<4>().0.iter().map(|c| f32::from_le_bytes(*c)).collect();
    if !r.is_empty() {
        return None;
    }
    let probes = floats.as_chunks::<18>().0.iter().map(|p| std::array::from_fn(|a| std::array::from_fn(|c| p[a * 3 + c]))).collect();
    Some(Lightmaps::of(number, key, light, probes))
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

/// The colors that glow as a lamp's head does, as the park's meshes have them: the street lamps' blue, a floodlight's white; and
/// the strip's lit rooms and neon (shops.rs).
fn glows(c: Rgb) -> bool {
    c == park::BLUE_LAMP || c == park::FLOOD || super::shops::GLOWING.contains(&c)
}

fn prep(faces: &[Face]) -> Prep {
    let mut tris = Vec::new();
    let mut maps = Vec::with_capacity(faces.len());
    let mut tiles = Vec::new();
    let mut texels = Vec::new();
    let mut stuff = Vec::with_capacity(faces.len());
    let mut lamps = Vec::new();
    for (i, f) in faces.iter().enumerate() {
        let what = if !f.mat.lit && f.mat.color == park::BLUE_POOL {
            Stuff::Gone
        } else if !f.mat.lit && glows(f.mat.color) {
            Stuff::Glows(f.mat.color.map(|c| f32::from(c) / 255.0 * GLOW))
        } else {
            Stuff::Gives(gives(f))
        };
        stuff.push(what);
        if matches!(what, Stuff::Gone) {
            maps.push(None);
            continue;
        }
        // A street lamp's head, from under it (its bar's, not the cap's on its pole): its light, down.
        if !f.mat.lit && f.mat.color == park::BLUE_LAMP && f.n[1] < -0.9 && dot(cross(sub(f.pts[1], f.pts[0]), sub(f.pts[3], f.pts[0])), cross(sub(f.pts[1], f.pts[0]), sub(f.pts[3], f.pts[0]))).sqrt() > 0.3 {
            let mid = mul(f.pts.iter().fold([0.0; 3], |s, p| add(s, *p)), 0.25);
            lamps.push(Lamp { p: add(mid, [0.0, -0.05, 0.0]), dir: [0.0, -1.0, 0.0], edge: 0.05, full: 0.6, light: park::STREET_LIGHT });
        }
        // For the rays: in pieces no bigger than `PIECE`, each two triangles, as solid draws the face.
        let len = |a: usize, b: usize, c: usize, d: usize| dist(f.pts[a], f.pts[b]).max(dist(f.pts[d], f.pts[c]));
        let (lu, lv) = (len(0, 1, 2, 3), len(0, 3, 2, 1));
        let (pu, pv) = ((lu / PIECE).ceil().clamp(1.0, 64.0) as usize, (lv / PIECE).ceil().clamp(1.0, 64.0) as usize);
        for b in 0..pv {
            for a in 0..pu {
                let (u0, u1, v0, v1) = (a as f32 / pu as f32, (a + 1) as f32 / pu as f32, b as f32 / pv as f32, (b + 1) as f32 / pv as f32);
                let corner = [[u0, v0], [u1, v0], [u1, v1], [u0, v1]];
                for (x, y, z) in [(0, 1, 2), (0, 2, 3)] {
                    let uv = [corner[x], corner[y], corner[z]];
                    let p = uv.map(|c| on_face(f, c[0], c[1]));
                    let (e1, e2) = (sub(p[1], p[0]), sub(p[2], p[0]));
                    if dot(cross(e1, e2), cross(e1, e2)) > 1e-12 {
                        tris.push(Tri { v0: p[0], e1, e2, face: i as u32, uv });
                    }
                }
            }
        }
        if !f.mat.lit {
            maps.push(None);
            continue;
        }
        // Tiles as big as `TILE` has them, each its texels as fine as it's near his spot.
        let nearest_corner = (0..=8).flat_map(|j| (0..=8).map(move |k| (k as f32 / 8.0, j as f32 / 8.0))).map(|(u, v)| on_face(f, u, v)).map(|p| p[0].hypot(p[2])).fold(f32::MAX, f32::min);
        let tile = if nearest_corner <= TILE_NEAR { TILE.0 } else { TILE.1 };
        let (tx, ty) = ((lu / tile).ceil().clamp(1.0, 64.0) as usize, (lv / tile).ceil().clamp(1.0, 64.0) as usize);
        let first = tiles.len() as u32;
        for b in 0..ty {
            for a in 0..tx {
                let mid = on_face(f, (a as f32 + 0.5) / tx as f32, (b as f32 + 0.5) / ty as f32);
                let far = mid[0].hypot(mid[2]);
                let side = TEXEL.iter().find(|(out, _)| far <= *out).map_or(2.0, |(_, s)| *s);
                let w = ((lu / tx as f32 / side).ceil() as usize).clamp(2, TILE_MOST);
                let h = ((lv / ty as f32 / side).ceil() as usize).clamp(2, TILE_MOST);
                tiles.push(Tile { w: w as u16, h: h as u16, at: texels.len() as u32, lone: side >= LONE });
                for j in 0..h {
                    for k in 0..w {
                        let u = (a as f32 + (k as f32 + 0.5) / w as f32) / tx as f32;
                        let v = (b as f32 + (j as f32 + 0.5) / h as f32) / ty as f32;
                        texels.push(Texel { p: add(on_face(f, u, v), mul(f.n, OFF)), n: f.n, tile: tiles.len() as u32 - 1 });
                    }
                }
            }
        }
        maps.push(Some(Map { tx: tx as u16, ty: ty as u16, first }));
    }
    // The floodlights over the park, each a spot down on it.
    for (foot, aim) in park::FLOODS {
        let p = [foot[0], park::FLOOD_HIGH - 0.3, foot[1]];
        lamps.push(Lamp { p, dir: norm(sub(aim, p)), edge: 0.78, full: 0.93, light: park::FLOOD_LIGHT });
    }
    let nodes = wide(&tree(&mut tris));
    let gathers = tiles
        .iter()
        .flat_map(|t| {
            let (xs, ys) = if t.lone { (vec![t.w / 2], vec![t.h / 2]) } else { (coarse(t.w), coarse(t.h)) };
            ys.into_iter().flat_map(move |y| xs.clone().into_iter().map(move |x| t.at + u32::from(y) * u32::from(t.w) + u32::from(x)))
        })
        .collect();
    let lamps_for = tiles
        .iter()
        .map(|t| {
            let mine = &texels[t.at as usize..t.at as usize + usize::from(t.w) * usize::from(t.h)];
            let mid = mul(mine.iter().fold([0.0; 3], |a, x| add(a, x.p)), 1.0 / mine.len() as f32);
            let r = mine.iter().fold(0.0f32, |a, x| a.max(dot(sub(x.p, mid), sub(x.p, mid)).sqrt()));
            (0..lamps.len() as u16).filter(|k| reaches(&lamps[usize::from(*k)], mid, r, mine[0].n)).collect()
        })
        .collect();
    Prep { tris, nodes, maps, tiles, texels, gathers, stuff, lamps, lamps_for }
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

/// 0, 2, 4 and on short of `n`, and its last, `n - 1`: what's between two of them is always one, either side of it.
fn every_other(n: u16) -> impl Iterator<Item = u16> {
    (0..n).step_by(2).chain(n.is_multiple_of(2).then_some(n - 1))
}

/// Of `n` texels across, those that may gather what's bounced (`every_other`), and of those, the ones that always do: every fourth,
/// and the last.
fn coarse(n: u16) -> Vec<u16> {
    let fine: Vec<u16> = every_other(n).collect();
    let last = fine.last().copied();
    fine.iter().copied().filter(|x| x % 4 == 0 || Some(*x) == last).collect()
}

/// How much the light can differ across one of the coarse grid's cells (between its brightest corner and its darkest, as a part of
/// the brightest, a little more than that in the dark) before the fine grid's texels in it gather their own: a shadow's edge in
/// what's bounced, a corner, what's under a bench.
const REFINE: f32 = 0.35;
const REFINE_DARK: f32 = 0.03;

/// Each tile's texels of the fine grid (`every_other`) between those of the coarse one (`coarse`), from what's `got` there:
/// where a cell's corners differ too much (`REFINE`), each that's not `done` gathers its own, by `gather`, at `pace`; elsewhere,
/// it's the corners' blended. Returns how many gathered.
fn fill_in(p: &Prep, got: &mut [[f32; 3]], pace: Pace, gather: &(dyn Fn(usize) -> [f32; 3] + Sync)) -> usize {
    let luma = |c: [f32; 3]| 0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2];
    let mut done = vec![false; got.len()];
    for i in &p.gathers {
        done[*i as usize] = true;
    }
    let cells = |t: &Tile| {
        let (fx, fy): (Vec<u16>, Vec<u16>) = (every_other(t.w).collect(), every_other(t.h).collect());
        let (cx, cy) = (coarse(t.w), coarse(t.h));
        (fx, fy, cx, cy)
    };
    let mut more = Vec::new();
    for t in p.tiles.iter().filter(|t| !t.lone) {
        let (fx, fy, cx, cy) = cells(t);
        let at = |x: u16, y: u16| t.at as usize + usize::from(y) * usize::from(t.w) + usize::from(x);
        for wy in cy.windows(2) {
            for wx in cx.windows(2) {
                let l = [at(wx[0], wy[0]), at(wx[1], wy[0]), at(wx[0], wy[1]), at(wx[1], wy[1])].map(|i| luma(got[i]));
                let (most, least) = (l.iter().fold(0.0f32, |a, b| a.max(*b)), l.iter().fold(f32::MAX, |a, b| a.min(*b)));
                if most - least <= REFINE * (most + REFINE_DARK) {
                    continue;
                }
                for &y in fy.iter().filter(|y| (wy[0]..=wy[1]).contains(y)) {
                    for &x in fx.iter().filter(|x| (wx[0]..=wx[1]).contains(x)) {
                        let i = at(x, y);
                        if !done[i] {
                            done[i] = true;
                            more.push(i as u32);
                        }
                    }
                }
            }
        }
    }
    let gathered = each(more.len(), pace, &|g| gather(more[g] as usize));
    for (i, c) in more.iter().zip(gathered) {
        got[*i as usize] = c;
    }
    for t in &p.tiles {
        let at = |x: u16, y: u16| t.at as usize + usize::from(y) * usize::from(t.w) + usize::from(x);
        if t.lone {
            let c = got[at(t.w / 2, t.h / 2)];
            got[t.at as usize..at(0, t.h)].fill(c);
            continue;
        }
        let (fx, fy, cx, cy) = cells(t);
        for wy in cy.windows(2) {
            for wx in cx.windows(2) {
                let c = [got[at(wx[0], wy[0])], got[at(wx[1], wy[0])], got[at(wx[0], wy[1])], got[at(wx[1], wy[1])]];
                for &y in fy.iter().filter(|y| (wy[0]..=wy[1]).contains(y)) {
                    let v = f32::from(y - wy[0]) / f32::from(wy[1] - wy[0]);
                    for &x in fx.iter().filter(|x| (wx[0]..=wx[1]).contains(x)) {
                        let i = at(x, y);
                        if done[i] {
                            continue;
                        }
                        let u = f32::from(x - wx[0]) / f32::from(wx[1] - wx[0]);
                        got[i] = std::array::from_fn(|k| (c[0][k] * (1.0 - u) + c[1][k] * u) * (1.0 - v) + (c[2][k] * (1.0 - u) + c[3][k] * u) * v);
                    }
                }
            }
        }
    }
    p.gathers.len() + more.len()
}

/// Each tile's texels that didn't gather (`fill_in`'s fine grid) the middle of the two either side that did: across on the rows
/// that gathered, then down.
fn between(p: &Prep, got: &mut [[f32; 3]]) {
    let mid = |a: [f32; 3], b: [f32; 3]| std::array::from_fn(|c| (a[c] + b[c]) * 0.5);
    for t in p.tiles.iter().filter(|t| !t.lone) {
        let (w, h, at) = (usize::from(t.w), usize::from(t.h), t.at as usize);
        let row = |y: usize| at + y * w;
        for y in every_other(t.h).map(usize::from) {
            for x in (1..w.saturating_sub(1)).step_by(2) {
                got[row(y) + x] = mid(got[row(y) + x - 1], got[row(y) + x + 1]);
            }
        }
        for y in (1..h.saturating_sub(1)).step_by(2) {
            for x in 0..w {
                got[row(y) + x] = mid(got[row(y - 1) + x], got[row(y + 1) + x]);
            }
        }
    }
}

fn dist(a: V3, b: V3) -> f32 {
    let d = sub(a, b);
    dot(d, d).sqrt()
}

/// Where (`u`, `v`) across face `f` is (0 to 1 each, as solid's `UV`), as solid draws it: two triangles, 0 1 2 and 0 2 3.
fn on_face(f: &Face, u: f32, v: f32) -> V3 {
    let [p0, p1, p2, p3] = f.pts;
    if v <= u { add(add(p0, mul(sub(p1, p0), u - v)), mul(sub(p2, p0), v)) } else { add(add(p0, mul(sub(p2, p0), u)), mul(sub(p3, p0), v - u)) }
}

/// What a face gives back of the light, 0 to 1 each: its color, or its texture's, on average over it.
fn gives(f: &Face) -> [f32; 3] {
    let c = match f.mat.tex {
        None => f.mat.color.map(f32::from),
        Some(tex) => {
            let ctx = Ctx::default();
            let mut sum = [0.0f32; 3];
            for j in 0..4 {
                for i in 0..4 {
                    let (u, v) = ((i as f32 + 0.5) / 4.0, (j as f32 + 0.5) / 4.0);
                    let o = on_face(&Face { pts: f.obj, ..*f }, u, v);
                    let c = tex(&ctx, f.mat.param, u, v, o);
                    for (s, x) in sum.iter_mut().zip(c) {
                        *s += f32::from(x) / 16.0;
                    }
                }
            }
            sum
        }
    };
    c.map(|x| x / 255.0)
}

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

/// What the ray from `o` along `d` (of length 1) meets first before `most`: the triangle, how far, and where on its face (`u`,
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
            let q = cross(d, t.e2);
            let det = dot(t.e1, q);
            if det.abs() < 1e-12 {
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

/// The way out of a surface facing `n` for stratum (`i`, `j`) of `GATHER`-like (`a`, `b`) strata, at random in it (`r1`, `r2`),
/// as likely as the surface faces it (cosine-weighted).
fn out_of(n: V3, (i, j): (usize, usize), (a, b): (usize, usize), (r1, r2): (f32, f32)) -> V3 {
    let (t, s) = frame(n);
    let phi = std::f32::consts::TAU * (i as f32 + r1) / a as f32;
    let r = ((j as f32 + r2) / b as f32).sqrt();
    let z = (1.0 - r * r).max(0.0).sqrt();
    norm(add(add(mul(t, r * phi.cos()), mul(s, r * phi.sin())), mul(n, z)))
}

/// What's lit at `p`, facing `n`, straight from the Sun or Earth and from `lamps` (as the drawing has light), each where nothing's
/// in the way.
fn direct<'a>(p: &Prep, light: &Light, lamps: impl IntoIterator<Item = &'a Lamp>, at: V3, n: V3) -> [f32; 3] {
    let mut sum = [0.0f32; 3];
    for (way, much) in [(light.sun.0, SUN * light.sun.1), (light.earth.0, EARTH * light.earth.1)] {
        let c = dot(n, way);
        if much > 0.002 && c > 0.0 && meet(p, at, way, 5000.0, true).is_none() {
            for s in &mut sum {
                *s += much * c;
            }
        }
    }
    for lamp in lamps {
        let to = sub(lamp.p, at);
        let d2 = dot(to, to);
        // What it can't light, found before the sums that cost (a root, divisions), as most lamps can't light most texels: behind
        // the face, too far off for its light to show (at most its brightest, square on, in its spot's middle), or outside its spot.
        if dot(n, to) <= 0.0 || d2.max(0.5) * 0.003 > lamp.light[0].max(lamp.light[1]).max(lamp.light[2]) {
            continue;
        }
        let d = d2.sqrt();
        if -dot(to, lamp.dir) <= lamp.edge * d {
            continue;
        }
        let l = mul(to, 1.0 / d.max(1e-6));
        let c = dot(n, l);
        if c <= 0.0 {
            continue;
        }
        let spot = ((dot(mul(l, -1.0), lamp.dir) - lamp.edge) / (lamp.full - lamp.edge)).clamp(0.0, 1.0);
        let k = spot * spot * (3.0 - 2.0 * spot) * c / d2.max(0.5);
        if k * lamp.light.iter().fold(0.0f32, |a, b| a.max(*b)) < 0.003 || meet(p, at, l, d - 0.25, true).is_some() {
            continue;
        }
        for (s, x) in sum.iter_mut().zip(lamp.light) {
            *s += k * x;
        }
    }
    sum
}

/// The light coming to `at` along `d`: what it meets gives back of the light on it (as `lit`, the pass before, has it), or gives
/// off; the sky's, if it meets nothing.
fn seen(p: &Prep, lit: &[[f32; 3]], light: &Light, lamps_on: bool, sky: f32, at: V3, d: V3) -> [f32; 3] {
    let Some((tri, _, u, v)) = meet(p, at, d, 5000.0, false) else { return [sky; 3] };
    let face = p.tris[tri as usize].face as usize;
    match p.stuff[face] {
        Stuff::Glows(c) => {
            if lamps_on {
                c
            } else {
                [0.0; 3]
            }
        }
        Stuff::Gone => [sky; 3],
        Stuff::Gives(c) => {
            let there = match p.maps[face] {
                Some(map) => nearest(p, map, lit, u, v),
                // A face that's never lit by a map (one that glows by its own color, a sign): about as lit as a face facing the
                // light there.
                None => [sky + SUN * light.sun.1 * 0.5 + EARTH * light.earth.1 * 0.5; 3],
            };
            std::array::from_fn(|k| c[k] * there[k])
        }
    }
}

/// The texel of `map` nearest (`u`, `v`), as `lit` has it.
fn nearest(p: &Prep, map: Map, lit: &[[f32; 3]], u: f32, v: f32) -> [f32; 3] {
    let (fu, fv) = (u.clamp(0.0, 0.9999) * f32::from(map.tx), v.clamp(0.0, 0.9999) * f32::from(map.ty));
    let (a, b) = (fu as usize, fv as usize);
    let tile = p.tiles[map.first as usize + b * usize::from(map.tx) + a];
    let x = (((fu - a as f32) * f32::from(tile.w)) as usize).min(usize::from(tile.w) - 1);
    let y = (((fv - b as f32) * f32::from(tile.h)) as usize).min(usize::from(tile.h) - 1);
    lit.get(tile.at as usize + y * usize::from(tile.w) + x).copied().unwrap_or([0.0; 3])
}

/// The light everywhere on the park for `light` (`key`, as it'd show), baked at `pace`: the Sun's or Earth's and the lamps'
/// straight, then that bounced twice, smoothed; and the probes. Numbered `number`.
fn bake(key: Key, light: &Light, number: u32, pace: Pace) -> Lightmaps {
    // On the graphics card the TVs draw with, where there is one: more light, sooner (gi/card.rs). The processor's, if not.
    doing(Doing::OnCard);
    if let Some(lm) = card::bake(key, light, number, card::MORE, pace.rest) {
        GATHERED[0].store(PREP.texels.len() as u32, Ordering::Relaxed);
        LAST_ON_CARD.store(true, Ordering::Release);
        return lm;
    }
    doing(Doing::OnProcessor);
    LAST_ON_CARD.store(false, Ordering::Release);
    bake_on_processor(key, light, number, pace)
}

/// The bake on the processor (`bake`'s, where there's no graphics card to bake on).
fn bake_on_processor(key: Key, light: &Light, number: u32, pace: Pace) -> Lightmaps {
    let p = &*PREP;
    let lamps: Vec<Lamp> = if key.lamps { p.lamps.clone() } else { Vec::new() };
    let sky = SKY.0 * light.sun.1 + SKY.1 * (1.0 - light.sun.1);
    let first = each(p.texels.len(), pace, &|i| {
        let t = p.texels[i];
        direct(p, light, p.lamps_for[t.tile as usize].iter().filter_map(|k| lamps.get(usize::from(*k))), t.p, t.n)
    });
    let mut lit = first.clone();
    for (bounce, &rays) in GATHER.iter().enumerate() {
        let before = lit;
        let gather = |i: usize| {
            let t = p.texels[i];
            let mut sum = [0.0f32; 3];
            for a in 0..rays.0 {
                for b in 0..rays.1 {
                    let k = (a * rays.1 + b) as u32;
                    let d = out_of(t.n, (a, b), rays, (dice(i as u32, k, bounce as u32 * 2), dice(i as u32, k, bounce as u32 * 2 + 1)));
                    let c = seen(p, &before, light, key.lamps, sky, t.p, d);
                    for (s, x) in sum.iter_mut().zip(c) {
                        *s += x;
                    }
                }
            }
            sum.map(|c| c / (rays.0 * rays.1) as f32)
        };
        // The coarse grid first; then the fine grid's, gathered where the coarse grid's light differs, blended where it doesn't; and
        // the rest between those.
        let got = each(p.gathers.len(), pace, &|g| gather(p.gathers[g] as usize));
        let mut bounced = vec![[0.0f32; 3]; p.texels.len()];
        for (g, c) in p.gathers.iter().zip(got) {
            bounced[*g as usize] = c;
        }
        let gathered = fill_in(p, &mut bounced, pace, &gather);
        if let Some(g) = GATHERED.get(bounce) {
            g.store(gathered as u32, Ordering::Relaxed);
        }
        between(p, &mut bounced);
        lit = first.iter().zip(&bounced).map(|(a, b)| std::array::from_fn(|c| a[c] + b[c])).collect();
    }
    smooth(p, &mut lit);
    // The probes, from the light as baked: each of its six ways' light, and the lamps' straight, as a face facing that way has it.
    let probes = each(PROBES.0 * PROBES.1, pace, &|k| {
        let at = [PROBE_FROM[0] + (k % PROBES.0) as f32 * PROBE_STEP, PROBE_HIGH, PROBE_FROM[1] + (k / PROBES.0) as f32 * PROBE_STEP];
        std::array::from_fn(|axis| {
            let n = AXES[axis];
            let mut sum = [0.0f32; 3];
            let (a, b) = (4, PROBE_RAYS / 4);
            for i in 0..a {
                for j in 0..b {
                    let r = ((i * b + j) as u32, axis as u32);
                    let d = out_of(n, (i, j), (a, b), (dice(k as u32, r.0, 40 + r.1), dice(k as u32, r.0, 50 + r.1)));
                    let c = seen(p, &lit, light, key.lamps, sky, at, d);
                    for (s, x) in sum.iter_mut().zip(c) {
                        *s += x / PROBE_RAYS as f32;
                    }
                }
            }
            let lamps_here = direct(p, &Light { sun: (light.sun.0, 0.0), earth: (light.earth.0, 0.0), ..*light }, &lamps, at, n);
            std::array::from_fn(|c| sum[c] + lamps_here[c])
        })
    });
    Lightmaps::of(number, key, lit, probes)
}

/// Each tile's texels a little smoothed, twice: each the middle of its own and its four neighbors' (in its tile), the noise of the
/// gathering taken out as radiosity's own smoothness was.
fn smooth(p: &Prep, lit: &mut [[f32; 3]]) {
    for _ in 0..2 {
        for tile in &p.tiles {
            let (w, h, at) = (usize::from(tile.w), usize::from(tile.h), tile.at as usize);
            let was: Vec<[f32; 3]> = lit[at..at + w * h].to_vec();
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
                    lit[at + y * w + x] = sum.map(|c| c / n);
                }
            }
        }
    }
}

/// How much a bake is: texels, triangles and lamps (for the log, and for trying it).
pub(crate) fn size() -> (usize, usize, usize) {
    let p = &*PREP;
    (p.texels.len(), p.tris.len(), p.lamps.len())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Baking in a test (off unless a test asks).
    pub(crate) fn trying(on: bool) {
        TRYING.set(on);
    }

    /// `baked` as what's baked now, as a bake that's ended leaves it.
    pub(crate) fn install(lm: Lightmaps) {
        *NOW.write().unwrap_or_else(PoisonError::into_inner) = Some(Arc::new(lm));
    }

    /// A bake of the park, timed, for `light`: how long, and what it is.
    pub(crate) fn baked(light: &Light) -> (std::time::Duration, Lightmaps) {
        let began = std::time::Instant::now();
        let number = GEN.fetch_add(1, Ordering::AcqRel) + 1;
        // `PMS_GI_CARD`: on this PC's graphics card, as the daemon bakes there (gi/card.rs), for pictures of what it makes.
        if std::env::var("PMS_GI_CARD").is_ok() {
            let gpu = crate::straight::hardware().expect("a graphics card");
            let (lm, worked) = card::bake_on(&gpu, Key::of(light), light, number, card::MORE, 0.0).expect("baked on the card");
            println!("baked on the card: {} ms of its time, {} ms all told", worked.as_millis(), began.elapsed().as_millis());
            return (began.elapsed(), lm);
        }
        let lm = bake(Key::of(light), light, number, Pace::flat_out());
        (began.elapsed(), lm)
    }

    /// A bake of the park for `light` as the daemon bakes it (`gentle`) or flat out, timed.
    pub(crate) fn baked_at(light: &Light, gentle: bool) -> std::time::Duration {
        let began = std::time::Instant::now();
        let _ = bake(Key::of(light), light, 0, if gentle { Pace::gentle() } else { Pace::flat_out() });
        began.elapsed()
    }

    /// A night's light (Earth half full, the lamps on) and a day's (the Sun well up).
    pub(crate) fn night() -> Light {
        Light { ambient: 0.3, sun: ([0.0, -1.0, 0.0], 0.0), earth: (norm([-0.075, 0.143, 1.0]), 0.25) }
    }

    /// The card's bake (gi/card.rs), on Windows' software device and as the processor's is done (its rays, two bounces, hard
    /// shadows, smoothed twice), is the processor's light: the same on average, and tile by tile within a little (the processor
    /// gathers only some texels and fills in the rest, the card every one). By day and at night, the lamps on.
    #[test]
    fn the_card_bakes_the_light_the_processor_does() {
        let warp = crate::straight::warp().expect("Windows' software device");
        let plan = card::Plan { bounces: GATHER.iter().map(|&(a, b)| (a as u32, b as u32)).collect::<Vec<_>>().leak(), soft: 1, probe: (4, (PROBE_RAYS / 4) as u32), smooth: 2 };
        let p = &*PREP;
        for light in [night(), day()] {
            let key = Key::of(&light);
            let cpu = bake_on_processor(key, &light, 1, Pace::flat_out());
            let (card, _) = card::bake_on(&warp, key, &light, 1, plan, 0.0).expect("baked on the card");
            let mean = |l: &[[f32; 3]]| l.iter().map(|c| f64::from(c[0] + c[1] + c[2])).sum::<f64>() / l.len() as f64;
            let (a, b) = (mean(&cpu.light), mean(&card.light));
            assert!((a - b).abs() < 0.03 * a.max(0.05), "the card's light on average {b:.4}, the processor's {a:.4}");
            // Tile by tile, its texels' mean: those near enough that the processor gathers in them (a far tile, `lone`, it
            // gathers once for the whole tile, a dozen rays, too few to hold the card to).
            let (mut off, mut tiles) = (0, 0);
            for t in p.tiles.iter().filter(|t| !t.lone) {
                let range = t.at as usize..t.at as usize + usize::from(t.w) * usize::from(t.h);
                let (x, y) = (mean(&cpu.light[range.clone()]), mean(&card.light[range]));
                tiles += 1;
                off += usize::from((x - y).abs() > 0.08 + 0.15 * x);
            }
            assert!(off * 100 < tiles, "{off} of {tiles} tiles' light off by more than a little");
            let (pa, pb) = (cpu.probes.iter().flatten().map(|c| f64::from(c[0] + c[1] + c[2])).sum::<f64>(), card.probes.iter().flatten().map(|c| f64::from(c[0] + c[1] + c[2])).sum::<f64>());
            assert!((pa - pb).abs() < 0.05 * pa.max(1.0), "the probes: the card's {pb:.2}, the processor's {pa:.2}");
        }
    }

    pub(crate) fn day() -> Light {
        Light { ambient: 0.55, sun: (norm([0.45, 0.55, 0.3]), 1.0), earth: (norm([-0.075, 0.143, 1.0]), 0.0) }
    }

    #[test]
    #[ignore = "bakes the park twice, for timing it"]
    fn a_bake_takes() {
        for (name, light) in [("night", night()), ("day", day())] {
            let (took, lm) = baked(&light);
            let (texels, tris, lamps) = size();
            let most = lm.light.iter().fold(0.0f32, |a, c| a.max(c[0]).max(c[1]).max(c[2]));
            let mean: f32 = lm.light.iter().map(|c| (c[0] + c[1] + c[2]) / 3.0).sum::<f32>() / lm.light.len() as f32;
            eprintln!("{name}: {:.2} s; {texels} texels, {tris} triangles, {lamps} lamps; light {mean:.3} on average, {most:.2} at most", took.as_secs_f64());
            let began = std::time::Instant::now();
            let atlas = atlas_of(&lm.light);
            eprintln!("  its atlas made in {:.1} ms ({} by {})", began.elapsed().as_secs_f64() * 1000.0, ATLAS_W, atlas.0);
            let began = std::time::Instant::now();
            let _ = &*PREP;
            let _ = print();
            eprintln!("  the park's print in {:.1} ms", began.elapsed().as_secs_f64() * 1000.0);
            if let Some(dir) = std::env::var_os("PMS_GI_DUMP") {
                let bytes: Vec<u8> = lm.light.iter().flat_map(|c| c.iter().flat_map(|x| x.to_le_bytes())).collect();
                std::fs::write(std::path::Path::new(&dir).join(format!("{name}.f32")), bytes).unwrap();
            }
        }
    }

    /// How fast a bake goes, the park's tree made first: the best of three, night and day, flat out, in time and in the processor's
    /// cycles, all this test's threads' (which what other programs do doesn't change, as it does the time), and how many texels
    /// gathered; and one gently, as the daemon bakes. With `PMS_GI_DUMP`, the light's written there too, to compare.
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
        let _ = &*PREP;
        eprintln!("gently, at night: {:.1} s", baked_at(&night(), true).as_secs_f64());
        for (name, light) in [("night", night()), ("day", day())] {
            let mut took = std::time::Duration::MAX;
            let mut spent = u64::MAX;
            let mut lm = None;
            for _ in 0..3 {
                let began = std::time::Instant::now();
                let before = cycles();
                lm = Some(bake(Key::of(&light), &light, 1, Pace::flat_out()));
                spent = spent.min(cycles() - before);
                took = took.min(began.elapsed());
            }
            eprintln!("{name}: {:.0} ms and {:.2} G cycles at best; gathered {} and {} of {} texels", took.as_secs_f64() * 1000.0, spent as f64 / 1e9, GATHERED[0].load(Ordering::Relaxed), GATHERED[1].load(Ordering::Relaxed), PREP.texels.len());
            if let (Some(dir), Some(lm)) = (std::env::var_os("PMS_GI_DUMP"), lm) {
                let bytes: Vec<u8> = lm.light.iter().flat_map(|c| c.iter().flat_map(|x| x.to_le_bytes())).collect();
                std::fs::write(std::path::Path::new(&dir).join(format!("{name}.f32")), bytes).unwrap();
            }
        }
    }

    /// A bake kept and read back is the same light, to 16 bits; a file cut short, of another park's, or not one at all, isn't read.
    #[test]
    fn a_bake_kept_is_read_back_and_nothing_else_is() {
        let dir = std::env::temp_dir().join(format!("pms-gi-kept-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let at = dir.join("skate-light.bin");
        let lm = bake(Key::of(&night()), &night(), 7, Pace::flat_out());
        keep(&at, &lm).unwrap();
        let back = load(&at, 8).expect("read back");
        assert_eq!((back.key, back.number), (lm.key, 8));
        assert!(lm.light.iter().zip(&back.light).all(|(a, b)| (0..3).all(|c| (a[c].min(KEPT_MOST) - b[c]).abs() <= KEPT_MOST / 65535.0)));
        assert!(lm.probes.iter().zip(&back.probes).all(|(a, b)| a == b));
        assert!(back.atlas().1.iter().zip(lm.atlas().1).all(|(a, b)| a.iter().zip(b).all(|(x, y)| x.abs_diff(*y) <= 4)), "the atlas as it was");
        let whole = std::fs::read(&at).unwrap();
        for (name, bytes) in [("cut", whole[..whole.len() - 1].to_vec()), ("long", [whole.as_slice(), &[0]].concat()), ("other park", [&whole[..8], &[0u8; 8][..], &whole[16..]].concat()), ("not one", b"hello".to_vec())] {
            std::fs::write(&at, bytes).unwrap();
            assert!(load(&at, 9).is_none(), "{name}");
        }
        std::fs::remove_file(&at).unwrap();
        assert!(load(&at, 9).is_none(), "none there");
        std::fs::remove_dir(&dir).unwrap();
    }

    #[test]
    fn a_ray_meets_the_park_where_it_is_and_the_lamps_are_found() {
        let p = &*PREP;
        // Straight down from over his spot: the ground, at his feet.
        let hit = meet(p, [0.3, 10.0, 0.3], [0.0, -1.0, 0.0], 100.0, false);
        assert!(hit.is_some_and(|(_, t, _, _)| (t - 10.0).abs() < 0.05), "{hit:?}");
        // Straight up from there: the sky.
        assert!(meet(p, [0.3, 0.2, 0.3], [0.0, 1.0, 0.0], 1000.0, true).is_none());
        let (texels, tris, lamps) = size();
        assert!(texels > 10_000 && tris > 10_000 && lamps >= park::FLOODS.len() + 20, "{texels} texels, {tris} triangles, {lamps} lamps");
        // Every texel's on its face, every map's tiles are there, and each face is two triangles' worth of its own.
        assert_eq!(p.maps.len(), park::PARK.len());
        assert!(p.tiles.iter().all(|t| t.w >= 2 && t.h >= 2 && t.at as usize + usize::from(t.w) * usize::from(t.h) <= p.texels.len()));
    }
}
