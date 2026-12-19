//! The box's light, baked on the viewer's PC by NOVIDEO's tracer (pms-novideo, pms-novideo-gpu), the jacket's room and photograph
//! traced first. Radiosity's linear: the light the box settles into is the sum of what each light alone gives it, and each color
//! its own, so it's baked in layers, each light white and alone, and drawn as their sum, each times a weight and a tint chosen
//! every frame (`Stage::blend`):
//!
//! - **KD**, the ceiling's light, straight from it: soft shadows from the blocks.
//! - **KB**, the same light, everything it bounces (three bounces), and nothing straight from it.
//! - **FL** and **FR**, the footlights' left and right halves, aimed up and in: straight and bounced.
//! - **CB**, the cracks in the back wall, as openings letting light in; **CS**, those in the side walls and the ceiling, and the
//!   seams: straight and bounced.
//!
//! Each texel of the box's lightmapped faces (`super::tiles`) gathers the light that reaches it: from points spread over each light
//! (`Numbers::key` by as many over the ceiling's), each where nothing's in the way; then, three times over, from rays spread over
//! what it faces (`Numbers::rays` by as many), each what the face it meets gives back of what it had the time before, smoothed
//! over its tile. The teapot isn't in it (it moves), nor Lena (her frames bake as a flat mid-gray picture). Texels inside
//! something (the floor under the blocks) take their neighbours' light.
//!
//! What moves (people, mice) is lit by probes (`PROBES`, at two heights over a grid of the floor): each the light from each of six
//! ways, as solid's ambient cube has it (`Stage::probe`), from the same layers.
//!
//! The light's kept as light falling on a face: 1.0 lights a face as its color is. The key's scaled so that the floor under the
//! light is lit 1.0 (KD and KB together); the footlights' halves each a third of the key over the box as a whole, the cracks'
//! lots each a quarter.

use super::tracer::{Tree, dice, halves, on_face, out_of};
use super::*;
use crate::Progress;
use std::sync::atomic::{AtomicUsize, Ordering};

/// The layers, by number.
pub const KD: u8 = 0;
pub const KB: u8 = 1;
pub const FL: u8 = 2;
pub const FR: u8 = 3;
pub const CB: u8 = 4;
pub const CS: u8 = 5;
pub const LAYERS: usize = 6;
pub const LAYER_NAMES: [&str; LAYERS] = ["KD", "KB", "FL", "FR", "CB", "CS"];

/// The lights baked: the key (whose straight light is KD and the rest KB), the footlights' halves, the cracks' two lots.
pub const SOURCES: usize = 5;

/// How bright the footlights' halves and the cracks' lots are baked, over the box as a whole, against the key.
const FOOT_LEVEL: f32 = 0.33;
const CRACK_LEVEL: f32 = 0.25;

/// The probes: across (x), deep (z) and up (y). Number `k` is at (`PROBE_X[k % 6]`, `PROBE_Y[k / 48]`, `PROBE_Z[k / 6 % 8]`).
pub const PROBE_X: [f32; 6] = [-2.30, -1.38, -0.46, 0.46, 1.38, 2.30];
pub const PROBE_Z: [f32; 8] = [0.25, 0.95, 1.65, 2.35, 3.05, 3.75, 4.45, 5.15];
pub const PROBE_Y: [f32; 2] = [0.9, 1.9];
pub const PROBES: usize = 96;
/// The six ways a probe's light comes from, as solid's ambient cube has them.
pub const AXES: [V; 6] = [[1.0, 0.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0], [0.0, 0.0, -1.0]];

/// Where probe `k` is.
pub fn probe_at(k: usize) -> V {
    [PROBE_X[k % 6], PROBE_Y[k / 48], PROBE_Z[k / 6 % 8]]
}

/// How hard a bake works: how many points a side of the ceiling's light it looks at, along each footlight's lens, along each
/// crack's segment and each seam; how many rays a side a texel gathers by, how many times, and a probe each way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Numbers {
    pub key: u32,
    pub lens: u32,
    pub crack: u32,
    pub seam: u32,
    pub rays: u32,
    pub bounces: u32,
    pub probe_rays: u32,
}

impl Numbers {
    /// The full bake: 256 points of the light, 1024 rays, three bounces.
    pub const FULL: Numbers = Numbers { key: 16, lens: 8, crack: 6, seam: 16, rays: 32, bounces: 3, probe_rays: 24 };
    /// A bake for trying things, a few hundred times quicker.
    pub const SMALL: Numbers = Numbers { key: 4, lens: 2, crack: 2, seam: 3, rays: 6, bounces: 2, probe_rays: 4 };

    /// The rays a bake of these numbers casts, about: what its statistics count toward.
    pub fn rays(&self) -> u64 {
        let bake = Bake::new(*self);
        let lights = bake.points();
        let receivers = bake.receivers.len() as u64;
        receivers * lights + bake.texels as u64 * u64::from(self.rays * self.rays * self.bounces) + (PROBES * 6) as u64 * u64::from(self.probe_rays * self.probe_rays)
    }
}

