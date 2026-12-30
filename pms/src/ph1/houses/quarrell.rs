//! Quarrell & Weather: Ines Quarrell's plants, drawn as if they were machines.
//!
//! Her rules:
//! - Living things don't move, they grow. If something moves, it's been cut, or pulled up: then it falls, faster and faster, and it doesn't bounce.
//!   Nothing slides, fades or zooms. Only steel's let off.
//! - Wherever something's been cut there's a white end, and it's there on a set too.
//! - No green. Grass is coral, and what was black is loam.
//! - A flower's drawn from the side, never from the front, and nothing curls for show: a tendril winds one and a half times round something.
//! - Flat color, two of it to a leaf, with a gap between them for its rib.
//! - Words are printed on what grows: they come with it, and they go with it.
//! - One play in twelve, something doesn't do as it's told.
//!
//! What she does to a video's weed it, and let a vine grow round it: a leaf a beat, sap going along it, and a shoot that's cut off every eight. Her
//! idents are a hedge that's clipped, pears that aren't, a crop that's pulled up, and a trunk that grows round the name till it's split.

use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::rc::Rc;
use std::sync::OnceLock;

use super::super::house::{Air, House, Lines, Mark, Span};
use super::super::look;
use crate::feed::fonts::{Cast, Cut, NORMAL};
use crate::feed::motion::ease::{chance, lerp, off, out, past, rung, smooth, span, thrown};
use crate::feed::motion::ink::{Path, put};
use crate::feed::motion::letters::{Set, Word, word};
use crate::feed::motion::sheet::{Sheet, cloud};
use crate::feed::motion::{How, Stage, TALL};
use crate::feed::pic::{Rgb, mix};
use crate::feed::shape::{Map, P};
use crate::lang::ph1 as t;

/// A color of hers: in the light, and in the shade.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Dye {
    light: Rgb,
    shade: Rgb,
}

const RASPBERRY: Dye = Dye { light: [196, 18, 78], shade: [142, 11, 58] };
const FLAMINGO: Dye = Dye { light: [255, 92, 138], shade: [217, 58, 108] };
const APRICOT: Dye = Dye { light: [255, 154, 60], shade: [221, 116, 24] };
const ICE: Dye = Dye { light: [191, 233, 242], shade: [140, 198, 214] };
const MILK: Dye = Dye { light: [255, 244, 226], shade: [236, 213, 184] };
const LOAM: Dye = Dye { light: [74, 28, 52], shade: [42, 13, 31] };

static STALKS: Cast = Cast { role: "Quarrell & Weather's letters", cuts: &[Cut::new("Candara", 700, NORMAL), Cut::new("Corbel", 700, NORMAL), Cut::new("Segoe UI", 700, NORMAL)], track: 0.0 };

/// Thirtieths of a second, which everything here's counted in.
const FRAME: f32 = 1.0 / 30.0;

// --- What's drawn once --------------------------------------------------------------------------------------------------------------------

/// Things that are done growing, drawn once and laid over whatever's under them from then on. They're drawn on black and on white: what's the
/// same on both is all there, and how far apart the two are is how much shows through.
struct Kept {
    on: [Stage; 2],
    /// Which rows' blocks there's anything in; and whether that's to be looked at again.
    used: Vec<bool>,
    stale: bool,
}

/// How many pixels wide a block is.
const BLOCK: usize = 32;

impl Kept {
    fn new(s: &Stage) -> Kept {
        let mut it = Kept { on: [Stage::new(s.w, s.h), Stage::new(s.w, s.h)], used: vec![false; s.h * s.w.div_ceil(BLOCK)], stale: false };
        it.clear();
        it
    }

    fn fits(&self, s: &Stage) -> bool {
        (self.on[0].w, self.on[0].h) == (s.w, s.h)
    }

    fn clear(&mut self) {
        self.on[0].ground([0; 3]);
        self.on[1].ground([255; 3]);
        self.used.fill(false);
        self.stale = false;
    }

    fn draw(&mut self, of: impl FnMut(&mut Stage)) {
        self.on.iter_mut().for_each(of);
        self.stale = true;
    }

    /// What's at (`x`, `y`), in units, and how much of it there is.
    fn at(&self, x: f32, y: f32) -> (Rgb, f32) {
        let s = &self.on[0];
        let at = (y * s.k).max(0.0) as usize * s.w + ((x * s.k).max(0.0) as usize).min(s.w.saturating_sub(1));
        let of = |s: &Stage| s.pixels().as_chunks::<4>().0.get(at).copied();
        let (Some(b), Some(w)) = (of(&self.on[0]), of(&self.on[1])) else { return ([0; 3], 0.0) };
        // Green's the middle one of three that all say the same.
        let there = 255 - u32::from(w[1].saturating_sub(b[1]));
        if there == 0 { ([0; 3], 0.0) } else { ([2, 1, 0].map(|c| (u32::from(b[c]) * 255 / there).min(255) as u8), there as f32 / 255.0) }
    }

    /// Nothing there any more, wherever `path` is.
    fn rub(&mut self, path: &Path) {
        self.on[0].fill(path, &Map::ID, [0; 3]);
        self.on[1].fill(path, &Map::ID, [255; 3]);
    }

    fn lay(&mut self, s: &mut Stage) {
        if !self.fits(s) {
            return;
        }
        let (row, blocks) = (s.w * 4, s.w.div_ceil(BLOCK));
        let [black, white] = &self.on;
        let two = || black.pixels().chunks_exact(row).zip(white.pixels().chunks_exact(row));
        if self.stale {
            for ((b, w), used) in two().zip(self.used.chunks_exact_mut(blocks)) {
                for ((b, w), used) in b.chunks(BLOCK * 4).zip(w.chunks(BLOCK * 4)).zip(used) {
                    *used = b.as_chunks::<4>().0.iter().zip(w.as_chunks::<4>().0).fold(0, |all, (b, w)| all | u32::from_le_bytes(*b) | !u32::from_le_bytes(*w)) & 0xff_ffff != 0;
                }
            }
            self.stale = false;
        }
        for ((px, (b, w)), used) in s.pixels_mut().chunks_exact_mut(row).zip(two()).zip(self.used.chunks_exact(blocks)) {
            for (((px, b), w), _) in px.chunks_mut(BLOCK * 4).zip(b.chunks(BLOCK * 4)).zip(w.chunks(BLOCK * 4)).zip(used).filter(|(_, used)| **used) {
                for ((p, b), w) in px.iter_mut().zip(b).zip(w) {
                    let through = u16::from(w.wrapping_sub(*b));
                    *p = b.wrapping_add(((u16::from(*p) * (through + (through >> 7))) >> 8) as u8);
                }
            }
        }
    }

}

/// Something that's been cut out, to be turned and thrown about. It's flat color for the most part, and that's what makes it quick to lay: only
/// where one color meets another is there anything to work out.
struct Piece {
    /// Where its left and its top were, in units, and how many of the stage's pixels wide and tall it is, an empty one all round it among them.
    at: P,
    w: usize,
    h: usize,
    /// Each color as much as there is of it.
    px: Vec<[u8; 4]>,
    /// What's at each and the three after it, right and down: nothing, all of it the one color, or more than that.
    kinds: Vec<u8>,
}

const NOTHING: u8 = 0;
const FLAT: u8 = 1;
const MIXED: u8 = 2;

impl Piece {
    /// What's kept from (`x`, `y`) on, `wide` by `tall` units.
    fn of(kept: &Kept, [x, y, wide, tall]: [f32; 4]) -> Piece {
        let s = &kept.on[0];
        let (x0, y0) = ((x.max(0.0) * s.k) as usize, (y.max(0.0) * s.k) as usize);
        let (w, h) = (((wide * s.k).ceil() as usize).min(s.w.saturating_sub(x0)) + 2, ((tall * s.k).ceil() as usize).min(s.h.saturating_sub(y0)) + 2);
        let mut px = vec![[0u8; 4]; w * h];
        let rows = |s: &'_ Stage| s.w * 4;
        let (black, white) = (kept.on[0].pixels(), kept.on[1].pixels());
        for (j, to) in px.chunks_exact_mut(w).skip(1).take(h - 2).enumerate() {
            let from = (y0 + j) * rows(s) + x0 * 4;
            let (Some(black), Some(white)) = (black.get(from..from + (w - 2) * 4), white.get(from..from + (w - 2) * 4)) else { break };
            for ((p, b), w) in to.iter_mut().skip(1).zip(black.as_chunks::<4>().0).zip(white.as_chunks::<4>().0) {
                // Green's the middle one of three that all say the same.
                *p = [b[0], b[1], b[2], 255 - w[1].saturating_sub(b[1])];
            }
        }
        let mut kinds = vec![NOTHING; w * h];
        for (j, to) in kinds.chunks_exact_mut(w).take(h - 1).enumerate() {
            let (top, low) = (&px[j * w..][..w], &px[(j + 1) * w..][..w]);
            for ((kind, t), l) in to.iter_mut().zip(top.windows(2)).zip(low.windows(2)) {
                let all = [t[0], t[1], l[0], l[1]].map(u32::from_le_bytes);
                *kind = if all.iter().all(|c| c >> 24 == 0) { NOTHING } else if all[0] >> 24 == 255 && all.iter().all(|c| *c == all[0]) { FLAT } else { MIXED };
            }
        }
        Piece { at: (x0 as f32 / s.k - 1.0 / s.k, y0 as f32 / s.k - 1.0 / s.k), w, h, px, kinds }
    }

    /// It, put by `m` from where it was.
    fn lay(&self, s: &mut Stage, m: &Map) {
        let (k, w, h) = (s.k, self.w as f32, self.h as f32);
        let corners = [(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)].map(|(x, y)| m.at((self.at.0 + x / k, self.at.1 + y / k)));
        let (top, low) = corners.iter().fold((f32::MAX, f32::MIN), |b, p| (b.0.min(p.1), b.1.max(p.1)));
        let Map([a, b, c, d, e, f]) = m.inverse();
        if !(a + b + c + d + e + f).is_finite() {
            return;
        }
        let (rows, wide) = ((top * k).max(0.0) as usize..((low * k).ceil().max(0.0) as usize).min(s.h), s.w);
        let px = s.pixels_mut().as_chunks_mut::<4>().0;
        for y in rows {
            // Where the row's first pixel is in it, and how much further each next one: it's between two of them, along and down.
            let v = (y as f32 + 0.5) / k;
            let from = |a: f32, b: f32, c: f32, at: f32| (a * 0.5 / k + b * v + c - at) * k - 0.5;
            let (u0, v0) = (from(a, b, c, self.at.0), from(d, e, f, self.at.1));
            // As much of the row as is in it both ways.
            let (mut first, mut last) = (0.0f32, wide as f32);
            for (at, step, most) in [(u0, a, w - 1.0), (v0, d, h - 1.0)] {
                if step.abs() < 1e-6 {
                    if !(0.0..most).contains(&at) {
                        last = 0.0;
                    }
                } else {
                    let (p, q) = (-at / step, (most - at) / step);
                    (first, last) = (first.max(p.min(q)), last.min(p.max(q)));
                }
            }
            if last - first < 0.5 {
                continue;
            }
            let (first, last) = (first.ceil() as usize, (last.ceil() as usize).min(wide));
            let Some(row) = px.get_mut(y * wide + first.min(wide)..y * wide + last) else { continue };
            let fixed = |at: f32| (at * 65536.0) as i32;
            let (mut u, mut v, du, dv) = (fixed(u0 + a * first as f32), fixed(v0 + d * first as f32), fixed(a), fixed(d));
            for p in row {
                let at = (v >> 16).max(0) as usize * self.w + (u >> 16).max(0) as usize;
                let (fu, fv) = ((u >> 8 & 255) as u32, (v >> 8 & 255) as u32);
                (u, v) = (u.wrapping_add(du), v.wrapping_add(dv));
                match self.kinds.get(at) {
                    Some(&FLAT) => *p = self.px[at],
                    Some(&MIXED) => {
                        // Two of its bytes at a time.
                        let (Some([tl, tr]), Some([ll, lr])) = (self.px.get(at..at + 2), self.px.get(at + self.w..at + self.w + 2)) else { continue };
                        let mix = |a: u32, b: u32, k: u32| ((a * (256 - k) + b * k) >> 8) & 0xff_00ff;
                        let of = |shift: u32| {
                            let [tl, tr, ll, lr] = [tl, tr, ll, lr].map(|c| u32::from_le_bytes(*c) >> shift & 0xff_00ff);
                            mix(mix(tl, tr, fu), mix(ll, lr, fu), fv)
                        };
                        let (even, odd) = (of(0), of(8));
                        let there = odd >> 16;
                        let through = 256 - (there + (there >> 7));
                        let was = u32::from_le_bytes(*p);
                        let laid = |c: u32, was: u32| c + (((was * through) >> 8) & 0xff_00ff);
                        *p = (laid(even, was & 0xff_00ff) & 0xff_00ff | (laid(odd, was >> 8 & 0xff_00ff) & 0xff) << 8 | 0xff00_0000).to_le_bytes();
                    }
                    _ => {}
                }
            }
        }
    }
}

// --- Leaves -------------------------------------------------------------------------------------------------------------------------------

/// What kind of leaf it is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Heart,
    Lance,
    Lobed,
    /// A wing's: as wide near its end as anywhere.
    Plume,
}

/// The edge of one half of a leaf, from its stalk to its tip: how far along it, 0 to 1, and how far out from its rib, in parts of its width.
fn half(kind: Kind) -> &'static [P] {
    static HALVES: OnceLock<[Vec<P>; 4]> = OnceLock::new();
    let all = HALVES.get_or_init(|| {
        [
            "M0 0C-.04 .10 -.18 .19 -.15 .34C-.11 .53 .10 .56 .30 .45C.55 .31 .66 .11 1 0",
            "M0 0C.05 .10 .14 .33 .33 .41C.55 .48 .68 .14 1 0",
            "M0 0C-.02 .07 -.12 .12 -.17 .30C-.08 .30 -.03 .32 .02 .36C.10 .42 .22 .46 .36 .62C.36 .46 .34 .32 .36 .21C.42 .25 .48 .31 .56 .29C.70 .25 .80 .06 1 0",
            "M0 0C.03 .08 .14 .27 .32 .37C.52 .47 .78 .48 .92 .27C.96 .20 .985 .09 1 0",
        ]
        .map(|d| Path::svg(d).runs.into_iter().next().unwrap_or_default())
    });
    &all[kind as usize]
}

/// A leaf as it is when it's done growing: where its stalk is, which way it goes, and how far round it's bent by its tip.
#[derive(Clone, Copy, Debug)]
struct Leaf {
    kind: Kind,
    at: P,
    turn: f32,
    long: f32,
    wide: f32,
    bend: f32,
    /// How far it's turned from facing us, -1 to 1: one half of it's narrower, and the other wider.
    tilt: f32,
    dye: Dye,
}

/// How far a leaf's got, `f` frames after it began: how long it is, how wide, and how far it still has to open, of all the way from lying along
/// its stem.
fn grown(f: f32) -> (f32, f32, f32) {
    let long = out(f / 10.0);
    let wide = out((f - 3.0) / 9.0);
    // Too far at the seventh, and then settled.
    let open = if f < 7.0 { lerp(1.0, -0.16, smooth(f / 7.0)) } else { -0.16 * (1.0 - smooth((f - 7.0) / 5.0)) };
    (long, wide, open)
}

impl Leaf {
    /// Where `along` it and `off` its rib is.
    fn place(&self, along: f32, off: f32) -> P {
        let (x, y, a) = if along <= 0.0 || self.bend.abs() < 1e-3 {
            (along * self.long, 0.0, if along <= 0.0 { 0.0 } else { self.bend * along })
        } else {
            let (s, c) = (self.bend * along).sin_cos();
            (self.long * s / self.bend, self.long * (1.0 - c) / self.bend, self.bend * along)
        };
        let (s, c) = a.sin_cos();
        let (x, y) = (x - s * off * self.wide, y + c * off * self.wide);
        let (s, c) = self.turn.sin_cos();
        (self.at.0 + x * c - y * s, self.at.1 + x * s + y * c)
    }

    /// Its two halves, `gap` units apart at the stalk: the one on its left, and the one on its right.
    fn halves(&self, gap: f32) -> [Path; 2] {
        let edge = half(self.kind);
        // As many of the edge's places as its size shows.
        let step = if self.long < 34.0 { 3 } else if self.long < 80.0 { 2 } else { 1 };
        let g = gap / 2.0 / self.wide.max(1e-3);
        [-1.0f32, 1.0].map(|side| {
            let last = edge.len().saturating_sub(1);
            let full = 1.0 + 0.5 * self.tilt * side;
            let mut run: Vec<P> = Vec::with_capacity(edge.len() / step + 8);
            for (i, (u, v)) in edge.iter().enumerate() {
                if i % step == 0 || i == last {
                    run.push(self.place(*u, side * (v * full).max(g * ((1.0 - u) * 5.0).clamp(0.0, 1.0))));
                }
            }
            for i in 1..6 {
                let u = 1.0 - i as f32 / 5.0;
                run.push(self.place(u, side * g * ((1.0 - u) * 5.0).clamp(0.0, 1.0)));
            }
            Path::of(run)
        })
    }

    /// All round it.
    fn whole(&self) -> Path {
        let edge = half(self.kind);
        let step = if self.long < 80.0 { 2 } else { 1 };
        let side = |side: f32| edge.iter().step_by(step).map(move |(u, v)| self.place(*u, side * v * (1.0 + 0.5 * self.tilt * side)));
        Path::of(side(-1.0).chain([self.place(1.0, 0.0)]).chain(side(1.0).rev()).collect())
    }

    /// The same, `f` frames after it began to grow.
    fn at_age(self, f: f32) -> Leaf {
        let (long, wide, open) = grown(f);
        Leaf { long: self.long * long, wide: self.wide * wide, turn: self.turn - self.bend.signum() * open * 0.87, ..self }
    }
}

/// Lays a leaf down, put by `m`: light on the half of it that's nearer the top, and the other in the shade.
fn leaf(s: &mut Stage, l: &Leaf, m: &Map) {
    if l.long * s.k < 0.8 || l.wide * s.k < 0.5 {
        return;
    }
    let [a, b] = l.halves(if s.small() { 0.0 } else { 2.0 });
    // What's nearer the top of the picture's in the light.
    let up = l.turn.cos() >= 0.0;
    let (over, under) = if up { (l.dye.light, l.dye.shade) } else { (l.dye.shade, l.dye.light) };
    s.fill(&a, m, over);
    s.fill(&b, m, under);
}

// --- Stems --------------------------------------------------------------------------------------------------------------------------------

/// A line for something to grow along: places on it, the same way apart.
#[derive(Clone, Default, Debug)]
struct Track {
    at: Vec<P>,
    /// How far apart they are.
    step: f32,
}

impl Track {
    /// Through `corners`, going round each `r` from it.
    fn round(corners: &[P], r: f32, step: f32, sway: impl Fn(f32) -> f32) -> Track {
        // Its corners cut to arcs, near enough: a curve with the corner pulling it.
        let mut line: Vec<P> = Vec::new();
        for (i, c) in corners.iter().enumerate() {
            let (Some(a), Some(b)) = (i.checked_sub(1).and_then(|i| corners.get(i)), corners.get(i + 1)) else {
                line.push(*c);
                continue;
            };
            let near = |p: &P| {
                let l = (p.0 - c.0).hypot(p.1 - c.1).max(1e-3);
                let k = (r / l).min(0.5);
                (lerp(c.0, p.0, k), lerp(c.1, p.1, k))
            };
            let (p, q) = (near(a), near(b));
            for n in 0..=12 {
                let t = n as f32 / 12.0;
                let u = 1.0 - t;
                line.push((u * u * p.0 + 2.0 * u * t * c.0 + t * t * q.0, u * u * p.1 + 2.0 * u * t * c.1 + t * t * q.1));
            }
        }
        Track::along(&line, step, sway)
    }

    /// Along `line`, `sway` to its right at each distance.
    fn along(line: &[P], step: f32, sway: impl Fn(f32) -> f32) -> Track {
        let mut at = Vec::new();
        let (mut gone, mut next) = (0.0, 0.0);
        for two in line.windows(2) {
            let (a, b) = (two[0], two[1]);
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let l = dx.hypot(dy);
            while next <= gone + l && l > 1e-6 && at.len() < 4000 {
                let k = (next - gone) / l;
                let off = sway(next);
                at.push((a.0 + dx * k - dy / l * off, a.1 + dy * k + dx / l * off));
                next += step;
            }
            gone += l;
        }
        Track { at, step }
    }

    fn long(&self) -> f32 {
        self.at.len().saturating_sub(1) as f32 * self.step
    }

    /// The place `far` along it, and which way it goes there.
    fn place(&self, far: f32) -> (P, f32) {
        let n = self.at.len();
        if n < 2 {
            return (self.at.first().copied().unwrap_or_default(), 0.0);
        }
        let i = (far / self.step).clamp(0.0, (n - 1) as f32 - 1e-3);
        let (j, k) = (i as usize, i.fract());
        let (a, b) = (self.at[j], self.at[j + 1]);
        ((lerp(a.0, b.0, k), lerp(a.1, b.1, k)), (b.1 - a.1).atan2(b.0 - a.0))
    }
}

/// A stem as it is now: how much of its track it's got along, from where; how thin its tip is, how thick it may get, and where in it there's sap.
struct Stem<'a> {
    track: &'a Track,
    from: f32,
    to: f32,
    /// Where it's thinnest, whether or not it's drawn as far as that.
    tip: f32,
    most: f32,
    dye: Dye,
    sap: &'a [f32],
}

/// How thick a stem is at its tip, and how far back it's one thicker.
const TIP: f32 = 3.0;
const THICKER: f32 = 22.0;
/// How long a lump of sap is.
const LUMP: f32 = 36.0;

impl Stem<'_> {
    fn wide(&self, far: f32) -> f32 {
        let lump = self.sap.iter().map(|at| ((far - at) / LUMP).abs()).filter(|d| *d < 1.0).map(|d| 0.7 * (0.5 + 0.5 * (d * PI).cos())).fold(0.0, f32::max);
        ((TIP + (self.tip - far).max(0.0) / THICKER).min(self.most)) * (1.0 + lump)
    }

    fn lay(&self, s: &mut Stage, m: &Map) {
        let long = self.to.min(self.track.long()) - self.from;
        if long < 1.0 || self.track.at.len() < 2 {
            return;
        }
        let n = ((long / 7.0).ceil() as usize).clamp(2, 400);
        let mut mid = Vec::with_capacity(n + 1);
        for i in 0..=n {
            let far = self.from + long * i as f32 / n as f32;
            let (p, a) = self.track.place(far);
            mid.push((p, a, self.wide(far)));
        }
        // All of it in the light, then a third of it in the shade: what's lower, or to the right.
        let side = |from: f32, to: f32| {
            let at = |(p, a, w): &(P, f32, f32), k: f32| (p.0 - a.sin() * w * k, p.1 + a.cos() * w * k);
            Path::of(mid.iter().map(|m| at(m, from)).chain(mid.iter().rev().map(|m| at(m, to))).collect())
        };
        s.fill(&side(-0.5, 0.5), m, self.dye.light);
        if !s.small() {
            s.fill(&side(0.14, 0.5), m, self.dye.shade);
        }
        for at in self.sap {
            if *at < self.from || *at > self.to {
                continue;
            }
            let run: Vec<(P, f32, f32)> = (-6..=6).map(|i| at + i as f32 / 6.0 * LUMP * 0.6).filter(|f| (self.from..self.to).contains(f)).map(|f| {
                let (p, a) = self.track.place(f);
                let d = (f - at) / (LUMP * 0.6);
                (p, a, self.wide(f) * (1.0 - d * d).max(0.0).sqrt() * 0.62)
            }).collect();
            if run.len() > 2 {
                let at = |(p, a, w): &(P, f32, f32), k: f32| (p.0 - a.sin() * w * k, p.1 + a.cos() * w * k);
                s.fill(&Path::of(run.iter().map(|m| at(m, -0.5)).chain(run.iter().rev().map(|m| at(m, 0.5))).collect()), m, mix(self.dye.light, MILK.light, 0.5));
            }
        }
    }
}

/// Where something's been cut through: a white end, `wide` across what was cut, which went along `way`.
fn cut_end(s: &mut Stage, at: P, wide: f32, way: f32, m: &Map) {
    // On a set it's never less than there is to see of it.
    let r = if s.small() { (wide * 0.5 * 1.18).max(0.62 / s.k) } else { wide * 0.5 * 1.18 };
    let disc = |k: f32| Path::ellipse((0.0, 0.0), r * 0.74 * k, r * k).moved(&Map::turn(way).then(Map::shift(at.0, at.1)));
    // Ringed, so that it's white on whatever's behind it.
    if r * s.k > 3.0 {
        s.fill(&disc((r + 1.7) / r), m, LOAM.light);
    }
    s.fill(&disc(1.0), m, MILK.light);
    if r * s.k > 4.0 {
        s.fill(&disc(0.44), m, MILK.shade);
    }
}

