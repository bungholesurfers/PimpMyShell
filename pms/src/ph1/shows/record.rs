//! WHERE ARE THEY NOW?: how far each of the song's kicks has got by now, on a map of hills by night, at 343 meters for every second since it fell.

use std::cell::OnceCell;
use std::f32::consts::{PI, TAU};
use std::rc::Rc;
use std::sync::OnceLock;

use super::super::house::Span;
use super::super::live::Camera;
use super::super::look::{self, logo};
use super::super::show::{News, Show};
use crate::feed::fonts::{Cast, Cut, NORMAL};
use crate::feed::motion::ease::{chance, lerp, out, smooth, span};
use crate::feed::motion::ink::{Path, put};
use crate::feed::motion::letters::{Set, Word};
use crate::feed::motion::{How, Paint, Stage, TALL, along, faint, light};
use crate::feed::pic::{Rgb, mix};
use crate::feed::safe;
use crate::feed::shape::{Map, P};
use crate::lang::ph1 as t;

/// What sound does in a second, in meters.
const SOUND: f32 = 343.0;

/// The hills by moonlight, from what faces away from the moon to what faces it.
const HILLS: [(f32, Rgb); 5] = [(0.0, [5, 9, 21]), (0.4, [13, 21, 41]), (0.62, [25, 39, 69]), (0.85, [47, 69, 110]), (1.0, [80, 104, 148])];
const SILVER: Rgb = [205, 214, 230];
const LAMP: Rgb = [255, 207, 107];
/// The town from so far up that it's all one light.
const HAZE: Rgb = [218, 60, 30];
/// The town, from its back gardens to its high street.
const TOWN: [(f32, Rgb); 6] = [(0.0, [9, 9, 20]), (0.14, [40, 13, 24]), (0.34, [128, 27, 30]), (0.56, [214, 62, 40]), (0.80, [255, 150, 72]), (1.0, [255, 232, 184])];

/// From the top, in the picture's units: how far out the first kick is, and the town goes.
const RIM: f32 = 205.0;
const LABEL: f32 = 62.0;
/// How much smaller all that is from where the camera stops, which is further up: what's written beside the record's title safe, and as big as it
/// can be. Nothing's written on a set, and it stops at the top.
const BACK: f32 = 0.9;

static MAPS: Cast = Cast { role: "the surveyor's letters", cuts: &[Cut::new("Bahnschrift", 600, 4), Cut::new("Arial", 700, NORMAL)], track: 0.0 };

// --- The land --------------------------------------------------------------------------------------------------------------------------------

/// Hills, 256 by 256 and the same past their edges: how high it is at each place, in the tile's own sizes, and how steep, right and down. Worn, as
/// hills are: the steeper it is already, the less there is of anything smaller.
fn worn() -> &'static [[f32; 4]] {
    static TILE: OnceLock<Vec<[f32; 4]>> = OnceLock::new();
    TILE.get_or_init(|| {
        const N: usize = 256;
        let ease = |f: f32| (f * f * f * (f * (f * 6.0 - 15.0) + 10.0), 30.0 * f * f * (f * (f - 2.0) + 1.0));
        // Each place's height, how steep it is so far, and how much the next size counts for.
        let mut high = vec![[0.0f32; 3]; N * N];
        for (o, cells) in [3usize, 6, 12, 24, 48].into_iter().enumerate() {
            let much = 0.5f32.powi(o as i32);
            let knots: Vec<P> = (0..cells * cells).map(|i| (chance((i % cells * 191 + cells) as u32, (i / cells * 73 + 9) as u32) * TAU).sin_cos()).collect();
            let along: Vec<(usize, f32, f32, f32)> = (0..N).map(|i| i as f32 / N as f32 * cells as f32).map(|u| (u as usize, u.fract(), ease(u.fract()).0, ease(u.fract()).1)).collect();
            for (row, (iv, fv, sv, tv)) in high.as_chunks_mut::<N>().0.iter_mut().zip(&along) {
                let (top, low) = (&knots[iv * cells..][..cells], &knots[(iv + 1) % cells * cells..][..cells]);
                for ([h, dx, dy], (iu, fu, su, tu)) in row.iter_mut().zip(&along) {
                    let next = (iu + 1) % cells;
                    // Each knot's level, and tilted its own way: how high that would have it here.
                    let (ga, gb, gc, gd) = (top[*iu], top[next], low[*iu], low[next]);
                    let from = |g: P, x: f32, y: f32| g.0 * (fu - x) + g.1 * (fv - y);
                    let (a, b, c, d) = (from(ga, 0.0, 0.0), from(gb, 1.0, 0.0), from(gc, 0.0, 1.0), from(gd, 1.0, 1.0));
                    let mixed = |a: f32, b: f32, c: f32, d: f32| a + (b - a) * su + (c - a) * sv + (a - b - c + d) * su * sv;
                    *dx += mixed(ga.0, gb.0, gc.0, gd.0) + tu * ((b - a) + (a - b - c + d) * sv);
                    *dy += mixed(ga.1, gb.1, gc.1, gd.1) + tv * ((c - a) + (a - b - c + d) * su);
                    *h += much * mixed(a, b, c, d) / (1.0 + 0.8 * (*dx * *dx + *dy * *dy));
                }
            }
        }
        let at = |x: usize, y: usize| high[(y % N) * N + x % N][0];
        let half = N as f32 / 2.0;
        let mut out: Vec<[f32; 4]> = (0..N * N).map(|i| (i % N, i / N)).map(|(x, y)| [at(x, y), (at(x + 1, y) - at(x + N - 1, y)) * half, (at(x, y + 1) - at(x, y + N - 1)) * half, 0.0]).collect();
        // As steep as 1 in the ordinary way of things.
        let steep = (out.iter().map(|v| v[1] * v[1] + v[2] * v[2]).sum::<f32>() / (N * N) as f32).sqrt().max(1e-6);
        out.iter_mut().flatten().for_each(|v| *v /= steep);
        out
    })
}

/// A row of those hills, a tile of them `size` across: which two of the tile's it's between, and how far from the first.
#[derive(Clone, Copy)]
struct Ridge<'a> {
    top: &'a [[f32; 4]],
    low: &'a [[f32; 4]],
    far: f32,
    size: f32,
}

impl<'a> Ridge<'a> {
    fn new(tile: &'a [[f32; 4]], y: f32, size: f32) -> Ridge<'a> {
        let v = y / size * 256.0;
        let iv = v.floor() as i32 as usize;
        Ridge { top: &tile[(iv & 255) * 256..][..256], low: &tile[(iv.wrapping_add(1) & 255) * 256..][..256], far: v - v.floor(), size }
    }

    #[inline]
    fn at(&self, x: f32) -> [f32; 4] {
        let u = x / self.size * 256.0;
        let iu = u.floor();
        let fu = u - iu;
        let i = iu as i32 as usize;
        let (l, r) = (i & 255, i.wrapping_add(1) & 255);
        let (a, b, c, d) = (&self.top[l], &self.top[r], &self.low[l], &self.low[r]);
        std::array::from_fn(|i| lerp(a[i] + (b[i] - a[i]) * fu, c[i] + (d[i] - c[i]) * fu, self.far))
    }
}

/// How much of the moon there is on land as steep as that, right and down.
#[inline]
fn shade(gx: f32, gy: f32) -> f32 {
    (0.45 + (gx * 0.55 + gy * 0.83) * 0.24).clamp(0.0, 1.0)
}

/// Where everything is, in meters from the window, for one play of one song.
struct World {
    seed: u32,
    /// Whereabouts it is in the hills, and which side of the house its lane's on.
    place: P,
    side: f32,
    /// Units a meter from the top, where all of the sound's in the picture; and how much fewer from as far up as the camera goes.
    top: f32,
    back: f32,
    /// How far out the dark hill goes that the house is on, and the town that's all round it; and how much bigger than life its streets are, for
    /// a song so long that they'd not be seen.
    hill: f32,
    town: f32,
    big: f32,
    /// The town's districts, each in its own cell of 32 by 32.
    districts: Vec<District>,
    /// Where the main roads leave the hill, by how far round.
    spokes: [f32; 9],
    /// Trees: where, and how big.
    trees: OnceCell<Vec<(P, f32)>>,
}

/// Where the middle of it is in its cell, which way its streets go, and how well lit it is.
struct District {
    at: P,
    way: (f32, f32),
    mood: f32,
}

/// A road, in points: how near is on it, and how much of it there is there. A narrow one's as wide as a point, and fainter.
#[derive(Clone, Copy)]
struct Road(f32, f32);

impl Road {
    fn new(wide: f32) -> Road {
        let seen = wide.max(1.15);
        Road(seen * 0.5 + 0.5, (wide / seen).sqrt())
    }