/// A light's part, as the bake samples it: a quad (its first corner, its two edges) facing `n`, `area` big, which light it's
/// part of, and how many points along each edge.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Emitter {
    pub o: V,
    pub u: V,
    pub v: V,
    pub n: V,
    pub area: f32,
    pub source: u32,
    pub nu: u32,
    pub nv: u32,
}

/// What a ray can meet in the bake: dark (the trough, the walls' edges), lit by the bake (a lightmapped face: what it gives back
/// and where its light is), or the ceiling's light (whose light's counted straight, not met).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Hit {
    pub kind: u32,
    pub albedo: [f32; 3],
    pub n: V,
    pub tile: u32,
    pub from: [f32; 2],
    pub to: [f32; 2],
}

pub(crate) const DARK: u32 = 0;
pub(crate) const BAKED: u32 = 1;
pub(crate) const LAMP: u32 = 2;

/// A point that gathers light: a texel's middle (a hair off its face), or a probe, for one of its ways.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Receiver {
    pub at: V,
    pub n: V,
}

/// The bake's scene: its numbers, the faces rays meet and their tree, the lights, the points that gather (every texel, then each
/// probe's six ways), and where each tile's texels start.
pub struct Bake {
    pub numbers: Numbers,
    pub(crate) tree: Tree,
    pub(crate) hits: Vec<Hit>,
    pub(crate) emitters: Vec<Emitter>,
    pub(crate) receivers: Vec<Receiver>,
    pub(crate) texels: usize,
    pub(crate) firsts: Vec<usize>,
}

/// The pieces of the box that are in the bake: what stands still while it's lit.
const BAKED_PIECES: [Id; 11] = [Id::RedWall, Id::GreenWall, Id::LidRed, Id::LidGreen, Id::BackWall, Id::Ceiling, Id::LightPanel, Id::Floor, Id::TallBlock, Id::ShortBlock, Id::Footlights];

/// How far off its face a texel gathers from.
const OFF: f32 = 0.002;

/// Where each tile's texels start, and how many there are in all.
pub fn firsts() -> (Vec<usize>, usize) {
    let mut at = 0;
    let firsts = tiles()
        .iter()
        .map(|t| {
            let first = at;
            at += usize::from(t.w) * usize::from(t.h);
            first
        })
        .collect();
    (firsts, at)
}

fn linear(rgb: [u8; 3]) -> [f32; 3] {
    rgb.map(|c| crate::cube::light(f32::from(c)))
}

/// The lights, sampled `numbers`' way.
fn emitters(numbers: Numbers) -> Vec<Emitter> {
    let mut out = Vec::new();
    for p in sets() {
        for f in &p.faces {
            let (source, nu, nv) = match f.paint {
                Paint::Glow { of: Glow::Key, .. } => (0, numbers.key, numbers.key),
                Paint::Glow { of: Glow::Foot(k), .. } => (1 + u32::from(k), numbers.lens, (numbers.lens / 4).max(1)),
                Paint::Crack { layer, .. } if matches!(p.moves, Moves::Seam(_)) => (u32::from(layer) - 1, numbers.seam, 1),
                Paint::Crack { layer, .. } => (u32::from(layer) - 1, numbers.crack, 1),
                _ => continue,
            };
            let (u, v) = (sub(f.pts[1], f.pts[0]), sub(f.pts[3], f.pts[0]));
            let area = dot(cross(u, v), cross(u, v)).sqrt();
            out.push(Emitter { o: f.pts[0], u, v, n: f.n, area, source, nu, nv });
        }
    }
    out
}

impl Bake {
    pub fn new(numbers: Numbers) -> Bake {
        let mut hits = Vec::new();
        let mut tris = Vec::new();
        for p in sets().iter().filter(|p| BAKED_PIECES.contains(&p.id)) {
            for f in &p.faces {
                let hit = match f.paint {
                    Paint::Baked { rgb, map } => Hit { kind: BAKED, albedo: linear(rgb), n: f.n, tile: u32::from(map.tile), from: map.from, to: map.to },
                    Paint::Glow { of: Glow::Key, .. } => Hit { kind: LAMP, albedo: [0.0; 3], n: f.n, tile: 0, from: [0.0; 2], to: [0.0; 2] },
                    Paint::Glow { .. } => continue,
                    _ => Hit { kind: DARK, albedo: [0.0; 3], n: f.n, tile: 0, from: [0.0; 2], to: [0.0; 2] },
                };
                tris.extend(halves(f, hits.len() as u32));
                hits.push(hit);
            }
        }
        let (firsts, texels) = firsts();
        let mut receivers = Vec::with_capacity(texels + PROBES * 6);
        for t in tiles() {
            for y in 0..t.h {
                for x in 0..t.w {
                    receivers.push(Receiver { at: add(t.texel(x, y), mul(t.n, OFF)), n: t.n });
                }
            }
        }
        for k in 0..PROBES {
            for n in AXES {
                receivers.push(Receiver { at: probe_at(k), n });
            }
        }
        Bake { numbers, tree: Tree::of(tris), hits, emitters: emitters(numbers), receivers, texels, firsts }
    }

