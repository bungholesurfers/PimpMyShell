//! What the graphics card's given to bake the stage (bake.wgsl) and trace the arena (jacket.wgsl), each with rays.wgsl's rays:
//! the shaders' sources, and the numbers they read laid out as their buffers have them. The card's own part (its device, its
//! dispatches) is pms-novideo-gpu's: this crate never draws.

use super::jacket::{Arena, FROM, GLOWS, LEDS, STRIPES};
use super::stage::{BAKED, Bake};
use super::*;

const RAYS: &str = include_str!("rays.wgsl");
const BAKE: &str = include_str!("bake.wgsl");
const JACKET: &str = include_str!("jacket.wgsl");

/// A group of the card's threads: the bake's for a receiver, the arena's for as many texels.
pub const A_GROUP: u32 = 64;
/// Floats the bake writes for each receiver: each light's red, green and blue (or straight light, the first five), and the rays
/// met from behind.
pub const OUT_EACH: usize = 16;

fn v3(v: [f32; 3]) -> String {
    format!("vec3<f32>({:?}, {:?}, {:?})", v[0], v[1], v[2])
}

/// The bake's shader, its entry points `direct` and `gather`.
pub fn bake_source() -> String {
    format!("const BAKED: u32 = {BAKED}u;\n{RAYS}\n{BAKE}")
}

/// The arena's shader, its entry point `look`.
pub fn arena_source() -> String {
    let dark = [22u8; 3].map(|c| crate::cube::light(f32::from(c)));
    format!(
        "const FROM = {};\nconst NAVY = {};\nconst STRIPE_DARK = {};\nconst GLOWS: u32 = {GLOWS}u;\nconst LEDS_KIND: u32 = {LEDS}u;\nconst STRIPES: u32 = {STRIPES}u;\n{RAYS}\n{JACKET}",
        v3(FROM),
        v3(super::jacket::NAVY),
        v3(dark)
    )
}

fn bits(n: u32) -> f32 {
    f32::from_bits(n)
}

fn four(v: V, w: f32) -> [f32; 4] {
    [v[0], v[1], v[2], w]
}

/// What the bake's shader reads, as its buffers have it (bake.wgsl): the tree's boxes and triangles, the faces rays meet, the
/// tiles, the receivers and the lights' parts.
pub struct ForBake {
    pub nodes: Vec<[f32; 4]>,
    pub tris: Vec<[f32; 4]>,
    pub hits: Vec<[f32; 4]>,
    pub tiles: Vec<[u32; 4]>,
    pub receivers: Vec<[f32; 4]>,
    pub emitters: Vec<[f32; 4]>,
}

impl ForBake {
    pub fn of(bake: &Bake) -> ForBake {
        let (nodes, tris) = bake.tree.for_card();
        let hits = bake.hits.iter().flat_map(|h| [[h.albedo[0], h.albedo[1], h.albedo[2], bits(h.kind)], [h.from[0], h.from[1], h.to[0], h.to[1]], four(h.n, bits(h.tile))]).collect();
        let tiles = tiles().iter().zip(&bake.firsts).map(|(t, first)| [*first as u32, u32::from(t.w), u32::from(t.h), 0]).collect();
        let receivers = bake.receivers.iter().flat_map(|r| [four(r.at, 0.0), four(r.n, 0.0)]).collect();
        let emitters = bake.emitters.iter().flat_map(|e| [four(e.o, bits(e.source)), four(e.u, bits(e.nu)), four(e.v, bits(e.nv)), four(e.n, e.area)]).collect();
        ForBake { nodes, tris, hits, tiles, receivers, emitters }
    }

    /// How many lights' parts there are.
    pub fn emitters(&self) -> u32 {
        (self.emitters.len() / 4) as u32
    }
}

/// What the arena's shader reads, as its buffers have it (jacket.wgsl): the tree's boxes and triangles, the faces, the spots
/// that are on, and the LEDs.
pub struct ForArena {
    pub nodes: Vec<[f32; 4]>,
    pub tris: Vec<[f32; 4]>,
    pub surfaces: Vec<[f32; 4]>,
    pub spots: Vec<[f32; 4]>,
    pub leds: Vec<[f32; 4]>,
}

impl ForArena {
    pub fn of(arena: &Arena) -> ForArena {
        let (nodes, tris) = arena.tree.for_card();
        let surfaces = arena
            .surfaces
            .iter()
            .flat_map(|s| {
                let l = s.led;
                [[s.rgb[0], s.rgb[1], s.rgb[2], bits(s.kind)], four(s.n, 0.0), [bits(l[0]), bits(l[1]), bits(l[2]), bits(l[3])], [bits(l[4]), bits(l[5]), 0.0, 0.0]]
            })
            .collect();
        let spots = arena.spots.iter().flat_map(|s| [four(s.at, s.edge), four(s.way, s.full), four(s.rgb, s.reach), [s.fall, s.aimed, 0.0, 0.0]]).collect();
        let leds = arena.leds.iter().map(|c| four(*c, 0.0)).collect();
        ForArena { nodes, tris, surfaces, spots, leds }
    }

    /// How many spots are on.
    pub fn spots(&self) -> u32 {
        (self.spots.len() / 4) as u32
    }
}