    #[inline]
    fn on(&self, far: f32) -> f32 {
        (self.0 - far).clamp(0.0, 1.0) * self.1
    }
}

/// How far `v` is from the middle of its own stretch of `each`.
#[inline]
fn off_middle(v: f32, each: f32) -> f32 {
    let k = v / each;
    ((k - k.floor()) - 0.5).abs() * each
}

#[inline]
fn whole(v: f32) -> u32 {
    v.floor() as i32 as u32
}

/// Which way (`x`, `y`) is, in turns, -0.5 to 0.5: near enough for a road.
#[inline]
fn round_to(y: f32, x: f32) -> f32 {
    let (a, b) = (x.abs(), y.abs());
    let k = a.min(b) / a.max(b).max(1e-9);
    let q = k * k;
    let r = ((-0.046_496_475 * q + 0.159_314_22) * q - 0.327_622_76) * q * k + k;
    let r = if b > a { PI / 2.0 - r } else { r };
    let r = if x < 0.0 { PI - r } else { r };
    (if y < 0.0 { -r } else { r }) / TAU
}

/// The field a place is in: which it is, and how far off its hedge is.
fn field(tile: &[[f32; 4]], seed: u32, x: f32, y: f32) -> (u32, f32) {
    let [_, bx, by, _] = Ridge::new(tile, y + 90.0, 2600.0).at(x + 300.0);
    let (x, y) = (x + bx * 16.0, y + by * 16.0);
    let (x, y) = (x * 0.93 + y * 0.36, y * 0.93 - x * 0.36);
    let (tall, down) = (128.0, 47.0);
    let j = whole((y + down) / tall);
    let wide = 120.0 + 130.0 * chance(seed ^ 0x33, j);
    let along = x + 900.0 * chance(seed ^ 0x34, j);
    let edge = |v: f32, each: f32| each / 2.0 - off_middle(v, each);
    (whole(along / wide).wrapping_mul(977) ^ j.wrapping_mul(61), edge(y + down, tall).min(edge(along, wide)))
}

impl World {
    fn new(seed: u32, top: f32, back: f32) -> World {
        let c = |what: u32, i: u32| chance(seed ^ what, i);
        let districts = (0..1024).map(|i| District { at: (0.1 + 0.8 * c(0x51, i), 0.1 + 0.8 * c(0x52, i)), way: (c(0x53, i) * PI).sin_cos(), mood: c(0x54, i) }).collect();
        let spokes = std::array::from_fn(|i| 0.5 + 0.5 * (c(0x55, i as u32) - 0.5));
        let town = LABEL / top;
        // Of a dozen places for a house, it's in the one that's least steep and least in the dark.
        let place = (0..12).map(|i| (c(0x56, i), c(0x57, i))).min_by(|a, b| World::rough(*a, top).total_cmp(&World::rough(*b, top))).unwrap_or_default();
        let side = if c(0x58, 0) < 0.5 { 1.0 } else { -1.0 };
        World { seed, place, side, top, back, hill: (3.4 / top).max(430.0), town, big: (town / 11000.0).max(1.0), districts, spokes, trees: OnceCell::new() }
    }

    /// How far from what anyone would want the land is round a place.
    fn rough(place: P, top: f32) -> f32 {
        let sizes = (0..12).map(|i| 640.0 / top / 8f32.powi(i)).filter(|size| (150.0..60000.0).contains(size));
        let around = [(0.0, 0.0), (-220.0, -120.0), (220.0, -120.0), (-220.0, 120.0), (220.0, 120.0)];
        around.iter().fold(0.0, |all, (x, y)| {
            let (gx, gy) = sizes.clone().map(|size| Ridge::new(worn(), y + size * place.1, size).at(x + size * place.0)).fold((0.0, 0.0), |g, v| (g.0 + v[1], g.1 + v[2]));
            all + (shade(gx, gy) - 0.6).abs() * 3.0 + gx.hypot(gy) * 0.2
        })
    }

    /// Along the hedges, and in a wood or two.
    fn trees(&self) -> &[(P, f32)] {
        self.trees.get_or_init(|| {
            let c = |what: u32, i: u32| chance(self.seed ^ what, i);
            let wood = 5000.0 * chance(self.seed, 3);
            (0..8000u32)
                .filter_map(|i| {
                    let at = ((c(0x61, i) - 0.5) * 1900.0, (c(0x62, i) - 0.5) * 1500.0);
                    let hedge = c(0x63, i) < 0.92 && field(worn(), self.seed, at.0, at.1).1 < 5.0;
                    let there = at.0.hypot(at.1) > 34.0 && (hedge || Ridge::new(worn(), at.1, 1900.0).at(at.0 + wood)[0] > 0.039);
                    there.then(|| (at, 2.6 + 3.4 * c(0x64, i).powi(2)))
                })
                .collect()
        })
    }

    /// Which district a place is in, `size` across: how far the next is, how far along the road between them it is, and whose it is.
    #[inline]
    fn district(&self, x: f32, y: f32, size: f32) -> (f32, f32, usize) {
        let (x, y) = (x / size + 7.3, y / size + 3.1);
        let (ix, iy) = (x.floor(), y.floor());
        let (mut one, mut two) = ((9.0f32, (0.0f32, 0.0f32), 0usize), (9.0f32, (0.0f32, 0.0f32)));
        for j in -1..=1 {
            for i in -1..=1 {
                let (cx, cy) = (ix as i32 + i, iy as i32 + j);
                let id = ((cy & 31) * 32 + (cx & 31)) as usize;
                let m = self.districts[id].at;
                let p = (cx as f32 + m.0, cy as f32 + m.1);
                let far = (p.0 - x) * (p.0 - x) + (p.1 - y) * (p.1 - y);
                if far < one.0 {
                    two = (one.0, one.1);
                    one = (far, p, id);
                } else if far < two.0 {
                    two = (far, p);
                }
            }
        }
        let (dx, dy) = (two.1.0 - one.1.0, two.1.1 - one.1.1);
        let between = dx.hypot(dy).max(1e-3);
        ((two.0 - one.0) / (2.0 * between) * size, (y * dx - x * dy) / between * size, one.2)
    }
}

/// How far a place in the town's moved from where it'd be if the streets were straight, right and down; and how much further round and out the main
/// roads there are than they'd be.
type Bent = [f32; 4];

/// The town, for how much of it can be seen from one height: `u` meters a point, `k` points a unit.
struct Lights<'a> {
    world: &'a World,
    u: f32,
    /// How well a lamp can be told from the next, a street from the next, and a house; and how far up it is.
    lamps: f32,
    roads: f32,
    lanes: f32,
    homes: f32,
    far: f32,
    /// The main roads, the ones round the hill, those between districts, the ones in those, and the streets.
    wide: [Road; 5],
}

/// How big a district is, a block, and a street's worth of houses in one; and how far it is from lamp to lamp.
const DISTRICT: f32 = 2300.0;
const BLOCK: P = (560.0, 330.0);
const LANES: P = (112.0, 66.0);
const LAMPS: f32 = 36.0;
const HOME: f32 = 11.0;

impl<'a> Lights<'a> {
    fn new(world: &'a World, u: f32, k: f32) -> Lights<'a> {
        let big = world.big / u;
        let up = u * k * world.top;
        Lights {
            world,
            u,
            lamps: smooth((LAMPS * big - 5.0) / 6.0),
            roads: smooth((BLOCK.1 * big - 3.0) / 8.0),
            lanes: smooth((LANES.1 * big - 3.0) / 8.0),
            homes: smooth((HOME * big - 1.2) / 1.5),
            far: smooth((up.log2() + 5.0) / 5.0),
            wide: [30.0, 26.0, 12.0, 15.0, 7.0].map(|wide| Road::new(wide * big)),
        }
    }

    /// Nothing's quite straight there: it all goes round the hills.
    fn bent(&self, x: f32, y: f32) -> Bent {
        let long = 700.0 * self.world.big;
        let bend = |a: f32, b: f32| ((a / long + 1.3).sin() * 0.26 + (b / long * 0.43 + a / long * 0.21).sin() * 0.62) * long * 0.5;
        let (r, way) = (x.hypot(y) / self.world.town, y.atan2(x));
        let round = 0.24 * (r / 0.16 + 1.1 * (way * 2.0).sin()).sin() + 0.07 * (r / 0.06 + 0.9 * (way * 3.0).cos()).sin();
        [bend(y, x), bend(x, -y), round, 1.0 + 0.055 * (way * 3.0 + 1.0).sin() + 0.035 * (way * 5.0).sin()]
    }

    /// How bright it is at a place in it, `r` from the window.
    #[inline]
    fn at(&self, x: f32, y: f32, r: f32, bent: Bent) -> f32 {
        let (w, u) = (self.world, self.u);
        let deep = smooth((r - w.hill) / (w.hill * 0.4)) * ((w.town - r) / (3.0 * u) + 0.5).clamp(0.0, 1.0);
        if deep <= 0.0 {
            return 0.0;
        }
        let big = w.big;
        let (px, py) = (x + bent[0], y + bent[1]);
        let (between, along, id) = w.district(px, py, DISTRICT * big);
        let district = &w.districts[id];
        // A lamp every so often, a pool of light under each, for as long as they can be told apart; and `least` of it between them, as wide roads
        // have more than one row.
        let pool = |along: f32, least: f32| {
            if self.lamps <= 0.0 {
                return 1.0;
            }
            let d = off_middle(along, LAMPS * big) / (LAMPS * big * 0.5);
            lerp(1.0, (1.6 - least) * (1.0 - d * d).max(0.0).powi(3) + least, self.lamps)
        };
        let lamp = |along: f32| pool(along, 0.12);
        // The main roads go out from the hill, and two go round it, near enough.
        let way = round_to(y, x);
        let spoke = way * 9.0 + bent[2] + 9.0;
        let off = (spoke - spoke.floor() - w.spokes[spoke as usize % 9]).abs() * r * TAU / 9.0;
        let round = r * bent[3];
        let round = (round - w.town * 0.36).abs().min((round - w.town * 0.68).abs());
        let [out, about, edge, road, lane] = self.wide;
        let mut lit = out.on(off / u);
        if lit > 0.0 {
            lit *= pool(r, 0.6);
        }
        let other = about.on(round / u);
        if other > lit {
            lit = lit.max(other * pool(way * TAU * r, 0.6));
        }
        let other = edge.on(between / u) * 0.45;
        if other > lit {
            lit = lit.max(other * lamp(along));
        }
        // Inside a district it's all square to itself, whichever way that was built; and not every street's as well lit as the next.
        let (sn, cs) = district.way;
        let (a, b) = (px * cs + py * sn, py * cs - px * sn);
        let id = id as u32;
        let grid = |(wide, tall): P, road: Road, much: f32, most: f32| {
            let mut most = most;
            let one = road.on(off_middle(a, wide) / u) * much;
            if one > most {
                most = most.max(one * lamp(b) * (0.25 + 0.75 * chance(whole(a / wide).wrapping_mul(31) ^ id, whole(b / tall + 0.5))));
            }
            let two = road.on(off_middle(b, tall) / u) * much;
            if two > most {
                most = most.max(two * lamp(a) * (0.25 + 0.75 * chance(whole(b / tall).wrapping_mul(67) ^ id, whole(a / wide + 0.5))));
            }
            most
        };
        if self.roads > 0.0 {
            lit = grid((BLOCK.0 * big, BLOCK.1 * big), road, self.roads * 0.72, lit);
        }
        // Whole blocks have no streets in them: they're parks, or works, and the works are floodlit.
        let open = chance(whole(a / (BLOCK.0 * big) + 0.5).wrapping_mul(31) ^ whole(b / (BLOCK.1 * big) + 0.5).wrapping_mul(877) ^ id, 5);
        if open > 0.16 {
            if self.lanes > 0.0 {
                lit = grid((LANES.0 * big, LANES.1 * big), lane, self.lanes * 0.46, lit);
            }
            if self.homes > 0.0 {
                // And in the houses, somebody's up.
                let cell = HOME * big;
                let n = whole(a / cell).wrapping_mul(7919) ^ whole(b / cell).wrapping_mul(104_729);
                if chance(n, 6) > 0.84 {
                    lit = lit.max(0.7 * self.homes * (0.35 + 0.5 * chance(n, 7)) * (1.0 - off_middle(a, cell).max(off_middle(b, cell)) / cell * 2.0).clamp(0.0, 1.0));
                }
            }
        } else if open > 0.152 {
            lit = lit.max(0.5 * self.roads);
        }
        let mood = district.mood;
        let haze = (0.06 + 0.10 * mood) * if open > 0.16 { 1.0 } else { 0.5 };
        ((haze + lit * lerp(0.35 + 0.65 * mood, 0.9 + 0.1 * mood, self.far) * lerp(0.88, 0.30, self.far)) * deep).min(1.0)
    }
}

/// The land from so far up, the size of the picture, the window in the middle of it.
struct Level {
    /// Units a meter, and points a unit.
    z: f32,
    k: f32,
    w: usize,
    h: usize,
    /// Blue, green, red; and what's drawn in lines, which light up as a kick goes over.
    px: Vec<[u8; 4]>,
    /// How many rows of it there are so far, and whether what stands on it does.
    rows: usize,
    whole: bool,
}

fn colors(stops: &[(f32, Rgb)]) -> [Rgb; 256] {
    std::array::from_fn(|i| along(stops, i as f32 / 255.0))
}

/// So many rows of a level are made at a time; and what stands on it takes as long as so many more.
const SOME: usize = 8;
const REST: usize = 40;

impl Level {
    fn new(z: f32, w: usize, h: usize, k: f32) -> Level {
        Level { z, k, w, h, px: vec![[0; 4]; w * h], rows: 0, whole: false }
    }