    /// How many points gather: every texel, then each probe's six ways.
    pub fn receivers(&self) -> usize {
        self.receivers.len()
    }

    pub fn texels(&self) -> usize {
        self.texels
    }

    /// How many points of the lights each receiver looks at: its rays straight to them.
    pub fn points(&self) -> u64 {
        self.emitters.iter().map(|e| u64::from(e.nu * e.nv)).sum()
    }

    /// The texel a face's (u, v) falls in.
    pub(crate) fn texel_of(&self, hit: &Hit, uv: [f32; 2]) -> usize {
        let t = &tiles()[hit.tile as usize];
        let (w, h) = (u32::from(t.w), u32::from(t.h));
        let tu = hit.from[0] + (hit.to[0] - hit.from[0]) * uv[0];
        let tv = hit.from[1] + (hit.to[1] - hit.from[1]) * uv[1];
        let x = ((tu * w as f32) as i64).clamp(0, i64::from(w) - 1) as usize;
        let y = ((tv * h as f32) as i64).clamp(0, i64::from(h) - 1) as usize;
        self.firsts[hit.tile as usize] + y * w as usize + x
    }

    /// The light reaching receiver `r` straight from each light, each white and of a unit's brightness.
    pub fn direct(&self, r: usize) -> [f32; SOURCES] {
        let Receiver { at, n } = self.receivers[r];
        let mut sum = [0.0f32; SOURCES];
        for (k, e) in self.emitters.iter().enumerate() {
            let each = e.area / (e.nu * e.nv) as f32 / std::f32::consts::PI;
            let mut got = 0.0;
            for j in 0..e.nv {
                for i in 0..e.nu {
                    let s = (k as u32) << 12 | (j * e.nu + i);
                    let (r1, r2) = (dice(r as u32, s, 1), dice(r as u32, s, 2));
                    let q = add(e.o, add(mul(e.u, (i as f32 + r1) / e.nu as f32), mul(e.v, (j as f32 + r2) / e.nv as f32)));
                    let d = sub(q, at);
                    let dd = dot(d, d);
                    let dist = dd.sqrt();
                    let way = mul(d, 1.0 / dist);
                    let (cr, ce) = (dot(n, way), -dot(e.n, way));
                    if cr <= 0.0 || ce <= 0.0 || self.tree.blocked(at, way, dist - 2e-3) {
                        continue;
                    }
                    got += cr * ce / dd;
                }
            }
            sum[e.source as usize] += got * each;
        }
        sum
    }

    /// The light reaching receiver `r` off what it faces, `side` by `side` rays of it, on bounce `pass`: what each face met gives
    /// back of the light it had (`light`, a texel's each light's); and how many of its rays met a face from behind (from inside
    /// something).
    pub fn gather(&self, r: usize, pass: u32, side: u32, light: &[[[f32; 3]; SOURCES]]) -> ([[f32; 3]; SOURCES], u32) {
        let Receiver { at, n } = self.receivers[r];
        let mut sum = [[0.0f32; 3]; SOURCES];
        let mut behind = 0;
        for j in 0..side {
            for i in 0..side {
                let ray = j * side + i;
                let way = out_of(n, i, j, side, dice(r as u32, ray, 16 + 2 * pass), dice(r as u32, ray, 17 + 2 * pass));
                let Some(m) = self.tree.meet(at, way, 100.0) else { continue };
                let what = self.tree.tris[m.tri as usize].what;
                let hit = &self.hits[(what / 2) as usize];
                if dot(hit.n, way) > 0.0 {
                    behind += 1;
                    continue;
                }
                if hit.kind != BAKED {
                    continue;
                }
                let lit = &light[self.texel_of(hit, on_face(&m, what))];
                for (s, l) in sum.iter_mut().zip(lit) {
                    for c in 0..3 {
                        s[c] += hit.albedo[c] * l[c];
                    }
                }
            }
        }
        let k = 1.0 / (side * side) as f32;
        (sum.map(|s| s.map(|c| c * k)), behind)
    }

    /// Whether a receiver whose rays met `behind` of `side` by `side` faces from behind is inside something.
    pub fn inside(behind: u32, side: u32) -> bool {
        behind as f32 > 0.25 * (side * side) as f32
    }