// --- The videos ---------------------------------------------------------------------------------------------------------------------------

/// Takes the green out of a picture, `much` of the way: where green leads both the others it's changed round with the red, all of it by a lead
/// of 40; what's black goes to loam, and what's white to milk.
fn weeded(s: &mut Stage, much: f32) {
    let k = (much.clamp(0.0, 1.0) * 128.0) as i16;
    if k == 0 {
        return;
    }
    const LOW: [u16; 3] = [26, 8, 20];
    const HIGH: [u16; 3] = [255, 247, 234];
    // So many at a time, each color by itself, with no sum of it past sixteen bits: that way they're done eight at once.
    const N: usize = 64;
    let to = |v: i16, i: usize| (LOW[i] + ((v.max(0) as u16).wrapping_mul(HIGH[i] - LOW[i]) >> 8)) as i16;
    for px in s.pixels_mut().as_chunks_mut::<4>().0.chunks_mut(N) {
        let (mut b, mut g, mut r) = ([0i16; N], [0i16; N], [0i16; N]);
        for (((p, b), g), r) in px.iter().zip(&mut b).zip(&mut g).zip(&mut r) {
            let v = u32::from_le_bytes(*p);
            (*b, *g, *r) = ((v & 255) as i16, (v >> 8 & 255) as i16, (v >> 16 & 255) as i16);
        }
        for ((b, g), r) in b.iter_mut().zip(&mut g).zip(&mut r) {
            let lead = ((*g - (*r).max(*b)).clamp(0, 40) * 205) >> 6;
            // Coral: as red as it was green, with half of what green's left.
            let half = (*r + *g) >> 1;
            let r1 = to(*r + ((((*g + 26).min(255) - *r) * lead) >> 7), 0);
            let g1 = to(*g + (((((half * 74) >> 7) + 22 - *g) * lead) >> 7), 1);
            let b1 = to(*b + (((((half * 62) >> 7) + 30 - *b) * lead) >> 7), 2);
            (*b, *g, *r) = (*b + (((b1 - *b) * k) >> 7), *g + (((g1 - *g) * k) >> 7), *r + (((r1 - *r) * k) >> 7));
        }
        for (((p, b), g), r) in px.iter_mut().zip(&b).zip(&g).zip(&r) {
            *p = (*b as u32 & 255 | (*g as u32 & 255) << 8 | (*r as u32 & 255) << 16 | 255 << 24).to_le_bytes();
        }
    }
}

/// What's been cut, `f` frames ago: it falls, turning about `about` as it goes, `spin` of 6 degrees a frame, and out to a side as far as it was
/// knocked.
fn falling(about: P, f: f32, spin: f32, knock: f32) -> Map {
    let f = f.max(0.0);
    let turn = spin * 6.0f32.to_radians() * f;
    Map::shift(-about.0, -about.1).then(Map::turn(turn)).then(Map::shift(about.0 + knock * f, about.1 + 3.0 * f * f))
}

/// One side of a flower that's shut, and of one that's open: along it, 0 to 1, and out from its middle.
fn trumpet() -> &'static [Vec<P>; 2] {
    static SIDES: OnceLock<[Vec<P>; 2]> = OnceLock::new();
    SIDES.get_or_init(|| {
        [
            "M0 0C.10 .05 .24 .13 .46 .15C.62 .15 .80 .11 .98 .03C.98 .02 .98 .01 .98 0C.9 0 .8 0 .7 0C.5 0 .2 0 0 0Z",
            "M0 0C.12 .05 .36 .05 .52 .17C.62 .25 .66 .42 .52 .60C.76 .56 .96 .36 .90 .15C.88 .08 .82 .05 .74 0C.6 0 .2 0 0 0Z",
        ]
        .map(|d| Path::svg(d).runs.into_iter().next().unwrap_or_default())
    })
}

/// A flower, from the side, as every flower here is: its stalk at `at`, `long` to its mouth, and how far it's opened.
fn flower(s: &mut Stage, at: P, turn: f32, long: f32, open: f32, dye: Dye, m: &Map) {
    if long * s.k < 1.5 {
        return;
    }
    let open = open.clamp(0.0, 1.0);
    let (sin, cos) = turn.sin_cos();
    let on = |x: f32, y: f32| (at.0 + (x * cos - y * sin) * long, at.1 + (x * sin + y * cos) * long);
    // Two of its petals are behind.
    for side in [-1.0f32, 1.0] {
        let back = Leaf { kind: Kind::Lance, at: on(0.48, side * 0.03), turn: turn + side * (0.06 + 0.34 * open), long: long * 0.68, wide: long * 0.36, bend: side * 0.7 * open, tilt: 0.0, dye: Dye { light: dye.shade, shade: dye.shade } };
        leaf(s, &back, m);
    }
    if !s.small() && open > 0.2 {
        for (y, x) in [(-0.12, 1.18), (0.03, 1.32), (0.17, 1.16)] {
            let end = on(lerp(0.8, x, open), y);
            s.fill(&Path::ribbon(&[on(0.5, 0.0), on(0.85, y * 0.3), end], |_| long * 0.028), m, MILK.light);
            s.fill(&Path::ellipse((0.0, 0.0), long * 0.055, long * 0.032).moved(&Map::turn(turn + 1.2).then(Map::shift(end.0, end.1))), m, if dye == APRICOT { RASPBERRY.light } else { APRICOT.light });
        }
    }
    let [shut, wide] = trumpet();
    for (side, c) in [(-1.0f32, if cos >= 0.0 { dye.light } else { dye.shade }), (1.0, if cos >= 0.0 { dye.shade } else { dye.light })] {
        s.fill(&Path::of(shut.iter().zip(wide).map(|(a, b)| on(lerp(a.0, b.0, open), side * lerp(a.1, b.1, open) + side * 0.012)).collect()), m, c);
    }
    // What it came out of.
    let cup = [(-0.05, 0.0), (0.0, -0.06), (0.10, -0.10), (0.27, -0.13), (0.20, -0.03), (0.32, 0.0), (0.20, 0.03), (0.27, 0.13), (0.10, 0.10), (0.0, 0.06)].map(|(x, y)| on(x, y));
    s.fill(&Path::of(cup.to_vec()), m, LOAM.light);
}

/// How far apart a vine's leaves are, and it grows one a beat; how far its sap gets in a beat; and how many beats it's left alone before
/// something's cut off it.
const NODE: f32 = 30.0;
const RUN: f32 = NODE * 8.0;
const PRUNED: f32 = 8.0;
/// How thick it gets, and how far behind its tip it's that.
const VINE: f32 = 12.0;
const THICK: f32 = (VINE - TIP) * THICKER;

/// What comes out of a vine at one place.
enum Bud {
    /// A leaf over its stem, or under it; and one behind it, if it's one of the big ones.
    Leaf { leaf: Leaf, behind: Option<Leaf>, over: bool },
    Flower { long: f32, dye: Dye },
    /// A shoot that was cut off before anybody looked.
    Stub { long: f32 },
}

struct Node {
    far: f32,
    at: P,
    way: f32,
    /// Which way what's on it goes.
    turn: f32,
    bud: Bud,
}

/// The vine round the videos: up the right from the channel's mark, along the top, and down the left.
struct Vine {
    seed: u32,
    track: Track,
    nodes: Vec<Node>,
    kind: Kind,
    /// What's done growing: so many places from its root on, and what's left of so many shoots.
    kept: Option<Kept>,
    grown: usize,
    stumps: u32,
}

/// A shoot off it that's gone too far into the picture.
struct Shoot {
    track: Track,
    leaves: Vec<(f32, Leaf)>,
}

/// How much of a shoot's left on the vine.
const STUMP: f32 = 17.0;

/// How a vine is at some moment: how far its tip's got, on past its end; how many frames a beat is; and where the sap in it is.
struct Now {
    beats: f32,
    beat: f32,
    tip: f32,
    sap: Vec<f32>,
    limp: f32,
}

impl Now {
    fn new(beats: f32, beat: f32, limp: f32) -> Now {
        let beats = beats.max(0.0);
        let tip = (beats.floor() + out(beats.fract() * 1.3)) * NODE;
        // A lump a beat.
        Now { beats, beat: beat / FRAME, tip, sap: (0..12).map(|i| (beats.fract() + i as f32) * RUN).filter(|d| *d < tip - 16.0).collect(), limp }
    }

    /// How many frames old what's at `far` is.
    fn age(&self, far: f32) -> f32 {
        (self.beats - (far + 8.0) / NODE) * self.beat
    }

    /// How much sap's going by, 0 to 1.
    fn fed(&self, far: f32) -> f32 {
        self.sap.iter().map(|a| 1.0 - ((far - a) / 50.0).abs()).fold(0.0, f32::max)
    }

    /// Which way something hangs that grew to go along `turn`.
    fn hung(&self, turn: f32) -> f32 {
        turn + ((FRAC_PI_2 - turn + PI).rem_euclid(TAU) - PI).clamp(-self.limp, self.limp)
    }
}

impl Vine {
    fn new(seed: u32) -> Vine {
        let (a, b) = (chance(seed, 900) * TAU, chance(seed, 901) * TAU);
        let track = Track::round(&[(624.0, 496.0), (621.0, 19.0), (19.0, 18.0), (18.0, 446.0)], 62.0, 4.0, |d| ((d / 44.0 + a).sin() * 6.0 + (d / 17.0 + b).sin() * 1.8) * (d / 60.0).min(1.0));
        let kind = [Kind::Heart, Kind::Lance, Kind::Lobed][(chance(seed, 902) * 3.0) as usize % 3];
        // The color its leaves are, the one they go for a stretch, and the one there's a single leaf of. None's white: that's for where it's cut.
        let [most, some, one] = [[FLAMINGO, RASPBERRY, ICE], [ICE, FLAMINGO, APRICOT], [APRICOT, FLAMINGO, ICE], [FLAMINGO, APRICOT, ICE]][(chance(seed, 903) * 4.0) as usize % 4];
        let blooms = if most == APRICOT || one == APRICOT { ICE } else { APRICOT };
        let n = ((track.long() - 22.0) / NODE) as usize;
        let nodes = (1..=n).map(|i| {
            let of = |what: u32| chance(seed ^ (i as u32).wrapping_mul(7919), what);
            let far = i as f32 * NODE - 8.0;
            let (at, way) = track.place(far);
            // In towards the picture, or out over its edge.
            let inward = i % 2 == 0;
            let side = if inward { -1.0 } else { 1.0 };
            // A big one, some little ones, and something cut; and what's round a corner has the room to be bigger.
            let corner = [(620.0, 20.0), (20.0, 20.0)].iter().map(|c| 1.0 - ((at.0 - c.0).hypot(at.1 - c.1) / 120.0).min(1.0)).fold(0.0, f32::max);
            let big = matches!(i % 8, 0 | 3);
            let (turn, bud) = if i % 16 == 14 {
                (way - 0.9, Bud::Flower { long: 46.0 + 6.0 * of(6), dye: blooms })
            } else if i % 8 == 4 {
                (way - 0.75, Bud::Stub { long: 21.0 + 5.0 * of(6) })
            } else {
                let turn = way + side * if big { 0.62 + 0.25 * of(3) } else { 0.75 + 0.5 * of(3) };
                let long = if big { 52.0 + 9.0 * of(1) + 14.0 * corner } else { 27.0 + 9.0 * of(1) + 14.0 * corner };
                let dye = if i % 16 == 11 { one } else if chance(seed ^ 77, i as u32 / 6) < 0.36 { some } else { most };
                let bend = side * (0.35 + 0.5 * of(4));
                let stalk = long * 0.18;
                let foot = (at.0 + turn.cos() * stalk, at.1 + turn.sin() * stalk);
                let leaf = Leaf { kind, at: foot, turn, long, wide: long * if kind == Kind::Lance { 0.60 } else { 0.76 }, bend, tilt: (of(7) - 0.5) * 1.3, dye };
                let behind = big.then(|| Leaf { kind: Kind::Lance, at, turn: way + side * (1.35 + 0.5 * of(5)), long: long * 0.86, wide: long * 0.42, bend: -bend * 0.6, tilt: 0.0, dye: LOAM });
                (turn, Bud::Leaf { leaf, behind, over: inward })
            };
            Node { far, at, way, turn, bud }
        }).collect();
        Vine { seed, track, nodes, kind, kept: None, grown: 0, stumps: 0 }
    }

    /// The shoot that's cut at the end of its `turn`th time of being left alone, if it's got one by then; and which place it's at.
    fn shoot(&self, turn: u32) -> Option<(usize, Shoot)> {
        let of = |what: u32| chance(self.seed ^ turn.wrapping_mul(104_729), what);
        // Somewhere it's had since before then, on the inside of it, and away from the mark.
        let had = ((turn as f32 * PRUNED) as usize).min(self.nodes.len());
        let i = (8 + (of(20) * had.saturating_sub(10) as f32) as usize) | 1;
        let node = self.nodes.get(i).filter(|_| i < had)?;
        let way = node.way - 0.95;
        let bend = 0.9 + 0.7 * of(21);
        let long = 78.0 + 34.0 * of(22);
        let line: Vec<P> = (0..=12).scan(node.at, |at, i| {
            let here = *at;
            let a = way + bend * i as f32 / 12.0;
            *at = (at.0 + a.cos() * long / 12.0, at.1 + a.sin() * long / 12.0);
            Some(here)
        }).collect();
        let track = Track::along(&line, 4.0, |_| 0.0);
        let dye = [FLAMINGO, APRICOT, ICE][(of(23) * 3.0) as usize % 3];
        let leaves = (0..5).map(|n| {
            let far = track.long() * (0.32 + n as f32 * 0.163);
            let (at, way) = track.place(far);
            let side = if n % 2 == 0 { -1.0 } else { 1.0 };
            let long = 32.0 - n as f32 * 2.0;
            (far, Leaf { kind: self.kind, at, turn: way + side * 0.8, long, wide: long * 0.7, bend: side * 0.6, tilt: side * 0.4, dye })
        }).collect();
        Some((i, Shoot { track, leaves }))
    }

    /// It, `beats` after it began, a beat being `beat` seconds; `limp` is how far its leaves hang, in radians; and once it's been cut up,
    /// `gone` frames ago, it's in four pieces, on their way down.
    fn lay(&mut self, s: &mut Stage, beats: f32, beat: f32, limp: f32, gone: f32) {
        let now = Now::new(beats, beat, limp);
        if limp > 0.0 {
            return self.piece(s, &now, (0.0, f32::MAX), &Map::ID);
        }
        if gone <= 0.0 {
            return self.stand(s, &now);
        }
        let each = self.track.long() / 4.0;
        for i in 0..4 {
            let (from, to) = (i as f32 * each, (i + 1) as f32 * each);
            let f = gone - 1.0 - i as f32 * 0.7;
            if f < 18.0 {
                self.piece(s, &now, (from, to), &falling(self.track.place((from + to) / 2.0).0, f, [0.12, -0.2, 0.16, -0.14][i], [0.8, -0.6, 0.5, -0.8][i]));
            }
        }
    }

    /// All of it, where it grew: what's done growing is kept, and only what isn't, and what the sap's going by, is drawn.
    fn stand(&mut self, s: &mut Stage, now: &Now) {
        // As thick as it'll be, and its leaf open.
        let done = |n: &Node| n.far + NODE + THICK < now.tip && now.age(n.far) > 20.0;
        let done = self.nodes.iter().take_while(|n| done(n)).count();
        let turn = (now.beats / PRUNED) as u32;
        let mut kept = self.kept.take().filter(|k| k.fits(s)).unwrap_or_else(|| {
            (self.grown, self.stumps) = (0, 0);
            Kept::new(s)
        });
        if done < self.grown || turn < self.stumps {
            kept.clear();
            (self.grown, self.stumps) = (0, 0);
        }
        // Not too many of them a picture, if there are some to catch up with: what isn't kept yet is drawn.
        let to = done.min(self.grown + 6);
        if to > self.grown {
            kept.draw(|on| (self.grown..to).for_each(|i| self.unit(on, i, now, (0.0, f32::MAX), true, &Map::ID)));
            self.grown = to;
        }
        while self.stumps < turn && (now.beats - (self.stumps + 1) as f32 * PRUNED) * now.beat > 16.0 {
            if let Some((i, shoot)) = self.shoot(self.stumps) {
                if i >= self.grown {
                    break;
                }
                kept.draw(|on| self.stump(on, &shoot, &Map::ID));
            }
            self.stumps += 1;
        }
        kept.lay(s);
        self.kept = Some(kept);
        for i in self.grown..self.nodes.len() {
            self.unit(s, i, now, (0.0, f32::MAX), false, &Map::ID);
        }
        // Where there's sap going by it's as thick again as it's got the room to be, and what's beside it fills out.
        let end = self.nodes.get(self.grown).map_or(self.track.long(), |n| n.far - 3.0);
        for sap in now.sap.iter().filter(|a| **a < end) {
            let by = || self.nodes.iter().take(self.grown).filter(|n| (n.far - sap).abs() < 50.0);
            by().for_each(|n| Vine::leaf(s, n, now, false, &Map::ID));
            Stem { track: &self.track, from: (sap - LUMP).max(0.0), to: (sap + LUMP).min(end), tip: now.tip, most: VINE, dye: RASPBERRY, sap: std::slice::from_ref(sap) }.lay(s, &Map::ID);
            by().for_each(|n| Vine::leaf(s, n, now, true, &Map::ID));
        }
        // What's gone too far into the picture, until it's cut.
        for n in self.stumps..=turn {
            self.pruned(s, now, n, (0.0, f32::MAX), &Map::ID);
        }
        if now.tip >= self.track.long() {
            let (p, way) = self.track.place(self.track.long());
            cut_end(s, p, 8.0, way, &Map::ID);
        }
    }

    /// The leaf at a place, if that's what there is there and it's `over` the stem.
    fn leaf(s: &mut Stage, n: &Node, now: &Now, top: bool, m: &Map) {
        if let Bud::Leaf { leaf: l, over, .. } = &n.bud
            && *over == top
        {
            let fed = now.fed(n.far).max(0.0);
            let l = l.at_age(now.age(n.far));
            let l = Leaf { turn: now.hung(l.turn), long: l.long * (1.0 + 0.10 * fed), wide: l.wide * (1.0 + 0.22 * fed), ..l };
            if !s.small() {
                s.fill(&Path::ribbon(&[n.at, l.at], |_| 3.0), m, RASPBERRY.shade);
            }
            leaf(s, &l, m);
        }
    }

    /// What there is at one place along it, and its stem from there to the next; `still`, there's no sap in it.
    fn unit(&self, s: &mut Stage, i: usize, now: &Now, (first, end): (f32, f32), still: bool, m: &Map) {
        let Some(n) = self.nodes.get(i) else { return };
        let from = if i == 0 { 0.0 } else { n.far - 3.0 };
        let to = (n.far + NODE + 3.0).min(self.track.long()).min(now.tip).min(end);
        if from >= now.tip || to <= from {
            return;
        }
        let quiet;
        let now = if still {
            quiet = Now { sap: Vec::new(), ..*now };
            &quiet
        } else {
            now
        };
        let f = now.age(n.far);
        if let Bud::Leaf { behind: Some(l), .. } = &n.bud {
            leaf(s, &Leaf { turn: now.hung(l.turn), ..l.at_age(f - 4.0) }, m);
        }
        Vine::leaf(s, n, now, false, m);
        Stem { track: &self.track, from: from.max(first), to, tip: now.tip, most: VINE, dye: RASPBERRY, sap: &now.sap }.lay(s, m);
        let turn = now.hung(n.turn);
        let on = |far: f32| (n.at.0 + turn.cos() * far, n.at.1 + turn.sin() * far);
        match n.bud {
            Bud::Leaf { .. } => Vine::leaf(s, n, now, true, m),
            Bud::Flower { long, dye } if f > 0.0 => {
                s.fill(&Path::ribbon(&[n.at, on(12.0)], |_| 4.5), m, RASPBERRY.shade);
                flower(s, on(11.0), turn, long * out(f / 12.0), 0.35 + 0.45 * smooth((f - 8.0) / 9.0) * if now.limp > 0.0 { 0.2 } else { 1.0 }, dye, m);
            }
            Bud::Stub { long: whole } if f > 0.0 => {
                let long = whole * out(f / 6.0);
                let wide = 12.5 * long / whole.max(1.0);
                s.fill(&Path::ribbon(&[n.at, on(long)], |_| wide), m, RASPBERRY.light);
                s.fill(&Path::ribbon(&[on(3.0), on(long)], |_| wide).moved(&Map::shift(-turn.sin() * wide * 0.32, turn.cos() * wide * 0.32).then(Map::ID)), m, RASPBERRY.shade);
                cut_end(s, on(long), wide * 1.2, turn, m);
            }
            _ => {}
        }
    }

    /// What's left of a shoot.
    fn stump(&self, s: &mut Stage, shoot: &Shoot, m: &Map) {
        Stem { track: &shoot.track, from: 0.0, to: STUMP, tip: 99.0, most: 6.5, dye: RASPBERRY, sap: &[] }.lay(s, m);
        let (at, way) = shoot.track.place(STUMP);
        cut_end(s, at, 11.0, way, m);
    }

    /// The `n`th shoot, growing and then cut, if it's between two places along the vine.
    fn pruned(&self, s: &mut Stage, now: &Now, n: u32, (first, end): (f32, f32), m: &Map) {
        let Some((i, shoot)) = self.shoot(n) else { return };
        if self.nodes.get(i).is_none_or(|n| !(first..end).contains(&n.far)) {
            return;
        }
        let since = now.beats - n as f32 * PRUNED;
        // It's cut on the last beat of its eight, a frame after it.
        let cut = (since - PRUNED + 1.0) * now.beat;
        let whole = shoot.track.long();
        if cut < 0.0 {
            let to = (0.14 * since.floor() + 0.14 * out(since.fract() * 1.3)).min(1.0) * whole;
            return self.sprout(s, &shoot, 0.0, to, |far| (since - far / whole / 0.14) * now.beat, m);
        }
        self.stump(s, &shoot, m);
        if cut < 16.0 {
            let m = &falling(shoot.track.place(whole * 0.5).0, cut, if n % 2 == 0 { 0.8 } else { -0.8 }, 0.0).then(*m);
            self.sprout(s, &shoot, STUMP + 2.0, whole, |_| 99.0, m);
            let (at, way) = shoot.track.place(STUMP + 2.0);
            cut_end(s, at, 11.0, way, m);
        }
    }

    /// As much of it as is between two places along it, put by `m`.
    fn piece(&self, s: &mut Stage, now: &Now, (first, end): (f32, f32), m: &Map) {
        for i in 0..self.nodes.len() {
            if self.nodes.get(i).is_some_and(|n| (first - NODE..end).contains(&n.far)) {
                self.unit(s, i, now, (first, end), true, m);
            }
        }
        let turn = (now.beats / PRUNED) as u32;
        for n in turn.saturating_sub(12)..=turn {
            self.pruned(s, now, n, (first, end), m);
        }
        // Where it's been cut it's white: its far end always has been.
        for at in [first, end.min(self.track.long())] {
            if at > 0.0 && now.tip >= at {
                let (p, way) = self.track.place(at);
                cut_end(s, p, if at < self.track.long() { VINE * 1.1 } else { 8.0 }, way, m);
            }
        }
    }

    /// A shoot between `from` and `to` of it, each leaf as old as `age` says for how far along it is.
    fn sprout(&self, s: &mut Stage, shoot: &Shoot, from: f32, to: f32, age: impl Fn(f32) -> f32, m: &Map) {
        Stem { track: &shoot.track, from, to, tip: to, most: 6.5, dye: RASPBERRY, sap: &[] }.lay(s, m);
        for (far, l) in &shoot.leaves {
            if *far < to {
                leaf(s, &l.at_age(age(*far)), m);
            }
        }
    }
}

// --- What's cut, and what with -------------------------------------------------------------------------------------------------------------

/// Another stage the size of this one, with something drawn on it.
fn picture_of(s: &Stage, draw: impl FnOnce(&mut Stage)) -> Stage {
    let mut on = Stage::new(s.w, s.h);
    draw(&mut on);
    on
}

/// A picture of a part of the stage, made once and kept, to be cut up: its left, its top, and how wide and tall it is.
fn cutting(s: &Stage, [x, y, w, h]: [f32; 4], draw: impl FnOnce(&mut Stage)) -> Sheet {
    let on = picture_of(s, draw);
    let (x, y, wide, px) = ((x * s.k) as usize, (y * s.k) as usize, s.w, on.pixels().as_chunks::<4>().0);
    Sheet::new((w * s.k) as usize, (h * s.k) as usize, |i, j| px.get((y + j) * wide + x + i).map_or(([0; 3], 0.0), |p| ([p[2], p[1], p[0]], 1.0)))
}