    /// How much there's still to make of it, in rows.
    fn left(&self) -> usize {
        if self.whole { 0 } else { self.h.saturating_sub(self.rows) + REST }
    }

    /// A little more of it: how many rows' worth that was.
    fn make(&mut self, world: &World) -> usize {
        if self.rows < self.h {
            self.more(world);
            self.rows += SOME;
            return SOME;
        }
        if self.whole {
            return 0;
        }
        let hill = self.z > 0.31;
        if hill && world.trees.get().is_none() {
            // Finding where they'd grow takes as long as drawing them.
            world.trees();
            return REST;
        }
        self.whole = true;
        if hill {
            self.peopled(world);
        }
        if self.z < world.top * 1.8 {
            self.villages(world);
        }
        REST
    }

    fn more(&mut self, world: &World) {
        // How many meters a point is.
        let (z, k, w) = (self.z, self.k, self.w);
        let u = 1.0 / (z * k);
        let tile = worn();
        let mut sizes: Vec<(f32, f32)> = Vec::new();
        let mut size = 640.0 / world.top;
        while size > u * 80.0 || sizes.is_empty() && size > u * 20.0 {
            if size < u * 60000.0 {
                // Little by little: one level's hills are as near as can be the next one's.
                sizes.push((size, smooth((size / u / 80.0).ln() / 2.6).max(if sizes.is_empty() { 0.7 } else { 0.0 })));
            }
            size /= 8.0;
        }
        // The next line's as much higher as leaves them about as far apart from any height, and every other one of them stays from one level to
        // the next.
        let each = 20.0 * u.log2().round().exp2();
        let (hill, lit) = (colors(&HILLS), colors(&TOWN));
        let (cx, cy) = (w as f32 / 2.0, self.h as f32 / 2.0);
        let near = smooth(1.0 + z.log2() / 3.2);
        let lights = Lights::new(world, u, k);
        // A set's got few enough points without one in three of them being a line.
        let drawn = (0.2 + 1.6 * k).min(1.0);
        let (from, to) = (self.rows, (self.rows + SOME).min(self.h));
        // How the streets are bent, every few points: it's the same all round there.
        let bents = |y: usize| -> Vec<Bent> { (0..=w / SOME + 1).map(|x| lights.bent((x as f32 * SOME as f32 + 0.5 - cx) * u, (y as f32 + 0.5 - cy) * u)).collect() };
        let (top, low) = (bents(from), bents(from + SOME));
        for (y, row) in (from..to).zip(self.px[from * w..to * w].chunks_exact_mut(w)) {
            let wy = (y as f32 + 0.5 - cy) * u;
            let ridges: Vec<(Ridge, f32)> = sizes.iter().map(|(size, much)| (Ridge::new(tile, wy + size * world.place.1, *size), *much)).collect();
            let down = (y - from) as f32 / SOME as f32;
            for (x, out) in row.iter_mut().enumerate() {
                let wx = (x as f32 + 0.5 - cx) * u;
                let r = (wx * wx + wy * wy).sqrt();
                let (mut c, mut lines) = ([0; 3], 0.0);
                if r >= world.town || r <= world.hill * 1.4 {
                    let (mut v, mut gx, mut gy) = (0.0, 0.0, 0.0);
                    for (ridge, much) in &ridges {
                        let [a, b, c, _] = ridge.at(wx + ridge.size * world.place.0);
                        (v, gx, gy) = (v + a * ridge.size * much, gx + b * much, gy + c * much);
                    }
                    c = hill[(shade(gx, gy) * 255.0) as usize];
                    let steep = (gx * gx + gy * gy).sqrt() * u / each;
                    let nth = v / each;
                    let line = (1.0 - (nth - nth.round()).abs() / steep.max(1e-3)).clamp(0.0, 1.0) * (1.0 - smooth((steep - 0.16) / 0.25));
                    lines = drawn * line * if (nth.round() as i32) & 3 == 0 { 1.0 } else { 0.45 };
                    if near > 0.0 {
                        let (id, edge) = field(tile, world.seed, wx, wy);
                        let tone = chance(id, 4) - 0.5;
                        let a = tone * 1.6;
                        let row = if u < 1.6 { off_middle(wx * a + wy * (1.0 - a.abs()), 7.0) / 3.5 - 0.5 } else { 0.0 };
                        c = mix(c, if tone > 0.0 { [52, 74, 106] } else { [9, 16, 34] }, near * (tone.abs() * 0.9 + 0.12 * row).clamp(0.0, 1.0));
                        c = mix(c, [8, 14, 28], near * (1.0 - edge / 5.0).clamp(0.0, 1.0) * 0.7);
                    }
                    if lines > 0.0 {
                        c = mix(c, [72, 98, 144], lines * 0.42);
                    }
                }
                if r < world.town && r > world.hill {
                    let (i, across) = (x / SOME, (x % SOME) as f32 / SOME as f32);
                    let bent = std::array::from_fn(|n| lerp(lerp(top[i][n], top[i + 1][n], across), lerp(low[i][n], low[i + 1][n], across), down));
                    let l = lights.at(wx, wy, r, bent);
                    let on = lit[(l * 255.0) as usize];
                    c = if r > world.hill * 1.4 { on } else { mix(c, on, (l * 9.0).min(1.0)) };
                    lines = (lines * 0.3).max(l * 0.7);
                }
                *out = [c[2], c[1], c[0], (lines * 255.0) as u8];
            }
        }
    }

    /// Who else there is, past where the sound's got to: a few lights each.
    fn villages(&mut self, world: &World) {
        let mut s = Stage::new(self.w, self.h);
        s.pixels_mut().copy_from_slice(self.px.as_flattened());
        let (m, z) = (s.middle(), self.z / world.top);
        for i in 0..46u32 {
            let c = |what: u32| chance(world.seed ^ 0x71, i * 64 + what);
            let at = ((c(0) - 0.5) * 660.0 / world.back, (c(1) - 0.5) * 500.0 / world.back);
            // Nobody lives in the river, or where there's something written.
            if at.0.hypot(at.1) < RIM + 14.0 || at.0 < -60.0 && at.1 > 150.0 || at.0 > 150.0 && at.0 < 290.0 && at.1 > -215.0 && at.1 < 150.0 {
                continue;
            }
            let big = 1.0 + 2.5 * c(2) * c(3);
            s.glow.spot((m.0 + at.0 * z, m.1 + at.1 * z), (5.0 + 5.0 * big) * z, light([255, 140, 70], 0.4));
            for n in 0..(3.0 + big * 4.0) as u32 {
                let (a, r) = (c(10 + n * 2) * TAU, c(11 + n * 2).powi(2) * 3.6 * big);
                let p = (m.0 + (at.0 + a.cos() * r) * z, m.1 + (at.1 + a.sin() * r * 0.7) * z);
                s.fill(&Path::circle(p, 0.75 * z.sqrt()), &Map::ID, if c(40 + n) > 0.3 { [255, 168, 92] } else { [255, 228, 180] });
            }
        }
        s.develop();
        for (p, was) in s.pixels().as_chunks::<4>().0.iter().zip(&mut self.px) {
            *was = [p[0], p[1], p[2], was[3]];
        }
    }