    /// Light gathered off what each texel faces, smoothed over its tile (not from texels inside something), and those inside
    /// something given their neighbours'.
    pub fn smoothed(&self, gathered: &mut [[[f32; 3]; SOURCES]], buried: &[bool]) {
        for _ in 0..2 {
            for (t, first) in tiles().iter().zip(&self.firsts) {
                let (w, h) = (usize::from(t.w), usize::from(t.h));
                let was: Vec<[[f32; 3]; SOURCES]> = gathered[*first..first + w * h].to_vec();
                for y in 0..h {
                    for x in 0..w {
                        if buried[first + y * w + x] {
                            continue;
                        }
                        let mut sum = was[y * w + x].map(|s| s.map(|c| c * 2.0));
                        let mut n = 2.0;
                        for (dx, dy) in [(-1i64, 0i64), (1, 0), (0, -1), (0, 1)] {
                            let (nx, ny) = (x as i64 + dx, y as i64 + dy);
                            if (0..w as i64).contains(&nx) && (0..h as i64).contains(&ny) && !buried[first + ny as usize * w + nx as usize] {
                                add_to(&mut sum, &was[ny as usize * w + nx as usize]);
                                n += 1.0;
                            }
                        }
                        gathered[first + y * w + x] = sum.map(|s| s.map(|c| c / n));
                    }
                }
            }
        }
        self.filled(gathered, buried);
    }

    /// Each texel inside something given what its tile's nearest texels that aren't have, ring by ring.
    pub fn filled<T: Copy + Fill>(&self, values: &mut [T], buried: &[bool]) {
        for (t, first) in tiles().iter().zip(&self.firsts) {
            let (w, h) = (usize::from(t.w), usize::from(t.h));
            let mut has: Vec<bool> = (0..w * h).map(|i| !buried[first + i]).collect();
            for _ in 0..w.max(h) {
                if has.iter().all(|h| *h) {
                    break;
                }
                let before = has.clone();
                for y in 0..h {
                    for x in 0..w {
                        if before[y * w + x] {
                            continue;
                        }
                        let mut got = Vec::new();
                        for (dx, dy) in [(-1i64, 0i64), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)] {
                            let (nx, ny) = (x as i64 + dx, y as i64 + dy);
                            if (0..w as i64).contains(&nx) && (0..h as i64).contains(&ny) && before[ny as usize * w + nx as usize] {
                                got.push(values[first + ny as usize * w + nx as usize]);
                            }
                        }
                        if !got.is_empty() {
                            values[first + y * w + x] = T::mean(&got);
                            has[y * w + x] = true;
                        }
                    }
                }
            }
        }
    }

    /// The stage's light from what was gathered: each receiver's straight light (`direct`), each texel's gathered light after the
    /// last bounce, smoothed (`gathered`), each probe's way's gathered light (`probed`, in receivers' order after the texels), and
    /// how many of each receiver's last rays met a face from behind; scaled as the layers are.
    #[allow(clippy::needless_range_loop)]
    pub fn finish(&self, direct: &[[f32; SOURCES]], gathered: &[[[f32; 3]; SOURCES]], probed: &[[[f32; 3]; SOURCES]], buried: &[bool], probe_behind: &[u32]) -> Stage {
        let mut direct: Vec<[f32; SOURCES]> = direct.to_vec();
        self.filled(&mut direct[..self.texels], buried);
        let layered = |d: &[f32; SOURCES], g: &[[f32; 3]; SOURCES]| -> [[f32; 3]; LAYERS] {
            let mut out = [[0.0; 3]; LAYERS];
            out[0] = [d[0]; 3];
            out[1] = g[0];
            for s in 1..SOURCES {
                out[s + 1] = g[s].map(|c| c + d[s]);
            }
            out
        };
        let texels: Vec<[[f32; 3]; LAYERS]> = (0..self.texels).map(|t| layered(&direct[t], &gathered[t])).collect();
        let mut probes: Vec<[[[f32; 3]; 6]; LAYERS]> = vec![[[[0.0; 3]; 6]; LAYERS]; PROBES];
        let mut inside = [false; PROBES];
        for k in 0..PROBES {
            for a in 0..6 {
                let r = k * 6 + a;
                let l = layered(&direct[self.texels + r], &probed[r]);
                for (layer, c) in l.into_iter().enumerate() {
                    probes[k][layer][a] = c;
                }
                inside[k] |= Bake::inside(probe_behind[r], self.numbers.probe_rays);
            }
        }
        // A probe inside a block takes the probes' round it that aren't, at its height.
        let was = probes.clone();
        for k in (0..PROBES).filter(|k| inside[*k]) {
            let (x, z, y) = (k % 6, k / 6 % 8, k / 48);
            let near: Vec<usize> = (1..8)
                .find_map(|ring: i64| {
                    let found: Vec<usize> = (-ring..=ring)
                        .flat_map(|dz| (-ring..=ring).map(move |dx| (dx, dz)))
                        .filter_map(|(dx, dz)| {
                            let (nx, nz) = (x as i64 + dx, z as i64 + dz);
                            ((0..6).contains(&nx) && (0..8).contains(&nz)).then(|| y * 48 + nz as usize * 6 + nx as usize)
                        })
                        .filter(|n| !inside[*n])
                        .collect();
                    (!found.is_empty()).then_some(found)
                })
                .unwrap_or_default();
            if !near.is_empty() {
                let mut sum = [[[0.0; 3]; 6]; LAYERS];
                for n in &near {
                    for l in 0..LAYERS {
                        for a in 0..6 {
                            for c in 0..3 {
                                sum[l][a][c] += was[*n][l][a][c] / near.len() as f32;
                            }
                        }
                    }
                }
                probes[k] = sum;
            }
        }
        let mut stage = Stage { layers: std::array::from_fn(|l| texels.iter().map(|t| t[l]).collect()), probes };
        stage.scale(buried, &self.firsts);
        stage
    }
}