/// As much of a picture the size of the stage as is on the near side of each of `lines` (a place on each, and the way that's past it), where it
/// is.
fn still(s: &mut Stage, lines: &[(P, P)], picture: &[u8]) {
    let (row, k, wide) = (s.w * 4, s.k, s.wide());
    if picture.len() != s.pixels().len() {
        return;
    }
    for (y, (to, from)) in s.pixels_mut().chunks_exact_mut(row).zip(picture.chunks_exact(row)).enumerate() {
        let v = (y as f32 + 0.5) / k;
        // How many pixels past each line a place in this row is.
        let past = |x: f32, (at, n): &(P, P)| ((x - at.0) * n.0 + (v - at.1) * n.1) * k;
        let ends = |l: &(P, P)| (past(0.0, l).min(past(wide, l)), past(0.0, l).max(past(wide, l)));
        if lines.iter().any(|l| ends(l).0 > 0.5) {
            continue;
        }
        if lines.iter().all(|l| ends(l).1 < -0.5) {
            to.copy_from_slice(from);
            continue;
        }
        for (x, (p, q)) in to.as_chunks_mut::<4>().0.iter_mut().zip(from.as_chunks::<4>().0).enumerate() {
            let much = lines.iter().map(|l| (0.5 - past((x as f32 + 0.5) / k, l)).clamp(0.0, 1.0)).fold(1.0, f32::min);
            if much > 0.0 {
                *p = std::array::from_fn(|i| lerp(f32::from(p[i]), f32::from(q[i]), much) as u8);
            }
        }
    }
}

/// The color that's at (`x`, `y`) on `s`, in units, and which of its pixels that is.
fn seen(s: &Stage, x: f32, y: f32) -> (Rgb, usize) {
    let at = (y * s.k).max(0.0) as usize * s.w + ((x * s.k).max(0.0) as usize).min(s.w.saturating_sub(1));
    (s.pixels().as_chunks::<4>().0.get(at).map_or([0; 3], |p| [p[2], p[1], p[0]]), at)
}

/// What an ident needs is made ahead, one thing a picture; or as many as it's late for. `made` of `last` are, and that's how many are then.
/// `due` says when each is wanted, and how long before that there's no hurry with it.
fn ahead(mut made: usize, last: usize, time: f32, due: impl Fn(usize) -> (f32, f32), mut make: impl FnMut(usize)) -> usize {
    while made < last && time > due(made).0 - due(made).1 {
        make(made);
        made += 1;
        if time + FRAME < due(made).0 {
            break;
        }
    }
    made
}

/// How much of each of the stage's pixels `path` covers, 0 to 1.
fn covered(s: &Stage, path: &Path) -> Vec<f32> {
    let mut on = Stage::new(s.w, s.h);
    on.fill(path, &Map::ID, [255; 3]);
    on.pixels().as_chunks::<4>().0.iter().map(|p| f32::from(p[0]) / 255.0).collect()
}

/// `path` as something grown would have it: no corners, and nothing quite straight. `step` is how finely it's gone round, and `soft` how many
/// times each place is moved in between its neighbors.
fn ripened(path: &Path, step: f32, soft: usize, who: u32, lumps: f32) -> Path {
    let runs = path.runs.iter().map(|run| {
        let closed: Vec<P> = run.iter().copied().chain(run.first().copied()).collect();
        let mut at = Track::along(&closed, step, |_| 0.0).at;
        let n = at.len();
        if n < 4 {
            return run.clone();
        }
        for _ in 0..soft {
            at = (0..n).map(|i| {
                let (a, b, c) = (at[(i + n - 1) % n], at[i], at[(i + 1) % n]);
                ((a.0 + b.0 * 2.0 + c.0) / 4.0, (a.1 + b.1 * 2.0 + c.1) / 4.0)
            }).collect();
        }
        // Out a little everywhere, as it was in before that, and by a lump here and there.
        (0..n).map(|i| {
            let (a, b, c) = (at[(i + n - 1) % n], at[i], at[(i + 1) % n]);
            let (dx, dy) = (c.0 - a.0, c.1 - a.1);
            let l = dx.hypot(dy).max(1e-6);
            let out = lumps * (0.6 + (i as f32 * step * 0.045 + who as f32).sin() * 0.5 + (i as f32 * step * 0.11 + who as f32 * 2.1).sin() * 0.3);
            (b.0 + dy / l * out, b.1 - dx / l * out)
        }).collect()
    });
    Path { runs: runs.collect() }
}

/// `path`, which has no corners, `by` units bigger all round.
fn swollen(path: &Path, by: f32) -> Path {
    // Which way round it goes says which side's out.
    let area = |run: &Vec<P>| run.iter().zip(run.iter().cycle().skip(1)).map(|(a, b)| a.0 * b.1 - b.0 * a.1).sum::<f32>();
    let by = by * path.runs.iter().map(area).fold(0.0f32, |most, a| if a.abs() > most.abs() { a } else { most }).signum();
    let runs = path.runs.iter().map(|run| {
        let n = run.len();
        (0..n).map(|i| {
            let (a, b, c) = (run[(i + n - 1) % n], run[i], run[(i + 1) % n]);
            let (dx, dy) = (c.0 - a.0, c.1 - a.1);
            let l = dx.hypot(dy).max(1e-6);
            (b.0 + dy / l * by, b.1 - dx / l * by)
        }).collect()
    });
    Path { runs: runs.collect() }
}

/// As much of `path` as is on the near side of a line through `at`: where it's less than 0 along `n`.
fn before(path: &Path, at: P, n: P) -> Path {
    let off = |p: P| (p.0 - at.0) * n.0 + (p.1 - at.1) * n.1;
    let runs = path.runs.iter().map(|run| {
        let mut out = Vec::with_capacity(run.len() + 4);
        for (a, b) in run.iter().zip(run.iter().cycle().skip(1)) {
            let (da, db) = (off(*a), off(*b));
            if da <= 0.0 {
                out.push(*a);
            }
            if da * db < 0.0 {
                let k = da / (da - db);
                out.push((lerp(a.0, b.0, k), lerp(a.1, b.1, k)));
            }
        }
        out
    });
    Path { runs: runs.filter(|r| r.len() > 2).collect() }
}

/// Whether a place is in `path`.
fn inside(path: &Path, p: P) -> bool {
    let round: i32 = path.runs.iter().flat_map(|run| run.iter().zip(run.iter().cycle().skip(1))).map(|(a, b)| {
        if (a.1 <= p.1) == (b.1 <= p.1) || a.0 + (p.1 - a.1) / (b.1 - a.1) * (b.0 - a.0) < p.0 { 0 } else if b.1 > a.1 { 1 } else { -1 }
    }).sum();
    round != 0
}

/// How much later than `due` (seconds from the cut) what's to open then opens, for it to be on the beat: four frames either way at most.
fn on_beat(air: &Air, t: f32, due: f32) -> f32 {
    let beat = air.beat.max(0.1);
    let then = air.cue.far + (due - t) / beat;
    ((then.round() - then) * beat).clamp(-4.0 * FRAME, 4.0 * FRAME)
}

/// `path` and what's just round it, `by` units wide: laid down white under what's been cut out, that's its cut edge.
fn rim(path: &Path, by: f32) -> Path {
    let d = by * 0.71;
    [(by, 0.0), (d, d), (0.0, by), (-d, d), (-by, 0.0), (-d, -d), (0.0, -by), (d, -d)].iter().fold(Path::default(), |all, (x, y)| all.and(path.moved(&Map::shift(*x, *y))))
}

/// `path` with `hole` out of it: both go the same way round.
fn less(mut path: Path, hole: &Path) -> Path {
    path.runs.extend(hole.runs.iter().map(|r| r.iter().rev().copied().collect()));
    path
}

/// Her shears, their screw put by `at` for each moment, pointing left as they're drawn, and `open` (radians) between their blades. They're
/// steel, so they may slide.
fn shears(s: &mut Stage, t: f32, at: impl Fn(f32) -> Map, open: impl Fn(f32) -> f32) {
    static PARTS: OnceLock<[Path; 7]> = OnceLock::new();
    let [edge, back, neck, grip, dark, cap, line] = PARTS.get_or_init(|| {
        [
            // The blade's edge, which is ground, and its back.
            "M14 5C-60 9 -160 8 -236 0C-160 -3 -60 -4 14 -3Z",
            "M14 -5C-60 -6 -160 -5 -236 -2C-190 -16 -90 -27 10 -17Z",
            "M4 -15C40 -17 62 -9 86 1L83 9C58 3 34 0 6 6Z",
            "M80 -2C110 6 150 12 188 14C196 15 196 20 188 21C148 21 108 15 78 8Z",
            "M78 9C108 16 148 22 188 22C196 22 196 28 187 29C146 29 106 22 76 13Z",
            "M182 11C196 11 203 15 203 21C203 28 196 31 181 31Z",
            "M14 5C-60 9 -160 8 -236 0C-160 6 -60 6.6 14 2.6Z",
        ]
        .map(Path::svg)
    });
    for side in [1.0f32, -1.0] {
        let m = |t: f32| Map::scale(1.0, side).then(Map::turn(side * open(t) / 2.0)).then(at(t));
        let (near, far) = if side > 0.0 { (ICE.light, ICE.shade) } else { (MILK.light, ICE.light) };
        s.moving(neck, t, m, ICE.shade);
        s.moving(grip, t, m, if side > 0.0 { APRICOT.shade } else { APRICOT.light });
        s.moving(dark, t, m, if side > 0.0 { APRICOT.light } else { APRICOT.shade });
        s.moving(cap, t, m, LOAM.shade);
        s.moving(edge, t, m, near);
        s.moving(back, t, m, far);
        // Where they meet.
        s.moving(line, t, m, LOAM.shade);
    }
    s.moving(&Path::circle((0.0, 0.0), 11.0), t, &at, LOAM.shade);
    s.moving(&Path::circle((-1.0, -1.0), 5.0), t, &at, MILK.light);
}

// --- Hedge --------------------------------------------------------------------------------------------------------------------------------

/// It grows shut over the picture, and it's clipped to the channel's name.
struct Hedge {
    seed: u32,
    stems: Vec<Track>,
    /// Its leaves in the order they come: which frame each begins on, it, and how light it is where it is, 0 to 2.
    leaves: Vec<(f32, Leaf, usize)>,
    blooms: Vec<(P, f32, f32)>,
    /// Its leaves that are done growing, and how many of them that is; and once they all are, what that looks like.
    kept: Option<Kept>,
    grown: usize,
    leafy: Vec<u8>,
    /// What it is once it's shut, all of it and then in thirds to be cut down; and the name in it, which is as light as a hedge is further in.
    shut: Vec<u8>,
    thirds: Vec<Sheet>,
    fresh: Option<Sheet>,
    /// The two cuts across it: a place on each, and which way's down from it.
    lines: [(P, P); 2],
    /// Where a stem's cut through by those, and which way it went; and by the name's outline.
    ends: Vec<(P, f32)>,
    trimmed: Vec<(P, f32)>,
}

/// The name in it: where its first capital's corner is, and how tall they are; and what there is of the picture that has it all.
const TOPIARY: (P, f32) = ((142.0, 104.0), 160.0);
const FRESH: [f32; 4] = [136.0, 98.0, 368.0, 230.0];
/// What a leaf goes from the shade to the light, and as many again further in.
const DEEP: Dye = Dye { light: RASPBERRY.shade, shade: [96, 12, 52] };
const BLUSH: Dye = Dye { light: [255, 158, 184], shade: FLAMINGO.light };
/// How many frames its stems take to be across, and a leaf to be done.
const ACROSS: f32 = 18.0;
const OPEN: f32 = 12.0;
/// How far down each third of it's to be found, and how tall: they overlap, as it isn't cut level.
const THIRDS: [(f32, f32); 3] = [(0.0, 228.0), (146.0, 196.0), (258.0, 222.0)];

impl Hedge {
    fn name() -> Map {
        put(TOPIARY.0.0, TOPIARY.0.1, TOPIARY.1, 0.0)
    }

    fn new(seed: u32) -> Hedge {
        let of = |i: u32, what: u32| chance(seed ^ i.wrapping_mul(6151), what);
        let kind = [Kind::Heart, Kind::Lance, Kind::Lobed][(of(0, 1) * 3.0) as usize % 3];
        let across = of(0, 2) < 0.4;
        // Six of them, each back and forth over its own sixth of the picture: up out of the ground, or in from its sides.
        let stems: Vec<Track> = (0..6u32).map(|i| {
            let (long, band) = if across { (640.0, 80.0) } else { (480.0, 640.0 / 6.0) };
            let mid = (i as f32 + 0.5) * band;
            let n = if across { 8 } else { 6 };
            let line: Vec<P> = (0..=n + 1).map(|k| {
                let far = (k as f32 - 0.6) / n as f32 * long;
                let off = mid + band * 0.38 * if k % 2 == 0 { 1.0 } else { -1.0 } * (0.75 + 0.5 * of(i * 16 + k as u32, 3));
                if !across { (off, long - far) } else if i % 2 == 0 { (far, off) } else { (long - far, off) }
            }).collect();
            Track::round(&line, 26.0, 4.0, |_| 0.0)
        }).collect();
        // Its leaves hang, a row over the row under it, each off whichever stem's nearest and as soon as that's got there. It's lighter where the
        // light gets to it, which is in patches.
        let (rows, across_it, tall) = (9usize, 9usize, 68.0f32);
        let mut leaves = Vec::new();
        for i in 0..rows * across_it {
            let (x, y) = (i % across_it, i / across_it);
            let who = i as u32;
            let at = ((x as f32 + if y % 2 == 0 { 0.0 } else { 0.5 }) * 78.0 + 18.0 * (of(who, 3) - 0.5), y as f32 * tall - 64.0 + 20.0 * (of(who, 4) - 0.5));
            let side = if of(who, 5) < 0.5 { 1.0 } else { -1.0 };
            let long = 104.0 + 26.0 * of(who, 6);
            let wide = long * match kind { Kind::Lance => 0.78, Kind::Lobed => 0.92, _ => 0.84 };
            let day = cloud(at.0 + of(0, 9) * 300.0, at.1 + of(0, 8) * 300.0, 1100.0) + 0.42 * (of(who, 7) - 0.5) + 0.16 * (0.4 - at.1 / TALL);
            let l = Leaf { kind, at, turn: FRAC_PI_2 - side * (0.15 + 0.6 * of(who, 8)), long, wide, bend: side * 0.25 * of(who, 9), tilt: (of(who, 10) - 0.5) * 0.7, dye: RASPBERRY };
            let near = |t: &Track| t.at.iter().enumerate().step_by(4).map(|(n, p)| ((p.0 - at.0).powi(2) + (p.1 - at.1 - 24.0).powi(2), n as f32 / t.at.len().max(1) as f32)).fold((f32::MAX, 0.0), |a, b| if b.0 < a.0 { b } else { a });
            let gone = stems.iter().map(near).fold((f32::MAX, 0.0), |a, b| if b.0 < a.0 { b } else { a }).1;
            leaves.push((gone * ACROSS, l, if day < 0.37 { 0 } else if day < 0.55 { 1 } else { 2 }));
        }
        leaves.sort_by(|a, b| a.0.total_cmp(&b.0));
        let blooms = (0..7u32).map(|i| {
            let (x, y) = ([90.0, 318.0, 556.0, 196.0, 452.0, 72.0, 566.0][i as usize], [70.0, 52.0, 96.0, 392.0, 414.0, 268.0, 300.0][i as usize]);
            ((x + 50.0 * (of(i, 10) - 0.5), y + 40.0 * (of(i, 11) - 0.5)), of(i, 12) * TAU, 60.0 + 16.0 * of(i, 13))
        }).collect();
        let tilt = |n: u32| (of(n, 14) - 0.5) * 0.2;
        let lines = [(186.0, tilt(1)), (300.0, tilt(2))].map(|(y, a)| ((320.0, y), (-a.sin(), a.cos())));
        let name = look::logo().all.moved(&Hedge::name());
        let (mut ends, mut trimmed) = (Vec::new(), Vec::new());
        for two in stems.iter().flat_map(|t| t.at.windows(2)) {
            let (a, b) = (two[0], two[1]);
            let way = (b.1 - a.1).atan2(b.0 - a.0);
            for (at, n) in &lines {
                let off = |p: P| (p.0 - at.0) * n.0 + (p.1 - at.1) * n.1;
                if off(a) * off(b) < 0.0 {
                    ends.push((a, way));
                }
            }
            if inside(&name, a) != inside(&name, b) {
                trimmed.push((a, way));
            }
        }
        Hedge { seed, stems, leaves, blooms, kept: None, grown: 0, leafy: Vec::new(), shut: Vec::new(), thirds: Vec::new(), fresh: None, lines, ends, trimmed }
    }

    /// One of its leaves, `f` frames old, and what it keeps the light off; `fresh`, it's as they are further in.
    fn leaf(s: &mut Stage, l: &Leaf, light: usize, f: f32, fresh: bool) {
        let dye = if fresh { [FLAMINGO, FLAMINGO, BLUSH] } else { [DEEP, RASPBERRY, FLAMINGO] }[light.min(2)];
        let l = Leaf { dye, ..l.at_age(f) };
        if l.long * s.k < 0.8 || l.wide * s.k < 0.5 {
            return;
        }
        s.fill(&l.whole(), &Map::shift(5.0, 8.0), if fresh { RASPBERRY.shade } else { LOAM.shade });
        leaf(s, &l, &Map::ID);
    }

    /// Its stems, `f` frames after they began.
    fn shoot(&self, s: &mut Stage, f: f32) {
        for track in &self.stems {
            let to = track.long() * (f / ACROSS).clamp(0.0, 1.0);
            Stem { track, from: 0.0, to, tip: to, most: 10.0, dye: MILK, sap: &[] }.lay(s, &Map::ID);
        }
    }

    /// And its flowers, `open` frames after they did.
    fn bloom(&self, s: &mut Stage, open: f32) {
        for (i, (at, turn, long)) in self.blooms.iter().enumerate() {
            let f = open - (i * 5 % 7) as f32 * 0.8;
            if f > -7.0 {
                flower(s, *at, *turn, long * out((f + 7.0) / 7.0), smooth(f / 8.0), ICE, &Map::ID);
            }
        }
    }

    /// All its leaves, as they are once they've grown.
    fn whole(&mut self, s: &Stage) {
        if self.leafy.len() != s.pixels().len() {
            self.leafy = picture_of(s, |on| {
                on.ground(LOAM.shade);
                self.shoot(on, 60.0);
                match &mut self.kept {
                    Some(kept) if self.grown == self.leaves.len() => kept.lay(on),
                    _ => self.leaves.iter().for_each(|(_, l, light)| Hedge::leaf(on, l, *light, 60.0, false)),
                }
            }).pixels().to_vec();
            self.kept = None;
        }
    }

    fn lay(&mut self, s: &mut Stage, t: f32, air: &Air) {
        let time = t + 1.1;
        let f = time / FRAME;
        let snips = [1.5, 1.7, 1.9];
        let first = snips[0] + FRAME;
        // Once they've grown, its leaves are a picture, for its flowers to open on. What it's to be cut up into's made while they do, one thing a
        // picture.
        if f >= ACROSS + OPEN {
            let enough = s.pixels().len();
            loop {
                if self.leafy.len() != enough {
                    self.whole(s);
                } else if self.fresh.is_none() {
                    self.fresh = Some(cutting(s, FRESH, |on| {
                        on.ground(RASPBERRY.shade);
                        let [x, y, w, h] = FRESH;
                        let near = |l: &Leaf| (x - 140.0..x + w + 140.0).contains(&l.at.0) && (y - 140.0..y + h + 20.0).contains(&l.at.1);
                        self.leaves.iter().filter(|(_, l, _)| near(l)).for_each(|(_, l, light)| Hedge::leaf(on, l, *light, 60.0, true));
                    }));
                } else if self.shut.len() != enough {
                    self.shut = picture_of(s, |on| {
                        on.pixels_mut().copy_from_slice(&self.leafy);
                        self.bloom(on, 60.0);
                    }).pixels().to_vec();
                } else if let Some((y, h)) = THIRDS.get(self.thirds.len()) {
                    self.thirds.push(cutting(s, [0.0, *y, 640.0, *h], |on| on.pixels_mut().copy_from_slice(&self.shut)));
                } else {
                    break;
                }
                if time < first {
                    break;
                }
            }
        }
        if time < first {
            // Its flowers open on the beat, or as near it as they may.
            let late = on_beat(air, t, 1.0 - 1.1);
            if self.leafy.len() == s.pixels().len() && f >= ACROSS + OPEN {
                s.pixels_mut().copy_from_slice(&self.leafy);
            } else {
                if t >= -0.37 {
                    s.ground(LOAM.shade);
                }
                self.grow(s, f);
            }
            self.bloom(s, (time - 1.0 - late) / FRAME);
        } else {
            self.fall(s, time, snips);
        }
        self.clip(s, time, snips);
    }

    /// Its stems and its leaves, `f` frames after they began.
    fn grow(&mut self, s: &mut Stage, f: f32) {
        self.shoot(s, f);
        let done = self.leaves.iter().take_while(|(from, ..)| f - from > OPEN).count();
        let mut kept = self.kept.take().filter(|k| k.fits(s) && done >= self.grown).unwrap_or_else(|| {
            self.grown = 0;
            Kept::new(s)
        });
        // What isn't kept yet is drawn, so there's no hurry if there are a lot of them.
        let to = done.min(self.grown + 16);
        if let Some(more) = self.leaves.get(self.grown..to).filter(|m| !m.is_empty()) {
            kept.draw(|on| more.iter().for_each(|(_, l, light)| Hedge::leaf(on, l, *light, 60.0, false)));
            self.grown = to;
        }
        kept.lay(s);
        self.kept = Some(kept);
        for (from, l, light) in self.leaves.iter().skip(self.grown) {
            Hedge::leaf(s, l, *light, f - from, false);
        }
    }

    /// The three parts there are to it, in the order they're cut down.
    fn order(&self) -> [usize; 3] {
        [[2, 0, 1], [0, 2, 1], [2, 1, 0], [0, 1, 2]][(chance(self.seed, 40) * 4.0) as usize % 4]
    }

    /// Which letter doesn't do as it's told; where on it the leaf comes, which way that grows, and which way the shears point to get at it.
    fn stray(&self) -> (usize, P, f32, f32) {
        let i = (chance(self.seed, 41) * 3.0) as usize % 3;
        let (at, way, from) = [((0.0, 0.62), -2.5, -FRAC_PI_2), ((1.0, 0.0), -1.9, 0.0), ((2.22, 0.42), -0.6, -FRAC_PI_2)][i];
        (i, Hedge::name().at(at), way, from)
    }