    /// What's on the hill: the lane, the trees and the houses.
    fn peopled(&mut self, world: &World) {
        let mut s = Stage::new(self.w, self.h);
        s.pixels_mut().copy_from_slice(self.px.as_flattened());
        let (m, z) = (s.middle(), self.z);
        let at = put(m.0, m.1, z, 0.0);
        let there = |points: &[P]| curve(&points.iter().map(|p| (p.0 * world.side, p.1)).collect::<Vec<_>>(), 8);
        s.fill(&Path::ribbon(&there(&LANE), |_| 6.0), &at, [40, 54, 82]);
        s.fill(&Path::ribbon(&there(&[(-4.0, 12.0), (-10.0, 40.0), (-30.0, 74.0)]), |_| 4.0), &at, [40, 54, 82]);
        for (p, turn) in COTTAGES {
            home(&mut s, &put(m.0 + p.0 * z * world.side, m.1 + p.1 * z, z * 0.8, turn * world.side), false);
        }
        let seen = |(p, r): &&(P, f32)| (p.0.abs() - r) * z < m.0 + 8.0 && (p.1.abs() - r) * z < m.1 + 8.0;
        let sides = if z > 1.6 { 11 } else if z > 0.8 { 7 } else { 5 };
        let all = |dx: f32, dy: f32, size: f32| {
            let mut path = Path::default();
            for (p, r) in world.trees().iter().filter(seen) {
                path.runs.extend(Path::sided((p.0 + dx * r, p.1 + dy * r), r * size, sides, p.0).runs);
            }
            path
        };
        s.fill(&all(0.7, 1.0, 1.05), &at, faint([3, 5, 12], 0.7));
        s.fill(&all(0.0, 0.0, 1.0), &at, [14, 24, 42]);
        s.fill(&all(-0.22, -0.3, 0.62), &at, [36, 54, 84]);
        if z > 0.8 {
            s.fill(&all(-0.34, -0.44, 0.24), &at, [66, 90, 130]);
        }
        home(&mut s, &at, true);
        for (p, was) in s.pixels().as_chunks::<4>().0.iter().zip(&mut self.px) {
            let changed = p[1].saturating_sub(was[1]);
            *was = [p[0], p[1], p[2], was[3].max(changed.saturating_mul(2))];
        }
    }
}

/// The lane past the house, and who else lives up there: where, and which way round.
const LANE: [P; 6] = [(-420.0, 210.0), (-240.0, 120.0), (-60.0, 82.0), (110.0, 96.0), (260.0, -30.0), (470.0, -120.0)];
const COTTAGES: [(P, f32); 3] = [((-176.0, 78.0), 0.35), ((148.0, 58.0), -0.5), ((224.0, -34.0), 1.0)];

/// A line through `points`, bent rather than broken, `each` points for each stretch.
fn curve(points: &[P], each: usize) -> Vec<P> {
    let n = points.len();
    let at = |i: usize| points[i.min(n - 1)];
    let mut out = Vec::with_capacity(n * each);
    for i in 0..n.saturating_sub(1) {
        let (a, b, c, d) = (at(i.saturating_sub(1)), at(i), at(i + 1), at(i + 2));
        for j in 0..each {
            let t = j as f32 / each as f32;
            let of = |a: f32, b: f32, c: f32, d: f32| 0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * b - a - 3.0 * c + d) * t * t * t);
            out.push((of(a.0, b.0, c.0, d.0), of(a.1, b.1, c.1, d.1)));
        }
    }
    out.extend(points.last());
    out
}

/// A house from above, the moon on one side of its roof, `at` where its window is: ours has a barn.
fn home(s: &mut Stage, at: &Map, ours: bool) {
    let near = at.0[0].hypot(at.0[3]);
    if near < COVERED {
        s.fill(&Path::rect(-9.0, -3.0, 28.0, 18.0), at, faint([3, 5, 12], 0.75));
    }
    s.fill(&Path::rect(-13.0, -8.0, 26.0, 5.0), at, [92, 116, 158]);
    s.fill(&Path::rect(-13.0, -3.0, 26.0, 11.0), at, [32, 44, 70]);
    if near > 12.0 {
        // Slates, once they can be seen: some newer than others.
        let (mut new, mut old, mut lines) = (Path::default(), Path::default(), Path::default());
        for j in 0..18i32 {
            let y = -8.0 + j as f32 * 0.9;
            if y.abs() > TALL / 2.0 / near + 1.5 {
                continue;
            }
            lines = lines.and(Path::rect(-13.0, y, 26.0, 0.07));
            for i in 0..27 {
                let x = -13.0 + i as f32 + 0.5 * (j % 2) as f32;
                if x.abs() > TALL * 0.7 / near + 1.5 {
                    continue;
                }
                let one = Path::rect(x, y, 1.0f32.min(13.0 - x).max(0.0), 0.9);
                match chance(j as u32, i as u32 + 400) {
                    v if v < 0.16 => new = new.and(one),
                    v if v > 0.82 => old = old.and(one),
                    _ => {}
                }
                lines = lines.and(Path::rect(x, y, 0.06, 0.9));
            }
        }
        s.fill(&new, at, faint([150, 176, 216], 0.10));
        s.fill(&old, at, faint([4, 7, 16], 0.22));
        s.fill(&lines, at, faint([4, 7, 16], 0.45));
    }
    s.fill(&Path::rect(-13.0, -3.3, 26.0, 0.6), at, [146, 168, 204]);
    s.fill(&Path::rect(8.0, -5.0, 2.4, 3.0), at, [128, 148, 186]);
    if ours && near < COVERED {
        s.fill(&Path::rect(24.0, 2.0, 18.0, 30.0), at, faint([3, 5, 12], 0.75));
        s.fill(&Path::rect(20.0, -2.0, 7.0, 28.0), at, [78, 100, 140]);
        s.fill(&Path::rect(27.0, -2.0, 8.0, 28.0), at, [26, 36, 58]);
    }
}

// --- What's between the land and the picture ---------------------------------------------------------------------------------------------------

/// How finely what's round the window is worked out: so many to a point.
const FINE: f32 = 4.0;
const WAYS: usize = 1024;

/// How far each of the picture's points is from the middle, and which way: neither ever changes.
struct Polar {
    at: Vec<[u16; 2]>,
    most: usize,
}

impl Polar {
    fn new(w: usize, h: usize) -> Polar {
        let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
        let mut at = vec![[0u16; 2]; w * h];
        // A quarter of it, and the other three are the same the other way round.
        for y in 0..h.div_ceil(2) {
            for x in 0..w.div_ceil(2) {
                let (dx, dy) = (cx - x as f32 - 0.5, cy - y as f32 - 0.5);
                let far = (dx.hypot(dy) * FINE) as u16;
                let way = (dy.atan2(dx) / PI * WAYS as f32) as usize;
                let (way, back) = ((way % WAYS) as u16, ((2 * WAYS - 1 - way) % WAYS) as u16);
                let (right, low) = (w - 1 - x, h - 1 - y);
                at[y * w + x] = [far, way];
                at[low * w + right] = [far, way];
                at[y * w + right] = [far, back];
                at[low * w + x] = [far, back];
            }
        }
        Polar { at, most: (cx.hypot(cy) * FINE) as usize + 2 }
    }
}

/// A stage of half the size each way, and how far its points are from the middle.
fn halved((w, h): (usize, usize)) -> (Stage, Polar) {
    (Stage::new(w / 2, h / 2), Polar::new(w / 2, h / 2))
}

/// The row of `from` at `v`, between two of its own.
fn row_of(from: &[[u8; 4]], (w, h): (usize, usize), v: f32, line: &mut Vec<[u8; 4]>) {
    line.resize(w, [0; 4]);
    let v = v.clamp(0.0, (h as f32 - 1.001).max(0.0));
    let at = v as usize * w;
    let (Some(top), Some(low)) = (from.get(at..at + w), from.get(at + w..at + 2 * w)) else { return };
    let k = (v.fract() * 256.0) as u16;
    if k == 0 {
        return line.copy_from_slice(top);
    }
    for ((o, a), b) in line.as_flattened_mut().iter_mut().zip(top.as_flattened()).zip(low.as_flattened()) {
        *o = ((u16::from(*a) * (256 - k) + u16::from(*b) * k) >> 8) as u8;
    }
}

/// The same where it isn't turned, from `line`, its row there (`row_of`): from `u`, in points of it, `du` further each time.
fn straight(row: &mut [[u8; 4]], line: &[[u8; 4]], u: f32, du: f32) {
    use std::arch::x86_64::*;
    if du == 1.0 && u.abs() < 1e-3 && row.len() == line.len() {
        return row.copy_from_slice(line);
    }
    let most = ((line.len() as i32 - 1) << 16) - 1;
    let (mut u, du) = (fixed(u), fixed(du));
    // The next of them, between two of the line's: its four colors, a number each.
    let mut next = || {
        let at = u.clamp(0, most);
        u = u.wrapping_add(du);
        let k = (at >> 8) & 255;
        let two = line.get((at >> 16) as usize..).and_then(|l| l.first_chunk::<2>()).copied().unwrap_or_default();
        // SAFETY: SSE2 is every 64-bit PC's, and the load's of the eight bytes there are.
        unsafe {
            let two = _mm_loadl_epi64(two.as_ptr().cast());
            let pairs = _mm_unpacklo_epi8(_mm_unpacklo_epi8(two, _mm_srli_epi64::<32>(two)), _mm_setzero_si128());
            _mm_srli_epi32::<8>(_mm_madd_epi16(pairs, _mm_set1_epi32((k << 16) | (256 - k))))
        }
    };
    let (fours, rest) = row.as_chunks_mut::<4>();
    for four in fours {
        let (a, b, c, d) = (next(), next(), next(), next());
        // SAFETY: the same, and the store's into the sixteen bytes they are.
        unsafe { _mm_storeu_si128(four.as_mut_ptr().cast(), _mm_packus_epi16(_mm_packs_epi32(a, b), _mm_packs_epi32(c, d))) };
    }
    for p in rest {
        let a = next();
        // SAFETY: the same.
        *p = unsafe { _mm_cvtsi128_si32(_mm_packus_epi16(_mm_packs_epi32(a, a), a)) }.to_le_bytes();
    }
}

/// Points from `from` along a row: from (`u`, `v`) in 65536ths of its own, `du` and `dv` further each time.
#[inline]
fn drawn(row: &mut [[u8; 4]], from: &[[u8; 4]], (w, h): (usize, usize), [mut u, mut v]: [i32; 2], [du, dv]: [i32; 2]) {
    let (most_u, most_v) = (((w as i32 - 1) << 16) - 1, ((h as i32 - 1) << 16) - 1);
    for p in row {
        *p = sampled(from, w, u.clamp(0, most_u), v.clamp(0, most_v)).to_le_bytes();
        (u, v) = (u.wrapping_add(du), v.wrapping_add(dv));
    }
}

