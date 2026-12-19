//! The arena as Jetsung Wang's jacket reflects it after the turn: a cube map seen from where he stands at the decks (`FROM`), in
//! the same form as the room the jacket reflects before (lib.rs's: Direct3D's faces, `crate::SIZE` across, every smaller size,
//! BC1), so that interview.rs's `sheen` reads either. Its directions are stage space's.
//!
//! It's the arena at one moment (`AT`, 116 s in, in the sermons, the arena's lights on): the sets as they are once the box is down, the booth
//! and the pulpits up; the crowd as plain stand-ins; the LED walls glowing with a face; the rig's spots where they're aimed when
//! nothing's cued, the beams white, the washes green, the blinders and the walls' spill as they fade, and the arena's navy where
//! nothing else lights it. Each texel the average of `LOOKS` by `LOOKS` looks over it; each look what it meets, lit by each spot
//! that reaches it, or glowing.

use super::tracer::{Tree, dice, halves, on_face};
use super::*;
use crate::Progress;
use crate::cube::{Cube, averaged, colors_file};
use std::sync::atomic::Ordering;

/// Where it's seen from: his chest, at the decks.
pub const FROM: V = [J_DJ[0], J_CHEST, J_DJ[1]];
/// The sets as they are then.
pub const MOTION: Motion = Motion { sides: 1.0, back: 1.0, ceiling: 1.0, blocks: 1.0, booth: 1.0, pulpits: [1.0, 1.0], cracks: 0.0 };
/// When that is, for which pieces are drawn: in the sermons, everything up.
const AT: i32 = 116_000;
/// Looks a texel, each way.
pub const LOOKS: usize = 2;

/// The spots that are on: which of `RIG`, their color, how bright.
const ON: [(usize, [f32; 3], f32); 17] = [
    (0, WHITE_LIGHT, 1.0),
    (1, WHITE_LIGHT, 1.0),
    (2, WHITE_LIGHT, 1.0),
    (3, WHITE_LIGHT, 1.0),
    (4, WHITE_LIGHT, 1.0),
    (5, WHITE_LIGHT, 1.0),
    (6, WHITE_LIGHT, 1.0),
    (7, WHITE_LIGHT, 1.0),
    (8, GEMM, 0.5),
    (9, GEMM, 0.5),
    (10, GEMM, 0.5),
    (11, GEMM, 0.5),
    (17, FACE, 0.6),
    (18, FACE, 0.4),
    (19, FACE, 0.4),
    (20, TUNGSTEN, 0.35),
    (21, TUNGSTEN, 0.35),
];
const WHITE_LIGHT: [f32; 3] = [1.0, 1.0, 1.0];
const GEMM: [f32; 3] = [0.6, 1.0, 0.15];
const TUNGSTEN: [f32; 3] = [1.0, 0.72, 0.4];
/// The LED walls' face, on average, as their spill's colored.
const FACE: [f32; 3] = [0.75, 0.6, 0.55];
/// The arena's ambient: what's lit by nothing else.
pub(crate) const NAVY: [f32; 3] = [0.03, 0.035, 0.06];
/// How bright what glows is, the LEDs, the lamps' lenses and the bulbs.
const LED_LEVEL: f32 = 0.75;
const LENS_LEVEL: f32 = 3.0;
const BULB_LEVEL: f32 = 0.9;

/// The crowd's stand-ins: a body and a head, in a few colors of mouse.
const MICE: [[u8; 3]; 5] = [[128, 124, 124], [150, 146, 144], [112, 100, 96], [168, 160, 150], [96, 92, 96]];

/// What a look can meet: matte (lit by the spots and the navy), glowing, LEDs (where in `leds` this face's start, how many
/// across the screen, and the face's first LED across and down and how many each way), or hazard stripes.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Surface {
    pub kind: u32,
    pub rgb: [f32; 3],
    pub n: V,
    pub led: [u32; 6],
}