    /// What's been cut down and what's left, from the first cut on.
    fn fall(&self, s: &mut Stage, time: f32, snips: [f32; 3]) {
        let Some(fresh) = &self.fresh else { return };
        let letters = &look::logo().letters;
        let name = look::logo().all.moved(&Hedge::name());
        let [first, second] = self.lines;
        let up = |(at, n): (P, P)| (at, (-n.0, -n.1));
        let part = |path: &Path, i: usize| match i {
            0 => before(path, first.0, first.1),
            1 => before(&before(path, up(first).0, up(first).1), second.0, second.1),
            _ => before(path, up(second).0, up(second).1),
        };
        // The name, clipped: its letters on their trunks, till those are cut through.
        let felled = (time - FELLED) / FRAME - 1.0;
        let feet: [&[f32]; 3] = [&[0.15], &[1.01, 1.50], &[2.07]];
        for (i, letter) in letters.iter().enumerate() {
            let m = if felled > 0.0 { falling(Hedge::name().at((0.4 + i as f32 * 0.8, 0.6)), felled - i as f32 * 1.4, [-0.42, 0.18, 0.5][i], [-2.0, 0.4, 2.4][i]) } else { Map::ID };
            let path = letter.moved(&Hedge::name());
            for x in feet[i] {
                let (x, y) = Hedge::name().at((*x, if i == 0 { 1.3 } else { 0.95 }));
                let trunk = |from: f32, to: f32, m: &Map, s: &mut Stage| {
                    s.fill(&Path::rect(x - 6.0, from, 12.0, to - from), m, RASPBERRY.light);
                    s.fill(&Path::rect(x + 1.0, from, 5.0, to - from), m, RASPBERRY.shade);
                };
                if felled <= 0.0 {
                    trunk(y, TALL, &Map::ID, s);
                    continue;
                }
                trunk(y, STUMPS, &m, s);
                cut_end(s, (x, STUMPS), 15.0, FRAC_PI_2, &m);
                // What's left in the ground doesn't stand long either.
                let stump = Map::shift(0.0, 3.0 * (felled - 7.0).max(0.0).powi(2));
                trunk(STUMPS + 4.0, TALL + 4.0, &stump, s);
                cut_end(s, (x, STUMPS + 4.0), 15.0, FRAC_PI_2, &stump);
            }
            s.fill(&look::pulled(&path, 6.0, 8.0), &m, LOAM.shade);
            s.fill(&rim(&path, 2.4), &m, MILK.light);
            s.cut(&path, fresh, FRESH, &m, How::Over, 1.0);
            for (at, way) in &self.trimmed {
                if inside(&letter.moved(&put(TOPIARY.0.0, TOPIARY.0.1, TOPIARY.1, 0.0)), (at.0 + way.cos() * 4.0, at.1 + way.sin() * 4.0)) != inside(&path, *at) {
                    cut_end(s, *at, 9.0, *way, &m);
                }
            }
        }
        let (_, at, way, _) = self.stray();
        // One leaf comes out where it's been told not to, and now and then there's another where that was.
        let again = chance(self.seed, 42) < 1.0 / 12.0;
        for (from, cut, dye) in [(2.14, STRAY + FRAME, FLAMINGO), (STRAY + 0.1, 9.0, APRICOT)] {
            let f = (time - from) / FRAME;
            if f <= 0.0 || (dye == APRICOT && !again) {
                continue;
            }
            let gone = (time - f32::min(cut, FELLED + FRAME)) / FRAME;
            let m = falling((at.0 + way.cos() * 30.0, at.1 + way.sin() * 30.0), gone, 0.9, 1.2 * way.cos());
            let on = |far: f32| (at.0 + way.cos() * far, at.1 + way.sin() * far);
            let stalk = 13.0 * (f / 4.0).min(1.0);
            if gone <= 0.0 || gone < 20.0 {
                let from = if gone > 0.0 { 6.0 } else { -2.0 };
                s.fill(&Path::ribbon(&[on(from), on(stalk.max(from + 0.5))], |_| 5.0), &m, RASPBERRY.shade);
                leaf(s, &Leaf { kind: Kind::Heart, at: on(stalk), turn: way, long: 56.0, wide: 42.0, bend: if way.cos() < 0.0 { 0.5 } else { -0.5 }, tilt: 0.3, dye }.at_age(f - 2.0), &m);
            }
            if gone > 0.0 {
                cut_end(s, on(6.0), 9.0, way, &m);
                if felled <= 0.0 {
                    s.fill(&Path::ribbon(&[on(-2.0), on(4.0)], |_| 5.0), &Map::ID, RASPBERRY.shade);
                    cut_end(s, on(4.0), 9.0, way, &Map::ID);
                }
            }
        }
        // What's not the name, a third of the picture at a time.
        let whole = Path::rect(-4.0, -4.0, 648.0, TALL + 8.0);
        let cut = |k: usize| (time - snips[k]) / FRAME - 1.0;
        let order = self.order();
        // Nobody can see there's a name in what hasn't been cut yet.
        let uncut = || order.into_iter().enumerate().filter(|(k, _)| cut(*k) < 0.0).map(|(_, i)| i);
        if let (Some(high), Some(low)) = (uncut().min(), uncut().max()) {
            let lines: Vec<(P, P)> = [first, second].get(high.wrapping_sub(1)).map(|l| up(*l)).into_iter().chain([first, second].get(low).copied()).collect();
            still(s, &lines, &self.shut);
            for (at, n) in lines {
                s.fill(&Path::ribbon(&[(at.0 - n.1 * 340.0, at.1 + n.0 * 340.0), (at.0 + n.1 * 340.0, at.1 - n.0 * 340.0)], |_| 2.4), &Map::ID, MILK.light);
            }
        }
        for (k, i) in order.into_iter().enumerate().rev() {
            let f = cut(k);
            if !(0.0..17.0).contains(&f) {
                continue;
            }
            let m = falling((320.0, [80.0, 240.0, 400.0][i]), f, [0.2, -0.16, 0.26][k], [1.6, -1.2, 0.8][k]);
            let piece = less(part(&whole, i), &part(&name, i));
            s.fill(&rim(&piece, 2.2), &m, MILK.light);
            let (Some(sheet), Some((y, h))) = (self.thirds.get(i), THIRDS.get(i)) else { continue };
            s.cut(&piece, sheet, [0.0, *y, 640.0, *h], &m, How::Over, 1.0);
            for (at, way) in &self.ends {
                // Each end's on both sides of its cut.
                let near = |line: (P, P)| ((at.0 - line.0.0) * line.1.0 + (at.1 - line.0.1) * line.1.1).abs() < 5.0;
                if (i < 2 && near(first) && i != 2) || (i > 0 && near(second)) {
                    let (_, n) = if near(first) { first } else { second };
                    let side = if (near(first) && i == 0) || (near(second) && i == 1) { -1.0 } else { 1.0 };
                    if !inside(&name, *at) && f > 0.0 {
                        cut_end(s, (at.0 + n.0 * side * 3.0, at.1 + n.1 * side * 3.0), 14.0, *way, &m);
                    }
                }
            }
        }
    }

    /// The shears, wherever they are by now.
    fn clip(&self, s: &mut Stage, time: f32, snips: [f32; 3]) {
        // Where the screw is and which way they point, for each of the five snips; and how big they are for it.
        let order = self.order();
        let across = |i: usize| {
            let (at, n) = match i {
                0 => self.lines[0],
                2 => self.lines[1],
                _ => ((320.0, 245.0), (0.06, 1.0)),
            };
            let a = (-n.0).atan2(n.1);
            (at.0 + 130.0 * a.cos(), at.1 + 130.0 * a.sin(), a, 1.12)
        };
        let (_, at, way, from) = self.stray();
        let near = (at.0 + way.cos() * 5.0, at.1 + way.sin() * 5.0);
        let stray = (near.0 + from.cos() * 190.0, near.1 + from.sin() * 190.0, from, 0.95);
        let stops = [(snips[0], across(order[0])), (snips[1], across(order[1])), (snips[2], across(order[2])), (STRAY, stray), (FELLED, (520.0, STUMPS + 2.0, 0.0, 1.55))];
        // Out of the picture, back the way they point.
        let away = |(x, y, a, k): (f32, f32, f32, f32)| (x + a.cos() * 620.0, y + a.sin() * 620.0, a, k);
        let mix = |a: (f32, f32, f32, f32), b: (f32, f32, f32, f32), k: f32| (lerp(a.0, b.0, k), lerp(a.1, b.1, k), lerp(a.2, b.2, k), lerp(a.3, b.3, k));
        let at = |time: f32| {
            let [one, two, three, four, five] = stops.map(|s| s.1);
            if time < 1.6 {
                mix(away(one), one, thrown(span(time, 1.36, 0.14)))
            } else if time < 1.8 {
                mix(one, two, smooth(span(time, 1.6, 0.09)))
            } else if time < 1.98 {
                mix(two, three, smooth(span(time, 1.8, 0.09)))
            } else if time < 2.12 {
                mix(three, away(three), off(span(time, 1.98, 0.14)))
            } else if time < STRAY + 0.1 {
                // They come back, and wait.
                mix(away(four), four, thrown(span(time, 2.16, 0.14)))
            } else if time < STRAY + 0.2 {
                mix(four, away(four), span(time, STRAY + 0.1, 0.1))
            } else if time < FELLED + 0.12 {
                mix(away(five), five, thrown(span(time, FELLED - 0.14, 0.12)))
            } else {
                mix(five, away(five), off(span(time, FELLED + 0.12, 0.16)))
            }
        };
        if !(1.36..FELLED + 0.3).contains(&time) {
            return;
        }
        // Shut in two frames, and open again as they go on to the next.
        let open = |time: f32| 0.62 * (1.0 - stops.iter().map(|(at, _)| span(time, *at, 2.0 * FRAME) - smooth(span(time, at + 4.0 * FRAME, 0.07))).fold(0.0, f32::max));
        shears(s, time, |t| { let (x, y, a, k) = at(t); put(x, y, k, a) }, open);
        // A cut's there at once, all the way across.
        for (k, i) in order.into_iter().enumerate() {
            let line = match i {
                0 => self.lines[0],
                2 => self.lines[1],
                _ => continue,
            };
            if (snips[k] + FRAME..snips[k] + 2.0 * FRAME).contains(&time) {
                let (at, n) = line;
                s.fill(&Path::ribbon(&[(at.0 - n.1 * 340.0, at.1 + n.0 * 340.0), (at.0 + n.1 * 340.0, at.1 - n.0 * 340.0)], |_| 4.0), &Map::ID, MILK.light);
            }
        }
    }
}

/// When the leaf that shouldn't be there's cut off, when the trunks are cut through, and how far down.
const STRAY: f32 = 2.5;
const FELLED: f32 = 2.8;
const STUMPS: f32 = 446.0;

// --- Fruit --------------------------------------------------------------------------------------------------------------------------------

/// Pears on a bough, which are birds: open, there's a picture painted across all of them, and each flies off with its bit of it.
struct Fruit {
    seed: u32,
    bough: Track,
    twigs: Vec<Track>,
    birds: Vec<Bird>,
    /// What's painted across them, in the light and in the shade; and the same deeper in the shade, for between their wings, all of it a
    /// picture.
    painted: Vec<Sheet>,
    board: Vec<u8>,
    /// The colors that's in: what it's on, and the name; and the fruit's own.
    ground: Dye,
    letters: Dye,
    skin: Dye,
    /// Those that are open, from the last of them on; and all of them, with nobody's head.
    kept: Option<Kept>,
    open: usize,
    calm: Vec<u8>,
}

struct Bird {
    /// Where its shoulders are, and where its stalk's fixed.
    at: P,
    hung: P,
    /// Which frame it begins to open on.
    wakes: f32,
    /// Each of its feathers, and whether each half of it's got any of the name on it.
    feathers: Vec<(Leaf, [bool; 2])>,
    /// Its wings, and the rest of it, to fly off with: both as pictures.
    parts: Option<[Piece; 2]>,
}

/// The name across them: where its first capital's corner is, and how tall they are; and what there is of the picture that has it all.
const PAINTED: (P, f32) = ((98.0, 126.0), 200.0);
const BOARD: [f32; 4] = [78.0, 104.0, 484.0, 320.0];
/// What a bird's wings take up, from its shoulders.
const WINGS: [f32; 4] = [-194.0, -148.0, 388.0, 206.0];
/// And the rest of it.
const BODY: [f32; 4] = [-60.0, -104.0, 120.0, 180.0];
/// When their stalks snap; when the last pear opens an eye, and when it drops; and when the bough goes too.
const SNAPS: f32 = 1.77;
const LOOKS: f32 = 2.42;
const DROPS: f32 = 2.72;
const BREAKS: f32 = 2.86;
/// How many frames old a bird's wings are when they're still.
const SPREAD: f32 = 6.4;

impl Fruit {
    fn new(seed: u32) -> Fruit {
        let of = |i: u32, what: u32| chance(seed ^ i.wrapping_mul(5471), what);
        let left = of(0, 1) < 0.5;
        let flip = |x: f32| if left { x } else { 640.0 - x };
        let bough = Track::along(&[(-20.0, 22.0), (120.0, 14.0), (260.0, 24.0), (420.0, 15.0), (560.0, 26.0), (662.0, 18.0)].map(|(x, y)| (flip(x), y)), 4.0, |d| (d / 60.0).sin() * 2.5);
        let twigs: Vec<Track> = (0..4u32).map(|i| {
            let x = flip(80.0 + 160.0 * i as f32);
            let sway = of(i, 2) * TAU;
            Track::along(&[(x, 18.0), (x, 400.0)], 4.0, move |d| (d / 40.0 + sway).sin() * 9.0 * (d / 60.0).min(1.0))
        }).collect();
        let name = Fruit::name();
        let whole = name.bounds();
        let within = |b: &[f32; 4], p: P| (b[0]..=b[2]).contains(&p.0) && (b[1]..=b[3]).contains(&p.1);
        let birds = (0..12usize).map(|i| {
            let (x, y) = ((i % 4) as f32, (i / 4) as f32);
            let at = (flip(80.0 + 160.0 * x) + 12.0 * (of(i as u32, 4) - 0.5), 122.0 + 158.0 * y + 10.0 * (of(i as u32, 5) - 0.5));
            let hung = twigs.get(i % 4).map_or(at, |t| t.place((at.1 - 74.0).max(4.0)).0);
            // One after another, and the lowest first, for the next to be over them.
            let wakes = 6.0 + (11 - i) as f32 * 1.3;
            // Along its arm from its shoulder, those by its body the straightest up.
            let feathers = [-1.0f32, 1.0].into_iter().flat_map(|side| {
                [(0.0f32, -87.0f32, 141.0, 64.0), (0.28, -70.0, 150.0, 66.0), (0.55, -51.0, 148.0, 68.0), (0.8, -31.0, 134.0, 64.0), (1.0, -10.0, 112.0, 54.0)].map(|(k, a, long, wide)| {
                    let a = a.to_radians();
                    let turn = if side > 0.0 { a } else { PI - a };
                    Leaf { kind: Kind::Plume, at: (at.0 + side * lerp(8.0, 58.0, k), at.1 + lerp(12.0, 22.0, k)), turn, long, wide, bend: -side * 0.22, tilt: 0.0, dye: ICE }
                })
            });
            let feathers = feathers.map(|l| {
                let has = l.halves(2.0).map(|half| {
                    // Some of the name on it: a place of either inside the other.
                    let on = |p: &P| within(&whole, *p) && inside(&name, *p);
                    let all = half.bounds();
                    half.runs.iter().flatten().any(on) || name.runs.iter().flatten().any(|p| within(&all, *p) && inside(&half, *p)) || (1..8).any(|i| on(&l.place(i as f32 / 8.0, 0.2)) || on(&l.place(i as f32 / 8.0, -0.2)))
                });
                (l, has)
            }).collect();
            Bird { at, hung, wakes, feathers, parts: None }
        }).collect();
        let (ground, letters, skin) = [(ICE, RASPBERRY, APRICOT), (APRICOT, LOAM, FLAMINGO), (RASPBERRY, MILK, ICE)][(of(0, 6) * 3.0) as usize % 3];
        Fruit { seed, bough, twigs, birds, painted: Vec::new(), board: Vec::new(), kept: None, open: 0, calm: Vec::new(), ground, letters, skin }
    }

    fn name() -> Path {
        look::logo().all.moved(&put(PAINTED.0.0, PAINTED.0.1, PAINTED.1, 0.0))
    }

    /// The color of it between the wings, `far` in.
    fn deep(dye: Dye, far: f32) -> Rgb {
        mix(dye.shade, LOAM.shade, far)
    }

    /// A bird that's shut, which is a pear: hung by its stalk at the origin, `size` of it there.
    fn pear(&self, s: &mut Stage, size: f32, part: [f32; 2], m: &Map) {
        static HALVES: OnceLock<[Path; 2]> = OnceLock::new();
        let [left, right] = HALVES.get_or_init(|| {
            [
                "M-1 -46C-8 -46 -10 -36 -14 -24C-20 -6 -37 6 -37 27C-37 46 -20 54 -1 54C-6 38 3 24 0 2C-2 -14 2 -30 -1 -46Z",
                "M1.2 -46C9 -46 11 -36 15 -24C21 -6 37 6 37 27C37 46 20 54 1.2 54C-3.6 38 5.4 24 2.4 2C0.4 -14 4.4 -30 1.2 -46Z",
            ]
            .map(Path::svg)
        });
        // Each half's hung by its outer edge, and turns away from us about it as it opens.
        for (path, side, open, dye) in [(left, -1.0f32, part[0], self.skin.light), (right, 1.0, part[1], self.skin.shade)] {
            if open < 0.98 {
                let hinge = side * 37.0;
                let turn = Map::shift(-hinge, 0.0).then(Map::scale(1.0 - open, 1.0)).then(Map::shift(hinge, 0.0));
                s.fill(path, &turn.then(Map::scale(size, size)).then(*m), dye);
            }
        }
    }

    /// A bird's head, which is down, `side` the way it looks and how far round; its shoulders are at the origin.
    fn head(&self, s: &mut Stage, side: f32, m: &Map) {
        static HEAD: OnceLock<[Path; 5]> = OnceLock::new();
        let [round, shade, beak, below, crest] = HEAD.get_or_init(|| {
            [
                "M-15 14C-19 32 -17 52 0 53C15 53 19 38 15 14C6 8 -6 8 -15 14Z",
                "M-15 14C-19 32 -17 52 0 53C-10 45 -9 28 -4 10C-8 10 -12 12 -15 14Z",
                "M13 32C21 37 29 46 35 56C24 54 13 51 5 50Z",
                "M5 50C13 51 24 54 35 56C24 59 11 58 3 52Z",
                "M-6 47C-10 60 -22 69 -39 66C-30 61 -24 48 -17 30Z",
            ]
            .map(Path::svg)
        });
        let m = Map::scale(side, 1.0).then(*m);
        if s.small() {
            return s.fill(round, &m, self.skin.light);
        }
        s.fill(crest, &m, self.skin.shade);
        s.fill(below, &m, APRICOT.shade);
        s.fill(beak, &m, if self.skin == APRICOT { MILK.light } else { APRICOT.light });
        s.fill(round, &m, self.skin.light);
        s.fill(shade, &m, self.skin.shade);
        s.fill(&Path::circle((6.0, 34.0), 5.4), &m, MILK.light);
        s.fill(&Path::circle((7.4, 35.0), 3.0), &m, LOAM.shade);
    }

    /// What's between its wings, with its bit of the picture on it.
    fn belly(&self, s: &mut Stage, bird: &Bird, back: bool, m: &Map) {
        let [day, dim] = self.painted.as_slice() else { return };
        let l = Leaf { kind: Kind::Lance, at: (bird.at.0, bird.at.1 + 34.0), turn: -FRAC_PI_2, long: 118.0, wide: 50.0, bend: 0.0, tilt: 0.0, dye: LOAM };
        if !back {
            s.cut(&Leaf { long: l.long + 7.0, wide: l.wide + 9.0, ..l }.whole(), dim, BOARD, m, How::Over, 1.0);
        }
        for (path, (sheet, plain)) in l.halves(0.0).iter().zip([(day, self.skin.light), (dim, self.skin.shade)]) {
            if back {
                s.fill(path, m, plain);
            } else {
                s.cut(path, sheet, BOARD, m, How::Over, 1.0);
            }
        }
    }

    /// Its wings, `f` frames after it began to open them, as wide as `wing`: their feathers, and an arm along the front of each.
    fn wings(&self, s: &mut Stage, bird: &Bird, f: f32, wing: f32, back: bool, m: &Map) {
        let [day, dim] = self.painted.as_slice() else { return };
        // A wing's as far out as it's turned to us.
        let m = &Map::shift(-bird.at.0, 0.0).then(Map::scale(wing, 1.0)).then(Map::shift(bird.at.0, 0.0)).then(*m);
        for (i, (l, has)) in bird.feathers.iter().enumerate() {
            // They open from lying up along it, the ones by its head last, and each as a leaf does.
            let age = (f - (i % 5) as f32 * 0.3) * 1.9;
            if age <= 0.0 {
                continue;
            }
            let (long, wide, open) = grown(age);
            let shut = if i < 5 { -(l.turn - PI * 1.5) } else { -FRAC_PI_2 - l.turn };
            let now = Leaf { long: l.long * (0.45 + 0.55 * long), wide: l.wide * (0.25 + 0.75 * wide), turn: l.turn + shut * open.max(0.0) * 0.9, ..*l };
            let settled = f > SPREAD;
            let halves = now.halves(if s.small() { 0.0 } else { 2.0 });
            for ((path, light), has) in halves.iter().zip(if i < 5 { [false, true] } else { [true, false] }).zip(has) {
                let (dye, sheet) = (if back { self.skin } else { self.ground }, if light { day } else { dim });
                // Before it's settled there's no telling but by how near the name it is.
                let clear = |[l, t, r, b]: [f32; 4]| r < BOARD[0] || b < BOARD[1] || l > BOARD[0] + BOARD[2] || t > BOARD[1] + BOARD[3];
                if back || (!has && settled) || (!settled && clear(path.bounds())) {
                    s.fill(path, m, if light { dye.light } else { dye.shade });
                } else {
                    s.cut(path, sheet, BOARD, m, How::Over, 1.0);
                }
            }
        }
        let open = out(f / 8.0);
        for side in [-1.0f32, 1.0] {
            let arm = Leaf { kind: Kind::Lance, at: (bird.at.0 + side * 6.0, bird.at.1 + 19.0), turn: if side > 0.0 { 0.16 } else { PI - 0.16 }, long: 104.0 * open, wide: 25.0 * open, bend: -side * 0.42, tilt: 0.0, dye: self.skin };
            if !s.small() {
                leaf(s, &arm, m);
            }
        }
    }

    /// Its paint, one color of it a picture while there's none of it to be seen; all of them once there is.
    fn paint(&mut self, s: &Stage, f: f32) {
        // The first picture has the birds to see to.
        if f < 0.4 {
            return;
        }
        let name = Fruit::name();
        while self.painted.len() < 2 || self.board.len() != s.pixels().len() {
            let (on, ink) = match self.painted.len() {
                0 => (self.ground.light, self.letters.light),
                1 => (self.ground.shade, self.letters.shade),
                _ => (Fruit::deep(self.ground, 0.5), Fruit::deep(self.letters, 0.26)),
            };
            let paint = |s: &mut Stage| {
                s.ground(on);
                s.fill(&name, &Map::ID, ink);
            };
            if self.painted.len() < 2 {
                self.painted.push(cutting(s, BOARD, paint));
            } else {
                self.board = picture_of(s, paint).pixels().to_vec();
            }
            if f < 6.0 {
                break;
            }
        }
    }

    fn lay(&mut self, s: &mut Stage, t: f32, air: &Air) {
        let time = t + 1.1;
        let f = time / FRAME;
        self.paint(s, f);
        let snapped = (time - SNAPS) / FRAME;
        let late = on_beat(air, t, 0.42 - 1.1) / FRAME;
        // One play in twelve, somebody's got their back to us, and turns round.
        let wrong = (chance(self.seed, 60) < 1.0 / 12.0).then(|| (chance(self.seed, 61) * 12.0) as usize % 12);
        let turned = |i: usize| if wrong == Some(i) { smooth((time - 1.08) / 0.12) } else { 1.0 };
        if snapped < 0.0 {
            let all = self.birds.iter().all(|b| f - late - b.wakes > SPREAD) && (wrong.is_none() || time > 1.25) && t >= -0.2;
            if all && self.calm.len() == s.pixels().len() {
                s.pixels_mut().copy_from_slice(&self.calm);
                self.pack(s);
            } else {
                if t >= -0.2 && self.board.len() == s.pixels().len() {
                    s.pixels_mut().copy_from_slice(&self.board);
                }
                self.wood(s, f, snapped, 0.0);
                self.shut(s, f - late, turned, wrong.is_none(), t >= -0.2);
                if all {
                    // All of them open's a picture that's drawn once.
                    self.calm = s.pixels().to_vec();
                    (self.kept, self.open) = (None, 0);
                }
            }
            // Each looks to one side and, at the next beat, to the other.
            let round = smooth(air.cue.far * air.beat / (4.0 * FRAME)) * 2.0 - 1.0;
            for (i, b) in self.birds.iter().enumerate() {
                let f = f - late - b.wakes;
                if f > 0.0 && turned(i) > 0.5 {
                    let side = if (i % 4 + i / 4 + air.cue.beat as usize) % 2 == 0 { round } else { -round };
                    self.head(s, side, &Map::scale(1.0, 0.4 + 0.6 * out((f - 1.0) / 6.0)).then(Map::shift(b.at.0, b.at.1)));
                }
            }
        } else {
            self.wood(s, f, snapped, (time - BREAKS) / FRAME);
            self.fly(s, snapped);
        }
        self.asleep(s, time);
    }

    /// The bough and its twigs, till it breaks.
    fn wood(&self, s: &mut Stage, f: f32, snapped: f32, broke: f32) {
        let halves = [falling((160.0, 20.0), broke, -0.3, -1.0), falling((480.0, 20.0), broke - 1.0, 0.34, 1.4)];
        for (i, half) in halves.iter().enumerate() {
            let m = if broke > 0.0 { *half } else { Map::ID };
            if broke > 24.0 + i as f32 || (broke <= 0.0 && i == 1) {
                continue;
            }
            let long = self.bough.long();
            let whole = broke <= 0.0;
            // Its thick end's on whichever side it grew from.
            let first = (i == 0) == (self.bough.place(0.0).0.0 < 320.0);
            let (from, to) = if whole { (0.0, long * out(f / 9.0)) } else if first { (0.0, long * 0.5 - 2.0) } else { (long * 0.5 + 2.0, long) };
            for (k, twig) in self.twigs.iter().enumerate() {
                let x = twig.place(0.0).0.0;
                if whole || (x < 320.0) == (i == 0) {
                    let f = f - 2.0 - if first == (i == 0) { k as f32 } else { 0.0 };
                    let to = twig.long() * out(f / 10.0);
                    Stem { track: twig, from: 0.0, to, tip: to, most: 7.0, dye: LOAM, sap: &[] }.lay(s, &m);
                }
            }
            Bough { track: &self.bough, from, to, long }.lay(s, &m);
            if !whole {
                let at = long * 0.5 + if first { -2.0 } else { 2.0 };
                let (p, way) = self.bough.place(at);
                cut_end(s, p, 18.0, way, &m);
            }
            if snapped > 0.0 {
                for b in &self.birds {
                    if whole || (b.hung.0 < 320.0) == (i == 0) {
                        cut_end(s, b.hung, 9.0, FRAC_PI_2, &m);
                    }
                }
            }
        }
    }