/// What `from` is at a place between four of its points.
#[inline(always)]
fn sampled(from: &[[u8; 4]], w: usize, u: i32, v: i32) -> u32 {
    let at = (v >> 16) as usize * w + (u >> 16) as usize;
    let (Some(top), Some(low)) = (from.get(at..at + 2), from.get(at + w..at + w + 2)) else { return 0 };
    let (fx, fy) = ((u >> 8) as u32 & 255, (v >> 8) as u32 & 255);
    let both = (fx * fy) >> 8;
    let (mut a, mut b) = (0u32, 0u32);
    for (p, k) in [(top[0], 256 + both - fx - fy), (top[1], fx - both), (low[0], fy - both), (low[1], both)] {
        let p = u32::from_le_bytes(p);
        a += (p & 0x00ff_00ff) * k;
        b += ((p >> 8) & 0x00ff_00ff) * k;
    }
    ((a >> 8) & 0x00ff_00ff) | (b & 0xff00_ff00)
}

fn fixed(v: f32) -> i32 {
    (v.clamp(-16000.0, 16000.0) * 65536.0) as i32
}

/// Where the camera is.
#[derive(Clone, Copy)]
struct Eye {
    /// Units a meter.
    z: f32,
    /// How far round it's all gone that the sound's reached.
    turn: f32,
    /// How far out that is, in units.
    rim: f32,
}

pub(in super::super) struct Record {
    small: bool,
    world: Option<World>,
    /// The land from the top, first, down to the hill, each from about half as high as the one before; when each is first seen, on the way up;
    /// and how much nearer each is than the last.
    levels: Vec<Level>,
    due: Vec<f32>,
    step: f32,
    /// When the last picture was.
    last: f32,
    polar: Option<Polar>,
    /// Whether the letters have been asked for: the first ones take the longest.
    asked: bool,
    /// Half the size, for when it goes by too quickly to be seen; and what that's blurred in.
    half: Option<(Stage, Polar)>,
    other: Vec<[u8; 4]>,
    line: Vec<[u8; 4]>,
    over: Vec<[u8; 4]>,
    /// The video, for the window; and it smaller, by halves.
    under: Vec<Vec<[u8; 4]>>,
}

pub(in super::super) fn new(small: bool) -> Record {
    Record { small, world: None, levels: Vec::new(), due: Vec::new(), step: 2.0, last: 0.0, polar: None, asked: false, half: None, other: Vec::new(), line: Vec::new(), over: Vec::new(), under: Vec::new() }
}

/// How long before the cut it begins: most of a second before there's any of it to be seen, for the land that's soonest seen to be made in.
const EARLY: f32 = 1.5;
/// The camera's own times, in seconds from the cut: out of the window, up, there, and down again.
const OUT: (f32, f32) = (-0.8, 0.3);
const CLIMB: (f32, f32) = (1.05, 4.6);
const DOWN: (f32, f32) = (6.7, 7.55);
/// The window: how big it is, in meters, and how near the camera is when it's as big as the picture.
const WINDOW: P = (4.0, 3.0);
const NEAREST: f32 = 160.0;
/// From how far down to the next level that's to be seen, and from where it's all there is in the middle.
const SEEN: f32 = 0.1;
const ALL: f32 = 0.8;
/// How many times nearer than the top the camera is when the last of the town leaves the picture's corners.
const WAX: f32 = 6.6;
/// Nearer than this, its roof's all there is.
const COVERED: f32 = 32.0;

/// How near the camera is, as a power: 0 where a unit's a meter. It goes up until that's `top` units.
fn height(t: f32, top: f32) -> f32 {
    let (near, top) = (NEAREST.ln(), top.ln());
    if t < CLIMB.0 {
        let k = span(t, OUT.0, OUT.1 - OUT.0);
        near * (1.0 - k * k.sqrt()).powi(3)
    } else if t < DOWN.0 {
        top * smooth(span(t, CLIMB.0, CLIMB.1 - CLIMB.0))
    } else {
        lerp(top, near, span(t, DOWN.0, DOWN.1 - DOWN.0).powf(1.9))
    }
}

/// How far round it's gone: once, at 33 and a third.
fn turned(t: f32) -> f32 {
    let (from, to, slow) = (4.85, 7.1, 0.45);
    let gone = |t: f32| if t < 0.0 { 0.0 } else if t < slow { t * t / (2.0 * slow) } else { t - slow / 2.0 };
    TAU / 1.8 * (gone(t - from) - gone(t - to + slow))
}

impl Record {
    /// All of it for a song whose first kick's all of the way out at `top`, still to be made.
    fn begin(&mut self, seed: u32, top: f32, s: &Stage) {
        let back = if self.small { 1.0 } else { BACK };
        let high = top * back;
        let steps = (1.0 / high).log2().round().clamp(1.0, 24.0);
        self.step = (1.0 / high).powf(1.0 / steps);
        let steps = steps as usize;
        // The nearest's only ever seen in a hurry, so there's half as much in it each way; and those on the way up are never looked at for long.
        self.levels = (0..=steps + 1)
            .map(|n| {
                let parts = if self.small || n < 2 || n == steps { 4 } else if n > steps { 2 } else { 3 };
                Level::new(high * self.step.powi(n as i32), s.w * parts / 4, s.h * parts / 4, s.k * parts as f32 / 4.0)
            })
            .collect();
        self.due = vec![CLIMB.1; steps + 2];
        self.world = Some(World::new(seed, top, back));
        for i in (0..=560).rev() {
            let t = OUT.0 + i as f32 * 0.01;
            let z = height(t, high).exp();
            if z < COVERED {
                let (base, much) = self.between(z);
                self.due[base] = t;
                if much > SEEN {
                    self.due[base + 1] = t;
                }
            }
        }
    }

    /// Which level's the next one up from `z` units a meter, and how far down from that it is to the next.
    fn between(&self, z: f32) -> (usize, f32) {
        let far = self.levels.first().map_or(z, |l| l.z);
        let f = ((z / far).ln() / self.step.ln()).clamp(0.0, self.levels.len().saturating_sub(1) as f32);
        let base = (f + 1e-3) as usize;
        (base, if base + 1 < self.levels.len() { f - base as f32 } else { 0.0 })
    }

    /// As much of the land made as leaves the same for every picture from now until it's wanted.
    fn prepare(&mut self, t: f32) {
        let Some(world) = &self.world else { return };
        let each = if t > self.last { (t - self.last).clamp(0.004, 0.1) } else { 0.016 };
        let (mut all, mut rows) = (0, 0.0f32);
        for (l, due) in self.levels.iter().zip(&self.due).rev() {
            all += l.left();
            if *due > t {
                rows = rows.max(all as f32 / ((due - t) / each - 2.0).max(1.0));
            }
        }
        // There's nothing else to do before the camera's out of the window.
        let mut rows = if t < OUT.0 { rows.max((2400.0 * each).min(48.0)) } else { rows }.ceil() as usize;
        for l in self.levels.iter_mut().rev() {
            while rows > 0 && l.left() > 0 {
                rows = rows.saturating_sub(l.make(world));
            }
        }
    }

    /// The land as the camera has it, on `s`.
    fn land(&mut self, s: &mut Stage, eye: Eye) {
        let Some(world) = &self.world else { return };
        let (base, much) = self.between(eye.z);
        for l in self.levels.iter_mut().skip(base).take(1 + usize::from(much > SEEN)) {
            while l.left() > 0 {
                l.make(world);
            }
        }
        let (w, h) = (s.w, s.h);
        let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
        let zoom = eye.z * s.k;
        let (rim, label) = (eye.rim * s.k, world.town * zoom);
        let px = s.pixels_mut().as_chunks_mut::<4>().0;
        // The next one down's finer, and doesn't go as far: it's over the first, and gone at its own edges. This is how wide those are, and between
        // which two of a row's points there's nothing else to be seen.
        let edge = |tall: f32| (0.4 * tall * (1.0 - much)).clamp(1.0, 0.16 * tall.max(8.0));
        let next = self.levels.get(base + 1).map(|l| (l.w as f32, l.h as f32, l.z * l.k / zoom)).filter(|_| much >= ALL && eye.turn == 0.0);
        let inner = |dy: f32| -> (usize, usize) {
            let Some((fw, fh, shrink)) = next else { return (0, 0) };
            let (x, y) = (((fw / 2.0 - edge(fh)) / shrink - 3.0).max(0.0), (fh / 2.0 - edge(fh)) / shrink - 3.0);
            let (a, b) = (((cx - x).max(0.0) as usize).next_multiple_of(4), ((cx + x) as usize).min(w) & !3);
            if dy.abs() < y && a < b { (a, b) } else { (0, 0) }
        };
        if let Some(l) = self.levels.get(base) {
            let (size, shrink) = ((l.w, l.h), l.z * l.k / zoom);
            let (ox, oy) = (size.0 as f32 / 2.0 - 0.5, size.1 as f32 / 2.0 - 0.5);
            let u = ox + (0.5 - cx) * shrink;
            for (y, row) in px.chunks_exact_mut(w).enumerate() {
                let dy = y as f32 + 0.5 - cy;
                let v = oy + dy * shrink;
                if eye.turn == 0.0 {
                    let (a, b) = inner(dy);
                    if a > 0 || b < w {
                        row_of(&l.px, size, v, &mut self.line);
                        straight(&mut row[..a], &self.line, u, shrink);
                        straight(&mut row[b..], &self.line, u + b as f32 * shrink, shrink);
                    }
                    continue;
                }
                // What the sound's reached goes round, and the rest doesn't. In what the kicks have worn there's no land to be seen.
                let reach = |r: f32| {
                    let half = (r * r - dy * dy).max(0.0).sqrt();
                    let from = ((cx - half).round().max(0.0) as usize).min(w);
                    (from, ((cx + half).round() as usize).clamp(from, w))
                };
                let ((x0, x1), (l0, l1)) = (reach(rim), reach(label.min(rim)));
                if x0 > 0 || x1 < w {
                    row_of(&l.px, size, v, &mut self.line);
                    straight(row, &self.line, u, shrink);
                }
                row[x0..x1].fill([41, 21, 13, 0]);
                let (sn, cs) = (-eye.turn).sin_cos();
                let dx = l0 as f32 + 0.5 - cx;
                drawn(&mut row[l0..l1], &l.px, size, [fixed((dx * cs - dy * sn) * shrink + ox), fixed((dx * sn + dy * cs) * shrink + oy)], [fixed(cs * shrink), fixed(sn * shrink)]);
            }
        }
        if much > SEEN
            && let Some(l) = self.levels.get(base + 1)
        {
            let (size, shrink) = ((l.w, l.h), l.z * l.k / zoom);
            let (ox, oy) = (size.0 as f32 / 2.0 - 0.5, size.1 as f32 / 2.0 - 0.5);
            let (sn, cs) = (-eye.turn).sin_cos();
            let all = smooth((much - SEEN) / (ALL - SEEN)) * 256.0;
            let (fw, fh) = (size.0 as f32, size.1 as f32);
            let edge = edge(fh);
            self.over.resize(w, [0; 4]);
            for (y, row) in px.chunks_exact_mut(w).enumerate() {
                let dy = y as f32 + 0.5 - cy;
                let at = |x: usize| {
                    let dx = x as f32 + 0.5 - cx;
                    ((dx * cs - dy * sn) * shrink + ox, (dx * sn + dy * cs) * shrink + oy)
                };
                let ((u0, v0), (u1, v1)) = (at(0), at(w));
                if v0.min(v1) > fh || v0.max(v1) < 0.0 {
                    continue;
                }
                if eye.turn == 0.0 {
                    row_of(&l.px, size, v0, &mut self.line);
                    straight(&mut self.over, &self.line, u0, shrink);
                } else {
                    drawn(&mut self.over, &l.px, size, [fixed(u0), fixed(v0)], [fixed(cs * shrink), fixed(sn * shrink)]);
                }
                let (a, b) = inner(dy);
                row[a..b].copy_from_slice(&self.over[a..b]);
                let (du, dv) = ((u1 - u0) / w as f32, (v1 - v0) / w as f32);
                for (n, (few, over)) in row.as_chunks_mut::<4>().0.iter_mut().zip(self.over.as_chunks::<4>().0).enumerate().filter(|(n, _)| !(a / 4..b / 4).contains(n)) {
                    let x = n as f32 * 4.0 + 1.5;
                    let (u, v) = (u0 + du * x, v0 + dv * x);
                    let k = ((u.min(fw - u).min(v).min(fh - v) / edge).clamp(0.0, 1.0) * all) as u16;
                    if k > 0 {
                        for (p, o) in few.as_flattened_mut().iter_mut().zip(over.as_flattened()) {
                            *p = ((u16::from(*p) * (256 - k) + u16::from(*o) * k) >> 8) as u8;
                        }
                    }
                }
            }
        }
    }