/// What can be averaged, for filling texels inside something.
pub trait Fill: Sized {
    fn mean(of: &[Self]) -> Self;
}

impl Fill for [f32; SOURCES] {
    fn mean(of: &[Self]) -> Self {
        std::array::from_fn(|s| of.iter().map(|v| v[s]).sum::<f32>() / of.len() as f32)
    }
}

impl Fill for [[f32; 3]; SOURCES] {
    fn mean(of: &[Self]) -> Self {
        std::array::from_fn(|s| std::array::from_fn(|c| of.iter().map(|v| v[s][c]).sum::<f32>() / of.len() as f32))
    }
}

fn add_to(sum: &mut [[f32; 3]; SOURCES], v: &[[f32; 3]; SOURCES]) {
    for (s, l) in sum.iter_mut().zip(v) {
        for c in 0..3 {
            s[c] += l[c];
        }
    }
}

/// The stage's light, baked: each layer's at each texel (the tiles' texels in order, each tile's row after row from its (u, v)
/// (0, 0)), and each probe's (by layer, from each of `AXES`).
#[derive(Clone, Debug, PartialEq)]
pub struct Stage {
    pub layers: [Vec<[f32; 3]>; LAYERS],
    pub probes: Vec<[[[f32; 3]; 6]; LAYERS]>,
}

/// The stage's file: what it starts with, its form's number.
const MAGIC: &[u8; 8] = b"PMSSTAGE";
const FORM: u32 = 1;

/// A fingerprint (FNV-1a) of bytes.
fn fnv(bytes: impl IntoIterator<Item = u8>, from: u32) -> u32 {
    bytes.into_iter().fold(from, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193))
}

/// A fingerprint of what a bake's made of: the tiles, the probes, the lights and the numbers. A file baked of anything else isn't
/// this one's.
pub fn print() -> u32 {
    static PRINT: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *PRINT.get_or_init(|| {
        let mut h = 0x811c_9dc5;
        let floats = |h: u32, v: &[f32]| fnv(v.iter().flat_map(|f| f.to_bits().to_le_bytes()), h);
        for t in tiles() {
            h = floats(h, &t.pts.concat());
            h = fnv([t.w, t.h].iter().flat_map(|n| n.to_le_bytes()), h);
        }
        for k in 0..PROBES {
            h = floats(h, &probe_at(k));
        }
        let n = Numbers::FULL;
        for e in emitters(n) {
            h = floats(h, &[e.o, e.u, e.v, e.n].concat());
            h = fnv([e.source, e.nu, e.nv].iter().flat_map(|n| n.to_le_bytes()), h);
        }
        fnv([n.key, n.lens, n.crack, n.seam, n.rays, n.bounces, n.probe_rays, FOOT_LEVEL.to_bits(), CRACK_LEVEL.to_bits()].iter().flat_map(|n| n.to_le_bytes()), h)
    })
}