    /// The birds, shut and then open, but for their heads: `f` is how many frames there've been, and `turned` how far round to us each is.
    fn shut(&mut self, s: &mut Stage, f: f32, turned: impl Fn(usize) -> f32, keep: bool, covered: bool) {
        // From the last of them up, those that are open are kept.
        let done = if keep { self.birds.iter().rev().take_while(|b| f - b.wakes > SPREAD).count() } else { 0 };
        let mut kept = self.kept.take().filter(|k| k.fits(s) && done >= self.open);
        let from = if kept.is_some() { self.open } else { 0 };
        let to = done.min(from + 1);
        let one = |s: &mut Stage, i: usize, f: f32| {
            let Some(b) = self.birds.get(i) else { return };
            let size = past((f + b.wakes - 1.0 - (2 - i.min(11) / 4) as f32 * 1.5) / 7.0, 1.4);
            if size <= 0.0 {
                return;
            }
            let (back, wing) = (turned(i) < 0.5, (turned(i) * 2.0 - 1.0).abs());
            s.fill(&Path::ribbon(&[b.hung, (b.at.0, b.at.1 - 40.0)], |_| 3.5), &Map::ID, LOAM.light);
            if f > 3.0 && !covered {
                // What there'll be between its wings.
                let l = Leaf { kind: Kind::Plume, at: (b.at.0, b.at.1 + 34.0), turn: -FRAC_PI_2, long: 172.0, wide: 210.0, bend: 0.0, tilt: 0.0, dye: LOAM };
                s.fill(&l.at_age((f - 3.0) * 1.5).whole(), &Map::ID, Fruit::deep(self.ground, 0.5));
            }
            if f > 0.0 {
                self.wings(s, b, f, wing, back, &Map::ID);
                self.belly(s, b, back, &Map::ID);
            }
            self.pear(s, size, [out(f / 5.0), out((f - 1.0) / 5.0)], &Map::shift(b.at.0, b.at.1));
        };
        let n = self.birds.len();
        if to > from {
            kept.get_or_insert_with(|| Kept::new(s)).draw(|on| (from..to).for_each(|k| one(on, n - 1 - k, 99.0)));
        }
        if let Some(kept) = &mut kept {
            kept.lay(s);
        }
        for i in (0..n.saturating_sub(to)).rev() {
            one(s, i, f - self.birds.get(i).map_or(0.0, |b| b.wakes));
        }
        (self.kept, self.open) = (kept, to);
    }

    /// One bird a picture made pictures of, while there's nothing else to do.
    fn pack(&mut self, s: &Stage) {
        let Some(i) = self.birds.iter().position(|b| b.parts.is_none()) else {
            self.kept = None;
            return;
        };
        let mut on = self.kept.take().filter(|k| k.fits(s)).unwrap_or_else(|| Kept::new(s));
        if let Some(b) = self.birds.get(i) {
            // In the middle of it, where there's room for all of it; and from its shoulders, wherever those are.
            let (x, y) = (320.0, 240.0);
            let m = Map::shift(x - b.at.0, y - b.at.1);
            let mut part = |[l, t, w, h]: [f32; 4], draw: &dyn Fn(&mut Stage)| {
                on.clear();
                on.draw(draw);
                let part = Piece::of(&on, [x + l, y + t, w, h]);
                Piece { at: (part.at.0 - x, part.at.1 - y), ..part }
            };
            let parts = [part(WINGS, &|on| self.wings(on, b, 60.0, 1.0, false, &m)), part(BODY, &|on| self.body(on, i, b, &m))];
            if let Some(b) = self.birds.get_mut(i) {
                b.parts = Some(parts);
            }
        }
        self.kept = Some(on);
    }

    /// All of a bird but its wings, as it is on its way.
    fn body(&self, s: &mut Stage, i: usize, b: &Bird, m: &Map) {
        self.belly(s, b, false, m);
        let m = Map::shift(b.at.0, b.at.1).then(*m);
        self.head(s, if (i % 4) < 2 { 1.0 } else { -1.0 }, &m);
        cut_end(s, (0.0, -84.0), 7.0, FRAC_PI_2, &m);
    }

    /// Off, each with its own bit of the picture, `snapped` frames after their stalks went.
    fn fly(&self, s: &mut Stage, snapped: f32) {
        for (i, b) in self.birds.iter().enumerate().rev() {
            let f = snapped - (i % 3) as f32 * 0.8;
            if f > 24.0 {
                continue;
            }
            let f = f.max(0.0);
            // Out from the middle of the picture, and the ones in the middle upward.
            let way = (b.at.1 - 262.0).atan2((b.at.0 - 320.0) * 0.9);
            let turn = ((way - FRAC_PI_2 + PI).rem_euclid(TAU) - PI) * smooth(f / 6.0);
            let far = 3.0 * f + 1.5 * f * f;
            let (x, y) = (b.at.0 + way.cos() * far, b.at.1 + way.sin() * far);
            // Past the edge with all of its wings.
            if !(-190.0..830.0).contains(&x) || !(-190.0..670.0).contains(&y) {
                continue;
            }
            // Its wings are drawn on twos.
            let wing = if f < 1.0 { 1.0 } else { [1.0f32, 0.62, 0.3, 0.7][((f / 2.0) as usize + i) % 4] };
            let m = Map::shift(-b.at.0, -b.at.1).then(Map::turn(turn)).then(Map::shift(x, y));
            if let Some([wings, body]) = &b.parts {
                let m = Map::shift(b.at.0, b.at.1).then(m);
                wings.lay(s, &Map::scale(wing, 1.0).then(m));
                body.lay(s, &m);
            } else {
                self.wings(s, b, 60.0, wing, false, &m);
                self.body(s, i, b, &m);
            }
        }
    }

    /// The one that doesn't wake with the rest.
    fn asleep(&self, s: &mut Stage, time: f32) {
        let hung = self.bough.place(self.bough.long() * 0.5).0;
        let at = (hung.0, hung.1 + 54.0);
        let fell = (time - DROPS) / FRAME;
        let size = past(span(time / FRAME, 5.0, 9.0), 1.4) * 0.88;
        if fell >= 18.0 || size <= 0.0 {
            return;
        }
        let m = if fell > 0.0 { falling(at, fell, 0.12, 0.0) } else { Map::ID };
        s.fill(&Path::ribbon(&[(hung.0, hung.1 + if fell > 0.0 { 12.0 } else { 0.0 }), (at.0, at.1 - 36.0)], |_| 3.5), &m, LOAM.light);
        self.pear(s, size, [0.0; 2], &Map::shift(at.0, at.1).then(m));
        if fell > 0.0 {
            cut_end(s, (hung.0, hung.1 + 12.0), 7.0, FRAC_PI_2, &m);
        }
        let open = smooth((time - LOOKS) / (4.0 * FRAME));
        if open > 0.02 {
            let lid = Path::svg("M-13 0C-6 -9 6 -9 13 0C6 9 -6 9 -13 0Z").moved(&Map::scale(1.1, 1.1 * open).then(Map::shift(at.0 - 11.0, at.1 + 20.0)));
            s.fill(&lid, &m, MILK.light);
            // Straight at you, and then down.
            let down = smooth((time - LOOKS - 0.18) / 0.06) * 3.0;
            s.fill(&Path::circle((at.0 - 11.0, at.1 + 20.0 + down), 5.4 * open), &m, LOAM.shade);
        }
    }
}

/// A bough: thick where it comes from, and thin where it's got to.
struct Bough<'a> {
    track: &'a Track,
    from: f32,
    to: f32,
    long: f32,
}

impl Bough<'_> {
    fn lay(&self, s: &mut Stage, m: &Map) {
        let n = 40;
        let mid: Vec<(P, f32, f32)> = (0..=n).map(|i| {
            let far = lerp(self.from, self.to, i as f32 / n as f32);
            let (p, a) = self.track.place(far);
            // With a knuckle here and there.
            (p, a, lerp(27.0, 6.0, far / self.long.max(1.0)) + 3.0 * (far / 23.0).sin().max(0.0).powi(4))
        }).collect();
        let side = |from: f32, to: f32| {
            let at = |(p, a, w): &(P, f32, f32), k: f32| (p.0 - a.sin() * w * k, p.1 + a.cos() * w * k);
            Path::of(mid.iter().map(|m| at(m, from)).chain(mid.iter().rev().map(|m| at(m, to))).collect())
        };
        // Its shade's underneath, whichever way it goes.
        let k = if self.track.place(0.0).0.0 < 320.0 { 1.0 } else { -1.0 };
        s.fill(&side(-0.5, 0.5), m, LOAM.light);
        s.fill(&side(0.05 * k, 0.5 * k), m, LOAM.shade);
    }
}

// --- Harvest ------------------------------------------------------------------------------------------------------------------------------

/// The name's a crop: it swells under the ground, it's pulled up, and the next video's in the holes.
struct Harvest {
    seed: u32,
    /// The roots that bring the earth down with them, and which frame each begins on.
    roots: Vec<(Track, f32)>,
    /// The letters, as they've grown; and the lines they grew along.
    letters: [Path; 3],
    lines: [Vec<Vec<P>>; 3],
    /// How many of the things below are made, for a picture how big.
    made: usize,
    size: (usize, usize),
    /// All the earth and the sky over it; and with the letters out of it.
    soil: Vec<u8>,
    holed: Option<Kept>,
    /// Where the letters are, and what color they are there once they're ripe; and each as it's pulled up and as it goes.
    covered: Vec<f32>,
    ripe: Option<Stage>,
    pulled: Vec<[Piece; 2]>,
    /// What things are cut out on.
    bench: Option<Kept>,
    /// The earth in lumps: where each one's middle is, how much later than the first it goes, and it; then the same as things that fall.
    lumps: Vec<(P, f32, Path)>,
    clods: Vec<Piece>,
    sky: Option<Piece>,
    /// What each is the color of, from its shoulders down; and what's growing out of it.
    skin: [Dye; 3],
    kind: Kind,
}

/// The name under the ground: where its first capital's corner is, and how tall they are. And how far down the ground is.
const CROP: (P, f32) = ((109.0, 140.0), 190.0);
const SOIL: f32 = 84.0;
/// A root that's done growing: it's in the ground's own colors, for the name to be what's looked at.
const WOOD: Rgb = [108, 56, 78];
/// When it's tugged, when it's tugged harder, when it's out, and when the holes fall in.
const TUG: f32 = 1.5;
const TUGS: f32 = 1.7;
const OUT: f32 = 1.92;
const GIVES: f32 = 2.78;
/// How many lumps are cut out in a picture.
const LUMPS: usize = 3;
/// Where on each letter something's growing out of it.
const CROWNS: [(usize, P); 4] = [(0, (0.19, 0.27)), (1, (1.01, 0.03)), (1, (1.50, 0.03)), (2, (2.05, 0.03))];

impl Harvest {
    fn put() -> Map {
        put(CROP.0.0, CROP.0.1, CROP.1, 0.0)
    }

    fn new(seed: u32) -> Harvest {
        let of = |i: u32, what: u32| chance(seed ^ i.wrapping_mul(4391), what);
        let mut order: Vec<usize> = (0..7).collect();
        for i in (1..7usize).rev() {
            order.swap(i, (of(i as u32, 1) * (i + 1) as f32) as usize % (i + 1));
        }
        let roots = order.iter().enumerate().map(|(n, i)| {
            let x = (*i as f32 + 0.5) * 640.0 / 7.0;
            let sway = of(*i as u32, 2) * TAU;
            (Track::along(&[(x, SOIL + 3.0), (x, 520.0)], 4.0, move |d| ((d / 41.0 + sway).sin() * 9.0 + (d / 15.0 + sway * 3.0).sin() * 2.0) * (d / 80.0).min(1.0)), n as f32)
        }).collect();
        let letters = [0usize, 1, 2].map(|i| ripened(&look::logo().letters[i].moved(&Harvest::put()), 5.0, 7, seed % 97 + i as u32, 3.2));
        let m = Harvest::put();
        let line = |points: &[P]| Track::round(&points.iter().map(|p| m.at(*p)).collect::<Vec<_>>(), 60.0, 8.0, |_| 0.0).at;
        let lines = [
            vec![line(&[(0.15, 0.26), (0.15, 1.40)]), line(&[(0.10, 0.38), (0.76, 0.32), (0.76, 0.92), (0.10, 0.88)])],
            vec![line(&[(1.01, 0.0), (1.01, 1.04)]), line(&[(1.50, 0.0), (1.50, 1.04)]), line(&[(1.01, 0.49), (1.50, 0.49)])],
            vec![line(&[(2.07, 0.0), (2.07, 1.04)]), line(&[(2.10, 0.05), (1.72, 0.32)])],
        ];
        // The earth breaks up about as big as a fist each, and first where there's a hole beside it.
        let (across, down) = (10usize, 6usize);
        let corner = |x: usize, y: usize| {
            let who = (y * 32 + x) as u32;
            let at = |i: usize, n: usize, from: f32, to: f32, what: u32| lerp(from, to, if i == 0 || i == n { i as f32 } else { i as f32 + 0.62 * (of(who, what) - 0.5) } / n as f32);
            (at(x, across, -6.0, 646.0, 3), at(y, down, SOIL - 4.0, TALL + 6.0, 4))
        };
        let lumps = (0..across * down).map(|i| {
            let (x, y) = (i % across, i / across);
            let four = [corner(x, y), corner(x + 1, y), corner(x + 1, y + 1), corner(x, y + 1)];
            let mid = (four.iter().map(|p| p.0).sum::<f32>() / 4.0, four.iter().map(|p| p.1).sum::<f32>() / 4.0);
            let near = letters.iter().flat_map(|l| l.runs.iter().flatten()).map(|p| (p.0 - mid.0).hypot(p.1 - mid.1)).fold(f32::MAX, f32::min);
            (mid, (near / 26.0 + 2.5 * of(i as u32, 5)).min(7.0), ripened(&Path::of(four.to_vec()), 7.0, 3, seed % 89 + i as u32, 1.6))
        }).collect();
        let (skin, kind) = [([FLAMINGO, MILK, MILK], Kind::Lobed), ([APRICOT; 3], Kind::Lance), ([RASPBERRY, FLAMINGO, MILK], Kind::Heart)][(of(0, 6) * 3.0) as usize % 3];
        Harvest { seed, roots, letters, lines, made: 0, size: (0, 0), soil: Vec::new(), holed: None, covered: Vec::new(), ripe: None, pulled: Vec::new(), bench: None, lumps, clods: Vec::new(), sky: None, skin, kind }
    }

    /// What there is of the ground between two heights, each as much out of true as the figure after it.
    fn layer((top, a, who): (f32, f32, f32), (low, b, whose): (f32, f32, f32)) -> Path {
        let wavy = |y: f32, by: f32, who: f32| (0..=32).map(move |i| (i as f32 * 20.0, y + (i as f32 * 0.7 + who).sin() * by + (i as f32 * 0.31 + who * 2.0).sin() * by));
        Path::of(wavy(top, a, who).chain(wavy(low, b, whose).rev()).collect())
    }

    /// The name, all of it.
    fn name(&self) -> Path {
        self.letters.iter().cloned().fold(Path::default(), Path::and)
    }

    /// What it'll need, one thing a picture and each in time; or as many as it's late for.
    fn ready(&mut self, s: &Stage, time: f32) {
        if self.size != (s.w, s.h) {
            (self.size, self.made) = ((s.w, s.h), 0);
            (self.holed, self.ripe, self.bench, self.sky) = (None, None, None, None);
            self.pulled.clear();
            self.clods.clear();
        }
        let last = 9 + self.lumps.len().div_ceil(LUMPS);
        let due = |n: usize| match n {
            0..=4 => (0.3, 1.0),
            5..=7 => (1.2, 0.8),
            8 => (OUT, 0.6),
            _ => (GIVES, 1.4),
        };
        self.made = ahead(self.made, last, time, due, |n| self.make(s, n));
    }

    fn make(&mut self, s: &Stage, n: usize) {
        match n {
            0 => self.soil = picture_of(s, |on| self.dig(on)).pixels().to_vec(),
            1 => {
                self.covered = covered(s, &self.name());
                self.ripe = Some(Stage::new(s.w, s.h));
            }
            2..=4 => {
                if let (Some(mut ripe), Some(letter)) = (self.ripe.take(), self.letters.get(n - 2)) {
                    // Out past its edge, for that to be as much of its color.
                    ripe.each(&swollen(letter, 2.0), &Map::ID, How::Over, self.ripen(s, n - 2));
                    self.ripe = Some(ripe);
                }
            }
            5..=7 => {
                let i = n - 5;
                let mut bench = self.bench.take().unwrap_or_else(|| Kept::new(s));
                if let (Some(ripe), Some(letter)) = (&self.ripe, self.letters.get(i)) {
                    let [l, t, r, b] = letter.bounds();
                    let at = [l - 28.0, t - 8.0, r - l + 56.0, b - t + 70.0];
                    let both = [(1.0, false), (0.55, true)].map(|(long, snapped)| {
                        bench.rub(&Path::rect(at[0] - 4.0, at[1] - 4.0, at[2] + 8.0, at[3] + 8.0));
                        bench.draw(|on| {
                            self.hairs(on, i, long, snapped, &Map::ID);
                            on.each(letter, &Map::ID, How::Over, |x, y| (seen(ripe, x, y).0, 1.0));
                        });
                        Piece::of(&bench, at)
                    });
                    self.pulled.push(both);
                }
                bench.clear();
                self.bench = Some(bench);
            }
            8 => {
                let name = self.name();
                let mut holed = Kept::new(s);
                holed.draw(|on| {
                    if on.pixels().len() == self.soil.len() {
                        on.pixels_mut().copy_from_slice(&self.soil);
                    }
                    // What it was torn out of is white.
                    on.fill(&swollen(&name, if on.small() { 11.0 } else { 5.0 }), &Map::ID, MILK.light);
                });
                holed.rub(&name);
                self.holed = Some(holed);
            }
            _ => {
                let mut bench = self.bench.take().unwrap_or_else(|| Kept::new(s));
                if let Some(holed) = &self.holed {
                    let name = self.name();
                    let ground = |on: &mut Stage, path: &Path, m: &Map| on.each(path, m, How::Over, |x, y| (holed.at(x, y).0, 1.0));
                    let clods = self.lumps.iter().skip((n - 9) * LUMPS).take(LUMPS).map(|(mid, _, lump)| {
                        let [l, t, r, b] = lump.bounds();
                        bench.draw(|on| {
                            // It's got an underside.
                            on.fill(lump, &Map::ID, LOAM.shade);
                            ground(on, lump, &Map::shift(-mid.0, -mid.1).then(Map::scale(0.95, 0.88)).then(Map::shift(mid.0, mid.1 - 4.0)));
                        });
                        bench.rub(&name);
                        let clod = Piece::of(&bench, [l - 1.0, t - 1.0, r - l + 2.0, b - t + 2.0]);
                        bench.rub(&Path::rect(l - 3.0, t - 3.0, r - l + 6.0, b - t + 6.0));
                        clod
                    }).collect::<Vec<_>>();
                    self.clods.extend(clods);
                    if self.sky.is_none() {
                        // The sky's as thick as card, and it's been cut off along the ground.
                        let edge = Harvest::layer((SOIL - 7.0, 1.4, 0.0), (SOIL + 1.0, 1.4, 0.0));
                        bench.draw(|on| {
                            ground(on, &Path::rect(0.0, 0.0, 640.0, SOIL - 5.0), &Map::ID);
                            on.fill(&edge, &Map::ID, MILK.light);
                        });
                        self.sky = Some(Piece::of(&bench, [0.0, 0.0, 640.0, SOIL + 6.0]));
                        bench.clear();
                    }
                }
                self.bench = Some(bench);
            }
        }
    }

    /// The earth, with what's in it, and the sky.
    fn dig(&self, s: &mut Stage) {
        let of = |i: u32, what: u32| chance(self.seed ^ i.wrapping_mul(2917), what);
        s.ground(LOAM.light);
        // The top of it's darker, and so's a seam further down.
        s.fill(&Harvest::layer((SOIL, 1.4, 0.0), (118.0, 5.0, of(1, 1) * 9.0)), &Map::ID, LOAM.shade);
        s.fill(&Harvest::layer((404.0, 7.0, of(2, 1) * 9.0), (432.0, 9.0, of(3, 1) * 9.0)), &Map::ID, LOAM.shade);
        s.fill(&Harvest::layer((-4.0, 0.0, 0.0), (SOIL, 1.4, 0.0)), &Map::ID, APRICOT.light);
        for i in 0..34u32 {
            let (x, y) = (of(i, 10) * 640.0, 130.0 + 340.0 * of(i, 11));
            let r = 3.0 + 9.0 * of(i, 12) * of(i, 13);
            let stone = Path::sided((0.0, 0.0), 1.0, 7, of(i, 14) * TAU).moved(&Map::scale(r * 1.5, r).then(Map::turn(of(i, 15) - 0.5)).then(Map::shift(x, y)));
            s.fill(&stone, &Map::ID, LOAM.shade);
        }
        for (track, _) in &self.roots {
            root(s, track, track.long(), self.seed, WOOD);
        }
        self.buried(s);
    }

    /// What else there is down there.
    fn buried(&self, s: &mut Stage) {
        let of = |what: u32| chance(self.seed, what);
        // On a screen it's by the name's foot, where all of it's seen on any TV.
        let places = if s.small() { [(586.0, 410.0), (250.0, 440.0), (36.0, 330.0)] } else { [(560.0, 394.0), (236.0, 398.0), (448.0, 398.0)] };
        let (x, y) = places[(of(20) * 3.0) as usize % 3];
        let m = |a: f32, k: f32| put(x, y, k, a);
        match (of(21) * 3.0) as usize % 3 {
            0 => {
                let spoon = Path::svg("M-6 -58C-14 -44 -14 -24 -4 -14C-3 10 -5 30 -6 52C-6 60 6 60 6 52C5 30 3 10 4 -14C14 -24 14 -44 6 -58C3 -62 -3 -62 -6 -58Z");
                s.fill(&spoon, &m(0.7, 1.0), ICE.shade);
                s.fill(&Path::svg("M-4 -54C-10 -44 -10 -28 -2 -19C-1 -30 -2 -44 -4 -54Z"), &m(0.7, 1.0), ICE.light);
            }
            1 => {
                let boot = Path::svg("M-18 -34L12 -36L13 2C20 8 38 8 42 18L42 26L-18 26Z");
                s.fill(&boot, &m(-0.5, 1.0), RASPBERRY.shade);
                s.fill(&Path::svg("M-18 26L42 26L42 33L6 33L4 30L-6 30L-6 36L-18 36Z"), &m(-0.5, 1.0), MILK.shade);
                s.fill(&Path::svg("M-20 -40L14 -42L14 -33L-20 -31Z"), &m(-0.5, 1.0), RASPBERRY.light);
            }
            _ => {
                // A 2, which isn't ready.
                let two = word(&STALKS, "2", 0.0);
                let cap = 34.0;
                s.say(&two, (x, y), cap, Set::Middle, MILK.light);
                s.fill(&Path::ribbon(&[(x, y + cap - 1.0), (x + 3.0, y + cap + 10.0), (x - 1.0, y + cap + 22.0)], |k| 3.0 * (1.0 - k) + 0.5), &Map::ID, MILK.shade);
                for side in [-1.0f32, 1.0] {
                    leaf(s, &Leaf { kind: Kind::Lance, at: (x, y - 1.0), turn: -FRAC_PI_2 + side * 0.55, long: 20.0, wide: 11.0, bend: side * 0.5, tilt: 0.0, dye: FLAMINGO }, &Map::ID);
                }
            }
        }
    }

    /// What color a ripe letter is at each place: its shoulders one, and paler down to its tip; in the shade down its right; and ringed, a little.
    fn ripen(&self, s: &Stage, i: usize) -> impl Fn(f32, f32) -> (Rgb, f32) {
        let (on, k, wide) = (&self.covered, s.k, s.w);
        let at = move |x: f32, y: f32| {
            let (x, y) = (x * k, y * k);
            if x < 0.0 || y < 0.0 || x as usize >= wide { 0.0 } else { on.get(y as usize * wide + x as usize).copied().unwrap_or(0.0) }
        };
        let [_, t, _, b] = self.letters.get(i).map_or([0.0; 4], Path::bounds);
        let [top, middle, tip] = self.skin;
        let who = i as f32 * 2.3;
        move |x: f32, y: f32| {
            let over = |line: f32| (y - line + 0.5).clamp(0.0, 1.0);
            let first = over(lerp(t, b, 0.17) + (x * 0.09 + who).sin() * 4.0 + (x * 0.23).sin() * 1.5);
            let second = over(lerp(t, b, 0.66) + (x * 0.07 + who * 2.0).sin() * 8.0 + (x * 0.31).sin() * 2.0);
            let lit = at(x + 13.0, y + 2.0);
            let of = |d: Dye| mix(d.shade, d.light, lit);
            let c = mix(mix(of(top), of(middle), first), of(tip), second);
            // Rings: short ones, in from an edge.
            let row = ((y - t) / 19.0).floor();
            let line = t + row * 19.0 + 9.0 + 5.0 * (row * 2.7 + who).sin();
            let ring = (1.6 - (y - line).abs()).clamp(0.0, 1.0);
            let side = 7.0 + 6.0 * (row * 1.9 + who).sin();
            let ring = if ring > 0.0 && (at(x - side, y) < 0.5 || at(x + side * 1.6, y) < 0.5) { ring } else { 0.0 };
            (mix(c, if second > 0.5 { tip.shade } else { middle.shade }, ring), 1.0)
        }
    }