    /// The kicks over it, and by what light: a line each until there are too many of them for that.
    fn kicks(&self, s: &mut Stage, polar: &Polar, eye: Eye, news: &News) {
        let k = s.k;
        let rim = eye.rim * k;
        let most = polar.most;
        // How far apart they are, in points: and so how much it isn't rings any more.
        let apart = (rim / news.kicks.len().max(1) as f32).max(0.05);
        // The wax and the moon on it are kept back until there's some to be seen past the town.
        let up = self.world.as_ref().map_or(1.0, |w| eye.z / w.top);
        let record = record(apart / k).max(smooth((7.0 - up) / 2.0));
        let shine = smooth((WAX - up) / 2.6);
        let line = (2.0 * k).max(1.2);
        let much = (0.62 * apart).min(line);
        let wide = line.min(apart.max(1.15)).max(1.15);
        // Too near one another to be told apart, they run together.
        let run = (1.0 - record) * smooth((3.4 - apart) / 1.6);
        let wide = lerp(wide, wide.max(2.0 * apart), run);
        let mut flat = vec![0.0f32; most + 1];
        let mut hit = vec![0.0f32; most + 1];
        for (i, kick) in news.kicks.iter().enumerate() {
            let r = (news.into - kick) * SOUND * eye.z * k;
            if !(0.0..most as f32 / FINE + 4.0).contains(&r) {
                continue;
            }
            let own = lerp(1.0, 0.35 + 1.3 * chance(i as u32, 11), record);
            let half = wide * 0.5 + 0.5;
            let a = (((r - half) * FINE).max(0.0) as usize).min(most);
            let b = (((r + half) * FINE).ceil() as usize).clamp(a, most);
            for (j, f) in flat[a..b].iter_mut().enumerate() {
                let far = ((a + j) as f32 / FINE - r).abs();
                *f += (half - far).clamp(0.0, 1.0) * much / wide * own;
            }
            if let Some(v) = hit.get_mut((r * FINE) as usize) {
                *v += 1.0;
            }
        }
        // Behind each there's a while when what it's gone over shows.
        let decay = (-1.0 / (FINE * (80.0 * k).min(apart * 0.45).max(0.5))).exp();
        let mut wake = 0.0f32;
        let town = self.world.as_ref().map_or(0.0, |w| w.town * eye.z * k);
        let dim = lerp(0.42, 1.0, smooth((apart / k - 8.0) / 60.0)) * (1.0 - 0.6 * run);
        let hidden = smooth((9.0 * k - apart) / (7.0 * k));
        let mut rows = vec![Ground::default(); most + 1];
        // From far enough up the town's all one light.
        let haze = self.world.as_ref().map_or(0.0, |w| 0.80 * smooth(1.0 - (eye.z / w.top).max(1.0).log2() / 4.2));
        for (j, row) in rows.iter_mut().enumerate().rev() {
            let r = j as f32 / FINE;
            wake = wake * decay + hit[j];
            let inside = (rim - r + 0.5).clamp(0.0, 1.0);
            let label = (town - r + 0.5).clamp(0.0, 1.0);
            let wax = inside * (1.0 - label);
            let shadow = 0.55 * record * (1.0 - inside) * (-(r - rim).max(0.0) / (7.0 * k)).exp();
            let keep = lerp(lerp(1.0, 0.11, record * wax), 1.25, record * (1.0 - inside)) * (1.0 - shadow);
            let edge = (1.0 - (r - rim).abs() / (1.6 * k).max(0.9)).max(0.0) * record;
            // Where there are more than one to a point, they're no more alike than they'd be.
            let worn = lerp(1.0, 0.45 + 0.85 * chance(j as u32 / 4, 12), record * smooth((1.3 - apart) / 0.9));
            let f = flat[j].min(1.3) * worn * lerp(1.0, 0.10, label * hidden) * lerp(dim, lerp(1.0, 0.6, label), record);
            let still = f * lerp(1.0, 0.17, shine) + wake.min(1.0) * 0.07 * (1.0 - record) + edge * 0.42;
            let moon = (f + 0.10 * wax) * shine * 0.95 + edge * 0.5;
            let red = HAZE.map(|v| (f32::from(v) * haze * label * inside) as u16);
            *row = Ground { land: [red[2], red[1], red[0], 255], keep: (keep * 128.0) as u16, still: (still * 256.0) as u16, moon: (moon * 256.0) as u16, wake: (wake.min(1.0) * lerp(0.85, 0.10, record) * 256.0) as u16 };
        }
        // The moon's in it twice, one side and the other, as it is in anything with rings round it. It comes round into it on the way up, and as
        // the record goes round it's never quite flat.
        let way = 1.13 - 1.25 * (up.max(1.0).ln() / WAX.ln()).min(1.0).powf(1.4) + 0.035 * eye.turn.sin();
        let moon: Vec<u16> = (0..WAYS)
            .map(|i| {
                let a = i as f32 / WAYS as f32 * PI;
                let wedge = |at: f32, sharp: f32| (a - at).cos().abs().powf(sharp);
                ((wedge(way, 26.0) + 0.5 * wedge(way, 170.0) + 0.38 * wedge(way + 1.59, 70.0)) * 256.0) as u16
            })
            .collect();
        lit(s.pixels_mut().as_chunks_mut::<4>().0, &polar.at, &rows, &moon);
    }

    /// Makes what's the same for every picture of `size`, one thing at a time: whether there was something to make.
    fn kept(&mut self, size: (usize, usize)) -> bool {
        if self.half.is_none() && !self.small {
            self.half = Some(halved(size));
        } else if self.polar.is_none() {
            self.polar = Some(Polar::new(size.0, size.1));
        } else if !self.asked && !self.small {
            self.asked = true;
            said(0.0);
        } else {
            return false;
        }
        true
    }

    /// The video kept for the window, which is `small` of the picture's width: and halved, and that halved, until it's no more than twice as big.
    fn watched(&mut self, px: &[[u8; 4]], (w, h): (usize, usize), small: f32) {
        let halves = ((1.0 / small.clamp(1e-3, 1.0)).log2() as usize).min((h / 4).max(1).ilog2() as usize);
        self.under.resize_with(halves + 1, Vec::new);
        self.under[0].clear();
        self.under[0].extend_from_slice(px);
        for n in 1..=halves {
            let (big, rest) = self.under.split_at_mut(n);
            let (from, to) = (&big[n - 1], &mut rest[0]);
            let (w, tw, th) = (w >> (n - 1), w >> n, h >> n);
            to.resize(tw * th, [0; 4]);
            for (y, row) in to.chunks_exact_mut(tw.max(1)).enumerate() {
                let (top, low) = (&from[2 * y * w..][..w], &from[(2 * y + 1) * w..][..w]);
                for ((o, a), b) in row.iter_mut().zip(top.as_chunks::<2>().0).zip(low.as_chunks::<2>().0) {
                    *o = std::array::from_fn(|i| ((u16::from(a[0][i]) + u16::from(a[1][i]) + u16::from(b[0][i]) + u16::from(b[1][i])) / 4) as u8);
                }
            }
        }
    }