pub(crate) const MATTE: u32 = 0;
pub(crate) const GLOWS: u32 = 1;
pub(crate) const LEDS: u32 = 2;
pub(crate) const STRIPES: u32 = 3;

/// A spot as the look's lit by it: where, which way, its cone's edge and full middle (the cosines), its reach, its color times
/// its level, and its fall and how far its aim is (`light`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Lit {
    pub at: V,
    pub way: V,
    pub edge: f32,
    pub full: f32,
    pub reach: f32,
    pub rgb: [f32; 3],
    pub fall: f32,
    pub aimed: f32,
}

/// The arena as the jacket sees it.
pub struct Arena {
    pub(crate) tree: Tree,
    pub(crate) surfaces: Vec<Surface>,
    pub(crate) spots: Vec<Lit>,
    pub(crate) leds: Vec<[f32; 3]>,
}

/// Where each screen's LEDs start in `Arena::leds`, and how many it has across.
fn screen_at(s: Screen) -> (u32, u32) {
    match s {
        Screen::Wall => (0, 40),
        Screen::Column(0) => (40 * 32, 16),
        Screen::Column(_) => (40 * 32 + 16 * 64, 16),
        Screen::Strip => (40 * 32 + 2 * 16 * 64, 36),
    }
}

fn linear(rgb: [u8; 3]) -> [f32; 3] {
    rgb.map(|c| crate::cube::light(f32::from(c)))
}

/// A face (as a person or mouse would wear one): `size` LEDs square, LED (`x`, `y`) from its top left, its light.
fn face_led(x: f32, y: f32, size: f32) -> [f32; 3] {
    let (u, v) = ((x + 0.5) / size - 0.5, (y + 0.5) / size - 0.48);
    let (ex, ey) = (u / 0.3, v / 0.4);
    let r = ex * ex + ey * ey;
    let skin = linear([214, 168, 140]);
    let dark = [0.012, 0.012, 0.02];
    if r > 1.0 {
        return dark;
    }
    if ey < -0.45 {
        return [0.02, 0.018, 0.016];
    }
    if (-0.15..0.05).contains(&ey) && (0.18..0.62).contains(&ex.abs()) {
        return [0.01, 0.01, 0.01];
    }
    let shade = 1.0 - 0.45 * r;
    skin.map(|c| c * shade)
}

/// Every LED of every screen, lit with the face: the main wall one big face, each column's panel one, each strip's square one.
fn leds() -> Vec<[f32; 3]> {
    let mut out = Vec::with_capacity(3760);
    for y in 0..32 {
        for x in 0..40 {
            out.push(face_led(x as f32 - 4.0, y as f32, 32.0));
        }
    }
    for _ in 0..2 {
        for y in 0..64 {
            for x in 0..16 {
                out.push(face_led(x as f32, (y % 16) as f32, 16.0));
            }
        }
    }
    for y in 0..12 {
        for x in 0..36 {
            out.push(face_led((x % 12) as f32, y as f32, 12.0));
        }
    }
    out.iter().map(|c| c.map(|v| v * LED_LEVEL / 0.6)).collect()
}

/// The crowd's stand-ins, each a body and a head (with ears), facing the stage.
fn crowd_faces() -> Vec<SetFace> {
    let mut out = Vec::new();
    for (row, k, at) in crowd() {
        let rgb = MICE[(dice(row as u32, k as u32, 7) * MICE.len() as f32) as usize % MICE.len()];
        let jitter = (dice(row as u32, k as u32, 8) - 0.5) * 0.24;
        let at = add(at, [jitter, 0.0, 0.0]);
        out.extend(block(add(at, [-0.2, 0.0, -0.15]), add(at, [0.2, 0.55, 0.15]), Paint::Lit(rgb)));
        out.extend(block(add(at, [-0.15, 0.55, -0.15]), add(at, [0.15, 0.82, 0.15]), Paint::Lit(rgb)));
        for side in [-1.0, 1.0] {
            let c = add(at, [side * 0.16, 0.9, 0.02]);
            let ear = face([add(c, [-0.07, -0.07, 0.0]), add(c, [0.07, -0.07, 0.0]), add(c, [0.07, 0.07, 0.0]), add(c, [-0.07, 0.07, 0.0])], Paint::Lit(rgb));
            out.extend([ear, back_of(ear)]);
        }
    }
    out
}