impl Stage {
    /// Scaled so that the key lights the floor under it 1.0, and the others as bright against it as they're meant to be
    /// (`FOOT_LEVEL`, `CRACK_LEVEL`), over the texels that aren't inside something.
    fn scale(&mut self, buried: &[bool], firsts: &[usize]) {
        let floor = tiles().iter().position(|t| t.id == Id::Floor).expect("the floor has its tile");
        let t = &tiles()[floor];
        let (w, h) = (usize::from(t.w), usize::from(t.h));
        let [lx0, lx1, lz0, lz1] = [-0.65f32, 0.65, 2.225, 3.275];
        let (cx, cz) = (((lx0 + lx1) / 2.0 + HALF) / (2.0 * HALF), ((lz0 + lz1) / 2.0) / DEEP);
        let (x, y) = ((cx * w as f32 - 0.5).floor() as usize, (cz * h as f32 - 0.5).floor() as usize);
        let under: Vec<usize> = [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)].iter().map(|(a, b)| firsts[floor] + b * w + a).collect();
        let grey = |c: [f32; 3]| (c[0] + c[1] + c[2]) / 3.0;
        let key: f32 = under.iter().map(|i| grey(self.layers[0][*i]) + grey(self.layers[1][*i])).sum::<f32>() / under.len() as f32;
        let mean = |l: &Vec<[f32; 3]>| {
            let lit: Vec<f32> = l.iter().zip(buried).filter(|(_, b)| !**b).map(|(c, _)| grey(*c)).collect();
            lit.iter().sum::<f32>() / lit.len().max(1) as f32
        };
        let k_key = if key > 1e-6 { 1.0 / key } else { 1.0 };
        let key_mean = (mean(&self.layers[0]) + mean(&self.layers[1])) * k_key;
        let mut scales = [k_key; LAYERS];
        for (l, level) in [(2, FOOT_LEVEL), (3, FOOT_LEVEL), (4, CRACK_LEVEL), (5, CRACK_LEVEL)] {
            let m = mean(&self.layers[l]);
            scales[l] = if m > 1e-9 { level * key_mean / m } else { 1.0 };
        }
        for (l, k) in scales.into_iter().enumerate() {
            for c in &mut self.layers[l] {
                *c = c.map(|v| v * k);
            }
            for p in &mut self.probes {
                p[l] = p[l].map(|a| a.map(|v| v * k));
            }
        }
    }

    /// Each texel's light with each layer times its weight and tint (`weights`, a layer's RGB): `out` as long as there are texels.
    pub fn blend(&self, weights: &[[f32; 3]; LAYERS], out: &mut Vec<[f32; 3]>) {
        out.clear();
        out.resize(self.layers[0].len(), [0.0; 3]);
        for (layer, w) in self.layers.iter().zip(weights) {
            if w.iter().all(|c| *c == 0.0) {
                continue;
            }
            for (o, l) in out.iter_mut().zip(layer) {
                for c in 0..3 {
                    o[c] += w[c] * l[c];
                }
            }
        }
    }

    /// The light from each of `AXES` at `p`, with each layer times its weight and tint: the probes round it, weighted as near as
    /// they are (outside the grid, its edge's).
    pub fn probe(&self, p: V, weights: &[[f32; 3]; LAYERS]) -> [[f32; 3]; 6] {
        let cell = |v: f32, at: &[f32]| -> (usize, f32) {
            let last = at.len() - 1;
            if v <= at[0] {
                return (0, 0.0);
            }
            if v >= at[last] {
                return (last - 1, 1.0);
            }
            let i = at.windows(2).position(|w| v < w[1]).unwrap_or(last - 1);
            (i, (v - at[i]) / (at[i + 1] - at[i]))
        };
        let ((x, fx), (z, fz), (y, fy)) = (cell(p[0], &PROBE_X), cell(p[2], &PROBE_Z), cell(p[1], &PROBE_Y));
        let mut out = [[0.0f32; 3]; 6];
        for (dy, wy) in [(0, 1.0 - fy), (1, fy)] {
            for (dz, wz) in [(0, 1.0 - fz), (1, fz)] {
                for (dx, wx) in [(0, 1.0 - fx), (1, fx)] {
                    let k = (y + dy) * 48 + (z + dz) * 6 + x + dx;
                    let wk = wx * wy * wz;
                    if wk == 0.0 {
                        continue;
                    }
                    for (l, w) in weights.iter().enumerate() {
                        for (out, way) in out.iter_mut().zip(&self.probes[k][l]) {
                            for c in 0..3 {
                                out[c] += wk * w[c] * way[c];
                            }
                        }
                    }
                }
            }
        }
        out
    }

    /// The light (`light`, as `blend` makes it) at (`u`, `v`) of a face that's lit by tile part `map`, between the texels round it.
    pub fn at(light: &[[f32; 3]], map: &Map, u: f32, v: f32) -> [f32; 3] {
        let (firsts, _) = firsts_cached();
        let t = &tiles()[usize::from(map.tile)];
        let (w, h) = (usize::from(t.w), usize::from(t.h));
        let [tu, tv] = map.uv(u, v);
        let (fx, fy) = ((tu * w as f32 - 0.5).clamp(0.0, (w - 1) as f32), (tv * h as f32 - 0.5).clamp(0.0, (h - 1) as f32));
        let (x0, y0) = (fx.floor() as usize, fy.floor() as usize);
        let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
        let (ax, ay) = (fx - x0 as f32, fy - y0 as f32);
        let at = |x: usize, y: usize| light[firsts[usize::from(map.tile)] + y * w + x];
        std::array::from_fn(|c| {
            let top = at(x0, y0)[c] * (1.0 - ax) + at(x1, y0)[c] * ax;
            let bottom = at(x0, y1)[c] * (1.0 - ax) + at(x1, y1)[c] * ax;
            top * (1.0 - ay) + bottom * ay
        })
    }

    /// As a file: `MAGIC`, its form, the bake's `print`, how many texels and probes, every number (little-endian floats), and a
    /// fingerprint of all that.
    pub fn file(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(28 + self.layers[0].len() * LAYERS * 12 + self.probes.len() * LAYERS * 72);
        out.extend_from_slice(MAGIC);
        for n in [FORM, print(), self.layers[0].len() as u32, self.probes.len() as u32] {
            out.extend_from_slice(&n.to_le_bytes());
        }
        for layer in &self.layers {
            for c in layer.iter().flatten() {
                out.extend_from_slice(&c.to_le_bytes());
            }
        }
        for p in &self.probes {
            for c in p.iter().flatten().flatten() {
                out.extend_from_slice(&c.to_le_bytes());
            }
        }
        let sum = fnv(out.iter().copied(), 0x811c_9dc5);
        out.extend_from_slice(&sum.to_le_bytes());
        out
    }

    /// The stage from its file, if it's one this bake makes (its form, its print, its texels' and probes' counts) whole and
    /// undamaged (its fingerprint, every number a number).
    pub fn read(bytes: &[u8]) -> Option<Stage> {
        let (_, texels) = firsts_cached();
        let long = 8 + 16 + texels * LAYERS * 12 + PROBES * LAYERS * 72 + 4;
        if bytes.len() != long || &bytes[..8] != MAGIC {
            return None;
        }
        let word = |at: usize| u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
        if word(8) != FORM || word(12) != print() || word(16) as usize != *texels || word(20) as usize != PROBES {
            return None;
        }
        if fnv(bytes[..long - 4].iter().copied(), 0x811c_9dc5) != word(long - 4) {
            return None;
        }
        let mut at = 24;
        let mut float = || {
            let f = f32::from_bits(word(at));
            at += 4;
            f
        };
        let mut rgb = || -> Option<[f32; 3]> {
            let c = [float(), float(), float()];
            c.iter().all(|v| v.is_finite()).then_some(c)
        };
        let mut layers: [Vec<[f32; 3]>; LAYERS] = Default::default();
        for layer in &mut layers {
            for _ in 0..*texels {
                layer.push(rgb()?);
            }
        }
        let mut probes = vec![[[[0.0; 3]; 6]; LAYERS]; PROBES];
        for p in &mut probes {
            for l in p.iter_mut() {
                for a in l.iter_mut() {
                    *a = rgb()?;
                }
            }
        }
        Some(Stage { layers, probes })
    }

    /// A picture of it for an image viewer (RGBA, so wide and so high): each layer the box unfolded, its walls round its back
    /// wall, its ceiling over it and its floor under it, as the light makes their colors, each layer as bright as shows it.
    pub fn picture(&self) -> (usize, usize, Vec<u8>) {
        const PX: usize = 4;
        const GAP: usize = 8;
        let (firsts, _) = firsts_cached();
        let tiles = tiles();
        let wall = |id: Id| tiles.iter().position(|t| t.id == id && t.w == tiles[0].w && t.h == tiles[0].h);
        let side = usize::from(tiles[0].w) * PX;
        let (pw, ph) = (3 * side, 3 * side);
        let (w, h) = (3 * pw + 4 * GAP, 2 * ph + 3 * GAP);
        let mut px = vec![0u8; w * h * 4];
        for p in px.chunks_mut(4) {
            p.copy_from_slice(&[24, 24, 28, 255]);
        }
        let places = [(Id::RedWall, 0, 1), (Id::BackWall, 1, 1), (Id::GreenWall, 2, 1), (Id::Ceiling, 1, 0), (Id::Floor, 1, 2)];
        for (l, layer) in self.layers.iter().enumerate() {
            let lit: Vec<f32> = layer.iter().map(|c| c[1]).collect();
            let mut sorted = lit.clone();
            sorted.sort_by(f32::total_cmp);
            let top = sorted[sorted.len() * 97 / 100].max(1e-6);
            let (ox, oy) = (GAP + (l % 3) * (pw + GAP), GAP + (l / 3) * (ph + GAP));
            for (id, cx, cy) in places {
                let Some(k) = wall(id) else { continue };
                let t = &tiles[k];
                let albedo = linear(t.rgb);
                let (tw, th) = (usize::from(t.w), usize::from(t.h));
                for y in 0..th * PX {
                    for x in 0..tw * PX {
                        let (tx, ty) = (x / PX, th - 1 - y / PX);
                        let c = layer[firsts[k] + ty * tw + tx];
                        let at = ((oy + cy * side + y) * w + ox + cx * side + x) * 4;
                        for i in 0..3 {
                            px[at + i] = crate::cube::code(c[i] * albedo[i] / top * 0.8) as u8;
                        }
                    }
                }
            }
        }
        (w, h, px)
    }
}