    /// What's above the ground of the letter whose crown it is, `f` frames after it began to grow, `pulled` together by whoever's got hold of it.
    fn crown(&self, s: &mut Stage, i: usize, f: f32, open: f32, pulled: f32, m: &Map) {
        let Some((_, at)) = CROWNS.get(i) else { return };
        let at = Harvest::put().at(*at);
        let of = |n: u32, what: u32| chance(self.seed ^ (i as u32 * 16 + n), what);
        let (stalk, dye) = if self.skin[0] == RASPBERRY { (RASPBERRY, FLAMINGO) } else { (FLAMINGO, RASPBERRY) };
        for (n, lean) in [(0u32, -0.62f32), (1, 0.62), (2, 0.04)] {
            let f = f - n as f32 * 1.5;
            if f <= 0.0 {
                continue;
            }
            // The first of them's got a label beside it.
            let lean = if i == 0 && n == 0 { -0.3 } else { lean + 0.3 * (of(n, 40) - 0.5) } * (1.0 - 0.8 * pulled);
            let up = (at.1 - SOIL + 6.0 + 26.0 * of(n, 41)) * (1.0 + 0.12 * pulled) / lean.cos();
            let up = up * out(f / 11.0);
            // Up out of the ground, and over.
            let line: Vec<P> = (0..=8).scan(at, |p, k| {
                let here = *p;
                let a = -FRAC_PI_2 + lean * (0.25 + 1.3 * k as f32 / 8.0);
                *p = (p.0 + a.cos() * up / 8.0, p.1 + a.sin() * up / 8.0);
                Some(here)
            }).collect();
            s.fill(&Path::ribbon(&line, |k| 8.0 - 4.0 * k), m, if n == 1 { stalk.shade } else { stalk.light });
            let Some(end) = line.last() else { continue };
            let l = Leaf { kind: self.kind, at: *end, turn: -FRAC_PI_2 + lean * 1.7, long: 88.0 + 20.0 * of(n, 42), wide: 66.0 * (1.0 - 0.45 * pulled), bend: lean.signum() * 0.6 * (1.0 - pulled), tilt: 0.6 * lean.signum(), dye };
            leaf(s, &l.at_age(f.min(open + 6.0) - 8.0), m);
        }
    }

    /// The hairs down a letter's sides and off its feet, `long` of each; and with a white end, once they've snapped.
    fn hairs(&self, s: &mut Stage, i: usize, long: f32, snapped: bool, m: &Map) {
        let Some(letter) = self.letters.get(i) else { return };
        let Some(run) = letter.runs.first() else { return };
        let [_, t, _, b] = letter.bounds();
        let n = run.len();
        for k in (0..n).step_by(4) {
            let (a, p, c) = (run[(k + n - 1) % n], run[k], run[(k + 1) % n]);
            let of = |what: u32| chance(self.seed ^ (i * 512 + k) as u32, what);
            let (dx, dy) = (c.0 - a.0, c.1 - a.1);
            let l = dx.hypot(dy).max(1e-6);
            let (nx, ny) = (dy / l, -dx / l);
            let deep = (p.1 - t) / (b - t).max(1.0);
            // None above its shoulders, and the longest off its feet.
            let foot = ny > 0.8 && deep > 0.6;
            if deep < 0.34 || ny < -0.3 || (of(50) < 0.45 && !foot) {
                continue;
            }
            let l = if foot { 20.0 + 26.0 * of(51) } else { 7.0 + 12.0 * of(51) } * long;
            let (x, y) = (nx * l, ny * l + l * 0.45);
            let end = (p.0 + x, p.1 + y);
            s.fill(&Path::ribbon(&[(p.0 - nx * 2.0, p.1 - ny * 2.0), (p.0 + x * 0.55, p.1 + y * 0.35), end], |k| if foot { 5.0 * (1.0 - k) + 0.7 } else { 2.0 * (1.0 - k) + 0.8 }), m, if foot { MILK.light } else { MILK.shade });
            if snapped {
                s.fill(&Path::circle(end, 1.8), m, MILK.light);
            }
        }
    }

    fn lay(&mut self, s: &mut Stage, t: f32, air: &Air) {
        let time = t + 1.1;
        let f = time / FRAME;
        // The first picture has enough to do, and there's no ground on it yet.
        if f < 0.4 {
            return;
        }
        self.ready(s, time);
        let out_by = (time - OUT) / FRAME;
        let gives = (time - GIVES) / FRAME;
        if t < -0.5 {
            // A root a frame, and each brings its own piece of the ground down with it, and of the sky up.
            for (track, n) in &self.roots {
                let k = (f - n) / 12.0;
                if k > 0.0 {
                    self.ground(s, track.place(0.0).0.0, k);
                }
            }
        } else if out_by < 0.0 {
            if s.pixels().len() == self.soil.len() {
                s.pixels_mut().copy_from_slice(&self.soil);
            }
        } else if gives < 0.0 {
            // It's out, and the next video's where it was.
            if let Some(holed) = &mut self.holed {
                holed.lay(s);
            }
        } else {
            for (clod, (at, late, _)) in self.clods.iter().zip(&self.lumps) {
                let f = gives - late;
                if f < 14.0 {
                    let spin = chance(self.seed ^ at.0 as u32, at.1 as u32) - 0.5;
                    clod.lay(s, &falling(*at, f, spin * 1.6, spin * 3.0));
                }
            }
            // There's nothing holding the sky up.
            if let Some(sky) = self.sky.as_ref().filter(|_| gives < 20.0) {
                sky.lay(s, &falling((460.0, 40.0), gives - 5.0, 0.16, 0.0));
            }
        }
        for (track, n) in &self.roots {
            // White as it comes, and like the ground it's in by and by.
            let old = span(f, *n + 14.0, 8.0);
            if f > *n && old < 1.0 {
                let k = smooth((f - n) / 12.0);
                root(s, track, 14.0 + 640.0 * k, self.seed, mix(MILK.shade, WOOD, old));
            }
        }
        // The letters: thin at first, fatter by a kick at a time, and then there's no keeping them in.
        let late = on_beat(air, t, 0.68 - 1.1);
        let thin = (time - 0.3) / FRAME;
        let fat = 0.05 + [(0.68f32, 0.2f32), (0.90, 0.3), (1.12, 0.5)].iter().map(|(at, by)| by * past(span(time, at + late, 6.0 * FRAME), 1.8)).sum::<f32>();
        let stubborn = (chance(self.seed, 43) * 3.0) as usize % 3;
        // One play in twelve, all that comes away with the second tug is one's leaves.
        let bald = (chance(self.seed, 44) < 1.0 / 12.0).then_some(stubborn);
        if thin <= 0.0 {
            return;
        }
        let Some(ripe) = &self.ripe else { return };
        for (i, letter) in self.letters.iter().enumerate() {
            let tug = |at: f32, by: f32| {
                let f = (time - at) / FRAME - i as f32 * 0.4;
                by * (smooth(f / 2.0) - smooth((f - 2.6) / 2.4))
            };
            let pulled = tug(TUG, 1.0).max(tug(TUGS, 1.0)).max(span(time, OUT - 0.1, 0.1));
            let gone = (out_by - if i == stubborn { 4.0 } else { i as f32 * 0.7 }).max(0.0);
            if gone > 9.0 {
                continue;
            }
            let up = tug(TUG, 14.0) + tug(TUGS, 22.0) + 7.0 * gone + 8.5 * gone * gone;
            let m = Map::shift(0.0, -up);
            let whole = fat > 0.99;
            let piece = self.pulled.get(i).filter(|_| whole);
            if out_by < 0.0 && whole {
                // What's round it's darker, and there's a hole under it while it's up.
                s.fill(&rim(letter, 3.0), &Map::ID, LOAM.shade);
            }
            if fat > 0.7 && piece.is_none() {
                self.hairs(s, i, if gone > 0.0 { 0.55 } else { smooth((fat - 0.7) / 0.3) }, gone > 0.0, &m);
            }
            for (k, (owner, _)) in CROWNS.iter().enumerate() {
                if *owner == i {
                    let off = if bald == Some(i) { ((time - TUGS) / FRAME - 2.0).max(0.0) } else { 0.0 };
                    let m = if off > 0.0 { Map::shift(0.0, -up - 7.0 * off - 6.0 * off * off) } else { m };
                    self.crown(s, k, (time - 0.45) / FRAME, (time - 0.72 - late) / FRAME, pulled, &m);
                }
            }
            if let Some([held, off]) = piece {
                if gone > 0.0 { off } else { held }.lay(s, &m);
                continue;
            }
            let dyed = |x: f32, y: f32| {
                let (c, at) = seen(ripe, x, y + up);
                (c, self.covered.get(at).copied().unwrap_or(0.0))
            };
            if whole {
                s.each(letter, &m, How::Over, dyed);
            } else {
                let wide = 0.36 * CROP.1 * fat;
                let mut path = Path::default();
                for line in &self.lines[i] {
                    let n = ((line.len() as f32 * out(thin / 14.0)) as usize).clamp(2, line.len().max(2));
                    path = path.and(Path::ribbon(line.get(..n).unwrap_or(line), |_| wide));
                }
                s.each(&path, &m, How::Over, dyed);
            }
        }
        self.label(s, time, gives);
        // What the ground throws up as they go.
        if (0.0..22.0).contains(&out_by) {
            for i in 0..26u32 {
                let of = |what: u32| chance(self.seed ^ i.wrapping_mul(977), what);
                let at = Harvest::put().at(CROWNS[i as usize % 4].1);
                let f = out_by - 2.0 * of(60);
                let (x, y) = (at.0 + (of(61) - 0.5) * 50.0 + (of(61) - 0.5) * 14.0 * f, SOIL + 14.0 * of(62) - (9.0 + 13.0 * of(63)) * f + 1.5 * f * f);
                if f > 0.0 {
                    let r = 3.0 + 7.0 * of(64);
                    // No two sides of a crumb are as long.
                    let turn = f * 0.4 + of(65) * 6.0;
                    let crumb = Path::of((0..7u32).map(|k| (turn + k as f32 * TAU / 7.0, r * (0.65 + 0.5 * of(70 + k)))).map(|(a, r)| (x + a.cos() * r, y + a.sin() * r)).collect());
                    s.fill(&crumb, &Map::ID, if i % 3 == 0 { LOAM.light } else { LOAM.shade });
                }
            }
        }
    }

    /// The ground a root brings with it, round (`x`, the top of it), `k` of the way there: all of it's there already, and it's a leaf's shape
    /// that it's seen through, up into the sky and down.
    fn ground(&self, s: &mut Stage, x: f32, k: f32) {
        let (wide, scale) = (s.w, s.k);
        if s.pixels().len() != self.soil.len() {
            return;
        }
        let (w, up, low) = (53.0 * out(k * 1.7), 260.0 * out(k * 1.1), 20.0 + 640.0 * smooth(k) + 900.0 * smooth(k).powi(4));
        let rows = s.pixels_mut().chunks_exact_mut(wide * 4).zip(self.soil.chunks_exact(wide * 4));
        for (y, (to, from)) in rows.enumerate() {
            let v = (y as f32 + 0.5) / scale - SOIL;
            let u = if v < 0.0 { -v / up } else { v / low };
            if u >= 1.0 {
                continue;
            }
            // Its one end's round and its other's drawn out.
            let half = w * if v < 0.0 { (1.0 - u * u).powf(0.7) } else { (1.0 - u.powf(1.7)).powf(0.85) };
            let (l, r) = ((x - half) * scale, (x + half) * scale);
            let (first, end) = ((l.max(0.0)) as usize, (r.ceil().max(0.0) as usize).min(wide));
            let (Some(to), Some(from)) = (to.get_mut(first * 4..end * 4), from.get(first * 4..end * 4)) else { continue };
            // All of it but the pixels its edges are in.
            let (inner, outer) = ((l.ceil().max(0.0) as usize).max(first) - first, (r.max(0.0) as usize).min(end).max(first) - first);
            if inner < outer {
                to[inner * 4..outer * 4].copy_from_slice(&from[inner * 4..outer * 4]);
            }
            for i in (0..inner.min(end - first)).chain(outer.max(inner)..end - first) {
                let at = (first + i) as f32;
                let much = ((at + 1.0).min(r) - at.max(l)).clamp(0.0, 1.0);
                for c in i * 4..i * 4 + 3 {
                    to[c] = lerp(f32::from(to[c]), f32::from(from[c]), much) as u8;
                }
            }
        }
    }

    /// What's been sown, on a label: it's been dropped in there, and sticks.
    fn label(&self, s: &mut Stage, time: f32, gives: f32) {
        let f = (time - 0.62) / FRAME;
        if f <= 0.0 || s.small() || gives > 24.0 {
            return;
        }
        let foot = (100.0, 148.0);
        let long = -3.0 * (9.0 - f).max(0.0).powi(2) * if f < 9.0 { 1.0 } else { 0.0 };
        let m = Map::shift(-foot.0, -foot.1).then(Map::turn(-0.09 + 0.10 * rung((f - 9.0) * FRAME, 5.0, 9.0) * if f >= 9.0 { 1.0 } else { 0.0 })).then(Map::shift(foot.0, foot.1 + long));
        let m = m.then(falling(foot, gives - 3.0, -0.4, -1.0));
        s.fill(&Path::of(vec![(92.0, 80.0), (108.0, 80.0), (108.0, 132.0), (100.0, 148.0), (92.0, 132.0)]), &m, MILK.shade);
        s.fill(&Path::round(55.0, 43.0, 90.0, 48.0, 5.0), &m, MILK.shade);
        s.fill(&Path::round(55.0, 43.0, 90.0, 44.0, 5.0), &m, MILK.light);
        let lines = look::wrapped(&STALKS, t::MOTTO.t(), 5.5, 0.04);
        let n = lines.len().clamp(1, 3) as f32;
        let cap = lines.iter().map(|l| 78.0 / l.wide.max(1.0)).fold(14.0f32, f32::min).min(34.0 / (n * 1.4));
        for (i, line) in lines.iter().take(3).enumerate() {
            let y = 66.0 - (n * 1.4 - 0.4) * cap / 2.0 + i as f32 * cap * 1.4;
            s.fill(&line.path().moved(&put(100.0 - line.wide * cap / 2.0, y, cap, 0.0)), &m, RASPBERRY.shade);
        }
    }
}

/// A taproot, `to` of the way down its track, with hairs.
fn root(s: &mut Stage, track: &Track, to: f32, seed: u32, ink: Rgb) {
    let long = track.long().max(1.0);
    let n = 24;
    let to = to.min(long);
    let line: Vec<P> = (0..=n).map(|i| track.place(to * i as f32 / n as f32).0).collect();
    let mut far = 46.0;
    let mut i = 0u32;
    while far < to - 14.0 && i < 40 {
        let (at, way) = track.place(far);
        let side = if i % 2 == 0 { 1.0 } else { -1.0 };
        let l = (10.0 + 22.0 * chance(seed ^ i, 30)) * ((to - far) / 60.0).min(1.0);
        let a = way + side * 0.9;
        s.fill(&Path::ribbon(&[at, (at.0 + a.cos() * l * 0.6, at.1 + a.sin() * l * 0.6), (at.0 + (a - side * 0.25).cos() * l, at.1 + (a - side * 0.25).sin() * l)], |k| 2.2 * (1.0 - k) + 0.6), &Map::ID, ink);
        far += 26.0 + 14.0 * chance(seed ^ i, 31);
        i += 1;
    }
    s.fill(&Path::ribbon(&line, |k| 6.5 * (1.0 - k * to / long * 0.6) * (1.0 - k * k * 0.8) + 0.8), &Map::ID, ink);
}

// --- The name, as she grows it ------------------------------------------------------------------------------------------------------------

/// The channel's name as she grows it, a capital 1 tall: a shoot that goes up, over and back to itself; two stems, and what the left one holds
/// on to the right one by; and one more. All of them thicker at their ends, as stalks are.
struct Name {
    parts: [Path; 3],
    /// What tells one part of it from another where they cross.
    lines: Path,
    /// The lines it grows along, and how thick each gets.
    grows: Vec<(Vec<P>, f32)>,
    /// What's in the eye of the first.
    dew: Path,
    /// The last one's flag, when it's open.
    flag: Leaf,
}

fn name() -> &'static Name {
    static NAME: OnceLock<Name> = OnceLock::new();
    NAME.get_or_init(|| {
        let shoot = Path::svg("M-.02 .24C.08 .25 .20 .24 .41 .24A.38 .38 0 0 1 .41 1C.37 1.005 .33 1.0 .30 .985C.30 1.12 .31 1.24 .335 1.36H-.035C0 1.10 .01 .60 -.02 .24Z");
        let shoot = less(shoot, &look::logo().drop);
        let two = Path::svg("M.835 0H1.185C1.16 .12 1.155 .24 1.155 .35H1.355C1.355 .24 1.35 .12 1.325 0H1.675C1.645 .30 1.645 .70 1.675 1H1.325C1.35 .88 1.355 .75 1.355 .63H1.155C1.155 .75 1.16 .88 1.185 1H.835C.865 .70 .865 .30 .835 0Z");
        // Its flag's a leaf, so there's no corner to it there.
        let one = Path::svg("M2.12 0H2.305C2.275 .30 2.275 .70 2.305 1H1.955C1.985 .70 1.99 .40 1.98 .20Z");
        // Where the shoot comes back behind its stem, and where the hold goes round: once and a half.
        let gap = |points: &[P]| Path::ribbon(points, |_| 0.034);
        let lines = gap(&[(0.30, 0.99), (0.292, 0.86), (0.30, 0.76), (0.335, 0.68)])
            .and(gap(&[(1.34, 0.345), (1.50, 0.315), (1.66, 0.25)]))
            .and(gap(&[(1.34, 0.635), (1.50, 0.59), (1.66, 0.50)]))
            .and(gap(&[(1.34, 0.81), (1.50, 0.775), (1.66, 0.70)]));
        let round = |points: &[P], r: f32| Track::round(points, r, 0.03, |_| 0.0).at;
        let grows = vec![
            (round(&[(0.15, 1.36), (0.15, 0.36), (0.66, 0.30), (0.66, 0.92), (0.24, 0.88)], 0.34), 0.29),
            (round(&[(1.01, 1.0), (1.01, 0.0)], 0.1), 0.30),
            (round(&[(1.50, 1.0), (1.50, 0.0)], 0.1), 0.30),
            (round(&[(1.01, 0.49), (1.40, 0.49)], 0.1), 0.28),
            (round(&[(2.13, 1.0), (2.13, 0.0)], 0.1), 0.30),
        ];
        let dew = Path::svg("M.46 .41C.49 .50 .565 .58 .565 .67A.105 .105 0 0 1 .355 .67C.355 .58 .43 .50 .46 .41Z");
        let flag = Leaf { kind: Kind::Lance, at: (2.20, -0.02), turn: PI - 0.62, long: 0.60, wide: 0.36, bend: -0.34, tilt: 0.0, dye: MILK };
        Name { parts: [shoot, two, one], lines, grows, dew, flag }
    })
}

/// The name, white, put by `m` (a capital 1 tall, which is `cap` units), and dark between its parts. It's thin till it's 0.7 `grown`, and then
/// gets its full weight; its leaf's as open as `open`.
fn named(s: &mut Stage, m: &Map, cap: f32, grown: f32, open: f32) {
    let n = name();
    if grown >= 1.0 {
        for part in &n.parts {
            s.fill(part, m, MILK.light);
        }
        if cap * s.k > 18.0 {
            s.fill(&n.lines, m, LOAM.shade);
        }
    } else {
        let thin = out(grown / 0.72);
        let fat = smooth((grown - 0.7) / 0.3);
        for (line, wide) in &n.grows {
            let to = ((line.len() as f32 * thin) as usize).clamp(2, line.len().max(2));
            let w = lerp(6.0 / cap.max(1.0), *wide, fat);
            s.fill(&Path::ribbon(line.get(..to).unwrap_or(line), |k| if thin < 1.0 { w * (1.0 - 0.5 * k) } else { w }), m, MILK.light);
        }
    }
    // Its flag's a leaf, and its drop's dew, which comes last.
    if open > 0.0 {
        let l = n.flag.at_age(open * 12.0);
        if grown >= 1.0 && cap * s.k > 18.0 {
            let [x, y] = [l.long, l.wide].map(|v| v + 0.05);
            for half in (Leaf { long: x, wide: y, at: (l.at.0 + 0.02, l.at.1 - 0.01), ..l }).halves(0.0) {
                s.fill(&half, m, LOAM.shade);
            }
        }
        for (half, c) in l.halves(2.0 / cap.max(1.0)).iter().zip([MILK.shade, MILK.light]) {
            s.fill(half, m, c);
        }
        let k = smooth(open * 1.6 - 0.6);
        if k > 0.0 {
            s.fill(&n.dew, &put(0.46, 0.66, k, 0.0).then(Map::shift(-0.46 * k, -0.66 * k)).then(*m), ICE.light);
        }
    }
}

/// How wide it is, in its capitals.
const NAMED: f32 = 2.30;

// --- Swallowed ----------------------------------------------------------------------------------------------------------------------------

/// A tree grows round the name, as they do round anything that's left against them; the log splits, and there it is.
struct Swallowed {
    seed: u32,
    /// How far each of the stage's pixels is from the name, the way wood goes, in quarters of a unit.
    far: Vec<u16>,
    /// Where each ring ends, how far out.
    rings: Vec<f32>,
    /// The name's own place in it.
    heart: Map,
    /// Where it splits: each a crooked line from the middle to past the edge, by how far round.
    cracks: Vec<Vec<P>>,
    /// As much of each as there's log to split.
    splits: Vec<Vec<P>>,
    /// How far it is on a coarser grid, which that's worked out from; and how many of the things below are made.
    coarse: Vec<f32>,
    made: usize,
    /// The heart, bark and all, and what's over and what's under where it's cut through; and each piece the log round it comes apart into.
    heartwood: Vec<Piece>,
    wedges: Vec<Piece>,
    bench: Option<Kept>,
}

/// How tall the name is in it; and how many units apart the places on the grid are.
const HEART: f32 = 122.0;
const EACH: f32 = 8.0;
/// In how many pictures it's worked out how far everything is.
const PARTS: usize = 4;
/// How far out from the name its bark is, and what's of the log falls away.
const BARK: f32 = 19.0;
/// When it splits; when it falls; and when it's cut through.
const SPLITS: f32 = 1.87;
const CUT: f32 = 3.0;
/// How long before the cut its first shoot's up.
const EARLY: f32 = 1.3;