impl Arena {
    pub fn new() -> Arena {
        let mut surfaces = Vec::new();
        let mut tris = Vec::new();
        let lens_of: Vec<Option<[f32; 3]>> = (0..RIG.len()).map(|i| ON.iter().find(|(k, ..)| *k == i).map(|(_, rgb, level)| rgb.map(|c| c * level))).collect();
        let mut faces: Vec<SetFace> = sets().iter().filter(|p| p.era.at(AT)).flat_map(|p| p.placed(&MOTION)).collect();
        faces.extend(crowd_faces());
        for f in &faces {
            let (kind, rgb, led) = match f.paint {
                Paint::Baked { rgb, .. } | Paint::Lit(rgb) | Paint::Name { rgb, .. } => (MATTE, linear(rgb), [0; 6]),
                Paint::Lena { .. } => (MATTE, [0.21; 3], [0; 6]),
                Paint::Glow { rgb, of } => {
                    let glow = match of {
                        Glow::Key | Glow::Foot(_) => [0.0; 3],
                        Glow::Lens(i) => lens_of[usize::from(i)].map_or(linear(rgb), |c| c.map(|v| v * LENS_LEVEL)),
                        Glow::Bulb(..) => linear(rgb).map(|c| c * BULB_LEVEL),
                        Glow::Ember(_) => linear(rgb).map(|c| c * 0.5),
                        _ => linear(rgb),
                    };
                    (GLOWS, glow, [0; 6])
                }
                Paint::Eye => (GLOWS, linear(LIME), [0; 6]),
                Paint::Crack { .. } | Paint::Matrix { .. } => continue,
                Paint::Hazard => (STRIPES, linear(HAZARD), [0; 6]),
                Paint::Led { screen, x, y, w, h } => {
                    let (first, across) = screen_at(screen);
                    (LEDS, [0.0; 3], [first, across, u32::from(x), u32::from(y), u32::from(w), u32::from(h)])
                }
            };
            tris.extend(halves(f, surfaces.len() as u32));
            surfaces.push(Surface { kind, rgb, n: f.n, led });
        }
        let spots = ON
            .iter()
            .map(|(i, rgb, level)| {
                let f = &RIG[*i];
                let aimed = dot(sub(f.aim, f.at), sub(f.aim, f.at)).sqrt();
                Lit { at: f.at, way: norm(sub(f.aim, f.at)), edge: f.edge.to_radians().cos(), full: f.full.to_radians().cos(), reach: f.reach, rgb: rgb.map(|c| c * level), fall: f.fall, aimed }
            })
            .collect();
        Arena { tree: Tree::of(tris), surfaces, spots, leds: leds() }
    }

    /// How many faces it's made of.
    pub fn faces(&self) -> usize {
        self.surfaces.len()
    }

    /// The light seen along `d` (of length 1) from `FROM`.
    pub fn look(&self, d: V) -> [f32; 3] {
        let Some(m) = self.tree.meet(FROM, d, 200.0) else { return NAVY.map(|c| c * 0.5) };
        let what = self.tree.tris[m.tri as usize].what;
        let s = &self.surfaces[(what / 2) as usize];
        match s.kind {
            GLOWS => s.rgb,
            LEDS => {
                let [u, v] = on_face(&m, what);
                let [first, across, x, y, w, h] = s.led;
                let col = x + ((u * w as f32) as u32).min(w - 1);
                let row = y + (h - 1 - ((v * h as f32) as u32).min(h - 1));
                self.leds[(first + row * across + col) as usize]
            }
            kind => {
                let p = add(FROM, mul(d, m.t));
                let albedo = if kind == STRIPES && ((p[0] + p[1] + p[2]) / 0.12).floor().rem_euclid(2.0) >= 1.0 { linear([22, 22, 22]) } else { s.rgb };
                let n = if dot(s.n, d) > 0.0 { mul(s.n, -1.0) } else { s.n };
                let lit = self.lit(add(p, mul(n, 1e-3)), n);
                std::array::from_fn(|c| albedo[c] * (NAVY[c] + lit[c]))
            }
        }
    }