fn firsts_cached() -> &'static (Vec<usize>, usize) {
    static FIRSTS: std::sync::OnceLock<(Vec<usize>, usize)> = std::sync::OnceLock::new();
    FIRSTS.get_or_init(firsts)
}

/// What gathers a bake's light: the processor's threads (`bake`), or the graphics card (pms-novideo-gpu's). Each counts what it's
/// done in its own `Progress` as it goes, receivers as texels.
pub trait Gatherer {
    /// Every receiver's straight light (`Bake::direct`).
    fn direct(&mut self, bake: &Bake) -> Result<Vec<[f32; SOURCES]>, String>;
    /// Receivers `from..to`'s light gathered off what they face (`Bake::gather`), on bounce `pass`, `side` by `side` rays each,
    /// off `light`; and how many of each's rays met a face from behind.
    #[allow(clippy::type_complexity)]
    fn gather(&mut self, bake: &Bake, from: usize, to: usize, pass: u32, side: u32, light: &[[[f32; 3]; SOURCES]]) -> Result<Vec<([[f32; 3]; SOURCES], u32)>, String>;
}

/// The bake, its light gathered `with` whatever gathers it: straight, then off what each texel faces as often as it bounces,
/// smoothed each time, then at the probes; filled and scaled.
pub fn baked(bake: &Bake, with: &mut impl Gatherer) -> Result<Stage, String> {
    let numbers = bake.numbers;
    let direct = with.direct(bake)?;
    let mut light: Vec<[[f32; 3]; SOURCES]> = direct[..bake.texels].iter().map(|d| d.map(|s| [s; 3])).collect();
    let mut buried = vec![false; bake.texels];
    let side = numbers.rays;
    let mut gathered = Vec::new();
    for pass in 0..numbers.bounces {
        let got = with.gather(bake, 0, bake.texels, pass, side, &light)?;
        if pass == 0 {
            buried = got.iter().map(|(_, b)| Bake::inside(*b, side)).collect();
        }
        gathered = got.into_iter().map(|(g, _)| g).collect();
        bake.smoothed(&mut gathered, &buried);
        light = direct[..bake.texels].iter().zip(&gathered).map(|(d, g)| std::array::from_fn(|s| g[s].map(|c| c + d[s]))).collect();
    }
    let probed = with.gather(bake, bake.texels, bake.receivers(), numbers.bounces, numbers.probe_rays, &light)?;
    let (probed, behind): (Vec<_>, Vec<_>) = probed.into_iter().unzip();
    Ok(bake.finish(&direct, &gathered, &probed, &buried, &behind))
}