impl Swallowed {
    fn new(s: &Stage, seed: u32) -> Swallowed {
        let of = |what: u32| chance(seed, what);
        let (x, y) = (320.0 + 80.0 * (of(1) - 0.5), 214.0 + 40.0 * (of(2) - 0.5));
        let turn = (of(3) - 0.5) * 0.21;
        let heart = Map::shift(-NAMED / 2.0, -0.6).then(put(x, y, HEART, turn));
        let all = name().parts.iter().fold(name().flag.whole(), |all, p| all.and(p.clone())).moved(&heart);
        let whole = all.bounds();
        let edges: Vec<(P, P)> = all.runs.iter().flat_map(|run| run.iter().step_by(3).zip(run.iter().step_by(3).skip(1).chain(run.first()))).map(|(a, b)| (*a, *b)).collect();
        // Wood's never quite round: it's fuller one side, and it goes round its knots.
        let knots: Vec<(P, f32)> = (0..2u32).map(|i| {
            let a = of(10 + i) * TAU;
            ((x + a.cos() * 225.0, y + a.sin() * 165.0), 22.0 + 16.0 * of(12 + i))
        }).collect();
        let wood = |p: P, d: f32| {
            let rough = smooth(d / 60.0);
            let side = 1.0 + 0.12 * ((p.1 - y).atan2(p.0 - x) - of(4) * TAU).cos() * rough;
            let bump = knots.iter().map(|(k, by)| by * (-((p.0 - k.0).powi(2) + (p.1 - k.1).powi(2)) / 1000.0).exp()).sum::<f32>();
            let d = d * side + (cloud(p.0, p.1, 470.0) - 0.5) * 34.0 * rough;
            // None so big that it's all the way in at the bark, nor so flat that a ring's all over it.
            let least = BARK + 12.0;
            (d - bump * rough).max(d.min(least) + 0.45 * (d - least).max(0.0))
        };
        // Asked every few units, and in between those by what's round it: near enough, for wood.
        let (nx, ny) = Swallowed::grid(s);
        let coarse: Vec<f32> = (0..nx * ny).map(|i| {
            let p = ((i % nx) as f32 * EACH, (i / nx) as f32 * EACH);
            let near = edges.iter().map(|(a, b)| {
                let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                let k = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / (dx * dx + dy * dy).max(1e-6)).clamp(0.0, 1.0);
                (a.0 + dx * k - p.0).powi(2) + (a.1 + dy * k - p.1).powi(2)
            }).fold(f32::MAX, f32::min).sqrt();
            let within = p.0 > whole[0] && p.0 < whole[2] && p.1 > whole[1] && p.1 < whole[3];
            if within && inside(&all, p) { -near } else { wood(p, near) }
        }).collect();
        let deep = |p: P| Swallowed::deep(&coarse, nx, p);
        // As far as there is any of it to be seen.
        let most = (0..ny - 2).flat_map(|y| coarse[y * nx..][..nx - 2].iter()).fold(0.0f32, |most, d| most.max(*d));
        // Nineteen rings, or on a set as many as there's room to see: a wide one for a good year, and together as far as the corners.
        let wides: Vec<f32> = (0..if s.small() { 7u32 } else { 19 }).map(|i| 0.55 + 1.5 * of(30 + i).powi(2)).collect();
        let sum: f32 = wides.iter().sum();
        let first = BARK + 1.0;
        let mut at = first;
        let rings = std::iter::once(first).chain(wides.iter().map(|w| {
            at += w / sum * (most + 6.0 - first);
            at
        })).collect();
        let n = 5 + (of(5) * 3.0) as usize % 3;
        let from = of(6) * TAU;
        let cracks: Vec<Vec<P>> = (0..n).map(|i| {
            let a = from + (i as f32 + 0.5 * (of(50 + i as u32) - 0.5)) / n as f32 * TAU;
            (0..=9).map(|k| {
                let r = k as f32 * 62.0;
                let off = if k == 0 { 0.0 } else { (of((60 + i * 10 + k) as u32) - 0.5) * 22.0 };
                (x + a.cos() * r - a.sin() * off, y + a.sin() * r + a.cos() * off)
            }).collect()
        }).collect();
        let splits = cracks.iter().map(|c| Track::along(c, 6.0, |_| 0.0).at.into_iter().skip_while(|p| deep(*p) < BARK + 1.0).take_while(|p| (-8.0..648.0).contains(&p.0) && (-8.0..TALL + 8.0).contains(&p.1)).collect()).collect();
        Swallowed { seed, far: vec![0; s.w * s.h], rings, heart, cracks, splits, coarse, made: 0, heartwood: Vec::new(), wedges: Vec::new(), bench: None }
    }

    /// How many places there are on the grid, across and down.
    fn grid(s: &Stage) -> (usize, usize) {
        (s.wide() as usize / EACH as usize + 3, TALL as usize / EACH as usize + 3)
    }

    /// How far `p` is from the name, by a grid `nx` places wide.
    fn deep(coarse: &[f32], nx: usize, p: P) -> f32 {
        let ny = coarse.len() / nx.max(1);
        let (u, v) = ((p.0 / EACH).clamp(0.0, nx as f32 - 1.01), (p.1 / EACH).clamp(0.0, ny as f32 - 1.01));
        let (iu, iv) = (u as usize, v as usize);
        let (fu, fv) = (u - iu as f32, v - iv as f32);
        let c = |x: usize, y: usize| coarse.get(y * nx + x).copied().unwrap_or(0.0);
        lerp(lerp(c(iu, iv), c(iu + 1, iv), fu), lerp(c(iu, iv + 1), c(iu + 1, iv + 1), fu), fv)
    }

    /// Where it's sawn through, and which way that goes.
    fn sawn(&self) -> (P, P) {
        let level = (chance(self.seed, 7) - 0.5) * 0.12;
        (self.heart.at((NAMED / 2.0, 0.56)), (level.cos(), level.sin()))
    }

    /// What there is to do before it's wanted, a part of it a picture.
    fn make(&mut self, s: &Stage, n: usize) {
        if n < PARTS {
            let (nx, _) = Swallowed::grid(s);
            let rows = s.h.div_ceil(PARTS);
            for (j, row) in self.far.chunks_exact_mut(s.w).enumerate().skip(n * rows).take(rows) {
                // Straight on along a row from each place on the grid to the next.
                let v = (j as f32 + 0.5) / s.k;
                let line: Vec<f32> = (0..nx).map(|i| Swallowed::deep(&self.coarse, nx, (i as f32 * EACH, v))).collect();
                let step = 1.0 / (s.k * EACH);
                for (i, far) in row.iter_mut().enumerate() {
                    let u = (i as f32 + 0.5) * step;
                    let at = u as usize;
                    let (Some(a), Some(b)) = (line.get(at), line.get(at + 1)) else { continue };
                    *far = ((lerp(*a, *b, u - at as f32) + 16.0).max(0.0) * 4.0) as u16;
                }
            }
            return;
        }
        let mut bench = self.bench.take().unwrap_or_else(|| Kept::new(s));
        let grain = self.grain(-99.0);
        let far = |x: f32, y: f32| {
            let (x, y) = ((x * s.k) as usize, (y * s.k) as usize);
            (usize::from(self.far.get(y * s.w + x).copied().unwrap_or(0)), self.hearty(s, x, y))
        };
        let of = |i: usize| grain.get(i).copied().unwrap_or(RASPBERRY.shade);
        if n < PARTS + 3 {
            // The heart of it: all of it, then what's to one side of the saw, then what's to the other.
            let name = name().parts.iter().fold(Path::default(), |all, p| all.and(p.moved(&self.heart)));
            let [l, t, r, b] = name.bounds();
            let round = [l - 34.0, t - 34.0, r - l + 68.0, b - t + 68.0];
            let whole = Path::rect(round[0], round[1], round[2], round[3]);
            let (at, (dx, dy)) = self.sawn();
            let past = [(0.0, 0.0), (-dy, dx), (dy, -dx)][n - PARTS];
            let whole = if n == PARTS { whole } else { before(&whole, at, past) };
            bench.draw(|on| {
                // Past where the bark ended there's still bark, as rough as it is.
                on.each(&whole, &Map::ID, How::Over, |x, y| {
                    let (i, much) = far(x, y);
                    (if i > ((BARK + 15.0) * 4.0) as usize { RASPBERRY.shade } else { of(i) }, much)
                });
                named(on, &self.heart, HEART, 1.0, 1.0);
                for (a, b) in self.across(s, at, (dx, dy)).into_iter().filter(|_| n > PARTS) {
                    // Sawn, it's white.
                    let at = |r: f32| (at.0 + dx * r - past.0 * 2.0, at.1 + dy * r - past.1 * 2.0);
                    on.fill(&Path::ribbon(&[at(a), at(b)], |_| 5.0), &Map::ID, MILK.light);
                }
            });
            if n > PARTS {
                bench.rub(&before(&Path::rect(-10.0, -10.0, 660.0, 500.0), at, (-past.0, -past.1)));
            }
            self.heartwood.push(Piece::of(&bench, round));
        } else if let Some((path, splits)) = self.wedge(n - PARTS - 3) {
            bench.draw(|on| {
                // Where it's split it's white, but not at its bark.
                for split in &splits {
                    on.fill(&Path::ribbon(split, |_| if s.small() { 16.0 } else { 5.0 }), &Map::ID, MILK.light);
                }
                on.each(&path, &Map::ID, How::Over, |x, y| {
                    let (i, much) = far(x, y);
                    (of(i), 1.0 - much)
                });
            });
            let [l, t, r, b] = path.bounds();
            self.wedges.push(Piece::of(&bench, [l - 8.0, t - 8.0, r - l + 16.0, b - t + 16.0]));
        }
        bench.clear();
        self.bench = Some(bench);
    }

    /// One piece of the log, and what's split on either side of it.
    fn wedge(&self, i: usize) -> Option<(Path, [Vec<P>; 2])> {
        let n = self.cracks.len().max(1);
        let (a, b) = (self.cracks.get(i)?, self.cracks.get((i + 1) % n)?);
        let wedge = Path::of(a.iter().chain(b.iter().rev()).copied().collect());
        let wedge = [((0.0, 0.0), (-1.0, 0.0)), ((640.0, 0.0), (1.0, 0.0)), ((0.0, 0.0), (0.0, -1.0)), ((0.0, TALL), (0.0, 1.0))].iter().fold(wedge, |w, (at, n)| before(&w, *at, *n));
        Some((wedge, [i, (i + 1) % n].map(|i| self.splits.get(i).cloned().unwrap_or_default())))
    }

    /// The colors there are, by how far from the name, in quarters of a unit from 16 inside it; a lump in them `pulse` units out.
    fn grain(&self, pulse: f32) -> Vec<Rgb> {
        let last = self.rings.len().saturating_sub(1).max(1) as f32;
        let end = self.rings.last().copied().unwrap_or(0.0);
        let hard: Vec<Rgb> = (0..((end + 40.0) * 4.0) as usize + 80).map(|i| {
            let d = i as f32 / 4.0 - 16.0;
            let d = d - 4.0 * (1.0 - ((d - pulse) / 34.0).abs()).max(0.0);
            if d < BARK {
                // Bark: what's nearest the name's still wood.
                return if d < 1.6 { LOAM.shade } else if d < 9.0 { APRICOT.light } else if d < 11.5 { APRICOT.shade } else if d < 13.0 { LOAM.shade } else { RASPBERRY.shade };
            }
            let k = self.rings.iter().position(|r| d < *r).unwrap_or(self.rings.len());
            let (from, to) = (self.rings.get(k.wrapping_sub(1)).copied().unwrap_or(0.0), self.rings.get(k).copied().unwrap_or(end + 40.0));
            let dye = match k as f32 / last {
                k if k < 0.32 => FLAMINGO,
                k if k < 0.62 => APRICOT,
                _ => RASPBERRY,
            };
            // Four units of dark between one year and the next, and the end of each year's darker.
            let dark = if last < 10.0 { 11.0 } else { 3.6f32.min((to - from) * 0.4) };
            if d > to - dark { LOAM.shade } else if d > lerp(from, to - dark, 0.62) { dye.shade } else { dye.light }
        }).collect();
        // A unit's worth of each next to each other: its edges are no harder than anybody else's.
        (0..hard.len()).map(|i| {
            let near = hard.get(i.saturating_sub(2)..(i + 2).min(hard.len())).unwrap_or(&[]);
            [0, 1, 2].map(|c| (near.iter().map(|p| u32::from(p[c])).sum::<u32>() / near.len().max(1) as u32) as u8)
        }).collect()
    }

    fn lay(&mut self, s: &mut Stage, t: f32, air: &Air) {
        let time = t + EARLY;
        if self.far.len() != s.w * s.h {
            return;
        }
        let split = (time - SPLITS) / FRAME;
        // What it's to come apart into's made while nothing else is going on.
        let due = |n: usize| if n < PARTS { (0.36, 1.0) } else { (SPLITS, SPLITS - EARLY - 0.05) };
        self.made = ahead(self.made, PARTS + 3 + self.cracks.len(), time, due, |n| self.make(s, n));
        if split < 0.0 {
            // A ring a frame.
            let whole = self.rings.len().saturating_sub(1);
            let n = ((time - 0.5) / FRAME * whole as f32 / 19.0).clamp(0.0, whole as f32);
            let k = n as usize;
            let ring = |k: usize| self.rings.get(k).or(self.rings.last()).copied().unwrap_or(0.0);
            let out_to = if n <= 0.0 { BARK * smooth((time - 0.38) / 0.12) - 0.1 } else { lerp(ring(k), ring(k + 1), n.fract()) };
            // A kick goes out through them.
            let pulse = if t > -0.15 { air.cue.far * air.beat * 620.0 } else { -99.0 };
            let table: Vec<[u8; 4]> = self.grain(pulse).iter().map(|[r, g, b]| [*b, *g, *r, 255]).collect();
            // A dark edge to it, while there's still something to be seen past it.
            let limit = ((out_to + 16.0) * 4.0) as usize;
            let edge = limit.saturating_sub(12);
            let dark = [LOAM.shade[2], LOAM.shade[1], LOAM.shade[0], 255];
            let s_k = s.k;
            if out_to > 0.0 {
                for (p, far) in s.pixels_mut().as_chunks_mut::<4>().0.iter_mut().zip(&self.far) {
                    let i = usize::from(*far);
                    if i < limit || k >= whole {
                        let c = if i >= edge && k < whole { dark } else { table.get(i).copied().unwrap_or(dark) };
                        // Its very edge is a pixel that's half and half.
                        let much = if k >= whole { 1.0 } else { ((limit - i) as f32 / 4.0 * s_k).min(1.0) };
                        *p = if much >= 1.0 { c } else { [0, 1, 2, 3].map(|n| lerp(f32::from(p[n]), f32::from(c[n]), much) as u8) };
                    }
                }
            }
            named(s, &self.heart, HEART, time / (12.0 * FRAME), (time - 0.3) / 0.36);
            return;
        }
        // What's left stands there, until that's sawn through too.
        let cut = (time - CUT) / FRAME;
        let (middle, (dx, dy)) = self.sawn();
        let level = dy.atan2(dx);
        let [whole, low, high] = self.heartwood.as_slice() else { return };
        if cut < 1.0 {
            whole.lay(s, &Map::ID);
        } else {
            for (piece, n, late) in [(low, (-dy, dx), 6.0f32), (high, (dy, -dx), 0.0)] {
                let f = cut - 1.0 - late;
                if f <= 18.0 {
                    piece.lay(s, &falling((middle.0, middle.1 - n.1 * 50.0), f, if late > 0.0 { 0.16 } else { -0.2 }, if late > 0.0 { 1.0 } else { -1.4 }));
                }
            }
        }
        if (0.0..1.0).contains(&cut) {
            let at = |r: f32| (middle.0 + dx * r, middle.1 + dy * r);
            s.fill(&Path::ribbon(&[at(-240.0), at(240.0)], |k| 5.0 * (1.0 - (2.0 * k - 1.0).powi(4)) + 1.0), &Map::ID, MILK.light);
            cut_end(s, at(-240.0), 12.0, level, &Map::ID);
            cut_end(s, at(240.0), 12.0, level, &Map::ID);
        }
        // One play in twelve there's a piece that doesn't see it's to go.
        let n = self.cracks.len();
        let slow = (chance(self.seed, 8) < 1.0 / 12.0).then(|| (chance(self.seed, 9) * n as f32) as usize);
        let c = self.heart.at((NAMED / 2.0, 0.6));
        for i in 0..n {
            let (Some(a), Some(b), Some(wedge)) = (self.cracks.get(i), self.cracks.get((i + 1) % n), self.wedges.get(i)) else { continue };
            let (Some(p), Some(q)) = (a.get(4), b.get(4)) else { continue };
            let mid = ((p.0 + q.0) / 2.0, (p.1 + q.1) / 2.0);
            let way = (mid.1 - c.1).atan2(mid.0 - c.0);
            // They open, a crack a frame, and then go one after another, the lowest first.
            let opened = 9.0 * out((split - i as f32) / 5.0);
            let fell = split - 8.0 - 3.5 * (1.0 - way.sin()) - if slow == Some(i) { 15.0 } else { 0.0 };
            if fell > 20.0 {
                continue;
            }
            let m = Map::shift(way.cos() * opened, way.sin() * opened).then(falling(mid, fell, 0.36 * way.cos(), 2.6 * way.cos()));
            wedge.lay(s, &m);
        }
    }

    /// From where to where along a line through `at` the name and its bark are.
    fn across(&self, s: &Stage, at: P, (dx, dy): P) -> Vec<(f32, f32)> {
        let mut out: Vec<(f32, f32)> = Vec::new();
        let mut from = None;
        for i in -110..=110 {
            let r = i as f32 * 3.0;
            let (x, y) = ((at.0 + dx * r) * s.k, (at.1 + dy * r) * s.k);
            let on = x >= 0.0 && y >= 0.0 && (x as usize) < s.w && self.far.get(y as usize * s.w + x as usize).is_some_and(|f| f32::from(*f) < (BARK + 14.0) * 4.0);
            match (on, from) {
                (true, None) => from = Some(r),
                (false, Some(a)) => {
                    out.push((a, r));
                    from = None;
                }
                _ => {}
            }
        }
        out
    }

    /// How much of a place is the heart's, 1, and not the log's, 0: its bark's rough.
    fn hearty(&self, s: &Stage, x: usize, y: usize) -> f32 {
        let d = f32::from(self.far.get(y * s.w + x).copied().unwrap_or(0)) / 4.0 - 16.0;
        if (d - BARK).abs() > 5.0 + 1.0 / s.k {
            return if d < BARK { 1.0 } else { 0.0 };
        }
        let (u, v) = (x as f32 / s.k, y as f32 / s.k);
        ((BARK + (cloud(u, v, 60.0) - 0.5) * 7.0 - d) * s.k.min(1.0) + 0.5).clamp(0.0, 1.0)
    }

}

// --- What's said, on what grows -----------------------------------------------------------------------------------------------------------

/// `text` in lines about `wide` capitals long, whatever it's written in: where there are no spaces it's cut anywhere.
fn lines_of(text: &str, wide: f32) -> Vec<Rc<Word>> {
    let long = word(look::cast_for(text, &STALKS), text, 0.0).wide;
    if text.split_whitespace().count() > 1 || long <= wide {
        return look::wrapped(&STALKS, text, wide, 0.0);
    }
    let all: Vec<char> = text.trim().chars().collect();
    let each = all.len().div_ceil((long / wide.max(1.0)).ceil().max(1.0) as usize).max(1);
    all.chunks(each).map(|c| c.iter().collect::<String>()).map(|l| word(look::cast_for(&l, &STALKS), &l, 0.0)).collect()
}

/// A leaf with words on it: they grow as it does, and go where it goes. Its rib's low, for there to be room.
struct Page {
    leaf: Leaf,
    /// To the left of its stem, and not to the right.
    left: bool,
    words: Path,
    /// How far along it they end: that's where its tip begins.
    ends: f32,
    ink: Rgb,
}

impl Page {
    /// How far under its rib it goes, of how far over it.
    const UNDER: f32 = 0.36;
    /// How much longer it is than what's on it, in capitals: most of that's its tip.
    const SPARE: f32 = 3.3;

    /// `text`, its capitals `cap` tall or less, on a leaf no longer than `most`, from `at`.
    fn new(text: &str, at: P, left: bool, cap: f32, most: f32, dye: Dye, ink: Rgb) -> Page {
        let room = most - cap * Page::SPARE;
        let all = word(look::cast_for(text, &STALKS), text, 0.0);
        // More lines, where it'd be too small in one.
        let sizes = [1.0f32, 0.76, 0.62];
        let tried = sizes.iter().enumerate().map(|(i, k)| {
            let lines = if i == 0 { vec![all.clone()] } else { lines_of(text, all.wide / (i + 1) as f32 * 1.12) };
            let size = (room / lines.iter().map(|w| w.wide).fold(1.0, f32::max)).min(cap * k);
            (lines, size)
        });
        let mut best: Option<(Vec<Rc<Word>>, f32)> = None;
        for (lines, size) in tried {
            if best.as_ref().is_none_or(|b| b.1 < cap * 0.68 && size > b.1 * 1.05) && lines.len() < 4 {
                best = Some((lines, size));
            }
        }
        let (lines, size) = best.unwrap_or((vec![all], cap));
        let n = lines.len() as f32;
        let wide = lines.iter().map(|w| w.wide).fold(0.0, f32::max) * size;
        let deep = size * 1.45 * n + cap * 0.62;
        let long = (wide + cap * Page::SPARE).max(deep * 2.4);
        let mut words = Path::default();
        for (i, line) in lines.iter().enumerate() {
            let up = 0.36 * size + (n - 1.0 - i as f32) * size * 1.45;
            // Along it and out from its rib, as `Leaf::place` has it.
            for l in &line.letters {
                for run in &l.path.runs {
                    words.runs.push(run.iter().map(|(x, y)| {
                        let (x, y) = ((long - wide) * if left { 0.70 } else { 0.30 } + (l.x + x) * size, -up - (1.0 - y) * size);
                        if left { ((long - x) / long, -y / deep) } else { (x / long, y / deep) }
                    }).collect());
                }
            }
        }
        let leaf = Leaf { kind: Kind::Lance, at, turn: if left { PI + 0.07 } else { -0.07 }, long, wide: deep, bend: if left { -0.15 } else { 0.15 }, tilt: 0.0, dye };
        Page { leaf, left, words, ends: ((long - wide) * 0.30 + wide) / long, ink }
    }

    /// It, `f` frames after it began to grow, put by `m`; cut off if `cut`.
    fn lay(&self, s: &mut Stage, f: f32, stem: Dye, cut: bool, m: &Map) {
        static EDGES: OnceLock<[Vec<P>; 2]> = OnceLock::new();
        let [over, under] = EDGES.get_or_init(|| {
            // Its belly's by its stalk, and its tip's drawn out past what's on it.
            ["M0 0C-.01 -.44 .02 -.92 .13 -1C.28 -1.09 .52 -1.08 .68 -.98C.79 -.90 .84 -.34 1 0", "M0 0C.01 .16 .05 .33 .20 .355C.42 .38 .60 .35 .74 .26C.85 .18 .92 .07 1 0"].map(|d| Path::svg(d).runs.into_iter().next().unwrap_or_default())
        });
        if f <= 0.0 {
            return;
        }
        let l = self.leaf.at_age(f);
        let up = if self.left { -1.0 } else { 1.0 };
        let gap = 1.0 / l.wide.max(1.0);
        let along = |u: f32| if u < 0.7 { u / 0.7 * self.ends } else { lerp(self.ends, 1.0, (u - 0.7) / 0.3) };
        let half = |edge: &[P], side: f32| Path::of(edge.iter().map(|(u, v)| l.place(along(*u), v * up + side * gap * up * ((1.0 - u) * 9.0).min(1.0))).chain((1..12).map(|i| 1.0 - i as f32 / 12.0).map(|u| l.place(u, side * gap * up))).collect());
        // Its stalk, from the stem.
        let (sin, cos) = l.turn.sin_cos();
        let foot = (l.at.0 - cos * 13.0, l.at.1 - sin * 13.0);
        let from = if cut { (l.at.0 - cos * 8.0, l.at.1 - sin * 8.0) } else { foot };
        s.fill(&Path::ribbon(&[from, l.place(0.06, 0.0)], |k| 5.0 - 2.0 * k), m, stem.shade);
        s.fill(&half(over, -1.0), m, l.dye.light);
        s.fill(&half(under, 1.0), m, l.dye.shade);
        let words = Path { runs: self.words.runs.iter().map(|run| run.iter().map(|(u, v)| l.place(*u, *v)).collect()).collect() };
        s.fill(&words, m, self.ink);
        if cut {
            cut_end(s, from, 9.0, l.turn, m);
        }
    }
}

/// A song's lines, on a stem of their own.
struct Shoots {
    /// Whose they are: they're made again if it's changed.
    of: (String, bool),
    stem: Track,
    /// Each page, how far up the stem it is, and how many frames after the stem's begun it is it begins.
    pages: Vec<(Page, f32)>,
    /// What's on the stem and says nothing.
    leaves: Vec<(f32, Leaf)>,
}

impl Shoots {
    fn key(lines: &Lines) -> (String, bool) {
        (format!("{}\n{}\n{}\n{}", lines.title, lines.artist, lines.source, lines.by), lines.closing)
    }

    fn new(lines: &Lines, seed: u32) -> Shoots {
        let of = |what: u32| chance(seed, what);
        let mut pages = Vec::new();
        let mut leaves = Vec::new();
        let spare = |track: &Track, far: f32, side: f32, long: f32, dye: Dye| {
            let (at, way) = track.place(far);
            (far, Leaf { kind: Kind::Heart, at, turn: way + side * 0.85, long, wide: long * 0.74, bend: side * 0.5, tilt: 0.2, dye })
        };
        let stem;
        if lines.closing {
            // A small tree of them, up the middle.
            let x = 318.0;
            stem = Track::along(&[(x + 6.0, 500.0), (x - 4.0, 360.0), (x + 4.0, 220.0), (x, 96.0)], 4.0, |d| (d / 46.0).sin() * 3.0);
            let of = [(lines.source, 24.0f32, 11.0f32, 250.0f32, MILK, LOAM.shade), (lines.by, 92.0, 13.0, 270.0, ICE, LOAM.shade), (lines.artist, 158.0, 18.0, 270.0, LOAM, MILK.light), (lines.title, 230.0, 26.0, 274.0, RASPBERRY, MILK.light)];
            let mut side = false;
            for (text, up, cap, most, dye, ink) in of {
                if text.trim().is_empty() {
                    continue;
                }
                let far = up + 92.0;
                let (at, _) = stem.place(far);
                side = !side;
                pages.push((Page::new(text.trim(), (at.0 + if side { -15.0 } else { 15.0 }, at.1), side, cap, most, dye, ink), far));
                leaves.push(spare(&stem, far + 16.0, if side { 1.0 } else { -1.0 }, 34.0, FLAMINGO));
            }
            let top = stem.long() - 6.0;
            leaves.extend([spare(&stem, top, -1.0, 44.0, APRICOT), spare(&stem, top, 1.0, 40.0, FLAMINGO)]);
        } else {
            // From the ground up, the smallest first, and each clear of the one it's over: all a bit smaller if that's too high.
            let x = 62.0;
            let mut up = 400.0;
            for small in [1.0f32, 0.9, 0.8, 0.7] {
                pages.clear();
                let mut floor = 441.0;
                for (text, cap, dye, ink) in [(lines.source, 11.0f32, MILK, LOAM.shade), (lines.artist, 15.0, LOAM, MILK.light), (lines.title, 24.0, RASPBERRY, MILK.light)] {
                    if text.trim().is_empty() {
                        continue;
                    }
                    let page = Page::new(text.trim(), (x, 0.0), false, cap * small, 404.0, dye, ink);
                    let y = floor - page.leaf.wide * Page::UNDER - 2.0;
                    floor = y - page.leaf.wide * 1.07;
                    pages.push((page, 496.0 - y));
                }
                up = floor;
                if up > 278.0 {
                    break;
                }
            }
            stem = Track::along(&[(x + 4.0, 496.0), (x - 3.0, 430.0), (x + 3.0, up - 8.0)], 4.0, |d| (d / 30.0).sin() * 2.0);
            for (page, far) in &mut pages {
                let (at, _) = stem.place(*far);
                page.leaf.at = (at.0 + 14.0, at.1);
            }
            let top = stem.long() - 4.0;
            leaves.extend([spare(&stem, 54.0, -1.0, 30.0, APRICOT), spare(&stem, stem.long() * 0.58, -1.0, 36.0, FLAMINGO), spare(&stem, top, -1.0, 34.0, APRICOT), spare(&stem, top - 2.0, 1.0, 30.0 + 6.0 * of(1), FLAMINGO)]);
        }
        Shoots { of: Shoots::key(lines), stem, pages, leaves }
    }