    /// The spots' light on a face at `p` facing `n`, each where nothing's in its way.
    fn lit(&self, p: V, n: V) -> [f32; 3] {
        let mut sum = [0.0f32; 3];
        for s in &self.spots {
            let to = sub(s.at, p);
            let dist = dot(to, to).sqrt();
            if dist > s.reach {
                continue;
            }
            let way = mul(to, 1.0 / dist);
            let facing = dot(n, way);
            if facing <= 0.0 {
                continue;
            }
            let off = -dot(way, s.way);
            if off <= s.edge {
                continue;
            }
            let k = ((off - s.edge) / (s.full - s.edge).max(1e-6)).clamp(0.0, 1.0);
            let k = k * k * (3.0 - 2.0 * k);
            if self.tree.blocked(p, way, dist - 0.05) {
                continue;
            }
            let level = (1.0 + s.fall * s.aimed * s.aimed) / (1.0 + s.fall * dist * dist) * k * facing;
            for (sum, c) in sum.iter_mut().zip(s.rgb) {
                *sum += c * level;
            }
        }
        sum
    }
}

impl Default for Arena {
    fn default() -> Self {
        Arena::new()
    }
}

/// The arena's cube map traced on the processor, on `threads` threads, `progress` counting texels and rays as it goes (each
/// look one ray and one a spot that's on): the file, as long as the room's (`crate::file_length`). `row` is told each row of a
/// face as it's done, as the room's tracing tells it. None if it's told to stop.
pub fn trace(threads: usize, progress: &Progress, row: &(dyn Fn(usize, usize, &[f32]) + Sync)) -> Option<Vec<u8>> {
    let arena = Arena::new();
    let mut cube = Cube::new(crate::SIZE, 3);
    let rays = 1 + arena.spots.len() as u64;
    let counted = |face: usize, y: usize, done: &[f32]| {
        progress.texels.fetch_add(crate::SIZE as u64, Ordering::Relaxed);
        progress.rays.fetch_add(crate::SIZE as u64 * rays, Ordering::Relaxed);
        row(face, y, done);
    };
    for b in 0..LOOKS {
        for a in 0..LOOKS {
            if progress.stop.load(Ordering::Relaxed) {
                return None;
            }
            let at = ((a as f64 + 0.5) / LOOKS as f64, (b as f64 + 0.5) / LOOKS as f64);
            cube.look_on(at, threads, &|_| {}, &counted, &|d: [f64; 3], out: &mut [f32]| {
                let d = norm(d.map(|c| c as f32));
                out.copy_from_slice(&arena.look(d));
                1.0
            });
        }
    }
    Some(finished(cube))
}

/// The cube map's file from its sums.
pub fn finished(cube: Cube) -> Vec<u8> {
    colors_file(&averaged(&cube.sizes()), crate::SIZE)
}

/// How many texels the trace goes through: what `Progress::texels` counts to.
pub fn work() -> u64 {
    (6 * crate::SIZE * crate::SIZE * LOOKS * LOOKS) as u64
}

/// Whether `file` is a cube map in the room's form, as `trace` makes the arena's and the room's tracing the room's: as long as
/// they are, its header the same.
pub fn is_whole(file: &[u8]) -> bool {
    static HEADER: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    let header = HEADER.get_or_init(|| crate::checkers()[..148].to_vec());
    file.len() == crate::file_length() && file.starts_with(header)
}