    /// The video in the window, `much` of it there: as much smaller as the window's further away.
    fn shown(&mut self, s: &mut Stage, small: f32, much: f32) {
        let small = small.clamp(1e-3, 1.0);
        let (w, h) = (s.w, s.h);
        let n = self.under.len().saturating_sub(1);
        let Some(from) = self.under.get(n).filter(|u| u.len() == (w >> n) * (h >> n)) else { return };
        let size = (w >> n, h >> n);
        let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
        let start = (((cx - cx * small).round() as usize).min(w), ((cy - cy * small).round() as usize).min(h));
        let end = (((cx + cx * small).round() as usize).clamp(start.0, w), ((cy + cy * small).round() as usize).clamp(start.1, h));
        let step = 1.0 / (small * (1 << n) as f32);
        let at = |i: usize, c: f32, all: usize| (i as f32 + 0.5 - c) * step + all as f32 / 2.0 - 0.5;
        let k = (much * 256.0) as u32;
        for (y, row) in s.pixels_mut().as_chunks_mut::<4>().0.chunks_exact_mut(w).enumerate().take(end.1).skip(start.1) {
            let row = &mut row[start.0..end.0];
            row_of(from, size, at(y, cy, size.1), &mut self.line);
            if k >= 256 {
                straight(row, &self.line, at(start.0, cx, size.0), step);
                continue;
            }
            self.over.resize(row.len(), [0; 4]);
            straight(&mut self.over, &self.line, at(start.0, cx, size.0), step);
            for (p, o) in row.iter_mut().zip(&self.over) {
                *p = between(*p, u32::from_le_bytes(*o), k);
            }
        }
    }

    /// The land and what's on it.
    fn seen(&mut self, s: &mut Stage, polar: &Polar, eye: Eye, news: &News) {
        if eye.z < COVERED {
            self.land(s, eye);
            self.kicks(s, polar, eye, news);
        }
        if let Some(w) = &self.world {
            printed(s, eye.z / w.top, eye.turn, w.seed);
        }
        let m = s.middle();
        if eye.z > 1.02 {
            home(s, &put(m.0, m.1, eye.z, eye.turn), true);
        }
    }
}

/// The town's biggest lights, `up` times nearer than from the top: the name, over the hill, and three avenues under it, as straight as print. They
/// come on a block at a time, each too bright at first, as the town's edge goes by.
fn printed(s: &mut Stage, up: f32, turn: f32, seed: u32) {
    static PRINT: OnceLock<Path> = OnceLock::new();
    let lit = 1.0 - span(up, 1.7, 4.0);
    if lit <= 0.0 {
        return;
    }
    let path = PRINT.get_or_init(|| {
        let name = logo().all.moved(&put(-look::WIDE * 21.0 / 2.0, -41.36, 21.0, 0.0));
        [(17.0, 62.0), (25.0, 44.0), (33.0, 54.0)].into_iter().fold(name, |all, (y, w)| all.and(Path::rect(-w / 2.0, y, w, 2.6)))
    });
    // How long each block's been on, as the camera goes, and so its color: a row of them's an avenue, and the name's nearly eight.
    let blocks: [[(Rgb, f32); 32]; 32] = std::array::from_fn(|row| {
        std::array::from_fn(|n| {
            let on = (lit - 0.78 * chance(seed ^ 0x81, (row * 32 + n) as u32)) / 0.22;
            (along(&PRINTED, on), (on * 6.0).clamp(0.0, 1.0))
        })
    });
    let m = s.middle();
    let (sn, cs) = turn.sin_cos();
    s.each(path, &put(m.0, m.1, up, turn), How::Over, |x, y| {
        let (dx, dy) = ((x - m.0) / up, (y - m.1) / up);
        let row = whole((dy * cs - dx * sn - 16.97) / 8.0 * 3.0) as usize & 31;
        blocks[row][whole((dx * cs + dy * sn) / 3.4 + (row * 5 % 8) as f32 * 0.125) as usize & 31]
    });
}

/// A block's color, from when it comes on to when it's been on for a while.
const PRINTED: [(f32, Rgb); 4] = [(0.0, [255, 132, 60]), (0.25, [255, 246, 222]), (0.6, [255, 176, 96]), (1.0, [255, 238, 200])];

/// How the land's lit, so far from the window: what's added of the town's own light, how much there is of the land, and of silver, by itself, by the
/// moon, and where there's a line on the land.
#[derive(Clone, Copy, Default)]
struct Ground {
    land: [u16; 4],
    keep: u16,
    still: u16,
    moon: u16,
    wake: u16,
}

/// All of the land lit: each of its points by how far out it is and which way (`at`).
fn lit(px: &mut [[u8; 4]], at: &[[u16; 2]], rows: &[Ground], moon: &[u16]) {
    use std::arch::x86_64::*;
    let Some(last) = rows.last() else { return };
    let [r, g, b] = SILVER.map(i16::from);
    for (p, [far, way]) in px.iter_mut().zip(at) {
        let ground = rows.get(usize::from(*far)).unwrap_or(last);
        let way = moon.get(usize::from(*way)).copied().unwrap_or(0);
        let more = u32::from(ground.still) + ((u32::from(ground.moon) * u32::from(way)) >> 8) + ((u32::from(p[3]) * u32::from(ground.wake)) >> 8);
        // SAFETY: SSE2 is every 64-bit PC's, and the one load there is is of eight bytes that are there.
        unsafe {
            let zero = _mm_setzero_si128();
            let land = _mm_unpacklo_epi8(_mm_cvtsi32_si128(i32::from_le_bytes(*p)), zero);
            let land = _mm_srli_epi16::<7>(_mm_mullo_epi16(land, _mm_set1_epi16(ground.keep as i16)));
            // As much as sixteen bits hold of it, which is more than white.
            let silver = _mm_srli_epi16::<8>(_mm_mullo_epi16(_mm_set_epi16(0, 0, 0, 0, 0, r, g, b), _mm_set1_epi16(more.min(283) as i16)));
            let own = _mm_loadl_epi64(ground.land.as_ptr().cast());
            let all = _mm_add_epi16(_mm_add_epi16(land, silver), own);
            *p = (_mm_cvtsi128_si32(_mm_packus_epi16(all, zero)) | 0xff00_0000u32 as i32).to_le_bytes();
        }
    }
}

/// How much it isn't rings any more, by how far apart they are, in units.
fn record(apart: f32) -> f32 {
    smooth((15.0 - apart) / 12.0)
}

/// `b` over `a`, `k` of 256.
#[inline(always)]
fn between(a: [u8; 4], b: u32, k: u32) -> [u8; 4] {
    let a = u32::from_le_bytes(a);
    let low = ((a & 0x00ff_00ff) * (256 - k) + (b & 0x00ff_00ff) * k) >> 8;
    let high = ((a >> 8) & 0x00ff_00ff) * (256 - k) + ((b >> 8) & 0x00ff_00ff) * k;
    ((low & 0x00ff_00ff) | (high & 0xff00_ff00)).to_le_bytes()
}

/// A picture as it is with the shutter open while the camera goes `long` of the way to its middle.
fn rushed(px: &mut [[u8; 4]], (other, line): (&mut Vec<[u8; 4]>, &mut Vec<[u8; 4]>), (w, h): (usize, usize), long: f32) {
    let (cx, cy) = (w as f32 / 2.0 - 0.5, h as f32 / 2.0 - 0.5);
    other.resize(w * h, [0; 4]);
    let mut step = long.clamp(0.0, 0.9) / 2.0;
    for _ in 0..3 {
        let k = 1.0 - step;
        for (y, row) in other.chunks_exact_mut(w).enumerate() {
            row_of(px, (w, h), cy + (y as f32 - cy) * k, line);
            straight(row, line, cx - cx * k, k);
        }
        for (p, o) in px.iter_mut().zip(other.iter()) {
            let (a, b) = (u32::from_le_bytes(*p), u32::from_le_bytes(*o));
            *p = ((a & b) + (((a ^ b) >> 1) & 0x7f7f_7f7f)).to_le_bytes();
        }
        step /= 2.0;
    }
}

// --- What's up there that nobody put there -----------------------------------------------------------------------------------------------------

/// A river from two lakes in the hills down to a third, past the edge of the first kick: in units from the window, from the top.
const LAKE: P = (252.0, -146.0);
const RIVER: [P; 7] = [(247.0, -186.0), (252.0, -146.0), (262.0, -92.0), (261.0, -36.0), (244.0, 14.0), (212.0, 54.0), (187.0, 79.0)];
const MOUTH: P = (152.0, 113.0);

/// The river, `z` times nearer than from the top. As the record goes round (`turn`) it's moved a little by it, about its lake: none was ever quite
/// round, or flat.
fn river(s: &mut Stage, z: f32, t: f32, turn: f32, small: bool) {
    let m = s.middle();
    let sway = 0.006 * turn.sin();
    let (sn, cs) = sway.sin_cos();
    let at = put(m.0 + (LAKE.0 * (1.0 - cs) + LAKE.1 * sn) * z, m.1 + (LAKE.1 * (1.0 - cs) - LAKE.0 * sn) * z, z, sway);
    let fat = if small { 2.0 } else { 1.0 };
    let much = smooth((t - 3.3) / 0.7);
    // Its banks are banks: nothing's ruled.
    let rough = |p: P| (p.0 + 0.55 * (p.1 * 0.24 + (p.0 * 0.17).sin()).sin(), p.1 + 0.55 * (p.0 * 0.21 + (p.1 * 0.15).cos()).sin());
    let line: Vec<P> = curve(&RIVER, 12).into_iter().map(rough).collect();
    let round = |c: P, r: f32| Path::of((0..64).map(|i| i as f32 / 64.0 * TAU).map(|a| (a, r + 0.5 * (a * 3.0 + r).sin() + 0.35 * (a * 7.0).sin())).map(|(a, r)| (c.0 + a.cos() * r, c.1 + a.sin() * r)).collect());
    let slab = |a: P, b: P, wide: f32, from: f32, to: f32| {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let l = dx.hypot(dy).max(1e-3);
        let (dx, dy) = (dx / l, dy / l);
        let mut path = Path::round(from, -wide / 2.0, to - from, wide, wide * 0.3);
        path.runs.iter_mut().flatten().for_each(|p| *p = rough((a.0 + dx * p.0 - dy * p.1, a.1 + dy * p.0 + dx * p.1)));
        path
    };
    let neck = RIVER[RIVER.len() - 1];
    let parts = |more: f32| {
        [
            Path::ribbon(&line, |_| 6.4 * fat + more),
            Path::ribbon(&[(173.0, 106.0), (182.0, 110.0), (189.0, 119.0)], |k| (3.6 - 1.4 * k) * fat + more),
            slab(RIVER[1], RIVER[0], 23.0 * fat.sqrt() + more, 27.0 - more / 2.0, 50.0 + more / 2.0),
            slab(neck, MOUTH, 16.5 * fat.sqrt() + more, 4.0 - more / 2.0, 47.0 + more / 2.0),
            round(LAKE, 21.0 + more / 2.0),
        ]
    };
    for part in parts(5.0) {
        s.fill(&part, &at, faint([3, 5, 12], 0.75 * much));
    }
    let here = |p: P| (m.0 + p.0 * z, m.1 + p.1 * z);
    let water = [(0.0, [174, 194, 226]), (0.22, [96, 118, 158]), (0.45, [168, 188, 220]), (0.68, [92, 114, 154]), (0.9, [214, 226, 246]), (1.0, [150, 172, 208])];
    for part in parts(0.0) {
        s.fill(&part, &at, Paint::Along(here((262.0, -196.0)), here((156.0, 116.0)), &water).much(much));
    }
    // An island in the lake, and a pond on that.
    s.fill(&round(LAKE, 12.5), &at, faint([15, 22, 42], much));
    s.fill(&round(LAKE, 5.5), &at, faint([196, 212, 238], much));
    // The moon goes down it as it comes into view, and ends at its mouth.
    let k = span(t, 4.2, 0.75);
    if k > 0.0 && k < 1.0 {
        let run = curve(&[RIVER[1], RIVER[2], RIVER[3], RIVER[4], RIVER[5], RIVER[6], MOUTH], 10);
        let p = here(run[((k * run.len() as f32) as usize).min(run.len() - 1)]);
        s.fill(&parts(0.0)[0], &at, Paint::Round(p, 46.0 * z, &[(0.0, [255, 255, 255]), (1.0, [0, 0, 0])]).how(How::Add));
        s.glow.spot(p, 34.0, light(SILVER, 0.7));
    }
}