    fn lay(&self, s: &mut Stage, t: f32, left: f32, air: &Air) {
        let f = t / FRAME;
        let up = 12.0;
        let long = self.stem.long();
        let to = long * out(f / up);
        // When the stem's got as far as that, near enough.
        let when = |far: f32| (1.0 - (1.0 - (far / long.max(1.0)).min(1.0)).cbrt()) * up;
        // Each is cut, from the top down, and then what they were on.
        let n = self.pages.len();
        let gone = (0.72 - left) / FRAME;
        let felled = gone - n as f32 * 3.0 - 1.0;
        let sap = [(air.cue.far * long * 1.1)];
        let stem = if felled > 0.0 { falling(self.stem.place(long * 0.5).0, felled, 0.25, 0.4) } else { Map::ID };
        let foot = 24.0;
        let from = if felled > 0.0 { foot } else { 0.0 };
        for (far, l) in &self.leaves {
            leaf(s, &l.at_age(f - when(*far) - 1.0), &stem);
        }
        Stem { track: &self.stem, from, to, tip: to, most: 9.0, dye: FLAMINGO, sap: if felled > 0.0 { &[] } else { &sap } }.lay(s, &stem);
        if felled > 0.0 {
            let (at, way) = self.stem.place(foot);
            cut_end(s, at, 11.0, way, &stem);
        }
        for (i, (page, far)) in self.pages.iter().enumerate() {
            let cut = gone - (n - 1 - i) as f32 * 3.0;
            let age = f - when(*far) - 1.0;
            if cut <= 0.0 {
                page.lay(s, age, FLAMINGO, false, &Map::ID);
                continue;
            }
            let at = page.leaf.at;
            let (dx, dy) = (page.leaf.turn.cos(), page.leaf.turn.sin());
            if felled <= 0.0 {
                // What it was cut off's still there.
                let end = (at.0 - dx * 9.0, at.1 - dy * 9.0);
                s.fill(&Path::ribbon(&[(at.0 - dx * 14.0, at.1 - dy * 14.0), end], |_| 5.0), &Map::ID, FLAMINGO.shade);
                cut_end(s, end, 9.0, page.leaf.turn, &Map::ID);
            }
            if cut < 18.0 {
                let mid = page.leaf.place(0.5, 0.0);
                page.lay(s, age, FLAMINGO, true, &falling(mid, cut - 1.0, if i % 2 == 0 { 0.22 } else { -0.18 }, 0.0));
            }
        }
    }
}

/// A fruit that's been cut open: what's true is on the flesh of it, and it's going brown.
struct Slice {
    text: String,
    skin: Dye,
    /// Its middle, across and down, and how big it is.
    at: P,
    words: Path,
}

impl Slice {
    fn shape() -> &'static [Path; 3] {
        static SHAPE: OnceLock<[Path; 3]> = OnceLock::new();
        SHAPE.get_or_init(|| {
            let whole = "M0 -118C-20 -118 -26 -98 -36 -80C-52 -50 -121 -42 -121 32C-121 92 -66 116 -22 114C-12 113 -8 107 0 107C8 107 12 113 22 114C66 116 121 92 121 32C121 -42 52 -50 36 -80C26 -98 20 -118 0 -118Z";
            let left = "M0 -118C-20 -118 -26 -98 -36 -80C-52 -50 -121 -42 -121 32C-121 92 -66 116 -22 114C-12 113 -8 107 -1 107C-14 60 26 20 8 -30C-2 -62 10 -90 0 -118Z";
            let flesh = swollen(&ripened(&Path::svg(whole), 6.0, 2, 1, 0.0), -7.0);
            [Path::svg(whole), Path::svg(left), flesh]
        })
    }

    fn new(text: &str, air: &Air) -> Slice {
        let of = |what: u32| chance(air.seed, what);
        // On the right, unless there's somebody there.
        let over = |x: f32| air.heads.iter().map(|((hx, hy), size)| ((130.0 + size * 0.5) - (hx - x).hypot(hy - 150.0)).max(0.0)).sum::<f32>();
        let at = [(474.0, 152.0), (166.0, 152.0), (320.0, 152.0)].into_iter().fold(((474.0, 152.0), f32::MAX), |best, at: P| if over(at.0) < best.1 - 1.0 { (at, over(at.0)) } else { best }).0;
        let lines = lines_of(text, 15.6);
        let n = lines.len().max(1) as f32;
        let wide = lines.iter().map(|w| w.wide).fold(1.0, f32::max);
        let cap = (206.0 / wide).min(13.0).min(104.0 / (n * 1.55));
        let mut words = Path::default();
        for (i, line) in lines.iter().enumerate() {
            let y = 34.0 + (i as f32 - n / 2.0) * cap * 1.55 + 0.27 * cap;
            words = words.and(line.path().moved(&put(-line.wide * cap / 2.0, y, cap, 0.0)));
        }
        Slice { text: text.to_string(), skin: [APRICOT, FLAMINGO, RASPBERRY][(of(120) * 3.0) as usize % 3], at, words }
    }

    fn lay(&self, s: &mut Stage, t: f32, left: f32, air: &Air) {
        let [whole, half, flesh] = Slice::shape();
        // Two beats, and it's ripe; and then one stroke.
        let beat = air.beat.clamp(0.25, 0.55);
        let first = 0.44 * past(span(t, 0.1, beat * 0.55), 1.6);
        let size = first + 0.56 * past(span(t, 0.1 + beat, beat * 0.6), 1.5);
        let stroke = 0.1 + beat * 1.6 + 0.12;
        let since = (t - stroke) / FRAME;
        let drop = (0.5 - left) / FRAME;
        let stalk = (self.at.0 + 6.0, -6.0);
        let neck = (self.at.0, self.at.1 - 114.0 * size);
        let m = if drop > 0.0 { falling(self.at, drop, 0.1, 0.0) } else { Map::ID };
        let on = put(self.at.0, self.at.1, size.max(0.01), 0.0).then(m);
        // Its stalk comes first, with a leaf to it.
        let grown = out(t / 0.2);
        let end = (lerp(stalk.0, neck.0, grown), lerp(stalk.1, neck.1.max(4.0) + 6.0, grown));
        if drop > 0.0 {
            let at = (lerp(stalk.0, end.0, 0.55), lerp(stalk.1, end.1, 0.55));
            s.fill(&Path::ribbon(&[stalk, at], |_| 7.0), &Map::ID, LOAM.light);
            cut_end(s, at, 11.0, FRAC_PI_2, &Map::ID);
        } else {
            s.fill(&Path::ribbon(&[stalk, end], |_| 7.0), &Map::ID, LOAM.light);
        }
        let side = if self.at.0 > 320.0 { -1.0 } else { 1.0 };
        for (turn, long, dye) in [(0.35f32, 62.0f32, RASPBERRY), (-0.25, 46.0, FLAMINGO)] {
            let dye = if dye == self.skin { ICE } else { dye };
            let turn = if side > 0.0 { turn } else { PI - turn };
            leaf(s, &Leaf { kind: Kind::Heart, at: (stalk.0 + side * 3.0, 5.0), turn, long, wide: long * 0.62, bend: side * 0.5, tilt: 0.2, dye }.at_age(t / FRAME - 4.0), &Map::ID);
        }
        if since < 1.0 {
            s.fill(whole, &on, self.skin.shade);
            s.fill(half, &on, self.skin.light);
            if since >= 0.0 {
                let line = [(self.at.0 + 74.0, -10.0), (self.at.0 - 74.0, self.at.1 + 150.0)];
                s.fill(&Path::ribbon(&line, |k| 5.0 * (1.0 - (2.0 * k - 1.0).powi(4)) + 1.0), &Map::ID, MILK.light);
            }
            return;
        }
        s.fill(whole, &on, self.skin.shade);
        // It goes brown from its rim in, for as long as it's there.
        s.fill(flesh, &on, BROWN[0]);
        let gone = (since * FRAME / 5.0).clamp(0.0, 1.0);
        for (by, c) in [(1.5 + 9.0 * gone, BROWN[1]), (3.0 + 19.0 * gone, MILK.light)] {
            s.fill(&swollen(flesh, -by), &on, c);
        }
        // Its core, on what's left of its stalk, with a pip either side.
        let [core, pip] = CORE.get_or_init(|| ["M0 -86C13 -80 21 -66 19 -52C17 -40 7 -34 0 -33C-7 -34 -17 -40 -19 -52C-21 -66 -13 -80 0 -86Z", "M0 -9C4 -5 5.5 1 4.5 5C3 9 -3 9 -4.5 5C-5.5 1 -4 -5 0 -9Z"].map(Path::svg));
        s.fill(&Path::ribbon(&[(0.0, -108.0), (0.6, -96.0), (0.0, -84.0)], |k| 4.5 - 2.5 * k), &on, BROWN[0]);
        s.fill(core, &on, BROWN[0]);
        s.fill(&swollen(core, -2.2), &on, BROWN[1]);
        s.fill(&Path::ribbon(&[(0.0, -80.0), (0.0, -40.0)], |k| 1.6 * (1.0 - (2.0 * k - 1.0).powi(2))), &on, BROWN[0]);
        for x in [-1.0f32, 1.0] {
            s.fill(&pip.moved(&put(x * 8.2, -57.0, 1.0, x * 0.16)), &on, LOAM.light);
        }
        s.fill(&self.words, &on, LOAM.shade);
        if drop > 0.0 {
            cut_end(s, (neck.0, neck.1 + 2.0), 11.0, FRAC_PI_2, &m);
        }
        // The front of it goes.
        if since < 20.0 {
            let on = put(self.at.0, self.at.1, size, 0.0).then(falling(self.at, since - 1.0, -0.28, -1.5));
            s.fill(&rim(whole, 2.0), &on, MILK.light);
            s.fill(whole, &on, self.skin.shade);
            s.fill(half, &on, self.skin.light);
        }
    }
}

static CORE: OnceLock<[Path; 2]> = OnceLock::new();

/// What fruit goes, once it's cut: at its rim, and next to that.
const BROWN: [Rgb; 2] = [[217, 165, 98], [240, 208, 160]];

/// `text`, big and in the middle, with a snail on the end of it that's had `bites` out of it, and is in the middle of one.
fn eaten(kept: &mut Kept, s: &Stage, text: &str, bites: usize) {
    let word = word(look::cast_for(text, &STALKS), text, 0.03);
    let cap = (480.0 / word.wide.max(0.5)).min(84.0);
    let (x, y) = (s.wide() / 2.0 - word.wide * cap / 2.0, 240.0 - cap / 2.0);
    let path = word.path().moved(&put(x, y, cap, 0.0));
    let edged = rim(&path, 4.0);
    kept.draw(|on| {
        on.fill(&edged, &Map::ID, LOAM.shade);
        on.fill(&path, &Map::ID, MILK.light);
    });
    let Some(last) = word.letters.last() else { return };
    let [_, t, r, b] = last.path.moved(&put(x + last.x * cap, y, cap, 0.0)).bounds();
    let there = covered(s, &edged);
    let bite = (b - t) * 0.105;
    // Down the side of it, each as many little ones as a snail's mouth makes, then along.
    let ones = |more: f32| (0..bites).flat_map(|n| {
        let at = (r + bite * 0.55 - (n % 2) as f32 * bite * 0.5, t + bite * (0.9 + 1.55 * n as f32));
        [(0.35f32, 0.0f32, 1.1f32), (-0.55, -0.6, 0.62), (-0.95, 0.1, 0.62), (-0.5, 0.75, 0.62)].map(|(dx, dy, k)| Path::circle((at.0 + dx * bite, at.1 + dy * bite), bite * k + more))
    }).collect::<Vec<Path>>();
    kept.draw(|on| {
        for one in ones(3.5) {
            on.each(&one, &Map::ID, How::Over, |u, v| (LOAM.shade, there.get((v * s.k) as usize * s.w + (u * s.k) as usize).copied().unwrap_or(0.0)));
        }
    });
    ones(0.0).iter().for_each(|one| kept.rub(one));
    kept.draw(|on| snail(on, &put(r - cap * 0.42, t - 3.0, cap / 84.0, 0.0)));
}

/// A snail, its foot at the origin and facing left, 70 units long.
fn snail(s: &mut Stage, m: &Map) {
    static SNAIL: OnceLock<[Path; 4]> = OnceLock::new();
    let [foot, sole, shell, dark] = SNAIL.get_or_init(|| {
        [
            "M38 0C26 -4 18 -10 8 -12C-6 -14 -14 -10 -20 -16C-24 -21 -30 -23 -34 -19C-39 -14 -38 -5 -32 0Z",
            "M38 0C26 -2 0 -4 -32 -4C-34 -2 -34 0 -32 0Z",
            "M-10 -26A21 21 0 1 1 32 -26A21 21 0 1 1 -10 -26Z",
            "M32 -26A21 21 0 0 1 -6 -13C10 -8 24 -18 24 -30C24 -38 20 -44 14 -46.6C24 -45 32 -36 32 -26Z",
        ]
        .map(Path::svg)
    });
    for part in [foot, shell] {
        s.fill(&rim(part, 2.4), m, LOAM.shade);
    }
    for (x, y) in [(-37.0f32, -34.0f32), (-28.0, -37.0)] {
        s.fill(&Path::ribbon(&[(-30.0, -17.0), (x, y)], |_| 6.6), m, LOAM.shade);
        s.fill(&Path::circle((x, y), 5.4), m, LOAM.shade);
        s.fill(&Path::ribbon(&[(-30.0, -17.0), (x, y)], |_| 2.6), m, FLAMINGO.shade);
        s.fill(&Path::circle((x, y), 3.4), m, MILK.light);
        s.fill(&Path::circle((x - 1.0, y), 1.7), m, LOAM.shade);
    }
    s.fill(foot, m, FLAMINGO.light);
    s.fill(sole, m, FLAMINGO.shade);
    s.fill(shell, m, APRICOT.light);
    s.fill(dark, m, APRICOT.shade);
    // Round once and a half, which is as far as anything of hers goes round.
    let round: Vec<P> = (0..=30).map(|i| i as f32 / 30.0).map(|k| (k * 1.5 * TAU + 2.6, 17.0 * (1.0 - k) + 2.0)).map(|(a, r)| (11.0 + a.cos() * r, -26.0 + a.sin() * r)).collect();
    s.fill(&Path::ribbon(&round, |k| 2.6 - k), m, LOAM.shade);
}

// --- The house ----------------------------------------------------------------------------------------------------------------------------

/// How many beats of its vine a video has as it comes on.
const SOWN: f64 = 14.0;

pub(in super::super) struct Quarrell {
    vine: Option<Vine>,
    /// Which beat the vine began on: they're counted for days, so it's to a part of a beat only in this.
    from: Option<f64>,
    hedge: Option<Hedge>,
    fruit: Option<Fruit>,
    harvest: Option<Harvest>,
    swallowed: Option<Swallowed>,
    shoots: Option<Shoots>,
    slice: Option<Slice>,
    /// How much the last picture wanted leaving alone.
    bare: f32,
    /// The last picture without its vine, for another to go on it.
    under: Vec<u8>,
    /// When, in a song, there was last an ident or a pause, for what they're made of to be let go of.
    since: Option<f64>,
    /// What's over a picture that's paused: its vine, by which beat it's at, and what it says, by that and the bites out of it.
    limp: Option<(f32, Option<Kept>)>,
    says: Option<(String, usize, Kept)>,
}

pub(in super::super) fn new() -> Quarrell {
    Quarrell { vine: None, from: None, hedge: None, fruit: None, harvest: None, swallowed: None, shoots: None, slice: None, bare: 0.0, under: Vec::new(), since: None, limp: None, says: None }
}

impl House for Quarrell {
    fn ident(&self, n: usize) -> Span {
        match n {
            0 => Span { before: 1.1, after: 2.3, covers: (-0.37, 0.4) },
            1 => Span { before: 1.1, after: 2.4, covers: (-0.2, 0.67) },
            2 => Span { before: 1.1, after: 2.4, covers: (-0.5, 0.82) },
            _ => Span { before: EARLY, after: 2.4, covers: (-0.15, 0.56) },
        }
    }

    fn lay(&mut self, s: &mut Stage, n: usize, t: f32, air: &Air) {
        // The next video's vine has had a few beats to grow in by the time there's anything to be seen of it.
        if (0.0..0.2).contains(&t) {
            self.from = Some(f64::from(air.cue.beat) - SOWN).filter(|b| self.from.is_none_or(|from| (from - b).abs() > 2.0)).or(self.from);
        }
        macro_rules! on {
            ($which:ident, $new:expr) => {{
                if self.$which.as_ref().is_none_or(|h| h.seed != air.seed) {
                    self.$which = Some($new);
                }
                if let Some(h) = &mut self.$which {
                    h.lay(s, t, air);
                }
            }};
        }
        self.since = None;
        match n {
            0 => on!(hedge, Hedge::new(air.seed)),
            1 => on!(fruit, Fruit::new(air.seed)),
            2 => on!(harvest, Harvest::new(air.seed)),
            _ => {
                // It's as many pixels as the stage is.
                self.swallowed = self.swallowed.take().filter(|h| h.far.len() == s.w * s.h);
                on!(swallowed, Swallowed::new(s, air.seed));
            }
        }
    }

    fn treat(&mut self, s: &mut Stage, air: &Air) {
        weeded(s, 1.0 - air.bare);
        // An ident that's been over for a while isn't kept, nor a pause.
        let since = self.since.filter(|since| *since <= air.cue.t).unwrap_or(air.cue.t);
        self.since = Some(since);
        if air.cue.t - since > 2.0 {
            (self.hedge, self.fruit, self.harvest, self.swallowed) = (None, None, None, None);
            (self.limp, self.says) = (None, None);
        }
        let now = f64::from(air.cue.beat) + f64::from(air.cue.far);
        if self.vine.as_ref().is_none_or(|v| v.seed != air.seed) {
            self.vine = Some(Vine::new(air.seed));
        }
        // It's all there where nothing says when it began, and it begins again once it's been let go of.
        if self.bare > air.bare && self.bare > 0.5 {
            self.from = Some(now);
        }
        // And where the beats are counted from the start again, so's it, near enough.
        let from = self.from.filter(|from| *from < now + 1.0).unwrap_or(now.floor() - 44.0);
        self.from = Some(from);
        let back = air.bare < self.bare || (air.bare > 0.0 && air.bare == self.bare && now - from < 1.0);
        self.bare = air.bare;
        self.under.clear();
        self.under.extend_from_slice(s.pixels());
        if let Some(v) = &mut self.vine {
            v.lay(s, (now - from) as f32, air.beat, 0.0, if back { 0.0 } else { air.bare * 20.0 });
        }
    }

    fn credits(&mut self, s: &mut Stage, lines: &Lines, t: f32, left: f32, air: &Air) {
        if self.shoots.as_ref().is_none_or(|h| h.of != Shoots::key(lines)) {
            self.shoots = Some(Shoots::new(lines, air.seed));
        }
        if let Some(h) = &self.shoots {
            h.lay(s, t, left, air);
        }
    }

    fn fact(&mut self, s: &mut Stage, text: &str, t: f32, left: f32, air: &Air) {
        if text.trim().is_empty() {
            return;
        }
        // Where it hangs is settled as it begins to.
        if self.slice.as_ref().is_none_or(|h| h.text != text) || t < FRAME {
            self.slice = Some(Slice::new(text, air));
        }
        if let Some(h) = &self.slice {
            h.lay(s, t, left, air);
        }
    }

    fn bug(&mut self, s: &mut Stage, much: f32, air: &Air) {
        let much = much.clamp(0.0, 1.0);
        if much <= 0.0 {
            return;
        }
        let cap = 25.0;
        // Its leaves hang over its right, and its first letter goes down past the rest: all of that's in title safe.
        let (right, high) = (563.0, 396.0);
        let m = put(right - NAMED * cap, high, cap, 0.0);
        let n = name();
        if much >= 1.0 {
            for part in &n.parts {
                s.fill(&rim(part, 2.2 / cap), &m, LOAM.shade);
            }
        }
        // What's on top of it stands up as high as the song's loud, and a kick gives it a push.
        let loud = air.cue.loud.clamp(0.0, 1.0);
        let up = 9.0 + 9.0 * loud + 4.0 * air.cue.kick;
        let foot = (right - (NAMED - 2.13) * cap, high);
        let top = (foot.0 + 2.0, foot.1 - up * smooth(much * 2.0 - 1.0));
        s.fill(&Path::ribbon(&[(foot.0, foot.1 + 3.0), (foot.0 + 2.0, (foot.1 + top.1) / 2.0), top], |k| 4.0 - k), &Map::ID, RASPBERRY.shade);
        for (side, dye, long) in [(-1.0f32, FLAMINGO, 25.0f32), (1.0, APRICOT, 21.0)] {
            // Shut when it's quiet, hanging when there's nothing at all.
            let turn = -FRAC_PI_2 + side * lerp(2.3, 0.75, (loud * 1.6).min(1.0));
            let l = Leaf { kind: Kind::Heart, at: top, turn, long: long * smooth(much * 3.0 - 2.0), wide: long * 0.74, bend: side * 0.6, tilt: side * 0.3, dye };
            leaf(s, &l, &Map::ID);
        }
        named(s, &m, cap, much, (much * 3.0 - 2.0).max(0.0));
    }

    fn paused(&mut self, s: &mut Stage, text: &str, air: &Air) {
        self.since = None;
        // Nobody's watered it: every leaf hangs. It's drawn again for that, on what was under it, if that's what there still is.
        let as_was = |(at, p): (usize, &[u8])| self.under.get(at..at + 3).is_some_and(|u| u.iter().zip(p).all(|(a, b)| a == b));
        let (all, same) = (0..97usize).map(|i| (s.h / 2 * s.w + s.w * (i + 24) / 145) * 4).filter_map(|at| Some((at, s.pixels().get(at..at + 3)?))).fold((0, 0), |(n, k), p| (n + 1, k + usize::from(as_was(p))));
        if let Some(v) = &mut self.vine
            && self.under.len() == s.pixels().len()
            && same * 2 > all
        {
            s.pixels_mut().copy_from_slice(&self.under);
            let at = (f64::from(air.cue.beat) + f64::from(air.cue.far) - self.from.unwrap_or(0.0)) as f32;
            match &mut self.limp {
                Some((was, Some(kept))) if *was == at && kept.fits(s) => kept.lay(s),
                // It's paused, so its vine's at the same beat as it was: once is enough.
                Some((was, kept)) if *was == at => {
                    let mut now = Kept::new(s);
                    now.draw(|on| v.lay(on, at, air.beat, 0.61, 0.0));
                    now.lay(s);
                    *kept = Some(now);
                }
                _ => {
                    v.lay(s, at, air.beat, 0.61, 0.0);
                    self.limp = Some((at, None));
                }
            }
        }
        if s.small() {
            return;
        }
        // The snail's had a bite for each minute there's been.
        let bites = ((air.cue.beat as f32 * air.beat / 60.0) as usize + 1).min(6);
        if self.says.as_ref().is_none_or(|(was, n, kept)| was != text || *n != bites || !kept.fits(s)) {
            let mut kept = Kept::new(s);
            eaten(&mut kept, s, text, bites);
            self.says = Some((text.to_string(), bites, kept));
        }
        if let Some((_, _, kept)) = &mut self.says {
            kept.lay(s);
        }
    }

    fn mark(&self) -> Mark {
        Mark { ink: RASPBERRY.light, paper: MILK.light, cast: &STALKS }
    }
}