/// The processor's threads gathering, `threads` of them.
struct Threads<'a> {
    threads: usize,
    progress: &'a Progress,
}

impl Gatherer for Threads<'_> {
    fn direct(&mut self, bake: &Bake) -> Result<Vec<[f32; SOURCES]>, String> {
        each(self.threads, bake.receivers(), self.progress, bake.points(), |r| bake.direct(r)).ok_or_else(|| "stopped".to_string())
    }

    fn gather(&mut self, bake: &Bake, from: usize, to: usize, pass: u32, side: u32, light: &[[[f32; 3]; SOURCES]]) -> Result<Vec<([[f32; 3]; SOURCES], u32)>, String> {
        each(self.threads, to - from, self.progress, u64::from(side * side), |r| bake.gather(from + r, pass, side, light)).ok_or_else(|| "stopped".to_string())
    }
}

/// The bake on the processor, on `threads` threads, `progress` counting receivers done (as texels) and rays cast as it goes: None
/// if it's told to stop.
pub fn bake(numbers: Numbers, threads: usize, progress: &Progress) -> Option<Stage> {
    baked(&Bake::new(numbers), &mut Threads { threads, progress }).ok()
}

/// `f` of each of `0..n`, on `threads` threads (each taking the next few as it's free), counted in `progress` as texels done and
/// `rays` rays each: the same whatever the threads. None if `progress` says stop.
fn each<T: Send + Clone + Default>(threads: usize, n: usize, progress: &Progress, rays: u64, f: impl Fn(usize) -> T + Sync) -> Option<Vec<T>> {
    const CHUNK: usize = 32;
    let next = AtomicUsize::new(0);
    let out = std::sync::Mutex::new(vec![T::default(); n]);
    std::thread::scope(|scope| {
        for _ in 0..threads.max(1) {
            scope.spawn(|| {
                loop {
                    if progress.stop.load(Ordering::Relaxed) {
                        break;
                    }
                    let from = next.fetch_add(CHUNK, Ordering::Relaxed);
                    if from >= n {
                        break;
                    }
                    let to = (from + CHUNK).min(n);
                    let got: Vec<T> = (from..to).map(&f).collect();
                    out.lock().unwrap_or_else(std::sync::PoisonError::into_inner)[from..to].clone_from_slice(&got);
                    progress.texels.fetch_add((to - from) as u64, Ordering::Relaxed);
                    progress.rays.fetch_add(rays * (to - from) as u64, Ordering::Relaxed);
                }
            });
        }
    });
    if progress.stop.load(Ordering::Relaxed) {
        return None;
    }
    Some(out.into_inner().unwrap_or_else(std::sync::PoisonError::into_inner))
}

/// How many receivers a bake of `numbers` goes through, all its passes: what `Progress::texels` counts to.
pub fn work(numbers: Numbers) -> u64 {
    let (_, texels) = firsts_cached();
    (texels + PROBES * 6 + texels * numbers.bounces as usize + PROBES * 6) as u64
}