impl Show for Record {
    fn can(&self, news: &News) -> bool {
        news.kicks.len() >= 60 && news.into >= 120.0
    }

    fn span(&self, _news: &News) -> Span {
        Span { before: EARLY, after: DOWN.1, covers: (-0.1, DOWN.0) }
    }

    fn draw(&mut self, s: &mut Stage, _camera: &mut Camera, t: f32, news: &News) {
        let size = (s.w, s.h);
        let first = news.kicks.iter().copied().fold(f32::MAX, f32::min).min(news.into).max(0.0);
        // How far the first of them will have got by the time the camera's up there.
        let top = RIM / ((news.into - t + CLIMB.1 - first).max(20.0) * SOUND);
        if self.world.as_ref().is_none_or(|w| (w.top / top - 1.0).abs() > 0.02 || w.seed != news.seed) || self.levels.is_empty() || self.levels[0].w != s.w {
            self.begin(news.seed, top, s);
        }
        if t < OUT.0 {
            // The video's all there is to be seen. What's kept from one picture to the next is made one at a time.
            if !self.kept(size) {
                self.prepare(t);
            }
            self.last = t;
            return;
        }
        self.prepare(t);
        self.last = t;
        let (top, high) = self.world.as_ref().map_or((top, top), |w| (w.top, w.top * w.back));
        let z = height(t, high).exp();
        let turn = turned(t);
        let eye = Eye { z, turn: if turn > TAU - 1e-3 { 0.0 } else { turn }, rim: (news.into - first) * SOUND * z };
        // What there is of the video is in the window.
        let video = !(-0.1..DOWN.0).contains(&t);
        if video {
            self.watched(s.pixels().as_chunks::<4>().0, size, WINDOW.0 * z / s.wide());
        }
        let quick = (height(t + 0.01, high) - height(t - 0.01, high)).abs() / 0.02;
        // On the way up it's all to be seen; the other two times it's only to be gone through.
        if quick > if (CLIMB.0..DOWN.0).contains(&t) { 4.0 } else { 0.6 } && !self.small {
            let (mut half, near) = self.half.take().filter(|h| (h.0.w, h.0.h) == (size.0 / 2, size.1 / 2)).unwrap_or_else(|| halved(size));
            self.seen(&mut half, &near, eye, news);
            rushed(half.pixels_mut().as_chunks_mut::<4>().0, (&mut self.other, &mut self.line), (size.0 / 2, size.1 / 2), 1.0 - (-quick / 45.0).exp());
            let from = half.pixels().as_chunks::<4>().0;
            for (y, row) in s.pixels_mut().as_chunks_mut::<4>().0.chunks_exact_mut(size.0).enumerate() {
                row_of(from, (size.0 / 2, size.1 / 2), y as f32 / 2.0 - 0.25, &mut self.line);
                straight(row, &self.line, -0.25, 0.5);
            }
            self.half = Some((half, near));
        } else {
            let polar = self.polar.take().filter(|p| p.at.len() == size.0 * size.1).unwrap_or_else(|| Polar::new(size.0, size.1));
            self.seen(s, &polar, eye, news);
            self.polar = Some(polar);
        }
        if t > DOWN.1 - 0.05 && z > COVERED {
            // That's the last of it: there's no more of this land to be seen.
            self.levels = Vec::new();
        }

        let m = s.middle();
        let out_there = z / top;
        if out_there < 3.4 {
            river(s, out_there, t, eye.turn, self.small);
        }
        // The window, and how much of that's the video.
        let ww = WINDOW.0 * z;
        let lit = 1.0 + 0.5 * news.cue.kick;
        if ww < 8.0 {
            let r = if self.small { 7.0 } else { 2.2 };
            s.fill(&Path::circle(m, r), &Map::ID, LAMP);
        } else {
            let at = put(m.0, m.1, z, eye.turn);
            s.fill(&Path::rect(-WINDOW.0 / 2.0 - 0.3, -WINDOW.1 / 2.0 - 0.3, WINDOW.0 + 0.6, WINDOW.1 + 0.6), &at, [150, 172, 208]);
            s.fill(&Path::rect(-WINDOW.0 / 2.0, -WINDOW.1 / 2.0, WINDOW.0, WINDOW.1), &at, LAMP);
            let video = if video { smooth((ww - 8.0) / 30.0) } else { 0.0 };
            if video > 0.0 {
                self.shown(s, z / NEAREST, video);
            }
        }
        // One of the neighbors is a light sleeper.
        if z > 0.12 {
            let who = COTTAGES.get((news.chance(17) * 4.0) as usize);
            if let Some((p, _)) = who {
                let p = (p.0 * self.world.as_ref().map_or(1.0, |w| w.side), p.1);
                let far = p.0.hypot(p.1) / SOUND;
                let woken = news.kicks.iter().map(|k| k + far - news.into + t).filter(|at| *at > OUT.1 + 0.1).fold(f32::MAX, f32::min);
                if t > woken + 0.1 {
                    let (sn, cs) = eye.turn.sin_cos();
                    let p = (m.0 + (p.0 * cs - p.1 * sn) * z, m.1 + (p.0 * sn + p.1 * cs) * z);
                    let on = smooth((z - 0.12) / 0.2);
                    s.fill(&Path::circle((p.0, p.1 + 1.5 * z), (2.0 * z).max(if self.small { 6.0 } else { 1.2 })), &Map::ID, faint(LAMP, on));
                    s.glow.spot(p, 17.0, light(LAMP, 0.8 * on));
                }
            }
        }
        let glow = 1.0 - smooth((ww - 10.0) / 90.0);
        if glow > 0.0 {
            s.glow.spot(m, 24.0 + ww * 0.6, light(LAMP, 0.9 * glow * lit));
        }
        s.develop();
        if !self.small {
            measured(s, t, eye.rim, (news.into - first) * SOUND / 1000.0);
        }
    }
}

/// Where that's written, from its left and up from its foot.
const LEFT: f32 = safe::title(640, 480).x as f32;
const FOOT: f32 = safe::title(640, 480).bottom() as f32;

/// How far the first of them is from the window: a surveyor's line, and what it says at the end of it.
fn measured(s: &mut Stage, t: f32, rim: f32, far: f32) {
    let k = out(span(t, 4.7, 0.42));
    let much = smooth(k * 6.0) * (1.0 - span(t, DOWN.0 - 0.08, 0.1));
    if much <= 0.0 {
        return;
    }
    let m = s.middle();
    let way = (-0.79f32, 0.613f32);
    let on = |r: f32| (m.0 + way.0 * r, m.1 + way.1 * r);
    let line = |s: &mut Stage, a: P, b: P, wide: f32| s.fill(&Path::ribbon(&[a, b], |_| wide), &Map::ID, faint([232, 238, 250], much));
    let end = rim * k;
    line(s, on(7.0), on(end), 1.8);
    let tick = |s: &mut Stage, r: f32| {
        let p = on(r);
        line(s, (p.0 + way.1 * 6.0, p.1 - way.0 * 6.0), (p.0 - way.1 * 6.0, p.1 + way.0 * 6.0), 1.8);
    };
    tick(s, 7.0);
    tick(s, end);
    let across = span(t, 5.0, 0.25);
    if across <= 0.0 {
        return;
    }
    // Out past the rim, and along over what it says.
    let (a, b) = (on(rim + 6.0), (147.0, 391.0));
    let k = out(across * 2.0);
    line(s, a, (lerp(a.0, b.0, k), lerp(a.1, b.1, k)), 1.8);
    if across > 0.4 {
        line(s, b, (lerp(b.0, LEFT, out((across - 0.4) / 0.6)), b.1), 1.8);
    }
    let shown = span(t, 5.05, 0.15) * much;
    let [(first, cap), (speed, less)] = said(far * k);
    s.say(&first, (LEFT, 398.0), cap, Set::Left, faint([246, 248, 255], shown));
    s.say(&speed, (LEFT, FOOT - less), less, Set::Left, faint(SILVER, shown * 0.85));
}

/// What it says, for a kick `far` away, in kilometers; and how tall. The first of them ends short of the rim, however long that is to say.
fn said(far: f32) -> [(Rc<Word>, f32); 2] {
    let n = format!("{far:.1}");
    [look::fitted(&MAPS, &t::RECORD_FIRST.with(&[("n", &n)]), 14.0, 9.0, 153.0, 0.03), look::fitted(&MAPS, t::RECORD_SPEED.t(), 12.5, 8.0, 190.0, 0.03)]
}
